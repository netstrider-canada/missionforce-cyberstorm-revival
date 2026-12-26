//! The Credits screen's text, composed by build.rs from `resources/credits.txt`
//! and the licence files: the same bytes the release ships as CREDITS-AND-LICENCES.txt, so the
//! screen and the zip can never disagree. Pure, compiled on every target so the host tests read it.

/// The whole credits text: who made Revival, the disclaimer, thanks, artwork, and every licence
/// in full (LF line ends; one line per paragraph).
pub const TEXT: &str = include_str!(env!("REVIVAL_CREDITS_FILE"));

/// The project page, the one definition (Welcome's Project page button and Credits use it).
pub const PROJECT_URL: &str = "https://github.com/netstrider-canada/missionforce-cyberstorm-revival";

/// The game's manual on the web: the CyberStorm Museum's copy of the Herc Commander's Guide, rebuilt
/// from the game's own 16-bit help files. Welcome's Game manual button opens it.
pub const MANUAL_URL: &str = "https://opencyberstorm.net/original/help/";

/// The team, in the order `resources/credits.txt` writes them (the shipped text file's order).
pub const TEAM: [&str; 3] = ["lordcorgo", "Eschaton", "netstrider-canada"];

/// The team line as `resources/credits.txt` writes it.
fn team_line(names: &[&str]) -> String {
    names.join(", ")
}

/// The team in a new order each call, so nobody is always listed first. Seeded from the
/// standard library's per-process random hash keys and the clock, so no dependency is needed;
/// this is for fairness on screen, not for anything secret.
pub fn shuffled_team() -> Vec<&'static str> {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    let mut x = h.finish() | 1;
    let mut names = TEAM.to_vec();
    for i in (1..names.len()).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        names.swap(i, (x % (i as u64 + 1)) as usize);
    }
    names
}

/// The text with the team line in the given order.
pub fn with_team(order: &[&str]) -> String {
    TEXT.replacen(&team_line(&TEAM), &team_line(order), 1)
}

/// [`TEXT`] with Windows line ends, for an edit control (which shows LF-only text on one line),
/// and the team in a new order each time the screen opens.
pub fn for_edit() -> String {
    with_team(&shuffled_team()).replace('\n', "\r\n")
}

/// Each web address (`http://` or `https://`) in `text` as a (start, end) range counted in UTF-16
/// units, with each line end counted as one unit: the way a rich edit box numbers its characters
/// (it keeps one character per line end whether it was given LF or CRLF), so the ranges can mark
/// the Credits text's links. Sentence punctuation right after an address (a full stop, comma,
/// semicolon, colon or closing bracket) is not part of it.
pub fn url_ranges(text: &str) -> Vec<(usize, usize)> {
    let text = text.replace("\r\n", "\n");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("http").map(|i| from + i) {
        let word_end = text[at..].find(char::is_whitespace).map_or(text.len(), |i| at + i);
        let word = &text[at..word_end];
        from = word_end;
        if !(word.starts_with("https://") || word.starts_with("http://")) {
            continue;
        }
        let url = word.trim_end_matches(['.', ',', ';', ':', ')', '!', '?', '"', '\'']);
        let start = text[..at].encode_utf16().count();
        out.push((start, start + url.encode_utf16().count()));
    }
    out
}

