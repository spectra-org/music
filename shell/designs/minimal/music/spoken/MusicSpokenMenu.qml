pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/spoken.js" as S

// A book's or an episode's menu, opened by a right-click
// or the item's more button: Remove from Continue listening (in progress,
// or opened from a Continue section; an episode removes its show's entry;
// the progress stays), Mark finished, Mark as not started (the progress
// gone), Go to show (an episode, not on its show's page). Fills the app; a
// click outside closes it. Keys: Up/Down, Enter, Esc.
//   app: the MusicApp (spokenMenu {item, from}, spokenMenuAt, router)
Item {
    id: root

    property var app: null
    readonly property var item: app?.spokenMenu?.item ?? null
    readonly property string from: app?.spokenMenu?.from ?? ""
    readonly property string state: S.state(item?.progress ?? null)
    readonly property bool episode: item?.kind === "episode"

    visible: item !== null
    onItemChanged: {
        if (item !== null)
            Qt.callLater(() => {
                menu.current = 0;
                menu.forceActiveFocus();
            });
    }

    function close(): void {
        root.app.spokenMenu = null;
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: root.close()
    }
    CalendarMenu {
        id: menu
        readonly property int pad: Look.padding
        x: Math.max(pad, Math.min(root.width - width - pad, (root.app?.spokenMenuAt.x ?? 0) - width))
        y: (root.app?.spokenMenuAt.y ?? 0) + height > root.height - pad ? Math.max(pad, (root.app?.spokenMenuAt.y ?? 0) - height - Look.control.sm) : (root.app?.spokenMenuAt.y ?? 0)
        width: MusicLook.menuWidth
        items: {
            if (root.item === null)
                return [];
            const l = [];
            if (root.state === "in_progress" || root.from === "continue")
                l.push({
                    key: "hide",
                    text: "Remove from Continue listening",
                    icon: "playlist_remove"
                });
            if (root.state !== "played")
                l.push({
                    key: "finished",
                    text: "Mark finished",
                    icon: "done_all"
                });
            if (root.item.progress)
                l.push({
                    key: "reset",
                    text: "Mark as not started",
                    icon: "restart_alt"
                });
            if (root.episode && root.from !== "show")
                l.push({
                    key: "show",
                    text: "Go to show",
                    icon: "podcasts"
                });
            return l;
        }
        onPicked: key => {
            const it = root.item;
            root.close();
            if (!it)
                return;
            if (key === "hide")
                Music.hideContinue(it.id, null);
            else if (key === "finished")
                Music.markPlayed(it.id, true, null);
            else if (key === "reset")
                Music.resetProgress(it.id, null);
            else if (key === "show")
                root.app.router.openItem(it);
        }
        Keys.onEscapePressed: root.close()
    }
}
