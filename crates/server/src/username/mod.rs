//! Usernames (SPEC §9.4, R1432–R1436): the checks a proposed name passes, its stored form, the key two
//! names clash on, and the light filter. No I/O: the store keeps the names (`profiles.username_base`,
//! `username_key`, `username_tag`, migration 0028); the routes are `api/username.rs`. A username is a base
//! name plus, when the base is taken, a numeric tag: `Max`, `Max#1`. The server is the only judge of a name
//! (§9.1, CLAUDE.md rule 7); it is a display label only: everything names a player by profile id (R1436).
//! [`username_key`] is the NFKC case fold two names clash on (R1434); Postgres collation never decides.

use caseless::default_case_fold_str;
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

use crate::config::{
    USERNAME_DEFAULT_BASE, USERNAME_INPUT_MAX_CHARS, USERNAME_MAX_LENGTH, USERNAME_MAX_MARKS,
    USERNAME_MIN_LENGTH,
};

/// Before a handle, which the login keeps unique (R10222006).
const HANDLE_MARK: char = '@';

/// Why a proposed base name is refused (R1432, R1433): a plain sentence and a code for the client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsernameRefusal {
    /// Not a letter, decimal digit, `_` or a combining mark after a letter; outside the BMP; or more than
    /// `USERNAME_MAX_MARKS` marks in a row.
    Characters,
    MixedScripts,
    TooShort,
    TooLong,
    /// The light filter (R1433). Its sentence never names the word that matched.
    NotAllowed,
}

impl UsernameRefusal {
    pub fn code(self) -> &'static str {
        match self {
            UsernameRefusal::Characters => "characters",
            UsernameRefusal::MixedScripts => "mixed_scripts",
            UsernameRefusal::TooShort => "too_short",
            UsernameRefusal::TooLong => "too_long",
            UsernameRefusal::NotAllowed => "not_allowed",
        }
    }

    pub fn message(self) -> String {
        match self {
            UsernameRefusal::Characters => {
                "Use letters, digits and _ only: no spaces, punctuation, symbols or emoji.".to_string()
            }
            UsernameRefusal::MixedScripts => "Write your name in one alphabet, not a mix.".to_string(),
            UsernameRefusal::TooShort => format!("Use at least {USERNAME_MIN_LENGTH} characters."),
            UsernameRefusal::TooLong => format!("Use at most {USERNAME_MAX_LENGTH} characters."),
            UsernameRefusal::NotAllowed => "That name isn't allowed.".to_string(),
        }
    }
}

/// R1432, R1433: a proposed base name's stored form, NFKC, or why it is refused. The checks run in this
/// order, so a bad character is refused before the length is counted: trim (over `USERNAME_INPUT_MAX_CHARS`
/// is too long; outside the BMP is refused), NFKC, characters, one script (`Script_Extensions`), length in
/// extended grapheme clusters, then the light filter.
pub fn normalize_username(raw: &str) -> Result<String, UsernameRefusal> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > USERNAME_INPUT_MAX_CHARS {
        return Err(UsernameRefusal::TooLong);
    }
    // R1432: BMP only, checked as typed: NFKC would turn supplementary-plane mathematical letters into BMP.
    if trimmed.chars().any(|ch| !in_bmp(ch)) {
        return Err(UsernameRefusal::Characters);
    }
    let name: String = trimmed.nfkc().collect();
    check_characters(&name)?;
    check_scripts(&name)?;
    let length = name.graphemes(true).count();
    if length < USERNAME_MIN_LENGTH {
        return Err(UsernameRefusal::TooShort);
    }
    if length > USERNAME_MAX_LENGTH {
        return Err(UsernameRefusal::TooLong);
    }
    if is_blocked(&name) {
        return Err(UsernameRefusal::NotAllowed);
    }
    Ok(name)
}

/// R1434: the key two base names clash on, the NFKC form of the full case fold of the stored form: `Max`
/// and `MAX` give `max`; `Straße` and `STRASSE` give `strasse`. Fold and NFKC run twice, because NFKC can
/// turn a character the fold left alone into a capital (`ᴮ` into `B`): the key of a key is then the key
/// (Spotify's 2013 takeover, `ᴮᴵᴳᴮᴵᴿᴰ`).
pub fn username_key(display: &str) -> String {
    fold_nfkc(&fold_nfkc(display))
}

fn fold_nfkc(text: &str) -> String {
    default_case_fold_str(text).nfkc().collect()
}

