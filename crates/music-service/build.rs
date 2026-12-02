//! Bakes the path of mpv into dev builds (`SPECTRA_MPV_FALLBACK`), so the
//! service finds mpv however it is started. Builds always run in the dev
//! shell or the Nix build, where mpv is on PATH; an explicit
//! `SPECTRA_MPV_FALLBACK` in the build environment wins. Nothing found:
//! nothing baked (the service then relies on SPECTRA_MPV or PATH at run time).
//!
//! qs (`SPECTRA_QS_FALLBACK`) is baked by the kit crate spectra-qsapp.
fn main() {
    println!("cargo:rerun-if-env-changed=PATH");
    bake("SPECTRA_MPV_FALLBACK", "mpv");
}

/// `var` from the build environment, else `bin` on PATH, as a compile-time
/// env of the crate.
fn bake(var: &str, bin: &str) {
    println!("cargo:rerun-if-env-changed={var}");
    let found = std::env::var(var)
        .ok()
        .filter(|p| !p.is_empty())
        .or_else(|| {
            let path = std::env::var_os("PATH")?;
            std::env::split_paths(&path)
                .map(|d| d.join(bin))
                .find(|c| c.is_file())
                .map(|c| c.to_string_lossy().into_owned())
        });
    if let Some(p) = found {
        println!("cargo:rustc-env={var}={p}");
    }
}
