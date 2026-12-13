pragma Singleton
pragma ComponentBehavior: Bound

import Quickshell
import QtQuick
import "music.js" as Words

// The music app's data, no visuals. The music service (through MusicLink)
// owns the player, queue and library; this holds the config, the player
// state (position extrapolated), list replies, the queue and pending stars.
// Titles are never logged; while `hidden` the design shows no titles or covers.
Singleton {
    id: root

    // Equal to the daemon's default, used without one.
    readonly property var defaultInfo: Words.defaultInfo
    // Gallery only: a fixed state.music, a list source
    // (function(kind, args) -> reply) and a fixed clock (unix ms).
    property var fakeInfo: null
    property var fakeSource: null
    property real fakeClock: 0
    // The monitors of the widget place, which only Spectra knows (its roles);
    // set by the design from the daemon's state.music.
    property var hostMonitors: null

    readonly property var info: fakeInfo ?? MusicLink.state?.music ?? defaultInfo
    readonly property bool enabled: info.enable === true
    readonly property string place: ["window", "float", "drawer", "dock", "widget"].includes(info.place) ? info.place : "window"
    // With place "window": float | tile | rules.
    readonly property string windowMode: ["float", "tile", "rules"].includes(info.window) ? info.window : "float"
    // With place "window": closing hides the window ("hide", the app keeps
    // running) or ends the app ("quit").
    readonly property string closeMode: info.close === "quit" ? "quit" : "hide"
    // With place "window": the title bar (179 WC1), AppWindow's decorations.
    readonly property string decorations: ["app", "system", "none"].includes(info.decorations) ? info.decorations : "auto"
    // A shuffle button in the playback controls (S, the queue header and the
    // page buttons shuffle anyway).
    readonly property bool shuffleButton: info.shuffle_button === true
    readonly property string spot: info.position ?? "right"
    // The screen edge of drawer and dock: a corner goes to its side.
    readonly property string edge: spot.endsWith("left") ? "left" : spot.endsWith("right") ? "right" : spot === "top" || spot === "bottom" ? spot : "right"
    // "no_service" (spectra-music not running) | off | no_account |
    // connecting | ok | offline | error
    readonly property string status: fakeInfo !== null ? (info.status ?? "off") : MusicLink.state === null ? (MusicLink.starting ? "connecting" : "no_service") : (info.status ?? "off")
    readonly property string error: info.error ?? ""
    // The player (mpv) is not running: why; "" while it is fine.
    readonly property string playerError: info.error === "player" ? (info.player_error ?? "start") : ""
    readonly property string playerErrorText: ({
            not_found: "Can't play: mpv not found",
            start: "Can't play: mpv could not be started",
            no_ipc: "Can't play: mpv did not answer",
            crashed: "The player stopped; restarting it"
        })[playerError] ?? (playerError !== "" ? "Can't play" : "")
    // The local library store.
    // Every account: name, kind, status, media kinds, features. The app shows
    // a feature only where some account has it.
    readonly property var accounts: info.accounts ?? []
    function offers(feature: string): bool {
        return accounts.length === 0 || accounts.some(a => (a.features ?? []).includes(feature));
    }
    readonly property var library: info.library ?? defaultInfo.library
    readonly property string libraryStatus: library.status ?? "never"
    readonly property real libraryRev: library.synced_at ?? 0
    // Podcasts and audiobooks: the explicit filter (`explicit` hide|show),
    // what passes it per kind, the separate libraries (spaces); `rev` bumps
    // when the filter changes (spoken lists are asked again).
    readonly property var spokenInfo: info.spoken ?? ({})
    readonly property real spokenRev: spokenInfo.rev ?? 0
    readonly property bool explicitShown: spokenInfo.explicit === "show"
    function setExplicit(show: bool): void {
        act("explicit", {
            mode: show ? "show" : "hide"
        }, null);
    }
    // What a spoken section switches between: the merged
    // libraries (id "", named after the library when there is one, else
    // Books / Shows) while something passes there, then each space.
    function spaceOptions(media: string): var {
        const main = [];
        for (const a of accounts) {
            for (const l of (a.libraries ?? [])) {
                if (l.media === media && !l.hidden && !l.separate)
                    main.push(l.name);
            }
        }
        const fallback = media === "podcast" ? "Shows" : "Books";
        const head = serves(media) ? [
            {
                id: "",
                name: main.length === 1 ? main[0] : fallback
            }
        ] : [];
        return head.concat(spaces(media).map(s => ({
                    id: s.id,
                    name: s.name
                })));
    }
    // Spaces of a kind with something in them.
    function spaces(media: string): var {
        return (spokenInfo.spaces ?? []).filter(s => s.media === media && (s.count ?? 0) > 0);
    }
    readonly property bool syncing: libraryStatus === "syncing"
    readonly property bool stored: (library.albums ?? 0) > 0 || libraryRev > 0
    // The library can be shown: connected (a player error only stops
    // playback), or with a stored copy while offline or refused.
    readonly property bool libraryOk: status === "ok" || (status === "error" && playerError !== "") || (stored && ["connecting", "offline", "error"].includes(status))
    readonly property string libraryHint: syncing ? "Syncing library…" : status === "offline" && stored ? "Offline: stored library" : status === "error" && playerError === "" && stored ? "Server error: stored library" : ""

    // The keyboard is in use in the library (tiles show their selection).
    property bool keyNav: false
    readonly property bool hidden: info.hidden === true
    readonly property var player: info.player ?? null
    readonly property var track: player?.track ?? null
    readonly property bool playing: player?.playing === true
    readonly property int volume: player?.volume ?? 100
    readonly property bool shuffle: player?.shuffle === true
    // Autoplay: similar music after the queue (the queue toggle).
    readonly property bool autoplay: info.autoplay?.on !== false
    readonly property string repeat: ["all", "one"].includes(player?.repeat) ? player.repeat : "off"
    readonly property real duration: player?.duration ?? track?.duration ?? 0

    // --- Position ------------------------------------------------------------

    property real clock: Date.now()
    readonly property real now: fakeClock > 0 ? fakeClock : clock
    Timer {
        interval: 250
        repeat: true
        running: root.playing && root.fakeClock === 0
        onTriggered: root.clock = Date.now()
    }
    // Seconds, extrapolated from position at position_at while playing.
    readonly property real position: {
        const p = player;
        if (!p)
            return 0;
        let s = p.position ?? 0;
        if (p.playing && p.position_at > 0)
            s += Math.max(0, (now - p.position_at) / 1000);
        return duration > 0 ? Math.min(duration, s) : s;
    }

    // --- Lists, covers, stars -----------------------------------------------

    readonly property MusicLists lists: MusicLists {
        fakeSource: root.fakeSource
        rev: root.libraryRev + root.spokenRev
        onListed: msg => root.dropStars(msg)
        onHello: {
            root.refreshQueue();
            root.preload();
        }
        // MPRIS Raise: the library on the focused monitor. With place "window"
        // the shell passes it on to the app process, which ignores its own copy.
        onRaise: {
            if (!root.app)
                root.openPanel(root.focusedScreen());
        }
    }
    readonly property int epoch: lists.epoch
    function list(kind: string, args: var, cb: var): string {
        return lists.list(kind, args, cb);
    }
    function act(action: string, args: var, cb: var): void {
        lists.act(action, args, cb);
    }
    function cached(kind: string, args: var): var {
        return lists.cached(kind, args);
    }
    function fresh(kind: string, args: var): bool {
        return lists.fresh(kind, args);
    }
    function prefetch(kind: string, args: var): void {
        lists.prefetch(kind, args);
    }

    // The cover file of an item ("" while it is fetched or hidden). A track
    // also takes its album's.
    function coverOf(item: var): string {
        if (!item || hidden)
            return "";
        const c = lists.covers;
        return item.cover || c[item.id] || (item.album_id ? c[item.album_id] : "") || "";
    }

    // id -> starred, set here until the next list or state says otherwise.
    property var stars: ({})
    function isStarred(item: var): bool {
        if (!item)
            return false;
        const s = stars[item.id];
        return s === undefined ? item.starred === true : s;
    }
    // kind: "track" | "album" | "artist".
    function star(id: string, on: bool, kind: string): void {
        const next = Object.assign({}, stars);
        next[id] = on;
        stars = next;
        act("star", {
            id: id,
            on: on,
            kind: ["album", "artist"].includes(kind) ? kind : "track"
        }, null);
    }
    function dropStars(msg: var): void {
        if (Object.keys(stars).length === 0)
            return;
        const next = Object.assign({}, stars);
        for (const it of msg.items)
            delete next[it.id];
        if (msg.head)
            delete next[msg.head.id];
        stars = next;
    }

    // Home and the first Albums page are asked for as soon as the library
    // can be shown and after each sync.
    readonly property int albumsPage: 60
    function preload(): void {
        if (fakeSource !== null || !enabled || !libraryOk || !MusicLink.connected)
            return;
        if (!fresh("albums", {
            sort: "newest"
        }))
            list("albums", {
                sort: "newest",
                offset: 0,
                size: albumsPage
            }, null);
    }
    onLibraryOkChanged: preload()
    onLibraryRevChanged: preload()

    // --- Queue ---------------------------------------------------------------

    property var queue: []
    property int queueIndex: player?.index ?? -1
    readonly property int queueRev: player?.queue_rev ?? -1
    readonly property var upNext: queueIndex >= 0 ? queue.slice(queueIndex + 1) : queue
    // Entries after the current one, without autoplay's suggestions.
    readonly property int autoCount: queue.filter(t => t.auto === true).length
    readonly property int upCount: player ? Math.max(0, (player.count ?? queue.length) - (player.index ?? 0) - 1 - autoCount) : 0
    onQueueRevChanged: refreshQueue()
    function refreshQueue(): void {
        if (player === null) {
            queue = [];
            return;
        }
        list("queue", {}, r => {
            if (!r.ok)
                return;
            root.queue = r.items ?? [];
            root.queueIndex = r.index ?? root.player?.index ?? -1;
        });
    }
    onPlayerChanged: {
        if (player === null)
            queue = [];
        else if (player.index !== undefined)
            queueIndex = player.index;
    }

    // --- Podcasts and audiobooks --------------------------------------------

    // What plays when it is a book or an episode: chapters, skips.
    readonly property MusicSpoken spoken: MusicSpoken {
        track: root.track
        position: root.position
        duration: root.duration
        lister: root.fakeSource !== null || MusicLink.connected ? (k, a, cb) => root.list(k, a, cb) : null
        cached: (k, a) => root.cached(k, a)
    }
    // An account serves this media kind ("podcast", "audiobook").
    // An account serves the kind and something of it passes the filter in
    // the merged pages (an older service sends no counts).
    function serves(media: string): bool {
        if (!accounts.some(a => (a.media ?? []).includes(media)))
            return false;
        if (!spokenInfo.explicit)
            return true;
        return (media === "podcast" ? spokenInfo.shows : spokenInfo.books) > 0;
    }
    function skipBack(): void {
        act("skip_back", {}, null);
    }
    function skipForward(): void {
        act("skip_forward", {}, null);
    }
    // dir: +1 next, -1 previous (this one's start when some seconds in).
    function chapterStep(dir: int): void {
        act("chapter", {
            value: dir
        }, null);
    }
    function chapterJump(index: int): void {
        act("chapter", {
            index: index
        }, null);
    }
    // A book or an episode marked played (or not), at the provider.
    function markPlayed(id: string, on: bool, cb: var): void {
        act("mark_played", {
            id: id,
            on: on
        }, cb);
    }
    // Out of continue listening (progress kept; an episode
    // takes its show's entry), back to not started, a show's order
    // ("oldest" | "newest"; "" = the other one).
    function hideContinue(id: string, cb: var): void {
        act("continue_hide", {
            id: id
        }, cb);
    }
    function resetProgress(id: string, cb: var): void {
        act("progress_reset", {
            id: id
        }, cb);
    }
    function setPodcastOrder(id: string, mode: string, cb: var): void {
        act("podcast_order", mode === "" ? {
            id: id
        } : {
            id: id,
            mode: mode
        }, cb);
    }
    // A series' order by hand (key: its id, or
    // "name:<name>"; ids: its books in order, [] = back to the inferred
    // order), and that order written to the server as places 1, 2, 3 ….
    function setSeriesOrder(key: string, ids: var, cb: var): void {
        act("series_order", {
            id: key,
            items: ids
        }, cb);
    }
    function saveSeriesOrder(key: string, cb: var): void {
        act("series_save", {
            id: key
        }, cb);
    }
    // Plays one book or episode (from where it was).
    function playSpoken(id: string): void {
        playingFrom = null;
        act("play", {
            items: [id]
        }, null);
    }

    // --- Commands ------------------------------------------------------------

    // Where this shell last started the queue from ({kind, id}; null: a
    // list of tracks), e.g. the sidebar marks the playing playlist.
    property var playingFrom: null
    function play(ids: var, start: int): void {
        playFrom(ids, start, null);
    }
    function playFrom(ids: var, start: int, from: var): void {
        playingFrom = from;
        act("play", {
            items: ids,
            start: start
        }, null);
    }
    function playWhole(kind: string, id: string, shuffled: bool): void {
        if (!["album", "playlist", "artist"].includes(kind))
            return;
        playingFrom = {
            kind: kind,
            id: id
        };
        const a = {};
        a[kind] = id;
        if (shuffled)
            a.shuffle = true;
        act("play", a, null);
    }
    function playAlbum(id: string, shuffled: bool): void {
        playWhole("album", id, shuffled);
    }
    function playPlaylist(id: string, shuffled: bool): void {
        playWhole("playlist", id, shuffled);
    }
    function playArtist(id: string, shuffled: bool): void {
        playWhole("artist", id, shuffled);
    }
    // A whole album, playlist or artist into the queue (after: play next).
    function queueAddWhole(kind: string, id: string, after: bool): void {
        if (!["album", "playlist", "artist"].includes(kind))
            return;
        const a = {};
        a[kind] = id;
        if (after)
            a.next = true;
        act("queue_add", a, null);
    }
    function stop(): void {
        act("stop", {}, null);
    }
    function playPause(): void {
        act("toggle", {}, null);
    }
    function next(): void {
        act("next", {}, null);
    }
    function prev(): void {
        act("prev", {}, null);
    }
    function seek(seconds: real): void {
        act("seek", {
            position: Math.max(0, seconds)
        }, null);
    }
    function setVolume(v: int): void {
        act("volume", {
            value: Math.max(0, Math.min(100, Math.round(v)))
        }, null);
    }
    function setShuffle(on: bool): void {
        act("shuffle", {
            on: on
        }, null);
    }
    // off -> all -> one -> off
    function cycleRepeat(): void {
        act("repeat", {
            mode: repeat === "off" ? "all" : repeat === "all" ? "one" : "off"
        }, null);
    }
    function jump(index: int): void {
        act("jump", {
            index: index
        }, null);
    }
    function queueAdd(ids: var, after: bool): void {
        act("queue_add", after ? {
            items: ids,
            next: true
        } : {
            items: ids
        }, null);
    }
    function queueRemove(index: int): void {
        act("queue_remove", {
            index: index
        }, null);
    }
    function queueMove(from: int, to: int): void {
        if (from !== to)
            act("queue_move", {
                from: from,
                to: to
            }, null);
    }
    function queueClear(): void {
        act("queue_clear", {}, null);
    }
    function setAutoplay(on: bool): void {
        act("autoplay", {
            on: on
        }, null);
    }
    // An instant mix of a track, album, artist or playlist: replaces
    // the queue and plays.
    function mix(kind: string, id: string): void {
        playingFrom = null;
        act("mix", {
            id: id,
            kind: kind
        }, null);
    }

    // --- Words (music.js) ----------------------------------------------------

    function fmt(sec: real): string {
        return Words.fmt(sec);
    }
    function fmtLong(sec: real): string {
        return Words.fmtLong(sec);
    }
    function errorText(kind: string): string {
        return Words.errorText(kind);
    }
    function shelfTitle(shelf: string): string {
        return Words.shelfTitle(shelf);
    }
    function shelfTag(shelf: string): string {
        return Words.shelfTag(shelf);
    }
    readonly property var sorts: Words.sorts
    function sameId(a: var, b: var): bool {
        return Words.sameId(a, b);
    }

    // --- Where it shows (MusicPlace) ---------------------------------------

    MusicPlace {
        id: where
        place: root.place
        enabled: root.enabled
        monitors: root.hostMonitors ?? root.info.monitors ?? []
    }
    // This is the music app process, not the shell.
    readonly property bool app: where.app
    // The screen the library is open on ("" = closed); with place
    // "widget": the widget on that screen has the keyboard.
    property alias openOn: where.openOn
    // Place "window": bring the open window here / toggle it.
    signal windowRaise
    signal windowToggle
    Connections {
        target: where
        function onWindowRaise() {
            root.windowRaise();
        }
        function onWindowToggle() {
            root.windowToggle();
        }
    }
    function focusedScreen(): string {
        return where.focusedScreen();
    }
    function widgetOn(name: string): bool {
        return where.widgetOn(name);
    }
    function openPanel(screen: string): void {
        where.openPanel(screen);
    }
    function closePanel(): void {
        where.closePanel();
    }
    function togglePanel(screen: string): void {
        where.togglePanel(screen);
    }
}
