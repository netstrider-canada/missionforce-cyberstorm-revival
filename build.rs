//! Build script: compiles the C pieces the launcher links statically (the vendored libogg 1.3.6
//! and libvorbis 1.3.7 plus our `src/wav2ogg.c` encoder shim) and the Win32 dialog resources,
//! for the Windows target only. On any other target (host-side `cargo test`) it compiles
//! nothing, so the pure-Rust modules can be tested on a Linux host without a Windows toolchain.
//!
//! Cross-compiling from Linux: `.cargo/config.toml` points `CC_x86_64_pc_windows_gnu` at
//! `x86_64-w64-mingw32-gcc`; windres is `x86_64-w64-mingw32-windres` (override with WINDRES).
//!
//! The libvorbis file list is `libvorbis_la_SOURCES` plus `libvorbisenc_la_SOURCES` from
//! `vendor/libvorbis/lib/Makefile.am` (vorbisfile, the decoder convenience library, is not
//! needed for encoding and is left out). libogg is `libogg_la_SOURCES` from
//! `vendor/libogg/src/Makefile.am`. `tools/cross-check.sh` compiles the same lists for a host
//! test, so keep the two in step.
//!
//! The launcher's own music (design leg 9) is the one piece built for every target: when
//! `CYBERSTORM_LAUNCHER_MUSIC` names a module file with its sidecar `<file>.toml`, [`music`]
//! checks the pair, compiles the vendored libxmp-lite, turns on `cfg(launcher_music)` and hands
//! the credit to the crate as compile-time environment variables. Unset, nothing of it is built.
//!
//! The Credits screen's text (design leg 10) is composed here too, for every target, by
//! [`credits`]: `resources/credits.txt` followed by every licence in full, written to
//! `OUT_DIR/CREDITS-AND-LICENCES.txt`. The exe embeds that file and the release copies it into
//! the zip, so the screen and the zip can never disagree.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// libogg sources (vendor/libogg/src/Makefile.am, libogg_la_SOURCES, .c files only).
const OGG_SOURCES: &[&str] = &["bitwise.c", "framing.c"];

/// libvorbis + libvorbisenc sources (vendor/libvorbis/lib/Makefile.am, .c files only).
const VORBIS_SOURCES: &[&str] = &[
    "mdct.c", "smallft.c", "block.c", "envelope.c", "window.c", "lsp.c", "lpc.c", "analysis.c",
    "synthesis.c", "psy.c", "info.c", "floor1.c", "floor0.c", "res0.c", "mapping0.c",
    "registry.c", "codebook.c", "sharedbook.c", "lookup.c", "bitrate.c", "vorbisenc.c",
];

/// libogg's `config_types.h` is normally written by configure. MinGW never reads it (os_types.h
/// has its own `__MINGW32__` branch), but it is generated anyway so a non-MinGW Windows
/// toolchain finds the header too.
const OGG_CONFIG_TYPES: &str = "\
#ifndef __CONFIG_TYPES_H__
#define __CONFIG_TYPES_H__
#include <stdint.h>
typedef int16_t ogg_int16_t;
typedef uint16_t ogg_uint16_t;
typedef int32_t ogg_int32_t;
typedef uint32_t ogg_uint32_t;
typedef int64_t ogg_int64_t;
typedef uint64_t ogg_uint64_t;
#endif
";

/// libxmp-lite 4.7.4 sources in `vendor/libxmp-lite/src` (every .c file; a unit test in
/// `tests/vendor_lists.rs` pins this list to the folder).
const XMP_SOURCES: &[&str] = &[
    "control.c", "dataio.c", "effects.c", "filetype.c", "filter.c", "flow.c", "format.c", "hio.c",
    "lfo.c", "load.c", "load_helpers.c", "md5.c", "memio.c", "misc.c", "mix_all.c", "mixer.c",
    "period.c", "player.c", "read_event.c", "rng.c", "scan.c", "smix.c", "virtual.c",
    "win32.c",
];

/// libxmp-lite 4.7.4 loaders in `vendor/libxmp-lite/src/loaders` (every .c file).
const XMP_LOADERS: &[&str] = &[
    "common.c", "it_load.c", "itsex.c", "mod_load.c", "s3m_load.c", "sample.c", "xm_load.c",
];

