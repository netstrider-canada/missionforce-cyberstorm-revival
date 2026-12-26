//! Build script: compiles the C pieces the launcher links statically (the vendored libogg 1.3.6
//! and libvorbis 1.3.7 plus our `src/wav2ogg.c` encoder shim) and the Win32 dialog resources,
//! for the Windows target only. On any other target (host-side `cargo test`) it compiles
//! nothing, so the pure-Rust modules can be tested on a Linux host without a Windows toolchain.
//!
//! Cross-compiling from Linux: `.cargo/config.toml` points `CC_x86_64_pc_windows_gnu` at
//! `x86_64-w64-mingw32-gcc`; windres is `x86_64-w64-mingw32-windres` (override with WINDRES).
//! On a Windows build machine with MSYS2's MinGW-w64, which has the compiler under that name but
//! `windres` and `ar` only under their plain names, the plain names are used when the prefixed
//! ones are not on PATH ([`c_build`], [`cross_tool`]); on Linux nothing changes.
//!
//! The libvorbis file list is `libvorbis_la_SOURCES` plus `libvorbisenc_la_SOURCES` from
//! `vendor/libvorbis/lib/Makefile.am` (vorbisfile, the decoder convenience library, is not
//! needed for encoding and is left out). libogg is `libogg_la_SOURCES` from
//! `vendor/libogg/src/Makefile.am`. `tools/cross-check.sh` compiles the same lists for a host
//! test, so keep the two in step.
//!
//! The launcher's own music is the one piece built for every target: when
//! `CYBERSTORM_LAUNCHER_MUSIC` names a module file with its sidecar `<file>.toml`, [`music`]
//! checks the pair, compiles the vendored libxmp-lite, turns on `cfg(launcher_music)` and hands
//! the credit to the crate as compile-time environment variables. Unset, nothing of it is built.
//!
//! The Credits screen's text is composed here too, for every target, by
//! [`credits`]: `resources/credits.txt` followed by every licence in full, written to
//! `OUT_DIR/CREDITS-AND-LICENCES.txt`. The exe embeds that file and the release copies it into
//! the zip, so the screen and the zip can never disagree.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

// The build's pure rules (no files, no environment), shared with the library's test build so
// the host `cargo test` checks them.
#[path = "src/build_rules.rs"]
mod build_rules;
use build_rules::{Sidecar, join_paragraphs};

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
/// release's CREDITS-AND-LICENCES.txt. libxmp-lite is added only in a build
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