/// R10222006: the username and its key for a player of the Jlore Studios login, `Max @max_g` and `@max_g`. A
/// base picked here holds neither a space nor an `@` (R1432), so the two kinds never clash.
pub fn login_username(display_name: &str, handle: &str) -> (String, String) {
    (
        format!("{display_name} {HANDLE_MARK}{handle}"),
        format!("{HANDLE_MARK}{}", username_key(handle)),
    )
}

/// R10222006: the username and its key while the player is away from the login's sites: their handle is
/// longer than any that can be typed, so nobody finds them by it.
pub fn away_username(jlore_id: &str) -> (String, String) {
    (
        USERNAME_DEFAULT_BASE.to_string(),
        format!("{HANDLE_MARK}{jlore_id}"),
    )
}

/// R10222006: whether the key belongs to a player whose name is kept by the login.
pub fn is_named_by_login(key: &str) -> bool {
    key.starts_with(HANDLE_MARK)
}

/// R10222006: the key of the handle in `typed`: `max_g`, `@max_g` or the whole `Max @max_g`.
pub fn handle_key(typed: &str) -> String {
    let handle = typed.rsplit(HANDLE_MARK).next().unwrap_or(typed);
    format!("{HANDLE_MARK}{}", username_key(handle))
}

pub fn render_username(base: &str, tag: Option<i64>) -> String {
    match tag {
        Some(tag) => format!("{base}#{tag}"),
        None => base.to_string(),
    }
}

/// A username as shown, split into base and tag. None when the part after the last `#` is not a whole
/// number of at least 1; a base never holds a `#` (R1432).
pub fn parse_username(shown: &str) -> Option<(&str, Option<i64>)> {
    match shown.rsplit_once('#') {
        None => Some((shown, None)),
        Some((base, tag)) => {
            if tag.is_empty() || !tag.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            let tag: i64 = tag.parse().ok()?;
            (tag >= 1).then_some((base, Some(tag)))
        }
    }
}

/// R1443: the key and tag of the username typed at sign-in, which name its one holder (R1434). None when
/// nothing was typed, the text is over `USERNAME_INPUT_MAX_CHARS` or the part after the last `#` is not a
/// tag. The base is not checked against R1432 on purpose: it only has to match a held name.
pub fn sign_in_name(typed: &str) -> Option<(String, Option<i64>)> {
    let trimmed = typed.trim();
    if trimmed.is_empty() || trimmed.chars().count() > USERNAME_INPUT_MAX_CHARS {
        return None;
    }
    let read: String = trimmed.nfkc().collect();
    let (base, tag) = parse_username(&read)?;
    if base.is_empty() {
        return None;
    }
    Some((username_key(base), tag))
}

fn in_bmp(ch: char) -> bool {
    u32::from(ch) <= 0xFFFF
}

fn is_letter(ch: char) -> bool {
    ch.general_category_group() == GeneralCategoryGroup::Letter
}

pub(crate) fn is_mark(ch: char) -> bool {
    ch.general_category_group() == GeneralCategoryGroup::Mark
}

fn is_digit(ch: char) -> bool {
    ch.general_category() == GeneralCategory::DecimalNumber
}

/// Unicode's `Default_Ignorable_Code_Point` ranges: characters a renderer draws as nothing. Some are
/// letters or marks by category (Hangul fillers, the grapheme joiner), so the category test alone would let
/// `Max` plus an invisible joiner stand as a second bare name.
const DEFAULT_IGNORABLE: &[(char, char)] = &[
    ('\u{00AD}', '\u{00AD}'),
    ('\u{034F}', '\u{034F}'),
    ('\u{061C}', '\u{061C}'),
    ('\u{115F}', '\u{1160}'),
    ('\u{17B4}', '\u{17B5}'),
    ('\u{180B}', '\u{180F}'),
    ('\u{200B}', '\u{200F}'),
    ('\u{202A}', '\u{202E}'),
    ('\u{2060}', '\u{206F}'),
    ('\u{3164}', '\u{3164}'),
    ('\u{FE00}', '\u{FE0F}'),
    ('\u{FEFF}', '\u{FEFF}'),
    ('\u{FFA0}', '\u{FFA0}'),
    ('\u{FFF0}', '\u{FFF8}'),
    ('\u{1BCA0}', '\u{1BCA3}'),
    ('\u{1D173}', '\u{1D17A}'),
    ('\u{E0000}', '\u{E0FFF}'),
];

