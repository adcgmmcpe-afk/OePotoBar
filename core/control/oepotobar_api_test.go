package control

import (
	"context"
	"encoding/json"
	"strings"
	"testing"

	"github.com/hashimthearab/rust-mcbe/core/internal/bridgecontract"
	"github.com/hashimthearab/rust-mcbe/core/oepotobarapi"
)

type fakeOePotoBarAPI struct {
	configs      chan oepotobarapi.Config
	lookups      chan []string
	answer       []string
	uuidLookups  chan []string
	uuidAnswer   []string
	contributors []string
	unverified   []string
	err          error
	limit        int
}

// LookupLimit supplies the fallback wire batch size for the test API.
func (api *fakeOePotoBarAPI) LookupLimit() int {
	if api.limit > 0 {
		return api.limit
	}
	return bridgecontract.OePotoBarAPIMaxLookupXUIDs
}

// CacheTTLMS supplies the fallback lifetime used by the test API.
func (api *fakeOePotoBarAPI) CacheTTLMS() int64 { return bridgecontract.OePotoBarAPICacheTTLMS }

func (api *fakeOePotoBarAPI) Configure(config oepotobarapi.Config) { api.configs <- config }

func (api *fakeOePotoBarAPI) Lookup(_ context.Context, xuids, uuids []string) (oepotobarapi.LookupResult, error) {
	api.lookups <- xuids
	if api.uuidLookups != nil {
		api.uuidLookups <- uuids
	}
	return oepotobarapi.LookupResult{OePotoBar: api.answer, OePotoBarUUIDs: api.uuidAnswer, Contributors: api.contributors, Unverified: api.unverified}, api.err
}

func startOePotoBarControl(t *testing.T, api OePotoBarAPI) (string, *Server) {
	t.Helper()
	dir := t.TempDir()
	server, err := Start(dir, NewStore())
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = server.Close() })
	if api != nil {
		server.SetOePotoBarAPI(api)
	}
	return dir, server
}

func rpcError(t *testing.T, payload []byte) *responseError {
	t.Helper()
	var answer struct {
		Error *responseError `json:"error"`
	}
	if err := json.Unmarshal(payload, &answer); err != nil {
		t.Fatal(err)
	}
	return answer.Error
}

func TestOePotoBarConfigurationReachesTheConnection(t *testing.T) {
	api := &fakeOePotoBarAPI{configs: make(chan oepotobarapi.Config, 1)}
	dir, _ := startOePotoBarControl(t, api)
	payload := exchange(t, dir, []byte(`{"jsonrpc":"2.0","id":1,"method":"oepotobar_api.v1","params":{"client_version":"0.1.18","client_build":42,"channel":"beta","visible":false}}`))
	if err := rpcError(t, payload); err != nil {
		t.Fatalf("configuration rejected: %s", payload)
	}
	if got := <-api.configs; got != (oepotobarapi.Config{ClientVersion: "0.1.18", ClientBuild: 42, Channel: "beta", Visible: false}) {
		t.Fatalf("config = %+v", got)
	}
	payload = exchange(t, dir, []byte(`{"jsonrpc":"2.0","id":1,"method":"oepotobar_api.v1","params":{"client_version":"0.1.18","channel":"beta","visible":true,"server":"islands","placed":true}}`))
	if err := rpcError(t, payload); err != nil {
		t.Fatalf("played server rejected: %s", payload)
	}
	if got := <-api.configs; got.Server != "islands" || !got.Placed {
		t.Fatalf("played server = %+v", got)
	}
	for _, params := range []string{
		`{"client_version":"0.1.18","channel":"beta","visible":true,"server":"play.example.org"}`,
		`{"client_version":"0.1.18","channel":"beta"}`,
		`{"client_version":"","channel":"beta","visible":true}`,
		`{"client_version":"0.1.18","channel":"beta","visible":true,"extra":1}`,
		`{"client_version":"` + strings.Repeat("9", 65) + `","channel":"beta","visible":true}`,
		`{"client_version":"0.1.18+42","channel":"beta","visible":true}`,
		`{"client_version":"0.1.18","channel":"canary","visible":true}`,
	} {
		payload := exchange(t, dir, []byte(`{"jsonrpc":"2.0","id":2,"method":"oepotobar_api.v1","params":`+params+`}`))
		if err := rpcError(t, payload); err == nil || err.Code != -32602 {
			t.Fatalf("malformed configuration accepted: %s", payload)
		}
	}
}

func TestOePotoBarConfigurationIsAcceptedWithoutAConnection(t *testing.T) {
	dir, _ := startOePotoBarControl(t, nil)
	payload := exchange(t, dir, []byte(`{"jsonrpc":"2.0","id":1,"method":"oepotobar_api.v1","params":{"client_version":"0.1.18","channel":"beta","visible":true}}`))
	if err := rpcError(t, payload); err != nil {
		t.Fatalf("offline configuration rejected: %s", payload)
	}
}

func TestOePotoBarLookupForwardsValidBatches(t *testing.T) {
	api := &fakeOePotoBarAPI{lookups: make(chan []string, 1), answer: []string{"22"}}
	dir, _ := startOePotoBarControl(t, api)
	payload := exchange(t, dir, []byte(`{"jsonrpc":"2.0","id":1,"method":"oepotobar_lookup.v1","params":{"xuids":["11","22"]}}`))
	var answer struct {
		Result oepotobarLookupResultV1 `json:"result"`
	}
	if err := json.Unmarshal(payload, &answer); err != nil || len(answer.Result.OePotoBar) != 1 || answer.Result.OePotoBar[0] != "22" {
		t.Fatalf("lookup: %s", payload)
	}
	if got := <-api.lookups; len(got) != 2 {
		t.Fatalf("forwarded %v", got)
	}
	for _, params := range []string{`{}`, `{"xuids":["x"]}`, `{"xuids":["1"],"extra":true}`} {
		payload := exchange(t, dir, []byte(`{"jsonrpc":"2.0","id":2,"method":"oepotobar_lookup.v1","params":`+params+`}`))
		if err := rpcError(t, payload); err == nil || err.Code != -32602 {
			t.Fatalf("malformed lookup accepted: %s", payload)
		}
	}
}

