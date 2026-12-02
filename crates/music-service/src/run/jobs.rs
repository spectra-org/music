//! What a `music_list` fetches (`Job`), the `Listing` it produces, and
//! running a job against the store or the server.

use super::*;

/// An item and its cover id, on its way into a reply.
pub(super) type Entry = (MusicItem, Option<String>);

pub(super) fn track_entry(t: Track) -> Entry {
    (MusicItem::Track(t.item), t.cover)
}

pub(super) fn entry<T>(c: Covered<T>, f: fn(T) -> MusicItem) -> Entry {
    (f(c.item), c.cover)
}

#[derive(Default)]
pub(super) struct Listing {
    pub(super) title: Option<String>,
    pub(super) head: Option<Entry>,
    pub(super) items: Vec<Entry>,
    pub(super) shelves: Vec<(String, Vec<Entry>)>,
    pub(super) more: bool,
    /// Tracks to remember for `play` by id.
    pub(super) tracks: Vec<Track>,
    /// Answered from the library store (says nothing about the server).
    pub(super) stored: bool,
}

/// What a `music_list` fetches.
#[derive(Clone)]
pub(super) enum Job {
    Albums(AlbumSort, u32, u32),
    Artists,
    Artist(String),
    Album(String),
    Playlists,
    Playlist(String),
    Search(String),
    Home(Vec<Shelf>),
    // In lists.rs:
    Songs(AlbumSort, u32, u32),
    GenreAlbums(String, AlbumSort, u32, u32),
    Genres,
    TopArtists(u32),
    // In spoken_lists.rs:
    Spoken(spoken_lists::SpokenJob),
}

pub(super) fn list_job(req: &MusicListReq, home: &[Shelf]) -> Result<Job, &'static str> {
    if let Some(j) = lists::job(req) {
        return j;
    }
    if let Some(j) = spoken_lists::job(req) {
        return j;
    }
    let id = || {
        req.id
            .clone()
            .filter(|i| !i.is_empty() && i.len() <= 256)
            .ok_or("bad_request")
    };
    Ok(match req.kind.as_str() {
        "albums" => {
            let sort = match &req.sort {
                None => AlbumSort::Newest,
                Some(s) => AlbumSort::parse(s).ok_or("bad_request")?,
            };
            let size = req.size.unwrap_or(40).clamp(1, MAX_PAGE);
            Job::Albums(sort, req.offset.unwrap_or(0), size)
        }
        "artists" => Job::Artists,
        "artist" => Job::Artist(id()?),
        "album" => Job::Album(id()?),
        "playlists" => Job::Playlists,
        "playlist" => Job::Playlist(id()?),
        "search" => {
            let q = req.query.as_deref().unwrap_or("").trim();
            if q.is_empty() || q.len() > 256 {
                return Err("bad_request");
            }
            Job::Search(q.to_string())
        }
        "home" => Job::Home(home.to_vec()),
        _ => return Err("bad_request"),
    })
}

pub(super) fn shelf_sort(s: Shelf) -> AlbumSort {
    match s {
        Shelf::Recent => AlbumSort::Recent,
        Shelf::Newest => AlbumSort::Newest,
        Shelf::Starred => AlbumSort::Starred,
        Shelf::Random => AlbumSort::Random,
        Shelf::Frequent => AlbumSort::Frequent,
    }
}

