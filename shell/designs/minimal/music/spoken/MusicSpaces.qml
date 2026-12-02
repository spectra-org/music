import QtQuick
import "../../../../modules/music"

// The library a spoken section shows: shared by
// the sidebar's sections and the header's library menu.
//   app: the MusicApp
QtObject {
    id: root

    property var app: null

    // The library a section shows: on one of its pages the page's, else the
    // remembered one while offered, else the first.
    function pick(media: string): var {
        const o = Music.spaceOptions(media);
        const g = MusicLayout.spokenGroups.find(x => x.media === media);
        const here = g && app && g.pages.includes(app.router.tabView);
        const want = here ? (app.router.stack[0]?.library ?? "") : (app?.layout.space?.[media] ?? "");
        return o.find(x => x.id === want) ?? o[0] ?? {
            id: "",
            name: ""
        };
    }
    // Remembers the pick; on one of this section's pages: the same page, in
    // that library.
    function choose(media: string, id: string): void {
        const s = Object.assign({}, app.layout.space ?? {});
        s[media] = id;
        app.setLayout("space", s);
        const g = MusicLayout.spokenGroups.find(x => x.media === media);
        const o = Music.spaceOptions(media).find(x => x.id === id);
        if (g && o && g.pages.includes(app.router.tabView))
            app.router.tab(app.router.tabView, id !== "" ? {
                library: id,
                name: o.name
            } : null);
    }
    function open(media: string, view: string): void {
        const p = pick(media);
        app.router.tab(view, p.id !== "" ? {
            library: p.id,
            name: p.name
        } : null);
    }
}
