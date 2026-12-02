import QtQuick
import "../../../../core"
import "../../blocks"
import "../.."
import ".."

// One combo or chord as keycaps: a small rounded cap per key, "+"
// between the keys of a combo is left out, a quiet "then" between the
// steps of a chord. From keys.js caps(): [[cap, …], …].
//   steps: the caps
Row {
    id: root

    property var steps: []

    spacing: Look.space.xs

    Repeater {
        model: root.steps

        Row {
            id: step
            required property var modelData
            required property int index
            spacing: Look.space.xs

            Label {
                visible: step.index > 0
                anchors.verticalCenter: parent.verticalCenter
                role: "caption"
                color: Theme.outline
                text: "then"
            }
            Repeater {
                model: step.modelData

                Rectangle {
                    required property string modelData
                    width: Math.max(height, cap.implicitWidth + 2 * Look.space.sm)
                    height: Look.control.sm - Look.space.sm
                    radius: Look.radiusSmall / 2
                    color: Theme.surfaceContainerHighest
                    border.width: Look.stroke.hairline
                    border.color: Theme.outlineVariant

                    Label {
                        id: cap
                        anchors.centerIn: parent
                        role: "label"
                        color: Theme.onSurface
                        text: parent.modelData
                    }
                }
            }
        }
    }
}
