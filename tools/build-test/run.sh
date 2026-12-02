#!/usr/bin/env bash
# Stale builds, end to end and isolated: two "installs" in temp dirs.
#   service.sh  the music service of install A (behind a Nix-style wrapper)
#               runs; install B's `handover` (the systemd unit's reload) takes
#               over: hello's exe moves to B, B sends MAINPID to NOTIFY_SOCKET
#               (a datagram listener here), A is gone
#   app.sh      the music app from the checkout (A) and a copy (B): opening
#               B while A runs makes A quit; B again is asked; A again: B quits
# Private bus (dbus-run-session, no Wayland/X/Hyprland of the session),
# temp runtime, state and config dirs; the app on a private Xvfb
# (-nolisten unix). Never the user's service, app, socket or keyring.
# nix develop -c tools/build-test/run.sh [service|app ...]
# Binary: SPECTRA_MUSIC_BIN, else target/debug/spectra-music (cargo build).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
bin=${SPECTRA_MUSIC_BIN:-${CARGO_TARGET_DIR:-$repo/target}/debug/spectra-music}
[ -x "$bin" ] || {
    echo "run.sh: no $bin (cargo build -p spectra-music)" >&2
    exit 1
}
tests=("${@:-service app}")
for t in ${tests[@]}; do
    echo "== $t"
    env -u WAYLAND_DISPLAY -u DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE -u DBUS_SESSION_BUS_ADDRESS \
        dbus-run-session -- "$here/$t.sh" "$repo" "$bin" 2>&1 |
        grep -vE 'dbus-daemon|xdg-desktop-portal|xdph|wayland compositor|connection to the bus|sd_bus_process' || true
done
