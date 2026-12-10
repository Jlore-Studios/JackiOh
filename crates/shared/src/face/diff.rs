//! What a Radiant face prints that its base face does not (SPEC §10.10, R277).
//!
//! The catalog carries each Radiant face's whole text (`radiant.text`, §8's Radiant cell written out); the
//! face prints it and marks the words and numbers the base text lacks (#44 True Strike marks its 9 alone).
//! The mark is a word-level LCS diff of the two public catalog texts. Case is ignored (#17's "Bounce"
//! becoming "bounce" marks nothing). The separators `, ; : . ( )` are tokens of their own; a marked range
//! never starts or ends on one.
//!
//! A Chinese face (ME-CN, R1302, MD-B13) is compared character by character: no spaces between words, and
//! its punctuation `，；：。（）、` is a separator. The same diff (`word_diff`) marks what a patch changed
//! (R388), striking through the words the older text loses.
//!
//! Offsets count characters, not bytes.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextRange {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WordDiff {
    pub added: Vec<TextRange>,
    pub removed: Vec<TextRange>,
}

struct Token {
    text: String,
    start: usize,
    end: usize,
    word: bool,
}

const SEPARATORS: &str = ",;:.()，；：。（）、";
/// R1302: CJK ranges whose every character is a token of its own.
const CJK: [(char, char); 4] = [
    ('\u{3000}', '\u{303F}'),
    ('\u{3400}', '\u{4DBF}'),
    ('\u{4E00}', '\u{9FFF}'),
    ('\u{FF00}', '\u{FFEF}'),
];
/// R102: a fused definition's text is its ingredients' texts, one per line.
const LINE_BREAK: char = '\n';

fn is_separator(c: char) -> bool {
    SEPARATORS.contains(c)
}

fn is_cjk(c: char) -> bool {
    CJK.iter().any(|(from, to)| (*from..=*to).contains(&c))
}

pub(super) fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}'
    )
}

fn tokens_of(text: &[char], offset: usize) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let c = text[at];
        let start = at;
        if is_separator(c) || is_cjk(c) {
            at += 1;
        } else if is_space(c) {
            at += 1;
            continue;
        } else {
            while at < text.len() && !is_space(text[at]) && !is_separator(text[at]) && !is_cjk(text[at]) {
                at += 1;
            }
        }
        let word = !is_separator(c);
        tokens.push(Token {
            text: text[start..at].iter().collect(),
            start: offset + start,
            end: offset + at,
            word,
        });
    }
    tokens
}

/// Which tokens of each text are in one longest common subsequence: `after`'s (the rest are R277's marks) and
/// `before`'s (the rest are R388's struck words).
fn common_tokens(before: &[Token], after: &[Token]) -> (Vec<bool>, Vec<bool>) {
    let a: Vec<String> = before.iter().map(|token| token.text.to_lowercase()).collect();
    let b: Vec<String> = after.iter().map(|token| token.text.to_lowercase()).collect();
    let cols = b.len() + 1;
    let mut lcs = vec![0_u32; (a.len() + 1) * cols];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i * cols + j] = if a[i] == b[j] {
                lcs[(i + 1) * cols + j + 1] + 1
            } else {
                lcs[(i + 1) * cols + j].max(lcs[i * cols + j + 1])
            };
        }
    }
    let mut kept_before = vec![false; a.len()];
    let mut kept_after = vec![false; b.len()];
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            kept_before[i] = true;
            kept_after[j] = true;
            i += 1;
            j += 1;
        } else if lcs[(i + 1) * cols + j] == lcs[i * cols + j] {
            i += 1;
        } else {
            j += 1;
        }
    }
    (kept_before, kept_after)
}

/// The stretches of `tokens` the alignment did not keep, never starting or ending on a separator.
fn stretches(tokens: &[Token], kept: &[bool]) -> Vec<TextRange> {
    let mut ranges = Vec::new();
    let mut open: Option<TextRange> = None;
    for (at, token) in tokens.iter().enumerate() {
        if !token.word {
            continue;
        }
        if kept[at] {
            if let Some(range) = open.take() {
                ranges.push(range);
            }
        } else if let Some(range) = open.as_mut() {
            range.end = token.end;
        } else {
            open = Some(TextRange {
                start: token.start,
                end: token.end,
            });
        }
    }
    ranges.extend(open);
    ranges
}

fn line_diff(before: &[char], after: &[char], before_offset: usize, after_offset: usize) -> WordDiff {
    let before_tokens = tokens_of(before, before_offset);
    let after_tokens = tokens_of(after, after_offset);
    let (kept_before, kept_after) = common_tokens(&before_tokens, &after_tokens);
    WordDiff {
        added: stretches(&after_tokens, &kept_after),
        removed: stretches(&before_tokens, &kept_before),
    }
}

fn lines(text: &[char]) -> Vec<&[char]> {
    text.split(|c| *c == LINE_BREAK).collect()
}

