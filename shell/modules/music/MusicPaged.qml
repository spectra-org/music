pragma ComponentBehavior: Bound

import QtQuick

// A library list read a page at a time (Albums, Songs): the kept first
// page at once, asked again unless fresh; loadMore() adds the next page.
// An answer equal to the kept first page (the same object) is skipped, so
// the view keeps its pages and scroll. Loads again after a sync or a
// reconnect. Data only.
//   kind: the `music_list` kind; sort; pageSize
//   items, more, loading, loaded, error
QtObject {
    id: root

    property string kind: ""
    property string sort: ""
    property int pageSize: 60
    property var first: null
    property var items: first?.items ?? []
    property bool more: first?.more === true
    property bool loading: false
    property bool loaded: first !== null
    property string error: ""

    function load(): void {
        const s = sort;
        loading = true;
        Music.list(kind, {
            sort: s,
            offset: 0,
            size: pageSize
        }, r => {
            if (!root || s !== root.sort)
                return;
            root.loading = false;
            root.loaded = true;
            root.error = r.ok ? "" : (r.error ?? "server");
            if (r.ok && r !== root.first) {
                root.first = r;
                root.items = r.items ?? [];
                root.more = r.more === true;
            }
        });
    }
    function loadMore(): void {
        if (loading || !more)
            return;
        loading = true;
        const at = items.length;
        Music.list(kind, {
            sort: sort,
            offset: at,
            size: pageSize
        }, r => {
            root.loading = false;
            if (root && r.ok && root.items.length === at) {
                root.items = root.items.concat(r.items ?? []);
                root.more = r.more === true;
            }
        });
    }
    function reset(): void {
        first = Music.cached(kind, {
            sort: sort
        });
        items = first?.items ?? [];
        more = first?.more === true;
        if (!Music.fresh(kind, {
            sort: sort
        }))
            load();
    }
    onSortChanged: reset()
    Component.onCompleted: reset()

    readonly property Connections watch: Connections {
        target: Music
        function onLibraryRevChanged() {
            root.load();
        }
        function onEpochChanged() {
            root.load();
        }
    }
}
