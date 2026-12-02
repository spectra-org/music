pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// nav "sidebar": a card with the pages (glyph and name) on top, the
// Podcasts and Audiobooks groups and "Your playlists" under them; at the
// foot the button that collapses it to the rail (remembered) and edit
// layout. Editing: every page with a drag handle and an eye, hidden ones
// included (dimmed); Playlists is then a page row too. Set the height.
//   app: the MusicApp
Surface {
    id: root

    property var app: null
    property real dpr: 1

    readonly property bool editing: app?.editing === true && app?.layout.edit === "inplace"
    readonly property var pages: (app?.layout.pages ?? []).filter(p => editing || (p.shown && p.id !== "playlists"))
    // Drag: from and to, as indices into `pages` (-1: none).
    property int dragFrom: -1
    property int dragTo: -1
    readonly property real step: Look.control.md + Look.space.xs / 2

    // Moves within the shown list map to the full page list.
    function move(from: int, to: int): void {
        const all = app.layout.pages.map(p => p.id);
        app.changeLayout(l => MusicLayout.movePage(l, all.indexOf(pages[from].id), all.indexOf(pages[to].id)));
    }

    width: MusicLook.sidebar
    radius: Look.radiusInside(Look.radiusLarge)
    level: "high"
    bordered: false

    Column {
        id: list
        x: Look.space.sm
        y: Look.space.sm
        width: parent.width - 2 * Look.space.sm
        spacing: Look.space.xs / 2

        Repeater {
            model: root.pages

            MusicSidebarRow {
                id: prow
                required property var modelData
                required property int index
                width: list.width
                page: modelData
                editing: root.editing
                current: !root.editing && root.app?.router.tabView === modelData.id
                opacity: root.dragFrom === index ? Look.stateLayer.disabled : (modelData.shown ? 1 : Look.stateLayer.disabled)
                onClicked: root.app.router.tab(modelData.id, null)
                onEyeClicked: root.app.changeLayout(l => MusicLayout.togglePage(l, prow.modelData.id))

                Connections {
                    target: prow.handleArea
                    function onPressed() {
                        root.dragFrom = prow.index;
                        root.dragTo = prow.index;
                    }
                    function onPositionChanged(m) {
                        if (root.dragFrom < 0)
                            return;
                        const p = prow.handleArea.mapToItem(list, m.x, m.y);
                        root.dragTo = Math.max(0, Math.min(root.pages.length - 1, Math.floor(p.y / root.step)));
                    }
                    function onReleased() {
                        if (root.dragFrom >= 0 && root.dragTo >= 0)
                            root.move(root.dragFrom, root.dragTo);
                        root.dragFrom = -1;
                        root.dragTo = -1;
                    }
                }
            }
        }
    }
    // Where the dragged page lands.
    Rectangle {
        visible: root.dragFrom >= 0 && root.dragTo !== root.dragFrom
        x: list.x + Look.space.sm
        y: list.y + (root.dragTo + (root.dragTo > root.dragFrom ? 1 : 0)) * root.step - height / 2
        width: list.width - 2 * Look.space.sm
        height: Look.stroke.ring
        radius: height / 2
        color: Theme.primary
    }

    // Podcasts and Audiobooks, when an account serves them.
    MusicSpokenNav {
        id: spokenNav
        x: list.x
        y: list.y + list.height
        width: list.width
        app: root.app
    }

    // Where the playlists start (their section header draws the hairline).
    Item {
        id: rule
        y: spokenNav.y + spokenNav.height
        // A section coming or going: what follows slides.
        Behavior on y {
            SmallAnim {}
        }
    }

    MusicPlaylistsNav {
        x: Look.space.sm
        anchors.top: rule.bottom
        anchors.bottom: accountsRule.top
        anchors.bottomMargin: Look.space.xs
        width: parent.width - 2 * Look.space.sm
        app: root.app
        dpr: root.dpr
    }

    // The hairline between the playlists and Accounts.
    Rectangle {
        id: accountsRule
        x: 2 * Look.space.sm
        anchors.bottom: accountsRow.top
        anchors.bottomMargin: Look.space.xs
        width: parent.width - 4 * Look.space.sm
        height: accountsRow.visible ? Look.stroke.hairline : 0
        color: Theme.outlineVariant
    }
    // The accounts manager, pinned above the foot.
    MusicAccountsNavRow {
        id: accountsRow
        visible: !root.editing
        x: Look.space.sm
        anchors.bottom: foot.top
        width: parent.width - 2 * Look.space.sm
        height: visible ? Look.control.md : 0
        app: root.app
    }

    Item {
        id: foot
        anchors.bottom: parent.bottom
        width: parent.width
        height: Look.control.md + Look.space.sm

        IconButton {
            x: Look.space.sm
            anchors.verticalCenter: parent.verticalCenter
            kind: "plain"
            icon: "left_panel_close"
            accessibleName: "Collapse the sidebar"
            onClicked: root.app.setLayout("collapsed", true)
        }
        IconButton {
            anchors.right: parent.right
            anchors.rightMargin: Look.space.sm
            anchors.verticalCenter: parent.verticalCenter
            kind: root.app?.editing ? "filled" : "plain"
            icon: "dashboard_customize"
            accessibleName: root.app?.editing ? "Done editing the layout" : "Edit the layout"
            onClicked: root.app.editing = !root.app.editing
        }
    }
}
