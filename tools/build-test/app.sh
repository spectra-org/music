#!/usr/bin/env bash
# See run.sh. Args: <repo> <spectra-music binary>. Prints PASS or FAIL lines.
set -u
REPO=$1 BIN=$2
QS=$(command -v qs)
T=$(mktemp -d /tmp/lcx108a.XXXX)
mkdir -p "$T/run" "$T/state" "$T/cfg/spectra"
cp -rL "$REPO/apps/music/shell" "$T/b"
chmod -R u+w "$T/b"
A=$(cd "$REPO/apps/music/shell" && pwd -P)
B="$T/b"
. "$REPO/tools/lib/xvfb.sh"
xvfb_up 1280x800x24 "$T/xvfb.log" || exit 1
export DISPLAY="$XVFB_DISPLAY" QT_QPA_PLATFORM=xcb LIBGL_ALWAYS_SOFTWARE=1
export XDG_RUNTIME_DIR="$T/run" XDG_STATE_HOME="$T/state" XDG_CONFIG_HOME="$T/cfg"
export SPECTRA_MUSIC_CONFIG="$T/cfg/spectra/music.toml" SPECTRA_SERVICES=spawn
# The app never starts a real service here.
SPECTRA_MUSIC=$(command -v true)
export SPECTRA_MUSIC SPECTRA_SOCKET="$T/run/s"
: >"$SPECTRA_MUSIC_CONFIG"
# "<pid> <entry>" per running app instance.
list() { {
    "$QS" list -a -j 2>/dev/null | tr -d ' \n'
    echo
} | sed 's/},{/}\n{/g' | sed -n 's/.*"config_path":"\([^"]*\)".*"pid":\([0-9]*\).*/\2 \1/p'; }
# Waits until exactly one instance runs, from <entry>, the same one twice
# half a second apart (an app being replaced takes a moment to go); prints
# its pid.
one_from() {
    local i l prev=""
    for i in $(seq 100); do
        l=$(list)
        if [ -n "$l" ] && [ "$(printf '%s\n' "$l" | wc -l)" = 1 ] && [ "${l#* }" = "$1" ]; then
            if [ "$l" = "$prev" ]; then
                echo "${l%% *}"
                return 0
            fi
            prev=$l
            sleep 0.5
            continue
        fi
        prev=""
        sleep 0.1
    done
    return 1
}
check() { if [ "$2" = "$3" ]; then echo "PASS $1"; else echo "FAIL $1: got '$2', want '$3'"; fi; }

"$BIN" app open --qs "$QS" --shell-dir "$A" >/dev/null
one_from "$A/music-app.qml" >/dev/null && echo "PASS A runs" || echo "FAIL A does not run: $(list | tr '\n' ';')"
"$BIN" app open --qs "$QS" --shell-dir "$B" >/dev/null
pb=$(one_from "$B/music-app.qml") && echo "PASS B replaced A" || echo "FAIL B did not replace A: $(list | tr '\n' ';')"
"$BIN" app open --qs "$QS" --shell-dir "$B" >/dev/null
sleep 1
check "B again is asked, not started" "$(one_from "$B/music-app.qml")" "${pb:-}"
"$BIN" app open --qs "$QS" --shell-dir "$A" >/dev/null
one_from "$A/music-app.qml" >/dev/null && echo "PASS A replaced B" || echo "FAIL A did not replace B: $(list | tr '\n' ';')"
for s in "$A" "$B"; do "$BIN" app quit --qs "$QS" --shell-dir "$s" >/dev/null; done
sleep 1
check "none left" "$(list | wc -l)" 0
kill "$XVFB_PID" 2>/dev/null
wait "$XVFB_PID" 2>/dev/null
rm -r "$T"
