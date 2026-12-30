//! R9964000: each text of the mode says what it does in plain words. The finished sentences, Chinese among them, are
//! `apps/web/src/battlegrounds/wording.test.ts`'s.

use jackioh_engine::catalog::registered_catalog;

use super::content::{BgContent, BgEffect, BgRule, BgTiers, bg_content, keyword_named};

const CARD_MAX: usize = 100;
/// A hero power's, or an augment's.
const PICK_MAX: usize = 125;

/// Words of the card game that say nothing here, or that a plainer one replaces.
const NO_WORDS: [&str; 34] = [
    "tribute",
    "tributes",
    "graveyard",
    "turn",
    "turns",
    "mana",
    "deck",
    "draw",
    "draws",
    "aura",
    "reveal",
    "reveals",
    "created",
    "crater",
    "crit",
    "exile",
    "exiled",
    "vanilla",
    "stack",
    "burn",
    "burns",
    "dormant",
    "immune",
    "friendly",
    "permanently",
    "additional",
    "x",
    "multiplied",
    "nullified",
    "beneath",
    "respective",
    "simultaneously",
    "adjacents",
    "hero's",
];
/// Read as they are written, since "costs 1 less gold" is right.
const NO_PHRASES: [&str; 15] = [
    "Cost ",
    "(0)",
    "(1)",
    "to your hand",
    "in your hand from",
    "zone",
    "tavern tier or lower",
    "tavern's tier or lower",
    "in the combat phase",
    "×",
    "lane 1",
    "lane 2",
    "lane 3",
    "1 random",
    "When launched",
];

struct Said {
    id: String,
    text: String,
    max: usize,
}

fn said(content: &BgContent) -> Vec<Said> {
    let mut out: Vec<Said> = Vec::new();
    let mut say = |id: &str, max: usize, text: &str| {
        out.push(Said {
            id: id.to_string(),
            text: text.to_string(),
            max,
        });
    };
    for unit in content.units.values() {
        say(&unit.id, CARD_MAX, &unit.text);
        say(&format!("*{}", unit.id), CARD_MAX, &unit.radiant_text);
    }
    for card in content.backrow.values() {
        say(&card.id, CARD_MAX, &card.text);
        say(&format!("*{}", card.id), CARD_MAX, &card.radiant_text);
    }
    for spell in content.spells.values() {
        say(&spell.id, CARD_MAX, &spell.text);
    }
    for hero in content.heroes.values() {
        say(&hero.id, PICK_MAX, &hero.power.text);
    }
    for augment in content.augments.values() {
        let most = augment.scale.iter().flat_map(|scale| &scale.n).max();
        let text = most.map_or_else(
            || augment.text.clone(),
            |n| augment.text.replace("{n}", &n.to_string()),
        );
        say(&augment.id, PICK_MAX, &text);
    }
    out
}

fn content() -> BgContent {
    jackioh_cards::register_all();
    bg_content()
}

/// Each text that breaks a rule, by what `breaks` finds in it.
fn broken<T: std::fmt::Debug>(breaks: impl Fn(&Said) -> Option<T>) -> Vec<String> {
    let texts = said(&content());
    assert!(texts.len() > 400, "both faces of every card, and what is picked");
    let found = texts
        .iter()
        .filter_map(|said| Some(format!("{}: {:?} in {:?}", said.id, breaks(said)?, said.text)));
    found.collect()
}

const NONE: [&str; 0] = [];

#[test]
fn r9964000_no_text_says_a_word_that_means_nothing_here() {
    let found = broken(|said| {
        let lower = said.text.to_lowercase();
        let mut words = lower.split(|c: char| !(c.is_alphanumeric() || c == '\''));
        let word = words.find(|word| NO_WORDS.contains(word)).map(str::to_string);
        word.or_else(|| {
            let mut phrases = NO_PHRASES.iter();
            phrases
                .find(|phrase| said.text.contains(**phrase))
                .map(|phrase| phrase.to_string())
        })
    });
    assert_eq!(found, NONE);
}

#[test]
fn r9964000_each_text_fits_on_two_short_lines() {
    let found = broken(|said| {
        let length = said.text.chars().count();
        (length > said.max).then_some(length)
    });
    assert_eq!(found, NONE);
}

