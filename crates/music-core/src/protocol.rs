//! The service protocol: line JSON over the service's Unix socket
//! (`paths::socket`), every message an object with a `type`. See
//! docs/protocol.md, "Music service".

use serde::{Deserialize, Serialize};

use crate::model::{MusicActionReq, MusicCover, MusicDone, MusicInfo, MusicListReq, MusicResult};

/// Bumped on any change a peer of another version could misread.
pub const VERSION: u32 = 1;

/// Client → service.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    /// Optional; `client` names it in the log ("app", "spectra", "cli").
    Hello {
        #[serde(default)]
        client: String,
    },
    /// Browse the library or the queue; answered by `music_result`.
    MusicList(MusicListReq),
    /// A player or library action; with `req`, answered by `music_done`.
    Music(MusicActionReq),
    /// From a host shell (Spectra): a screen is shared, so
    /// `[modes] sharing = "hidden"` applies. Kept after the host leaves,
    /// until a host says otherwise.
    Host { sharing: bool },
    /// Stop the service (saved; playback stops). `handover`: a new service
    /// takes over at once and carries on playing (`spectra-music restart`).
    Quit {
        #[serde(default)]
        handover: bool,
    },
}

/// Service → client.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    /// First on every connection. `build`: which executable runs it (inode
    /// and change time of /proc/self/exe; a rebuilt one differs).
    Hello {
        version: u32,
        pid: u32,
        #[serde(default)]
        build: String,
        /// The real executable: another install (store path, dev
        /// checkout) differs; see `spectra_build`.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        exe: String,
    },
    /// The whole music state, on connect and on every change.
    State {
        music: Box<MusicInfo>,
    },
    MusicResult(Box<MusicResult>),
    MusicDone(MusicDone),
    MusicCover(MusicCover),
    /// MPRIS Raise: show the library.
    MusicRaise,
    /// The service stops because someone asked (`spectra-music quit`):
    /// clients don't start it again on their own until a user action.
    Bye,
}

pub fn line<T: Serialize>(m: &T) -> String {
    let mut s = serde_json::to_string(m).unwrap_or_default();
    s.push('\n');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_keep_the_daemon_shapes() {
        let m: ClientMsg = serde_json::from_str(
            r#"{"type":"music_list","req":"m1","kind":"albums","sort":"newest","offset":0,"size":40}"#,
        )
        .unwrap();
        assert!(matches!(m, ClientMsg::MusicList(l) if l.kind == "albums"));
        let m: ClientMsg = serde_json::from_str(r#"{"type":"music","action":"toggle"}"#).unwrap();
        assert!(matches!(m, ClientMsg::Music(a) if a.action == "toggle"));
        assert_eq!(
            serde_json::from_str::<ClientMsg>(r#"{"type":"quit"}"#).unwrap(),
            ClientMsg::Quit { handover: false }
        );
        assert_eq!(
            line(&ClientMsg::Host { sharing: true }),
            "{\"type\":\"host\",\"sharing\":true}\n"
        );
        assert_eq!(line(&ServerMsg::MusicRaise), "{\"type\":\"music_raise\"}\n");
        assert_eq!(
            line(&ServerMsg::MusicDone(MusicDone {
                req: "m2".into(),
                ok: true,
                error: None
            })),
            "{\"type\":\"music_done\",\"req\":\"m2\",\"ok\":true,\"error\":null}\n"
        );
        let s = line(&ServerMsg::State {
            music: Box::default(),
        });
        assert!(
            s.starts_with("{\"type\":\"state\",\"music\":{\"enable\":false"),
            "{s}"
        );
        let h = line(&ServerMsg::Hello {
            version: VERSION,
            pid: 7,
            build: "1-2".into(),
            exe: "/nix/store/x/bin/.spectra-music-wrapped".into(),
        });
        assert_eq!(
            serde_json::from_str::<ServerMsg>(&h).unwrap(),
            ServerMsg::Hello {
                version: 1,
                pid: 7,
                build: "1-2".into(),
                exe: "/nix/store/x/bin/.spectra-music-wrapped".into(),
            }
        );
        assert!(serde_json::from_str::<ClientMsg>(r#"{"type":"dance"}"#).is_err());
    }
}
