pragma ComponentBehavior: Bound

import QtQuick
import "../../../../modules/music"
import "../.."
import ".."

// The shown page: one module per page, picked by the router's top
// page: home, albums, artists, songs, playlists, genres, search, queue,
// now, lyrics, library, the item pages album, artist, playlist, genre,
// and the spoken pages books, book_authors, book_series,
// book_collections, shows, episodes, book, show. Hidden while sharing:
// the hidden state. Loads only once the app has been shown.
//   app: the MusicApp; active: load pages
Item {
    id: root

    property var app: null
    property bool active: true
    property real dpr: 1

    readonly property var page: app?.router.page ?? {
        view: "home"
    }

    function focusFirst(): bool {
        if (!loader.item?.focusFirst)
            return false;
        loader.item.focusFirst();
        return true;
    }
    // Ctrl+F: the page's own filter (item pages); false: none.
    function focusFilter(): bool {
        if (!loader.item?.focusFilter)
            return false;
        loader.item.focusFilter();
        return true;
    }

    MusicStatus {
        anchors.fill: parent
        visible: Music.hidden
        status: "hidden"
    }

    Loader {
        id: loader
        anchors.fill: parent
        visible: !Music.hidden
        active: root.active && !Music.hidden
        sourceComponent: ({
                home: home,
                albums: albums,
                artists: collection,
                playlists: collection,
                genres: collection,
                songs: songs,
                search: search,
                queue: queue,
                now: now,
                lyrics: lyrics,
                library: library,
                album: detail,
                artist: detail,
                playlist: detail,
                genre: detail,
                // Podcasts and audiobooks. A group's books asked by name stay on the
                // list page.
                books: root.page.author || root.page.series || root.page.collection ? spokenList : bookLibrary,
                book_authors: groups,
                book_series: groups,
                book_collections: groups,
                author: author,
                series: series,
                collection: series,
                shows: spokenList,
                episodes: spokenList,
                book: book,
                show: show,
                // The accounts manager.
                accounts: accounts
            })[root.page.view] ?? home
    }

    Component {
        id: accounts
        MusicAccountsPage {
            app: root.app
        }
    }
    Component {
        id: home
        MusicHomePage {
            app: root.app
            dpr: root.dpr
        }
    }
    Component {
        id: albums
        MusicAlbumsPage {
            app: root.app
            dpr: root.dpr
        }
    }
    Component {
        id: collection
        MusicCollectionPage {
            app: root.app
            kind: root.page.view
            dpr: root.dpr
        }
    }
    Component {
        id: songs
        MusicSongsPage {
            app: root.app
            dpr: root.dpr
        }
    }
    Component {
        id: search
        MusicSearchPage {
            dpr: root.dpr
            query: root.page.query ?? ""
            onQueryChanged: {
                if ((root.page.query ?? "") !== query)
                    root.app.router.patch({
                        query: query
                    });
            }
            onOpened: item => root.app.router.openItem(item)
            onPlayed: item => root.app.router.playItem(item)
            onMenuRequested: (track, anchor) => root.app.showMenu(track, anchor)
        }
    }
    Component {
        id: queue
        MusicQueuePage {
            app: root.app
            dpr: root.dpr
        }
    }
    Component {
        id: now
        MusicNowPage {
            app: root.app
            dpr: root.dpr
        }
    }
    Component {
        id: lyrics
        MusicLyricsPage {
            app: root.app
            dpr: root.dpr
        }
    }
    Component {
        id: library
        MusicLibraryPage {
            app: root.app
            dpr: root.dpr
        }
    }
    Component {
        id: spokenList
        MusicSpokenPage {
            app: root.app
            page: root.page
            dpr: root.dpr
        }
    }
    Component {
        id: bookLibrary
        MusicBookLibrary {
            app: root.app
            page: root.page
            dpr: root.dpr
        }
    }
    Component {
        id: groups
        MusicGroupsPage {
            app: root.app
            page: root.page
            dpr: root.dpr
        }
    }
    Component {
        id: author
        MusicAuthorPage {
            app: root.app
            page: root.page
            dpr: root.dpr
        }
    }
    Component {
        id: series
        MusicSeriesPage {
            app: root.app
            page: root.page
            dpr: root.dpr
        }
    }
    Component {
        id: book
        MusicBookPage {
            app: root.app
            itemId: root.page.id ?? ""
            crumb: root.page.crumb ?? ""
            dpr: root.dpr
        }
    }
    Component {
        id: show
        MusicShowPage {
            app: root.app
            itemId: root.page.id ?? ""
            crumb: root.page.crumb ?? ""
            dpr: root.dpr
        }
    }
    Component {
        id: detail
        MusicDetailPage {
            app: root.app
            dpr: root.dpr
            kind: root.page.view
            itemId: root.page.id ?? ""
            crumb: root.page.crumb ?? ""
            onBackRequested: root.app.router.back()
            onArtistRequested: id => root.app.router.openArtist(id)
            onOpened: item => root.app.router.openItem(item)
            onPlayed: item => root.app.router.playItem(item)
            onMenuRequested: (track, anchor) => root.app.showMenu(track, anchor)
        }
    }
}
