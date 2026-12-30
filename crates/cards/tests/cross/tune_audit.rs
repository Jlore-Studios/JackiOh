//! R8854000, R8854001 (§6.3, §5.1): every number a card prints is a target of a Buff and a Nerf, in one of
//! the standard categories, or is excused in docs/tune-audit.md; and a number leaves its category's step,
//! floor or cap only with a reason there. The audit is read at compile time (`include_str!`), as
//! docs/radiant-audit.md is.

use indexmap::{IndexMap, IndexSet};
use jackioh_cards::{CATALOG, card_def};
use jackioh_engine::effects::{TUNE_CATEGORIES, category_step, tune_category};
use jackioh_engine::{CardDef, CardType, SetName};

const AUDIT: &str = include_str!("../../../../docs/tune-audit.md");
const FIXED: &str = "## Numbers no Buff or Nerf moves";
const DEPARTURES: &str = "## Numbers that leave their category";
const CHANGED: &str = "## What issue #8854 changed";

/// R7239000: the words that print a number, as digits do; "a", "one" and "once" are left out.
const NUMBER_WORDS: [&str; 17] = [
    "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "twice", "thrice", "double",
    "triple", "half", "third", "fourth", "fifth",
];
/// The numbered keywords, which the menu's own rows tune (R482).
const KEYWORDS: [&str; 13] = [
    "Armor",
    "Lucky",
    "Unlucky",
    "Spell Damage",
    "Brittle",
    "Durability",
    "Echo",
    "Activate",
    "Tribute",
    "Crit",
    "Temporary",
    "Combo",
    "Overload",
];
/// What opens a line with a count that is not a number of the text.
const LABELS: [&str; 9] =
    ["Activate", "Embiggened", "Stage", "Ascent", "Year", "Tribute", "Durability", "Combo", "Echo"];
/// The longest name of a keyword a line lists.
const KEYWORD_LENGTH: usize = 25;

fn entries() -> Vec<&'static CardDef> {
    CATALOG.values().collect()
}

/// The numbers of `text`, in order: runs of digits and `NUMBER_WORDS`.
fn numbers_in(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut run = String::new();
    let flush = |run: &mut String, found: &mut Vec<String>| {
        let word = std::mem::take(run).to_lowercase();
        if word.is_empty() {
            return;
        }
        if word.bytes().any(|byte| byte.is_ascii_digit()) {
            found.extend(
                word.split(|ch: char| !ch.is_ascii_digit()).filter(|n| !n.is_empty()).map(str::to_string),
            );
        } else if NUMBER_WORDS.contains(&word.as_str()) {
            found.push(word);
        }
    };
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            run.push(ch);
        } else {
            flush(&mut run, &mut found);
        }
    }
    flush(&mut run, &mut found);
    found
}

/// A `{key|one|many}` read as its singular words, so a literal among them still counts; a `{key}` as nothing.
fn without_params(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        let (inside, tail) = after.split_once('}').expect("a text closes its {key}");
        out.push_str(before);
        out.push_str(inside.split('|').nth(1).unwrap_or_default());
        rest = tail;
    }
    out + rest
}

/// "(+3)", "2" or "+1": a keyword's or a label's count.
fn is_count(word: &str) -> bool {
    let inner = word.strip_prefix('(').and_then(|word| word.strip_suffix(')')).unwrap_or(word);
    let digits = inner.strip_prefix('+').unwrap_or(inner);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// "Armor 2" or "Divine Shield": one keyword of a line that lists them.
fn is_keyword(part: &str) -> bool {
    if KEYWORDS
        .iter()
        .any(|name| part.strip_prefix(name).and_then(|n| n.strip_prefix(' ')).is_some_and(is_count))
    {
        return true;
    }
    part.starts_with(|ch: char| ch.is_ascii_uppercase())
        && (2..=KEYWORD_LENGTH).contains(&part.chars().count())
        && part.chars().all(|ch| ch.is_ascii_alphabetic() || " ♾\u{fe0f}'-".contains(ch))
        && numbers_in(part).is_empty()
}

/// The names that hold a number, the longest first, so a text that names a card prints none for it.
fn numbered_names() -> Vec<&'static str> {
    let mut names: Vec<&str> =
        entries().iter().map(|card| card.name.as_str()).filter(|name| !numbers_in(name).is_empty()).collect();
    names.sort_by_key(|name| std::cmp::Reverse(name.chars().count()));
    names
}

