//! The build script's rules that need no files and no environment, kept apart so they can be
//! tested: `build.rs` includes this file with `#[path]` and calls them, and the library's own
//! test build includes it too (see `lib.rs`), so the host `cargo test` runs the tests below.
//! The build script still does every file read, every `cargo:` line and every stop of the build;
//! these functions only decide and word.
//!
//! - The launcher music: [`parse_sidecar`] and [`check_music`].
//! - The Credits text: [`credits_head`] and [`join_paragraphs`].
//! - The mod layer: [`mod_file`] and [`fixture_stem`].
//! - Pinned third-party files: [`check_pin`].
//! - The cross tools' names on a Windows build machine: [`host_tool`].

use sha2::{Digest, Sha256};

/// The launcher music's credit and checksum from its sidecar.
pub struct Sidecar {
    /// The track's title.
    pub title: String,
    /// Who made it.
    pub artist: String,
    /// Where it is from.
    pub link: String,
    /// The SHA-256 the module file must have, as written in the sidecar.
    pub sha256: String,
    /// Its licence, in a few words.
    pub licence: String,
}

/// Lower-case hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Read the music sidecar `text` (TOML) named `shown` in messages. Each of `title`, `artist`,
/// `link`, `sha256` and `licence` must be there, one line, not empty (spaces around it are
/// dropped); the first that is not, in that order, gives the one plain sentence the build stops
/// with.
pub fn parse_sidecar(text: &str, shown: &str) -> Result<Sidecar, String> {
    let table: toml::Table = text.parse().map_err(|e| format!("{shown} is not valid TOML: {e}"))?;
    let key = |k: &str| -> Result<String, String> {
        let v = table.get(k).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        if v.is_empty() {
            return Err(format!("{shown} has no {k} (title, artist, link, sha256 and licence are all needed)"));
        }
        if v.contains('\n') {
            return Err(format!("{shown}: {k} must be one line"));
        }
        Ok(v)
    };
    Ok(Sidecar { title: key("title")?, artist: key("artist")?, link: key("link")?, sha256: key("sha256")?, licence: key("licence")? })
}

/// Check the music module file's `bytes` (named `shown` in messages) against its sidecar's
/// `sha256`: it must be an XM (starting `Extended Module: `) and have that SHA-256 (upper or lower
/// case in the sidecar). Err holds the sentence the build stops with.
pub fn check_music(bytes: &[u8], sha256: &str, shown: &str) -> Result<(), String> {
    if !bytes.starts_with(b"Extended Module: ") {
        return Err(format!("{shown} is not an XM module (it does not start with \"Extended Module: \")"));
    }
    let got = sha256_hex(bytes);
    if got != sha256.to_lowercase() {
        return Err(format!("{shown} is not the file the sidecar describes (SHA-256 {got}, the sidecar says {sha256})"));
    }
    Ok(())
}

/// Check `bytes` against a pinned lower-case SHA-256 `pin`. Err holds the file's own SHA-256,
/// for the build's message.
pub fn check_pin(bytes: &[u8], pin: &str) -> Result<(), String> {
    let got = sha256_hex(bytes);
    if got == pin { Ok(()) } else { Err(got) }
}

