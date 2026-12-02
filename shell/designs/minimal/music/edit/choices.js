.pragma library

// The layout choices of the look menu and the edit sheet: the caption and
// [key, text] pairs; `also` is set with a pick.
var layout = {
    nav: {
        text: "Navigation",
        options: [["sidebar", "Sidebar"], ["rail", "Rail"], ["tabs", "Tabs"], ["bottom", "Bottom"]],
        also: {
            collapsed: false
        }
    },
    nowPlaying: {
        text: "Now playing",
        options: [["panel", "Panel"], ["bar", "Bar"], ["bar+panel", "Bar + panel"]],
        also: {
            panel: true
        }
    },
    panelHead: {
        text: "Panel title",
        options: [["none", "None"], ["title", "Title + close"]]
    },
    tab: {
        text: "Panel tab",
        options: [["queue", "Up next"], ["lyrics", "Lyrics"]]
    },
    spokenPanel: {
        text: "Books, episodes",
        options: [["chapters", "Chapters"], ["chapters+queue", "+ Up next"]]
    },
    lyrics: {
        text: "Lyrics",
        options: [["cover", "Cover"], ["full", "Full"], ["strip", "Strip"]]
    },
    edit: {
        text: "Edit layout",
        options: [["inplace", "In place"], ["sheet", "Sheet"]]
    },
    discs: {
        text: "Discs",
        options: [["headers", "Headers"], ["compact", "Compact"]]
    },
    librarySwitch: {
        text: "Libraries",
        options: [["header", "Menu"], ["switch", "Switch"]]
    }
};