/// What one face prints as a literal, as docs/tune-audit.md's "How the numbers are read" says.
fn literals_of(text: &str, names: &[&str]) -> Vec<String> {
    // Two-Man (R10343020) is a keyword's name, not a count.
    let mut plain = without_params(text).replace("Two-Man", "Pair");
    for name in names {
        plain = plain.replace(name, "");
    }
    let mut found = Vec::new();
    for line in plain.lines().map(str::trim) {
        if line.trim_end_matches('.').split(',').all(|part| is_keyword(part.trim())) {
            continue;
        }
        let labelled = LABELS.iter().find_map(|label| {
            let rest = line.strip_prefix(label)?.strip_prefix(' ')?;
            let end =
                rest.find(|ch: char| !(ch.is_ascii_digit() || "(+)".contains(ch))).unwrap_or(rest.len());
            is_count(&rest[..end]).then(|| &rest[end..])
        });
        found.extend(numbers_in(labelled.unwrap_or(line)));
    }
    found
}

/// Both faces' literals, each once.
fn literals(card: &CardDef, names: &[&str]) -> IndexSet<String> {
    [&card.base.text, &card.radiant.text].iter().flat_map(|text| literals_of(text, names)).collect()
}

/// The table rows under `heading`, up to the next heading of its level, each row's cells.
fn rows_under(heading: &str) -> Vec<Vec<&'static str>> {
    let (_, section) = AUDIT.split_once(&format!("\n{heading}\n")).unwrap_or_else(|| panic!("no {heading}"));
    let section = section.split("\n## ").next().unwrap_or_default();
    section
        .lines()
        .filter_map(|line| line.strip_prefix("| ")?.strip_suffix(" |"))
        .map(|line| line.split(" | ").collect::<Vec<_>>())
        .filter(|cells| cells[0] != "id")
        .collect()
}

/// The audit's excused literals, by card.
fn excused() -> IndexMap<&'static str, IndexSet<String>> {
    let mut by_card: IndexMap<&str, IndexSet<String>> = IndexMap::new();
    for row in rows_under(FIXED) {
        let [id, name, numbers] = row[..] else { panic!("a row of three cells: {row:?}") };
        assert_eq!(name, card_def(id).name, "{id}");
        for number in numbers.split(", ") {
            assert!(
                by_card.entry(id).or_default().insert(number.to_string()),
                "{id}: {number} is excused twice"
            );
        }
    }
    by_card
}

/// The cards whose literals and excuses differ: a number neither declared nor excused, or a stale row.
fn unexplained<'a>(cards: impl IntoIterator<Item = &'a CardDef>) -> Vec<String> {
    let (names, excused) = (numbered_names(), excused());
    let none = IndexSet::new();
    cards
        .into_iter()
        .filter_map(|card| {
            let printed = literals(card, &names);
            let rows = excused.get(card.id.as_str()).unwrap_or(&none);
            let new: Vec<&String> = printed.difference(rows).collect();
            let stale: Vec<&String> = rows.difference(&printed).collect();
            (!new.is_empty() || !stale.is_empty()).then(|| {
                format!("{} {}: neither declared nor excused {new:?}, stale {stale:?}", card.id, card.name)
            })
        })
        .collect()
}

#[test]
fn r8854001_every_number_a_card_prints_is_a_target_or_excused() {
    assert_eq!(
        unexplained(entries()),
        Vec::<String>::new(),
        "declare it, or give docs/tune-audit.md its reason"
    );
}

