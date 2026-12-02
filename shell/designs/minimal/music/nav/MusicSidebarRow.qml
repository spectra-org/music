import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// A page in the sidebar: its glyph and name, the current one
// tinted. Editing: a drag handle at the start and an eye at the end
// (a hidden page stays listed, dimmed, until shown again).
//   page:     {id, shown, text?, icon?} (text, icon: a space's own)
//   current:  the page shown now
//   badge:    a count at the end ("3 new")
//   editing:  handle and eye
//   handleArea: (read) the handle's MouseArea (the sidebar drags)
//   clicked(), eyeClicked()
ListRow {
    id: row

    property var page: null
    property bool current: false
    property bool editing: false
    readonly property alias handleArea: grip
    property string badge: ""

    signal eyeClicked

    height: Look.control.md
    radius: Look.radiusFull
    selected: current
    opacity: page?.shown === false ? Look.stateLayer.disabled : 1
    Accessible.name: page?.text ?? MusicLayout.pageText(page?.id ?? "")

    Icon {
        id: handle
        visible: row.editing
        x: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        name: "drag_indicator"
        size: Look.icon.md
        color: Theme.outline

        MouseArea {
            id: grip
            anchors.fill: parent
            anchors.margins: -Look.space.xs
            cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
            preventStealing: true
        }
    }
    Icon {
        id: glyph
        x: row.editing ? handle.x + handle.width + Look.space.sm : Look.space.lg
        anchors.verticalCenter: parent.verticalCenter
        name: row.page?.icon ?? MusicLayout.pageIcon(row.page?.id ?? "")
        size: Look.icon.md
        filled: row.current
        color: row.fg
    }
    Label {
        anchors.left: glyph.right
        anchors.leftMargin: Look.space.md
        anchors.right: eye.visible ? eye.left : badgeLabel.visible ? badgeLabel.left : parent.right
        anchors.rightMargin: badgeLabel.visible ? Look.space.sm : 0
        anchors.verticalCenter: parent.verticalCenter
        role: "bodyStrong"
        color: row.fg
        elide: Text.ElideRight
        text: row.page?.text ?? MusicLayout.pageText(row.page?.id ?? "")
    }
    // The count as a primary pill.
    Rectangle {
        id: badgeLabel
        visible: row.badge !== "" && !row.editing
        anchors.right: parent.right
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(height, badgeText.implicitWidth + Look.space.sm * 2)
        height: Look.control.sm - Look.space.sm
        radius: Look.radiusFull
        color: Theme.primary

        Label {
            id: badgeText
            anchors.centerIn: parent
            role: "caption"
            color: Theme.onPrimary
            text: row.badge
        }
    }
    IconButton {
        id: eye
        visible: row.editing
        anchors.right: parent.right
        anchors.rightMargin: Look.space.xs
        anchors.verticalCenter: parent.verticalCenter
        size: "sm"
        kind: "plain"
        icon: row.page?.shown === false ? "visibility_off" : "visibility"
        accessibleName: row.page?.shown === false ? "Show this page" : "Hide this page"
        onClicked: row.eyeClicked()
    }
}
