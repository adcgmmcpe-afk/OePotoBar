package control

import (
	"encoding/json"
	"net"

	"github.com/hashimthearab/rust-mcbe/core/internal/bridgecontract"
	"github.com/hashimthearab/rust-mcbe/core/oepotobarapi"
)

// serveOePotoBarPlayers exchanges coalesced playback state without waiting for an API reply.
func (server *Server) serveOePotoBarPlayers(conn net.Conn, id uint64, raw json.RawMessage) error {
	reply := responseWriter{server: server, conn: conn, id: id}
	var state oepotobarapi.PlayerState
	if !decodeStrict(raw, &state) || !oepotobarapi.ValidPlayerState(state) {
		return reply.invalid()
	}
	var updates oepotobarapi.PlayerUpdates
	if api, ok := server.oepotobarAPI().(interface {
		SyncPlayers(oepotobarapi.PlayerState) oepotobarapi.PlayerUpdates
	}); ok {
		updates = api.SyncPlayers(state)
	}
	if updates.Emotes == nil {
		updates.Emotes = []bridgecontract.OePotoBarRemoteEmote{}
	}
	if updates.OwnedCosmetics == nil {
		updates.OwnedCosmetics = []string{}
	}
	for i := range updates.Loadouts {
		if updates.Loadouts[i].Slots == nil {
			updates.Loadouts[i].Slots = []bridgecontract.OePotoBarCosmeticSlot{}
		}
	}
	if updates.Loadouts == nil {
		updates.Loadouts = []bridgecontract.OePotoBarRemoteLoadout{}
	}
	return reply.ok(struct {
		SchemaVersion uint32 `json:"schema_version"`
		oepotobarapi.PlayerUpdates
	}{bridgecontract.ControlSchemaVersion, updates})
}