/// The done-when of issue #8854: a card with a number that is neither fails, whatever its type.
#[test]
fn r8854001_a_planted_number_fails_the_audit() {
    for type_ in [CardType::Unit, CardType::Spell, CardType::FieldSpell, CardType::Trap, CardType::FieldTrap]
    {
        for text in
            ["Draw 2 cards.", "Deal damage to two enemies.", "Aura: Your {attack|3rd Unit|Units} hit twice."]
        {
            let mut planted = card_def("core-008").clone();
            planted.type_ = type_;
            planted.base.text = text.to_string();
            assert_eq!(unexplained([&planted]).len(), 1, "{type_:?}: {text}");
        }
    }
    let mut declared = card_def("core-008").clone();
    declared.base.text =
        "Armor 2, Divine Shield\nEmbiggened (+3): Draw {draw|card|cards}.\nCry: Add Miner mk4 to your hand."
            .to_string();
    assert_eq!(unexplained([&declared]), Vec::<String>::new());
}

#[test]
fn r7239000_a_count_spelled_as_a_word_is_a_number_a_card_prints() {
    for text in ["Draw two cards.", "Nerf it twice.", "Two enemy Units", "three-digit"] {
        assert_eq!(numbers_in(text).len(), 1, "{text}");
    }
    for text in ["Draw a card.", "Choose one:", "often", "network"] {
        assert_eq!(numbers_in(text), Vec::<String>::new(), "{text}");
    }
}

/// R1748003, which R8854001 widened to every type.
#[test]
fn r1748003_every_number_a_spell_or_field_spell_prints_is_declared_or_excused() {
    let spells =
        entries().into_iter().filter(|card| matches!(card.type_, CardType::Spell | CardType::FieldSpell));
    assert_eq!(unexplained(spells), Vec::<String>::new());
}

/// R3535001: Stinkyscape+'s fixed numbers are listed, each with its reason.
#[test]
fn r3535001_the_stinkyscape_plus_numbers_are_listed() {
    let listed = excused().into_keys().filter(|id| card_def(id).set == SetName::StinkyscapePlus).count();
    assert!(listed > 20, "{listed} cards");
}

/// The keys a declared number of the catalog has, by key less its trailing digits, with its direction.
fn declared_keys() -> IndexSet<(String, String)> {
    entries()
        .iter()
        .flat_map(|card| card.params.iter().flatten())
        .map(|param| {
            let stem = param.key.trim_end_matches(|ch: char| ch.is_ascii_digit());
            (stem.to_string(), format!("{:?}", param.better))
        })
        .collect()
}

#[test]
fn r8854000_every_declared_number_has_one_category() {
    let mut keys: IndexSet<(String, String)> = IndexSet::new();
    for category in TUNE_CATEGORIES {
        for key in category.keys {
            let pair = (key.to_string(), format!("{:?}", category.better));
            assert!(keys.insert(pair), "{key} is in two categories that go {:?}", category.better);
        }
    }
    let declared = declared_keys();
    let homeless: Vec<_> = declared.difference(&keys).collect();
    assert!(homeless.is_empty(), "no category of TUNE_CATEGORIES takes {homeless:?}");
    let unused: Vec<_> = keys.difference(&declared).collect();
    assert!(unused.is_empty(), "no card declares {unused:?}");
}

#[test]
fn r8854000_a_number_leaves_its_category_only_with_a_reason() {
    let mut kept: IndexSet<(&str, &str)> = IndexSet::new();
    for row in rows_under(DEPARTURES) {
        let [id, name, key, why] = row[..] else { panic!("a row of four cells: {row:?}") };
        assert_eq!(name, card_def(id).name, "{id}");
        assert!(!why.trim().is_empty(), "{id} {key}");
        assert!(kept.insert((id, key.trim_matches('`'))), "{id} {key} twice");
    }
    let mut left: IndexSet<(&str, &str)> = IndexSet::new();
    for card in entries() {
        for param in card.params.iter().flatten() {
            let category = tune_category(&param.key, param.better)
                .unwrap_or_else(|| panic!("{} {} has a category", card.id, param.key));
            let own = (param.step, param.min, param.max);
            if own != (Some(category_step(category, param)), Some(category.min), category.max) {
                left.insert((&card.id, &param.key));
            }
        }
    }
    let unexplained: Vec<_> = left.difference(&kept).collect();
    assert!(unexplained.is_empty(), "off its category with no reason: {unexplained:?}");
    let stale: Vec<_> = kept.difference(&left).collect();
    assert!(stale.is_empty(), "back in its category: {stale:?}");
}

