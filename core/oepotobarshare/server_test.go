package oepotobarshare

import (
	"context"
	"crypto/ecdsa"
	"encoding/base64"
	"encoding/json"
	"errors"
	"net/http/httptest"
	"sync"
	"testing"
	"time"

	"github.com/hashimthearab/rust-mcbe/core/internal/bridgecontract"
	"github.com/hashimthearab/rust-mcbe/core/internal/testwait"
	"github.com/hashimthearab/rust-mcbe/core/oepotobarapi"
)

const (
	alice = "2535400000000001"
	bob   = "2535400000000002"
	eve   = "2535400000000003"
)

// service is a share server whose tokens name the account in clear.
type service struct {
	url  string
	keys sync.Map // token → Identity
}

func newService(t *testing.T) *service {
	s := &service{}
	server := httptest.NewServer(New(func(_ context.Context, token string) (Identity, error) {
		identity, ok := s.keys.Load(token)
		if !ok {
			return Identity{}, errors.New("unknown token")
		}
		return identity.(Identity), nil
	}))
	t.Cleanup(server.Close)
	s.url = server.URL
	return s
}

// client connects the shipped client as xuid; prefix is what it signs its proof with.
func (s *service) client(t *testing.T, xuid, prefix string, visible bool) *oepotobarapi.Client {
	client := oepotobarapi.New(context.Background(), oepotobarapi.Options{Base: s.url, ProofPrefix: prefix,
		Token: func(_ context.Context, key *ecdsa.PublicKey) (string, error) {
			payload, _ := json.Marshal(map[string]any{"exp": time.Now().Add(time.Hour).Unix(), "xid": xuid, "x": key.X.String()})
			token := "h." + base64.RawURLEncoding.EncodeToString(payload) + ".s"
			s.keys.Store(token, Identity{XUID: xuid, Key: key})
			return token, nil
		}})
	t.Cleanup(client.Close)
	client.Configure(config(visible))
	return client
}

func config(visible bool) oepotobarapi.Config {
	return oepotobarapi.Config{ClientVersion: "0.4.6", Channel: "beta", Visible: visible}
}

func wearing(items ...string) oepotobarapi.PlayerState {
	state := oepotobarapi.PlayerState{}
	for _, item := range items {
		state.Slots = append(state.Slots, bridgecontract.OePotoBarCosmeticSlot{Slot: "pet", ItemID: item})
	}
	return state
}

// sees polls both clients as the game does until bob is shown want ("" for nothing).
func sees(t *testing.T, what string, alice, bob *oepotobarapi.Client, worn oepotobarapi.PlayerState, watch oepotobarapi.PlayerState, want string) {
	t.Helper()
	testwait.Eventually(t, 10*time.Second, what, func() bool {
		alice.SyncPlayers(worn)
		loadouts := bob.SyncPlayers(watch).Loadouts
		if want == "" {
			return len(loadouts) == 0
		}
		return len(loadouts) == 1 && len(loadouts[0].Slots) == 1 && loadouts[0].Slots[0].ItemID == want
	})
}

func TestNearbyPlayersSeeTheHamsterByEitherIdentity(t *testing.T) {
	for name, watch := range map[string]oepotobarapi.PlayerState{
		"xuid": {XUIDs: []string{alice}},
		"uuid": {UUIDs: []string{playerUUID(alice)}},
	} {
		t.Run(name, func(t *testing.T) {
			s := newService(t)
			a, b := s.client(t, alice, oepotobarapi.ShareProofPrefix, true), s.client(t, bob, oepotobarapi.ShareProofPrefix, true)
			sees(t, "the hamster appears", a, b, wearing("oepotobar:hamster"), watch, "oepotobar:hamster")
			sees(t, "taking it off hides it", a, b, wearing(), watch, "")
			sees(t, "wearing it again shows it", a, b, wearing("oepotobar:hamster"), watch, "oepotobar:hamster")
			a.Configure(config(false))
			sees(t, "hiding withdraws it", a, b, wearing("oepotobar:hamster"), watch, "")
			a.Configure(config(true))
			sees(t, "showing restores it", a, b, wearing("oepotobar:hamster"), watch, "oepotobar:hamster")
			a.Close()
			sees(t, "leaving withdraws it", a, b, wearing(), watch, "")
		})
	}
}

