//! mpv's command-line options.

/// mpv's options (before the IPC socket and `extra_args`).
///
/// Output: mpv itself never resamples at a join. With
/// `--gapless-audio=yes` the device kept the first file's rate for the whole
/// session, so every later album at another rate went through a resampler
/// that mpv starts afresh for each file: about 1 ms of error at -29 dB at
/// every join (heard as a dip). `audio_rate = 0` (default): the output
/// follows each file (`weak`: kept while the rate and channels stay, which
/// they do within an album, so joins are bit-exact; a rate change between
/// tracks reopens it, about 20 ms of silence) and PipeWire resamples, without
/// seams since its stream stays. A fixed rate: never reopened, mpv resamples
/// other rates (the seam at their joins). Always float and stereo, so a
/// sample format or a mono track never reopens it.
pub fn mpv_args(audio_rate: u32, log: bool) -> Vec<String> {
    let mut a: Vec<String> = [
        "--idle=yes",
        "--no-video",
        "--no-config",
        "--load-scripts=no",
        "--ytdl=no",
        "--input-default-bindings=no",
        "--audio-display=no",
        // The next track (queued as soon as one starts) opens and buffers
        // while this one plays, so a slow server or proxy never leaves a
        // pause between tracks (measured: 168 ms lost at
        // 600 ms round trip without it, 4 ms with).
        "--prefetch-playlist=yes",
        "--audio-format=float",
        "--audio-channels=stereo",
        // The PipeWire stream is "spectra": the media widget's
        // volume finds the own player by it.
        "--audio-client-name=spectra",
        "--title=Spectra",
    ]
    .map(String::from)
    .into();
    if audio_rate == 0 {
        a.push("--gapless-audio=weak".into());
    } else {
        a.push("--gapless-audio=yes".into());
        a.push(format!("--audio-samplerate={audio_rate}"));
    }
    if log {
        // Messages on stdout (no status line, no tags), read by `write_log`.
        a.extend(
            [
                "--terminal=yes",
                "--quiet",
                "--msg-level=all=v",
                "--msg-time",
                "--display-tags=",
            ]
            .map(String::from),
        );
    } else {
        a.push("--no-terminal".into());
    }
    a
}
