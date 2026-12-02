//! Music module: a Subsonic/OpenSubsonic client and an own player.
//! The library sits behind the `Provider` port, playback behind
//! `Player` (mpv), secrets behind `SecretStore`, the network behind
//! `Transport`. Playback runs in its own process (`engine`), which the
//! daemon side (`run`) starts and reaches over the link (`link`).

pub use spectra_music_core::config;
pub mod audiobookshelf;
pub mod check;
pub mod cli;
pub mod covers;
pub mod engine;
pub mod http;
pub mod hub;
pub mod library;
pub mod link;
pub mod login;
pub mod lyrics;
pub mod migrate;
pub mod mpris;
pub mod player;
pub mod queue;
pub mod run;
pub mod service;
pub mod similar;
pub mod source;
pub mod subsonic;

pub use config::Config;
pub use engine::MprisMode;
pub use http::{Transport, system_transport};
pub use run::{Clock, Deps, run, system_clock};

#[cfg(test)]
mod tests;
