# spectra-music: the music service, its CLI and the app; usable without Spectra.
{
    lib,
    stdenvNoCC,
    makeWrapper,
    makeDesktopItem,
    copyDesktopItems,
    quickshell,
    mpv-unwrapped,
    callPackage,
    spectra-workspace ? callPackage ./workspace.nix {},
    spectra-qml-kit ? callPackage ((import ./sources.nix).kit + "/qml/nix/package.nix") {},
}:
stdenvNoCC.mkDerivation {
    pname = "spectra-music";
    version = (lib.importTOML ../crates/music-service/Cargo.toml).package.version;

    src = lib.fileset.toSource {
        root = ./..;
        fileset = lib.fileset.unions [
            # Without the home-manager module: no build reads it.
            (lib.fileset.difference ./.. ./home)
        ];
    };

    nativeBuildInputs = [makeWrapper copyDesktopItems];
    dontWrapQtApps = true;

    desktopItems = [
        (makeDesktopItem {
            name = "spectra-music";
            desktopName = "Spectra Music";
            genericName = "Music player";
            comment = "Your Navidrome / Subsonic library";
            exec = "spectra-music app";
            icon = "spectra-music";
            categories = ["AudioVideo" "Audio" "Player"];
            startupWMClass = "spectra-music"; # the app's app id
        })
        # Audiobookshelf's OAuth redirects to spectramusic://oauth?code=… (or, on a server that allows
        # only its phone app's, audiobookshelf://oauth); this hands it to the waiting login, by its state.
        (makeDesktopItem {
            name = "spectra-music-login";
            desktopName = "Spectra Music login";
            comment = "Hands a browser login back to spectra-music login";
            exec = "spectra-music login --callback %u";
            noDisplay = true;
            mimeTypes = ["x-scheme-handler/spectramusic" "x-scheme-handler/audiobookshelf"];
        })
    ];

    dontConfigure = true;
    dontBuild = true;
    installPhase = ''
        runHook preInstall
        install -Dm755 ${spectra-workspace}/bin/spectra-music $out/bin/spectra-music
        mkdir -p $out/share/spectra-music
        # The app and the kit it links to (core, blocks, motion, Look, …, fonts) as files.
        ${spectra-qml-kit.linkIn} shell
        cp -rL shell $out/share/spectra-music/shell
        chmod -R u+w $out/share/spectra-music/shell
        install -Dm644 nix/spectra-music.svg $out/share/icons/hicolor/scalable/apps/spectra-music.svg
        wrapProgram $out/bin/spectra-music \
          --set-default SPECTRA_QS ${quickshell}/bin/qs \
          --set-default SPECTRA_MUSIC $out/bin/spectra-music \
          --set-default SPECTRA_MUSIC_SHELL_DIR $out/share/spectra-music/shell \
          --prefix PATH : ${lib.makeBinPath [mpv-unwrapped]}
        runHook postInstall
    '';

    passthru = {inherit spectra-workspace;};

    meta = {
        description = "Spectra Music: a Navidrome/Subsonic music app and its service (works with or without the Spectra shell)";
        license = lib.licenses.gpl3Only;
        mainProgram = "spectra-music";
    };
}
