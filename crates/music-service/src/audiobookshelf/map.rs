//! Audiobookshelf items to Spectra's models. Ids are the server's: a book
//! or a show is its library item id, an episode `<item id>~<episode id>`
//! (one id per playable unit); covers are the item's (an episode shows its
//! show's).

use spectra_music_core::model::{
    Audiobook, MediaChapter, MediaProgress, PodcastEpisode, PodcastShow,
};

use super::raw;

/// The separator of an episode id: `<item id>~<episode id>`.
pub const EPISODE_SEP: char = '~';

pub fn episode_id(item: &str, episode: &str) -> String {
    format!("{item}{EPISODE_SEP}{episode}")
}

/// An id's library item and episode (`None` for a book or a show).
pub fn split_episode(id: &str) -> (&str, Option<&str>) {
    match id.split_once(EPISODE_SEP) {
        Some((i, e)) => (i, Some(e)),
        None => (id, None),
    }
}

/// Longest description kept (characters).
const DESCRIPTION_MAX: usize = 4000;

/// Plain text from a feed's or a book's HTML description.
pub fn plain(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let out = out
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");
    let words: Vec<&str> = out.split_whitespace().collect();
    words.join(" ").chars().take(DESCRIPTION_MAX).collect()
}

pub(super) fn description(m: &raw::Metadata) -> Option<String> {
    let d = m
        .description_plain
        .as_deref()
        .or(m.description.as_deref())
        .map(plain)?;
    (!d.is_empty()).then_some(d)
}

fn list(names: &[String], joined: &Option<String>) -> Vec<String> {
    if !names.is_empty() {
        return names.to_vec();
    }
    joined
        .as_deref()
        .map(|s| {
            s.split(", ")
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// A minified item's `seriesName` (`Salt #2, Other #1`: every series it
/// is in, joined) to names and places.
pub fn series_names(s: &str) -> Vec<(String, Option<String>)> {
    s.split(", ")
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(|x| match x.rsplit_once(" #") {
            Some((n, p)) if !p.is_empty() => (n.to_string(), Some(p.to_string())),
            _ => (x.to_string(), None),
        })
        .collect()
}

/// A book's place in the series `name` from its `seriesName`, found by the
/// name (a name with ", " or " #" in it still matches).
pub fn place_in(series_name: &str, name: &str) -> Option<String> {
    let mut rest = series_name;
    while let Some(at) = rest.find(name) {
        let starts = at == 0 || rest[..at].ends_with(", ");
        let after = &rest[at + name.len()..];
        if starts {
            if let Some(p) = after.strip_prefix(" #") {
                let p = p.split(", ").next().unwrap_or("").trim();
                return Some(p.to_string()).filter(|p| !p.is_empty());
            }
            if after.is_empty() || after.starts_with(", ") {
                return None;
            }
        }
        rest = &rest[at + name.len()..];
        if rest.is_empty() {
            break;
        }
    }
    None
}

/// An item's first series: name and place.
fn series_of(m: &raw::Metadata) -> (Option<String>, Option<String>) {
    if let Some(s) = m.series.first() {
        return (Some(s.name.clone()), s.sequence.clone());
    }
    match series_names(m.series_name.as_deref().unwrap_or(""))
        .into_iter()
        .next()
    {
        None => (None, None),
        Some((n, p)) => (Some(n), p),
    }
}

pub fn chapters(c: &[raw::Chapter]) -> Vec<MediaChapter> {
    c.iter()
        .filter(|c| c.start.is_finite() && c.end.is_finite())
        .map(|c| MediaChapter {
            title: c.title.clone(),
            start: c.start.max(0.0),
            end: c.end.max(0.0),
        })
        .collect()
}

pub(super) fn secs(d: Option<f64>) -> u32 {
    d.filter(|d| d.is_finite() && *d > 0.0)
        .map_or(0, |d| d.round() as u32)
}

/// The library an item is in (ABS sends its id with every item).
fn lib_of(i: &raw::Item) -> Option<String> {
    Some(i.library_id.clone()).filter(|l| !l.is_empty())
}

pub(super) fn cover(i: &raw::Item) -> Option<String> {
    i.media.cover_path.as_ref().map(|_| i.id.clone())
}

pub fn book(i: &raw::Item) -> Audiobook {
    let m = &i.media.metadata;
    let (series, series_pos) = series_of(m);
    let authors: Vec<String> = m.authors.iter().map(|a| a.name.clone()).collect();
    Audiobook {
        id: i.id.clone(),
        account: String::new(),
        title: m.title.clone().unwrap_or_default(),
        authors: list(&authors, &m.author_name),
        narrators: list(&m.narrators, &m.narrator_name),
        series,
        series_pos,
        description: description(m),
        year: m
            .published_year
            .as_deref()
            .and_then(|y| y.trim().parse().ok()),
        added: i.added_at,
        duration: secs(i.media.duration),
        cover: cover(i),
        chapters: chapters(&i.media.chapters),
        progress: None,
        library: lib_of(i),
        library_name: None,
        explicit: m.explicit,
    }
}

pub fn show(i: &raw::Item) -> PodcastShow {
    let m = &i.media.metadata;
    PodcastShow {
        id: i.id.clone(),
        account: String::new(),
        title: m.title.clone().unwrap_or_default(),
        author: m.author.clone().filter(|a| !a.is_empty()),
        description: description(m),
        episodes: i
            .media
            .num_episodes
            .unwrap_or(i.media.episodes.len() as u32),
        cover: cover(i),
        new_episodes: 0,
        latest: None,
        added: i.added_at,
        library: lib_of(i),
        library_name: None,
        explicit: m.explicit,
        order: None,
    }
}

/// An episode of `show` (`item`: the show's library item id).
pub fn episode(item: &str, show: &PodcastShow, e: &raw::Episode) -> PodcastEpisode {
    PodcastEpisode {
        id: episode_id(item, &e.id),
        account: String::new(),
        show_id: item.to_string(),
        show: show.title.clone(),
        title: e.title.clone(),
        description: e
            .description
            .as_deref()
            .map(plain)
            .filter(|d| !d.is_empty()),
        episode: e.episode.clone().filter(|x| !x.is_empty()),
        published: e.published_at,
        duration: secs(
            e.duration
                .or(e.audio_file.as_ref().and_then(|a| a.duration)),
        ),
        cover: show.cover.clone(),
        progress: None,
        library: show.library.clone(),
        library_name: show.library_name.clone(),
        explicit: e.explicit || show.explicit,
    }
}

/// A progress entry: its item id (an episode's as `episode_id`) and where.
pub fn progress(p: &raw::Progress) -> (String, MediaProgress) {
    let id = match &p.episode_id {
        Some(e) if !e.is_empty() => episode_id(&p.library_item_id, e),
        _ => p.library_item_id.clone(),
    };
    let f = |x: f64| if x.is_finite() { x.max(0.0) } else { 0.0 };
    (
        id,
        MediaProgress {
            position: f(p.current_time),
            duration: f(p.duration),
            finished: p.is_finished,
            updated: p.last_update,
            hidden: p.hide_from_continue_listening,
        },
    )
}
