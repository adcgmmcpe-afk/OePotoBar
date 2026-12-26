package control

import (
	"encoding/json"
	"testing"

	"github.com/hashimthearab/rust-mcbe/core/internal/bridgecontract"
	"github.com/hashimthearab/rust-mcbe/core/oepotobarapi"
)

type fakeSharedPlayers struct {
	fakeOePotoBarAPI
	states  chan oepotobarapi.PlayerState
	updates oepotobarapi.PlayerUpdates
}

// SyncPlayers exposes one deterministic account snapshot to the real loopback control handler.
func (api *fakeSharedPlayers) SyncPlayers(state oepotobarapi.PlayerState) oepotobarapi.PlayerUpdates {
	api.states <- state
	return api.updates
}

func TestNearbyPlayerControlExchangesHatsAndClearsWithoutAnAccount(t *testing.T) {
	api := &fakeSharedPlayers{states: make(chan oepotobarapi.PlayerState, 1), updates: oepotobarapi.PlayerUpdates{
		Loadouts: []bridgecontract.OePotoBarRemoteLoadout{{XUID: "11", UUID: "00112233-4455-6677-8899-aabbccddeeff", Revision: 1, Slots: []bridgecontract.OePotoBarCosmeticSlot{{Slot: "head", ItemID: "cinnabar:bunny_ears"}}}},
	}}
	dir, _ := startOePotoBarControl(t, api)
	request, _ := json.Marshal(map[string]any{"jsonrpc": "2.0", "id": 1, "method": bridgecontract.MethodOePotoBarPlayers,
		"params": oepotobarapi.PlayerState{XUIDs: []string{"11"}, Slots: []bridgecontract.OePotoBarCosmeticSlot{{Slot: "head", ItemID: "cinnabar:bunny_ears"}}}})
	payload := exchange(t, dir, request)
	if err := rpcError(t, payload); err != nil {
		t.Fatal(err)
	}
	state := <-api.states
	if len(state.Slots) != 1 || state.Slots[0].ItemID != "cinnabar:bunny_ears" || len(state.XUIDs) != 1 || state.XUIDs[0] != "11" {
		t.Fatal(state)
	}
	var answer struct {
		Result bridgecontract.OePotoBarPlayerUpdates `json:"result"`
	}
	if err := json.Unmarshal(payload, &answer); err != nil {
		t.Fatal(err)
	}
	if len(answer.Result.Loadouts) != 1 || answer.Result.Loadouts[0].Slots[0].ItemID != "cinnabar:bunny_ears" || answer.Result.Emotes == nil || answer.Result.OwnedCosmetics == nil {
		t.Fatalf("updates: %s", payload)
	}
	offline, _ := startOePotoBarControl(t, nil)
	payload = exchange(t, offline, request)
	if err := json.Unmarshal(payload, &answer); err != nil {
		t.Fatal(err)
	}
	if answer.Result.Loadouts == nil || len(answer.Result.Loadouts) != 0 || answer.Result.Emotes == nil || answer.Result.OwnedCosmetics == nil {
		t.Fatalf("offline updates: %s", payload)
	}
}

func TestNearbyPlayerControlForwardsPaidOwnership(t *testing.T) {
	api := &fakeSharedPlayers{states: make(chan oepotobarapi.PlayerState, 1), updates: oepotobarapi.PlayerUpdates{
		OwnershipXUID: "11", OwnedCosmetics: []string{"fixture:paid"},
	}}
	dir, _ := startOePotoBarControl(t, api)
	request, _ := json.Marshal(map[string]any{"jsonrpc": "2.0", "id": 1, "method": bridgecontract.MethodOePotoBarPlayers,
		"params": oepotobarapi.PlayerState{}})
	payload := exchange(t, dir, request)
	var answer struct {
		Result bridgecontract.OePotoBarPlayerUpdates `json:"result"`
	}
	if err := json.Unmarshal(payload, &answer); err != nil {
		t.Fatal(err)
	}
	if answer.Result.OwnershipXUID != "11" || len(answer.Result.OwnedCosmetics) != 1 || answer.Result.OwnedCosmetics[0] != "fixture:paid" {
		t.Fatalf("ownership updates: %s", payload)
	}
}
