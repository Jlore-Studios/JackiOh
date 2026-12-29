//! A face's text as spans (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, B10; SPEC §10.10): the one place that decides what rides
//! on a card's plain words, so every surface prints them the same way:
//! - glossary terms in bold (`Keyword`, `glossary.rs`), a translated text's those its English marks (R10101000);
//! - on a Radiant face, what its base face lacks (`marks`, R277);
//! - the names the card's `refs` link (`refs.rs`, R279), as references; a term inside a name is not bolded
//!   ("Rush Token");
//! - in play, what its formula comes to now (`values`, R280, R372), each after its own line's label (a fused
//!   card prints its ingredients' texts in turn, R102);
//! - in play, the numbers the view moved off their printed values (`tuned`, R386).
//!
//! A mark that crosses a name's edge is cut there, so marks and references nest; spans come out as a tree,
//! outermost first.

use jackioh_engine::wire::{CardDef, KeywordKind, PreviewValue};

use super::diff::TextRange;
use super::glossary::{Token, entry, tokenize, tokenize_own};
use super::language::Tongue;
use super::refs::{RefMatch, Shortened, find_named};
use super::text::{Text, find_from};
use super::tuning::number_title;
use super::types::{GlossaryEntry, Locale, RichText, Span};
use super::words::Words;

#[derive(Clone, Copy, Default)]
pub struct Dressing<'a> {
    /// R279: the definitions `CardDef.refs` lists.
    pub refs: &'a [CardDef],
    /// R9650000: what a written short form says of the cards it names; `None` for every other text.
    pub shortened: Option<&'a Shortened>,
    /// R1301: the text's own words, which name its references by their names in them.
    pub tongue: Tongue<'a>,
    pub values: &'a [PreviewValue],
}

struct Insert {
    at: usize,
    text: String,
    label: String,
    /// Whether the text names the label.
    named: bool,
}

struct Term {
    start: usize,
    end: usize,
    entry: GlossaryEntry,
}

struct Wrap {
    start: usize,
    end: usize,
    kind: WrapKind,
}

enum WrapKind {
    Mark,
    Ref { id: String, radiant: bool },
}

/// R280, R372: what a value prints as: the view's word for it (#93's grade letter, "C"), else its number.
pub fn printed_value(entry: &PreviewValue) -> String {
    match &entry.display {
        Some(display) if !display.is_empty() => display.clone(),
        _ => entry.value.to_string(),
    }
}

/// R280: each value after its label's nth occurrence for the nth entry with that label. A label with fewer
/// occurrences keeps its values together past its last (a Radiant Lizard's Breath shows both largest piles
/// together); a label never named, or empty, falls to the end.
fn inserts_of(text: &[char], values: &[PreviewValue]) -> Vec<Insert> {
    let mut seen: Vec<(&str, usize)> = Vec::new();
    values
        .iter()
        .map(|entry| {
            let nth = match seen.iter_mut().find(|(label, _)| *label == entry.label) {
                Some((_, count)) => {
                    let nth = *count;
                    *count += 1;
                    nth
                }
                None => {
                    seen.push((entry.label.as_str(), 1));
                    0
                }
            };
            let label: Vec<char> = entry.label.chars().collect();
            let mut found: Option<usize> = None;
            let mut last: Option<usize> = None;
            if !label.is_empty() {
                let mut from = 0;
                for _ in 0..=nth {
                    found = find_from(text, &label, from);
                    match found {
                        Some(at) => {
                            last = Some(at);
                            from = at + 1;
                        }
                        None => break,
                    }
                }
            }
            let at = found.or(last);
            Insert {
                at: at.map_or(text.len(), |at| at + label.len()),
                text: printed_value(entry),
                label: entry.label.clone(),
                named: at.is_some(),
            }
        })
        .collect()
}

fn contains(outer: (usize, usize), inner: (usize, usize)) -> bool {
    outer.0 <= inner.0 && inner.1 <= outer.1
}

/// The marks, each cut at the edge of a reference it crosses, so marks and references nest. An empty mark
/// marks nothing.
fn nested_marks(marks: &[TextRange], refs: &[(usize, usize)]) -> Vec<TextRange> {
    let mut out = Vec::new();
    for mark in marks.iter().filter(|mark| mark.end > mark.start) {
        let this = (mark.start, mark.end);
        let mut cuts: Vec<usize> = refs
            .iter()
            .filter(|reference| !contains(this, **reference) && !contains(**reference, this))
            .flat_map(|reference| [reference.0, reference.1])
            .filter(|point| *point > mark.start && *point < mark.end)
            .collect();
        cuts.sort_unstable();
        cuts.dedup();
        let mut from = mark.start;
        for point in cuts {
            out.push(TextRange {
                start: from,
                end: point,
            });
            from = point;
        }
        out.push(TextRange {
            start: from,
            end: mark.end,
        });
    }
    out
}