/// Other people's work in Revival: (name, where it is from and what it does here, licence file).
/// Revival's own licence comes first. The order is the order on the Credits screen and in the
/// release's CREDITS-AND-LICENCES.txt (design leg 10, D5). libxmp-lite is added only in a build
/// with a track (it is compiled in only then).
const NOTICES: &[(&str, &str, &str)] = &[
    ("MissionForce: CyberStorm Revival", "https://github.com/netstrider-canada/missionforce-cyberstorm-revival (this program; MIT licence)", "LICENSE"),
    ("libogg", "https://xiph.org/ (built into Revival to encode the music)", "vendor/libogg/COPYING"),
    ("libvorbis", "https://xiph.org/ (built into Revival to encode the music)", "vendor/libvorbis/COPYING"),
    ("rtptool", "https://github.com/kr4uzi/rtptool (built into Revival to read Sierra's 1.1 update data)", "vendor/rtptool/LICENSE"),
    (
        "ogg-winmm (installed beside the game as WINMX.DLL)",
        "https://github.com/ayuanx/ogg-winmm; source: https://github.com/netstrider-canada/missionforce-cyberstorm-revival/tree/main/vendor/ogg-winmm",
        "vendor/ogg-winmm/LICENSE.txt",
    ),
    (
        "Microsoft WebView2 loader (installed beside the manual opener as WebView2Loader.dll)",
        "https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47 (draws Revival's manual window with the Edge engine already on Windows)",
        "resources/help/WebView2-LICENSE.txt",
    ),
];

/// The libxmp-lite notice, present only with a track.
const XMP_NOTICE: (&str, &str, &str) =
    ("libxmp-lite 4.7.4", "https://github.com/libxmp/libxmp (built into Revival to play its own music)", "vendor/libxmp-lite/LICENSE");

/// The launcher music's credit from its sidecar (design leg 9, section 6).
struct Sidecar {
    title: String,
    artist: String,
    link: String,
    licence: String,
}

fn main() {
    let target = env::var("TARGET").unwrap_or_default();
    println!("cargo:rerun-if-changed=build.rs");
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let sidecar = music(&root, &target);
    credits(&root, &out, sidecar.as_ref());
    let with_music = sidecar.is_some();
    if !target.contains("windows") {
        return;
    }
    let ogg = root.join("vendor/libogg");
    let vorbis = root.join("vendor/libvorbis");
    println!("cargo:rerun-if-changed={}", ogg.display());
    println!("cargo:rerun-if-changed={}", vorbis.display());

    // Generated header directory, searched after the vendored include/ (see OGG_CONFIG_TYPES).
    let gen_include = out.join("include");
    fs::create_dir_all(gen_include.join("ogg")).unwrap();
    fs::write(gen_include.join("ogg/config_types.h"), OGG_CONFIG_TYPES).unwrap();

    // The order of the three compiles is the link order cc hands rustc: static archives resolve
    // only forwards, so the shim comes first, then vorbis (which it calls), then ogg (which
    // both call).
    println!("cargo:rerun-if-changed={}", root.join("src/wav2ogg.c").display());
    cc::Build::new()
        .include(ogg.join("include"))
        .include(&gen_include)
        .include(vorbis.join("include"))
        .file(root.join("src/wav2ogg.c"))
        .warnings(true) // our own code: every warning is fixed, not silenced
        .extra_warnings(true)
        .warnings_into_errors(true)
        .compile("wav2ogg");

    // libvorbis + vorbisenc (no vorbisfile)
    cc::Build::new()
        .include(ogg.join("include"))
        .include(&gen_include)
        .include(vorbis.join("include"))
        .include(vorbis.join("lib"))
        .files(VORBIS_SOURCES.iter().map(|f| vorbis.join("lib").join(f)))
        .warnings(false) // third-party code compiled as published by Xiph
        .compile("vorbis");

    // libogg
    cc::Build::new()
        .include(ogg.join("include"))
        .include(&gen_include)
        .files(OGG_SOURCES.iter().map(|f| ogg.join("src").join(f)))
        .warnings(false) // third-party code compiled as published by Xiph
        .compile("ogg");

    resources(&root, &out, with_music);
    winmx(&root);
    csfit(&root);
    help(&root);
}

