pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/music.js" as Words
import "../../../../modules/music/spoken.js" as S

// A podcast, laid out like the album page: the hero (cover, kind line,
// title, host, two lines of description, Continue or Play in the show's
// order, Newest unplayed, mark all played), the filter chips with counts
// and the order chip (kept per show by the service, which sends the list
// in that order), then the episodes. The hero scrolls with the list.
//   app: the MusicApp; itemId; crumb; dpr
Item {
    id: root

    property var app: null
    property string itemId: ""
    property string crumb: ""
    property real dpr: 1
    // "all" | "new" | "in_progress"
    property string filter: "all"

    readonly property var show: feed.head
    readonly property var episodes: feed.items
    readonly property var unplayed: episodes.filter(e => S.state(e.progress) !== "played")
    readonly property var started: episodes.filter(e => S.state(e.progress) === "in_progress")
    readonly property var filtered: filter === "new" ? unplayed : filter === "in_progress" ? started : episodes
    readonly property bool oldestFirst: (show?.order ?? "oldest") === "oldest"
    readonly property var shown: filtered
    // The newest unplayed (the list may be oldest first).
    readonly property var newest: unplayed.slice().sort((a, b) => (b.published ?? 0) - (a.published ?? 0))[0] ?? null
    // The one to continue: the last listened in progress.
    readonly property var resume: started.slice().sort((a, b) => (b.progress?.updated ?? 0) - (a.progress?.updated ?? 0))[0] ?? null

    function focusFirst(): void {
        list.itemAtIndex(0)?.forceActiveFocus();
    }

    MusicSpokenFeed {
        id: feed
        kind: "show"
        args: ({
                id: root.itemId
            })
    }

    MusicBackRow {
        id: backRow
        crumb: root.crumb
        onBack: root.app.router.back()
    }

    Component {
        id: hero

        Column {
            width: list.width
            spacing: Look.space.lg
            bottomPadding: Look.space.md

            MusicSpokenHero {
                width: parent.width
                art: MusicCover {
                    item: root.show ?? {
                        kind: "show"
                    }
                    dpr: root.dpr
                    radius: Look.radiusNormal
                }
                kind: "Podcast · " + Words.count(root.show?.episodes ?? root.episodes.length, "episode")
                title: root.show?.title ?? ""
                sub: root.show?.author ?? ""
                description: root.show?.description ?? ""

                Item {
                    width: 1
                    height: Look.space.sm
                }
                Flow {
                    width: parent.width
                    spacing: Look.space.sm

                    // Continue the series (the service picks: in progress, else the
                    // next after the last finished, in the show's order).
                    Button {
                        icon: root.resume === null ? "play_arrow" : "resume"
                        text: root.resume === null ? "Play" : "Continue · " + (root.resume.episode ?? "") + (root.resume.episode ? " · " : "") + S.left((root.resume.progress.duration || root.resume.duration) - root.resume.progress.position)
                        enabled: root.unplayed.length > 0
                        onClicked: Music.playSpoken(root.itemId)
                    }
                    Button {
                        visible: root.newest !== null && root.oldestFirst
                        kind: "tonal"
                        icon: "new_releases"
                        text: "Newest"
                        onClicked: Music.playSpoken(root.newest.id)
                    }
                    IconButton {
                        icon: "done_all"
                        accessibleName: "Mark all played"
                        enabled: root.unplayed.length > 0
                        onClicked: {
                            for (const e of root.unplayed)
                                Music.markPlayed(e.id, true, null);
                        }
                    }
                }
            }
            Item {
                width: parent.width
                height: Look.control.sm

                Row {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: Look.space.xs

                    Repeater {
                        model: [
                            {
                                key: "all",
                                text: "All"
                            },
                            {
                                key: "new",
                                text: "Unplayed · " + root.unplayed.length
                            },
                            {
                                key: "in_progress",
                                text: "In progress · " + root.started.length
                            }
                        ]

                        Chip {
                            id: chip
                            required property var modelData
                            kind: root.filter === modelData.key ? "accent" : "surface"
                            text: modelData.text

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.filter = chip.modelData.key
                            }
                        }
                    }
                }
                Chip {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    kind: "surface"
                    icon: "swap_vert"
                    text: root.oldestFirst ? "Oldest first" : "Newest first"

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Music.setPodcastOrder(root.itemId, root.oldestFirst ? "newest" : "oldest", null)
                    }
                }
            }
        }
    }

    ListView {
        id: list
        anchors.top: backRow.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        width: parent.width
        clip: true
        spacing: Look.space.xs / 2
        boundsBehavior: Flickable.StopAtBounds
        header: hero
        model: root.shown

        WheelScroll {
            view: list
        }

        delegate: MusicEpisodeRow {
            required property var modelData
            width: list.width
            episode: modelData
            dpr: root.dpr
            onMenuRequested: anchor => root.app?.showSpokenMenu(modelData, anchor, "show")
        }
    }

    MusicStatus {
        anchors.fill: parent
        visible: root.show === null && feed.error !== ""
        status: "error"
        error: feed.error
    }
}
