import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The Accounts row pinned to the sidebar's foot: the page's
// glyph and name, and its state at the end: "1 problem" in the error
// colour, a turning arc while any account syncs, "Offline" when
// none answers; nothing while all is well. A click opens the page.
//   app: the MusicApp
MusicSidebarRow {
    id: root

    property var app: null

    readonly property bool problem: MusicAccounts.problems.length > 0

    page: ({
            id: "accounts",
            shown: true
        })
    current: app?.router.tabView === "accounts"
    Accessible.name: "Accounts" + (MusicAccounts.note !== "" ? ", " + MusicAccounts.note : "")
    onClicked: app.router.tab("accounts", null)

    Label {
        visible: root.problem || (MusicAccounts.offline && !MusicAccounts.syncing)
        anchors.right: parent.right
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        role: "caption"
        color: root.problem ? Theme.error : Theme.onSurfaceVariant
        text: MusicAccounts.note
    }
    // A turning arc while syncing (not a sync glyph).
    Ring {
        id: spin
        visible: !root.problem && MusicAccounts.syncing
        anchors.right: parent.right
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        size: Look.icon.md
        thickness: Look.stroke.ring
        value: 0.3
        track: "transparent"

        RotationAnimator on rotation {
            running: spin.visible && Music.fakeInfo === null
            from: 0
            to: 360
            duration: 1400
            loops: Animation.Infinite
        }
    }
}
