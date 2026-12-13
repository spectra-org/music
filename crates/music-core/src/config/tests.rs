use super::*;

fn parse(s: &str) -> Config {
    toml::from_str(s).unwrap()
}

fn err(s: &str) -> String {
    parse(s).validate().unwrap_err().to_string()
}

const ACCOUNT: &str =
    "[[accounts]]\nname = \"home\"\nurl = \"https://music.example.invalid\"\nusername = \"me\"\n";

#[test]
fn defaults() {
    let c = Config::default();
    assert!(!c.enable);
    assert_eq!(c.place, Place::Window);
    assert_eq!(c.position, Position::Right);
    assert_eq!(c.home.len(), 4);
    c.validate().unwrap();
    let c = parse(ACCOUNT);
    c.validate().unwrap();
    assert_eq!(c.accounts[0].key(), "music/home");
    assert_eq!(c.accounts[0].proxy_key(), "music/home/proxy");
    assert_eq!(c.accounts[0].proxy_user(), Some("me"));
}

#[test]
fn window_place_and_mode() {
    let c = Config::default();
    assert_eq!((c.place, c.window), (Place::Window, WindowMode::Float));
    let c = parse("place = \"window\"\nwindow = \"tile\"");
    assert_eq!(c.window, WindowMode::Tile);
    c.validate().unwrap();
    assert_eq!(parse("window = \"rules\"").window.as_str(), "rules");
    // center is fine for a window (only drawer and dock need an edge).
    parse("position = \"center\"").validate().unwrap();
    assert!(toml::from_str::<Config>("window = \"tiled\"").is_err());
}

#[test]
fn shuffle_button_off_by_default() {
    // No shuffle button in the controls unless asked for.
    assert!(!Config::default().shuffle_button);
    assert!(parse("shuffle_button = true").shuffle_button);
    assert!(toml::from_str::<Config>("shuffle_button = \"yes\"").is_err());
}

#[test]
fn window_close_hides_by_default() {
    // Closing the app window hides it; "quit" ends the app.
    assert_eq!(Config::default().close, CloseMode::Hide);
    assert_eq!(parse("close = \"quit\"").close.as_str(), "quit");
    assert_eq!(parse("close = \"hide\"").close, CloseMode::Hide);
    assert_eq!(Config::default().decorations, Decorations::Auto);
    assert_eq!(parse("decorations = \"app\"").decorations, Decorations::App);
    assert!(toml::from_str::<Config>("close = \"exit\"").is_err());
}

#[test]
fn places_and_positions() {
    assert!(err("place = \"drawer\"\nposition = \"top-left\"").contains("drawer"));
    assert!(err("place = \"dock\"\nposition = \"center\"").contains("dock"));
    parse("place = \"widget\"\nposition = \"center\"")
        .validate()
        .unwrap();
    parse("place = \"dock\"\nposition = \"bottom-left\"")
        .validate()
        .unwrap();
    assert!(toml::from_str::<Config>("place = \"sideways\"").is_err());
}

#[test]
fn sync_and_cache_limits() {
    let c = Config::default();
    assert_eq!((c.refresh_min, c.cover_cache_mb), (60, 500));
    assert!(err("refresh_min = 4").contains("refresh_min"));
    assert!(err("refresh_min = 1441").contains("refresh_min"));
    assert!(err("audio_rate = 7999").contains("audio_rate"));
    assert!(err("audio_rate = 400000").contains("audio_rate"));
    assert_eq!(
        toml::from_str::<Config>("audio_rate = 48000")
            .unwrap()
            .audio_rate,
        48_000
    );
    assert!(err("cover_cache_mb = 10").contains("cover_cache_mb"));
    parse("refresh_min = 5\ncover_cache_mb = 20")
        .validate()
        .unwrap();
}

