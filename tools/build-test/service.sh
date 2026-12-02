#!/bin/sh
# See run.sh. Args: <repo> <spectra-music binary>. Prints PASS or FAIL lines.
set -u
SRC=$2
T=$(mktemp -d /tmp/lcx108.XXXX)
mkdir -p "$T/a/bin" "$T/b/bin" "$T/run" "$T/state" "$T/cfg/spectra"
cp "$SRC" "$T/a/bin/.spectra-music-wrapped"
printf '#!/bin/sh\nexec %s "$@"\n' "$T/a/bin/.spectra-music-wrapped" >"$T/a/bin/spectra-music"
chmod +x "$T/a/bin/spectra-music"
cp "$SRC" "$T/b/bin/spectra-music"
export XDG_RUNTIME_DIR="$T/run" XDG_STATE_HOME="$T/state" XDG_CONFIG_HOME="$T/cfg"
export SPECTRA_MUSIC_CONFIG="$T/cfg/spectra/music.toml" SPECTRA_SERVICES=spawn SPECTRA_MPV_ARGS=--ao=null
unset SPECTRA_MUSIC SPECTRA_SOCKET
: >"$SPECTRA_MUSIC_CONFIG"
S="$T/run/spectra-music.sock"
hello() { timeout 1 socat -u UNIX-CONNECT:"$S" - 2>/dev/null | head -1; }
check() { if [ "$2" = "$3" ]; then echo "PASS $1"; else echo "FAIL $1: got '$2', want '$3'"; fi; }

"$T/a/bin/spectra-music" serve >"$T/a.log" 2>&1 &
APID=$!
for _ in $(seq 50); do
    hello | grep -q hello && break
    sleep 0.1
done
check "A reports its real executable" "$(hello | sed -n 's/.*"exe":"\([^"]*\)".*/\1/p')" "$T/a/bin/.spectra-music-wrapped"

socat -u UNIX-RECV:"$T/notify" OPEN:"$T/notify.out",creat,append &
NPID=$!
sleep 0.2
NOTIFY_SOCKET="$T/notify" "$T/b/bin/spectra-music" handover >/dev/null
# handover returns at once; B takes over once it was reparented.
for _ in $(seq 50); do
    hello | grep -q "$T/b/bin" && break
    sleep 0.1
done
H=$(hello)
NEW=$(echo "$H" | sed -n 's/.*"pid":\([0-9]*\).*/\1/p')
check "B took over" "$(echo "$H" | sed -n 's/.*"exe":"\([^"]*\)".*/\1/p')" "$T/b/bin/spectra-music"
sleep 0.5
check "B told systemd it is the main process" "$(cat "$T/notify.out" 2>/dev/null)" "MAINPID=$NEW"
wait "$APID" 2>/dev/null
check "A is gone" "$(kill -0 "$APID" 2>/dev/null && echo alive || echo gone)" gone
"$T/b/bin/spectra-music" quit >/dev/null
kill "$NPID" 2>/dev/null
rm -r "$T"