struct Builder<'a> {
    text: &'a [char],
    wraps: Vec<Wrap>,
    terms: Vec<Term>,
    inserts: Vec<Insert>,
    emitted: Vec<bool>,
    tuned: &'a [super::tuning::TunedRange],
    words: Words<'a>,
    /// The words a value's title is in: its label is the text's own.
    label_words: Words<'a>,
}

impl Builder<'_> {
    fn slice(&self, from: usize, to: usize) -> String {
        self.text[from..to].iter().collect()
    }

    fn values_at(&mut self, point: usize) -> Vec<Span> {
        let mut out = Vec::new();
        for (at, insert) in self.inserts.iter().enumerate() {
            if insert.at != point || self.emitted[at] {
                continue;
            }
            self.emitted[at] = true;
            // R9596000: a label its language has no words for is still English, and named nowhere in the text.
            let label_words = if insert.named || self.label_words.language.is_none() {
                self.label_words
            } else {
                Words::new(Locale::En)
            };
            out.push(Span::Text {
                text: " ".to_string(),
            });
            out.push(Span::Value {
                text: format!("{{{}}}", insert.text),
                value: insert.text.clone(),
                label: insert.label.clone(),
                title: label_words.say_with(
                    "{label}: currently {value}",
                    &[("label", insert.label.clone()), ("value", insert.text.clone())],
                ),
            });
        }
        out
    }

    fn numbers(&self, from: usize, to: usize) -> Vec<Span> {
        let mut points = vec![from, to];
        for range in self.tuned {
            for point in [range.start, range.end] {
                if (from..=to).contains(&point) {
                    points.push(point);
                }
            }
        }
        points.sort_unstable();
        points.dedup();
        let mut out = Vec::new();
        for pair in points.windows(2) {
            let (start, end) = (pair[0], pair[1]);
            let text = self.slice(start, end);
            match self
                .tuned
                .iter()
                .find(|candidate| candidate.start <= start && start < candidate.end)
            {
                None => out.push(Span::Text { text }),
                Some(range) => {
                    let value = self
                        .slice(range.start, range.end)
                        .parse::<i32>()
                        .unwrap_or(range.printed);
                    out.push(Span::Number {
                        text,
                        key: range.key.clone(),
                        printed: range.printed,
                        way: range.way,
                        title: number_title(self.words, range.way, range.printed, value, range.spell_damage),
                        spell_damage: range.spell_damage,
                    });
                }
            }
        }
        out
    }

    fn plain(&mut self, start: usize, end: usize, in_ref: bool) -> Vec<Span> {
        let mut points = vec![start, end];
        if !in_ref {
            for term in &self.terms {
                for point in [term.start, term.end] {
                    if (start..=end).contains(&point) {
                        points.push(point);
                    }
                }
            }
        }
        for insert in &self.inserts {
            if (start..=end).contains(&insert.at) {
                points.push(insert.at);
            }
        }
        points.sort_unstable();
        points.dedup();
        let mut out = Vec::new();
        for pair in points.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let term = if in_ref {
                None
            } else {
                self.terms
                    .iter()
                    .find(|range| range.start <= from && from < range.end)
                    .map(|range| range.entry.clone())
            };
            let numbers = self.numbers(from, to);
            match term {
                None => out.extend(numbers),
                Some(entry) => out.push(Span::Keyword {
                    entry,
                    children: numbers,
                }),
            }
            if to < end {
                out.extend(self.values_at(to));
            }
        }
        out
    }

    fn draw(&mut self, start: usize, end: usize, within: &[usize], in_ref: bool) -> Vec<Span> {
        let inside: Vec<usize> = within
            .iter()
            .copied()
            .filter(|at| self.wraps[*at].start >= start && self.wraps[*at].end <= end)
            .collect();
        // The outermost wraps: those no other wrap holds; a mark and reference over the same words put the
        // reference outside.
        let holds = |outer: usize, inner: usize| {
            let (o, i) = (&self.wraps[outer], &self.wraps[inner]);
            outer != inner
                && contains((o.start, o.end), (i.start, i.end))
                && (!contains((i.start, i.end), (o.start, o.end)) || matches!(o.kind, WrapKind::Ref { .. }))
        };
        let mut top: Vec<usize> = inside
            .iter()
            .copied()
            .filter(|wrap| !inside.iter().any(|other| holds(*other, *wrap)))
            .collect();
        top.sort_by_key(|wrap| self.wraps[*wrap].start);
        let mut out = Vec::new();
        let mut at = start;
        for wrap in top {
            let (wrap_start, wrap_end) = (self.wraps[wrap].start, self.wraps[wrap].end);
            if wrap_start > at {
                out.extend(self.plain(at, wrap_start, in_ref));
                out.extend(self.values_at(wrap_start));
            }
            let rest: Vec<usize> = inside.iter().copied().filter(|other| *other != wrap).collect();
            let reference = match &self.wraps[wrap].kind {
                WrapKind::Mark => None,
                WrapKind::Ref { id, radiant } => Some((id.clone(), *radiant)),
            };
            match reference {
                None => {
                    let children = self.draw(wrap_start, wrap_end, &rest, in_ref);
                    out.push(Span::Mark { children });
                }
                Some((def_id, radiant)) => {
                    let children = self.draw(wrap_start, wrap_end, &rest, true);
                    out.push(Span::Card {
                        def_id,
                        radiant,
                        children,
                    });
                }
            }
            out.extend(self.values_at(wrap_end));
            at = wrap_end;
        }
        if at < end {
            out.extend(self.plain(at, end, in_ref));
        }
        out
    }
}

