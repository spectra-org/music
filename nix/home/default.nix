# programs.spectra.music: the music app, with or without the shell.
import ((import ../sources.nix).kit + "/nix/modules/lib/app.nix") {
    name = "music";
    file = "music.toml";
    package = ../package.nix;
    options = ../options/generated/music.nix;
    quickshell = true;
    what = ''
        the Spectra Music app: spectra-music and its launcher entry
        "Spectra Music" (with or without the shell)'';
    unit = cfg: {
        description = "Spectra Music service (library, player, MPRIS)";
        # --take-over: a service running outside the unit hands over to it.
        exec = "${cfg.package}/bin/spectra-music serve --take-over";
        reload = "${cfg.package}/bin/spectra-music handover";
    };
}
