//! R6216000: a §8 Base effect cell prints the numbers its card's filled base text prints (Base faces only).
//! A row that words one differently is in `PARAPHRASED` with its reason.
//! R7369000: the same for the Radiant effect cell against the filled radiant text, with its own
//! `PARAPHRASED_RADIANT` list.

use std::collections::BTreeSet;

use jackioh_engine::{FaceKind, fill_params, fill_text};

use super::aura_label::{SectionEightRow, section_eight_rows};
use super::radiant_stats::{CATALOG_NOTE, TABLE_HEADER};

const PARAPHRASED: &[(&str, &str)] = &[
    ("core-099", "\"Discover a Unit, then Discover another\" for \"Discover 2 Units\""),
    ("classic-058", "\"draw the bottom card\" for \"Draw 1 card\" (`{cards|card|cards}` is 1)"),
    ("classic-079", "\"(1) or more\" for \"more than (0)\""),
    ("meditative-008", "\"6 to 9\" for the climb's steps 6, 7, 8 and 9"),
    ("stinkyscape-137-3", "\"damage equal to your Starship's Attack\" for \"1× your Starship's Attack\""),
    ("stinkyscapeplusplus-042", "the cell lists the five years in order, the card numbers them (\"Year 4\")"),
];

fn word_value(word: &str) -> Option<u32> {
    Some(match word.to_ascii_lowercase().as_str() {
        "a" | "an" | "one" | "another" | "additional" => 1,
        "two" | "twice" | "double" | "doubled" | "halved" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        _ => return None,
    })
}

fn integers(text: &str) -> BTreeSet<u32> {
    let mut found = BTreeSet::new();
    let mut digits = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            digits.push(c);
        } else if !digits.is_empty() {
            if let Ok(number) = digits.parse() {
                found.insert(number);
            }
            digits.clear();
        }
    }
    found
}

fn printed_numbers(cell: &str, def: &jackioh_engine::CardDef, face: FaceKind) -> BTreeSet<u32> {
    let filled = fill_text(&cell.replace("\\|", "|"), def, face, None);
    let mut found = integers(&filled);
    found.extend(
        filled
            .split(|c: char| !c.is_ascii_alphabetic())
            .filter(|word| !word.is_empty())
            .filter_map(word_value),
    );
    found
}

fn section_eight_number_mismatches(note: &str, paraphrased: &[(&str, &str)]) -> Vec<String> {
    let (rows, mut problems) = section_eight_rows(note);
    for row in rows {
        let SectionEightRow { id, def, base, .. } = &row;
        if base == "—" || paraphrased.iter().any(|(listed, _)| *listed == *id) {
            continue;
        }
        let wanted = integers(&fill_params(def, FaceKind::Base, None));
        let printed = printed_numbers(base, def, FaceKind::Base);
        let missing: Vec<String> =
            wanted.iter().filter(|n| !printed.contains(n)).map(u32::to_string).collect();
        if !missing.is_empty() {
            problems.push(format!(
                "{id}: the catalog's base text prints {} that its §8 row's Base effect cell does not (\"{base}\")",
                missing.join(", ")
            ));
        }
    }
    problems
}

fn section_eight_radiant_number_mismatches(note: &str, paraphrased: &[(&str, &str)]) -> Vec<String> {
    let (rows, mut problems) = section_eight_rows(note);
    for row in rows {
        let SectionEightRow { id, def, radiant, .. } = &row;
        if radiant == "—" || paraphrased.iter().any(|(listed, _)| *listed == *id) {
            continue;
        }
        let wanted = integers(&fill_params(def, FaceKind::Radiant, None));
        let printed = printed_numbers(radiant, def, FaceKind::Radiant);
        let missing: Vec<String> =
            wanted.iter().filter(|n| !printed.contains(n)).map(u32::to_string).collect();
        if !missing.is_empty() {
            problems.push(format!(
                "{id}: the catalog's radiant text prints {} that its §8 row's Radiant effect cell does not (\"{radiant}\")",
                missing.join(", ")
            ));
        }
    }
    problems
}

#[test]
fn r6216000_every_section_eight_base_cell_prints_its_cards_numbers() {
    let problems = section_eight_number_mismatches(CATALOG_NOTE, PARAPHRASED);
    assert!(
        problems.is_empty(),
        "§8 rows whose Base effect cell lacks a number catalog.json prints:\n{}",
        problems.join("\n")
    );
}

#[test]
fn r6216000_a_human_golem_row_left_at_five_fails_the_number_check() {
    let row =
        CATALOG_NOTE.lines().find(|line| line.starts_with("| 100.2 |")).expect("§8.14 has Human Golem's row");
    let cells: Vec<&str> = row.trim_matches('|').split(" | ").map(str::trim).collect();
    let base = cells[6];
    assert!(base.contains("+4/+4"), "the row prints the aura as +4/+4: {base}");
    let old = row.replacen(base, &base.replacen("+4/+4", "+5/+5", 1), 1);
    assert_ne!(old, row);
    let problems = section_eight_number_mismatches(&format!("{TABLE_HEADER}\n| --- |\n{old}"), PARAPHRASED);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].starts_with("felinorsvshumans-100-2: "), "{problems:?}");
}