// The roster worker can resolve a prefix without marking unasked XUIDs negative.
func TestOePotoBarLookupReportsOnlyTheNegotiatedPrefix(t *testing.T) {
	api := &fakeOePotoBarAPI{lookups: make(chan []string, 1), answer: []string{"11"}, limit: 1}
	dir, _ := startOePotoBarControl(t, api)
	payload := exchange(t, dir, []byte(`{"jsonrpc":"2.0","id":1,"method":"oepotobar_lookup.v1","params":{"xuids":["11","22"]}}`))
	var answer struct {
		Result oepotobarLookupResultV1 `json:"result"`
	}
	if err := json.Unmarshal(payload, &answer); err != nil {
		t.Fatal(err)
	}
	if len(answer.Result.Resolved) != 1 || answer.Result.Resolved[0] != "11" || answer.Result.CacheTTLMS != api.CacheTTLMS() {
		t.Fatalf("lookup: %s", payload)
	}
	if got := <-api.lookups; len(got) != 1 {
		t.Fatal(got)
	}
}

func TestOePotoBarLookupFailuresKeepTheirMeaning(t *testing.T) {
	dir, _ := startOePotoBarControl(t, nil)
	request := []byte(`{"jsonrpc":"2.0","id":1,"method":"oepotobar_lookup.v1","params":{"xuids":["1"]}}`)
	if err := rpcError(t, exchange(t, dir, request)); err == nil || err.Code != codeServiceFailed {
		t.Fatalf("lookup without a connection: %+v", err)
	}
	limited := &fakeOePotoBarAPI{lookups: make(chan []string, 1), err: oepotobarapi.ErrRateLimited}
	dir, _ = startOePotoBarControl(t, limited)
	if err := rpcError(t, exchange(t, dir, request)); err == nil || err.Code != codeRateLimited {
		t.Fatalf("rate-limited lookup: %+v", err)
	}
}

func TestOePotoBarReleaseAppearsInEvents(t *testing.T) {
	store := NewStore()
	if store.Events().OePotoBarRelease != nil {
		t.Fatal("release before any announcement")
	}
	release := OePotoBarReleaseV1{Channel: "beta", Version: "0.1.19", Build: 42, PublishedAt: "2026-10-13T00:00:00.000Z"}
	store.ObserveOePotoBarRelease(release)
	if got := store.Events().OePotoBarRelease; got == nil || *got != release {
		t.Fatalf("release = %+v", got)
	}
	store.ObserveOePotoBarServers(7)
	if got := store.Events().OePotoBarServersRevision; got != 7 {
		t.Fatalf("server directory revision = %d", got)
	}
}

// Mixed rosters reach the API with both arrays, and UUID matches come back separately.
func TestOePotoBarLookupPassesUUIDsThrough(t *testing.T) {
	uuid := "00112233-4455-6677-8899-aabbccddeeff"
	api := &fakeOePotoBarAPI{lookups: make(chan []string, 1), uuidLookups: make(chan []string, 1), uuidAnswer: []string{uuid}, contributors: []string{uuid}, unverified: []string{uuid}}
	dir, _ := startOePotoBarControl(t, api)
	payload := exchange(t, dir, []byte(`{"jsonrpc":"2.0","id":1,"method":"oepotobar_lookup.v1","params":{"xuids":["11"],"uuids":["`+uuid+`"]}}`))
	var answer struct {
		Result oepotobarLookupResultV1 `json:"result"`
	}
	if err := json.Unmarshal(payload, &answer); err != nil || len(answer.Result.OePotoBarUUIDs) != 1 || answer.Result.OePotoBarUUIDs[0] != uuid ||
		len(answer.Result.ResolvedUUIDs) != 1 || answer.Result.ResolvedUUIDs[0] != uuid || len(answer.Result.Resolved) != 1 {
		t.Fatalf("lookup: %s", payload)
	}
	if len(answer.Result.Contributors) != 1 || answer.Result.Contributors[0] != uuid {
		t.Fatalf("contributors: %s", payload)
	}
	if len(answer.Result.Unverified) != 1 || answer.Result.Unverified[0] != uuid {
		t.Fatalf("unverified: %s", payload)
	}
	if got := <-api.lookups; len(got) != 1 || got[0] != "11" {
		t.Fatalf("forwarded XUIDs %v", got)
	}
	if got := <-api.uuidLookups; len(got) != 1 || got[0] != uuid {
		t.Fatalf("forwarded UUIDs %v", got)
	}
	for _, params := range []string{`{"uuids":[]}`, `{"uuids":["00112233-4455-6677-8899-AABBCCDDEEFF"]}`} {
		payload := exchange(t, dir, []byte(`{"jsonrpc":"2.0","id":2,"method":"oepotobar_lookup.v1","params":`+params+`}`))
		if err := rpcError(t, payload); err == nil || err.Code != -32602 {
			t.Fatalf("malformed lookup accepted: %s", payload)
		}
	}
}
