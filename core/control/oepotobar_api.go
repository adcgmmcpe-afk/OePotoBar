package control

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"io"
	"net"
	"time"

	"github.com/hashimthearab/rust-mcbe/core/internal/bridgecontract"
	"github.com/hashimthearab/rust-mcbe/core/oepotobarapi"
)

const (
	methodOePotoBarAPI    = bridgecontract.MethodOePotoBarAPI
	methodOePotoBarLookup = bridgecontract.MethodOePotoBarLookup
	codeRateLimited       = bridgecontract.RPCOePotoBarRateLimited
	// oepotobarLookupTimeout bounds one lookup beyond the client's own reply deadline.
	oepotobarLookupTimeout = 15 * time.Second
)

// OePotoBarAPI is the optional connection that announces releases and identifies OePotoBar players.
type OePotoBarAPI interface {
	Configure(oepotobarapi.Config)
	Lookup(ctx context.Context, xuids, uuids []string) (oepotobarapi.LookupResult, error)
	CacheTTLMS() int64
	LookupLimit() int
}

// OePotoBarReleaseV1 is a release the OePotoBar API announced.
type OePotoBarReleaseV1 = bridgecontract.OePotoBarRelease

type oepotobarLookupResultV1 struct {
	SchemaVersion  uint32   `json:"schema_version"`
	OePotoBar      []string `json:"oepotobar"`
	OePotoBarUUIDs []string `json:"oepotobar_uuids"`
	Contributors   []string `json:"contributors"`
	Unverified     []string `json:"unverified"`
	CacheTTLMS     int64    `json:"cache_ttl_ms"`
	Resolved       []string `json:"resolved"`
	ResolvedUUIDs  []string `json:"resolved_uuids"`
}

// SetOePotoBarAPI attaches the API connection; nil leaves lookups unavailable.
func (server *Server) SetOePotoBarAPI(api OePotoBarAPI) {
	server.mu.Lock()
	server.oepotobar = api
	server.mu.Unlock()
}

// ObserveOePotoBarRelease publishes the newest announced release to events.v1.
func (store *Store) ObserveOePotoBarRelease(release OePotoBarReleaseV1) {
	store.mu.Lock()
	store.oepotobarRelease = &release
	store.mu.Unlock()
}

// ObserveOePotoBarServers publishes the newest announced server directory revision to events.v1.
func (store *Store) ObserveOePotoBarServers(revision uint64) {
	store.mu.Lock()
	store.oepotobarServers = revision
	store.mu.Unlock()
}

func (server *Server) oepotobarAPI() OePotoBarAPI {
	server.mu.Lock()
	defer server.mu.Unlock()
	return server.oepotobar
}

// serveOePotoBarAPI applies the client's identity, visibility and played server without waiting for the network.
func (server *Server) serveOePotoBarAPI(conn net.Conn, id uint64, raw json.RawMessage) error {
	reply := responseWriter{server: server, conn: conn, id: id}
	var params struct {
		ClientVersion *string `json:"client_version"`
		ClientBuild   uint64  `json:"client_build"`
		Channel       *string `json:"channel"`
		Visible       *bool   `json:"visible"`
		Server        string  `json:"server"`
		Placed        bool    `json:"placed"`
	}
	if !decodeStrict(raw, &params) || params.ClientVersion == nil || params.Channel == nil || params.Visible == nil {
		return reply.invalid()
	}
	config := oepotobarapi.Config{ClientVersion: *params.ClientVersion, ClientBuild: params.ClientBuild, Channel: *params.Channel, Visible: *params.Visible, Server: params.Server, Placed: params.Placed}
	if !config.Valid() {
		return reply.invalid()
	}
	if api := server.oepotobarAPI(); api != nil {
		api.Configure(config)
	}
	return reply.ok(emptyResultV1{SchemaVersion: 1})
}

// serveOePotoBarLookup forwards one bounded identifier batch and answers with its OePotoBar subset.
func (server *Server) serveOePotoBarLookup(conn net.Conn, id uint64, raw json.RawMessage) error {
	reply := responseWriter{server: server, conn: conn, id: id}
	var params struct {
		XUIDs []string `json:"xuids"`
		UUIDs []string `json:"uuids"`
	}
	if !decodeStrict(raw, &params) || !oepotobarapi.ValidLookup(params.XUIDs, params.UUIDs) {
		return reply.invalid()
	}
	api := server.oepotobarAPI()
	server.mu.Lock()
	logger := server.logger
	server.mu.Unlock()
	if logger != nil {
		logger.Debug("OePotoBar control lookup received", "requested", len(params.XUIDs), "requested_uuids", len(params.UUIDs), "available", api != nil)
	}
	if api == nil {
		return reply.fail(codeServiceFailed, "Service unavailable")
	}
	ctx, cancel := context.WithTimeout(context.Background(), oepotobarLookupTimeout)
	defer cancel()
	limit := api.LookupLimit()
	batch := params.XUIDs[:min(len(params.XUIDs), limit)]
	uuidBatch := params.UUIDs[:min(len(params.UUIDs), limit-len(batch))]
	found, err := api.Lookup(ctx, batch, uuidBatch)
	if logger != nil {
		logger.Debug("OePotoBar control lookup completed", "requested", len(batch), "requested_uuids", len(uuidBatch), "found", len(found.OePotoBar), "found_uuids", len(found.OePotoBarUUIDs), "success", err == nil)
	}
	switch {
	case errors.Is(err, oepotobarapi.ErrRateLimited):
		return reply.fail(codeRateLimited, "Rate limited")
	case err != nil:
		return reply.fail(codeServiceFailed, "Service unavailable")
	}
	if found.OePotoBar == nil {
		found.OePotoBar = []string{}
	}
	if found.OePotoBarUUIDs == nil {
		found.OePotoBarUUIDs = []string{}
	}
	if found.Contributors == nil {
		found.Contributors = []string{}
	}
	if found.Unverified == nil {
		found.Unverified = []string{}
	}
	return reply.ok(oepotobarLookupResultV1{SchemaVersion: 1, OePotoBar: found.OePotoBar, OePotoBarUUIDs: found.OePotoBarUUIDs, Contributors: found.Contributors, Unverified: found.Unverified, CacheTTLMS: api.CacheTTLMS(), Resolved: batch, ResolvedUUIDs: uuidBatch})
}

// decodeStrict decodes exactly one object with no unknown fields.
func decodeStrict(raw json.RawMessage, value any) bool {
	decoder := json.NewDecoder(bytes.NewReader(raw))
	decoder.DisallowUnknownFields()
	return len(raw) != 0 && decoder.Decode(value) == nil && decoder.Decode(new(any)) == io.EOF
}
