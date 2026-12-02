pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// nav "bottom": five slots at the bottom of the compact app (Home,
// Library, Search, Playlists, Queue by default; `slots` in the layout): a
// glyph in a pill (filled for the current one) over its name. Library
// holds Albums, Artists, Songs and Genres as tabs. Set the width.
//   app: the MusicApp
Row {
    id: root

    property var app: null

    readonly property var slots: app?.layout.slots ?? []
    readonly property var library: ["library", "albums", "artists", "songs", "genres"]

    height: MusicLook.bottomBar

    Repeater {
        model: root.slots

        Item {
            id: slot
            required property string modelData
            readonly property string view: root.app?.router.tabView ?? "home"
            readonly property bool on: modelData === "library" ? root.library.includes(view) : view === modelData
            width: root.width / Math.max(1, root.slots.length)
            height: root.height

            Accessible.role: Accessible.Button
            Accessible.name: MusicLayout.pageText(modelData)

            Rectangle {
                id: pill
                anchors.horizontalCenter: parent.horizontalCenter
                y: Look.space.xs
                width: Look.control.lg + Look.space.sm
                height: Look.control.sm
                radius: height / 2
                color: slot.on ? Theme.secondaryContainer : "transparent"

                Icon {
                    anchors.centerIn: parent
                    name: MusicLayout.pageIcon(slot.modelData)
                    size: Look.icon.md
                    filled: slot.on
                    color: slot.on ? Theme.onSecondaryContainer : Theme.onSurfaceVariant
                }
            }
            Label {
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.top: pill.bottom
                anchors.topMargin: Look.space.xs
                role: "caption"
                color: slot.on ? Theme.onSurface : Theme.onSurfaceVariant
                text: MusicLayout.pageText(slot.modelData)
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: root.app.router.tab(slot.modelData, null)
            }
        }
    }
}
