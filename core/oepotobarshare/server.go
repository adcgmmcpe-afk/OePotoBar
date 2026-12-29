// Package oepotobarshare relays equipped OePotoBar cosmetics between players who are near each other.
//
// It speaks the part of the v1 player API that core/oepotobarapi already implements: the signed
// handshake, loadouts and nearby watch lists. Everything lives in memory, so a restart only makes
// clients reconnect and announce themselves again.
package oepotobarshare

import (
	"context"
	"crypto/ecdsa"
	"crypto/rand"
	"crypto/sha512"
	"encoding/base64"
	"encoding/json"
	"errors"
	"io"
	"math/big"
	"net/http"
	"time"

	"github.com/coder/websocket"
	"golang.org/x/time/rate"

	"github.com/hashimthearab/rust-mcbe/core/oepotobarapi"
)

const (
	handshakeTimeout = 10 * time.Second
	writeTimeout     = 10 * time.Second
	// idleTimeout covers two missed keepalives of the client's 30 second default.
	idleTimeout = 90 * time.Second
	// maxHandshakes bounds sockets that have not proved an identity yet.
	maxHandshakes = 256
	maxSessions   = 10_000
	// maxAccountSessions bounds one account's sockets, such as two computers.
	maxAccountSessions = 4
	maxFrameBytes      = 32 << 10
	queuedFrames       = 256
	closeUnauthorized  = 4401
)

// Identity is the account and connection key a multiplayer token proves.
type Identity struct {
	XUID string
	Key  *ecdsa.PublicKey
}

// Verifier checks a multiplayer token's issuer signature and lifetime.
type Verifier func(ctx context.Context, token string) (Identity, error)

// Server is the HTTP handler of the share service.
type Server struct {
	verify     Verifier
	hub        *hub
	handshakes chan struct{}
}

// New returns a server that admits the identities verify accepts.
func New(verify Verifier) *Server {
	return &Server{verify: verify, hub: newHub(), handshakes: make(chan struct{}, maxHandshakes)}
}

// ServeHTTP answers the health check and upgrades client connections.
func (s *Server) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	switch r.URL.Path {
	case "/", "/v1/health":
		w.Header().Set("Content-Type", "application/json")
		_, _ = io.WriteString(w, `{"ok":true,"api":"v1"}`)
	case oepotobarapi.ConnectPath:
		s.connect(w, r)
	default:
		http.NotFound(w, r)
	}
}

// connect runs one socket from its handshake to its end.
func (s *Server) connect(w http.ResponseWriter, r *http.Request) {
	select {
	case s.handshakes <- struct{}{}:
	default:
		w.Header().Set("Retry-After", "30")
		http.Error(w, "busy", http.StatusTooManyRequests)
		return
	}
	conn, err := websocket.Accept(w, r, nil)
	if err != nil {
		<-s.handshakes
		return
	}
	defer conn.CloseNow()
	conn.SetReadLimit(maxFrameBytes)
	session, err := s.handshake(r.Context(), conn)
	<-s.handshakes
	if err != nil {
		_ = send(r.Context(), conn, map[string]string{"type": "error", "code": "unauthorized"})
		_ = conn.Close(closeUnauthorized, "")
		return
	}
	if !s.hub.join(session) {
		_ = conn.Close(4429, "retry_after=60")
		return
	}
	defer s.hub.leave(session)
	ctx, cancel := context.WithCancel(r.Context())
	defer cancel()
	go func() {
		defer cancel()
		write(ctx, conn, session)
	}()
	s.read(ctx, conn, session)
}

// handshake proves the client holds the key its token is bound to.
func (s *Server) handshake(ctx context.Context, conn *websocket.Conn) (*session, error) {
	ctx, cancel := context.WithTimeout(ctx, handshakeTimeout)
	defer cancel()
	var hello struct {
		Type     string `json:"type"`
		Protocol int    `json:"protocol"`
		Visible  bool   `json:"visible"`
		Token    string `json:"token"`
	}
	if err := receive(ctx, conn, &hello); err != nil {
		return nil, err
	}
	if hello.Type != "hello" || hello.Protocol != 1 {
		return nil, errors.New("unexpected hello")
	}
	identity, err := s.verify(ctx, hello.Token)
	if err != nil {
		return nil, err
	}
	if !oepotobarapi.ValidXUID(identity.XUID) || identity.Key == nil {
		return nil, errors.New("token without an identity")
	}
	random := make([]byte, 32)
	_, _ = rand.Read(random)
	nonce := base64.RawURLEncoding.EncodeToString(random)
	if err := send(ctx, conn, map[string]string{"type": "challenge", "nonce": nonce}); err != nil {
		return nil, err
	}
	var proof struct {
		Type      string `json:"type"`
		Signature string `json:"signature"`
	}
	if err := receive(ctx, conn, &proof); err != nil {
		return nil, err
	}
	if proof.Type != "proof" || !proves(identity.Key, nonce, proof.Signature) {
		return nil, errors.New("invalid proof")
	}
	welcome := map[string]any{"type": "welcome", "xuid": identity.XUID, "reconnect_max_ms": 60_000}
	if err := send(ctx, conn, welcome); err != nil {
		return nil, err
	}
	return newSession(identity.XUID, hello.Visible), nil
}

// read applies client messages until the socket ends, goes idle or floods.
func (s *Server) read(ctx context.Context, conn *websocket.Conn, session *session) {
	limit := rate.NewLimiter(5, 40)
	for {
		readCtx, cancel := context.WithTimeout(ctx, idleTimeout)
		kind, data, err := conn.Read(readCtx)
		cancel()
		if err != nil {
			return
		}
		if !limit.Allow() {
			_ = conn.Close(4429, "retry_after=60")
			return
		}
		if kind != websocket.MessageText {
			continue
		}
		if string(data) == "ping" {
			session.queue([]byte("pong"))
			continue
		}
		var message message
		if json.Unmarshal(data, &message) == nil {
			s.hub.receive(session, message)
		}
	}
}

// write sends queued frames; a client too slow to drain its queue is dropped.
func write(ctx context.Context, conn *websocket.Conn, session *session) {
	for {
		select {
		case <-ctx.Done():
			return
		case <-session.overflow:
			return
		case frame := <-session.out:
			writeCtx, cancel := context.WithTimeout(ctx, writeTimeout)
			err := conn.Write(writeCtx, websocket.MessageText, frame)
			cancel()
			if err != nil {
				return
			}
		}
	}
}

// proves checks a raw r||s ES384 signature over this service's own proof prefix.
func proves(key *ecdsa.PublicKey, nonce, signature string) bool {
	raw, err := base64.RawURLEncoding.DecodeString(signature)
	if err != nil || len(raw) != 96 {
		return false
	}
	digest := sha512.Sum384([]byte(oepotobarapi.ShareProofPrefix + nonce))
	return ecdsa.Verify(key, digest[:], new(big.Int).SetBytes(raw[:48]), new(big.Int).SetBytes(raw[48:]))
}

func send(ctx context.Context, conn *websocket.Conn, value any) error {
	data, err := json.Marshal(value)
	if err != nil {
		return err
	}
	return conn.Write(ctx, websocket.MessageText, data)
}

func receive(ctx context.Context, conn *websocket.Conn, value any) error {
	_, data, err := conn.Read(ctx)
	if err != nil {
		return err
	}
	return json.Unmarshal(data, value)
}