const PARAPHRASED_RADIANT: &[(&str, &str)] = &[
    ("core-025", "the cell names only the added Reborn; the 7 Armor lives in the Base cell"),
    ("core-027", "the cell names the two cards without the lost 7 health; it lives in the Base cell"),
    ("core-031", "the cell names the damage formula without the (1) climb to (4); it lives in the Base cell"),
    ("core-032", "the cell says same for the drawn 2; the count lives in the Base cell"),
    ("core-033", "the cell counts the three copies without the drawn 1; it lives in the Base cell"),
    ("core-042", "the cell rewords the exile without the (2) cost; it lives in the Base cell"),
    ("core-043", "the cell names the targets without the destroyed three; the count lives in the Base cell"),
    ("core-051", "the cell names the Echo without the cost menu; it lives in the Base cell"),
    ("core-054", "the cell names the gift without its 2 and (3); they live in the Base cell"),
    ("core-056", "the cell names only the added Reborn; the numbers live in the Base cell"),
    ("core-066", "the cell names only the added Immutable; the Tribute 1 lives in the Base cell"),
    ("core-068", "the cell names the two damage outcomes; the 10-health threshold lives in the Base cell"),
    ("core-069", "the cell names the (2) cost without the recruited three; it lives in the Base cell"),
    ("core-070", "the cell names the scaling without the +1 step and the 30; they live in the Base cell"),
    ("core-077", "the cell names the (2) less without the (4)+ it hits; it lives in the Base cell"),
    ("core-078", "the cell names the Combo without the Replenished 3; it lives in the Base cell"),
    ("core-079", "the cell names the field service without the Echoed +1; it lives in the Base cell"),
    ("core-080", "the cell counts the three keywords without the discarded 2; it lives in the Base cell"),
    ("core-082", "the cell names the (0) cost without the two Discover menus; they live in the Base cell"),
    ("core-083", "the cell names the Legendaries without the Embiggened (+2); it lives in the Base cell"),
    ("core-087", "the cell names the skipped gift without the (1) and (0); they live in the Base cell"),
    ("core-093", "the cell names the start-of-turn line; the grade ladder lives in the Base cell"),
    ("core-094", "the cell names the gained 6 without the (2) menu; it lives in the Base cell"),
    ("core-095", "the cell points at the effect list without reprinting its numbers"),
    (
        "core-098",
        "the cell lists each power's Radiant delta without the 14-power opener, the costs and the damage",
    ),
    ("core-099", "the cell counts the three Discovers without the fused (0); it lives in the Base cell"),
    ("core-100", "the cell names only the added Charge; the numbers live in the Base cell"),
    ("classic-009", "the cell names the (1) less without the drawn 2; it lives in the Base cell"),
    ("classic-022", "the cell says same for the Bounce without the 4 mana; it lives in the Base cell"),
    ("classic-027", "\"Tripled\" for \"multiplied by 3\""),
    ("classic-035", "the cell names the (4) less without the Embiggened (+2); it lives in the Base cell"),
    (
        "classic-038",
        "the cell counts the 2nd card and the 4 damage without the drawn 1; it lives in the Base cell",
    ),
    ("classic-039", "the cell counts the four counters without the drawn 1 each; it lives in the Base cell"),
    ("classic-045", "the cell names the draw and heal without the Tribute 1; it lives in the Base cell"),
    ("classic-052", "the cell names the heal and the deck without the 0 hit; it lives in the Base cell"),
    ("classic-058", "\"draw the bottom card\" for \"Draw 1 card\" (as the Base waiver)"),
    (
        "classic-061",
        "the cell names the drawn 2 without the Tribute 1 and the three counters; they live in the Base cell",
    ),
    ("classic-064", "the cell names the deck draw without the discarded 2; it lives in the Base cell"),
    (
        "classic-074",
        "the cell says the same for the played Unit without the spent 1; it lives in the Base cell",
    ),
    ("classic-075", "\"quartered\" for \"divided by 4\""),
    ("classic-079", "\"(2) or more\" for \"more than (1)\""),
    ("classic-089", "the cell says same for the discard 2; the count lives in the Base cell"),
    (
        "classicplus-003",
        "the cell counts the six counters without the dealt 1 each; it lives in the Base cell",
    ),
    ("classicplus-007", "the cell names the summon without the placed 2; it lives in the Base cell"),
    ("classicplus-008", "the cell names the Nerf without the drawn 1; it lives in the Base cell"),
    ("classicplus-011", "the cell names only the added Reborn; the 1 damage cap lives in the Base cell"),
    (
        "classicplus-012-7",
        "the cell starts at the summon without the exiled five; the count lives in the Base cell",
    ),
    ("classicplus-013", "the cell names only the added Reborn; the Pancake 1 lives in the Base cell"),
    ("classicplus-019", "the cell counts the five without the zone numbers; they live in the Base cell"),
    ("classicplus-019-3", "the cell names heads without the tails -3/-3; it lives in the Base cell"),
    ("classicplus-021", "the cell names the return without the dealt 1; it lives in the Base cell"),
    (
        "classicplus-023",
        "the cell names the (1) cost without the three cards and the Temporary 2; they live in the Base cell",
    ),
    (
        "classicplus-037",
        "the cell spells out the non-Units without the summoning three; it lives in the Base cell",
    ),
    ("classicplus-042-1", "the cell counts the four without the (0) cost; it lives in the Base cell"),
    ("classicplus-043", "the cell rewords the fuse without the (0) cost; it lives in the Base cell"),
    ("classicplus-054", "the cell counts the Books without the (0) cost; it lives in the Base cell"),
    ("classicplus-061", "the cell counts the Stockpiles without the (0) cost; it lives in the Base cell"),
    ("classicplus-062", "the cell rewords the four cells without their count; it lives in the Base cell"),
    ("classicplus-064", "the cell names only the added Divine Shield; the numbers live in the Base cell"),
    ("classicplus-065-5", "the cell names the Mythics without the (0) cost; it lives in the Base cell"),
    ("classicplus-073", "the cell points at the effect list without reprinting its numbers"),
    ("classicplus-074", "\"every second card\" for \"Every 2 cards\""),
    ("classicplus-075-1", "the cell says Same for the five without their count; it lives in the Base cell"),
    (
        "classicplus-t-ai-04",
        "the cell names the condition without the drawn 1 and the four repeats; they live in the Base cell",
    ),
    ("meditative-002", "the cell lists the keywords without the discarded 1; it lives in the Base cell"),
    ("meditative-003", "the face matches the base face; the exiled 3 lives in the Base cell"),
    ("meditative-004", "the cell names the (2) less without the (0)-(5) menu; it lives in the Base cell"),
    (
        "meditative-005",
        "the cell names the Lifesteal and the X without the dealt 1; it lives in the Base cell",
    ),
    (
        "meditative-007",
        "the cell names the heals, draws and damage without the Tribute 1; it lives in the Base cell",
    ),
    (
        "meditative-008",
        "the cell words the climb as 3 of each without the Ascent steps; they live in the Base cell",
    ),
    ("meditative-011", "the cell names the Radiant copy without the (0) cost; it lives in the Base cell"),
    ("meditative-018", "the cell names only the added Cleave; the Overload (2) lives in the Base cell"),
    (
        "meditative-019",
        "the cell names the 4 Armor and the Rift without the (2) and (3); they live in the Base cell",
    ),
    (
        "meditative-022",
        "the cell names the (2) Fortify without the 8 damage and 8 heal; they live in the Base cell",
    ),
    ("meditative-022-1", "the cell names only the dropped clause; the numbers live in the Base cell"),
    ("meditative-025", "the cell names only the added Immutable; the Tribute 2 lives in the Base cell"),
    ("meditative-028-1", "the cell names only the added Pierce; the taken 7 lives in the Base cell"),
    ("meditative-029", "the cell counts the two Curses without the placed 3; it lives in the Base cell"),
    (
        "meditative-032",
        "the cell names who the learning reaches without the three Units; the count lives in the Base cell",
    ),
    ("meditative-036", "the cell names the ten Buffs without the 50% chance; it lives in the Base cell"),
    ("meditative-039-1", "the cell names only the added Lucky; the odds and health live in the Base cell"),
    (
        "meditative-046",
        "the cell names the Radiant cards without the Embiggened (+1); it lives in the Base cell",
    ),
    ("meditative-049-1", "the cell counts the five plays without the (0) cost; it lives in the Base cell"),
    ("meditative-056", "the cell names the defenders without the Brittle 1; it lives in the Base cell"),
    (
        "meditative-062",
        "the cell names the Radiant-making without the drawn 2 and (1); they live in the Base cell",
    ),
    ("meditative-063", "the cell names the Radiant-making without the summoned 1; it lives in the Base cell"),
    (
        "meditative-069",
        "the cell counts the exiled two without the (4) cost and the spent 1; they live in the Base cell",
    ),
    ("meditative-074", "the cell names the +8/+8 without the (1) less per card; it lives in the Base cell"),
    (
        "meditative-079",
        "the cell names the Radiant-making without the 12 hand size and the drawn 4; they live in the Base cell",
    ),
    (
        "meditative-080",
        "the cell names the exile without the drawn 3 and the (1) less; they live in the Base cell",
    ),
    (
        "meditative-081",
        "the cell names the 100% chance and the drawn 3 without the copied 1; it lives in the Base cell",
    ),
    (
        "meditative-082",
        "the cell names the three Buffs and the loss without the Overload (1); it lives in the Base cell",
    ),
    ("meditative-087", "the cell names the adjacent Buff without the Buffed 1; it lives in the Base cell"),
    ("meditative-089", "the cell names the Aura line without the 4s; they live in the Base cell"),
    ("meditative-091-1", "the cell names only the added First Strike; the summoned 2 lives in the Base cell"),
    ("meditative-095", "the cell points at the effect list without reprinting its numbers"),
    ("meditative-097-1", "\"Buff that Unit\" for \"Buff that Unit 1 time\""),
    (
        "meditative-097-4",
        "the cell names the Shield and the Radiant-making without the Tribute 5 and the (1) limit; they live in the Base cell",
    ),
    (
        "meditative-097-5",
        "the cell names the Armor 6 without the Tribute 2 and the 3x strike; they live in the Base cell",
    ),
    (
        "meditative-097-7",
        "the cell names only the added Armor; the Tribute 3 and Armor 2 live in the Base cell",
    ),
    (
        "meditative-097-8",
        "the cell names only the added Lucky; the Tribute 2 and the 50% live in the Base cell",
    ),
    (
        "meditative-097-9",
        "the cell names the Activate 2 and the Units without the Tribute 5; it lives in the Base cell",
    ),
    ("meditative-101", "the cell names the Activate-for-Cry without the Lucky 1; it lives in the Base cell"),
    (
        "meditativeplus-001-2",
        "the cell counts the fifty and the Bombs without the shuffled 2; it lives in the Base cell",
    ),
    (
        "meditativeplus-004",
        "the cell names the Combat, Supplies and Embiggened lines without the 3- and 5-turn delays; they live in the Base cell",
    ),
    ("meditativeplus-006", "the cell names the Echo 1 without the 3-times cost; it lives in the Base cell"),
    (
        "meditativeplus-009",
        "the cell names the +4 and the Radiant one without the Embiggened (+2); it lives in the Base cell",
    ),
    ("meditativeplus-010", "the cell names the (0) cost without the stolen 1; it lives in the Base cell"),
    (
        "meditativeplus-011",
        "the cell names only the dropped Tribute; the Spell Damage 5 lives in the Base cell",
    ),
    (
        "meditativeplus-012",
        "the cell names only the dropped Tribute; the gained 5 Armor lives in the Base cell",
    ),
    ("meditativeplus-013", "the cell names only the dropped Tribute; the healed 5 lives in the Base cell"),
    ("meditativeplus-014", "the cell names the Radiant ones without the added 2; it lives in the Base cell"),
    (
        "meditativeplus-016",
        "the cell names the potion and the Prime without the (1) cost; it lives in the Base cell",
    ),
    (
        "meditativeplus-016-1",
        "the cell names the Radiant potion without the (3) cost; it lives in the Base cell",
    ),
    (
        "meditativeplus-019",
        "the cell counts the three without the Embiggened (+1); it lives in the Base cell",
    ),
    (
        "meditativeplus-020",
        "the cell names the problems and the (2X/2X) Kenny without the 60 seconds; they live in the Base cell",
    ),
    (
        "meditativeplus-020-1",
        "the cell names the thresholds on X without the 4/8/12/16/20/30 marks; they live in the Base cell",
    ),
    ("meditativeplus-021", "the cell names the (CN) fill without the 3/3 it sets; it lives in the Base cell"),
    (
        "meditativeplus-023",
        "the cell names the Radiant ones without the 1 and 3 and their (+2); they live in the Base cell",
    ),
    (
        "meditativeplus-024",
        "the cell counts the four plays without the 3 Coins and the drawn 1; they live in the Base cell",
    ),
    ("meditativeplus-025", "the cell names the (0) cost without the three blocks; it lives in the Base cell"),
    (
        "stinkyscape-004",
        "the cell names the winning condition without the (0) cost; it lives in the Base cell",
    ),
    (
        "stinkyscape-004-2",
        "the cell names the marked answer without the 30 damage; it lives in the Base cell",
    ),
    (
        "stinkyscape-004-5",
        "the cell names the (0) Books without the set-to-1 health; it lives in the Base cell",
    ),
    ("stinkyscape-005", "the cell prints the doubled cap 40 for the card's 20"),
    (
        "stinkyscape-007",
        "the cell names what turns Radiant without the quest counts; they live in the Base cell",
    ),
    ("stinkyscape-011-2", "the cell names the Echo 5 without the dealt 1; it lives in the Base cell"),
    (
        "stinkyscape-012-1",
        "the cell names the adjacent Units without the 5 Attack; it lives in the Base cell",
    ),
    (
        "stinkyscape-012-2",
        "the cell names the adjacent Units without the 3 Attack; it lives in the Base cell",
    ),
    ("stinkyscape-017", "the cell names the Waraxe without the Dormant 2; it lives in the Base cell"),
    ("stinkyscape-018", "the cell counts the three Brains without the Tribute 1; it lives in the Base cell"),
    ("stinkyscape-018-2", "the cell names the Radiant copy without the (1) more; it lives in the Base cell"),
    ("stinkyscape-019", "the cell names the 20 damage without the Dormant 2; it lives in the Base cell"),
    (
        "stinkyscape-022",
        "the cell counts the four without the 30% chance and the summoned 2 and 2; they live in the Base cell",
    ),
    ("stinkyscape-023", "the cell names the aura and attacks without the +2; it lives in the Base cell"),
    ("stinkyscape-024", "the cell names the aura and attacks without the +3; it lives in the Base cell"),
    ("stinkyscape-026", "the cell names the Radiant choice without the Tribute 2; it lives in the Base cell"),
    ("stinkyscape-029", "the cell names the Radiant ones without the summoned 2; it lives in the Base cell"),
    ("stinkyscape-030", "the cell names the Radiant ones without the summoned 3; it lives in the Base cell"),
    ("stinkyscape-032", "the cell names the Radiant ones without the summoned 5; it lives in the Base cell"),
    ("stinkyscape-033", "the cell names the Radiant ones without the summoned 2; it lives in the Base cell"),
    ("stinkyscape-035", "the cell names the Radiant ones without the summoned 3; it lives in the Base cell"),
    ("stinkyscape-039", "the cell names the Narcors without the Brittle 4; it lives in the Base cell"),
    (
        "stinkyscape-040",
        "the cell counts the placed four without the dealt 1 each; it lives in the Base cell",
    ),
    ("stinkyscape-041", "the cell names the Radiant ones without the added 2; it lives in the Base cell"),
    (
        "stinkyscape-046",
        "the cell names the Interceptors without the 3 actions and the summoned 1 to 2; they live in the Base cell",
    ),
    ("stinkyscape-047", "the cell names the Corvette without the Brittle 3; it lives in the Base cell"),
    ("stinkyscape-051", "the cell names the 2 damage without the Activate 3; it lives in the Base cell"),
    ("stinkyscape-053", "the cell names the Activate 2 without the random 1 to 3; it lives in the Base cell"),
    ("stinkyscape-055", "the cell names the 2 damage without the Activate 4; it lives in the Base cell"),
    (
        "stinkyscape-057",
        "the cell names the Activate 2 without the random 1 to 3 twice; they live in the Base cell",
    ),
    ("stinkyscape-059", "the cell names the 4 damage without the Activate 3; it lives in the Base cell"),
    (
        "stinkyscape-065",
        "the cell names the Radiant Resource without the Activate 2; it lives in the Base cell",
    ),
    (
        "stinkyscape-066",
        "the cell names the Radiant Resource without the Activate 3; it lives in the Base cell",
    ),
    (
        "stinkyscape-074",
        "the cell names the 20/2 and Pierce without the Tribute 3; it lives in the Base cell",
    ),
    ("stinkyscape-080", "the cell names the Miner copy without the Tribute 3; it lives in the Base cell"),
    ("stinkyscape-081", "the cell names the Weapons without the Discovered 2; it lives in the Base cell"),
    (
        "stinkyscape-082",
        "the cell names the Weapons and the 4 Armor without the Discovered 2; it lives in the Base cell",
    ),
    ("stinkyscape-083", "the cell names the Weapons without the 2 times; it lives in the Base cell"),
    (
        "stinkyscape-085",
        "the cell names the Weapons without the Tribute 2 and the Discovered 2; they live in the Base cell",
    ),
    (
        "stinkyscape-086",
        "the cell names the Weapons without the Tribute 6, the 1 less and the Discovered 5; they live in the Base cell",
    ),
    (
        "stinkyscape-095",
        "the cell calls them all Radiant without the Siva 1 and 2; they live in the Base cell",
    ),
    ("stinkyscape-096", "the cell names the Radiant ones without the Tribute 2; it lives in the Base cell"),
    (
        "stinkyscape-097",
        "the cell names the hero-only damage and the Resources without the dealt 2 and the gained 1; they live in the Base cell",
    ),
    ("stinkyscape-099", "the cell names the adjacent Units without the 4X Attack; it lives in the Base cell"),
    (
        "stinkyscape-102",
        "the cell counts the four without the X set at 1, 2, 3 and 4; they live in the Base cell",
    ),
    (
        "stinkyscape-109",
        "the cell names the 12/22 and the Radiant cast without the Tribute 3 and the (1) less; they live in the Base cell",
    ),
    (
        "stinkyscape-111",
        "the cell names the 8/14 and the Radiant hands without the three keywords; it lives in the Base cell",
    ),
    (
        "stinkyscape-112",
        "the cell names the Lucky 1 and the ten Buffs without the quest numbers; they live in the Base cell",
    ),
    ("stinkyscape-112-1", "the cell names only the Lucky line; the option numbers live in the Base cell"),
    (
        "stinkyscape-113",
        "the cell names the 18/30 and the exiled permanents without the Tribute 2 and the (2) cost; they live in the Base cell",
    ),
    (
        "stinkyscape-115",
        "the cell names the 24/18 and the exiled Units without the Tribute 3; it lives in the Base cell",
    ),
    (
        "stinkyscape-116",
        "the cell names the Death and the 5-fewer without the 5/10/15 choice; it lives in the Base cell",
    ),
    ("stinkyscape-117", "the cell names the Bounce without the Overload (2); it lives in the Base cell"),
    (
        "stinkyscape-118",
        "the cell names the enemy Units without the set-to-0 and the Overload (1); they live in the Base cell",
    ),
    ("stinkyscape-124", "the cell names the pieces without the added 3; it lives in the Base cell"),
    ("stinkyscape-127", "the cell says stats only without the Embiggened (+1); it lives in the Base cell"),
    (
        "stinkyscape-128",
        "the cell names the Pierce and the +4 without the Embiggened (+1); it lives in the Base cell",
    ),
    (
        "stinkyscape-129",
        "the cell names the doubled Attack without the Embiggened (+1); it lives in the Base cell",
    ),
    (
        "stinkyscape-144",
        "the cell names the graveyard summon without the (0) launch; it lives in the Base cell",
    ),
    ("stinkyscape-145", "the cell names only the Lucky line; the 5-to-8 Armor lives in the Base cell"),
    (
        "stinkyscape-147",
        "the cell names the 2/4 and the Prime without the IN33DH3's 33; it lives in the Base cell",
    ),
    (
        "stinkyscape-148",
        "the cell names the free travels without the (1) fare and the 20th node; they live in the Base cell",
    ),
    ("stinkyscape-150", "the cell points at the effect list without reprinting its numbers"),
    ("stinkyscape-151", "the cell points at the effect list without reprinting its numbers"),
    (
        "stinkyscape-153",
        "the cell names the Lucky and the Radiant copy without the 15% and 5% chances; they live in the Base cell",
    ),
    ("stinkyscape-154", "the cell names the roll without the (0) cost; it lives in the Base cell"),
    (
        "stinkyscape-155",
        "the cell names the Radiant ones without the gained 3 and the Brittle 1; they live in the Base cell",
    ),
    (
        "stinkyscape-157",
        "the cell names the choice without the middle-3 Gauntlet and the +2; they live in the Base cell",
    ),
    (
        "stinkyscape-159",
        "the cell calls them all Radiant without the Shockwave447's 447; it lives in the Base cell",
    ),
    (
        "stinkyscape-160",
        "the cell names the Radiant ones without the mk1 and mk2; they live in the Base cell",
    ),
    (
        "stinkyscape-164",
        "the cell names the 70% Radiant chance without the 30% exile; it lives in the Base cell",
    ),
    ("stinkyscape-166", "the cell names only the Lucky line; the chances live in the Base cell"),
    ("stinkyscape-167", "the cell names only the Lucky line; the chances live in the Base cell"),
    (
        "stinkyscape-169",
        "the cell names the Resources and the safe Activate without the gained 1; it lives in the Base cell",
    ),
    (
        "stinkyscape-170",
        "the cell names the Resources and the safe Activate without the gained 2; it lives in the Base cell",
    ),
    (
        "stinkyscape-171",
        "the cell names the Resources and the safe Activate without the gained 3; it lives in the Base cell",
    ),
    (
        "stinkyscape-172",
        "the cell names the Resources and the safe Activate without the gained 5; it lives in the Base cell",
    ),
    (
        "stinkyscape-173",
        "the cell names the Spices and the kept damage without the added 3 and the (0); they live in the Base cell",
    ),
    (
        "stinkyscape-174",
        "the cell counts all six without the 30% chance and the five mk1s; they live in the Base cell",
    ),
    ("stinkyscape-t-ai-06", "the cell counts the two mk2s without the (0) cost; it lives in the Base cell"),
    ("stinkyscape-t-axnit", "the cell names the Echo 1 without the dealt 3; it lives in the Base cell"),
    (
        "stinkyscape-t-dormant-starship",
        "[[R349]]'s fallback prints no face of its own; the (4) launch lives in the Base cell",
    ),
    (
        "stinkyscape-t-propagation-layer",
        "the cell names the 24/24 and the drones without the Activate 2; it lives in the Base cell",
    ),
    (
        "stinkyscapeplus-005",
        "the cell names the fused Fruits without the (5), (2) and (3); they live in the Base cell",
    ),
    (
        "stinkyscapeplus-006-1",
        "the cell names the fused Grape without the Woozy 2; it lives in the Base cell",
    ),
    (
        "stinkyscapeplus-010",
        "the cell names the summoned Interceptor without the Activate 2; it lives in the Base cell",
    ),
    ("stinkyscapeplus-017", "the cell names the X and Y without the Overload (1); it lives in the Base cell"),
    (
        "stinkyscapeplus-018",
        "the cell names the X, Y and Z without the Overload (2); it lives in the Base cell",
    ),
    (
        "stinkyscapeplus-024",
        "the cell names the Buff without the 10 and 25 copies and the (+1); they live in the Base cell",
    ),
    ("stinkyscapeplus-032", "the cell names the Nerf without either five-times; it lives in the Base cell"),
    ("stinkyscapeplus-051", "the cell counts the five without the Dormant 2; it lives in the Base cell"),
    ("stinkyscapeplus-060", "the cell names the Weapon without the Discovered 1; it lives in the Base cell"),
    (
        "stinkyscapeplus-061-1",
        "the cell names the Shawarma cap and the Tribute without the Brittle 4, the +3 and the 2; they live in the Base cell",
    ),
    (
        "stinkyscapeplus-063",
        "the cell names the Dormant turn and the same without the Echo +2; it lives in the Base cell",
    ),
    (
        "stinkyscapeplus-064",
        "the cell names the 2 damage, the embiggened 6 and the 0/40 without the (+3); it lives in the Base cell",
    ),
    (
        "stinkyscapeplus-075-1",
        "the cell says Same for the five without their count; it lives in the Base cell",
    ),
    ("stinkyscapeplus-076", "the cell names the Ayy tokens without the mixed 3; it lives in the Base cell"),
    (
        "stinkyscapeplus-087",
        "the cell names the placed four without the 3X stats; they live in the Base cell",
    ),
    (
        "stinkyscapeplus-098",
        "the cell names the (0) meeting without the Shockwave447's 447 and the added 1; they live in the Base cell",
    ),
    ("stinkyscapeplus-142", "the cell points at the effect list without reprinting its numbers"),
    (
        "stinkyscapeplus-159",
        "the cell names the Weapon without the Tribute 2 and the Discovered 1; they live in the Base cell",
    ),
    (
        "stinkyscapeplus-160",
        "the cell names the Radi and the Weapon without the Tribute 3; it lives in the Base cell",
    ),
    (
        "infiniteassault-005",
        "the cell names the (0) Temporary without the (1) cost; it lives in the Base cell",
    ),
    (
        "infiniteassault-015",
        "the cell names the two Drones without the four-Drone +1/+1; they live in the Base cell",
    ),
    ("infiniteassault-023", "the cell names the two cards without the (0) cost; it lives in the Base cell"),
    (
        "infiniteassault-024",
        "the cell names the Radiant Rush without the (1) to (3) costs; they live in the Base cell",
    ),
    (
        "felinorsvshumans-002",
        "the cell names the (5) cut without the Tributed 2 and the (1) steps; they live in the Base cell",
    ),
    ("felinorsvshumans-003", "the cell names the Replenish without the (2) costs; it lives in the Base cell"),
    (
        "felinorsvshumans-010",
        "the cell names the adjacent permanents without the Dormant 2; it lives in the Base cell",
    ),
    (
        "felinorsvshumans-016",
        "the cell names the Stacks without the 2, the (+3), the 6 and the 1 to 6; they live in the Base cell",
    ),
    (
        "felinorsvshumans-018",
        "the cell names the 4 and the Radiant cards without the (5) cost and the Overload (3); they live in the Base cell",
    ),
    (
        "felinorsvshumans-023",
        "the cell names the Radiant ones without the added 3; it lives in the Base cell",
    ),
    (
        "felinorsvshumans-024",
        "the cell names the Starship Pieces without the fused 2; it lives in the Base cell",
    ),
    ("felinorsvshumans-025", "the cell names the Rocks without the 66% chance; it lives in the Base cell"),
    (
        "felinorsvshumans-026",
        "the cell names the Radiant ones without the added 2; it lives in the Base cell",
    ),
    (
        "felinorsvshumans-028",
        "the cell names the Radiant ones without the added 2; it lives in the Base cell",
    ),
    ("felinorsvshumans-030", "the cell names the aimed Books without the cast 5; it lives in the Base cell"),
    (
        "felinorsvshumans-031",
        "the cell names the healed 60 and the Legendaries without the (0) cost and the exactly-1 health; they live in the Base cell",
    ),
    (
        "felinorsvshumans-034",
        "the cell counts the Discovered 3 without the (0) cost and the Overload (2); they live in the Base cell",
    ),
    (
        "felinorsvshumans-040",
        "the cell names the Radiant-making and the Overload (2) without the Tribute 1; it lives in the Base cell",
    ),
    (
        "felinorsvshumans-046",
        "the cell names the Radiant ones without the (2) cost; it lives in the Base cell",
    ),
    (
        "felinorsvshumans-049-1",
        "the row prints the base face's numbers, noting the list prints no Radiant face",
    ),
    (
        "felinorsvshumans-063",
        "the cell names the non-Human cards without the Overload (2); it lives in the Base cell",
    ),
    (
        "felinorsvshumans-064",
        "the cell names the Radiant one without the (3)+ cost; it lives in the Base cell",
    ),
    ("felinorsvshumans-066", "the cell names the +2/+2 without the (1) Cost; it lives in the Base cell"),
    (
        "felinorsvshumans-074-1",
        "the cell names the Radiant ones without the (4), the four Fusions and the (2); they live in the Base cell",
    ),
    (
        "felinorsvshumans-081",
        "the cell names the pair and the same options without the Woozy 1, 2 and 3; they live in the Base cell",
    ),
    ("felinorsvshumans-084", "the cell names the lines without the gained 1 Jade; it lives in the Base cell"),
    ("felinorsvshumans-085", "the cell names only the dropped Tribute; the Burn 2 lives in the Base cell"),
    ("felinorsvshumans-086", "the cell names only the dropped Tribute; the Toxic 2 lives in the Base cell"),
    (
        "felinorsvshumans-087",
        "the cell names the gained 5 without the (1) and (2) menus; they live in the Base cell",
    ),
    (
        "felinorsvshumans-094",
        "the cell names the Reborn and the same Death without the shuffled 2; it lives in the Base cell",
    ),
    (
        "felinorsvshumans-096",
        "the cell names the Spell Damage +2 and the Spells without the (1) cost; it lives in the Base cell",
    ),
    ("felinorsvshumans-097", "the cell names the (4) Cost without the Dormant 2; it lives in the Base cell"),
    (
        "felinorsvshumans-098-1",
        "the cell names the Portals and the drawn 2 without the shuffled 7; it lives in the Base cell",
    ),
    ("felinorsvshumans-100", "the cell points at the effect list without reprinting its numbers"),
    (
        "felinorsvshumans-101",
        "the cell names the Divine Shield and the Radiant one without the (4) cost; it lives in the Base cell",
    ),
    (
        "felinorsvshumans-108",
        "the cell names the Rush Tokens without the summoned 2; it lives in the Base cell",
    ),
    ("felinorsvshumans-112", "the cell names the Modules without the X-can-be-0; it lives in the Base cell"),
    ("felinorsvshumans-112-3", "the face matches the base face; the dealt 3 lives in the Base cell"),
    (
        "felinorsvshumans-115",
        "the cell names the paid (2) and the Chaos without the Durability 3; it lives in the Base cell",
    ),
    (
        "felinorsvshumans-126",
        "the cell names the (0) Temporary without the two (1) Units; they live in the Base cell",
    ),
    (
        "stinkyscapeplusplus-003",
        "the cell names the Radiant piece without the (2) cost; it lives in the Base cell",
    ),
    (
        "stinkyscapeplusplus-007",
        "the cell names the Radiant ones and the (1) less without the added 3; it lives in the Base cell",
    ),
    (
        "stinkyscapeplusplus-008",
        "the cell names the Radiant ones without the summoned 3; it lives in the Base cell",
    ),
    (
        "stinkyscapeplusplus-009",
        "the cell names the enemy-only without the Dormant 3; it lives in the Base cell",
    ),
    (
        "stinkyscapeplusplus-012",
        "the cell names the Brittle 2 without the Embiggened (+1); it lives in the Base cell",
    ),
    (
        "stinkyscapeplusplus-014",
        "the cell names the Radiant one without the Activate 2; it lives in the Base cell",
    ),
    (
        "stinkyscapeplusplus-015",
        "the cell names the Radiant ones without the gained 4 and the Unlucky 1; they live in the Base cell",
    ),
    (
        "stinkyscapeplusplus-016",
        "the cell names the Radiant ones without the gained 3, the Activate 2 and the Unlucky 1; they live in the Base cell",
    ),
    (
        "stinkyscapeplusplus-018",
        "the cell names the Radiant ones without the Lucky 1; it lives in the Base cell",
    ),
    (
        "stinkyscapeplusplus-020",
        "the cell names the Radiant Spice without the (0) cost; it lives in the Base cell",
    ),
    (
        "stinkyscapeplusplus-021",
        "the cell names the Spices without the Tribute 1, the added 3 and the (0); they live in the Base cell",
    ),
    (
        "stinkyscapeplusplus-022",
        "the cell names the probes without the Durability 4, the mk1 and mk2; they live in the Base cell",
    ),
    ("stinkyscapeplusplus-023", "the cell names the probes without the mk1's 1; it lives in the Base cell"),
    (
        "stinkyscapeplusplus-036",
        "the cell names the Radiant Radi without the Overload (2); it lives in the Base cell",
    ),
    (
        "stinkyscapeplusplus-038",
        "the cell names the Lucky 2 and the +2X/+2X without the 12-sided die; it lives in the Base cell",
    ),
    (
        "stinkyscapeplusplus-040",
        "the cell names the stance choice without the Armor 10; it lives in the Base cell",
    ),
    (
        "stinkyscapeplusplus-042",
        "the cell names the plan's years without the five turns and the C35 Fighter; they live in the Base cell",
    ),
    ("traininggrounds-039", "the cell points at the effect list without reprinting its numbers"),
];