fn main() {
    let target = env::var("TARGET").unwrap_or_default();
    println!("cargo:rerun-if-changed=build.rs");
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let sidecar = music(&root, &target);
    // The mod loader's credit is in a build that carries the loader (see modlayer below).
    credits(&root, &out, sidecar.as_ref(), root.join("resources/injector.dll").is_file());
    let with_music = sidecar.is_some();
    // The mod layer is decided for every target, so a host build of the tests in a copy with the
    // loader present can carry it too; it compiles nothing.
    modlayer(&root);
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
    c_build()
        .include(ogg.join("include"))
        .include(&gen_include)
        .include(vorbis.join("include"))
        .file(root.join("src/wav2ogg.c"))
        .warnings(true) // our own code: every warning is fixed, not silenced
        .extra_warnings(true)
        .warnings_into_errors(true)
        .compile("wav2ogg");

    // libvorbis + vorbisenc (no vorbisfile)
    c_build()
        .include(ogg.join("include"))
        .include(&gen_include)
        .include(vorbis.join("include"))
        .include(vorbis.join("lib"))
        .files(VORBIS_SOURCES.iter().map(|f| vorbis.join("lib").join(f)))
        .warnings(false) // third-party code compiled as published by Xiph
        .compile("vorbis");

    // libogg
    c_build()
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

/// The launcher's own music. `CYBERSTORM_LAUNCHER_MUSIC` unset or
/// empty: nothing happens and the crate compiles its no-music stubs; returns false. Set: the
/// module file and its sidecar `<file>.toml` must both exist, the sidecar must give `title`,
/// `artist`, `link`, `sha256` and `licence` (one line each, none empty), the file must be an XM
/// (its first 17 bytes `Extended Module: `) whose SHA-256 is the sidecar's; anything else stops
/// the build with one plain sentence. Then libxmp-lite is compiled, `cfg(launcher_music)` turned
/// on, the path and the credit handed to the crate as `REVIVAL_MUSIC_*`, and the credit returned
/// (for the Credits text; its presence also makes windres draw Welcome's Music row).
fn music(root: &Path, target: &str) -> Option<Sidecar> {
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
    let credit = build_rules::parse_sidecar(&text, &sidecar.display().to_string()).unwrap_or_else(|e| panic!("{e}"));
    build_rules::check_music(&bytes, &credit.sha256, &file.display().to_string()).unwrap_or_else(|e| panic!("{e}"));

    let xmp = root.join("vendor/libxmp-lite");
    println!("cargo:rerun-if-changed={}", xmp.display());
    let mut build = c_build();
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
    println!("cargo:rustc-env=REVIVAL_MUSIC_TITLE={}", credit.title);
    println!("cargo:rustc-env=REVIVAL_MUSIC_ARTIST={}", credit.artist);
    println!("cargo:rustc-env=REVIVAL_MUSIC_LINK={}", credit.link);
    println!("cargo:rustc-env=REVIVAL_MUSIC_LICENCE={}", credit.licence);
    Some(credit)
}

/// Compose the Credits text: `resources/credits.txt` with `{version}`
/// filled in, its `{music}` paragraphs kept only with a track and its `{modlayer}` ones only with
/// the mod loader, then one block per piece
/// of other people's work with its licence file, paragraphs joined into single lines, then
/// the music's own block with a track. Written to `OUT_DIR/CREDITS-AND-LICENCES.txt` and handed
/// to the crate as `REVIVAL_CREDITS_FILE`. Anything missing or malformed stops the build.
fn credits(root: &Path, out: &Path, music: Option<&Sidecar>, modlayer: bool) {
    let head_path = root.join("resources/credits.txt");
    println!("cargo:rerun-if-changed={}", head_path.display());
    let head = fs::read_to_string(&head_path).unwrap_or_else(|e| panic!("{} could not be read: {e}", head_path.display()));
    assert!(head.contains("{version}"), "{} has no {{version}}", head_path.display());
    assert!(!head.contains('\t') && !head.contains('\r'), "{} must use LF line ends and no tabs", head_path.display());
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let mut text = build_rules::credits_head(&head, &version, music.is_some(), modlayer);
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
/// `resources/`) is embedded in the launcher when the file is present at build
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

/// The mod layer's loader (injector.dll, built by tools/build-modlayer.sh from vendor/cs-merger,
/// which copies it to `resources/`) is embedded in the launcher when the file is
/// present at build time: `install.rs` includes it under `cfg(modlayer_embedded)`. A build
/// without it, which is every public build, installs no mod layer and never looks for the file
/// at run time. tools/release.sh refuses to build a release while the file is present.
///
/// The mods: `resources/mods/` holds `<name>.dll` and its description
/// `<name>.toml` for each mod tools/build-modlayer.sh was asked to embed (`--embed-mod`). They
/// are listed in `OUT_DIR/modlayer_mods.rs`, which `install.rs` includes, only when the loader is
/// embedded too; otherwise the list is empty and no byte of a mod is in the launcher. A file
/// there without its pair, or with a name that is not plain, stops the build.
///
/// Run for every target (it compiles nothing), so the host tests of a copy with the
/// loader present build the game with it as the launcher would.
fn modlayer(root: &Path) {
    println!("cargo:rustc-check-cfg=cfg(modlayer_embedded)");
    let dll = root.join("resources/injector.dll");
    println!("cargo:rerun-if-changed={}", dll.display());
    let embedded = dll.is_file();
    if embedded {
        println!("cargo:rustc-cfg=modlayer_embedded");
    }
    let dir = root.join("resources/mods");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut names: Vec<String> = Vec::new();
    if let Ok(rd) = fs::read_dir(&dir) {
        for e in rd.flatten() {
            let file = e.file_name().to_string_lossy().into_owned();
            println!("cargo:rerun-if-changed={}", e.path().display());
            let Some((stem, _)) = build_rules::mod_file(&file) else {
                panic!("resources/mods/{file} is not a mod's <name>.dll or <name>.toml");
            };
            if !names.iter().any(|n| n == stem) {
                names.push(stem.to_string());
            }
        }
    }
    names.sort();
    let mut list = String::from("// Written by build.rs: the mods embedded with the loader, as (description, DLL).\n&[\n");
    for n in &names {
        let (toml, dll) = (dir.join(format!("{n}.toml")), dir.join(format!("{n}.dll")));
        if !toml.is_file() || !dll.is_file() {
            panic!("resources/mods/{n}: a mod needs both {n}.dll and {n}.toml (tools/build-modlayer.sh --embed-mod writes them)");
        }
        if embedded {
            list += &format!("    (include_str!({:?}), include_bytes!({:?}) as &[u8]),\n", toml.display().to_string(), dll.display().to_string());
        }
    }
    list += "]\n";
    if !embedded && !names.is_empty() {
        println!("cargo:warning=resources/mods holds {} mod(s) but there is no resources/injector.dll, so this build embeds no mod", names.len());
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::write(out.join("modlayer_mods.rs"), list).unwrap();
    fs::write(out.join("modlayer_fixture.rs"), mods_fixture()).unwrap();
}

/// A fixture build (the Mods tab): `CYBERSTORM_MODS_FIXTURE` names a folder
/// of made-up mod descriptions (`tests/fixtures/mods-tab/`), listed for the Settings screen only,
/// so the tab can be looked at with its groups, its scroll bar and its settings. They have no DLL
/// and are never installed; such a build says "TEST BUILD" in the Settings title, and
/// tools/release.sh refuses to run while the variable is set. Returns the text of
/// `OUT_DIR/modlayer_fixture.rs` (an empty list in every other build) and sets `cfg(mods_fixture)`.
fn mods_fixture() -> String {
    println!("cargo:rustc-check-cfg=cfg(mods_fixture)");
    println!("cargo:rerun-if-env-changed=CYBERSTORM_MODS_FIXTURE");
    let Some(dir) = env::var_os("CYBERSTORM_MODS_FIXTURE").filter(|d| !d.is_empty()).map(PathBuf::from) else {
        return "&[]\n".into();
    };
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("CYBERSTORM_MODS_FIXTURE: {}: {e}", dir.display()))
        .flatten()
        .map(|e| e.path())
        .collect();
    files.sort();
    let mut list = String::from("// Written by build.rs: a fixture build's made-up mod descriptions.\n&[\n");
    for f in &files {
        let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if build_rules::fixture_stem(&name).is_none() {
            panic!("CYBERSTORM_MODS_FIXTURE: {name} is not a mod's <name>.toml");
        }
        println!("cargo:rerun-if-changed={}", f.display());
        list += &format!("    include_str!({:?}),\n", f.display().to_string());
    }
    if files.is_empty() {
        panic!("CYBERSTORM_MODS_FIXTURE: {} holds no description", dir.display());
    }
    println!("cargo:rustc-cfg=mods_fixture");
    list + "]\n"
}

/// mj.Jernigan's rebuilt help file, release r7. Revival ships it unchanged, so
/// its SHA-256 is pinned: a different file stops the build.
const HELP_CHM_SHA256: &str = "7ceed68795ec4808e7395e37db383acd96371c0bd6570795ffa4e8da606128bf";

/// Microsoft's WebView2 loader (x64), from the WebView2 SDK 1.0.3800.47 as the `webview2-com-sys`
/// 0.39.1 crate carries it, byte for byte the file in the SDK's NuGet package.
/// A different file stops the build.
const WEBVIEW2_LOADER_SHA256: &str = "86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5";

/// The offline help: the help file `resources/help/METALSTO.chm`, its licence
/// `RBXIT-HELP-LICENSE.txt` and Revival's note `RBXIT-HELP-README.txt` beside it, and the help
/// opener `resources/MVIEWER2.EXE` and Microsoft's `resources/WebView2Loader.dll` (both put there
/// by tools/build-mviewer2.sh), with the loader's licence `resources/help/WebView2-LICENSE.txt`
/// (committed). When all are present at build time, `cfg(help_embedded)` is turned on and
/// `install.rs` embeds them, as it does CSFIT.DLL. They are build inputs kept out of git (the help file and its licence are a third
/// party's); without them the build has no offline help and install step 11 says so. The help
/// file present but different from the pinned r7 file, or present without its licence or note,
/// stops the build.
fn help(root: &Path) {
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
    if let Err(got) = build_rules::check_pin(&bytes, HELP_CHM_SHA256) {
        panic!("{} is not mj.Jernigan's r7 help file (SHA-256 {got}, expected {HELP_CHM_SHA256})", chm.display());
    }
    for f in [&licence, &note] {
        let text = fs::read_to_string(f).unwrap_or_else(|e| panic!("{} must be beside the help file: {e}", f.display()));
        assert!(!text.trim().is_empty(), "{} is empty", f.display());
    }
    if opener.is_file() && loader.is_file() {
        let bytes = fs::read(&loader).unwrap_or_else(|e| panic!("{} could not be read: {e}", loader.display()));
        if let Err(got) = build_rules::check_pin(&bytes, WEBVIEW2_LOADER_SHA256) {
            panic!("{} is not the pinned WebView2 loader (SHA-256 {got}, expected {WEBVIEW2_LOADER_SHA256})", loader.display());
        }
        let text = fs::read_to_string(&loader_licence).unwrap_or_else(|e| panic!("{} must ship with the loader: {e}", loader_licence.display()));
        assert!(text.contains("Microsoft Corporation"), "{} is not the WebView2 SDK's licence", loader_licence.display());
        println!("cargo:rustc-cfg=help_embedded");
    }
}

/// Whether a program called `name` can be started from PATH (asked only on a Windows build
/// machine, by [`cross_tool`]).
fn runs(name: &str) -> bool {
    Command::new(name).arg("--version").output().is_ok()
}

/// The cross tool to run, by [`build_rules::host_tool`]: `prefixed` everywhere, except on a
/// Windows build machine (MSYS2's MinGW-w64) that has only the `plain` name.
fn cross_tool(prefixed: &'static str, plain: &'static str) -> &'static str {
    build_rules::host_tool(&env::var("HOST").unwrap_or_default(), prefixed, plain, runs)
}

/// A C build for this target. Unchanged everywhere, except on a Windows build machine where the
/// archiver `.cargo/config.toml` names (`x86_64-w64-mingw32-ar`, which MSYS2 does not have) is
/// not on PATH: there the plain `ar` is used. An archiver the builder set in the environment
/// themselves is always kept.
fn c_build() -> cc::Build {
    let mut build = cc::Build::new();
    let prefixed = "x86_64-w64-mingw32-ar";
    let configured = env::var("AR_x86_64_pc_windows_gnu").unwrap_or_default();
    if env::var("TARGET").unwrap_or_default() == "x86_64-pc-windows-gnu" && configured == prefixed {
        let ar = cross_tool(prefixed, "ar");
        if ar != prefixed {
            build.archiver(ar);
        }
    }
    build
}

/// Dialog templates, icon and manifest, compiled with windres into a COFF object linked into
/// the executable. windres runs inside `resources/` so the .rc's relative includes resolve.
/// With `music`, windres gets `-DREVIVAL_MUSIC=1`, which draws Welcome's Music
/// row.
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
    let windres = env::var("WINDRES").unwrap_or_else(|_| cross_tool("x86_64-w64-mingw32-windres", "windres").into());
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

    // The help opener carries a version block of its own and nothing else.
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
