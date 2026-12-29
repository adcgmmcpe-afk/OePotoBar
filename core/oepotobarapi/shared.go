package oepotobarapi

import (
	"slices"
	"strings"

	"github.com/hashimthearab/rust-mcbe/core/internal/bridgecontract"
)

const (
	// ShareBaseURL is the origin of the OePotoBar share service; empty keeps sharing off.
	ShareBaseURL = "https://oepotobar-share.onrender.com"
	// ShareProofPrefix keeps a proof made for the share service useless to any other API.
	ShareProofPrefix = "oepotobar-share/v1/auth:"
	// BuiltinNamespace prefixes the cosmetics shipped inside the client.
	BuiltinNamespace = "oepotobar:"
)

// Shared is the account API plus the share service, which relays the client's own cosmetics.
type Shared struct {
	*Client
	share *Client
}

// NewShared joins an account client and an optional share client.
func NewShared(account, share *Client) *Shared { return &Shared{Client: account, share: share} }

// Configure applies the identity and visibility to both services.
func (s *Shared) Configure(config Config) {
	s.Client.Configure(config)
	if s.share != nil {
		s.share.Configure(config)
	}
}

// Close ends both connections.
func (s *Shared) Close() {
	s.Client.Close()
	if s.share != nil {
		s.share.Close()
	}
}

// SyncPlayers sends each item to the service that knows it and joins what nearby players wear.
func (s *Shared) SyncPlayers(state PlayerState) PlayerUpdates {
	if !ValidPlayerState(state) {
		return PlayerUpdates{}
	}
	account, own := state, PlayerState{XUIDs: state.XUIDs, UUIDs: state.UUIDs}
	account.Slots = nil
	for _, slot := range state.Slots {
		if strings.HasPrefix(slot.ItemID, BuiltinNamespace) {
			own.Slots = append(own.Slots, slot)
		} else {
			account.Slots = append(account.Slots, slot)
		}
	}
	updates := s.Client.SyncPlayers(account)
	if s.share != nil {
		updates.Loadouts = joinLoadouts(updates.Loadouts, s.share.SyncPlayers(own).Loadouts)
	}
	return updates
}

// joinLoadouts merges outfits per account; the client's own item wins a contested slot.
func joinLoadouts(account, own []bridgecontract.OePotoBarRemoteLoadout) []bridgecontract.OePotoBarRemoteLoadout {
	for _, extra := range own {
		index := slices.IndexFunc(account, func(l bridgecontract.OePotoBarRemoteLoadout) bool { return l.XUID == extra.XUID })
		if index < 0 {
			account = append(account, extra)
			continue
		}
		merged := account[index]
		slots := slices.Clone(extra.Slots)
		for _, slot := range merged.Slots {
			if !slices.ContainsFunc(extra.Slots, func(s bridgecontract.OePotoBarCosmeticSlot) bool { return s.Slot == slot.Slot }) {
				slots = append(slots, slot)
			}
		}
		slices.SortFunc(slots, func(a, b bridgecontract.OePotoBarCosmeticSlot) int { return strings.Compare(a.Slot, b.Slot) })
		merged.Slots, merged.Revision = slots, max(merged.Revision, extra.Revision)
		account[index] = merged
	}
	// Map order would otherwise look like a change on every exchange.
	slices.SortFunc(account, func(a, b bridgecontract.OePotoBarRemoteLoadout) int { return strings.Compare(a.XUID, b.XUID) })
	return account
}
