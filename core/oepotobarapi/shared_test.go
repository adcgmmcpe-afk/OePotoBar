package oepotobarapi

import (
	"testing"

	"github.com/hashimthearab/rust-mcbe/core/internal/bridgecontract"
)

func TestJoinedOutfitsKeepBothServicesItems(t *testing.T) {
	slot := func(slot, item string) bridgecontract.OePotoBarCosmeticSlot {
		return bridgecontract.OePotoBarCosmeticSlot{Slot: slot, ItemID: item}
	}
	account := []bridgecontract.OePotoBarRemoteLoadout{{XUID: "2", Revision: 5, Slots: []bridgecontract.OePotoBarCosmeticSlot{slot("head", "cinnabar:crown"), slot("pet", "cinnabar:triple_t")}}}
	own := []bridgecontract.OePotoBarRemoteLoadout{
		{XUID: "2", Revision: 7, Slots: []bridgecontract.OePotoBarCosmeticSlot{slot("pet", "oepotobar:hamster")}},
		{XUID: "1", Revision: 1, Slots: []bridgecontract.OePotoBarCosmeticSlot{slot("pet", "oepotobar:hamster")}},
	}
	joined := joinLoadouts(account, own)
	if len(joined) != 2 || joined[0].XUID != "1" || joined[1].Revision != 7 || len(joined[1].Slots) != 2 ||
		joined[1].Slots[0].ItemID != "cinnabar:crown" || joined[1].Slots[1].ItemID != "oepotobar:hamster" {
		t.Fatalf("joined outfits: %+v", joined)
	}
}
