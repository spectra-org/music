{
    # The music app: service, CLI, app window, launcher entry; its home-manager
    # module (with or without the shell's); the keymap probe in qs.
    # The docs site's page of this app (spectra-org.github.io, 147).
    flake.lib.docs.fragments.music = ../../docs;
    flake.homeManagerModules = rec {
        default = {imports = [../home];};
        spectra-music = default;
    };
    perSystem = {
        config,
        inputs',
        lib,
        pkgs,
        ...
    }: let
        kit = inputs'.kit.packages.spectra-qml-kit;
        tree = pkgs.callPackage ../linked.nix {spectra-qml-kit = kit;} (lib.fileset.toSource {
            root = ../..;
            fileset = lib.fileset.unions [../../shell ../../tools/music-keys-test ../../links.txt];
        });
    in {
        packages.spectra-music = pkgs.callPackage ../package.nix {
            inherit (config.packages) spectra-workspace;
            spectra-qml-kit = kit;
        };
        checks.music-keys-test =
            pkgs.runCommand "music-keys-test" {
                nativeBuildInputs = with pkgs; [bash coreutils gnugrep gnused quickshell];
                LANG = "C.UTF-8";
                FONTCONFIG_FILE = pkgs.makeFontsConf {fontDirectories = [];};
            } ''
                export HOME=$TMPDIR
                bash ${tree}/tools/music-keys-test/run.sh
                touch $out
            '';
    };
}
