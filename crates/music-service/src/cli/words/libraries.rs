//! The server libraries in words: `spectra-music
//! libraries [account]` (a line each, to copy names or ids into
//! `hide_libraries` / `separate_libraries`) and the line in `status`.

use spectra_music_core::model::{MusicAccountInfo, MusicInfo, MusicLibraryRef};

fn mark(l: &MusicLibraryRef) -> &'static str {
    if l.hidden {
        "  hidden"
    } else if l.separate {
        "  separate"
    } else {
        ""
    }
}

/// `libraries`: `<account>  <media>  <id>  <name>[  hidden|separate]`.
pub fn format_libraries(m: &MusicInfo, account: Option<&str>) -> anyhow::Result<String> {
    let accounts: Vec<&MusicAccountInfo> = match account {
        Some(a) => match m.accounts.iter().find(|x| x.name == a) {
            Some(x) => vec![x],
            None => anyhow::bail!("no account {a:?} (spectra-music status lists them)"),
        },
        None => m.accounts.iter().collect(),
    };
    let mut out = String::new();
    for a in accounts {
        if a.libraries.is_empty() {
            let why = match a.status.as_str() {
                "ok" if a.kind == "subsonic" => "no libraries (subsonic)".to_string(),
                "ok" => "no libraries".to_string(),
                s => format!("libraries not known yet ({s})"),
            };
            out.push_str(&format!("{}  {why}\n", a.name));
        }
        for l in &a.libraries {
            out.push_str(&format!(
                "{}  {:<9}  {}  {}{}\n",
                a.name,
                l.media,
                l.id,
                l.name,
                mark(l)
            ));
        }
    }
    Ok(out)
}

/// `status`: one line per account with libraries (names left out while
/// sharing).
pub fn libraries_lines(m: &MusicInfo) -> String {
    let mut out = String::new();
    for a in m.accounts.iter().filter(|a| !a.libraries.is_empty()) {
        if m.hidden {
            out.push_str(&format!(
                "libraries ({}): {} (hidden while sharing)\n",
                a.name,
                a.libraries.len()
            ));
            continue;
        }
        let names: Vec<String> = a
            .libraries
            .iter()
            .map(|l| match mark(l).trim() {
                "" => l.name.clone(),
                m => format!("{} ({m})", l.name),
            })
            .collect();
        out.push_str(&format!("libraries ({}): {}\n", a.name, names.join(", ")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> MusicInfo {
        let lib =
            |id: &str, name: &str, media: &str, hidden: bool, separate: bool| MusicLibraryRef {
                id: id.into(),
                name: name.into(),
                media: media.into(),
                hidden,
                separate,
                changed: false,
            };
        MusicInfo {
            accounts: vec![
                MusicAccountInfo {
                    name: "home".into(),
                    kind: "subsonic".into(),
                    status: "ok".into(),
                    ..Default::default()
                },
                MusicAccountInfo {
                    name: "books".into(),
                    kind: "audiobookshelf".into(),
                    status: "ok".into(),
                    libraries: vec![
                        lib("l1", "Hörbücher", "audiobook", false, false),
                        lib("l2", "Hypno", "audiobook", false, true),
                        lib("l3", "Podcasts", "podcast", true, false),
                    ],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn a_line_per_library() {
        let m = info();
        assert_eq!(
            format_libraries(&m, Some("books")).unwrap(),
            "books  audiobook  l1  Hörbücher\nbooks  audiobook  l2  Hypno  separate\nbooks  podcast    l3  Podcasts  hidden\n"
        );
        assert_eq!(
            format_libraries(&m, None).unwrap().lines().next(),
            Some("home  no libraries (subsonic)")
        );
        assert!(format_libraries(&m, Some("x")).is_err());
    }

    #[test]
    fn status_names_them_unless_sharing() {
        let mut m = info();
        assert_eq!(
            libraries_lines(&m),
            "libraries (books): Hörbücher, Hypno (separate), Podcasts (hidden)\n"
        );
        m.hidden = true;
        assert_eq!(
            libraries_lines(&m),
            "libraries (books): 3 (hidden while sharing)\n"
        );
    }
}
