//! Which keys of a dictionary also match a finished sentence, and in what order (`words.rs`). `build.rs`
//! includes this file for the Chinese dictionary, and `language.rs` reads it for a language that arrives at
//! run time (R9596000), so the two never part.

fn tokens(key: &str) -> Vec<(usize, usize)> {
    let bytes = key.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'{' {
            let mut to = at + 1;
            while to < bytes.len() && (bytes[to].is_ascii_alphanumeric() || bytes[to] == b'_') {
                to += 1;
            }
            if to > at + 1 && bytes.get(to) == Some(&b'}') {
                found.push((at, to + 1));
                at = to + 1;
                continue;
            }
        }
        at += 1;
    }
    found
}

fn literal_len(key: &str) -> usize {
    let mut length = key.chars().count();
    for (from, to) in tokens(key) {
        length -= key[from..to].chars().count();
    }
    length
}

pub fn own_words(text: &str) -> usize {
    text.split(|c: char| !c.is_alphabetic())
        .filter(|word| !word.is_empty())
        .count()
}

/// Whether a key may match a finished sentence (`i18n.ts`'s `patternsOf`): it holds tokens and at least two
/// words of its own, or every token stands in parentheses and it has one.
fn patterned(key: &str) -> bool {
    let tokens = tokens(key);
    if tokens.is_empty() {
        return false;
    }
    let mut stripped = String::new();
    let mut last = 0;
    let mut enclosed = true;
    for (from, to) in &tokens {
        stripped.push_str(&key[last..*from]);
        stripped.push(' ');
        last = *to;
        enclosed &= key[..*from].ends_with('(') && key[*to..].starts_with(')');
    }
    stripped.push_str(&key[last..]);
    let words = own_words(&stripped);
    words >= 2 || (enclosed && words > 0)
}

/// The keys that match a finished sentence, most specific (longest literal) first, a tie as given.
pub fn matching_order<'a>(keys: impl Iterator<Item = &'a String>) -> Vec<&'a String> {
    let mut keys: Vec<&String> = keys.filter(|key| patterned(key)).collect();
    keys.sort_by_key(|key| std::cmp::Reverse(literal_len(key)));
    keys
}