/// The link line above the text box: the name, version and licence, with the project page as
/// the one clickable link (SysLink markup).
pub fn head() -> String {
    let shown = PROJECT_URL.trim_start_matches("https://");
    format!(
        "MissionForce: CyberStorm Revival {}. Free and open-source software under the MIT licence. Project page: <a>{shown}</a>",
        env!("CARGO_PKG_VERSION")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_names_what_it_must() {
        let licence: String = include_str!("../LICENSE").lines().take(3).collect::<Vec<_>>().join(" ");
        let flat = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat(TEXT).contains(&flat(&licence)), "Revival's own MIT licence is missing");
        for must in [
            env!("CARGO_PKG_VERSION"),
            PROJECT_URL,
            "https://creativecommons.org/licenses/by/3.0/",
            "\"Missile mech\" by Lorc",
            "\"Space Backgrounds 3\" by Rawdanitsu",
            "not made by, affiliated with or endorsed by",
            "archive.org/details/CSTORM11_EXE",
            MANUAL_URL,
            "PRIVACY",
            "supeab suggested it and pointed me to the fan notes. Thank you!",
            "The CyberStorm Museum (https://github.com/TeamCorgo/The-CyberStorm-Museum) keeps",
            "LeadProphet is the one who preserved them.",
            "Crow! wrote the notes in 2007",
            "What I used:",
            "None of the fans' files and no part of their v1.2 patch are in this project.",
            "I do not want your data",
            "THE REVIVAL TEAM",
            "Copyright (c) 2026 the CyberStorm Revival team. This covers Revival's own code and text.",
        ] {
            assert!(TEXT.contains(must), "the credits do not contain {must}");
        }
        assert!(!TEXT.contains('\r') && !TEXT.contains('\t'));
        assert!(!TEXT.contains("{version}") && !TEXT.contains("{music}") && !TEXT.contains("{modlayer}"));
        // The team line is there exactly once, in the written order, so the screen can reorder it.
        assert_eq!(TEXT.matches(&team_line(&TEAM)).count(), 1);
    }

    #[test]
    fn the_team_is_shown_in_a_new_order_and_nobody_is_lost() {
        let mut seen = std::collections::HashSet::new();
        for _ in 0..200 {
            let o = shuffled_team();
            let mut sorted = o.clone();
            sorted.sort();
            let mut want = TEAM.to_vec();
            want.sort();
            assert_eq!(sorted, want, "every name once");
            let shown = with_team(&o);
            assert!(shown.contains(&format!("THE REVIVAL TEAM\n\n{}\n", team_line(&o))));
            assert_eq!(shown.len(), TEXT.len(), "only the order changes");
            seen.insert(o.join(","));
        }
        // 200 draws of 6 orders: all six turn up (a fixed order would show one).
        assert_eq!(seen.len(), 6, "{seen:?}");
    }

    #[test]
    fn the_mod_loader_credit_is_there_only_with_the_loader() {
        let line = "The mod loader is lordcorgo's, under Revival's MIT licence.";
        assert_eq!(TEXT.contains(line), cfg!(modlayer_embedded));
    }

    #[test]
    fn the_edit_box_form_has_windows_line_ends() {
        let e = for_edit();
        assert_eq!(e.matches("\r\n").count(), TEXT.matches('\n').count());
    }

    /// The text a range covers, counted the way [`url_ranges`] counts.
    fn covered(text: &str, (a, b): (usize, usize)) -> String {
        let u: Vec<u16> = text.replace("\r\n", "\n").encode_utf16().collect();
        String::from_utf16_lossy(&u[a..b])
    }

    #[test]
    fn every_web_address_in_the_credits_is_a_link_without_its_punctuation() {
        let text = for_edit();
        let links: Vec<String> = url_ranges(&text).into_iter().map(|r| covered(&text, r)).collect();
        for must in [
            "https://archive.org/details/CSTORM11_EXE",
            "https://github.com/juanitogan/rbxit",
            "https://creativecommons.org/licenses/by/3.0/",
            MANUAL_URL,
            PROJECT_URL,
        ] {
            assert!(links.iter().any(|l| l == must), "{must} is not a link: {links:#?}");
        }
        // Every address in the text is covered: as many links as "://" in the text.
        assert_eq!(links.len(), TEXT.matches("://").count(), "{links:#?}");
        for l in &links {
            assert!(!l.ends_with([',', '.', ')', ';']), "{l} kept its punctuation");
            assert!(!l.contains(char::is_whitespace));
        }
    }

    #[test]
    fn link_ranges_count_a_line_end_as_one_character() {
        // After a CRLF the offset is the same as after an LF (negative control: a count that
        // included the CR would put the second link one unit late).
        let r = url_ranges("a\r\nb (https://x.org/), c\r\nhttp://y.org.");
        assert_eq!(r, vec![(5, 19), (24, 36)]);
        assert_eq!(covered("a\nb (https://x.org/), c\nhttp://y.org.", r[1]), "http://y.org");
        assert!(url_ranges("httpd and http:/broken and https").is_empty());
    }

    #[test]
    fn the_head_carries_the_version_and_one_link() {
        let h = head();
        assert!(h.contains(env!("CARGO_PKG_VERSION")));
        assert_eq!(h.matches("<a>").count(), 1);
        assert!(h.ends_with("missionforce-cyberstorm-revival</a>"));
    }
}
