.pragma library

// Album discs: which disc a track is on, where a disc
// starts in a list, its subtitle and its numbers. Pure, no QML.

// A track without a disc number is on disc 1.
function discOf(t) {
    return t?.disc > 0 ? t.disc : 1;
}

// How many discs the tracks span.
function count(tracks) {
    return new Set((tracks ?? []).map(discOf)).size;
}

// The track at `i` opens its disc in `tracks`.
function starts(tracks, i) {
    return i === 0 || discOf(tracks[i - 1]) !== discOf(tracks[i]);
}

// The tracks on one disc.
function tracksOn(tracks, disc) {
    return (tracks ?? []).filter(t => discOf(t) === disc);
}

// The disc's subtitle from the album's `discs`, else "".
function title(album, disc) {
    return (album?.discs ?? []).find(d => d.disc === disc)?.title ?? "";
}

// The number shown before a track: its track number (else its place on
// the disc); compact adds the disc: "1-01".
function number(tracks, i, compact) {
    const t = tracks[i];
    let n = t?.track ?? 0;
    if (!(n > 0)) {
        const disc = discOf(t);
        n = tracks.slice(0, i + 1).filter(x => discOf(x) === disc).length;
    }
    return compact ? discOf(t) + "-" + String(n).padStart(2, "0") : String(n);
}
