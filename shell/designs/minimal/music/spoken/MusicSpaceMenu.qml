pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// A spoken section's library menu, opened from its header
// ("HÖRBÜCHER ⌄"): the libraries, a
// check on the shown one. Fills the app; a click outside closes it. Keys:
// Up/Down, Enter, Esc (the app's goOut closes it too).
//   app: the MusicApp (spaceMenu, spaceMenuAt)
Item {
    id: root

    property var app: null
    readonly property string media: app?.spaceMenu ?? ""

    visible: media !== ""
    onMediaChanged: {
        if (media !== "")
            Qt.callLater(() => {
                menu.current = Math.max(0, menu.items.findIndex(i => i.checked));
                menu.forceActiveFocus();
            });
    }

    MusicSpaces {
        id: spaces
        app: root.app
    }
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: root.app.spaceMenu = ""
    }
    CalendarMenu {
        id: menu
        readonly property int pad: Look.padding
        readonly property string shown: root.media !== "" ? spaces.pick(root.media).id : ""
        x: Math.max(pad, Math.min(root.width - width - pad, root.app?.spaceMenuAt.x ?? 0))
        y: Math.max(pad, Math.min(root.height - height - pad, root.app?.spaceMenuAt.y ?? 0))
        width: MusicLook.menuWidth
        items: root.media === "" ? [] : Music.spaceOptions(root.media).map(o => ({
                    key: o.id,
                    text: o.name,
                    icon: root.media === "podcast" ? "podcasts" : "menu_book",
                    checked: o.id === shown
                }))
        onPicked: key => {
            const m = root.media;
            root.app.spaceMenu = "";
            if (m !== "")
                spaces.choose(m, key);
        }
        Keys.onEscapePressed: root.app.spaceMenu = ""
    }
}