/// The launcher's own music (design leg 9, section 6). `CYBERSTORM_LAUNCHER_MUSIC` unset or
/// empty: nothing happens and the crate compiles its no-music stubs; returns false. Set: the
/// module file and its sidecar `<file>.toml` must both exist, the sidecar must give `title`,
/// `artist`, `link`, `sha256` and `licence` (one line each, none empty), the file must be an XM
/// (its first 17 bytes `Extended Module: `) whose SHA-256 is the sidecar's; anything else stops
/// the build with one plain sentence. Then libxmp-lite is compiled, `cfg(launcher_music)` turned
/// on, the path and the credit handed to the crate as `REVIVAL_MUSIC_*`, and the credit returned
/// (for the Credits text; its presence also makes windres draw Welcome's Music row).
fn music(root: &Path, target: &str) -> Option<Sidecar> {
    use sha2::{Digest, Sha256};
    println!("cargo:rustc-check-cfg=cfg(launcher_music)");
    println!("cargo:rerun-if-env-changed=CYBERSTORM_LAUNCHER_MUSIC");
    let file = match env::var_os("CYBERSTORM_LAUNCHER_MUSIC") {
        Some(f) if !f.is_empty() => PathBuf::from(f),
        _ => return None,
    };
    let sidecar = PathBuf::from(format!("{}.toml", file.display()));
    println!("cargo:rerun-if-changed={}", file.display());
    println!("cargo:rerun-if-changed={}", sidecar.display());
    let bytes = fs::read(&file).unwrap_or_else(|e| panic!("the launcher music {} could not be read: {e}", file.display()));
    let text = fs::read_to_string(&sidecar)
        .unwrap_or_else(|e| panic!("the launcher music's sidecar {} could not be read: {e}", sidecar.display()));
    let table: toml::Table = text.parse().unwrap_or_else(|e| panic!("{} is not valid TOML: {e}", sidecar.display()));
    let key = |k: &str| -> String {
        let v = table.get(k).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        assert!(!v.is_empty(), "{} has no {k} (title, artist, link, sha256 and licence are all needed)", sidecar.display());
        assert!(!v.contains('\n'), "{}: {k} must be one line", sidecar.display());
        v
    };
    let (title, artist, link, sha, licence) = (key("title"), key("artist"), key("link"), key("sha256"), key("licence"));
    assert!(bytes.starts_with(b"Extended Module: "), "{} is not an XM module (it does not start with \"Extended Module: \")", file.display());
    let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    assert!(got == sha.to_lowercase(), "{} is not the file the sidecar describes (SHA-256 {got}, the sidecar says {sha})", file.display());

    let xmp = root.join("vendor/libxmp-lite");
    println!("cargo:rerun-if-changed={}", xmp.display());
    let mut build = cc::Build::new();
    build
        .include(xmp.join("include/libxmp-lite"))
        .include(xmp.join("src"))
        .files(XMP_SOURCES.iter().map(|f| xmp.join("src").join(f)))
        .files(XMP_LOADERS.iter().map(|f| xmp.join("src/loaders").join(f)))
        .define("LIBXMP_CORE_PLAYER", None)
        .define("LIBXMP_STATIC", None)
        .define("_REENTRANT", None)
        .define("NDEBUG", None)
        .warnings(false); // third-party code compiled as published
    build.compile("xmp-lite");
    if !target.contains("windows") {
        println!("cargo:rustc-link-lib=m"); // libxmp's mixer uses the C maths library on the host
    }
    println!("cargo:rustc-cfg=launcher_music");
    println!("cargo:rustc-env=REVIVAL_MUSIC_FILE={}", file.canonicalize().unwrap_or(file.clone()).display());
    println!("cargo:rustc-env=REVIVAL_MUSIC_TITLE={title}");
    println!("cargo:rustc-env=REVIVAL_MUSIC_ARTIST={artist}");
    println!("cargo:rustc-env=REVIVAL_MUSIC_LINK={link}");
    println!("cargo:rustc-env=REVIVAL_MUSIC_LICENCE={licence}");
    Some(Sidecar { title, artist, link, licence })
}

