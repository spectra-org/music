pragma ComponentBehavior: Bound

import QtQuick
import "../../../../modules/music"
import "../../../../modules/music/keys.js" as Keymap
import "../.."
import ".."

// The music app's keys: one handler for every place (window, float,
// drawer, dock, widget), from the keymap in keys.js. MusicApp passes it
// every key nothing focused took (handle()): a text field keeps its keys,
// so there only Esc and the Ctrl combos reach here (step() drops the
// rest); rows and grids keep theirs (Enter, the arrows in a grid). Also
// the chord hint (G then …, 1 s) and the cheat sheet (?). Fills the app,
// over everything.
//   app:    the MusicApp
//   pageHost: its MusicPageHost (Ctrl+F, the search field)
//   nowPanel, nowBar: its now playing panel and bar (Ctrl+L)
//   sheetOpen: the cheat sheet shows; pending: (read) a chord's first key
Item {
    id: root

    property var app: null
    property Item pageHost: null
    property Item nowPanel: null
    property Item nowBar: null
    property bool sheetOpen: false
    property string pending: ""
    // M: the volume before muting (memory only).
    property int unmuted: 0

    // A key event: acts and accepts it, or leaves it (then Esc goes on to
    // MusicApp's chain).
    function handle(e: var): void {
        const c = Keymap.combo(e.key, e.text, e.modifiers);
        if (c === "escape" && pending === "" && sheetOpen) {
            sheetOpen = false;
            e.accepted = true;
            return;
        }
        const r = Keymap.step(pending, c, context());
        pending = r.pending;
        if (pending !== "")
            chord.restart();
        if (r.act !== null) {
            Music.keyNav = true;
            run(r.act, r.arg);
        }
        e.accepted = r.eat;
    }

    // Where the focus is: a text field, a grid or shelf (arrow keys).
    function context(): var {
        const f = root.Window.activeFocusItem;
        const field = f !== null && f.cursorPosition !== undefined && f.readOnly !== true;
        let grid = false;
        for (let i = f; i !== null && !grid; i = i.parent)
            grid = i.keyNavigationEnabled === true && i.currentIndex !== undefined;
        return {
            field: field,
            grid: grid
        };
    }

    function run(act: string, arg: var): void {
        const a = app;
        if (act === "toggle")
            Music.playPause();
        else if (act === "next")
            Music.next();
        else if (act === "prev")
            Music.prev();
        else if (act === "seek" && Music.player !== null)
            Music.seek(Music.duration > 0 ? Math.min(Music.duration - 1, Music.position + arg) : Music.position + arg);
        else if (act === "volume")
            Music.setVolume(Music.volume + arg);
        else if (act === "mute")
            mute();
        else if (act === "shuffle")
            Music.setShuffle(!Music.shuffle);
        else if (act === "repeat")
            Music.cycleRepeat();
        else if (act === "autoplay")
            Music.setAutoplay(!Music.autoplay);
        else if (act === "star" && Music.track !== null)
            Music.star(Music.track.id, !Music.isStarred(Music.track), "track");
        else if (act === "side")
            side(arg);
        else if (act === "filter" && !pageHost.focusFilter())
            search();
        else if (act === "search")
            search();
        else if (act === "back")
            a.router.back();
        else if (act === "forward")
            a.router.forward();
        else if (act === "page") {
            const p = a.layout.pages.filter(q => q.shown)[arg - 1];
            if (p)
                a.router.tab(p.id, null);
        } else if (act === "go")
            a.router.tab(arg, null);
        else if (act === "now")
            focusNow();
        else if (act === "look")
            a.lookOpen = !a.lookOpen;
        else if (act === "edit")
            a.editing = !a.editing;
        else if (act === "help")
            sheetOpen = !sheetOpen;
    }

    // M: volume 0, again: back to the volume before (50 % when unknown).
    function mute(): void {
        if (Music.volume > 0) {
            unmuted = Music.volume;
            Music.setVolume(0);
        } else
            Music.setVolume(unmuted > 0 ? unmuted : 50);
    }

    // The global search: its field (on the Search page already: focused).
    function search(): void {
        if (app.router.page.view === "search")
            pageHost.focusFirst();
        else
            app.router.tab("search", null);
    }

    // L and Q: lyrics or the queue, where this layout shows them; again
    // hides them. Compact: the queue sheet, now playing with its lyrics.
    // Wide: lyrics "full" is a page; full-screen now playing switches its
    // tab; the bar look opens it full screen; the panel shows that tab (as
    // the bar's buttons do).
    function side(tab: string): void {
        const a = app;
        const l = a.layout;
        if (a.compact) {
            if (tab === "queue")
                a.queueOpen = !a.queueOpen;
            else if (!a.nowOpen) {
                a.nowOpen = true;
                a.lyricsOpen = true;
            } else
                a.lyricsOpen = !a.lyricsOpen;
        } else if (tab === "lyrics" && l.lyrics === "full") {
            if (a.router.page.view !== "lyrics")
                a.router.go({
                    view: "lyrics"
                });
            else if (!a.router.back())
                a.router.tab(l.pages.find(p => p.shown)?.id ?? "home", null);
        } else if (a.nowOpen) {
            if (a.fullTab === tab)
                a.nowOpen = false;
            else
                a.fullTab = tab;
        } else if (l.nowPlaying === "bar")
            a.openFull(tab);
        else if (l.panel && l.tab === tab)
            a.setLayout("panel", false);
        else
            a.patchLayout({
                panel: true,
                tab: tab
            });
    }

    // Ctrl+L: play/pause (the wide button) of the panel, else its first
    // control (else the bar's); compact or with neither: now playing opens.
    function focusNow(): void {
        const t = nowPanel?.visible ? nowPanel : nowBar?.visible ? nowBar : null;
        const f = t === null ? null : firstFocusable(t, c => c.wide === true) ?? firstFocusable(t, c => true);
        if (f !== null)
            f.forceActiveFocus();
        else if (app.compact)
            app.nowOpen = true;
        else
            app.openFull(app.layout.tab);
    }
    function firstFocusable(item: Item, want: var): Item {
        for (const c of item.children) {
            if (!c.visible || !c.enabled)
                continue;
            if (c.activeFocusOnTab && want(c))
                return c;
            const d = firstFocusable(c, want);
            if (d !== null)
                return d;
        }
        return null;
    }

    Timer {
        id: chord
        interval: Keymap.chordTimeout
        onTriggered: root.pending = ""
    }

    MusicKeyHint {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Look.padding + Look.control.lg
        pending: root.pending
    }
    MusicKeySheet {
        anchors.fill: parent
        shown: root.sheetOpen
        onCloseRequested: root.sheetOpen = false
    }
}
