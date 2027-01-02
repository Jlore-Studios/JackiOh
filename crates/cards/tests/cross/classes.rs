//! R10929000, §5.5: each card a deck may hold has one class of eight, or is Neutral. `classes.json` is the data,
//! `class-mechanics.json` says which classes print each mechanic, and `docs/card-classes.md` gives every card's reason.
//! No rule reads a class, so nothing in `src/` does. All three are read at compile time (CLAUDE.md rule 4).

use indexmap::{IndexMap, IndexSet};
use jackioh_cards::CATALOG;
use jackioh_engine::{CardCost, CardDef, CardType, deckable_pool};
use serde::Deserialize;
use serde_json::Value;

const CLASSES_JSON: &str = include_str!("../../classes.json");
const MECHANICS_JSON: &str = include_str!("../../class-mechanics.json");
const TABLE: &str = include_str!("../../../../docs/card-classes.md");

const NEUTRAL: &str = "Neutral";
const CLASSES: [&str; 8] =
    ["Engineer", "Beastmaster", "Scholar", "Warlord", "Occultist", "Cleric", "Hustler", "Trickster"];

const OWN_MECHANICS: usize = 2;
const SHARED_CLASSES: std::ops::RangeInclusive<usize> = 3..=4;

/// The spread's limits are against the eight classes' own mean, so a new set moves the mean and not the test.
const TOTAL_SPREAD: usize = 6;
const RARITY_SPREAD: usize = 3;
const MYTHIC_SPREAD: usize = 1;
const NEUTRAL_PERCENT: std::ops::RangeInclusive<usize> = 25..=35;
const COST_BANDS: [(&str, std::ops::RangeInclusive<i32>); 3] =
    [("0 to 2", 0..=2), ("3 or 4", 3..=4), ("5 or more", 5..=i32::MAX)];
const FEWEST: usize = 3;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Class,
    Shared,
    Everyone,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mechanic {
    name: String,
    kind: Kind,
    classes: Vec<String>,
    /// Why it is of its kind and its classes'.
    why: String,
    #[serde(default)]
    keywords: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
    /// Matched whole and in their own case in either face's text, `{n|one|many}` included.
    #[serde(default)]
    words: Vec<String>,
    /// Phrases holding a word that are not the mechanic.
    #[serde(default)]
    ignore: Vec<String>,
    /// Cards that print it without having it, each with the reason.
    #[serde(default)]
    except: IndexMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mechanics {
    /// Cards no mechanic counts for, each with the reason.
    exempt: IndexMap<String, String>,
    mechanics: Vec<Mechanic>,
}

fn classes() -> IndexMap<String, String> {
    serde_json::from_str(CLASSES_JSON).expect("classes.json is id to class")
}

fn mechanics() -> Mechanics {
    serde_json::from_str(MECHANICS_JSON).expect("class-mechanics.json parses")
}

fn deck_cards() -> Vec<&'static CardDef> {
    deckable_pool(&CATALOG).collect()
}

/// A wire value's own string: a set, a rarity, a type, a tag or a keyword's kind.
fn word(value: impl serde::Serialize) -> String {
    match serde_json::to_value(value).expect("a wire value") {
        Value::String(text) => text,
        Value::Object(fields) => fields["kind"].as_str().expect("a keyword's kind").to_string(),
        other => panic!("{other} has no name"),
    }
}

fn holds_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        ![before, after].into_iter().flatten().any(|c| c.is_ascii_alphanumeric())
    })
}

/// A face's words in lower case, without its `{key}`s' names: `{n|one|many}` keeps both of its words.
fn plain(text: &str) -> String {
    let mut out = String::new();
    for (at, part) in text.split('{').enumerate() {
        out += if at == 0 { part } else { part.find(['|', '}']).map_or("", |end| &part[end..]) };
    }
    out.to_lowercase()
}

/// A word in its other cases and endings: "Redirect" gives "redirects" and "redirected".
fn forms(word: &str) -> Vec<String> {
    const ENDINGS: [&str; 6] = ["ing", "ed", "es", "s", "d", "e"];
    const SHORTEST_STEM: usize = 4;
    let word = word.to_lowercase();
    let stem = ENDINGS.iter().find_map(|end| word.strip_suffix(end).filter(|s| s.len() >= SHORTEST_STEM));
    let stem = stem.unwrap_or(&word);
    ENDINGS.iter().chain([&""]).map(|end| format!("{stem}{end}")).collect()
}

impl Mechanic {
    fn matches(&self, card: &CardDef) -> bool {
        let faces = [&card.base, &card.radiant];
        card.tags.iter().any(|tag| self.tags.contains(&word(tag)))
            || faces.iter().flat_map(|face| &face.keywords).any(|kept| self.keywords.contains(&word(kept)))
            || faces.iter().any(|face| {
                let text = self.heard(&face.text);
                self.words.iter().any(|word| holds_word(&text, word))
            })
    }