#[test]
fn lyrics_section() {
    let l = Config::default().lyrics;
    assert!(l.enable && !l.online);
    assert_eq!((l.offset_ms, l.look), (0, LyricsLook::Cover));
    let c = parse("[lyrics]\nonline = true\noffset_ms = -250\nlook = \"strip\"");
    c.validate().unwrap();
    assert!(c.lyrics.online);
    assert_eq!(
        (c.lyrics.offset_ms, c.lyrics.look.as_str()),
        (-250, "strip")
    );
    assert!(err("[lyrics]\noffset_ms = 60001").contains("offset_ms"));
    assert!(toml::from_str::<Config>("[lyrics]\nlook = \"karaoke\"").is_err());
    assert!(toml::from_str::<Config>("[lyrics]\nlang = \"de\"").is_err());
}

#[test]
fn search_section() {
    assert!(Config::default().search.history);
    assert!(!parse("[search]\nhistory = false").search.history);
    assert!(toml::from_str::<Config>("[search]\nsize = 3").is_err());
}

#[test]
fn home_once_each() {
    assert!(err("home = [\"recent\", \"recent\"]").contains("twice"));
    assert!(toml::from_str::<Config>("home = [\"bogus\"]").is_err());
}

#[test]
fn accounts_checked() {
    // Any number, names unique, only Subsonic built.
    assert!(err(&format!("{ACCOUNT}{ACCOUNT}")).contains("used twice"));
    let two = format!("{ACCOUNT}{}", ACCOUNT.replace("\"home\"", "\"work\""));
    let c = parse(&two);
    c.validate().unwrap();
    assert_eq!(c.accounts[1].name, "work");
    // Audiobookshelf: an API token, no Subsonic password.
    let abs = "[[accounts]]\nname = \"books\"\nkind = \"audiobookshelf\"\nurl = \"https://abs.example.invalid\"\n";
    parse(abs).validate().unwrap();
    parse(&format!("{abs}api_key_file = \"/run/t\"\n"))
        .validate()
        .unwrap();
    parse(&format!(
        "{abs}proxy_auth = \"basic\"\nproxy_username = \"me\"\n"
    ))
    .validate()
    .unwrap();
    for bad in [
        "username = \"me\"",
        "password_file = \"/run/p\"",
        "password_command = \"pass x\"",
        "max_bit_rate = 128",
        "format = \"mp3\"",
    ] {
        let e = err(&format!("{abs}{bad}\n"));
        assert!(e.contains("audiobookshelf"), "{bad}: {e}");
    }
    let e = err(&format!("{abs}proxy_auth = \"basic\"\n"));
    assert!(e.contains("proxy_username"), "{e}");
    let e = err(&format!(
        "{abs}proxy_auth = \"basic\"\nproxy_username = \"me\"\nproxy_same = true\n"
    ));
    assert!(e.contains("proxy_same"), "{e}");
    // Libraries hidden or kept apart.
    let c = parse(&format!(
        "{abs}hide_libraries = [\"Hypno\"]\nseparate_libraries = [\"Kids\", \"lib_x\"]\n"
    ));
    c.validate().unwrap();
    assert_eq!(c.accounts[0].hide_libraries, ["Hypno"]);
    assert_eq!(c.accounts[0].separate_libraries, ["Kids", "lib_x"]);
    let e = err(&format!(
        "{abs}hide_libraries = [\"Hypno\"]\nseparate_libraries = [\"hypno\"]\n"
    ));
    assert!(e.contains("both"), "{e}");
    assert!(err(&format!("{abs}hide_libraries = [\" \"]\n")).contains("hide_libraries"));
    assert!(err(&format!("{ACCOUNT}separate_libraries = [\"x\"]\n")).contains("audiobookshelf"));
    assert!(names_library("Hypno", "lib_1", "hypno"));
    assert!(names_library("lib_1", "lib_1", "Hypno"));
    assert!(!names_library("LIB_1", "lib_1", "Hypno"));
    assert!(err(&format!("{ACCOUNT}kind = \"jellyfin\"\n")).contains("not built yet"));
    parse(&format!("{ACCOUNT}kind = \"subsonic\"\n"))
        .validate()
        .unwrap();
    assert!(toml::from_str::<Config>(&format!("{ACCOUNT}kind = \"ftp\"\n")).is_err());
    assert!(
        err("[[accounts]]\nname = \"x\"\nurl = \"http://music.example.invalid\"\nusername = \"me\"\n")
            .contains("https")
    );
    parse("[[accounts]]\nname = \"x\"\nurl = \"http://127.0.0.1:4533\"\nusername = \"me\"\n")
        .validate()
        .unwrap();
    assert!(
        err("[[accounts]]\nname = \"x\"\nurl = \"https://me:pw@m.invalid\"\nusername = \"me\"\n")
            .contains("user or password")
    );
    assert!(err("[[accounts]]\nname = \"x\"\nurl = \"https://m.invalid\"\n").contains("username"));
    parse("[[accounts]]\nname = \"x\"\nurl = \"https://m.invalid\"\napi_key_file = \"/k\"\n")
        .validate()
        .unwrap();
    assert!(err(&format!("{ACCOUNT}password_command = \" \"\n")).contains("password_command"));
    assert!(err(&format!("{ACCOUNT}format = \"op us\"\n")).contains("format"));
    assert!(err(&format!("{ACCOUNT}max_bit_rate = 9000\n")).contains("max_bit_rate"));
    assert!(
        err(&format!(
            "{ACCOUNT}proxy_auth = \"basic\"\nproxy_same = true\nproxy_password_file = \"/p\"\n"
        ))
        .contains("proxy_same")
    );
    assert!(
        toml::from_str::<Config>(&format!("{ACCOUNT}password = \"secret\"\n")).is_err(),
        "no password in the config"
    );
}

