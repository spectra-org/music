//! Music types: `state.music`, `music_list` / `music_result`,
//! `music` / `music_done`, `music_cover`. spectra-core re-exports them.

mod accounts;
mod book_groups;
mod discs;
mod host;
mod items;
mod kinds;
mod layout;
mod requests;
mod spoken;
mod state;

pub use accounts::{
    MusicAccountCheck, MusicAccountCounts, MusicAccountForm, MusicAccountInfo, MusicAccountSync,
    MusicLibraryRef, MusicSignIn,
};
pub use book_groups::{BookAuthor, BookCollection, BookSeries, SeriesEntry};
pub use discs::{MusicDisc, disc_order, sort_by_disc};
pub use items::{
    MusicAlbum, MusicArtist, MusicEntry, MusicGenre, MusicItem, MusicLyricLine, MusicLyrics,
    MusicPlaylist, MusicServerInfo, MusicTrack,
};
pub use kinds::MediaKind;
pub use layout::{MusicLayoutInfo, MusicLayoutSection};
pub use requests::{
    MusicActionReq, MusicCover, MusicDone, MusicListReq, MusicReply, MusicRequest, MusicResult,
};
pub use spoken::{Audiobook, MediaChapter, MediaProgress, PodcastEpisode, PodcastShow};
pub use state::{
    MusicAutoplayInfo, MusicInfo, MusicLibraryInfo, MusicLyricsInfo, MusicPlayerInfo,
    MusicSearchInfo, MusicSpaceInfo, MusicSpokenInfo,
};

#[cfg(test)]
mod tests;
