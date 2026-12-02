pragma Singleton
pragma ComponentBehavior: Bound

import Quickshell
import Quickshell.Io
import QtQuick
import "../../core"

// The music app's recent searches: newest first, at
// most 50, each once (case ignored). A search is remembered when it is
// run with Enter or a result is opened, not per keystroke; never while
// `state.music.hidden` (sharing) or with `[music.search] history = false`
// (`state.music.search.history`; missing: on). Kept in
// `$XDG_STATE_HOME/spectra/music/search.json` (`{"version":1,"items":[...]}`),
// watched, so the shell and the app process share it. Data only.
Singleton {
    id: root

    // Gallery: the items, nothing read or written. null = the file.
    property var fake: null
    readonly property int max: 50
    readonly property bool enabled: Music.info.search?.history !== false
    property var saved: []
    readonly property var items: !enabled ? [] : fake ?? saved

    function set(list: var): void {
        if (fake !== null)
            fake = list;
        else {
            saved = list;
            saveSoon.restart();
        }
    }
    function add(query: string): void {
        const q = query.trim();
        if (q === "" || !enabled || Music.hidden)
            return;
        const low = q.toLowerCase();
        set([q].concat(items.filter(s => s.toLowerCase() !== low)).slice(0, max));
    }
    function remove(query: string): void {
        set(items.filter(s => s !== query));
    }
    function clear(): void {
        set([]);
    }

    FileView {
        id: file
        path: root.fake === null ? Paths.stateDir + "/music/search.json" : ""
        printErrors: false
        blockWrites: root.fake !== null
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            try {
                const j = JSON.parse(text());
                root.saved = Array.isArray(j?.items) ? j.items.filter(s => typeof s === "string" && s.trim() !== "").slice(0, root.max) : [];
            } catch (e) {
                console.warn("music: search.json is not valid JSON; starting a new history");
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
                    items: root.saved
                }, null, 2) + "\n");
        }
    }
}