#[test]
fn r7369000_every_section_eight_radiant_cell_prints_its_cards_numbers() {
    let problems = section_eight_radiant_number_mismatches(CATALOG_NOTE, PARAPHRASED_RADIANT);
    assert!(
        problems.is_empty(),
        "§8 rows whose Radiant effect cell lacks a number catalog.json prints:\n{}",
        problems.join("\n")
    );
}

#[test]
fn r7369000_a_radiant_row_left_at_a_wrong_number_fails_the_number_check() {
    let row =
        CATALOG_NOTE.lines().find(|line| line.starts_with("| 100.2 |")).expect("§8.14 has Human Golem's row");
    let cells: Vec<&str> = row.trim_matches('|').split(" | ").map(str::trim).collect();
    let radiant = cells[7];
    assert!(radiant.contains("+8/+8"), "the row prints the aura as +8/+8: {radiant}");
    let old = row.replacen(radiant, &radiant.replacen("+8/+8", "+9/+9", 1), 1);
    assert_ne!(old, row);
    let problems = section_eight_radiant_number_mismatches(&format!("{TABLE_HEADER}\n| --- |\n{old}"), &[]);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].starts_with("felinorsvshumans-100-2: "), "{problems:?}");
}

#[test]
fn r7369000_every_paraphrased_radiant_row_still_needs_its_entry() {
    let problems = section_eight_radiant_number_mismatches(CATALOG_NOTE, &[]);
    let mut unneeded = Vec::new();
    for (id, reason) in PARAPHRASED_RADIANT {
        if !problems.iter().any(|problem| problem.starts_with(&format!("{id}: "))) {
            unneeded.push(format!(
                "{id} is in PARAPHRASED_RADIANT ({reason}) but its row prints its card's numbers"
            ));
        }
    }
    assert!(unneeded.is_empty(), "R7369000: every listed row still differs:\n{}", unneeded.join("\n"));
}

#[test]
fn r6216000_every_paraphrased_row_still_needs_its_entry() {
    let problems = section_eight_number_mismatches(CATALOG_NOTE, &[]);
    let mut unneeded = Vec::new();
    for (id, reason) in PARAPHRASED {
        if !problems.iter().any(|problem| problem.starts_with(&format!("{id}: "))) {
            unneeded.push(format!("{id} is in PARAPHRASED ({reason}) but its row prints its card's numbers"));
        }
    }
    assert!(unneeded.is_empty(), "R6216000: every listed row still differs:\n{}", unneeded.join("\n"));
}
