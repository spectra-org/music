import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The app's header row: the page's name (nav "tabs": the tabs instead),
// the search pill (compact: a button), Sync all (sync / stop, a red dot on
// a problem), the look button; the window's own controls without the
// desktop's title bar (179 WC1). Set the width.
//   app:     the MusicApp
//   compact: buttons only (nav "bottom")
Item {
    id: root

    property var app: null
    property bool compact: false

    readonly property bool tabs: !compact && app?.navStyle === "tabs"

    height: Look.control[MusicLook.headerSize]

    // The empty space moves the window when the desktop draws no title
    // bar (179 WC1); in the shell and on Hyprland it does nothing.
    WindowDragArea {
        anchors.fill: parent
    }

    Label {
        visible: !root.tabs
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width - right.width - Look.space.md
        role: "headlineLarge"
        elide: Text.ElideRight
        // In a library picked in the sidebar: its name first.
        text: {
            const v = root.app?.router.tabView ?? "home";
            const s = root.app?.router.stack[0];
            if (!s?.library)
                return MusicLayout.pageText(v);
            return v === "books" || v === "shows" ? (s.name ?? "") : (s.name ?? "") + " · " + MusicLayout.pageText(v);
        }
    }
    MusicTabsNav {
        visible: root.tabs
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width - right.width - Look.space.md
        app: root.app
    }

    Row {
        id: right
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm

        // Sync all: sync, or stop_circle with a turning arc while syncing; a red
        // dot on a problem. A click syncs every account or stops; a right click
        // opens Accounts.
        IconButton {
            id: syncAll
            visible: !Music.hidden && root.app?.router.tabView !== "accounts" && MusicAccounts.list.some(a => a.enabled !== false)
            anchors.verticalCenter: parent.verticalCenter
            size: MusicLook.headerSize
            kind: "tonal"
            icon: MusicAccounts.syncing ? "stop_circle" : "sync"
            accessibleName: (MusicAccounts.syncing ? "Stop the sync" : "Sync all") + (MusicAccounts.note !== "" ? ", " + MusicAccounts.note : "")
            onClicked: MusicAccounts.syncing ? MusicAccounts.stop() : MusicAccounts.syncAll()

            MusicAccountsBadge {}
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.RightButton
                onClicked: root.app.router.tab("accounts", null)
            }
        }
        FieldFrame {
            visible: !root.compact && !root.tabs && !["search", "accounts"].includes(root.app?.router.tabView ?? "")
            anchors.verticalCenter: parent.verticalCenter
            width: Math.max(Look.control.lg * 3, Math.min(Look.fieldWidth, root.width / 2))
            icon: "search"

            Label {
                anchors.verticalCenter: parent.verticalCenter
                role: "input"
                color: Theme.onSurfaceVariant
                text: "Search your library"
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.IBeamCursor
                onClicked: root.app.router.tab("search", null)
            }
        }
        IconButton {
            visible: root.compact || root.tabs
            anchors.verticalCenter: parent.verticalCenter
            size: MusicLook.headerSize
            kind: root.app?.router.tabView === "search" ? "filled" : "tonal"
            icon: "search"
            accessibleName: "Search"
            onClicked: root.app.router.tab("search", null)
        }
        // On the Accounts page: Sync all (Stop while syncing) and Add account
        // instead of the search pill.
        Button {
            visible: root.app?.router.tabView === "accounts" && MusicAccounts.list.some(a => a.enabled !== false)
            anchors.verticalCenter: parent.verticalCenter
            size: MusicLook.headerSize
            kind: "tonal"
            icon: MusicAccounts.syncing ? "stop_circle" : "sync"
            text: root.compact ? "" : MusicAccounts.syncing ? "Stop" : "Sync all"
            onClicked: MusicAccounts.syncing ? MusicAccounts.stop() : MusicAccounts.syncAll()
        }
        Button {
            visible: root.app?.router.tabView === "accounts"
            anchors.verticalCenter: parent.verticalCenter
            size: MusicLook.headerSize
            icon: "add"
            text: root.compact ? "" : "Add account"
            onClicked: root.app.router.tab("accounts", {
                add: true
            })
        }
        IconButton {
            id: look
            anchors.verticalCenter: parent.verticalCenter
            size: MusicLook.headerSize
            kind: root.app?.lookOpen || root.app?.editing ? "filled" : "tonal"
            icon: "dashboard_customize"
            accessibleName: "Layout and look"
            onClicked: root.app.lookOpen = !root.app.lookOpen
        }
        // The window's own minimize, maximize and close (179 WC1): only in
        // the app window without the desktop's title bar; beside a right
        // panel MusicApp puts them in the window's top-right corner.
        WindowControls {
            anchors.verticalCenter: parent.verticalCenter
            visible: shown && (root.app?.sideWidth ?? 0) === 0
            width: visible ? implicitWidth : 0
        }
    }
}