fn merged(spans: Vec<Span>) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    for span in spans {
        let span = match span {
            Span::Keyword { entry, children } => Span::Keyword {
                entry,
                children: merged(children),
            },
            Span::Card {
                def_id,
                radiant,
                children,
            } => Span::Card {
                def_id,
                radiant,
                children: merged(children),
            },
            Span::Mark { children } => Span::Mark {
                children: merged(children),
            },
            other => other,
        };
        if let (Some(Span::Text { text: before }), Span::Text { text }) = (out.last_mut(), &span) {
            before.push_str(text);
            continue;
        }
        out.push(span);
    }
    out
}

/// R279, R1301: the names in `chars` that point at one of the dressing's cards.
pub fn refs_in(chars: &[char], dressing: &Dressing<'_>) -> Vec<RefMatch> {
    if dressing.refs.is_empty() {
        return Vec::new();
    }
    let whole = Shortened::default();
    let shortened = dressing.shortened.unwrap_or(&whole);
    let named: Vec<CardDef> = dressing.refs.iter().map(|def| dressing.tongue.def(def)).collect();
    find_named(chars, &named, shortened, dressing.tongue.ref_style())
}

/// The terms `spans` mark, each once.
pub fn terms_marked(spans: &[Span]) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for span in spans {
        let (own, children) = match span {
            Span::Keyword { entry, children } => (Some(entry.id.as_str()), children),
            Span::Card { children, .. } | Span::Mark { children } => (None, children),
            _ => continue,
        };
        for id in own.into_iter().chain(terms_marked(children)) {
            if !out.contains(&id) {
                out.push(id);
            }
        }
    }
    out
}

/// The terms of a text, each with its entry in the words the text is in. `english` is what a text of another
/// language translates (R10101000): the spans of the English face's own, whose terms alone it may mark.
fn terms_of(chars: &[char], tongue: Tongue<'_>, english: Option<&[Span]>) -> Vec<Term> {
    let (tokens, tongue) = match english {
        None => (tokenize(chars), Tongue::English),
        Some(spans) => {
            let spellings = tongue.spellings(&terms_marked(spans));
            (tokenize_own(chars, &spellings), tongue)
        }
    };
    let mut out = Vec::new();
    let mut at = 0;
    for token in tokens {
        match token {
            Token::Text(plain) => at += plain.chars().count(),
            Token::Term { text, term } => {
                let end = at + text.chars().count();
                if let Some(entry) = entry(term) {
                    out.push(Term {
                        start: at,
                        end,
                        entry: tongue.glossary(entry),
                    });
                }
                at = end;
            }
        }
    }
    out
}

