pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// nav "rail" (also the collapsed sidebar): a column of icon buttons for the
// shown pages, the current one filled; at the foot the button that opens
// the sidebar again (when it is the collapsed sidebar). Set the height.
//   app:        the MusicApp
//   expandable: the sidebar's collapsed form (shows the expand button)
Item {
    id: root

    property var app: null
    property bool expandable: false

    width: MusicLook.rail

    Column {
        anchors.horizontalCenter: parent.horizontalCenter
        spacing: Look.space.sm

        Repeater {
            model: (root.app?.layout.pages ?? []).filter(p => p.shown)

            IconButton {
                required property var modelData
                readonly property bool on: root.app?.router.tabView === modelData.id
                size: "lg"
                kind: on ? "filled" : "plain"
                icon: MusicLayout.pageIcon(modelData.id)
                iconFilled: on
                accessibleName: MusicLayout.pageText(modelData.id)
                onClicked: root.app.router.tab(modelData.id, null)
            }
        }
    }

    // The accounts manager, a red dot on a problem.
    IconButton {
        id: accounts
        readonly property bool on: root.app?.router.tabView === "accounts"
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: expand.visible ? expand.top : parent.bottom
        anchors.bottomMargin: Look.space.sm
        size: "lg"
        kind: on ? "filled" : "plain"
        icon: "manage_accounts"
        iconFilled: on
        accessibleName: "Accounts" + (MusicAccounts.note !== "" ? ", " + MusicAccounts.note : "")
        onClicked: root.app.router.tab("accounts", null)

        MusicAccountsBadge {}
    }
    IconButton {
        id: expand
        visible: root.expandable
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        kind: "plain"
        icon: "left_panel_open"
        accessibleName: "Show the sidebar"
        onClicked: root.app.setLayout("collapsed", false)
    }
}
