pragma Singleton
pragma ComponentBehavior: Bound

import Quickshell
import QtQuick

// Lyrics of the own player's track. Data only. Asked for (`music_list` kind
// `lyrics`) when the track changes, kept per track (none remembered too).
// `state.music.lyrics`: enable, online, look (the app's look menu may
// differ, MusicLayout), offset_ms (already applied to the start times).
// Nothing while hidden (sharing) or off. Lyrics text is never logged.
//   status: off | hidden | idle (nothing playing) | loading | none |
//           plain | synced
//   lines:  [{start (ms, the daemon applied offset_ms; null in plain), text}]
//   index:  the current line (synced; -1 before the first)
//   line:   its text ("" when none)
Singleton {
    id: root

    readonly property var info: Music.info.lyrics ?? null
    readonly property bool enabled: info?.enable !== false
    readonly property int offset: info?.offset_ms ?? 0
    readonly property string configLook: ["cover", "full", "strip"].includes(info?.look) ? info.look : "cover"

    // track id -> {lyrics (or null), failed}
    property var byId: ({})
    property var order: []
    readonly property string trackId: Music.track?.id ?? ""
    readonly property var entry: byId[trackId] ?? null
    readonly property var lyrics: !enabled || Music.hidden ? null : entry?.lyrics ?? null

    readonly property string status: !enabled ? "off" : Music.hidden ? "hidden" : trackId === "" ? "idle" : entry === null ? "loading" : lyrics === null || (lyrics.lines ?? []).length === 0 ? "none" : lyrics.synced ? "synced" : "plain"
    readonly property bool synced: status === "synced"
    readonly property string source: lyrics?.source ?? ""
    readonly property var lines: (lyrics?.lines ?? []).map(l => ({
                start: synced && l.start !== null && l.start !== undefined ? l.start : null,
                text: l.text ?? ""
            }))

    // Start times with gaps filled (a line without one keeps the one
    // before), then the last line whose start has passed.
    readonly property var starts: {
        let prev = 0;
        return lines.map(l => (prev = l.start ?? prev));
    }
    readonly property real positionMs: Music.position * 1000
    readonly property int index: {
        if (!synced)
            return -1;
        let lo = 0, hi = starts.length;
        while (lo < hi) {
            const mid = (lo + hi) >> 1;
            if (starts[mid] <= positionMs)
                lo = mid + 1;
            else
                hi = mid;
        }
        return lo - 1;
    }
    readonly property string line: index >= 0 ? (lines[index]?.text ?? "") : ""

    function store(id: string, value: var): void {
        const next = Object.assign({}, byId);
        next[id] = value;
        let o = order.filter(x => x !== id).concat([id]);
        // Keep the last 60 tracks.
        while (o.length > 60)
            delete next[o.shift()];
        order = o;
        byId = next;
    }
    function fetch(): void {
        const id = trackId;
        if (!enabled || Music.hidden || id === "" || byId[id] !== undefined)
            return;
        Music.list("lyrics", {
            id: id
        }, r => {
            // None (ok, lyrics null): remembered. An error (a source
            // failed, nothing cached): shown as none, asked again on the
            // next connection.
            root.store(id, {
                lyrics: r.ok ? (r.lyrics ?? null) : null,
                failed: !r.ok
            });
        });
    }
    function forgetFailed(): void {
        const next = {};
        for (const k in byId) {
            if (!byId[k].failed)
                next[k] = byId[k];
        }
        byId = next;
        fetch();
    }

    onTrackIdChanged: fetch()
    onEnabledChanged: fetch()
    Connections {
        target: Music
        function onHiddenChanged() {
            root.fetch();
        }
        function onEpochChanged() {
            root.forgetFailed();
        }
    }
    // A change of `online` may find lyrics that were missing.
    property bool online: info?.online === true
    onOnlineChanged: {
        byId = {};
        order = [];
        fetch();
    }
}