fn is_default_ignorable(ch: char) -> bool {
    DEFAULT_IGNORABLE
        .iter()
        .any(|(first, last)| (*first..=*last).contains(&ch))
}

/// R1432's characters, over the NFKC form. An invisible character is refused whatever its category.
fn check_characters(name: &str) -> Result<(), UsernameRefusal> {
    let mut marks: Option<usize> = None;
    for ch in name.chars() {
        if !in_bmp(ch) || is_default_ignorable(ch) {
            return Err(UsernameRefusal::Characters);
        }
        if is_mark(ch) {
            match marks {
                Some(run) if run < USERNAME_MAX_MARKS => marks = Some(run + 1),
                _ => return Err(UsernameRefusal::Characters),
            }
        } else if is_letter(ch) {
            marks = Some(0);
        } else if is_digit(ch) || ch == '_' {
            marks = None;
        } else {
            return Err(UsernameRefusal::Characters);
        }
    }
    Ok(())
}

/// What a name may be written in under R1432's one script per name: a Unicode script or a language's mix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Writing {
    Script(Script),
    Japanese,
    Korean,
}

/// The writings a character may stand in, or None when it goes with any: a digit, `_`, and a mark taking
/// the script of the letter before it. A mark whose extension names scripts goes with those alone, so an
/// Arabic vowel sign on a Latin letter is a mix. A `Common` character is a writing of its own.
fn writings(ch: char) -> Option<Vec<Writing>> {
    if is_digit(ch) || ch == '_' {
        return None;
    }
    let extension = ch.script_extension();
    if extension.is_inherited() {
        return None;
    }
    if extension.is_common() {
        return Some(vec![Writing::Script(Script::Common)]);
    }
    let mut out = Vec::new();
    for script in extension.iter() {
        out.push(Writing::Script(script));
        let mixes: &[Writing] = match script {
            Script::Han => &[Writing::Japanese, Writing::Korean],
            Script::Hiragana | Script::Katakana => &[Writing::Japanese],
            Script::Hangul => &[Writing::Korean],
            _ => &[],
        };
        for mix in mixes {
            if !out.contains(mix) {
                out.push(*mix);
            }
        }
    }
    Some(out)
}

/// R1432's one script per name: some writing every character may stand in. An unassigned
/// character stands in none, though the character check has refused it already.
fn check_scripts(name: &str) -> Result<(), UsernameRefusal> {
    let mut shared: Option<Vec<Writing>> = None;
    for own in name.chars().filter_map(writings) {
        shared = Some(match shared {
            None => own,
            Some(mut kept) => {
                kept.retain(|writing| own.contains(writing));
                kept
            }
        });
    }
    match shared {
        Some(kept) if kept.is_empty() => Err(UsernameRefusal::MixedScripts),
        _ => Ok(()),
    }
}

// ---- The light filter (R1433) ----

const BLOCKLIST_ANYWHERE: &str = include_str!("blocklist_anywhere.txt");
/// Words refused only as a whole token, since they occur inside innocent words.
const BLOCKLIST_TOKEN: &str = include_str!("blocklist_token.txt");