/// Compose the Credits text (design leg 10, section 6): `resources/credits.txt` with `{version}`
/// filled in and its `{music}` paragraphs kept only with a track (C7), then one block per piece
/// of other people's work with its licence file, paragraphs joined into single lines (C6), then
/// the music's own block with a track. Written to `OUT_DIR/CREDITS-AND-LICENCES.txt` and handed
/// to the crate as `REVIVAL_CREDITS_FILE`. Anything missing or malformed stops the build.
fn credits(root: &Path, out: &Path, music: Option<&Sidecar>) {
    let head_path = root.join("resources/credits.txt");
    println!("cargo:rerun-if-changed={}", head_path.display());
    let head = fs::read_to_string(&head_path).unwrap_or_else(|e| panic!("{} could not be read: {e}", head_path.display()));
    assert!(head.contains("{version}"), "{} has no {{version}}", head_path.display());
    assert!(!head.contains('\t') && !head.contains('\r'), "{} must use LF line ends and no tabs", head_path.display());
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let mut text = String::new();
    let mut skip_blank = false;
    for line in head.replace("{version}", &version).lines() {
        if let Some(rest) = line.strip_prefix("{music}") {
            if music.is_some() {
                text.push_str(rest);
                text.push('\n');
            } else {
                skip_blank = true; // drop the paragraph and the blank line after it
            }
            continue;
        }
        if skip_blank && line.is_empty() {
            skip_blank = false;
            continue;
        }
        skip_blank = false;
        text.push_str(line);
        text.push('\n');
    }
    let mut notices: Vec<(&str, &str, &str)> = NOTICES.to_vec();
    if music.is_some() {
        notices.push(XMP_NOTICE);
    }
    for (name, place, file) in notices {
        let path = root.join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        let licence = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{} could not be read: {e}", path.display()));
        assert!(!licence.trim().is_empty(), "{} is empty", path.display());
        text.push_str(&format!("\n==== {name} ====\n{place}\n\n{}\n", join_paragraphs(&licence)));
    }
    if let Some(m) = music {
        text.push_str(&format!("\n==== Music: {} ====\n{}\n{}\n\n{}\n", m.title, m.artist, m.link, m.licence));
    }
    let file = out.join("CREDITS-AND-LICENCES.txt");
    fs::write(&file, &text).unwrap_or_else(|e| panic!("{} could not be written: {e}", file.display()));
    println!("cargo:rustc-env=REVIVAL_CREDITS_FILE={}", file.display());
}