    fn heard(&self, text: &str) -> String {
        self.ignore.iter().fold(text.to_string(), |text, phrase| text.replace(phrase, ""))
    }
}

impl Mechanics {
    fn prints_itself(&self, mechanic: &Mechanic, card: &CardDef) -> bool {
        !self.exempt.contains_key(&card.id)
            && !mechanic.except.contains_key(&card.id)
            && mechanic.matches(card)
    }

    /// Exceptions aside. A class-only mechanic comes with a card the text names (`refs`, which `references.rs` proves).
    fn reaches(&self, mechanic: &Mechanic, card: &CardDef) -> bool {
        mechanic.matches(card)
            || matches!(mechanic.kind, Kind::Class)
                && card.refs.iter().flatten().any(|id| self.prints_itself(mechanic, &CATALOG[id]))
    }

    fn printed(&self, mechanic: &Mechanic, card: &CardDef) -> bool {
        !self.exempt.contains_key(&card.id)
            && !mechanic.except.contains_key(&card.id)
            && self.reaches(mechanic, card)
    }
}

fn cost_of(card: &CardDef) -> Option<i32> {
    match card.cost {
        CardCost::Fixed(cost) | CardCost::Embiggen { base: cost, .. } => Some(cost),
        CardCost::X => None,
    }
}

#[test]
fn r10929000_every_deckable_card_has_one_class_and_nothing_else_has_one() {
    let deck: Vec<&str> = deck_cards().iter().map(|card| card.id.as_str()).collect();
    let lines: Vec<String> = CLASSES_JSON
        .lines()
        .filter_map(|line| line.trim().strip_prefix('"')?.split_once('"').map(|(id, _)| id.to_string()))
        .collect();
    let classes = classes();
    assert_eq!(lines.len(), classes.len(), "classes.json gives a card two lines");
    let missing: Vec<&&str> = deck.iter().filter(|id| !classes.contains_key(**id)).collect();
    assert!(
        missing.is_empty(),
        "no class in crates/cards/classes.json (docs/ADDING_CARDS.md §1): {missing:?}"
    );
    let extra: Vec<&String> = classes.keys().filter(|id| !deck.contains(&id.as_str())).collect();
    assert!(extra.is_empty(), "a token, a rule's card or a mode's own card has no class: {extra:?}");
    assert_eq!(lines, deck, "classes.json keeps the catalog's order");
    for (id, class) in &classes {
        assert!(class == NEUTRAL || CLASSES.contains(&class.as_str()), "{id}: no class is named {class:?}");
    }
}

