import QtQuick
import "../../../../../modules/music"
import "../.."

// The books of a library by id: what a series' or a
// collection's `front` ids point at (their covers and states), from the
// same `books` list the Library shows (kept, so usually at once).
//   library: a separate library's id ("" = the merged view)
//   (read) byId; covers(group): the items to stack for a group
QtObject {
    id: root

    property string library: ""

    readonly property var byId: {
        const m = {};
        for (const b of feed.items)
            m[b.id] = b;
        return m;
    }

    // Up to three items, the first in front: the group's books, else the
    // group itself (its cover, or its placeholder).
    function covers(g: var): var {
        const v = (g?.front ?? []).map(id => byId[id]).filter(b => b !== undefined);
        return v.length > 0 ? v : [g];
    }

    readonly property MusicSpokenFeed feed: MusicSpokenFeed {
        kind: "books"
        args: Object.assign({
            sort: "added",
            offset: 0,
            size: 500
        }, root.library !== "" ? {
            library: root.library
        } : ({}))
    }
}