pub fn spans_of(text: &Text, dressing: &Dressing<'_>, english: Option<&[Span]>, words: Words) -> Vec<Span> {
    let chars = &text.full;
    let ref_matches = refs_in(chars, dressing);
    let ref_spans: Vec<(usize, usize)> = ref_matches.iter().map(|found| (found.start, found.end)).collect();
    let mut wraps: Vec<Wrap> = ref_matches
        .into_iter()
        .map(|found| Wrap {
            start: found.start,
            end: found.end,
            kind: WrapKind::Ref {
                id: found.id,
                radiant: found.radiant,
            },
        })
        .collect();
    wraps.extend(
        nested_marks(&text.marks, &ref_spans)
            .into_iter()
            .map(|range| Wrap {
                start: range.start,
                end: range.end,
                kind: WrapKind::Mark,
            }),
    );

    let inserts = inserts_of(chars, dressing.values);
    let emitted = vec![false; inserts.len()];
    let within: Vec<usize> = (0..wraps.len()).collect();
    let mut builder = Builder {
        text: chars,
        wraps,
        terms: terms_of(chars, dressing.tongue, english),
        inserts,
        emitted,
        tuned: &text.tuned,
        words,
        label_words: dressing.tongue.words(words),
    };
    let mut spans = builder.draw(0, chars.len(), &within, false);
    spans.extend(builder.values_at(chars.len()));
    merged(spans)
}

/// `english` is the same text on the English face, for a face in another language. A text that reads as it does
/// is English still (R9596000), terms and rules with it.
pub fn rich(text: &Text, dressing: &Dressing<'_>, english: Option<&RichText>, words: Words) -> RichText {
    let full = text.string();
    let english = english.filter(|english| !dressing.tongue.is_english() && english.full != full);
    let spans = spans_of(text, dressing, english.map(|english| &english.spans[..]), words);
    let unlinked = names_a_card(&spans).then(|| {
        let bare = Dressing {
            refs: &[],
            ..*dressing
        };
        let english = english.map(|english| english.unlinked.as_ref().unwrap_or(&english.spans));
        spans_of(text, &bare, english.map(Vec::as_slice), words)
    });
    RichText {
        full,
        spans,
        unlinked,
    }
}

fn names_a_card(spans: &[Span]) -> bool {
    spans.iter().any(|span| match span {
        Span::Card { .. } => true,
        Span::Keyword { children, .. } | Span::Mark { children } => names_a_card(children),
        _ => false,
    })
}

pub fn rich_words(words_text: &str, words: Words) -> RichText {
    let text = Text::plain(words_text);
    RichText {
        full: words_text.to_string(),
        spans: spans_of(&text, &Dressing::default(), None, words),
        unlinked: None,
    }
}

