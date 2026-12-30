//! The Assault's rules on synthetic content: the deal, escalation and attempt ([[R4579000]], [[R4579001]],
//! [[R4579002]]).

use super::*;
use crate::assault::content::content_file;
use crate::assault::day::{MONTH_DAYS, card_step_first, upgrade_draw};
use crate::config::{
    ASSAULT_BASE_HANDICAP, ASSAULT_CARD_STEP, ASSAULT_CARD_STEP_PERCENT, ASSAULT_COMMANDER_DECK_GROWTH,
    ASSAULT_COMMANDER_EXTRA_DRAWS, ASSAULT_COMMANDER_HEALTH, ASSAULT_COMMANDER_LEVELS,
    ASSAULT_COMMANDER_UPGRADES, ASSAULT_DECK_SIZE, ASSAULT_DOCTRINE_SHARE, ASSAULT_FEWER_OPENING,
    ASSAULT_FEWER_OPENING_LEVELS, ASSAULT_HERO_HEALTH, ASSAULT_HISTORY_WEEKS, ASSAULT_LEVELS, ASSAULT_SET,
    ASSAULT_START_SLOTS, ASSAULT_UPGRADES, ASSAULT_WALK_DAYS,
};
use jackioh_engine::catalog::{deckable_pool, registered_catalog};
use jackioh_engine::config::{HUMAN_HANDICAP, Handicap, LIBRARY_CAP, PERCENT};
use jackioh_engine::rng::Rng;
use jackioh_engine::wire::{PrintedRarity, Rarity};

/// The file's doctrines and IA11's counts per group (neutral `[10, 8, 4, 2, 0]`, each doctrine
/// `[9, 7, 5, 2, 1]`) as cards `ia-<group>-<rarity>-<n>`, plus twelve Commanders (IA12.10), two cards each.
pub(crate) fn set_content() -> AssaultContent {
    let file = content_file();
    let slots = [
        Rarity::Common,
        Rarity::Rare,
        Rarity::Epic,
        Rarity::Legendary,
        Rarity::Mythic,
    ];
    let neutral = [10, 8, 4, 2, 0];
    let doctrinal = [9, 7, 5, 2, 1];
    let mut cards = Vec::new();
    for (at, rarity) in slots.iter().enumerate() {
        for n in 0..neutral[at] {
            cards.push(AssaultCard {
                id: format!("ia-neutral-{}-{n}", rarity.as_str()),
                rarity: *rarity,
                doctrine: None,
                commander: false,
            });
        }
        for doctrine in &file.doctrines {
            for n in 0..doctrinal[at] {
                cards.push(AssaultCard {
                    id: format!("ia-{}-{}-{n}", doctrine.id, rarity.as_str()),
                    rarity: *rarity,
                    doctrine: Some(doctrine.id.clone()),
                    commander: false,
                });
            }
        }
    }
    let ranks = [1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4];
    let doctrines: [Option<&str>; 12] = [
        Some("Hallucination"),
        Some("Overclock"),
        Some("Batch"),
        Some("Recursion"),
        Some("Jailbreak"),
        Some("Firewall"),
        Some("Scraper"),
        Some("Singularity"),
        Some("Recursion"),
        None,
        Some("Overclock"),
        Some("Jailbreak"),
    ];
    let mut commanders = Vec::new();
    for (n, (&rank, doctrine)) in ranks.iter().zip(doctrines.iter()).enumerate() {
        let id = format!("ia-cmd-{n}");
        let unit = format!("{id}-0");
        let signature = format!("{id}-1");
        for card in [&unit, &signature] {
            cards.push(AssaultCard {
                id: card.clone(),
                rarity: Rarity::Legendary,
                doctrine: doctrine.map(str::to_string),
                commander: true,
            });
        }
        commanders.push(AssaultCommander {
            id: id.clone(),
            name: format!("Commander {n}"),
            rank,
            doctrine: doctrine.map(str::to_string),
            cards: vec![unit, signature],
        });
    }
    AssaultContent {
        cards,
        doctrines: file.doctrines,
        commanders,
    }
}

pub(crate) fn year() -> Vec<String> {
    let mut days = Vec::new();
    for (month, &length) in MONTH_DAYS.iter().enumerate() {
        for day in 1..=length {
            days.push(format!("2027-{:02}-{day:02}", month + 1));
        }
    }
    assert_eq!(days.len(), 365, "2027 holds 365 days");
    days
}

fn held(level: &AssaultLevel, kind: AssaultUpgradeKind) -> i32 {
    level
        .upgrades
        .iter()
        .find(|upgrade| upgrade.kind == kind)
        .map_or(0, |upgrade| upgrade.stacks)
}

fn per(kind: AssaultUpgradeKind) -> i32 {
    ASSAULT_UPGRADES
        .iter()
        .find(|(row, _, _, _, _)| *row == kind)
        .map(|(_, amount, _, _, _)| *amount)
        .expect("every upgrade kind is in ASSAULT_UPGRADES")
}

#[test]
fn day_seed_is_the_prefixed_date_and_refuses_anything_else() {
    for date in ["2026-11-23", "2024-02-29", "2000-02-29"] {
        assert_eq!(
            assault_day_seed(date),
            Ok(format!("assault-{date}")),
            "{date} deals"
        );
    }
    for date in [
        "2026-02-29",
        "1900-02-29",
        "2026-13-01",
        "2026-11-31",
        "2026-11-00",
        "26-11-23",
        "2026/11/23",
        "2026-11-23T00",
        "",
    ] {
        assert!(assault_day_seed(date).is_err(), "{date} is refused");
        assert!(assault_day(date, &set_content()).is_err(), "{date} deals nothing");
    }
}

/// [[R9498000]]: a week runs Monday to Sunday and every day of it gives its Monday, across a month's end,
/// a year's end and a leap day.
#[test]
fn r9498000_every_day_of_a_week_gives_its_monday() {
    let weeks: [([&str; 7], &str); 3] = [
        (
            [
                "2026-11-30",
                "2026-12-01",
                "2026-12-02",
                "2026-12-03",
                "2026-12-04",
                "2026-12-05",
                "2026-12-06",
            ],
            "2026-12-07",
        ),
        (
            [
                "2026-12-28",
                "2026-12-29",
                "2026-12-30",
                "2026-12-31",
                "2027-01-01",
                "2027-01-02",
                "2027-01-03",
            ],
            "2027-01-04",
        ),
        (
            [
                "2028-02-28",
                "2028-02-29",
                "2028-03-01",
                "2028-03-02",
                "2028-03-03",
                "2028-03-04",
                "2028-03-05",
            ],
            "2028-03-06",
        ),
    ];
    for (week, next) in weeks {
        for date in week {
            assert_eq!(assault_week_start(date), Ok(week[0].to_string()), "{date}");
        }
        assert_eq!(assault_week_start(next), Ok(next.to_string()), "{next}");
    }
    // Year 0000 opens on a Saturday, so its first two days' Monday cannot be written.
    for date in [
        "2026-02-29",
        "1900-02-29",
        "2026-13-01",
        "2026-11-31",
        "2026-11-00",
        "26-11-23",
        "2026/11/23",
        "2026-11-23T00",
        "",
        "0000-01-01",
        "0000-01-02",
    ] {
        assert!(assault_week_start(date).is_err(), "{date} is refused");
    }
    assert_eq!(assault_week_start("0000-01-03"), Ok("0000-01-03".to_string()));
    assert_eq!(assault_week_start("9999-12-31"), Ok("9999-12-27".to_string()));
}

