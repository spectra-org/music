import QtQuick
import "../../../../modules/music"

// One `music_list` for a spoken page: the kept reply at
// once, asked again when not fresh, after a sync or a reconnect; an
// equal answer is the same object and skipped.
//   kind, args: the list
//   (read) reply, items, head, loaded, error; load()
QtObject {
    id: root

    property string kind: ""
    property var args: ({})

    property var reply: null
    property bool loaded: false
    property string error: ""
    readonly property var items: reply?.items ?? []
    readonly property var head: reply?.head ?? null

    function load(): void {
        if (kind === "")
            return;
        const k = kind;
        const a = JSON.stringify(args);
        Music.list(kind, args, r => {
            if (!root || k !== root.kind || a !== JSON.stringify(root.args))
                return;
            root.loaded = true;
            root.error = r.ok ? "" : (r.error ?? "server");
            if (r.ok && r !== root.reply)
                root.reply = r;
        });
    }
    function reset(): void {
        const c = kind === "" ? null : Music.cached(kind, args);
        if (c !== reply)
            reply = c;
        loaded = c !== null;
        error = "";
        if (kind !== "" && !Music.fresh(kind, args))
            Qt.callLater(load);
    }
    onKindChanged: reset()
    onArgsChanged: reset()
    Component.onCompleted: reset()

    readonly property Connections watch: Connections {
        target: Music
        function onLibraryRevChanged() {
            root.load();
        }
        function onEpochChanged() {
            root.load();
        }
        function onSpokenRevChanged() {
            root.load();
        }
    }
}
