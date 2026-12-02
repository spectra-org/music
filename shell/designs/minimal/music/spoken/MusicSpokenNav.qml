pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The sidebar's spoken sections: Podcasts (Shows with the new episodes'
// count, Latest episodes) and Audiobooks (Library, Authors, Series), each
// under a foldable section header. A section with two or more libraries
// (the merged ones and each `separate_libraries` one) picks one by
// `[music.layout] library_switch`: "header" (the header is the picked
// library's name and opens a menu) or "switch" (segments in the header).
// The pick (remembered per kind) drives the section's pages. A section
// shows only while something in it passes the explicit filter. Set the
// width.
//   app: the MusicApp
Column {
    id: root

    property var app: null

    readonly property var groupsNow: MusicLayout.spokenGroups.filter(g => Music.spaceOptions(g.media).length > 0)
    // Kept while the same groups show: a state push makes a
    // new array; the Repeater would rebuild every row and the sidebar jump.
    property var groups: []
    function keepGroups(): void {
        if (groupsNow.map(g => g.media).join() !== groups.map(g => g.media).join())
            groups = groupsNow;
    }
    onGroupsNowChanged: keepGroups()
    Component.onCompleted: keepGroups()
    // Shows' new episodes, for the count by Shows (the merged shows).
    readonly property int newEpisodes: shows.items.reduce((n, s) => n + (s.new_episodes ?? 0), 0)
    readonly property var folded: app?.layout.folded ?? []
    readonly property bool headerMenu: (app?.layout.librarySwitch ?? "header") === "header"

    function fold(media: string): void {
        const f = folded.includes(media) ? folded.filter(x => x !== media) : folded.concat([media]);
        app.setLayout("folded", f);
    }

    spacing: Look.space.xs / 2
    // A section or page coming in fades in.
    add: Transition {
        SmallAnim {
            property: "opacity"
            from: 0
            to: 1
        }
    }

    MusicSpaces {
        id: spaces
        app: root.app
    }
    MusicSpokenFeed {
        id: shows
        kind: root.groups.some(g => g.media === "podcast") ? "shows" : ""
    }

    Repeater {
        model: root.groups

        Column {
            id: group
            required property var modelData
            readonly property var options: Music.spaceOptions(modelData.media)
            readonly property var current: spaces.pick(modelData.media)
            readonly property bool isFolded: root.folded.includes(modelData.media)
            readonly property bool many: options.length > 1
            readonly property var pagesNow: group.isFolded ? [] : group.modelData.pages.filter(p => p !== "book_collections" || group.current.id !== "" || (Music.spokenInfo.collections ?? 0) > 0)
            // Kept while the same pages show (as `groups`).
            property var pages: []
            function keepPages(): void {
                if (pagesNow.join() !== pages.join())
                    pages = pagesNow;
            }
            onPagesNowChanged: keepPages()
            Component.onCompleted: keepPages()
            width: root.width
            spacing: Look.space.xs / 2

            MusicNavSection {
                width: group.width
                // "header": the kind, then the library button. "switch": with the
                // switch shown the short name fits beside it.
                text: group.many && root.headerMenu ? group.modelData.text : group.current.id !== "" ? group.current.name : group.many && group.modelData.media === "audiobook" ? "Books" : group.modelData.text
                library: group.many && root.headerMenu ? group.current.name : ""
                folded: group.isFolded
                onToggled: root.fold(group.modelData.media)
                onLibraryClicked: anchor => root.app.showSpaceMenu(group.modelData.media, anchor)

                MusicSpaceSwitch {
                    visible: group.many && !root.headerMenu && !group.isFolded
                    anchors.verticalCenter: parent.verticalCenter
                    options: group.options
                    current: group.current.id
                    onPicked: id => spaces.choose(group.modelData.media, id)
                }
            }
            Repeater {
                // Collections only while some pass the filters (merged side).
                model: group.pages

                MusicSidebarRow {
                    required property var modelData
                    width: group.width
                    page: ({
                            id: modelData,
                            shown: true
                        })
                    badge: modelData === "shows" && group.current.id === "" && root.newEpisodes > 0 ? String(root.newEpisodes) : ""
                    current: root.app?.router.tabView === modelData && (root.app?.router.stack[0]?.library ?? "") === group.current.id
                    onClicked: spaces.open(group.modelData.media, modelData)
                }
            }
        }
    }
}
