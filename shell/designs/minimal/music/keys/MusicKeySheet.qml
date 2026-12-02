pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music/keys.js" as Keymap
import "../../blocks"
import "../.."
import ".."

// The cheat sheet (? in the music app): every key of the keymap
// (keys.js sheet(), so it never drifts), its groups in columns as the
// width allows ("or" between keys that do the same), over a scrim; a
// click outside, Esc or ? closes it. Fills the app.
//   shown; closeRequested()
Item {
    id: root

    property bool shown: false

    signal closeRequested

    readonly property var groups: Keymap.sheet()
    readonly property int pad: Look.padding
    readonly property int column: MusicLook.keyColumn
    readonly property int columns: Math.max(1, Math.min(groups.length, Math.floor((width - 4 * pad + Look.space.xl) / (column + Look.space.xl))))

    visible: opacity > 0
    opacity: shown ? 1 : 0
    Behavior on opacity {
        SmallAnim {}
    }

    Rectangle {
        anchors.fill: parent
        radius: Look.radiusLarge
        color: Theme.scrim
        opacity: MusicLook.scrim
    }
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: root.closeRequested()
    }

    Surface {
        id: card
        anchors.centerIn: parent
        width: Math.min(root.width - 2 * root.pad, root.columns * root.column + (root.columns - 1) * Look.space.xl + 2 * root.pad)
        height: Math.min(root.height - 2 * root.pad, title.height + Look.space.xs + sub.height + Look.space.lg + flow.implicitHeight + 2 * root.pad)
        radius: Look.radiusLarge
        level: "high"
        floating: true

        MouseArea {
            anchors.fill: parent
        }
        Label {
            id: title
            x: root.pad
            y: root.pad
            role: "headline"
            text: "Keyboard shortcuts"
        }
        Label {
            id: sub
            x: root.pad
            anchors.top: title.bottom
            anchors.topMargin: Look.space.xs
            role: "caption"
            color: Theme.outline
            text: "In a text field only Esc and the Ctrl keys act"
        }
        Flickable {
            id: sheetFlick
            x: root.pad
            anchors.top: sub.bottom
            anchors.topMargin: Look.space.lg
            anchors.bottom: parent.bottom
            anchors.bottomMargin: root.pad
            width: parent.width - 2 * root.pad
            contentHeight: flow.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds

            WheelScroll {
                view: sheetFlick
            }

            Flow {
                id: flow
                width: parent.width
                spacing: Look.space.xl

                Repeater {
                    model: root.groups

                    Column {
                        id: group
                        required property var modelData
                        width: root.column
                        spacing: Look.space.sm

                        Label {
                            role: "label"
                            color: Theme.primary
                            text: group.modelData.title.toUpperCase()
                        }
                        Repeater {
                            model: group.modelData.rows

                            Item {
                                id: row
                                required property var modelData
                                width: root.column
                                height: Math.max(keys.height, text.implicitHeight)

                                Label {
                                    id: text
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - keys.width - Look.space.md
                                    role: "body"
                                    elide: Text.ElideRight
                                    text: row.modelData.text
                                }
                                Row {
                                    id: keys
                                    anchors.right: parent.right
                                    spacing: Look.space.sm

                                    Repeater {
                                        model: row.modelData.keys

                                        Row {
                                            id: alt
                                            required property var modelData
                                            required property int index
                                            spacing: Look.space.sm

                                            Label {
                                                visible: alt.index > 0
                                                anchors.verticalCenter: parent.verticalCenter
                                                role: "caption"
                                                color: Theme.outline
                                                text: "or"
                                            }
                                            MusicKeyCap {
                                                steps: alt.modelData
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