/// The audit's third list names cards and declared numbers that exist.
#[test]
fn r8854001_the_audit_names_the_numbers_it_added() {
    let rows = rows_under(CHANGED);
    assert!(rows.len() > 200, "{} rows", rows.len());
    for row in rows {
        let card = card_def(row[0]);
        assert_eq!(row[1], card.name);
        for key in row[2].split('`').skip(1).step_by(2) {
            let declares = card.params.iter().flatten().any(|param| param.key == key);
            assert!(declares, "{} declares {key}", card.id);
        }
    }
}

/// The numbers issue #8854 declared that a fused card reads with no part named (R4334000: an aura, a price,
/// a target check, a hand preview), each under a key only the cards that mean the same by it declare.
const OWN_KEYS: [(&str, &[&str]); 16] = [
    ("armoriesHeld", &["vainglorious-185"]),
    ("cardCrit", &["vainglorious-019"]),
    ("chaosPrice", &["felinorsvshumans-115"]),
    ("comboTimes", &["stinkyscapeplus-162"]),
    ("destroyCost", &["vainglorious-060"]),
    ("exileTimes", &["core-040"]),
    ("felinorTimes", &["core-092"]),
    ("floatTimes", &["felinorsvshumans-016-2"]),
    ("neighborDiscount", &["stinkyscapeplus-069-1"]),
    ("shotPrice", &["felinorsvshumans-053"]),
    ("stanceArmor", &["stinkyscapeplusplus-040"]),
    ("stealCost", &["felinorsvshumans-176", "infiniteassault-131"]),
    ("theirSurcharge", &["infiniteassault-142"]),
    ("timesPerTurn", &["infiniteassault-084", "infiniteassault-181"]),
    ("trapSetCost", &["classic-006"]),
    ("triggerTimes", &["infiniteassault-118"]),
];

#[test]
fn r8854001_a_number_read_with_no_part_named_has_a_key_of_its_own() {
    for (key, cards) in OWN_KEYS {
        let declarers: Vec<&str> = entries()
            .iter()
            .filter(|card| card.params.iter().flatten().any(|param| param.key == key))
            .map(|card| card.id.as_str())
            .collect();
        let mut expected = cards.to_vec();
        expected.sort_by_key(|id| CATALOG.get_index_of(*id));
        assert_eq!(declarers, expected, "`{key}` means one thing: give another card's number another key");
    }
}

/// A Radiant Cloaked Toe Cracker's Traps cost (0) behind an ingredient that sets a cost of its own.
#[test]
fn r8854001_a_fused_aura_keeps_its_number_behind_another_cards_set_cost() {
    use jackioh_engine::mana::effective_cost;
    use jackioh_engine::subsystems::fuse::{FuseArgs, fuse};
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    const TOE_CRACKER: &str = "classic-006";
    const DROAT: &str = "stinkyscapeplus-005";
    const BREEDER: &str = "vainglorious-049";
    const TRAP: &str = "core-085";
    const TRAPS_COST: i32 = 0;

    jackioh_cards::register_all();
    for host in [DROAT, BREEDER] {
        let def = card_def(host);
        let sets = def.params.iter().flatten().find(|param| param.key == "setCost");
        assert!(sets.is_some_and(|param| param.radiant != TRAPS_COST), "{host}");
        let mut s = scenario(json!({
            "seed": "r8854001-fused-aura",
            "p1": {
                "hand": [{ "def": TOE_CRACKER, "radiant": true }, TRAP],
                "field": [{ "def": host, "radiant": true, "lane": 1 }],
            },
        }));
        let kept = s.unit(P1, 1).expect("the host");
        let hand = s.state().players[P1].hand.clone();
        let mut events = Vec::new();
        let mut rng = Rng::new("r8854001-fused-aura", 0);
        fuse(
            &mut EngineSink::new(s.state_mut(), &mut events, &mut rng),
            FuseArgs {
                ingredients: vec![kept.clone(), hand[0].clone()],
                target: Some(kept),
                ..FuseArgs::default()
            },
        )
        .expect("a fusion");
        assert_eq!(effective_cost(s.state(), &hand[1], Default::default()), TRAPS_COST, "behind {host}");
    }
}