/// "Taunt, Reborn", and nothing else on that line: nor a second such line, nor "Taunt. Death: …".
#[test]
fn r9964000_a_cards_keywords_are_its_first_line_alone() {
    let found = broken(|said| {
        let mut lines = said.text.lines().enumerate();
        lines.find_map(|(at, line)| {
            let first = line.split_once(". ").map_or(line, |(first, _)| first);
            let keywords = first.split(", ").all(|part| keyword_named(part).is_some());
            (keywords && (at > 0 || first != line)).then(|| line.to_string())
        })
    });
    assert_eq!(found, NONE);
}

#[test]
fn r9964000_a_named_trigger_starts_its_line() {
    const TRIGGERS: [&str; 6] = [
        "Cry:",
        "Death:",
        "Start of combat:",
        "Start of shop:",
        "End of shop:",
        "Start of turn",
    ];
    let found = broken(|said| {
        said.text.lines().find_map(|line| {
            let held = TRIGGERS.iter().find(|trigger| {
                let at = line.find(**trigger);
                // One a card gives stands in quotes.
                at.is_some_and(|at| at > 0 && !line[..at].ends_with('“'))
            });
            held.map(|trigger| trigger.to_string())
        })
    });
    assert_eq!(found, NONE);
}

fn tiers_in(rules: &[BgRule]) -> Vec<BgTiers> {
    fn of(effect: &BgEffect) -> Vec<BgTiers> {
        match effect {
            BgEffect::Find { pick, .. } | BgEffect::AddRandom { pick, .. } => vec![pick.tiers],
            BgEffect::Later { effects, .. }
            | BgEffect::NextCombat { effects }
            | BgEffect::Letter { effects, .. } => effects.iter().flat_map(of).collect(),
            _ => Vec::new(),
        }
    }
    rules.iter().flat_map(|rule| &rule.effects).flat_map(of).collect()
}

#[test]
fn r9964000_a_text_says_each_tier_but_the_taverns_or_lower() {
    let content = content();
    let units = content
        .units
        .values()
        .map(|unit| (&unit.id, &unit.text, &unit.rules));
    let backrow = content
        .backrow
        .values()
        .map(|card| (&card.id, &card.text, &card.rules));
    let spells = content
        .spells
        .values()
        .map(|spell| (&spell.id, &spell.text, &spell.rules));
    let powers = content
        .heroes
        .values()
        .map(|hero| (&hero.id, &hero.power.text, &hero.power.rules));
    let augments = content
        .augments
        .values()
        .map(|augment| (&augment.id, &augment.text, &augment.rules));
    let mut read = 0;
    for (id, text, rules) in units.chain(backrow).chain(spells).chain(powers).chain(augments) {
        for tiers in tiers_in(rules) {
            read += 1;
            let says = match tiers {
                BgTiers::Tavern => {
                    assert!(!text.contains("tavern's tier"), "{id}: {text}");
                    continue;
                }
                BgTiers::Above(0) => "of your tavern's tier".to_string(),
                BgTiers::Above(1) => "one tier above your tavern, up to Tier 6".to_string(),
                BgTiers::Above(up) => format!("{up} tiers above your tavern, up to Tier 6"),
                BgTiers::Exactly(tier) => format!("Tier {tier}"),
            };
            assert!(text.contains(&says), "{id} does not say {says:?}: {text}");
        }
    }
    assert!(read > 10, "{read} finds and random cards");
}

/// R9964001: a Token's entry is only its words, so its numbers stay its card's.
#[test]
fn r9964001_a_token_of_the_mode_has_its_cards_stats() {
    let content = content();
    let tokens: Vec<_> = content.units.values().filter(|unit| unit.token).collect();
    assert!(tokens.len() > 10);
    for token in tokens {
        let card = &registered_catalog()[&token.def];
        if !card.is_token() {
            continue;
        }
        let printed = (card.base.attack, card.base.health);
        assert_eq!(printed, (Some(token.attack), Some(token.health)), "{}", token.id);
        let doubled = (2 * token.attack, 2 * token.health);
        assert_eq!(
            (card.radiant.attack, card.radiant.health),
            (Some(doubled.0), Some(doubled.1)),
            "{}",
            token.id
        );
    }
}
