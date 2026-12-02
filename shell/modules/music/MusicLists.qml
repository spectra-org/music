pragma ComponentBehavior: Bound

import Quickshell
import QtQuick

// The music module's requests: `music_list` with a req (the
// reply goes to its callback; the last good first page of every list is
// kept, the last 200 answered, so a page shows it at once while it asks again;
// a reply equal to the kept one comes back as the kept object, so a page
// can skip it and nothing re-renders; one request per list at a time),
// `music` commands (a callback gets `music_done`), and the cover paths
// that arrive later (`music_cover`, applied in batches). Data only; Music
// owns one.
//   fakeSource: gallery: function(kind, args) -> reply (no daemon)
//   rev:        the library sync the kept replies belong to
//   listed(msg): a good list reply arrived (Music drops its local stars)
// hello():    a (re)connected service
Scope {
    id: root

    property var fakeSource: null
    property real rev: 0

    signal listed(var msg)
    signal hello
    signal raise

    property int reqSeq: 0
    property var pending: ({})
    // key -> the last good reply of that list (first page only), with
    // `rev` (the library sync), `epoch` (the daemon connection) and `used` (when last answered).
    property var lastReplies: ({})
    property int useSeq: 0
    readonly property int keep: 200
    // key -> the callbacks waiting on that list's request in flight.
    property var inflight: ({})
    property int epoch: 0
    // id -> cached cover file, from music_cover pushes.
    property var covers: ({})
    property var coverBatch: ({})

    function keyOf(kind: string, args: var): string {
        return [kind, args?.sort ?? "", args?.id ?? "", args?.query ?? "", args?.genre ?? "", args?.author ?? "", args?.series ?? "", args?.media ?? "", args?.library ?? ""].join("|");
    }
    function cached(kind: string, args: var): var {
        return lastReplies[keyOf(kind, args)] ?? null;
    }
    function fresh(kind: string, args: var): bool {
        const r = cached(kind, args);
        return r !== null && r.rev === rev && r.epoch === epoch;
    }
    // Keeps a good first page. An equal one already kept is returned
    // instead (now fresh); past `keep` lists the least used go.
    function keepReply(key: string, r: var): var {
        const old = lastReplies[key];
        if (old && JSON.stringify([old.items, old.head, old.more, old.title, old.index, old.lyrics]) === JSON.stringify([r.items, r.head, r.more, r.title, r.index, r.lyrics])) {
            old.rev = rev;
            old.epoch = epoch;
            old.used = ++useSeq;
            return old;
        }
        const next = Object.assign({}, lastReplies);
        r.rev = rev;
        r.epoch = epoch;
        r.used = ++useSeq;
        next[key] = r;
        const keys = Object.keys(next);
        if (keys.length > keep + 20) {
            keys.sort((a, b) => next[a].used - next[b].used);
            for (const k of keys.slice(0, keys.length - keep))
                delete next[k];
        }
        lastReplies = next;
        return r;
    }
    // Asks for a list unless it is kept from this sync and connection or
    // already asked for (e.g. an album under the pointer).
    function prefetch(kind: string, args: var): void {
        if (!fresh(kind, args) && inflight[keyOf(kind, args)] === undefined)
            list(kind, args, null);
    }

    // Asks for a list (kinds: docs/protocol.md `music_list`). cb(reply):
    // {ok, error, kind, title, head, items, more, index, lyrics}. No daemon:
    // error "offline"; no answer in 30 s: "timeout". A first page asked for
    // while the same is in flight waits for that answer.
    function list(kind: string, args: var, cb: var): string {
        const req = "m" + (++reqSeq);
        const first = !((args?.offset ?? 0) > 0);
        const key = keyOf(kind, args);
        const remember = r => {
            if (first && r.ok)
                r = root.keepReply(key, r);
            cb?.(r);
        };
        if (fakeSource !== null) {
            const r = fakeSource(kind, args ?? {});
            Qt.callLater(() => remember(Object.assign({
                    req: req,
                    ok: true,
                    error: null,
                    kind: kind
                }, r)));
            return req;
        }
        if (!MusicLink.connected) {
            MusicLink.ensure();
            Qt.callLater(() => cb?.({
                    req: req,
                    ok: false,
                    error: "offline",
                    kind: kind,
                    items: []
                }));
            return req;
        }
        if (first && inflight[key] !== undefined) {
            inflight[key].push(remember);
            return req;
        }
        let done = remember;
        if (first) {
            inflight[key] = [];
            done = r => {
                const waiting = root.inflight[key] ?? [];
                delete root.inflight[key];
                remember(r);
                for (const w of waiting)
                    w(r);
            };
        }
        pending[req] = {
            cb: done,
            at: Date.now()
        };
        const msg = {
            type: "music_list",
            req: req,
            kind: kind
        };
        for (const k in args ?? {})
            msg[k] = args[k];
        MusicLink.send(msg);
        sweep.start();
        return req;
    }

    // A player or queue command; cb (optional) gets the music_done reply.
    function act(action: string, args: var, cb: var): void {
        if (fakeSource !== null)
            return;
        const msg = {
            type: "music",
            action: action
        };
        for (const k in args ?? {})
            msg[k] = args[k];
        if (cb) {
            const req = "m" + (++reqSeq);
            msg.req = req;
            if (!MusicLink.connected) {
                MusicLink.ensure();
                Qt.callLater(() => cb({
                        req: req,
                        ok: false,
                        error: "offline"
                    }));
                return;
            }
            pending[req] = {
                cb: cb,
                at: Date.now()
            };
            sweep.start();
        } else if (!MusicLink.connected) {
            MusicLink.ensure();
        }
        MusicLink.send(msg);
    }

    function answer(msg: var): void {
        const p = pending[msg.req];
        if (!p)
            return;
        delete pending[msg.req];
        if (msg.items === undefined && msg.type === "music_result")
            msg.items = [];
        if (msg.ok && Array.isArray(msg.items))
            listed(msg);
        p.cb?.(msg);
    }
    function failAll(): void {
        const all = pending;
        pending = {};
        inflight = {};
        for (const k in all)
            all[k].cb?.({
                req: k,
                ok: false,
                error: "offline",
                items: []
            });
    }

    Timer {
        id: sweep
        interval: 5000
        repeat: true
        onTriggered: {
            const old = Date.now() - 30000;
            let left = false;
            for (const k in root.pending) {
                if (root.pending[k].at < old)
                    root.answer({
                        req: k,
                        ok: false,
                        error: "timeout",
                        items: []
                    });
                else
                    left = true;
            }
            if (!left)
                stop();
        }
    }
    Timer {
        id: coverFlush
        interval: 50
        onTriggered: {
            const batch = root.coverBatch;
            root.coverBatch = {};
            root.covers = Object.assign({}, root.covers, batch);
        }
    }
    Connections {
        target: MusicLink

        function onMusicResult(msg) {
            root.answer(msg);
        }
        function onMusicDone(msg) {
            root.answer(msg);
        }
        function onMusicCover(msg) {
            if (!msg.id || !msg.path)
                return;
            root.coverBatch[msg.id] = msg.path;
            if (!coverFlush.running)
                coverFlush.start();
        }
        function onConnectedChanged() {
            if (!MusicLink.connected)
                root.failAll();
        }
        function onHello() {
            root.epoch++;
            root.hello();
        }
        function onMusicRaise() {
            root.raise();
        }
    }
}