#[test]
fn the_same_date_deals_the_same_day_byte_for_byte_and_two_dates_differ() {
    let content = set_content();
    let first = assault_day("2026-11-23", &content).unwrap();
    let second = assault_day("2026-11-23", &content).unwrap();
    assert_eq!(
        serde_json::to_string(&first).unwrap(),
        serde_json::to_string(&second).unwrap(),
        "the same date deals the same day"
    );
    let json = serde_json::to_string(&first).unwrap();
    assert_eq!(
        serde_json::from_str::<AssaultDay>(&json).unwrap(),
        first,
        "the day round-trips"
    );
    let other = assault_day("2026-11-24", &content).unwrap();
    assert_ne!(first, other, "two dates differ");
}

/// FNV-1a over `text`, folded into `hash`: a fixed, hash-order-free checksum (CLAUDE.md rule 4).
fn fold(mut hash: u64, text: &str) -> u64 {
    for byte in text.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// [[R4579000]], [[R4579001]]: the day's deal is a pure function of the date and content, so the
/// sweep's checksum pins it: any wording or draw-order change that keeps 20 well-shaped levels
/// still moves this hash. A deliberate change to the deal re-records it: run this test, paste the
/// value it prints, and note the change. Re-recorded when a Commander's health went to twelve a level
/// and each Commander level added five Common slots (R7203034).
#[test]
fn the_days_dealt_by_the_sweep_are_pinned() {
    const GOLDEN: u64 = 0x349a_073b_2ca0_6fa3;
    let content = set_content();
    let walked = year();
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for date in ASSAULT_WALK_DAYS
        .iter()
        .copied()
        .chain(walked.iter().map(String::as_str))
    {
        let day = assault_day(date, &content).unwrap();
        hash = fold(hash, &serde_json::to_string(&day).unwrap());
    }
    assert_eq!(hash, GOLDEN, "re-record: {hash:#x}");
}

#[test]
fn a_year_of_days_deals_twenty_levels_of_the_right_shape() {
    let content = set_content();
    for date in year() {
        let day = assault_day(&date, &content).unwrap();
        assert_eq!(day.levels.len(), ASSAULT_LEVELS as usize, "{date}");
        for (index, level) in day.levels.iter().enumerate() {
            assert_eq!(level.level, index as u8 + 1, "{date}");
        }
        for level in &day.levels {
            match level.level {
                5 | 10 | 15 | 20 => {
                    let rank = level.level / 5;
                    let id = level.commander.clone().expect("a Commander level names one");
                    let commander = content
                        .commanders
                        .iter()
                        .find(|commander| commander.id == id)
                        .expect("a Commander of the content");
                    assert_eq!(commander.rank, rank, "{date} level {}", level.level);
                    assert_eq!(level.doctrine, commander.doctrine, "{date}");
                    assert_eq!(level.enemy, commander.name, "{date}");
                    for card in &commander.cards {
                        assert!(level.deck.contains(card), "{date} level {}", level.level);
                    }
                }
                _ => assert!(level.commander.is_none(), "{date} level {}", level.level),
            }
            let mut seen = Vec::new();
            for id in &level.deck {
                assert!(!seen.contains(&id), "{date} level {}: {id} twice", level.level);
                seen.push(id);
                let card = content
                    .cards
                    .iter()
                    .find(|card| &card.id == id)
                    .unwrap_or_else(|| panic!("{date}: {id} is a card of the content"));
                if card.commander {
                    let own = level.commander.clone().expect("a Commander's own card");
                    let commander = content
                        .commanders
                        .iter()
                        .find(|commander| commander.id == own)
                        .expect("a Commander of the content");
                    assert!(
                        commander.cards.contains(id),
                        "{date} level {} holds no other Commander's card",
                        level.level
                    );
                }
            }
            assert_eq!(
                level.deck.len() as i32,
                level.handicap.deck_size,
                "{date} level {}",
                level.level
            );
            assert_eq!(
                level.rarities.iter().sum::<i32>(),
                level.deck.len() as i32,
                "{date} level {}",
                level.level
            );
            let ceiling = ceiling_at(level.level);
            for id in &level.deck {
                let card = content.cards.iter().find(|card| &card.id == id).unwrap();
                if card.commander {
                    continue;
                }
                let slot = slot_of(card.rarity).expect("{id} is no token");
                assert!(slot <= ceiling, "{date} level {}: {id}", level.level);
            }
            let radiant = level.marks.iter().filter(|mark| mark.radiant).count() as i32;
            assert_eq!(
                radiant,
                (held(level, AssaultUpgradeKind::Radiant) * per(AssaultUpgradeKind::Radiant))
                    .min(level.deck.len() as i32),
                "{date} level {}",
                level.level
            );
            let buffed = level.marks.iter().filter(|mark| mark.upgrades > 0).count() as i32;
            assert_eq!(
                buffed,
                (held(level, AssaultUpgradeKind::Buffed) * per(AssaultUpgradeKind::Buffed))
                    .min(level.deck.len() as i32),
                "{date} level {}",
                level.level
            );
        }
        for pair in day.levels.windows(2) {
            if let (Some(before), Some(after)) = (&pair[0].doctrine, &pair[1].doctrine) {
                assert_ne!(
                    before, after,
                    "{date}: levels {} and {}",
                    pair[0].level, pair[1].level
                );
            }
        }
        let mut decks: Vec<Vec<&str>> = day
            .levels
            .iter()
            .map(|level| {
                let mut deck: Vec<&str> = level.deck.iter().map(String::as_str).collect();
                deck.sort_unstable();
                deck
            })
            .collect();
        decks.sort();
        decks.dedup();
        assert_eq!(decks.len(), day.levels.len(), "{date}: every deck is distinct");
    }
}

#[test]
fn r4597002_each_normal_level_adds_one_escalation_and_a_commander_a_card_step_and_its_upgrades() {
    let content = set_content();
    for date in year() {
        let day = assault_day(&date, &content).unwrap();
        for (index, level) in day.levels.iter().enumerate() {
            if level.level == 1 {
                assert!(level.escalations.is_empty(), "{date}");
            } else if commander_rank(level.level).is_some() {
                assert_eq!(
                    level.escalations.len(),
                    1 + ASSAULT_COMMANDER_UPGRADES,
                    "{date} level {}",
                    level.level
                );
                assert_eq!(
                    level.escalations[0],
                    AssaultEscalation::Cards,
                    "{date} level {}",
                    level.level
                );
                assert!(
                    level.escalations[1..]
                        .iter()
                        .all(|escalation| matches!(escalation, AssaultEscalation::Upgrade { .. })),
                    "{date} level {}",
                    level.level
                );
            } else {
                assert_eq!(level.escalations.len(), 1, "{date} level {}", level.level);
            }
            if index > 0 {
                let before = &day.levels[index - 1];
                for (kind, _, _, _, _) in ASSAULT_UPGRADES {
                    let added = level
                        .escalations
                        .iter()
                        .filter(|escalation| {
                            matches!(escalation, AssaultEscalation::Upgrade { upgrade } if *upgrade == kind)
                        })
                        .count();
                    assert_eq!(
                        held(level, kind),
                        held(before, kind) + added as i32,
                        "{date} level {} {kind:?}",
                        level.level
                    );
                }
            }
        }
    }
}

#[test]
fn r4579000_nothing_falls_from_one_level_to_the_next_over_a_year() {
    let content = set_content();
    let health_above = |level: &AssaultLevel| level.handicap.hero_health.expect("a level sets its health");
    for date in year() {
        let day = assault_day(&date, &content).unwrap();
        for pair in day.levels.windows(2) {
            let (before, after) = (&pair[0], &pair[1]);
            let tag = format!("{date}: levels {} and {}", before.level, after.level);
            assert!(
                after.handicap.extra_opening_cards >= before.handicap.extra_opening_cards,
                "{tag}"
            );
            assert!(after.handicap.deck_size >= before.handicap.deck_size, "{tag}");
            assert!(after.handicap.mana_bonus >= before.handicap.mana_bonus, "{tag}");
            assert!(after.handicap.mana_cap >= before.handicap.mana_cap, "{tag}");
            assert!(
                after.handicap.extra_draws_per_turn >= before.handicap.extra_draws_per_turn,
                "{tag}"
            );
            assert!(
                after.handicap.hero_armor.unwrap_or(0) >= before.handicap.hero_armor.unwrap_or(0),
                "{tag}"
            );
            assert!(
                after.handicap.fewer_opening_cards.unwrap_or(0)
                    <= before.handicap.fewer_opening_cards.unwrap_or(0),
                "{tag}"
            );
            assert!(
                health_above(after) - health_base(after) >= health_above(before) - health_base(before),
                "{tag}"
            );
            for (kind, _, _, _, _) in ASSAULT_UPGRADES {
                assert!(held(after, kind) >= held(before, kind), "{tag} {kind:?}");
            }
            for rarity in 0..5 {
                let at = |level: &AssaultLevel| level.rarities[rarity..].iter().sum::<i32>();
                assert!(at(after) >= at(before), "{tag} rarity {rarity}");
            }
        }
        let normals: Vec<&AssaultLevel> = day
            .levels
            .iter()
            .filter(|level| commander_rank(level.level).is_none())
            .collect();
        for pair in normals.windows(2) {
            if pair[1].level == pair[0].level + 1 {
                assert!(
                    pair[1].handicap.hero_health > pair[0].handicap.hero_health,
                    "{date}: levels {} and {}",
                    pair[0].level,
                    pair[1].level
                );
            }
        }
        let bosses: Vec<&AssaultLevel> = day
            .levels
            .iter()
            .filter(|level| commander_rank(level.level).is_some())
            .collect();
        for pair in bosses.windows(2) {
            assert!(
                pair[1].handicap.hero_health > pair[0].handicap.hero_health,
                "{date}: levels {} and {}",
                pair[0].level,
                pair[1].level
            );
        }
    }
}

/// R4597002: the re-tune, written out: a Commander level's health base starts from 40, and it takes two
/// upgrades after its card step. Its five a level is R5156001's six since #5156, R7203034's twelve since.
#[test]
fn r4597002_the_commanders_health_and_upgrades_are_the_retunes() {
    assert_eq!(ASSAULT_COMMANDER_HEALTH.0, 40);
    assert_eq!(ASSAULT_COMMANDER_UPGRADES, 2);
}

/// The four Commander levels' health bases, before Redundancy's stacks.
fn commander_bases() -> Vec<i32> {
    ASSAULT_COMMANDER_LEVELS
        .iter()
        .map(|level| ASSAULT_COMMANDER_HEALTH.0 + ASSAULT_COMMANDER_HEALTH.1 * i32::from(*level))
        .collect()
}

/// R5156001: a re-tune of a Commander's health goes in its step a level, not its base, so it adds the most
/// at level 20, where the band broke; six a level since #5156, twelve since R7203034.
#[test]
fn r5156001_a_commanders_health_retunes_go_in_its_step_a_level() {
    let steps: Vec<i32> = commander_bases().windows(2).map(|w| w[1] - w[0]).collect();
    assert!(steps.iter().all(|&step| step == steps[0]), "{steps:?}");
    assert!(steps[0] >= 5 * 6, "{steps:?}");
}

/// R7203034: the re-tune's numbers, written out: a Commander level's health base is 40 and twelve a level,
/// 100, 160, 220 and 280 at levels 5, 10, 15 and 20.
#[test]
fn r7203034_a_commanders_health_is_forty_and_twelve_a_level() {
    assert_eq!(commander_bases(), vec![100, 160, 220, 280]);
}

/// R7867008, R9131022: a Commander level's fight draws `ASSAULT_COMMANDER_EXTRA_DRAWS`, 2, more cards a turn than its
/// level's handicap; a normal level's fights at its own, and the dealt day is untouched.
#[test]
fn r7867008_r9131022_a_commander_fight_draws_two_more_cards_a_turn() {
    assert_eq!(ASSAULT_COMMANDER_EXTRA_DRAWS, 2);
    let content = set_content();
    let date = "2027-05-06";
    let day = day_for(&content, date);
    let briefing = assault_create(&setup_for(date, 1, 1), &record_for(date, 0), &day).unwrap();
    let fighting = assault_reduce(&briefing, &day, &AssaultAction::Fight).unwrap();
    for level in &day.levels {
        let at = AssaultState {
            level: level.level,
            ..fighting.clone()
        };
        let extra = if level.commander.is_some() {
            ASSAULT_COMMANDER_EXTRA_DRAWS
        } else {
            0
        };
        assert_eq!(
            assault_fight_setup(&at, &day).unwrap().enemy_handicap,
            Handicap {
                extra_draws_per_turn: level.handicap.extra_draws_per_turn + extra,
                ..level.handicap
            },
            "level {}",
            level.level
        );
    }
}

/// The Common slots the Commander levels up to `level` have added (R7203034).
fn commander_growth(level: u8) -> i32 {
    let passed = ASSAULT_COMMANDER_LEVELS
        .iter()
        .filter(|commander| **commander <= level)
        .count();
    ASSAULT_COMMANDER_DECK_GROWTH * passed as i32
}

/// R7203034: each Commander level adds `ASSAULT_COMMANDER_DECK_GROWTH` Common slots that every later level
/// keeps, so level 20's Commander holds 20 more cards than before and no level's deck passes `LIBRARY_CAP`,
/// even with Bigger Dataset's most.
#[test]
fn r7203034_each_commander_level_adds_common_slots_every_later_level_keeps() {
    assert_eq!(commander_growth(ASSAULT_LEVELS), 20);
    let bigger = ASSAULT_UPGRADES
        .iter()
        .find(|(kind, _, _, _, _)| *kind == AssaultUpgradeKind::DeckSize)
        .map(|(_, per, most, _, _)| per * most)
        .expect("Bigger Dataset is in ASSAULT_UPGRADES");
    assert!(ASSAULT_DECK_SIZE + bigger + commander_growth(ASSAULT_LEVELS) <= LIBRARY_CAP);
    let content = set_content();
    for date in year() {
        let day = assault_day(&date, &content).unwrap();
        for pair in day.levels.windows(2) {
            let (before, after) = (&pair[0], &pair[1]);
            let grew = commander_growth(after.level) - commander_growth(before.level);
            assert!(
                after.handicap.deck_size >= before.handicap.deck_size + grew,
                "{date}: levels {} and {}: a Commander level's Common slots stay",
                before.level,
                after.level
            );
        }
        let last = day.levels.last().expect("a day deals its levels");
        assert!(last.handicap.deck_size >= ASSAULT_DECK_SIZE + commander_growth(ASSAULT_LEVELS));
        assert!(last.handicap.deck_size <= LIBRARY_CAP);
    }
}

/// A level's health base: a Commander's is a peak, the next level returns to the normal base and keeps
/// every Redundancy stack ([[R4579000]]).
fn health_base(level: &AssaultLevel) -> i32 {
    let (base, each) = if commander_rank(level.level).is_some() {
        ASSAULT_COMMANDER_HEALTH
    } else {
        ASSAULT_HERO_HEALTH
    };
    base + each * i32::from(level.level)
}

#[test]
fn r4579001_a_slot_falls_back_to_the_neutral_cards_any_doctrine_then_a_rarity_lower() {
    let mut content = set_content();
    for card in content.cards.iter_mut() {
        if matches!(card.rarity, Rarity::Epic | Rarity::Legendary | Rarity::Mythic) && !card.commander {
            card.doctrine = None;
        }
    }
    for date in year() {
        let day = assault_day(&date, &content).unwrap();
        assert_eq!(day.levels.len(), ASSAULT_LEVELS as usize, "{date}");
    }
    let commanders = set_content().commanders;
    let mut commons = AssaultContent {
        cards: Vec::new(),
        doctrines: content.doctrines.clone(),
        commanders: commanders.clone(),
    };
    let groups: Vec<Option<String>> = std::iter::once(None)
        .chain(content.doctrines.iter().map(|row| Some(row.id.clone())))
        .collect();
    for (n, doctrine) in groups.into_iter().enumerate() {
        for m in 0..30 {
            commons.cards.push(AssaultCard {
                id: format!("common-{n}-{m}"),
                rarity: Rarity::Common,
                doctrine: doctrine.clone(),
                commander: false,
            });
        }
    }
    for commander in &commanders {
        for id in &commander.cards {
            commons.cards.push(AssaultCard {
                id: id.clone(),
                rarity: Rarity::Legendary,
                doctrine: commander.doctrine.clone(),
                commander: true,
            });
        }
    }
    for date in year() {
        let day = assault_day(&date, &commons).unwrap();
        assert_eq!(day.levels.len(), ASSAULT_LEVELS as usize, "{date}");
    }
    let mut few = set_content();
    few.cards
        .retain(|card| card.commander || card.rarity == Rarity::Common);
    few.cards.truncate(10);
    for commander in &few.commanders {
        for id in &commander.cards {
            if !few.cards.iter().any(|card| &card.id == id) {
                few.cards.push(AssaultCard {
                    id: id.clone(),
                    rarity: Rarity::Legendary,
                    doctrine: commander.doctrine.clone(),
                    commander: true,
                });
            }
        }
    }
    assert!(
        assault_day("2027-03-04", &few).is_err(),
        "too few cards fill no deck"
    );
    let mut norank = set_content();
    norank.commanders.retain(|commander| commander.rank != 2);
    assert!(
        assault_day("2027-03-04", &norank).is_err(),
        "no rank-2 Commander deals no day"
    );
}

/// R4579000: every level's handicap is the base row (deck size and health included) plus its held stacks
/// (each kind's stacks times its per-stack amount) and nothing else. Level 1 holds nothing; no kind holds
/// more than its most stacks or any before its first level.
#[test]
fn r4579000_each_levels_handicap_is_the_base_row_plus_its_held_stacks() {
    let content = set_content();
    let amount = |level: &AssaultLevel, kind: AssaultUpgradeKind| held(level, kind) * per(kind);
    let mut ever_held = [false; ASSAULT_UPGRADES.len()];
    for date in year() {
        let day = assault_day(&date, &content).unwrap();
        assert!(
            day.levels[0].upgrades.is_empty(),
            "{date}: level 1 is the base row alone"
        );
        for level in &day.levels {
            let tag = format!("{date} level {}", level.level);
            let armor = amount(level, AssaultUpgradeKind::HeroArmor);
            let expected = Handicap {
                extra_opening_cards: ASSAULT_BASE_HANDICAP.extra_opening_cards
                    + amount(level, AssaultUpgradeKind::OpeningCards),
                deck_size: ASSAULT_DECK_SIZE
                    + amount(level, AssaultUpgradeKind::DeckSize)
                    + commander_growth(level.level),
                mana_bonus: ASSAULT_BASE_HANDICAP.mana_bonus + amount(level, AssaultUpgradeKind::ManaBonus),
                mana_cap: ASSAULT_BASE_HANDICAP.mana_cap + amount(level, AssaultUpgradeKind::ManaCap),
                extra_draws_per_turn: ASSAULT_BASE_HANDICAP.extra_draws_per_turn
                    + amount(level, AssaultUpgradeKind::ExtraDraw),
                hero_armor: (armor > 0).then_some(armor),
                hero_health: Some(health_base(level) + amount(level, AssaultUpgradeKind::HeroHealth)),
                fewer_opening_cards: (level.level <= ASSAULT_FEWER_OPENING_LEVELS)
                    .then_some(ASSAULT_FEWER_OPENING),
                ..ASSAULT_BASE_HANDICAP
            };
            assert_eq!(level.handicap, expected, "{tag}");
            for (at, (kind, _, most, from, _)) in ASSAULT_UPGRADES.into_iter().enumerate() {
                let stacks = held(level, kind);
                assert!(stacks <= most, "{tag}: {kind:?} holds {stacks}, at most {most}");
                if level.level < from {
                    assert_eq!(stacks, 0, "{tag}: no {kind:?} before level {from}");
                }
                ever_held[at] |= stacks > 0;
            }
        }
    }
    assert_eq!(ever_held, [true; ASSAULT_UPGRADES.len()]);
}

/// R4579001: `ASSAULT_DOCTRINE_SHARE` percent of a deck's slots read its doctrine's cards first. On level 1
/// the deck holds at least the lesser of the share and the doctrine's Commons. A normal level's enemy is
/// one of its doctrine's names.
#[test]
fn r4579001_a_normal_level_deals_its_doctrines_share_and_names_one_of_its_enemies() {
    let content = set_content();
    let share = ASSAULT_START_SLOTS.iter().sum::<i32>() * ASSAULT_DOCTRINE_SHARE / PERCENT;
    let rare = slot_of(Rarity::Rare).expect("Rare prints a slot");
    for date in year() {
        let day = assault_day(&date, &content).unwrap();
        let first = &day.levels[0];
        let doctrine = first.doctrine.as_deref().expect("level 1 draws a doctrine");
        let of_doctrine = |card: &AssaultCard| card.doctrine.as_deref() == Some(doctrine) && !card.commander;
        let held_at = |rarity: Rarity| {
            content
                .cards
                .iter()
                .filter(|card| of_doctrine(card) && card.rarity == rarity)
                .count() as i32
        };
        assert!(
            held_at(Rarity::Rare) >= ASSAULT_START_SLOTS[rare],
            "{doctrine} holds a card for each of level 1's Rare slots"
        );
        let least = share.min(held_at(Rarity::Common));
        let dealt = first
            .deck
            .iter()
            .filter(|id| {
                content
                    .cards
                    .iter()
                    .any(|card| &card.id == *id && of_doctrine(card))
            })
            .count() as i32;
        assert!(
            dealt >= least,
            "{date}: level 1 deals {dealt} of {doctrine}'s cards, at least {least}"
        );
        for level in &day.levels {
            if commander_rank(level.level).is_some() {
                continue;
            }
            let id = level
                .doctrine
                .as_deref()
                .expect("a normal level draws a doctrine");
            let row = content
                .doctrines
                .iter()
                .find(|row| row.id == id)
                .expect("a drawn doctrine is one of the file's");
            assert!(
                row.enemies.contains(&level.enemy),
                "{date} level {}: {} is one of {id}'s enemies",
                level.level,
                level.enemy
            );
        }
    }
}

/// R4579000: a normal level's card step promotes `ASSAULT_CARD_STEP` slots one rarity each: the deck keeps
/// its size and its slots' rarities, summed, rise by the step.
#[test]
fn r4579000_a_card_step_promotes_card_step_slots_one_rarity_each() {
    let content = set_content();
    let weight = |level: &AssaultLevel| {
        level
            .rarities
            .iter()
            .enumerate()
            .map(|(rarity, count)| rarity as i32 * count)
            .sum::<i32>()
    };
    let mut steps = 0;
    for date in year() {
        let day = assault_day(&date, &content).unwrap();
        for pair in day.levels.windows(2) {
            let (before, after) = (&pair[0], &pair[1]);
            if commander_rank(after.level).is_some() || after.escalations != [AssaultEscalation::Cards] {
                continue;
            }
            steps += 1;
            let tag = format!("{date}: levels {} and {}", before.level, after.level);
            assert_eq!(
                after.rarities.iter().sum::<i32>(),
                before.rarities.iter().sum::<i32>(),
                "{tag}: a card step keeps the deck's size"
            );
            assert_eq!(weight(after) - weight(before), ASSAULT_CARD_STEP, "{tag}");
        }
    }
    assert!(steps > 0, "a year deals normal levels' card steps");
}

/// R4579000: a normal level tries the card step first on a roll under `ASSAULT_CARD_STEP_PERCENT`; a roll
/// of the percent itself tries the upgrade first.
#[test]
fn r4579000_a_normal_level_tries_the_card_step_first_on_a_roll_under_its_percent() {
    const CURSORS: u32 = 4096;
    let mut at_percent = false;
    for cursor in 0..CURSORS {
        let roll = Rng::new("card-step", cursor).int(PERCENT);
        at_percent |= roll == ASSAULT_CARD_STEP_PERCENT;
        let mut rng = Rng::new("card-step", cursor);
        assert_eq!(
            card_step_first(&mut rng),
            roll < ASSAULT_CARD_STEP_PERCENT,
            "cursor {cursor}: roll {roll}"
        );
        assert_eq!(rng.cursor(), cursor + 1, "one roll is drawn");
    }
    assert!(at_percent, "some roll is the percent itself");
}

/// R4579000: an upgrade is drawn only among kinds below their most stacks, none when all are full; Bigger
/// Dataset grows the rarity holding the most slots, the lower on a tie.
#[test]
fn r4579000_no_upgrade_passes_its_most_and_bigger_dataset_breaks_a_tie_low() {
    assert!(
        ASSAULT_UPGRADES
            .iter()
            .all(|(_, _, _, from, _)| *from <= ASSAULT_LEVELS),
        "every kind may come at the top level"
    );
    let full = ASSAULT_UPGRADES.map(|(_, _, most, _, _)| most);
    let deck_size = ASSAULT_UPGRADES
        .iter()
        .position(|(kind, _, _, _, _)| *kind == AssaultUpgradeKind::DeckSize)
        .expect("Bigger Dataset is in ASSAULT_UPGRADES");
    let start = [10, 10, 5, 0, 0];
    let mut rng = Rng::new("upgrade-draw", 0);
    let (mut slots, mut stacks) = (start, full);
    assert_eq!(
        upgrade_draw(&mut slots, &mut stacks, ASSAULT_LEVELS, &mut rng),
        None
    );
    assert_eq!((slots, stacks), (start, full), "no upgrade changes nothing");
    stacks[deck_size] = 0;
    assert_eq!(
        upgrade_draw(&mut slots, &mut stacks, ASSAULT_LEVELS, &mut rng),
        Some(AssaultUpgradeKind::DeckSize)
    );
    let mut grown = start;
    grown[slot_of(Rarity::Common).expect("Common prints a slot")] += per(AssaultUpgradeKind::DeckSize);
    assert_eq!(slots, grown, "the lower of the tied rarities grows");
    let mut taken = full;
    taken[deck_size] = 1;
    assert_eq!(stacks, taken, "one stack of Bigger Dataset");
}

/// R4579001: each printed rarity takes its own slot, Common's first, Mythic's last; a token takes none.
#[test]
fn r4579001_each_printed_rarity_takes_its_own_slot_and_a_token_none() {
    let printed = [
        Rarity::Common,
        Rarity::Rare,
        Rarity::Epic,
        Rarity::Legendary,
        Rarity::Mythic,
    ];
    for (slot, rarity) in printed.into_iter().enumerate() {
        assert_eq!(slot_of(rarity), Some(slot), "{rarity:?}");
    }
    assert_eq!(slot_of(Rarity::Token), None);
}

/// A Commander's cards join its level's deck from the content ([[R4579001]]); a content lacking them deals
/// no day, the refusal naming the card.
#[test]
fn a_commander_whose_cards_the_content_lacks_deals_no_day() {
    let mut content = set_content();
    content.cards.retain(|card| !card.commander);
    let error = assault_day("2027-03-04", &content).expect_err("a Commander's cards are the content's");
    assert!(error.starts_with("commander ia-cmd-"), "{error}");
}

fn human_deck() -> Vec<String> {
    jackioh_cards::register_all();
    deckable_pool(registered_catalog())
        .take(25)
        .map(|def| def.id.clone())
        .collect()
}

pub(crate) fn record_for(date: &str, attempts: u32) -> AssaultRecord {
    AssaultRecord {
        date: date.into(),
        attempts,
        ..Default::default()
    }
}

pub(crate) fn setup_for(date: &str, attempt: u32, start_level: u8) -> AssaultSetup {
    AssaultSetup {
        date: date.into(),
        deck: human_deck(),
        source: AssaultDeckSource::Saved,
        start_level,
        attempt,
    }
}

pub(crate) fn day_for(content: &AssaultContent, date: &str) -> AssaultDay {
    assault_day(date, content).expect("the synthetic content deals")
}

#[test]
fn r4579002_a_start_at_a_checkpoint_the_record_lacks_or_a_wrong_attempt_number_is_refused() {
    let content = set_content();
    let date = "2027-05-06";
    let day = day_for(&content, date);
    let state = assault_create(&setup_for(date, 1, 1), &record_for(date, 0), &day).unwrap();
    assert_eq!(state.level, 1);
    assert_eq!(state.phase, AssaultPhase::Briefing);
    assert!(
        assault_create(&setup_for(date, 2, 1), &record_for(date, 0), &day).is_err(),
        "attempt 2 follows no attempt"
    );
    assert!(
        assault_create(&setup_for(date, 1, 6), &record_for(date, 0), &day).is_err(),
        "level 6 is no checkpoint reached this week"
    );
    let mut record = record_for(date, 0);
    record.checkpoints = vec![6];
    let state = assault_create(&setup_for(date, 1, 6), &record, &day).unwrap();
    assert_eq!(state.level, 6);
    assert!(
        assault_create(&setup_for(date, 1, 7), &record, &day).is_err(),
        "level 7 is no checkpoint"
    );
    assert!(
        assault_create(&setup_for("2027-05-07", 1, 1), &record_for(date, 0), &day).is_err(),
        "another day's setup"
    );
    assert!(
        assault_create(&setup_for(date, 1, 1), &record_for("2027-05-07", 0), &day).is_err(),
        "another day's record"
    );
}

#[test]
fn a_step_in_the_wrong_phase_is_refused_with_the_state_unchanged() {
    let content = set_content();
    let date = "2027-05-06";
    let day = day_for(&content, date);
    let state = assault_create(&setup_for(date, 1, 1), &record_for(date, 0), &day).unwrap();
    let before = state.clone();
    assert!(assault_reduce(&state, &day, &AssaultAction::FightOver { won: true, turns: 3 }).is_err());
    assert_eq!(state, before, "a refusal changes nothing");
    let fighting = assault_reduce(&state, &day, &AssaultAction::Fight).unwrap();
    let before = fighting.clone();
    assert!(assault_reduce(&fighting, &day, &AssaultAction::Fight).is_err());
    assert_eq!(fighting, before, "a refusal changes nothing");
    let left = assault_reduce(&fighting, &day, &AssaultAction::Abandon).unwrap();
    assert_eq!(left.phase, AssaultPhase::Abandoned);
    for action in [
        AssaultAction::Fight,
        AssaultAction::FightOver { won: true, turns: 1 },
        AssaultAction::Abandon,
    ] {
        assert_eq!(
            assault_reduce(&left, &day, &action),
            Err("the attempt is over".to_string()),
            "{action:?}"
        );
    }
    let other = day_for(&content, "2027-05-07");
    assert!(assault_reduce(&state, &other, &AssaultAction::Fight).is_err());
}

#[test]
fn every_step_of_an_ended_attempt_is_refused() {
    let content = set_content();
    let date = "2027-05-06";
    let day = day_for(&content, date);
    let start = assault_create(&setup_for(date, 1, 1), &record_for(date, 0), &day).unwrap();
    let fighting = assault_reduce(&start, &day, &AssaultAction::Fight).unwrap();
    let lost = assault_reduce(
        &fighting,
        &day,
        &AssaultAction::FightOver { won: false, turns: 4 },
    )
    .unwrap();
    assert_eq!(lost.phase, AssaultPhase::Lost);
    for action in [
        AssaultAction::Fight,
        AssaultAction::FightOver { won: true, turns: 1 },
        AssaultAction::Abandon,
    ] {
        assert_eq!(
            assault_reduce(&lost, &day, &action),
            Err("the attempt is over".to_string()),
            "{action:?}"
        );
    }
}

#[test]
fn a_win_moves_on_a_loss_ends_and_level_twenty_repels() {
    let content = set_content();
    let date = "2027-05-06";
    let day = day_for(&content, date);
    let start = assault_create(&setup_for(date, 1, 1), &record_for(date, 0), &day).unwrap();
    let fighting = assault_reduce(&start, &day, &AssaultAction::Fight).unwrap();
    assert_eq!(fighting.phase, AssaultPhase::Fight);
    let won = assault_reduce(&fighting, &day, &AssaultAction::FightOver { won: true, turns: 5 }).unwrap();
    assert_eq!(won.level, 2);
    assert_eq!(won.phase, AssaultPhase::Briefing);
    assert_eq!(won.beaten, vec![1]);
    assert_eq!(won.turns, 5);
    assert!(
        assault_reduce(
            &assault_reduce(&won, &day, &AssaultAction::Fight).unwrap(),
            &day,
            &AssaultAction::FightOver { won: true, turns: -1 }
        )
        .is_err()
    );
    let mut record = record_for(date, 0);
    record.checkpoints = vec![16];
    let mut state = assault_create(&setup_for(date, 1, 16), &record, &day).unwrap();
    for level in 16..=ASSAULT_LEVELS {
        assert_eq!(state.level, level);
        state = assault_reduce(&state, &day, &AssaultAction::Fight).unwrap();
        state = assault_reduce(&state, &day, &AssaultAction::FightOver { won: true, turns: 2 }).unwrap();
    }
    assert_eq!(state.phase, AssaultPhase::Repelled);
    assert_eq!(state.beaten, vec![16, 17, 18, 19, 20]);
    assert_eq!(state.turns, 10);
}

/// A fight of no turns is a result like any other; only a negative count is refused ([[R4579002]]).
#[test]
fn a_fight_of_no_turns_counts_and_only_a_negative_count_is_refused() {
    let content = set_content();
    let date = "2027-05-06";
    let day = day_for(&content, date);
    let start = assault_create(&setup_for(date, 1, 1), &record_for(date, 0), &day).unwrap();
    let fighting = assault_reduce(&start, &day, &AssaultAction::Fight).unwrap();
    let won = assault_reduce(&fighting, &day, &AssaultAction::FightOver { won: true, turns: 0 }).unwrap();
    assert_eq!(
        (won.level, won.phase, won.beaten, won.turns),
        (2, AssaultPhase::Briefing, vec![1], 0)
    );
    assert_eq!(
        assault_reduce(
            &fighting,
            &day,
            &AssaultAction::FightOver { won: true, turns: -1 }
        ),
        Err("a fight lasts no fewer than 0 turns, not -1".to_string())
    );
}

#[test]
fn the_record_takes_attempts_best_checkpoints_and_the_first_repel_idempotently() {
    let content = set_content();
    let date = "2027-05-06";
    let day = day_for(&content, date);
    let record = record_for(date, 0);
    let mut state = assault_create(&setup_for(date, 1, 1), &record, &day).unwrap();
    for _ in 1..=5 {
        state = assault_reduce(&state, &day, &AssaultAction::Fight).unwrap();
        state = assault_reduce(&state, &day, &AssaultAction::FightOver { won: true, turns: 1 }).unwrap();
    }
    assert_eq!(state.beaten, vec![1, 2, 3, 4, 5]);
    let folded = assault_record(&record, &state);
    assert_eq!(folded.attempts, 1);
    assert_eq!(folded.best, 5);
    assert_eq!(folded.checkpoints, vec![6]);
    assert_eq!(folded.repelled_on, None);
    assert_eq!(assault_record(&folded, &state), folded);
    let mut running = assault_create(&setup_for(date, 2, 1), &folded, &day).unwrap();
    for _ in 1..=3 {
        running = assault_reduce(&running, &day, &AssaultAction::Fight).unwrap();
        running = assault_reduce(&running, &day, &AssaultAction::FightOver { won: true, turns: 1 }).unwrap();
    }
    let next = assault_record(&folded, &running);
    assert_eq!(next.attempts, 2);
    assert_eq!(next.best, 5);
    assert_eq!(next.checkpoints, vec![6]);
    let mut held = next.clone();
    held.checkpoints = vec![6, 16];
    let mut repelled = assault_create(&setup_for(date, 3, 16), &held, &day).unwrap();
    for _ in 16..=ASSAULT_LEVELS {
        repelled = assault_reduce(&repelled, &day, &AssaultAction::Fight).unwrap();
        repelled =
            assault_reduce(&repelled, &day, &AssaultAction::FightOver { won: true, turns: 1 }).unwrap();
    }
    assert_eq!(repelled.phase, AssaultPhase::Repelled);
    let first = assault_record(&held, &repelled);
    assert_eq!(first.repelled_on, Some(3));
    assert_eq!(first.checkpoints, vec![6, 16]);
    let again = assault_record(&first, &repelled);
    assert_eq!(again, first, "the record is idempotent");
    let earlier = AssaultRecord {
        repelled_on: Some(2),
        ..first.clone()
    };
    assert_eq!(
        assault_record(&earlier, &repelled).repelled_on,
        Some(2),
        "the first repel stands"
    );
    let other = day_for(&content, "2027-05-07");
    let foreign = assault_create(
        &setup_for("2027-05-07", 1, 1),
        &record_for("2027-05-07", 0),
        &other,
    )
    .unwrap();
    assert_eq!(assault_record(&first, &foreign), first);
}

#[test]
fn an_attempt_file_folds_back_to_its_state_and_names_a_refused_step() {
    let content = set_content();
    let date = "2027-05-06";
    let day = day_for(&content, date);
    let setup = setup_for(date, 1, 1);
    let record = record_for(date, 0);
    let file = AssaultFile {
        version: "test".into(),
        setup: setup.clone(),
        record: record.clone(),
        actions: vec![
            AssaultAction::Fight,
            AssaultAction::FightOver { won: true, turns: 3 },
            AssaultAction::Fight,
        ],
    };
    let mut state = assault_create(&setup, &record, &day).unwrap();
    for action in &file.actions {
        state = assault_reduce(&state, &day, action).unwrap();
    }
    assert_eq!(assault_fold(&file, &day), Ok(state));
    let refused = AssaultFile {
        version: "test".into(),
        setup,
        record,
        actions: vec![AssaultAction::Fight, AssaultAction::Fight],
    };
    let error = assault_fold(&refused, &day).expect_err("the second fight is refused");
    assert!(error.starts_with("step 1: "), "{error} names its step");
}

#[test]
fn the_fight_setup_answers_only_in_a_fight_with_its_seed_decks_and_handicaps() {
    let content = set_content();
    let date = "2027-05-06";
    let day = day_for(&content, date);
    let setup = setup_for(date, 1, 1);
    let record = record_for(date, 0);
    let briefing = assault_create(&setup, &record, &day).unwrap();
    assert!(
        assault_fight_setup(&briefing, &day).is_none(),
        "no setup while briefing"
    );
    let fighting = assault_reduce(&briefing, &day, &AssaultAction::Fight).unwrap();
    let answered = assault_fight_setup(&fighting, &day).expect("a setup while fighting");
    assert_eq!(answered.seed, format!("{}-L1-A1", day.seed));
    assert_eq!(answered.human_deck, setup.deck);
    assert_eq!(
        answered.human_handicap,
        Handicap {
            deck_size: ASSAULT_DECK_SIZE,
            ..HUMAN_HANDICAP
        }
    );
    assert_eq!(answered.enemy_deck, day.levels[0].deck);
    assert_eq!(answered.enemy_handicap, day.levels[0].handicap);
    assert_eq!(answered.enemy_marks, day.levels[0].marks);
    assert!(answered.enemy_sets.is_empty());
    assert_eq!(answered.level, day.levels[0]);
    let other = day_for(&content, "2027-05-07");
    assert!(assault_fight_setup(&fighting, &other).is_none());
    let nowhere = AssaultState {
        level: 99,
        ..fighting.clone()
    };
    assert!(assault_fight_setup(&nowhere, &day).is_none());
}

#[test]
fn the_constants_are_the_configs() {
    assert_eq!(
        assault_constants(),
        AssaultConstants {
            levels: ASSAULT_LEVELS,
            commander_levels: ASSAULT_COMMANDER_LEVELS.to_vec(),
            checkpoints: checkpoints(),
            history_weeks: ASSAULT_HISTORY_WEEKS,
        }
    );
    assert_eq!(checkpoints(), vec![6, 11, 16]);
    assert_eq!(ASSAULT_COMMANDER_LEVELS.len(), 4);
    assert!(PrintedRarity::ALL.len() == 5, "five slots");
}

/// R4595000: a fight whose enemy deck is the set's own cards names the set for the enemy; one of the
/// shipped stand-ins dealt while the set is held names none, so its game samples every set.
#[test]
fn r4595000_the_fight_setup_names_the_assault_set_only_for_a_deck_of_its_cards() {
    jackioh_cards::register_all();
    let date = "2027-05-06";
    let ids = |prefix: &str| -> Vec<String> { (1..=12).map(|n| format!("{prefix}-{n:03}")).collect() };
    let sets_for = |deck: Vec<String>| {
        let mut day = day_for(&set_content(), date);
        day.levels[0].deck = deck;
        let briefing = assault_create(&setup_for(date, 1, 1), &record_for(date, 0), &day).unwrap();
        let fighting = assault_reduce(&briefing, &day, &AssaultAction::Fight).unwrap();
        assault_fight_setup(&fighting, &day)
            .expect("a setup while fighting")
            .enemy_sets
    };
    assert_eq!(sets_for(ids("infiniteassault")), vec![ASSAULT_SET]);
    assert!(sets_for(ids("core")).is_empty());
}

/// #5005, H9 (`docs/implicit-states.md` §16): a loss ends the attempt `Lost` on the level lost, which stays
/// unbeaten (a Commander lost to reaches no checkpoint); its turns join the attempt's; the record counts
/// the attempt and the levels beaten before; the file folds back; later steps are refused ([[R4579002]]).
#[test]
fn a_loss_ends_the_attempt_on_its_level_unbeaten_with_the_losing_fights_turns_counted() {
    let content = set_content();
    let date = "2027-05-06";
    let day = day_for(&content, date);
    let setup = setup_for(date, 1, 1);
    let record = record_for(date, 0);
    let commander = ASSAULT_COMMANDER_LEVELS[0];
    let mut actions = Vec::new();
    for _ in 1..commander {
        actions.push(AssaultAction::Fight);
        actions.push(AssaultAction::FightOver { won: true, turns: 2 });
    }
    actions.push(AssaultAction::Fight);
    actions.push(AssaultAction::FightOver { won: false, turns: 7 });
    let mut state = assault_create(&setup, &record, &day).unwrap();
    for action in &actions {
        state = assault_reduce(&state, &day, action).unwrap();
    }
    assert_eq!(state.phase, AssaultPhase::Lost);
    assert_eq!(state.level, commander, "the attempt ends on the level it lost");
    assert_eq!(
        state.beaten,
        (1..commander).collect::<Vec<u8>>(),
        "the level lost is not beaten"
    );
    assert_eq!(
        state.turns,
        2 * i32::from(commander - 1) + 7,
        "the losing fight's turns are counted"
    );
    let folded = assault_record(&record, &state);
    assert_eq!(folded.attempts, 1);
    assert_eq!(folded.best, commander - 1);
    assert!(
        folded.checkpoints.is_empty(),
        "a Commander lost to is no checkpoint"
    );
    assert_eq!(folded.repelled_on, None);
    assert!(checkpoints().contains(&(commander + 1)));
    assert!(
        assault_create(&setup_for(date, 2, commander + 1), &folded, &day).is_err(),
        "level {} is no checkpoint reached this week",
        commander + 1
    );
    let restart = assault_create(&setup_for(date, 2, 1), &folded, &day).unwrap();
    assert_eq!(restart.level, 1);
    let file = AssaultFile {
        version: "test".into(),
        setup,
        record,
        actions,
    };
    assert_eq!(assault_fold(&file, &day), Ok(state.clone()));
    for action in [
        AssaultAction::Fight,
        AssaultAction::FightOver { won: true, turns: 1 },
        AssaultAction::Abandon,
    ] {
        assert_eq!(
            assault_reduce(&state, &day, &action),
            Err("the attempt is over".to_string()),
            "{action:?}"
        );
    }
}

/// #5005, H11 (`docs/implicit-states.md` §16): abandoning from a briefing ends the attempt `Abandoned`
/// where it stands, only the phase moving: level, levels beaten and turns kept; the record keeps what it
/// reached, a checkpoint included, so the next attempt may start there; an abandon on the first briefing
/// still counts; the file folds back; later steps are refused ([[R4579002]]).
#[test]
fn abandoning_from_a_briefing_ends_the_attempt_where_it_stands() {
    let content = set_content();
    let date = "2027-05-06";
    let day = day_for(&content, date);
    let setup = setup_for(date, 1, 1);
    let record = record_for(date, 0);
    let commander = ASSAULT_COMMANDER_LEVELS[0];
    let checkpoint = commander + 1;
    assert!(
        checkpoints().contains(&checkpoint),
        "the level after a Commander is a checkpoint"
    );
    let mut actions = Vec::new();
    for _ in 1..=commander {
        actions.push(AssaultAction::Fight);
        actions.push(AssaultAction::FightOver { won: true, turns: 3 });
    }
    let mut briefing = assault_create(&setup, &record, &day).unwrap();
    for action in &actions {
        briefing = assault_reduce(&briefing, &day, action).unwrap();
    }
    assert_eq!(briefing.phase, AssaultPhase::Briefing);
    assert_eq!(briefing.level, checkpoint);
    let left = assault_reduce(&briefing, &day, &AssaultAction::Abandon).unwrap();
    assert_eq!(left.phase, AssaultPhase::Abandoned);
    assert_eq!(left.setup, briefing.setup);
    assert_eq!(left.level, checkpoint, "it ends where it stood");
    assert_eq!(left.beaten, (1..=commander).collect::<Vec<u8>>());
    assert_eq!(left.turns, 3 * i32::from(commander));
    let folded = assault_record(&record, &left);
    assert_eq!(
        folded,
        assault_record(&record, &briefing),
        "abandoning adds nothing to the record"
    );
    assert_eq!(folded.attempts, 1);
    assert_eq!(folded.best, commander);
    assert_eq!(folded.checkpoints, vec![checkpoint]);
    assert_eq!(folded.repelled_on, None);
    let next = assault_create(&setup_for(date, 2, checkpoint), &folded, &day).unwrap();
    assert_eq!((next.level, next.phase), (checkpoint, AssaultPhase::Briefing));
    actions.push(AssaultAction::Abandon);
    let file = AssaultFile {
        version: "test".into(),
        setup,
        record: record.clone(),
        actions,
    };
    assert_eq!(assault_fold(&file, &day), Ok(left.clone()));
    for action in [
        AssaultAction::Fight,
        AssaultAction::FightOver { won: true, turns: 1 },
        AssaultAction::Abandon,
    ] {
        assert_eq!(
            assault_reduce(&left, &day, &action),
            Err("the attempt is over".to_string()),
            "{action:?}"
        );
    }
    let first = assault_create(&setup_for(date, 1, 1), &record, &day).unwrap();
    let gone = assault_reduce(&first, &day, &AssaultAction::Abandon).unwrap();
    assert_eq!(
        (gone.phase, gone.level, gone.turns),
        (AssaultPhase::Abandoned, 1, 0)
    );
    assert!(gone.beaten.is_empty());
    let counted = assault_record(&record, &gone);
    assert_eq!((counted.attempts, counted.best), (1, 0));
    assert!(counted.checkpoints.is_empty());
}
