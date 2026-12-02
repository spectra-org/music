import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The edit bar over the app while editing in place: "Editing
// layout · <page>", a hint, then Copy config (the `[music.layout]` lines
// to the clipboard; "Copied" for a moment), Reset (back to the config's
// layout for this place) and Done. Set the width.
//   app: the MusicApp
Item {
    id: root

    property var app: null
    property bool copied: false

    height: Look.control.lg

    Rectangle {
        id: tag
        anchors.verticalCenter: parent.verticalCenter
        width: tagRow.implicitWidth + 2 * Look.space.lg
        height: Look.control.md
        radius: height / 2
        color: Theme.secondaryContainer

        Row {
            id: tagRow
            anchors.centerIn: parent
            spacing: Look.space.sm

            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: "dashboard_customize"
                size: Look.icon.md
                color: Theme.onSecondaryContainer
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                role: "bodyStrong"
                color: Theme.onSecondaryContainer
                text: "Editing layout · " + MusicLayout.pageText(root.app?.router.tabView ?? "home")
            }
        }
    }
    Label {
        anchors.left: tag.right
        anchors.leftMargin: Look.space.lg
        anchors.right: buttons.left
        anchors.rightMargin: Look.space.lg
        anchors.verticalCenter: parent.verticalCenter
        role: "body"
        color: Theme.onSurfaceVariant
        elide: Text.ElideRight
        text: "Drag sections and pages. ⚙ for options."
    }
    Row {
        id: buttons
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm

        Button {
            kind: "tonal"
            icon: root.copied ? "check" : "content_copy"
            text: root.copied ? "Copied" : "Copy config"
            onClicked: {
                MusicLayout.copyConfig(root.app.place);
                root.copied = true;
                copiedTimer.restart();
            }
        }
        Button {
            kind: "tonal"
            icon: "restart_alt"
            text: "Reset"
            onClicked: MusicLayout.reset(root.app.place)
        }
        Button {
            icon: "check"
            text: "Done"
            onClicked: root.app.editing = false
        }
    }
    Timer {
        id: copiedTimer
        interval: 2000
        onTriggered: root.copied = false
    }
}
