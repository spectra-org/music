import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The look menu: every open look switchable live, saved with this
// place's layout: navigation (sidebar, rail, tabs, bottom), now playing
// (panel, bar, bar + panel; the panel's title with bar + panel), what
// books and episodes list (chapters, + up next), lyrics (cover, full,
// strip), Home (shelves
// or grids), the edit look (in place, sheet), album discs (headers,
// compact), the spoken libraries (menu, switch; only with two or more);
// then "Edit layout", Copy config and Reset.
//   app: the MusicApp
Surface {
    id: root

    property var app: null

    readonly property var l: app?.layout ?? ({})
    readonly property bool homeGrid: (l.home ?? []).some(s => s.look === "grid") && !(l.home ?? []).some(s => s.look === "shelf")

    width: MusicLook.optionsWidth + Look.space.xxl
    height: col.implicitHeight + 2 * Look.padding
    radius: Look.radiusNormal
    level: "high"
    floating: true

    // Clicks inside stay inside.
    MouseArea {
        anchors.fill: parent
    }

    Column {
        id: col
        x: Look.padding
        y: Look.padding
        width: parent.width - 2 * Look.padding
        spacing: Look.space.md

        Label {
            role: "title"
            text: "Layout and look"
        }
        MusicLayoutChoice {
            width: parent.width
            app: root.app
            layoutKey: "nav"
        }
        MusicLayoutChoice {
            width: parent.width
            app: root.app
            layoutKey: "nowPlaying"
        }
        MusicLayoutChoice {
            visible: root.l.nowPlaying === "bar+panel"
            width: parent.width
            app: root.app
            layoutKey: "panelHead"
        }
        MusicLayoutChoice {
            width: parent.width
            app: root.app
            layoutKey: "spokenPanel"
        }
        MusicLayoutChoice {
            width: parent.width
            app: root.app
            layoutKey: "lyrics"
        }
        MusicChoiceRow {
            width: parent.width
            text: "Home"
            options: [["shelf", "Shelves"], ["grid", "Grids"]]
            value: root.homeGrid ? "grid" : "shelf"
            onPicked: key => root.app.changeLayout(x => MusicLayout.setHomeLook(x, key))
        }
        MusicLayoutChoice {
            width: parent.width
            app: root.app
            layoutKey: "edit"
        }
        MusicLayoutChoice {
            width: parent.width
            app: root.app
            layoutKey: "discs"
        }
        MusicLayoutChoice {
            visible: MusicLayout.spokenGroups.some(g => Music.spaceOptions(g.media).length > 1)
            width: parent.width
            app: root.app
            layoutKey: "librarySwitch"
        }
        Flow {
            width: parent.width
            spacing: Look.space.sm

            // The accounts manager, from every navigation (the sidebar and the
            // rail also have it at their foot).
            Button {
                kind: "tonal"
                icon: "manage_accounts"
                text: "Accounts"
                onClicked: {
                    root.app.lookOpen = false;
                    root.app.router.tab("accounts", null);
                }
            }
            Button {
                icon: "edit"
                text: root.app?.editing ? "Done editing" : "Edit layout"
                onClicked: {
                    root.app.editing = !root.app.editing;
                    root.app.lookOpen = false;
                }
            }
            Button {
                kind: "tonal"
                icon: "content_copy"
                text: "Copy config"
                onClicked: MusicLayout.copyConfig(root.app.place)
            }
            Button {
                kind: "tonal"
                icon: "restart_alt"
                text: "Reset"
                onClicked: MusicLayout.reset(root.app.place)
            }
        }
    }
}
