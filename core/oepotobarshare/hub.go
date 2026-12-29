package oepotobarshare

import (
	"crypto/md5"
	"encoding/json"
	"maps"
	"regexp"
	"sync"

	"github.com/google/uuid"

	"github.com/hashimthearab/rust-mcbe/core/oepotobarapi"
)

const maxSlots = 16

var (
	slotPattern = regexp.MustCompile(`^[a-z0-9_.-]{1,48}$`)
	// itemPattern admits only this client's own items; the catalog API relays its own.
	itemPattern = regexp.MustCompile(`^` + regexp.QuoteMeta(oepotobarapi.BuiltinNamespace) + `[a-z0-9_./-]{1,100}$`)
)

// message is the union of the client messages this service understands.
type message struct {
	Type     string             `json:"type"`
	Visible  bool               `json:"visible"`
	Revision uint64             `json:"revision"`
	Slots    map[string]*string `json:"slots"`
	XUIDs    *[]string          `json:"xuids"`
	UUIDs    *[]string          `json:"uuids"`
}

// session is one authenticated socket. The hub's mutex guards its state.
type session struct {
	xuid, uuid string
	visible    bool
	revision   uint64
	slots      map[string]string
	watched    map[string]struct{}

	out      chan []byte
	overflow chan struct{}
	once     sync.Once
}

func newSession(xuid string, visible bool) *session {
	return &session{xuid: xuid, uuid: playerUUID(xuid), visible: visible,
		out: make(chan []byte, queuedFrames), overflow: make(chan struct{})}
}

// queue never blocks the hub; a full queue ends the session instead.
func (s *session) queue(frame []byte) {
	select {
	case s.out <- frame:
	default:
		s.once.Do(func() { close(s.overflow) })
	}
}

// hub indexes sessions by account and by the identities they watch.
type hub struct {
	mu       sync.Mutex
	count    int
	accounts map[string][]*session            // XUID → sockets, oldest first
	uuids    map[string]string                // UUID → XUID of connected accounts
	watchers map[string]map[*session]struct{} // XUID or UUID → watching sockets
}

func newHub() *hub {
	return &hub{accounts: map[string][]*session{}, uuids: map[string]string{}, watchers: map[string]map[*session]struct{}{}}
}

func (h *hub) join(s *session) bool {
	h.mu.Lock()
	defer h.mu.Unlock()
	if h.count >= maxSessions || len(h.accounts[s.xuid]) >= maxAccountSessions {
		return false
	}
	h.count++
	h.accounts[s.xuid] = append(h.accounts[s.xuid], s)
	h.uuids[s.uuid] = s.xuid
	return true
}

func (h *hub) leave(s *session) {
	h.mu.Lock()
	defer h.mu.Unlock()
	h.count--
	h.watch(s, nil)
	before := h.worn(s.xuid)
	var rest []*session
	for _, other := range h.accounts[s.xuid] {
		if other != s {
			rest = append(rest, other)
		}
	}
	if len(rest) == 0 {
		delete(h.accounts, s.xuid)
		delete(h.uuids, s.uuid)
	} else {
		h.accounts[s.xuid] = rest
	}
	h.announce(s, before)
}

func (h *hub) receive(s *session, m message) {
	h.mu.Lock()
	defer h.mu.Unlock()
	before := h.worn(s.xuid)
	switch m.Type {
	case "visibility":
		s.visible = m.Visible
	case "loadout":
		slots, ok := admitted(m.Slots)
		if !ok || m.Revision < s.revision {
			return
		}
		s.revision, s.slots = m.Revision, slots
	case "emote_state":
		if m.XUIDs == nil && m.UUIDs == nil {
			return
		}
		h.subscribe(s, m)
		return
	default:
		return
	}
	h.announce(s, before)
}

