import QtQuick
import "../../../../modules/music"

// What a Home section shows: asks the daemon for its source and
// keeps the reply (a kept reply shows at once; asked again after a sync or
// reconnect). Sources: recent, newest, frequent, starred, random (albums
// by that sort), playlist (its tracks), genre (its albums), top_artists,
// recent_songs, top_songs (tracks by date added, by play count),
// continue_books, continue_episodes (`continue`).
//   section: the section ({kind, count, source})
//   (read) items, head, loading, error, all (where "All" goes)
QtObject {
    id: root

    property var section: null

    readonly property string kind: section?.kind ?? ""
    readonly property int count: section?.count ?? 20
    readonly property var ask: {
        const k = kind;
        if (["recent", "newest", "frequent", "starred", "random"].includes(k))
            return {
                kind: "albums",
                args: {
                    sort: k,
                    offset: 0,
                    size: count
                }
            };
        if (k === "playlist")
            return {
                kind: "playlist",
                args: {
                    id: section?.source ?? ""
                }
            };
        if (k === "genre")
            return {
                kind: "albums",
                args: {
                    genre: section?.source ?? "",
                    sort: "newest",
                    offset: 0,
                    size: count
                }
            };
        if (k === "top_artists")
            return {
                kind: "artists",
                args: {
                    sort: "frequent",
                    size: count
                }
            };
        if (k === "recent_songs")
            return {
                kind: "songs",
                args: {
                    sort: "newest",
                    offset: 0,
                    size: count
                }
            };
        if (k === "top_songs")
            return {
                kind: "songs",
                args: {
                    sort: "frequent",
                    offset: 0,
                    size: count
                }
            };
        if (k === "continue_books")
            return {
                kind: "continue",
                args: {
                    media: "audiobook",
                    size: count
                }
            };
        if (k === "continue_episodes")
            return {
                kind: "continue",
                args: {
                    media: "podcast",
                    size: count
                }
            };
        return null;
    }
    // Where "All" goes: a router page.
    readonly property var all: {
        const k = kind;
        if (["recent", "newest", "frequent", "starred", "random"].includes(k))
            return {
                view: "albums",
                sort: k
            };
        if (k === "playlist")
            return {
                view: "playlist",
                id: section?.source ?? "",
                name: section?.sourceName ?? ""
            };
        if (k === "genre")
            return {
                view: "genre",
                id: section?.source ?? "",
                name: section?.sourceName ?? ""
            };
        if (k === "top_artists")
            return {
                view: "artists"
            };
        if (k === "continue_books")
            return {
                view: "books",
                sort: "recent"
            };
        if (k === "continue_episodes")
            return {
                view: "episodes"
            };
        return {
            view: "songs",
            sort: k === "top_songs" ? "frequent" : "newest"
        };
    }

    // The kept reply at once, then a changed answer (an equal one is the
    // same object and skipped, so the section does not re-render).
    property var shown: null
    readonly property var items: (shown?.items ?? []).slice(0, count)
    readonly property var head: shown?.head ?? null
    property bool loading: false
    property string error: ""

    function load(): void {
        if (ask === null || (kind === "playlist" || kind === "genre") && (section?.source ?? "") === "")
            return;
        const a = ask;
        loading = true;
        Music.list(a.kind, a.args, r => {
            if (!root || a !== root.ask)
                return;
            root.loading = false;
            root.error = r.ok ? "" : (r.error ?? "server");
            if (r.ok && r !== root.shown)
                root.shown = r;
        });
    }
    function reset(): void {
        const c = ask === null ? null : Music.cached(ask.kind, ask.args);
        if (c !== shown)
            shown = c;
        error = "";
        if (ask !== null && !Music.fresh(ask.kind, ask.args))
            soon.restart();
    }
    onAskChanged: reset()
    Component.onCompleted: reset()

    readonly property Timer soon: Timer {
        interval: 0
        onTriggered: root.load()
    }
    readonly property Connections watch: Connections {
        target: Music
        function onLibraryRevChanged() {
            root.load();
        }
        function onEpochChanged() {
            root.load();
        }
        // Continue listening moved (removed, reset, finished).
        function onSpokenRevChanged() {
            if (root.kind === "continue_books" || root.kind === "continue_episodes")
                root.load();
        }
    }
}