#[test]
fn autoplay_defaults_and_checks() {
    // On by default, 50 tracks of history, the Subsonic source.
    let c = Config::default();
    assert!(c.autoplay.enable);
    assert_eq!(c.autoplay.history, 50);
    assert_eq!(c.autoplay.source, AutoplaySource::Subsonic);
    let c = parse("[autoplay]\nenable = false\nhistory = 200\nsource = \"subsonic\"");
    assert!(!c.autoplay.enable);
    assert_eq!(c.autoplay.history, 200);
    c.validate().unwrap();
    assert!(err("[autoplay]\nhistory = 5000").contains("autoplay: history must be 0-1000"));
    // Not built yet: a clear error, not a silent fallback.
    let e = err("[autoplay]\nsource = \"audiomuse\"");
    assert!(e.contains("\"audiomuse\" is not built yet"), "{e}");
    assert!(toml::from_str::<Config>("[autoplay]\nsource = \"lastfm\"").is_err());
    assert!(toml::from_str::<Config>("[autoplay]\nmix = 3").is_err());
}

#[test]
fn spoken_defaults_and_ranges() {
    let c = parse("");
    assert_eq!(c.spoken, crate::config::Spoken::default());
    assert!(c.spoken.smart_rewind);
    assert_eq!(
        (c.spoken.rewind_max_s, c.spoken.progress_refresh_s),
        (30, 60)
    );
    let c = parse("[spoken]\nsmart_rewind = false\nrewind_max_s = 10\nprogress_refresh_s = 0");
    assert!(!c.spoken.smart_rewind && c.spoken.rewind_max_s == 10);
    assert!(c.validate().is_ok());
    for bad in ["rewind_max_s = 301", "progress_refresh_s = 5"] {
        let c: Config = toml::from_str(&format!("[spoken]\n{bad}")).unwrap();
        assert!(c.validate().is_err(), "{bad}");
    }
}

#[test]
fn podcasts_defaults_and_values() {
    // Oldest first, the next episode queued.
    let c = Config::default();
    assert_eq!(c.podcasts.order, PodcastOrder::Oldest);
    assert!(c.podcasts.play_next);
    let c = parse("[podcasts]\norder = \"newest\"\nplay_next = false");
    assert_eq!(c.podcasts.order, PodcastOrder::Newest);
    assert!(!c.podcasts.play_next);
    c.validate().unwrap();
    assert!(toml::from_str::<Config>("[podcasts]\norder = \"random\"").is_err());
    assert!(toml::from_str::<Config>("[podcasts]\nnext = true").is_err());
}