/// A licence file with each paragraph's lines joined by single spaces, so a wrapping text box
/// shows it without breaking at the file's own line ends (design leg 10, C6). A line starts a new
/// line of its own when the line before it is blank, when it starts a list item (`-`, `*`, `1.`,
/// `a)`), or when it is indented differently from the line before (a centred heading, a
/// signature). No word changes: only line ends inside a paragraph become spaces.
fn join_paragraphs(licence: &str) -> String {
    fn starts_item(t: &str) -> bool {
        let t = t.trim_start();
        if t.starts_with("- ") || t.starts_with("* ") || t.starts_with("o ") {
            return true;
        }
        let first: String = t.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        let after = &t[first.len()..];
        !first.is_empty() && first.len() <= 3 && (after.starts_with(". ") || after.starts_with(") "))
    }
    let mut out = String::new();
    let mut prev_blank = true;
    let mut prev_indent = 0;
    for raw in licence.replace('\r', "").lines() {
        let line = raw.trim_end();
        if line.is_empty() {
            prev_blank = true;
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        // An indented line starts its own line unless it continues an equally indented one
        // (a list item's wrapped lines in the GPL); a centred heading never joins the next.
        let new_line = prev_blank || starts_item(line) || (indent > 0 && indent != prev_indent);
        prev_indent = indent;
        if new_line {
            if !out.is_empty() {
                // A paragraph keeps its blank line before it; a line inside one does not.
                out.push_str(if prev_blank { "\n\n" } else { "\n" });
            }
            out.push_str(line.trim_start());
        } else {
            out.push(' ');
            out.push_str(line.trim_start());
        }
        prev_blank = false;
    }
    out.trim_end().to_string()
}

/// The CD-audio DLL (WINMX.DLL, built by tools/build-ogg-winmm.sh and copied to `resources/` by
/// tools/release.sh) is embedded in the launcher when the file is present at build time:
/// `install.rs` includes it under `cfg(winmx_embedded)`. A build without it reads the DLL from
/// beside the launcher at run time, and the log says so.
fn winmx(root: &Path) {
    println!("cargo:rustc-check-cfg=cfg(winmx_embedded)");
    let dll = root.join("resources/WINMX.DLL");
    println!("cargo:rerun-if-changed={}", dll.display());
    if dll.is_file() {
        println!("cargo:rustc-cfg=winmx_embedded");
    }
}

/// The fit-zoom helper DLL (CSFIT.DLL, built by tools/build-csfit.sh, which copies it to
/// `resources/`; design leg 14, D3) is embedded in the launcher when the file is present at build
/// time, exactly as WINMX.DLL is: `install.rs` includes it under `cfg(csfit_embedded)`. A build
/// without it reads `target/csfit/CSFIT.DLL` or the DLL beside the launcher at run time.
fn csfit(root: &Path) {
    println!("cargo:rustc-check-cfg=cfg(csfit_embedded)");
    let dll = root.join("resources/CSFIT.DLL");
    println!("cargo:rerun-if-changed={}", dll.display());
    if dll.is_file() {
        println!("cargo:rustc-cfg=csfit_embedded");
    }
}

/// mj.Jernigan's rebuilt help file, release r7 (design leg 20). Phase 1 ships it unchanged, so
/// its SHA-256 is pinned: a different file stops the build.
const HELP_CHM_SHA256: &str = "7ceed68795ec4808e7395e37db383acd96371c0bd6570795ffa4e8da606128bf";

/// Microsoft's WebView2 loader (x64), from the WebView2 SDK 1.0.3800.47 as the `webview2-com-sys`
/// 0.39.1 crate carries it, byte for byte the file in the SDK's NuGet package (leg 20's addendum
/// of 2026-12-09). A different file stops the build.
const WEBVIEW2_LOADER_SHA256: &str = "86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5";

/// The offline help (design leg 20): the help file `resources/help/METALSTO.chm`, its licence
/// `RBXIT-HELP-LICENSE.txt` and Revival's note `RBXIT-HELP-README.txt` beside it, and the help
/// opener `resources/MVIEWER2.EXE` and Microsoft's `resources/WebView2Loader.dll` (both put there
/// by tools/build-mviewer2.sh), with the loader's licence `resources/help/WebView2-LICENSE.txt`
/// (committed). When all are present at build time, `cfg(help_embedded)` is turned on and
/// `install.rs` embeds them, as it does CSFIT.DLL. They are build inputs kept out of git (the help file and its licence are a third
/// party's); without them the build has no offline help and install step 11 says so. The help
/// file present but different from the pinned r7 file, or present without its licence or note,
/// stops the build.
fn help(root: &Path) {
    use sha2::{Digest, Sha256};
    println!("cargo:rustc-check-cfg=cfg(help_embedded)");
    let dir = root.join("resources/help");
    let chm = dir.join("METALSTO.chm");
    let licence = dir.join("RBXIT-HELP-LICENSE.txt");
    let note = dir.join("RBXIT-HELP-README.txt");
    let opener = root.join("resources/MVIEWER2.EXE");
    let loader = root.join("resources/WebView2Loader.dll");
    let loader_licence = dir.join("WebView2-LICENSE.txt");
    for f in [&chm, &licence, &note, &opener, &loader, &loader_licence] {
        println!("cargo:rerun-if-changed={}", f.display());
    }
    if !chm.is_file() {
        return;
    }
    let bytes = fs::read(&chm).unwrap_or_else(|e| panic!("{} could not be read: {e}", chm.display()));
    let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    assert!(got == HELP_CHM_SHA256, "{} is not mj.Jernigan's r7 help file (SHA-256 {got}, expected {HELP_CHM_SHA256})", chm.display());
    for f in [&licence, &note] {
        let text = fs::read_to_string(f).unwrap_or_else(|e| panic!("{} must be beside the help file: {e}", f.display()));
        assert!(!text.trim().is_empty(), "{} is empty", f.display());
    }
    if opener.is_file() && loader.is_file() {
        let bytes = fs::read(&loader).unwrap_or_else(|e| panic!("{} could not be read: {e}", loader.display()));
        let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        assert!(got == WEBVIEW2_LOADER_SHA256, "{} is not the pinned WebView2 loader (SHA-256 {got}, expected {WEBVIEW2_LOADER_SHA256})", loader.display());
        let text = fs::read_to_string(&loader_licence).unwrap_or_else(|e| panic!("{} must ship with the loader: {e}", loader_licence.display()));
        assert!(text.contains("Microsoft Corporation"), "{} is not the WebView2 SDK's licence", loader_licence.display());
        println!("cargo:rustc-cfg=help_embedded");
    }
}

/// Dialog templates, icon and manifest, compiled with windres into a COFF object linked into
/// the executable. windres runs inside `resources/` so the .rc's relative includes resolve.
/// With `music`, windres gets `-DREVIVAL_MUSIC=1`, which draws Welcome's Music row (design leg 9,
/// section 7).
fn resources(root: &Path, out: &Path, music: bool) {
    let dir = root.join("resources");
    for f in ["app.rc", "app.manifest", "dialogs.rc", "ids.h", "app.ico", "banner.bmp"] {
        println!("cargo:rerun-if-changed={}", dir.join(f).display());
    }
    // The manifest is embedded as it is (windres does not preprocess it), so its assembly version
    // is written by hand: it must say this crate's version, or a release would carry the old one
    // (0.2.0 nearly shipped with the manifest still at 0.1.0.0).
    let want = format!(
        "name=\"netstrider.CyberStormRevival\" version=\"{}.{}.{}.0\"",
        env::var("CARGO_PKG_VERSION_MAJOR").unwrap(),
        env::var("CARGO_PKG_VERSION_MINOR").unwrap(),
        env::var("CARGO_PKG_VERSION_PATCH").unwrap()
    );
    let manifest = std::fs::read_to_string(dir.join("app.manifest")).expect("resources/app.manifest");
    assert!(manifest.contains(&want), "resources/app.manifest's assemblyIdentity must read {want} (Cargo.toml's version)");
    let windres = env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
    let res = out.join("app.res.o");
    let status = Command::new(&windres)
        .current_dir(&dir)
        .args(["-O", "coff", "-i", "app.rc"])
        // The version block in app.rc takes its numbers from Cargo.toml.
        .arg(format!("-DVER_MAJOR={}", env::var("CARGO_PKG_VERSION_MAJOR").unwrap()))
        .arg(format!("-DVER_MINOR={}", env::var("CARGO_PKG_VERSION_MINOR").unwrap()))
        .arg(format!("-DVER_PATCH={}", env::var("CARGO_PKG_VERSION_PATCH").unwrap()))
        .arg(format!("-DVER_STR=\\\"{}\\\"", env::var("CARGO_PKG_VERSION").unwrap()))
        .args(music.then_some("-DREVIVAL_MUSIC=1"))
        .arg("-o")
        .arg(&res)
        .status()
        .unwrap_or_else(|e| panic!("windres ({windres}) could not be run: {e}"));
    assert!(status.success(), "windres failed on resources/app.rc");
    println!("cargo:rustc-link-arg-bin=CyberStormRevival={}", res.display());

    // The help opener (design leg 20) carries a version block of its own and nothing else.
    println!("cargo:rerun-if-changed={}", dir.join("mviewer2.rc").display());
    let res2 = out.join("mviewer2.res.o");
    let status = Command::new(&windres)
        .current_dir(&dir)
        .args(["-O", "coff", "-i", "mviewer2.rc"])
        .arg(format!("-DVER_MAJOR={}", env::var("CARGO_PKG_VERSION_MAJOR").unwrap()))
        .arg(format!("-DVER_MINOR={}", env::var("CARGO_PKG_VERSION_MINOR").unwrap()))
        .arg(format!("-DVER_PATCH={}", env::var("CARGO_PKG_VERSION_PATCH").unwrap()))
        .arg(format!("-DVER_STR=\\\"{}\\\"", env::var("CARGO_PKG_VERSION").unwrap()))
        .arg("-o")
        .arg(&res2)
        .status()
        .unwrap_or_else(|e| panic!("windres ({windres}) could not be run: {e}"));
    assert!(status.success(), "windres failed on resources/mviewer2.rc");
    println!("cargo:rustc-link-arg-bin=mviewer2={}", res2.display());
}