/// A word-level diff by R277's rules. Texts with the same number of lines diff line against same-place line
/// (a fused text's ingredients, R102).
pub fn word_diff(before: &[char], after: &[char]) -> WordDiff {
    let before_lines = lines(before);
    let after_lines = lines(after);
    if after_lines.len() == before_lines.len() {
        let mut diff = WordDiff::default();
        let (mut before_offset, mut after_offset) = (0, 0);
        for (before_line, after_line) in before_lines.iter().zip(&after_lines) {
            let line = line_diff(before_line, after_line, before_offset, after_offset);
            diff.added.extend(line.added);
            diff.removed.extend(line.removed);
            before_offset += before_line.len() + 1;
            after_offset += after_line.len() + 1;
        }
        return diff;
    }
    line_diff(before, after, 0, 0)
}

pub fn radiant_marks(base: &[char], radiant: &[char]) -> Vec<TextRange> {
    word_diff(base, radiant).added
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(text: &str) -> Vec<char> {
        text.chars().collect()
    }

    fn marked(base: &str, radiant: &str) -> Vec<String> {
        let radiant = chars(radiant);
        radiant_marks(&chars(base), &radiant)
            .iter()
            .map(|range| radiant[range.start..range.end].iter().collect())
            .collect()
    }

    #[test]
    fn a_radiant_text_marks_what_the_base_lacks() {
        assert_eq!(marked("Charge", "Charge, First Strike"), vec!["First Strike"]);
        assert_eq!(marked("Deal 3 damage.", "Deal 9 damage."), vec!["9"]);
    }

    #[test]
    fn case_marks_nothing_and_a_mark_never_ends_on_a_separator() {
        assert!(marked("Bounce a unit.", "bounce a unit.").is_empty());
        assert_eq!(
            marked("Draw a card.", "Draw a card. Deal 2 damage."),
            vec!["Deal 2 damage"]
        );
    }

    #[test]
    fn a_chinese_text_is_compared_character_by_character() {
        assert_eq!(marked("造成3点伤害。", "造成9点伤害。"), vec!["9"]);
    }

    #[test]
    fn a_fused_text_is_compared_line_by_line() {
        assert_eq!(marked("Rush\nTaunt", "Rush\nTaunt, Charge"), vec!["Charge"]);
    }

    #[test]
    fn the_older_text_loses_what_the_newer_does_not_keep() {
        let diff = word_diff(&chars("Deal 3 damage."), &chars("Deal 4 damage."));
        assert_eq!(diff.removed, vec![TextRange { start: 5, end: 6 }]);
        assert_eq!(diff.added, vec![TextRange { start: 5, end: 6 }]);
    }

    fn struck(before: &str, after: &str) -> Vec<String> {
        let before = chars(before);
        word_diff(&before, &chars(after))
            .removed
            .iter()
            .map(|range| before[range.start..range.end].iter().collect())
            .collect()
    }

    /// R277, R388: both sides keep one longest common subsequence when words trade places.
    #[test]
    fn r277_r388_both_sides_keep_one_longest_common_subsequence() {
        let (before, after) = (
            "Summon a 1/1, then draw a card.",
            "Draw a card, then summon a 2/2.",
        );
        assert_eq!(marked(before, after), vec!["Draw", "card", "summon", "2/2"]);
        assert_eq!(struck(before, after), vec!["Summon", "1/1", "draw", "card"]);
        let (before, after) = ("Give a unit +1/+1 and Taunt.", "Give a unit Taunt and +2/+2.");
        assert_eq!(marked(before, after), vec!["and +2/+2"]);
        assert_eq!(struck(before, after), vec!["+1/+1 and"]);
        assert_eq!(marked("one one two two", "one two one one two"), vec!["one one"]);
        assert_eq!(struck("one one two two", "one two one one two"), vec!["one"]);
    }

    /// R277, R388: a phrase said once more is marked once; once less, struck once.
    #[test]
    fn r277_r388_a_phrase_said_once_more_or_once_less_is_marked_or_struck_once() {
        assert_eq!(
            marked("Draw a card.", "Draw a card. Draw a card."),
            vec!["Draw a card"]
        );
        assert_eq!(
            struck("Draw a card. Draw a card.", "Draw a card."),
            vec!["Draw a card"]
        );
    }

    /// R102: fused texts of as many lines compare line by line; others compare whole.
    #[test]
    fn r102_fused_lines_pair_up_by_place_and_unpaired_lines_compare_whole() {
        let swapped = word_diff(&chars("Taunt\nRush"), &chars("Rush\nTaunt"));
        let range = |start, end| TextRange { start, end };
        assert_eq!(swapped.added, vec![range(0, 4), range(5, 10)]);
        assert_eq!(swapped.removed, vec![range(0, 5), range(6, 10)]);
        assert_eq!(marked("Rush", "Rush\nTaunt"), vec!["Taunt"]);
    }
}
