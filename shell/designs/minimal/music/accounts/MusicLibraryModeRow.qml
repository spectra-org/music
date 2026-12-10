import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// One library of an account: its kind's glyph, its name (a dot when
// the app set its mode), what it holds, and the three-way switch Mixed
// (in the merged pages) | Apart (its own sidebar section) | Hidden
// (never synced or listed). Hidden ones are dimmed. A pick shows at
// once; the service's state confirms it, a refusal puts the old mode
// back.
//   account: the account's name
//   library: a `state.music.accounts[].libraries` entry
Item {
    id: root

    property string account: ""
    property var library: null

    readonly property var modes: ["mixed", "apart", "hidden"]
    readonly property string served: MusicAccounts.libraryMode(library)
    // The mode picked and not yet in the state ("" none).
    property string pending: ""
    readonly property string mode: pending !== "" ? pending : served
    onServedChanged: if (served === pending)
        pending = ""

    function pick(m: string): void {
        if (m === mode)
            return;
        pending = m;
        MusicAccounts.setLibrary(account, library?.id ?? "", m, r => {
            if (!r.ok && root.pending === m)
                root.pending = "";
        });
    }

    height: Look.control.lg

    Icon {
        id: glyph
        anchors.verticalCenter: parent.verticalCenter
        name: root.library?.media === "podcast" ? "podcasts" : "auto_stories"
        size: Look.icon.md
        color: root.mode === "hidden" ? Theme.outline : Theme.onSurfaceVariant
    }
    Column {
        anchors.left: glyph.right
        anchors.leftMargin: Look.space.md
        anchors.right: seg.left
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter

        Row {
            spacing: Look.space.sm

            Label {
                role: "bodyStrong"
                color: root.mode === "hidden" ? Theme.outline : Theme.onSurface
                text: root.library?.name ?? ""
            }
            Rectangle {
                visible: root.library?.changed === true
                anchors.verticalCenter: parent.verticalCenter
                width: Look.space.sm
                height: width
                radius: width / 2
                color: Theme.yellow
            }
        }
        Label {
            role: "caption"
            color: Theme.onSurfaceVariant
            text: (root.library?.media === "podcast" ? "Podcasts" : "Audiobooks") + ({
                    mixed: "",
                    apart: " · own sidebar section",
                    hidden: " · not synced or listed"
                })[root.mode] + (root.library?.changed ? " · set here" : "")
        }
    }
    Segmented {
        id: seg
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        interactive: true
        tabStop: true
        options: [
            {
                icon: "",
                text: "Mixed"
            },
            {
                icon: "",
                text: "Apart"
            },
            {
                icon: "",
                text: "Hidden"
            }
        ]
        current: root.modes.indexOf(root.mode)
        onPicked: i => root.pick(root.modes[i])
    }
}