// subscribe replaces the watch list and answers with what the new identities wear.
func (h *hub) subscribe(s *session, m message) {
	var xuids, uuids []string
	if m.XUIDs != nil {
		xuids = *m.XUIDs
	}
	if m.UUIDs != nil {
		uuids = *m.UUIDs
	}
	if len(xuids)+len(uuids) != 0 && !oepotobarapi.ValidLookup(xuids, uuids) {
		return
	}
	previous := s.watched
	h.watch(s, append(append([]string{}, xuids...), uuids...))
	for id := range s.watched {
		if _, known := previous[id]; known {
			continue
		}
		xuid := id
		if owner, ok := h.uuids[id]; ok {
			xuid = owner
		}
		if worn := h.worn(xuid); worn != nil && len(worn.slots) != 0 {
			s.queue(worn.frame(worn.slots))
		}
	}
}

// watch replaces s in the identity index.
func (h *hub) watch(s *session, ids []string) {
	for id := range s.watched {
		delete(h.watchers[id], s)
		if len(h.watchers[id]) == 0 {
			delete(h.watchers, id)
		}
	}
	s.watched = make(map[string]struct{}, len(ids))
	for _, id := range ids {
		s.watched[id] = struct{}{}
		if h.watchers[id] == nil {
			h.watchers[id] = map[*session]struct{}{}
		}
		h.watchers[id][s] = struct{}{}
	}
}

// outfit is what one account shows at a revision.
type outfit struct {
	xuid, uuid string
	revision   uint64
	slots      map[string]string
}

// worn returns the newest visible loadout of an account, or nil when it shows none.
func (h *hub) worn(xuid string) *outfit {
	var newest *session
	for _, s := range h.accounts[xuid] {
		if s.visible && s.revision != 0 && (newest == nil || s.revision >= newest.revision) {
			newest = s
		}
	}
	if newest == nil {
		return nil
	}
	return &outfit{xuid: newest.xuid, uuid: newest.uuid, revision: newest.revision, slots: newest.slots}
}

// announce tells watchers when the account's outfit differs from before.
func (h *hub) announce(s *session, before *outfit) {
	after := h.worn(s.xuid)
	var old, now map[string]string
	if before != nil {
		old = before.slots
	}
	if after != nil {
		now = after.slots
	}
	if maps.Equal(old, now) {
		return
	}
	// A client ignores older revisions, so a withdrawal repeats the one it removes.
	shown := outfit{xuid: s.xuid, uuid: s.uuid}
	for _, state := range []*outfit{before, after} {
		if state != nil {
			shown.revision = max(shown.revision, state.revision)
		}
	}
	frame := shown.frame(now)
	told := map[*session]struct{}{}
	for _, id := range []string{s.xuid, s.uuid} {
		for watcher := range h.watchers[id] {
			if _, done := told[watcher]; !done {
				told[watcher] = struct{}{}
				watcher.queue(frame)
			}
		}
	}
}

// frame encodes the outfit as the API's loadout message.
func (o *outfit) frame(slots map[string]string) []byte {
	if slots == nil {
		slots = map[string]string{}
	}
	frame, _ := json.Marshal(struct {
		Type     string            `json:"type"`
		XUID     string            `json:"xuid"`
		UUID     string            `json:"uuid"`
		Revision uint64            `json:"revision"`
		Slots    map[string]string `json:"slots"`
	}{"loadout", o.xuid, o.uuid, o.revision, slots})
	return frame
}

// admitted keeps this client's items and refuses malformed or oversized selections.
func admitted(slots map[string]*string) (map[string]string, bool) {
	if len(slots) > maxSlots {
		return nil, false
	}
	result := map[string]string{}
	for slot, item := range slots {
		if item == nil {
			continue
		}
		if !slotPattern.MatchString(slot) || !itemPattern.MatchString(*item) {
			return nil, false
		}
		result[slot] = *item
	}
	return result, true
}

// playerUUID is the version 3 UUID Bedrock servers give an account.
func playerUUID(xuid string) string {
	id := uuid.UUID(md5.Sum([]byte("pocket-auth-1-xuid:" + xuid)))
	id[6] = id[6]&0x0f | 0x30
	id[8] = id[8]&0x3f | 0x80
	return id.String()
}
