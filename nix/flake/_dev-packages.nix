pkgs:
with pkgs; [
    mpv-unwrapped # the player
    socat
    dbus
    xvfb # tools/build-test: the app on a private X server
    coreutils
]
