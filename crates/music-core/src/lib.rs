//! The music app's core: what the service and its clients share.
//! `model`: the wire types (`state.music`, lists, lyrics, …); `config`: the
//! music config (music.toml, or the `[music]` table of Spectra's
//! config.toml); `protocol`: the service socket's messages; `paths`: where
//! the socket, state and config are.

pub mod config;
pub mod launch;
pub mod model;
pub mod paths;
pub mod protocol;
pub mod provider;

pub use config::Config;