/// R10101000: a line of keywords, each written as `written` and marked as its own term, in `tongue`.
pub fn keyword_line(keywords: &[(KeywordKind, String)], comma: &str, tongue: Tongue<'_>) -> RichText {
    let mut spans = Vec::new();
    for (kind, written) in keywords {
        if !spans.is_empty() {
            spans.push(Span::Text {
                text: comma.to_string(),
            });
        }
        let word = Span::Text {
            text: written.clone(),
        };
        spans.push(match entry(kind.as_str()) {
            Some(entry) => Span::Keyword {
                entry: tongue.glossary(entry),
                children: vec![word],
            },
            None => word,
        });
    }
    let written: Vec<&str> = keywords.iter().map(|(_, written)| written.as_str()).collect();
    RichText {
        full: written.join(comma),
        spans: merged(spans),
        unlinked: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::face::tuning::TunedRange;
    use crate::face::types::{Locale, Way};

    fn en() -> Words<'static> {
        Words::new(Locale::En)
    }

    fn text(span: &Span) -> String {
        match span {
            Span::Text { text } | Span::Number { text, .. } | Span::Value { text, .. } => text.clone(),
            Span::Keyword { children, .. } | Span::Card { children, .. } | Span::Mark { children } => {
                children.iter().map(self::text).collect()
            }
        }
    }

    #[test]
    fn terms_are_bold_and_the_rest_plain() {
        let spans = rich_words("Cry: Deal 3 damage.", en()).spans;
        assert_eq!(spans.len(), 2);
        assert!(matches!(&spans[0], Span::Keyword { entry, .. } if entry.id == "Cry"));
        assert_eq!(text(&spans[1]), " Deal 3 damage.");
    }

    #[test]
    fn a_mark_wraps_the_words_a_radiant_face_adds_and_a_number_the_view_moved() {
        let mut t = Text::plain("Deal 9 damage to Rush");
        t.marks = vec![TextRange { start: 5, end: 6 }];
        t.tuned = vec![TunedRange {
            start: 5,
            end: 6,
            key: "dmg".into(),
            printed: 3,
            way: Way::Better,
            spell_damage: None,
        }];
        let spans = spans_of(&t, &Dressing::default(), None, en());
        assert!(
            matches!(&spans[1], Span::Mark { children } if matches!(&children[0], Span::Number { printed: 3, way: Way::Better, .. }))
        );
        assert_eq!(
            spans.iter().map(text).collect::<String>(),
            "Deal 9 damage to Rush"
        );
    }

    #[test]
    fn a_value_prints_after_its_label_and_a_missing_label_falls_to_the_end() {
        let values = [
            PreviewValue {
                label: "damage".into(),
                value: 4,
                display: None,
                ids: None,
            },
            PreviewValue {
                label: "nowhere".into(),
                value: 2,
                display: Some("C".into()),
                ids: None,
            },
        ];
        let t = Text::plain("Deal damage twice");
        let spans = spans_of(
            &t,
            &Dressing {
                values: &values,
                ..Dressing::default()
            },
            None,
            en(),
        );
        let flat: String = spans.iter().map(text).collect();
        assert_eq!(flat, "Deal damage {4} twice {C}");
    }

    /// R280, R372: a value prints its view-named word, else its number.
    #[test]
    fn r280_a_value_prints_its_word_and_its_number_where_the_word_is_empty() {
        let value = |display: Option<&str>| PreviewValue {
            label: "grade".to_string(),
            value: 3,
            display: display.map(str::to_string),
            ids: None,
        };
        assert_eq!(printed_value(&value(Some("C"))), "C");
        assert_eq!(printed_value(&value(Some(""))), "3");
        assert_eq!(printed_value(&value(None)), "3");
    }

    /// R280: the nth value of a label prints after its nth occurrence.
    #[test]
    fn r280_each_value_follows_its_labels_own_occurrence() {
        let text: Vec<char> = "damage, damage, damage.".chars().collect();
        let values: Vec<PreviewValue> = (1..=3)
            .map(|value| PreviewValue {
                label: "damage".to_string(),
                value,
                display: None,
                ids: None,
            })
            .collect();
        let at: Vec<usize> = inserts_of(&text, &values)
            .iter()
            .map(|insert| insert.at)
            .collect();
        assert_eq!(at, vec![6, 14, 22]);
    }

    /// R279: a mark is cut at the edge of a reference it crosses, kept whole where it holds, lies inside or
    /// touches one.
    #[test]
    fn r279_a_mark_is_cut_only_where_a_reference_crosses_it() {
        let cut = |mark: (usize, usize), reference: (usize, usize)| -> Vec<(usize, usize)> {
            nested_marks(
                &[TextRange {
                    start: mark.0,
                    end: mark.1,
                }],
                &[reference],
            )
            .iter()
            .map(|range| (range.start, range.end))
            .collect()
        };
        assert_eq!(cut((2, 8), (5, 12)), vec![(2, 5), (5, 8)]);
        assert_eq!(cut((5, 12), (2, 8)), vec![(5, 8), (8, 12)]);
        assert_eq!(cut((2, 12), (5, 8)), vec![(2, 12)]);
        assert_eq!(cut((5, 8), (2, 12)), vec![(5, 8)]);
        assert_eq!(cut((5, 9), (2, 5)), vec![(5, 9)]);
        assert_eq!(cut((2, 5), (5, 9)), vec![(2, 5)]);
        assert!(cut((4, 4), (1, 9)).is_empty());
    }

    /// R279: a reference inside a mark is still a reference.
    #[test]
    fn r279_a_reference_inside_a_mark_names_a_card() {
        let card = Span::Card {
            def_id: "core-t-rush".to_string(),
            radiant: false,
            children: Vec::new(),
        };
        assert!(names_a_card(&[Span::Mark { children: vec![card] }]));
        assert!(!names_a_card(&[Span::Mark { children: Vec::new() }]));
    }

    /// R280: a value owed at a mark's end prints after it.
    #[test]
    fn r280_a_value_at_a_marks_end_prints_after_the_mark() {
        let mut text = Text::plain("Deal 9 damage.");
        text.marks = vec![TextRange { start: 5, end: 13 }];
        let values = [PreviewValue {
            label: "damage".to_string(),
            value: 3,
            display: None,
            ids: None,
        }];
        let dressing = Dressing {
            values: &values,
            ..Dressing::default()
        };
        let spans = spans_of(&text, &dressing, None, en());
        let at = spans
            .iter()
            .position(|span| matches!(span, Span::Mark { .. }))
            .expect("a mark");
        let Span::Mark { children } = &spans[at] else {
            unreachable!()
        };
        assert!(!children.iter().any(|span| matches!(span, Span::Value { .. })));
        assert!(
            spans[at + 1..]
                .iter()
                .any(|span| matches!(span, Span::Value { .. }))
        );
    }
}