fn words(list: &'static str) -> impl Iterator<Item = &'static str> {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

/// R1433's folding before a match: full case fold, NFD with combining marks dropped (`fück` reads `fuck`),
/// underscores dropped, digit substitutions and Latin look-alikes read as their letters.
fn fold(text: &str) -> String {
    default_case_fold_str(text)
        .nfd()
        .filter(|ch| !is_mark(*ch) && *ch != '_')
        .map(|ch| substitute(ch).or_else(|| look_alike(ch)).unwrap_or(ch))
        .collect()
}

/// R1433: the Latin letters fancy-text tools pass off as plain ones that neither NFKC nor the case fold
/// reads back (small capitals, dotless `ı`), as the letter each imitates (`ɴɪɢɢᴇʀ`, `Bıtch`). Only the
/// filter reads them so; the name keeps them.
fn look_alike(ch: char) -> Option<char> {
    let plain = match ch {
        'ᴀ' => 'a',
        'ʙ' => 'b',
        'ᴄ' => 'c',
        'ᴅ' => 'd',
        'ᴇ' => 'e',
        'ꜰ' => 'f',
        'ɢ' => 'g',
        'ʜ' => 'h',
        'ɪ' | 'ı' => 'i',
        'ᴊ' | 'ȷ' => 'j',
        'ᴋ' => 'k',
        'ʟ' => 'l',
        'ᴍ' => 'm',
        'ɴ' => 'n',
        'ᴏ' => 'o',
        'ᴘ' => 'p',
        'ꞯ' => 'q',
        'ʀ' => 'r',
        'ꜱ' => 's',
        'ᴛ' => 't',
        'ᴜ' => 'u',
        'ᴠ' => 'v',
        'ᴡ' => 'w',
        'ʏ' => 'y',
        'ᴢ' => 'z',
        _ => return None,
    };
    Some(plain)
}

/// R1433's common digit substitutions: the letter a digit stands for, if it stands for one.
fn substitute(ch: char) -> Option<char> {
    match ch {
        '0' => Some('o'),
        '1' => Some('i'),
        '3' => Some('e'),
        '4' => Some('a'),
        '5' => Some('s'),
        '7' => Some('t'),
        _ => None,
    }
}

/// Which substitution digits [`read_back_digits`] reads back. A digit at a word's edge may be a letter
/// (`a55`) or a number after the word (`Dick1`), so the filter reads a name both ways.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReadBack {
    /// Every one in a run that holds a letter: `a55` reads `ass`, `5h1t` reads `shit`.
    All,
    /// Only one with a letter on both sides: `d1ck` reads `dick`, and the `1` of `Dick1` stays a digit.
    Inner,
}

/// R1433: an NFKC name with its substitution digits read back as letters where they sit in a run of
/// letters ([`ReadBack`]), before the token split. A run with no letter keeps its digits, so `Bob_455` is
/// never read as `ass`. A letter read back takes the case of the nearest letter, so it makes no camelCase
/// split.
fn read_back_digits(name: &str, digits: ReadBack) -> String {
    fn flush(run: &mut Vec<char>, out: &mut String, digits: ReadBack) {
        if !run.iter().copied().any(is_letter) {
            out.extend(run.drain(..));
            return;
        }
        for at in 0..run.len() {
            let ch = run[at];
            let Some(letter) = substitute(ch) else {
                out.push(ch);
                continue;
            };
            let before = run[..at].iter().rev().copied().find(|ch| is_letter(*ch));
            let after = run[at + 1..].iter().copied().find(|ch| is_letter(*ch));
            if digits == ReadBack::Inner && (before.is_none() || after.is_none()) {
                out.push(ch);
            } else if before.or(after).is_some_and(char::is_uppercase) {
                out.push(letter.to_ascii_uppercase());
            } else {
                out.push(letter);
            }
        }
        run.clear();
    }
    let mut out = String::with_capacity(name.len());
    let mut run: Vec<char> = Vec::new();
    for ch in name.chars() {
        if is_letter(ch) || is_mark(ch) || substitute(ch).is_some() {
            run.push(ch);
        } else {
            flush(&mut run, &mut out, digits);
            out.push(ch);
        }
    }
    flush(&mut run, &mut out, digits);
    out
}

/// R1433's tokens of an NFKC name: split on `_`, on every letter/digit change, and between a lowercase and
/// an uppercase letter (`BigAss`). A mark stays with the letter before.
fn tokens(name: &str) -> Vec<String> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Kind {
        Letter,
        Digit,
    }
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut last: Option<(Kind, char)> = None;
    for ch in name.chars() {
        if ch == '_' {
            out.push(std::mem::take(&mut current));
            last = None;
            continue;
        }
        if is_mark(ch) {
            current.push(ch);
            continue;
        }
        let kind = if is_digit(ch) { Kind::Digit } else { Kind::Letter };
        let split = match last {
            None => false,
            Some((last_kind, last_ch)) => {
                last_kind != kind || (kind == Kind::Letter && last_ch.is_lowercase() && ch.is_uppercase())
            }
        };
        if split {
            out.push(std::mem::take(&mut current));
        }
        current.push(ch);
        last = Some((kind, ch));
    }
    out.push(current);
    out.retain(|token| !token.is_empty());
    out
}

/// R1433: whether the light filter refuses an NFKC name, or a chat message's NFKC word (B53, SPEC §9.5:
/// chat masks what the filter catches). Tokens are matched with digits read back both ways; a token
/// without a letter never matches, so `Bob_455` stands.
pub(crate) fn is_blocked(name: &str) -> bool {
    let folded = fold(name);
    if words(BLOCKLIST_ANYWHERE).any(|word| folded.contains(word)) {
        return true;
    }
    [ReadBack::All, ReadBack::Inner]
        .into_iter()
        .flat_map(|digits| tokens(&read_back_digits(name, digits)))
        .filter(|token| token.chars().any(is_letter))
        .map(|token| fold(&token))
        .any(|token| words(BLOCKLIST_TOKEN).any(|word| token == word))
}

