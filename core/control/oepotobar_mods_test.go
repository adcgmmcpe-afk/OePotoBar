package control

import (
	"encoding/json"
	"github.com/hashimthearab/rust-mcbe/core/internal/bridgecontract"
	"testing"
)

type fakeMarketplace struct {
	fakeOePotoBarAPI
	library bridgecontract.OePotoBarModLibrary
}

// MarketplaceLibrary supplies one authenticated fixture to the real control handler.
func (api *fakeMarketplace) MarketplaceLibrary() bridgecontract.OePotoBarModLibrary {
	return api.library
}

func TestMarketplaceControlReturnsOnlyCurrentAccountHints(t *testing.T) {
	api := &fakeMarketplace{library: bridgecontract.OePotoBarModLibrary{XUID: "11", Mods: []bridgecontract.OePotoBarModEntry{{Slug: "fixture-mod"}}}}
	dir, _ := startOePotoBarControl(t, api)
	request := []byte(`{"jsonrpc":"2.0","id":1,"method":"oepotobar_mods.v1"}`)
	var answer struct {
		Result bridgecontract.OePotoBarModLibrary `json:"result"`
	}
	if err := json.Unmarshal(exchange(t, dir, request), &answer); err != nil {
		t.Fatal(err)
	}
	if answer.Result.XUID != "11" || len(answer.Result.Mods) != 1 {
		t.Fatal(answer)
	}
	offline, _ := startOePotoBarControl(t, nil)
	if err := json.Unmarshal(exchange(t, offline, request), &answer); err != nil {
		t.Fatal(err)
	}
	if answer.Result.XUID != "" || answer.Result.Mods == nil || len(answer.Result.Mods) != 0 {
		t.Fatal(answer)
	}
}