#[test]
fn r10929000_each_mechanic_is_printed_only_where_its_row_says() {
    let (classes, data) = (classes(), mechanics());
    let mut wrong: Vec<String> = Vec::new();
    for mechanic in &data.mechanics {
        let neutral = match mechanic.kind {
            Kind::Class => false,
            Kind::Shared => true,
            Kind::Everyone => continue,
        };
        let mut printing: IndexSet<&str> = IndexSet::new();
        for card in deck_cards().into_iter().filter(|card| data.printed(mechanic, card)) {
            let class = classes[&card.id].as_str();
            printing.insert(class);
            if !(mechanic.classes.iter().any(|one| one == class) || (neutral && class == NEUTRAL)) {
                wrong.push(format!("{} ({}) is {class} and prints {}", card.id, card.name, mechanic.name));
            }
        }
        for class in mechanic.classes.iter().filter(|class| !printing.contains(class.as_str())) {
            wrong.push(format!("no {class} card prints {}", mechanic.name));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn r10929000_each_class_has_two_mechanics_of_its_own_and_a_shared_one_has_three_or_four_classes() {
    let data = mechanics();
    let mut names: IndexSet<&str> = IndexSet::new();
    let mut own: IndexMap<&str, usize> = CLASSES.iter().map(|class| (*class, 0)).collect();
    for mechanic in &data.mechanics {
        let name = mechanic.name.as_str();
        assert!(names.insert(name), "{name} has two rows");
        assert!(!mechanic.why.trim().is_empty(), "{name} does not say why");
        let listed: IndexSet<&str> = mechanic.classes.iter().map(String::as_str).collect();
        assert_eq!(listed.len(), mechanic.classes.len(), "{name} names a class twice");
        assert!(listed.iter().all(|class| CLASSES.contains(class)), "{name}: {listed:?}");
        match mechanic.kind {
            Kind::Class => {
                assert_eq!(listed.len(), 1, "{name} is class only");
                own[listed[0]] += 1;
            }
            Kind::Shared => assert!(SHARED_CLASSES.contains(&listed.len()), "{name} is shared by {listed:?}"),
            Kind::Everyone => assert!(listed.is_empty(), "{name} is everyone's"),
        }
    }
    for (class, count) in own {
        assert!(count >= OWN_MECHANICS, "{class} has {count} mechanics of its own");
    }
}

#[test]
fn r10929000_a_card_that_names_another_has_its_class_only_mechanics() {
    let data = mechanics();
    let row = |name: &str| data.mechanics.iter().find(|row| row.name == name).expect("a row");
    let card = |name: &str| deck_cards().into_iter().find(|card| card.name == name).expect("a deck card");
    let (resources, tower) = (row("Resources"), card("Abandoned Spice Tower"));
    assert!(!resources.matches(tower) && data.printed(resources, tower), "it adds a Spice");
    let (ranged, core) = (row("Ranged"), card("Drone Core I"));
    assert!(!data.printed(ranged, core), "a shared mechanic is the card's own");
}

/// Words match in their own case and form, so a row that lists too few would pass a card it should hold.
#[test]
fn r10929000_no_card_prints_a_form_of_a_row_s_word_that_the_row_misses() {
    assert!(forms("Redirects").contains(&"redirected".to_string()));
    assert_eq!(plain("{buff|a Fruit|Fruits} +{exile}"), "|a fruit|fruits} +}");
    let data = mechanics();
    let mut wrong: Vec<String> = Vec::new();
    for mechanic in &data.mechanics {
        let forms: IndexSet<String> = mechanic.words.iter().flat_map(|word| forms(word)).collect();
        for card in deck_cards() {
            if data.exempt.contains_key(&card.id) || mechanic.matches(card) {
                continue;
            }
            let texts = [&card.base, &card.radiant].map(|face| plain(&mechanic.heard(&face.text)));
            for form in forms.iter().filter(|form| texts.iter().any(|text| holds_word(text, form))) {
                wrong.push(format!("{} ({}) prints {form:?}: {}", card.id, card.name, mechanic.name));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "add the form to the row's words, or its phrase to ignore:\n{}",
        wrong.join("\n")
    );
}

#[test]
fn r10929000_every_keyword_on_a_deck_card_is_in_one_row() {
    let data = mechanics();
    let mut rows: IndexMap<&str, usize> = IndexMap::new();
    for keyword in data.mechanics.iter().flat_map(|row| &row.keywords) {
        *rows.entry(keyword.as_str()).or_default() += 1;
    }
    let mut wrong: IndexSet<String> = IndexSet::new();
    for card in deck_cards() {
        for keyword in card.base.keywords.iter().chain(&card.radiant.keywords).map(word) {
            let have = rows.get(keyword.as_str()).copied().unwrap_or(0);
            if have != 1 {
                wrong.insert(format!("{keyword} ({}) is in {have} rows of class-mechanics.json", card.id));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn r10929000_every_exception_names_a_card_that_matches_and_gives_its_reason() {
    let data = mechanics();
    let deck: IndexMap<&str, &CardDef> =
        deck_cards().into_iter().map(|card| (card.id.as_str(), card)).collect();
    for (id, why) in &data.exempt {
        let card = deck.get(id.as_str()).unwrap_or_else(|| panic!("{id} is no card a deck may hold"));
        assert!(
            data.mechanics.iter().any(|row| row.matches(card)),
            "{id} prints no mechanic to be exempt from"
        );
        assert!(!why.trim().is_empty(), "{id} gives no reason");
    }
    for mechanic in &data.mechanics {
        for (id, why) in &mechanic.except {
            let card = deck.get(id.as_str()).unwrap_or_else(|| panic!("{id} is no card a deck may hold"));
            assert!(data.reaches(mechanic, card), "{id} does not print {}", mechanic.name);
            assert!(!why.trim().is_empty(), "{id} gives no reason for {}", mechanic.name);
        }
    }
}

#[test]
fn r10929000_the_classes_are_even_in_size_rarity_cost_type_and_set() {
    let classes = classes();
    let deck = deck_cards();
    let count = |class: &str, keep: &dyn Fn(&CardDef) -> bool| {
        deck.iter().filter(|card| classes[&card.id] == class && keep(card)).count()
    };
    let mut wrong: Vec<String> = Vec::new();
    let mut near = |what: &str, limit: usize, keep: &dyn Fn(&CardDef) -> bool| {
        let counts = CLASSES.map(|class| count(class, keep));
        let mean = (counts.iter().sum::<usize>() + CLASSES.len() / 2) / CLASSES.len();
        for (class, have) in CLASSES.iter().zip(counts) {
            if have.abs_diff(mean) > limit {
                wrong.push(format!("{class} has {have} {what}, over {limit} from the classes' {mean}"));
            }
        }
    };
    near("cards", TOTAL_SPREAD, &|_| true);
    for rarity in ["Common", "Rare", "Epic", "Legendary", "Mythic"] {
        let limit = if rarity == "Mythic" { MYTHIC_SPREAD } else { RARITY_SPREAD };
        near(rarity, limit, &|card| word(card.rarity) == rarity);
    }
    let neutral = count(NEUTRAL, &|_| true) * 100 / deck.len();
    if !NEUTRAL_PERCENT.contains(&neutral) {
        wrong.push(format!("{neutral}% of the cards are Neutral"));
    }
    let sets: IndexSet<String> = deck.iter().map(|card| word(card.set)).collect();
    for class in CLASSES {
        let mut some = |what: &str, have: usize| {
            if have < FEWEST {
                wrong.push(format!("{class} has {have} {what}"));
            }
        };
        for (what, band) in &COST_BANDS {
            some(
                &format!("cards of Cost {what}"),
                count(class, &|card| cost_of(card).is_some_and(|n| band.contains(&n))),
            );
        }
        some("Units", count(class, &|card| card.type_ == CardType::Unit));
        some("Spells", count(class, &|card| card.type_ == CardType::Spell));
        some(
            "Traps and Field Spells",
            count(class, &|card| {
                matches!(card.type_, CardType::Trap | CardType::FieldTrap | CardType::FieldSpell)
            }),
        );
        for set in &sets {
            let (have, all) = (count(class, &|card| word(card.set) == *set), count(class, &|_| true));
            if have * 2 > all {
                wrong.push(format!("{have} of {class}'s {all} cards are from {set}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// One of the page's count tables: a row per class, Neutral and all, a column per value of `key`.
fn count_table(title: &str, columns: &[String], key: &dyn Fn(&CardDef) -> String) -> String {
    let classes = classes();
    let deck = deck_cards();
    let mut out =
        format!("| {title} | {} | Total |\n|---|{}\n", columns.join(" | "), "---|".repeat(columns.len() + 1));
    for class in CLASSES.into_iter().chain([NEUTRAL, "All"]) {
        let counts = columns.iter().map(|column| {
            deck.iter()
                .filter(|card| (class == "All" || classes[&card.id] == class) && key(card) == *column)
                .count()
        });
        let counts: Vec<usize> = counts.collect();
        let cells: Vec<String> = counts.iter().map(usize::to_string).collect();
        out += &format!("| {class} | {} | {} |\n", cells.join(" | "), counts.iter().sum::<usize>());
    }
    out
}

#[test]
fn r10929000_the_table_of_every_card_matches_the_data() {
    let classes = classes();
    let deck = deck_cards();
    let (_, rows) =
        TABLE.split_once("| Id | Name | Class | Why |\n|---|---|---|---|\n").expect("the cards' table");
    let rows: Vec<Vec<&str>> =
        rows.lines().map(|line| line.trim_matches('|').split('|').map(str::trim).collect()).collect();
    for (row, card) in rows.iter().zip(&deck) {
        let class = classes[&card.id].as_str();
        assert_eq!(row[..3], [card.id.as_str(), card.name.as_str(), class], "docs/card-classes.md's row");
        assert!(row.len() == 4 && !row[3].is_empty(), "{} gives no reason in docs/card-classes.md", card.id);
    }
    assert_eq!(rows.len(), deck.len(), "docs/card-classes.md has a row for each card a deck may hold");

    let own = |values: &[&str]| values.iter().map(ToString::to_string).collect::<Vec<String>>();
    let sets: IndexSet<String> = deck.iter().map(|card| word(card.set)).collect();
    let cost = |card: &CardDef| match cost_of(card) {
        None => "X".to_string(),
        Some(cost) if cost >= 7 => "7+".to_string(),
        Some(cost) => cost.to_string(),
    };
    let tables = [
        count_table("Rarity", &own(&["Common", "Rare", "Epic", "Legendary", "Mythic"]), &|card| {
            word(card.rarity)
        }),
        count_table("Cost", &own(&["X", "0", "1", "2", "3", "4", "5", "6", "7+"]), &cost),
        count_table("Type", &own(&["Unit", "Spell", "Field Spell", "Trap", "Field Trap"]), &|card| {
            word(card.type_)
        }),
        count_table("Set", &sets.into_iter().collect::<Vec<_>>(), &|card| word(card.set)),
    ];
    for table in tables {
        assert!(TABLE.contains(&table), "docs/card-classes.md's counts are old; they are now:\n{table}");
    }
}