/// R1433's matching against a caller's own lists: each `anywhere` entry wherever it appears in the folded
/// name, each `token` entry as a whole token. The ladder bots' `never.txt` (R1454).
pub(crate) fn matches_lists(name: &str, anywhere: &[&str], token: &[&str]) -> bool {
    let folded = fold(name);
    if anywhere.iter().any(|word| folded.contains(fold(word).as_str())) {
        return true;
    }
    [ReadBack::All, ReadBack::Inner]
        .into_iter()
        .flat_map(|digits| tokens(&read_back_digits(name, digits)))
        .filter(|part| part.chars().any(is_letter))
        .map(|part| fold(&part))
        .any(|part| token.iter().any(|word| part == fold(word)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r1433_splits_tokens_on_underscores_digits_and_camel_case() {
        assert_eq!(tokens("BigAss"), vec!["Big", "Ass"]);
        assert_eq!(tokens("my_ass"), vec!["my", "ass"]);
        assert_eq!(tokens("Ass99"), vec!["Ass", "99"]);
        assert_eq!(tokens("Scunthorpe"), vec!["Scunthorpe"]);
        assert_eq!(tokens("MAX__x"), vec!["MAX", "x"]);
    }

    #[test]
    fn r1433_reads_substitution_digits_back_only_in_a_run_with_letters() {
        let all = |name| read_back_digits(name, ReadBack::All);
        assert_eq!(all("a55"), "ass");
        assert_eq!(all("BigA55"), "BigASS");
        assert_eq!(all("5h1t"), "shit");
        assert_eq!(all("5H1T"), "SHIT");
        assert_eq!(all("C0CK_7"), "COCK_7");
        assert_eq!(all("Tit4n"), "Titan");
        assert_eq!(all("Bob455"), "Bobass");
        assert_eq!(all("Bob_455"), "Bob_455");
        assert_eq!(all("Ass99"), "Ass99");
        assert_eq!(all("a5s9"), "ass9");
        assert_eq!(all("Dick1"), "Dicki");
    }

    #[test]
    fn r1433_reads_only_inner_substitution_digits_back_the_other_way() {
        let inner = |name| read_back_digits(name, ReadBack::Inner);
        assert_eq!(inner("d1ck"), "dick");
        assert_eq!(inner("Tit4n"), "Titan");
        assert_eq!(inner("Dick1"), "Dick1");
        assert_eq!(inner("1Dick"), "1Dick");
        assert_eq!(inner("D1ck1"), "DIck1");
        assert_eq!(inner("a55"), "a55");
        assert_eq!(inner("Bob_455"), "Bob_455");
        assert_eq!(tokens(&inner("Dick1")), vec!["Dick", "1"]);
    }

    #[test]
    fn r1433_folds_small_capitals_and_dotless_letters_to_the_letters_they_imitate() {
        assert_eq!(fold("ꜰᴜᴄᴋ"), "fuck");
        assert_eq!(fold("Bıtch"), "bitch");
        assert_eq!(fold("ᴅɪᴄᴋ"), "dick");
        assert_eq!(fold("ȷoe"), "joe");
    }

    #[test]
    fn r1433_reads_every_small_capital_as_its_letter() {
        assert_eq!(fold("ᴀʙᴄᴅᴇꜰɢʜɪᴊᴋʟᴍɴᴏᴘꞯʀꜱᴛᴜᴠᴡʏᴢ"), "abcdefghijklmnopqrstuvwyz");
    }

    #[test]
    fn r1432_a_name_shares_one_writing_by_script_extensions() {
        assert!(check_scripts("ラーメン").is_ok());
        assert!(check_scripts("らーめん").is_ok());
        assert!(check_scripts("東京ラーメン").is_ok());
        assert!(check_scripts("محـمد").is_ok());
        assert_eq!(check_scripts("Max\u{02C8}"), Err(UsernameRefusal::MixedScripts));
        assert_eq!(
            check_scripts("ラーメン\u{02D0}"),
            Err(UsernameRefusal::MixedScripts)
        );
        assert!(check_scripts("Max\u{02BC}").is_ok());
        assert!(check_scripts("مُحَمَّد").is_ok());
        assert_eq!(check_scripts("Ma\u{064E}x"), Err(UsernameRefusal::MixedScripts));
        assert!(check_scripts("Zoe\u{308}_99").is_ok());
        assert!(check_scripts("محمد_٣").is_ok());
    }

    #[test]
    fn r1432_parses_and_renders_a_tag() {
        assert_eq!(parse_username("Max#3"), Some(("Max", Some(3))));
        assert_eq!(parse_username("Max"), Some(("Max", None)));
        assert_eq!(parse_username("Max#0"), None);
        assert_eq!(parse_username("Max#"), None);
        assert_eq!(parse_username("Max#-1"), None);
        assert_eq!(parse_username("Max#+1"), None);
        assert_eq!(render_username("Max", Some(3)), "Max#3");
        assert_eq!(render_username("Max", None), "Max");
    }

    #[test]
    fn r10222006_a_name_from_the_login_never_clashes_with_one_picked_here() {
        let (base, key) = login_username("Max", "Max_G");
        assert_eq!((base.as_str(), key.as_str()), ("Max @Max_G", "@max_g"));
        assert_eq!(parse_username(&base), Some(("Max @Max_G", None)));
        for typed in ["max_g", "@MAX_G", "Max @Max_G"] {
            assert_eq!(handle_key(typed), key, "{typed}");
        }
        assert!(is_named_by_login(&key));
        assert!(!is_named_by_login(&username_key("Max_G")));
        for typed in ["@max", "Max @max"] {
            assert!(
                normalize_username(typed).is_err(),
                "{typed} is not to be had here"
            );
        }
        let id = "abcdefghijklmnopqrstuvwx27";
        assert_eq!(away_username(id), ("Player".to_string(), format!("@{id}")));
    }

    #[test]
    fn r1443_a_typed_username_names_its_key_and_tag() {
        let named = |key: &str, tag: Option<i64>| Some((key.to_string(), tag));
        assert_eq!(sign_in_name("Max"), named("max", None));
        assert_eq!(sign_in_name(" MAX#3 "), named("max", Some(3)));
        assert_eq!(sign_in_name("ＭＡＸ#3"), named("max", Some(3)));
        assert_eq!(sign_in_name("ＭＡＸ＃３"), named("max", Some(3)));
        assert_eq!(sign_in_name("STRASSE"), sign_in_name("Straße"));
        // Unchecked: a name R1432 would refuse still reads, and simply matches nobody.
        assert_eq!(sign_in_name("a b"), named("a b", None));
        for nothing in ["", "   ", "#3", "Max#0", "Max#x", "Max#"] {
            assert_eq!(sign_in_name(nothing), None, "{nothing:?}");
        }
        assert_eq!(sign_in_name(&"x".repeat(USERNAME_INPUT_MAX_CHARS + 1)), None);
        assert!(sign_in_name(&"x".repeat(USERNAME_INPUT_MAX_CHARS)).is_some());
    }

    #[test]
    fn r1434_the_key_of_a_name_is_stable_when_applied_twice() {
        let mut accepted = 0_usize;
        let mut failures: Vec<String> = Vec::new();
        for c in (0..=0xFFFF_u32).filter_map(char::from_u32) {
            // R1434's stability is held on the character alone and after a base letter.
            for typed in [c.to_string(), format!("a{c}")] {
                let Ok(stored) = normalize_username(&typed) else {
                    continue;
                };
                accepted += 1;
                let key = username_key(&typed);
                if username_key(&key) != key {
                    failures.push(format!(
                        "U+{:04X} {typed:?}: key {key:?} is not its own key",
                        u32::from(c)
                    ));
                }
                match normalize_username(&stored) {
                    Ok(again) if again == stored && username_key(&again) == username_key(&stored) => {}
                    other => failures.push(format!(
                        "U+{:04X} {typed:?}: stored {stored:?} normalizes again to {other:?}",
                        u32::from(c)
                    )),
                }
            }
        }
        assert!(accepted >= 1_000, "only {accepted} names were accepted");
        assert!(
            failures.is_empty(),
            "{} of {accepted}: {failures:#?}",
            failures.len()
        );
    }

    #[test]
    fn r1434_a_modifier_letter_name_keys_as_its_plain_spelling() {
        assert_eq!(normalize_username("ᴮᴵᴳᴮᴵᴿᴰ").as_deref(), Ok("BIGBIRD"));
        assert_eq!(username_key("ᴮᴵᴳᴮᴵᴿᴰ"), "bigbird");
        assert_eq!(username_key("ᴮᴵᴳᴮᴵᴿᴰ"), username_key("BIGBIRD"));
    }
}