impl Job {
    /// The answer from the library store; `None`: not stored (an
    /// album whose tracks are not fetched yet etc.), ask the server.
    pub(super) fn stored(&self, lib: &Library, seed: u64) -> Option<Listing> {
        let mut l = Listing {
            stored: true,
            ..Default::default()
        };
        if lists::stored(self, lib, seed, &mut l).is_some() {
            return Some(l);
        }
        let albums = |v: Vec<crate::source::Album>| -> Vec<Entry> {
            v.into_iter().map(|x| entry(x, MusicItem::Album)).collect()
        };
        match self {
            Job::Spoken(s) => return spoken_lists::stored(s, lib, &mut l).map(|_| l),
            Job::Albums(sort, offset, size) => {
                let a = lib.albums(*sort, *offset, *size, seed);
                l.more = a.len() as u32 >= *size;
                l.items = albums(a);
            }
            Job::Artists => {
                l.items = lib
                    .artists()
                    .into_iter()
                    .map(|x| entry(x, MusicItem::Artist))
                    .collect();
            }
            Job::Artist(id) => {
                let (head, a) = lib.artist(id)?;
                l.title = Some(head.item.name.clone());
                l.head = Some(entry(head, MusicItem::Artist));
                l.items = albums(a);
            }
            Job::Album(id) => {
                let (head, tracks) = lib.album(id)?;
                l.title = Some(head.item.name.clone());
                l.head = Some(entry(head, MusicItem::Album));
                l.items = tracks.iter().cloned().map(track_entry).collect();
                l.tracks = tracks;
            }
            Job::Playlists => {
                l.items = lib
                    .playlists()
                    .into_iter()
                    .map(|x| entry(x, MusicItem::Playlist))
                    .collect();
            }
            Job::Playlist(id) => {
                let (head, tracks) = lib.playlist(id)?;
                l.title = Some(head.item.name.clone());
                l.head = Some(entry(head, MusicItem::Playlist));
                l.items = tracks.iter().cloned().map(track_entry).collect();
                l.tracks = tracks;
            }
            Job::Search(q) => {
                let r = lib.search(q, SEARCH_COUNT);
                l.items = r
                    .artists
                    .into_iter()
                    .map(|x| entry(x, MusicItem::Artist))
                    .chain(r.albums.into_iter().map(|x| entry(x, MusicItem::Album)))
                    .chain(r.tracks.iter().cloned().map(track_entry))
                    .collect();
                l.tracks = r.tracks;
            }
            Job::Home(shelves) => {
                for s in shelves {
                    let sort = shelf_sort(*s);
                    let a = lib.albums(sort, 0, SHELF_SIZE, seed);
                    l.shelves.push((s.as_str().to_string(), albums(a)));
                }
            }
            // Answered by lists.rs above.
            Job::Songs(..) | Job::GenreAlbums(..) | Job::Genres | Job::TopArtists(_) => {}
        }
        Some(l)
    }

    pub(super) async fn run(self, src: Arc<Fleet>) -> Result<Listing, Fail> {
        let mut l = Listing::default();
        if let Some(r) = lists::run(&self, &src, &mut l).await {
            return r.map(|_| l);
        }
        match self {
            Job::Spoken(s) => spoken_lists::run(&s, &src, &mut l).await?,
            Job::Albums(sort, offset, size) => {
                let a = src.albums(sort, offset, size).await?;
                l.more = a.len() as u32 >= size;
                l.items = a.into_iter().map(|x| entry(x, MusicItem::Album)).collect();
            }
            Job::Artists => {
                l.items = src
                    .artists()
                    .await?
                    .into_iter()
                    .map(|x| entry(x, MusicItem::Artist))
                    .collect();
            }
            Job::Artist(id) => {
                let (head, albums) = src.artist(&id).await?;
                l.title = Some(head.item.name.clone());
                l.head = Some(entry(head, MusicItem::Artist));
                l.items = albums
                    .into_iter()
                    .map(|x| entry(x, MusicItem::Album))
                    .collect();
            }
            Job::Album(id) => {
                let (head, tracks) = src.album(&id).await?;
                l.title = Some(head.item.name.clone());
                l.head = Some(entry(head, MusicItem::Album));
                l.items = tracks.iter().cloned().map(track_entry).collect();
                l.tracks = tracks;
            }
            Job::Playlists => {
                l.items = src
                    .playlists()
                    .await?
                    .into_iter()
                    .map(|x| entry(x, MusicItem::Playlist))
                    .collect();
            }
            Job::Playlist(id) => {
                let (head, tracks) = src.playlist(&id).await?;
                l.title = Some(head.item.name.clone());
                l.head = Some(entry(head, MusicItem::Playlist));
                l.items = tracks.iter().cloned().map(track_entry).collect();
                l.tracks = tracks;
            }
            Job::Search(q) => {
                let r = src.search(&q, SEARCH_COUNT).await?;
                l.items = r
                    .artists
                    .into_iter()
                    .map(|x| entry(x, MusicItem::Artist))
                    .chain(r.albums.into_iter().map(|x| entry(x, MusicItem::Album)))
                    .chain(r.tracks.iter().cloned().map(track_entry))
                    .collect();
                l.tracks = r.tracks;
            }
            Job::Home(shelves) => {
                let handles: Vec<_> = shelves
                    .iter()
                    .map(|s| {
                        let (src, sort) = (src.clone(), shelf_sort(*s));
                        spectra_rt::spawn(async move { src.albums(sort, 0, SHELF_SIZE).await })
                    })
                    .collect();
                for (s, h) in shelves.into_iter().zip(handles) {
                    let a = h.await.map_err(|_| Fail::Source(SourceError::Server))??;
                    l.shelves.push((
                        s.as_str().to_string(),
                        a.into_iter().map(|x| entry(x, MusicItem::Album)).collect(),
                    ));
                }
            }
            // Answered by lists.rs above.
            Job::Songs(..) | Job::GenreAlbums(..) | Job::Genres | Job::TopArtists(_) => {}
        }
        Ok(l)
    }
}
