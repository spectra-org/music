pragma Singleton
pragma ComponentBehavior: Bound

import Quickshell
import Quickshell.Io
import QtQuick
import "layout.js" as L
import "../../core"

// The music app's layout per place: navigation, now playing, edit
// look, lyrics look, pages and their order, per-page options, Home's
// sections. Data only. The config (`state.music.layout`, `state.music.lyrics`,
// and the older `[music] home`, `home_look`) is the starting point; what is
// changed in the app (edit mode, the look menu) is saved per place in
// `$XDG_STATE_HOME/spectra/music/layout.json` and wins over it until Reset.
// Copy config puts the matching `[music.layout]` lines on the clipboard.
// layout.js holds the rules (every value checked).
Singleton {
    id: root

    // Gallery: {place: layout} used as saved layouts, nothing read or
    // written. null = the file.
    property var fake: null
    // The place the open app shows (set by the place hosts).
    property string current: "window"
    // Edit mode is on (one app at a time).
    property bool editing: false

    readonly property var info: Music.info
    readonly property var config: ({
            nav: info.layout?.nav,
            nowPlaying: info.layout?.now_playing,
            edit: info.layout?.edit,
            librarySwitch: info.layout?.library_switch,
            discs: info.layout?.discs,
            panelHead: info.layout?.panel_head,
            spokenPanel: info.layout?.spoken_panel,
            pages: info.layout?.pages,
            sections: info.layout?.home,
            lyrics: info.lyrics?.look,
            home: info.home,
            homeLook: info.home_look
        })

    // place -> saved layout (as read from or written to the file).
    property var saved: ({})
    readonly property var places: fake ?? saved

    // The layout of a place, every value checked.
    function of(place: string): var {
        return L.normalize(places[place] ?? null, config);
    }
    function pageOpts(place: string, page: string): var {
        return L.pageOpts(of(place), page);
    }
    // Replaces a place's layout and saves it.
    function set(place: string, layout: var): void {
        const next = Object.assign({}, places);
        next[place] = layout;
        if (fake !== null)
            fake = next;
        else {
            saved = next;
            saveSoon.restart();
        }
    }
    // One change: f(layout) -> layout (layout.js's helpers).
    function change(place: string, f: var): void {
        set(place, f(of(place)));
    }
    function setKey(place: string, key: string, value: var): void {
        change(place, l => Object.assign({}, l, {
                [key]: value
            }));
    }
    // Back to the config's layout for this place.
    function reset(place: string): void {
        const next = Object.assign({}, places);
        delete next[place];
        if (fake !== null)
            fake = next;
        else {
            saved = next;
            saveSoon.restart();
        }
    }
    function toml(place: string): string {
        return L.toToml(of(place));
    }
    function copyConfig(place: string): void {
        Quickshell.clipboardText = toml(place);
    }

    // Changes for change(): each takes a layout and returns a new one.
    function movePage(l: var, from: int, to: int): var {
        return L.movePage(l, from, to);
    }
    function togglePage(l: var, id: string): var {
        return L.togglePage(l, id);
    }
    function moveSection(l: var, from: int, to: int): var {
        return L.moveSection(l, from, to);
    }
    function removeSection(l: var, id: string): var {
        return L.removeSection(l, id);
    }
    function addSection(l: var, kind: string, extra: var): var {
        return L.addSection(l, kind, extra);
    }
    function patchSection(l: var, id: string, patch: var): var {
        return L.patchSection(l, id, patch);
    }
    function setPageOpt(l: var, page: string, key: string, value: var): var {
        return L.setPageOpt(l, page, key, value);
    }
    function setHomeLook(l: var, look: string): var {
        return L.setHomeLook(l, look);
    }
    function pageOptsOf(l: var, page: string): var {
        return L.pageOpts(l, page);
    }

    // Words and lists for the design.
    readonly property var pageInfo: L.pageInfo
    readonly property var pageFields: L.pageFields
    readonly property var fieldText: L.fieldText
    readonly property var kinds: L.kinds
    readonly property var trackKinds: L.trackKinds
    readonly property var spokenKinds: L.spokenKinds
    readonly property var spokenGroups: L.spokenGroups
    function pageText(id: string): string {
        return L.pageInfo[id]?.text ?? id;
    }
    function pageIcon(id: string): string {
        return L.pageInfo[id]?.icon ?? "circle";
    }

    // --- The file ------------------------------------------------------------

    FileView {
        id: file
        path: root.fake === null ? Paths.stateDir + "/music/layout.json" : ""
        printErrors: false
        blockWrites: root.fake !== null
        // The shell and the music app share it.
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            try {
                const j = JSON.parse(text());
                const p = j && typeof j.places === "object" ? j.places : {};
                // Our own write coming back: nothing changes.
                if (JSON.stringify(p) !== JSON.stringify(root.saved))
                    root.saved = p;
            } catch (e) {
                console.warn("music: layout.json is not valid JSON; using the config's layout");
            }
        }
    }
    Timer {
        id: saveSoon
        interval: 400
        onTriggered: {
            if (root.fake === null)
                file.setText(JSON.stringify({
                    version: 1,
                    places: root.saved
                }, null, 2) + "\n");
        }
    }
}