func TestOnlyWatchedPlayersAreTold(t *testing.T) {
	s := newService(t)
	a, b, e := s.client(t, alice, oepotobarapi.ShareProofPrefix, true), s.client(t, bob, oepotobarapi.ShareProofPrefix, true), s.client(t, eve, oepotobarapi.ShareProofPrefix, true)
	e.SyncPlayers(oepotobarapi.PlayerState{XUIDs: []string{bob}})
	sees(t, "bob sees alice", a, b, wearing("oepotobar:hamster"), oepotobarapi.PlayerState{XUIDs: []string{alice}}, "oepotobar:hamster")
	if got := e.SyncPlayers(oepotobarapi.PlayerState{XUIDs: []string{bob}}).Loadouts; len(got) != 0 {
		t.Fatalf("an unwatched outfit reached eve: %v", got)
	}
}

func TestForeignItemsAndProofsAreRefused(t *testing.T) {
	item := "cinnabar:founder_crown"
	if _, ok := admitted(map[string]*string{"head": &item}); ok {
		t.Fatal("a catalog item was relayed")
	}
	own := "oepotobar:hamster"
	if slots, ok := admitted(map[string]*string{"pet": &own, "head": nil}); !ok || len(slots) != 1 {
		t.Fatal("the hamster was refused")
	}
	identity := "cinnabar-api/v1/auth:"
	s := newService(t)
	a, b := s.client(t, alice, identity, true), s.client(t, bob, oepotobarapi.ShareProofPrefix, true)
	watch := oepotobarapi.PlayerState{XUIDs: []string{alice}}
	testwait.Eventually(t, 10*time.Second, "bob connects", func() bool {
		_, err := b.Lookup(expired(), []string{alice}, nil)
		return !errors.Is(err, oepotobarapi.ErrUnavailable)
	})
	if _, err := a.Lookup(expired(), []string{bob}, nil); !errors.Is(err, oepotobarapi.ErrUnavailable) {
		t.Fatal("a proof made for another service connected")
	}
	if got := b.SyncPlayers(watch).Loadouts; len(got) != 0 {
		t.Fatalf("unexpected outfits: %v", got)
	}
}

// expired tells a live connection (deadline error) from an absent one without waiting for an answer.
func expired() context.Context {
	ctx, cancel := context.WithCancel(context.Background())
	cancel()
	return ctx
}

func TestAccountSocketsAreBoundedAndTheNewestOutfitWins(t *testing.T) {
	h := newHub()
	watcher := newSession(bob, true)
	h.join(watcher)
	h.receive(watcher, message{Type: "emote_state", XUIDs: &[]string{alice}})
	item := "oepotobar:hamster"
	var sessions []*session
	for i := range maxAccountSessions {
		s := newSession(alice, true)
		if !h.join(s) {
			t.Fatalf("socket %d refused", i)
		}
		sessions = append(sessions, s)
	}
	if h.join(newSession(alice, true)) {
		t.Fatal("too many sockets admitted")
	}
	h.receive(sessions[0], message{Type: "loadout", Revision: 1, Slots: map[string]*string{"pet": &item}})
	h.receive(sessions[1], message{Type: "loadout", Revision: 2})
	h.leave(sessions[1])
	var worn []int
	for len(watcher.out) != 0 {
		var frame struct{ Slots map[string]string }
		_ = json.Unmarshal(<-watcher.out, &frame)
		worn = append(worn, len(frame.Slots))
	}
	if len(worn) != 3 || worn[0] != 1 || worn[1] != 0 || worn[2] != 1 {
		t.Fatalf("outfits shown: %v", worn)
	}
	for _, s := range append(sessions, watcher) {
		if s != sessions[1] {
			h.leave(s)
		}
	}
	if h.count != 0 || len(h.accounts)+len(h.uuids)+len(h.watchers) != 0 {
		t.Fatal("departed players left state behind")
	}
}
