//! A dictionary key as a pattern a finished sentence may match (`words.rs`), and the order they are tried in:
//! the Chinese dictionary's, and those of a language that arrives at run time (R9596000), alike.

/// A key with fewer words of its own ("{n} cards") would half-translate any sentence that ends the same way, so it
/// answers only where every value is known (R10100000).
const MIN_WIDE_WORDS: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Token {
    name: String,
    /// In parentheses: it stands for one or more characters that are no parenthesis, any other token for one or
    /// more of anything.
    enclosed: bool,
}

/// A key's literal stretches around its tokens: one literal more than tokens.
#[derive(Clone, Debug)]
pub struct Pattern {
    pub key: String,
    literals: Vec<String>,
    tokens: Vec<Token>,
    /// Whether it may match with a value nothing knows (`i18n.ts`'s `patternsOf`): it has at least two words of
    /// its own, or one with every token in parentheses.
    pub wide: bool,
}

pub fn own_words(text: &str) -> usize {
    text.split(|c: char| !c.is_alphabetic())
        .filter(|word| !word.is_empty())
        .count()
}

impl Pattern {
    fn of(key: &str) -> Pattern {
        let bytes = key.as_bytes();
        let mut literals = Vec::new();
        let mut tokens = Vec::new();
        let mut last = 0;
        let mut at = 0;
        while at < bytes.len() {
            if bytes[at] == b'{' {
                let mut to = at + 1;
                while to < bytes.len() && (bytes[to].is_ascii_alphanumeric() || bytes[to] == b'_') {
                    to += 1;
                }
                if to > at + 1 && bytes.get(to) == Some(&b'}') {
                    literals.push(key[last..at].to_string());
                    tokens.push(Token {
                        name: key[at + 1..to].to_string(),
                        enclosed: key[..at].ends_with('(') && key[to + 1..].starts_with(')'),
                    });
                    last = to + 1;
                    at = to;
                }
            }
            at += 1;
        }
        literals.push(key[last..].to_string());
        let words: usize = literals.iter().map(|literal| own_words(literal)).sum();
        let enclosed = tokens.iter().all(|token| token.enclosed);
        Pattern {
            wide: words >= MIN_WIDE_WORDS || (enclosed && words > 0),
            key: key.to_string(),
            literals,
            tokens,
        }
    }

    fn literal_len(&self) -> usize {
        self.literals.iter().map(|literal| literal.chars().count()).sum()
    }

    /// What each token stands for in `text`, every value one `known` accepts and each as short as that allows.
    pub fn values<'t>(
        &self,
        text: &'t str,
        known: &mut dyn FnMut(&str) -> bool,
    ) -> Option<Vec<(&str, &'t str)>> {
        let rest = text.strip_prefix(self.literals.first()?.as_str())?;
        // The key's other words stand in the text at all: the cheap look before the splits are tried.
        if !self.literals[1..]
            .iter()
            .all(|literal| rest.contains(literal.as_str()))
        {
            return None;
        }
        let mut found = Vec::with_capacity(self.tokens.len());
        self.go(rest, 0, known, &mut found).then_some(found)
    }

    fn go<'p, 't>(
        &'p self,
        text: &'t str,
        i: usize,
        known: &mut dyn FnMut(&str) -> bool,
        found: &mut Vec<(&'p str, &'t str)>,
    ) -> bool {
        let Some(token) = self.tokens.get(i) else {
            return text.is_empty();
        };
        let literal = self.literals[i + 1].as_str();
        let mut take = |end: usize| {
            let value = &text[..end];
            if value.is_empty() || (token.enclosed && value.contains(['(', ')'])) || !known(value) {
                return false;
            }
            found.push((token.name.as_str(), value));
            let whole = self.go(&text[end + literal.len()..], i + 1, known, found);
            if !whole {
                found.pop();
            }
            whole
        };
        // The last token's value ends where the key's last words begin.
        if i + 1 == self.tokens.len() {
            return text.strip_suffix(literal).is_some_and(|value| take(value.len()));
        }
        text.char_indices()
            .map(|(end, _)| end)
            .filter(|end| text[*end..].starts_with(literal))
            .any(take)
    }
}

/// The keys that match a finished sentence, the most specific (longest literal) first, a tie as given. One of
/// tokens alone would match anything.
pub fn patterns_of<'a>(keys: impl Iterator<Item = &'a str>) -> Vec<Pattern> {
    let mut patterns: Vec<Pattern> = keys
        .map(Pattern::of)
        .filter(|pattern| !pattern.tokens.is_empty() && pattern.literal_len() > 0)
        .collect();
    patterns.sort_by_key(|pattern| std::cmp::Reverse(pattern.literal_len()));
    patterns
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values<'t>(key: &str, text: &'t str) -> Option<Vec<(String, &'t str)>> {
        let pattern = Pattern::of(key);
        let found = pattern.values(text, &mut |_| true)?;
        Some(
            found
                .into_iter()
                .map(|(name, value)| (name.to_string(), value))
                .collect(),
        )
    }

    #[test]
    fn a_pattern_matches_lazily_and_anchored() {
        assert_eq!(
            values("Stage {n} of {of}, {name}", "Stage 2 of 3, Comradery, Ltd"),
            Some(vec![
                ("n".to_string(), "2"),
                ("of".to_string(), "3"),
                ("name".to_string(), "Comradery, Ltd")
            ])
        );
        assert_eq!(values("Stage {n} of {of}, {name}", "Stage"), None);
        assert_eq!(values("{n} of them", "2 of them all"), None);
    }

    #[test]
    fn a_token_in_parentheses_takes_no_parenthesis() {
        assert!(values("costs ({cost}) now", "costs (3) now").is_some());
        assert!(values("costs ({cost}) now", "costs ((3)) now").is_none());
    }

    /// An empty `{}` and an unclosed one are no token; a token is in parentheses only between both.
    #[test]
    fn an_empty_or_unclosed_brace_is_no_token() {
        for key in ["a {} b", "a {b c", "ends with {a"] {
            assert!(Pattern::of(key).tokens.is_empty(), "{key}");
        }
        for key in ["costs ({n} now", "costs {n}) now"] {
            assert!(!Pattern::of(key).tokens[0].enclosed, "{key}");
        }
        assert!(Pattern::of("costs ({n}) now").tokens[0].enclosed);
    }

    /// R10100000: a split whose values are not all known is passed over for the next one.
    #[test]
    fn r10100000_the_split_whose_values_are_known_is_the_one_taken() {
        let pattern = Pattern::of("{a}: {b}");
        let mut known = |value: &str| matches!(value, "Clock: now" | "20 damage");
        assert_eq!(
            pattern.values("Clock: now: 20 damage", &mut known),
            Some(vec![("a", "Clock: now"), ("b", "20 damage")])
        );
        assert_eq!(pattern.values("Clock: 20 damage", &mut known), None);
    }

    #[test]
    fn the_longest_key_is_first_and_one_of_tokens_alone_is_none() {
        let keys: Vec<String> =
            patterns_of(["{n} of them", "all {n} of them", "{a}{b}", "no token"].into_iter())
                .into_iter()
                .map(|pattern| pattern.key)
                .collect();
        assert_eq!(keys, ["all {n} of them", "{n} of them"]);
        assert!(!Pattern::of("{n} cards").wide);
        assert!(Pattern::of("Overload ({n})").wide);
    }
}