/// The head of the Credits text from `resources/credits.txt`'s `head`: `{version}` filled in, and
/// each line starting `{music}` kept (without the mark) only `with_music`, and each line starting
/// `{modlayer}` only `with_modlayer` (a build carrying the mod loader); a line not kept is dropped
/// together with the blank line right after it. Every line ends with `\n`.
pub fn credits_head(head: &str, version: &str, with_music: bool, with_modlayer: bool) -> String {
    let mut text = String::new();
    let mut skip_blank = false;
    for line in head.replace("{version}", version).lines() {
        let gated = line.strip_prefix("{music}").map(|r| (r, with_music)).or_else(|| line.strip_prefix("{modlayer}").map(|r| (r, with_modlayer)));
        if let Some((rest, keep)) = gated {
            if keep {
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
    text
}

/// A licence file with each paragraph's lines joined by single spaces, so a wrapping text box
/// shows it without breaking at the file's own line ends. A line starts a new
/// line of its own when the line before it is blank, when it starts a list item (`-`, `*`, `o`,
/// `1.`, `a)`), or when it is itself indented and by a different amount from the line before (a
/// centred heading, a signature). A line that is not indented, straight after an indented one,
/// joins it: that is how a paragraph whose first line is indented reads as one line (the GPL-2's
/// preamble, the wrapped lines of the WebView2 licence's bullets), and it would also join a flush
/// line to an indented heading with no blank line between, which no licence the build reads has.
/// No word changes: only line ends inside a paragraph become spaces.
pub fn join_paragraphs(licence: &str) -> String {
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
        // (a list item's wrapped lines in the GPL); a line with no indent after an indented one
        // joins it (a paragraph whose first line is indented).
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

/// The name of a cross tool (`windres`, the C archiver) to run on the build machine `host` (the
/// target triple cargo gives a build script as HOST). The build names the tools of the Linux
/// cross toolchain, `prefixed` (e.g. `x86_64-w64-mingw32-windres`). MSYS2's MinGW-w64 on Windows
/// has the compiler under that name but its binutils only as `plain` (`windres`, `ar`), so on a
/// Windows host whose PATH has no `prefixed` (`found` says whether a name runs) the plain name is
/// used. Every other host, and a Windows host that has the prefixed name, gets `prefixed`
/// unchanged, so the Linux cross build runs exactly the commands it always has.
pub fn host_tool<'a>(host: &str, prefixed: &'a str, plain: &'a str, found: impl Fn(&str) -> bool) -> &'a str {
    if host.contains("windows") && !found(prefixed) && found(plain) { plain } else { prefixed }
}

/// A file in `resources/mods/` as (name, extension) when it is a mod's `<name>.dll` or
/// `<name>.toml` with a plain name (1 to 40 of `a-z`, `0-9`, `_`); None for anything else, which
/// stops the build.
pub fn mod_file(file: &str) -> Option<(&str, &str)> {
    let (stem, ext) = file.rsplit_once('.').unwrap_or((file, ""));
    let plain = !stem.is_empty() && stem.len() <= 40 && stem.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if plain && matches!(ext, "dll" | "toml") { Some((stem, ext)) } else { None }
}

/// The mod name of a fixture description file `name` (`<name>.toml` with a plain name of
/// `a-z`, `0-9`, `_`); None for anything else, which stops a fixture build.
pub fn fixture_stem(name: &str) -> Option<&str> {
    let stem = name.strip_suffix(".toml").unwrap_or("");
    let plain = !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    plain.then_some(stem)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sidecar with every key, `extra` appended.
    fn sidecar(extra: &str) -> String {
        format!("title = \"Tune\"\nartist = \" Someone \"\nlink = \"https://example.org/tune\"\nsha256 = \"ABC\"\nlicence = \"CC BY 4.0\"\n{extra}")
    }

    #[test]
    fn a_full_sidecar_is_read_and_trimmed() {
        let s = parse_sidecar(&sidecar(""), "m.xm.toml").unwrap();
        assert_eq!(
            (s.title.as_str(), s.artist.as_str(), s.link.as_str(), s.sha256.as_str(), s.licence.as_str()),
            ("Tune", "Someone", "https://example.org/tune", "ABC", "CC BY 4.0")
        );
    }

    #[test]
    fn a_bad_sidecar_stops_with_one_sentence() {
        assert!(parse_sidecar("title = ", "m.xm.toml").err().unwrap().starts_with("m.xm.toml is not valid TOML: "));
        let no_link = sidecar("").replace("link = \"https://example.org/tune\"\n", "");
        assert_eq!(
            parse_sidecar(&no_link, "m.xm.toml").err().unwrap(),
            "m.xm.toml has no link (title, artist, link, sha256 and licence are all needed)"
        );
        let blank = sidecar("").replace("\"CC BY 4.0\"", "\"  \"");
        assert!(parse_sidecar(&blank, "m.xm.toml").err().unwrap().contains("has no licence"));
        let two_lines = sidecar("").replace("\"Tune\"", "\"Tune\\nTwo\"");
        assert_eq!(parse_sidecar(&two_lines, "m.xm.toml").err().unwrap(), "m.xm.toml: title must be one line");
        // A key that is not text counts as missing.
        let number = sidecar("").replace("title = \"Tune\"", "title = 3");
        assert!(parse_sidecar(&number, "m.xm.toml").err().unwrap().contains("has no title"));
    }

    #[test]
    fn the_music_must_be_an_xm_with_the_sidecars_checksum() {
        let xm = b"Extended Module: made up for a test";
        let sha = sha256_hex(xm);
        assert_eq!(check_music(xm, &sha, "m.xm"), Ok(()));
        assert_eq!(check_music(xm, &sha.to_uppercase(), "m.xm"), Ok(()));
        let wrong = check_music(xm, "00", "m.xm").unwrap_err();
        assert_eq!(wrong, format!("m.xm is not the file the sidecar describes (SHA-256 {sha}, the sidecar says 00)"));
        let not_xm = b"RIFF....WAVE";
        assert!(check_music(not_xm, &sha256_hex(not_xm), "m.xm").unwrap_err().contains("is not an XM module"));
    }

    #[test]
    fn a_pinned_file_must_match_its_checksum() {
        // The SHA-256 of "abc" from FIPS 180-2's examples.
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256_hex(b"abc"), abc);
        assert_eq!(check_pin(b"abc", abc), Ok(()));
        assert_eq!(check_pin(b"abd", abc), Err(sha256_hex(b"abd")));
        assert!(check_pin(b"abc", &abc.to_uppercase()).is_err(), "the pin is compared as written, lower case");
    }

    #[test]
    fn the_credits_head_keeps_music_lines_only_with_music() {
        let head = "Revival {version}\n\n{music}Music by someone.\n\nThanks.\n";
        assert_eq!(credits_head(head, "1.2.3", true, false), "Revival 1.2.3\n\nMusic by someone.\n\nThanks.\n");
        assert_eq!(credits_head(head, "1.2.3", false, false), "Revival 1.2.3\n\nThanks.\n");
        // Only the one blank line after a dropped music line goes.
        assert_eq!(credits_head("A\n{music}M\n\n\nB", "0", false, false), "A\n\nB\n");
        // The mod loader's line, the same way, on its own switch.
        let m = "A\n\n{modlayer}Loader.\n\nB\n";
        assert_eq!(credits_head(m, "0", false, true), "A\n\nLoader.\n\nB\n");
        assert_eq!(credits_head(m, "0", true, false), "A\n\nB\n");
    }

    #[test]
    fn licence_paragraphs_become_single_lines() {
        let licence = "Copyright (c) Someone\r\n\r\nPermission is hereby granted, free of charge,\r\nto any person.\r\n\r\n- First item that\r\n  wraps here.\r\n- Second item.\r\n\r\n   CENTRED HEADING\r\n     Signed Here\r\n     and here\r\n\r\nNext paragraph line one\r\nline two.\r\n\r\n";
        // An indented line after a flush one starts its own line; equally indented lines join.
        assert_eq!(
            join_paragraphs(licence),
            "Copyright (c) Someone\n\nPermission is hereby granted, free of charge, to any person.\n\n- First item that\nwraps here.\n- Second item.\n\nCENTRED HEADING\nSigned Here and here\n\nNext paragraph line one line two."
        );
        // Numbered and lettered items each start a line; a long first word is not an item.
        assert_eq!(join_paragraphs("Terms:\n1. one\n2. two\na) three\nWords. joined"), "Terms:\n1. one\n2. two\na) three Words. joined");
        assert_eq!(join_paragraphs(""), "");
    }

    #[test]
    fn a_flush_line_after_an_indented_one_joins_it() {
        // A paragraph with its first line indented (the GPL-2's preamble) reads as one line.
        assert_eq!(join_paragraphs("  The licenses for most software\nfreedom to share.\n"), "The licenses for most software freedom to share.");
        // A bullet's wrapped lines with no indent join the bullet (the WebView2 licence).
        assert_eq!(join_paragraphs("   * Redistributions must retain\nthis notice.\n   * Next."), "* Redistributions must retain this notice.\n* Next.");
        // The same rule joins a flush line to an indented heading when no blank line is between.
        assert_eq!(join_paragraphs("   HEADING\nText under it."), "HEADING Text under it.");
    }

    #[test]
    fn cross_tools_fall_back_to_plain_names_only_on_a_windows_host() {
        let all = |_: &str| true;
        let plain_only = |n: &str| !n.contains("mingw32");
        let none = |_: &str| false;
        let w = "x86_64-w64-mingw32-windres";
        // Linux and every other host: the prefixed name, whatever is on PATH.
        assert_eq!(host_tool("x86_64-unknown-linux-gnu", w, "windres", plain_only), w);
        assert_eq!(host_tool("aarch64-apple-darwin", w, "windres", plain_only), w);
        // Windows with the prefixed name: unchanged; with only the plain one: the plain one.
        assert_eq!(host_tool("x86_64-pc-windows-gnu", w, "windres", all), w);
        assert_eq!(host_tool("x86_64-pc-windows-gnu", w, "windres", plain_only), "windres");
        assert_eq!(host_tool("x86_64-pc-windows-msvc", "x86_64-w64-mingw32-ar", "ar", plain_only), "ar");
        // Neither found: the prefixed name, so the error names the tool the README asks for.
        assert_eq!(host_tool("x86_64-pc-windows-gnu", w, "windres", none), w);
    }

    #[test]
    fn only_plain_mod_files_are_taken() {
        assert_eq!(mod_file("big_maps.dll"), Some(("big_maps", "dll")));
        assert_eq!(mod_file("big_maps.toml"), Some(("big_maps", "toml")));
        assert_eq!(mod_file(&format!("{}.dll", "a".repeat(40))).map(|m| m.0.len()), Some(40));
        for bad in ["Big.dll", "big-maps.dll", "big.txt", "big", ".dll", "big maps.dll", "a.b.dll"] {
            assert_eq!(mod_file(bad), None, "{bad} was taken");
        }
        assert_eq!(mod_file(&format!("{}.dll", "a".repeat(41))), None);
        assert_eq!(fixture_stem("two_groups.toml"), Some("two_groups"));
        for bad in ["Two.toml", "two.dll", ".toml", "two-groups.toml", "two"] {
            assert_eq!(fixture_stem(bad), None, "{bad} was taken");
        }
    }
}
