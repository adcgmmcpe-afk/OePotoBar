package control

import (
	"encoding/json"
	"net"

	"github.com/hashimthearab/rust-mcbe/core/internal/bridgecontract"
)

// serveOePotoBarMods returns only the current authenticated snapshot, without network I/O or credentials.
func (server *Server) serveOePotoBarMods(conn net.Conn, id uint64, raw json.RawMessage) error {
	reply := responseWriter{server: server, conn: conn, id: id}
	var params struct {
		Remove *bridgecontract.OePotoBarModEntry `json:"remove"`
	}
	if len(raw) != 0 && !decodeStrict(raw, &params) {
		return reply.invalid()
	}
	if params.Remove != nil {
		if api, ok := server.oepotobarAPI().(interface {
			RemoveMarketplace(bridgecontract.OePotoBarModEntry) bool
		}); ok {
			api.RemoveMarketplace(*params.Remove)
		}
	}
	result := bridgecontract.OePotoBarModLibrary{Mods: []bridgecontract.OePotoBarModEntry{}}
	if api, ok := server.oepotobarAPI().(interface {
		MarketplaceLibrary() bridgecontract.OePotoBarModLibrary
	}); ok {
		result = api.MarketplaceLibrary()
	}
	return reply.ok(struct {
		SchemaVersion uint32 `json:"schema_version"`
		bridgecontract.OePotoBarModLibrary
	}{bridgecontract.ControlSchemaVersion, result})
}
