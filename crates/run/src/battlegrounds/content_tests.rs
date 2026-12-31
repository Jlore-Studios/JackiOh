//! The content is sound data over the real catalog, and the cards it ships fight as their texts say.

use std::collections::{BTreeMap, BTreeSet};

use jackioh_engine::Tag;
use jackioh_engine::catalog::registered_catalog;
use jackioh_engine::config::SKIRMISH_LACKS;
use jackioh_engine::effects::buff::skirmish_pool_keywords;
use jackioh_engine::state::GameState;
use jackioh_engine::wire::{
    AttackHealth, CardType, FaceKind, Keyword, KeywordKind, PLAYER_IDS, SetName, Winner, fill_params,
    has_keyword,
};

use super::combat::{CombatInput, Warband, WarbandPerk, WarbandUnit, run_combat, watch_combat};
use super::content::{
    BACKROW_FILE, BgAugmentTier, BgBackrowKind, BgContent, BgEffect, BgPassive, BgRule, BgTribe, BgTrigger,
    BgUnit, UNIT_FILES, bg_content, is_unused, with_keywords, words_of, written,
};
use crate::config::{
    BG_ACTIONS_MAX, BG_AUGMENT_ROUNDS, BG_BOT_KEYWORDS, BG_BOT_TRIGGERS, BG_HERO_OPTIONS, BG_POOL_COPIES,
    BG_TIER_MAX,
};

fn content() -> BgContent {
    jackioh_cards::register_all();
    bg_content()
}

fn effects_of(rules: &[BgRule]) -> Vec<&BgEffect> {
    fn inner(effect: &BgEffect) -> Vec<&BgEffect> {
        let mut out = vec![effect];
        if let BgEffect::Later { effects, .. }
        | BgEffect::NextCombat { effects }
        | BgEffect::Letter { effects, .. } = effect
        {
            out.extend(effects.iter().flat_map(inner));
        }
        out
    }
    rules
        .iter()
        .flat_map(|rule| &rule.effects)
        .flat_map(inner)
        .collect()
}

fn every_rule(content: &BgContent) -> Vec<(&str, &BgRule)> {
    let mut out: Vec<(&str, &BgRule)> = Vec::new();
    for unit in content.units.values() {
        out.extend(
            unit.rules
                .iter()
                .chain(unit.radiant_rules.iter().flatten())
                .map(|rule| (unit.id.as_str(), rule)),
        );
    }
    for card in content.backrow.values() {
        out.extend(
            card.rules
                .iter()
                .chain(card.radiant_rules.iter().flatten())
                .map(|rule| (card.id.as_str(), rule)),
        );
    }
    for spell in content.spells.values() {
        out.extend(spell.rules.iter().map(|rule| (spell.id.as_str(), rule)));
    }
    for hero in content.heroes.values() {
        out.extend(hero.power.rules.iter().map(|rule| (hero.id.as_str(), rule)));
    }
    for augment in content.augments.values() {
        out.extend(augment.rules.iter().map(|rule| (augment.id.as_str(), rule)));
    }
    out
}

fn strings<'a>(value: &'a serde_json::Value, out: &mut Vec<&'a str>) {
    match value {
        serde_json::Value::String(text) => out.push(text),
        serde_json::Value::Array(items) => items.iter().for_each(|item| strings(item, out)),
        serde_json::Value::Object(fields) => fields.values().for_each(|field| strings(field, out)),
        _ => {}
    }
}

/// The one name a keyword is part of, and the ids that hold it.
const TOKEN_NAMES: [&str; 3] = ["rush token", "rush-token", "core-t-rush"];

#[test]
fn r9964002_r9944000_r9968000_nothing_in_the_mode_has_gives_or_names_one_it_lacks() {
    let content = content();
    let value = serde_json::to_value(&content).expect("the content is JSON");
    let mut texts = Vec::new();
    strings(&value, &mut texts);
    let named: Vec<&str> = texts
        .iter()
        .copied()
        .filter(|text| {
            let mut text = text.to_lowercase();
            for name in TOKEN_NAMES {
                text = text.replace(name, "");
            }
            let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).collect();
            let words = format!(" {} ", words.join(" "));
            SKIRMISH_LACKS
                .iter()
                .any(|kind| words.contains(&format!(" {} ", kind.as_str().to_lowercase())))
        })
        .collect();
    assert_eq!(named, Vec::<&str>::new());
    // Both faces, keywords and words, were among what was read.
    let cleaver = &content.units["bg-nurse-cleaver"];
    assert!(texts.contains(&"Charge") && texts.contains(&"Charge, Cleave"));
    assert_eq!(cleaver.keywords.len(), 2);
    assert_eq!(cleaver.radiant_keywords.len(), 2, "its card prints Charge there");
    assert_eq!(
        content.units["bg-krul"].radiant_text.lines().next(),
        Some("Windfury")
    );
    assert_eq!(content.units["bg-boulder-fist-ogre"].text, "");
}

/// Its entry writes the sentence without its card's Rush and its "Aura:", and this keeps the number its card's.
#[test]
fn r9944000_jlockeeds_weapons_says_its_cards_words_less_rush() {
    let content = content();
    let weapons = &content.backrow["bg-jlockeeds-weapons"];
    let card = &registered_catalog()[&weapons.def];
    for (face, said) in [
        (FaceKind::Base, &weapons.text),
        (FaceKind::Radiant, &weapons.radiant_text),
    ] {
        let printed = fill_params(card, face, None);
        assert_eq!(
            Some(said.as_str()),
            printed.replace(", Rush and ", " and ").strip_prefix("Aura: ")
        );
    }
}

/// R1320: "upgrade" and "degrade" are the old words for Buff and Nerf, so a tavern goes up a tier instead.
#[test]
fn r1320_no_text_of_the_mode_says_upgrade_or_degrade() {
    let value = serde_json::to_value(content()).expect("the content is JSON");
    let mut texts = Vec::new();
    strings(&value, &mut texts);
    assert!(texts.iter().any(|text| text.contains("tavern")));
    let old: Vec<&&str> = texts
        .iter()
        .filter(|text| {
            let text = text.to_lowercase();
            text.contains("upgrad") || text.contains("degrad")
        })
        .collect();
    assert_eq!(old, Vec::<&&str>::new());
}

#[test]
fn bg4_every_unit_is_a_unit_of_the_catalog_with_a_tier_and_sound_text() {
    let content = content();
    let catalog = registered_catalog();
    let mut defs = BTreeSet::new();
    for unit in content.units.values() {
        let id = &unit.id;
        let def = catalog
            .get(&unit.def)
            .unwrap_or_else(|| panic!("{id}: no card {}", unit.def));
        assert_eq!(def.type_, CardType::Unit, "{id}");
        assert_eq!(def.name, unit.name, "{id}: the name is the card's");
        assert!(
            defs.insert(&unit.def),
            "{id}: a card is one Unit's, since a survivor's tier is read by it"
        );
        // `stats` would be doubled again by the engine on such a card's Radiant face (R349).
        assert_ne!(def.radiant_fallback, Some(true), "{id}");
        assert!((1..=BG_TIER_MAX).contains(&unit.tier), "{id}");
        assert!(unit.attack >= 0 && unit.health > 0, "{id}");
        assert_eq!(unit.stats(true), (2 * unit.attack, 2 * unit.health), "{id}");
        assert!(
            unit.rules.is_empty() || (!unit.text.is_empty() && !unit.radiant_text.is_empty()),
            "{id}: a rule its text does not say"
        );
        if unit.radiant_rules.is_none() && !unit.rules.is_empty() {
            assert_eq!(unit.text, unit.radiant_text, "{id}: one set of rules, two texts");
        }
        for (face, keywords, text) in [
            (&def.base, &unit.keywords, &unit.text),
            (&def.radiant, &unit.radiant_keywords, &unit.radiant_text),
        ] {
            for keyword in keywords {
                assert!(
                    face.keywords.contains(keyword) || unit.extra_keywords.contains(keyword),
                    "{id}: {keyword:?} is neither printed nor in extraKeywords"
                );
                let kind = keyword.kind();
                assert!(
                    text.contains(kind.as_str()),
                    "{id}: its text does not say {}",
                    kind.as_str()
                );
            }
            for keyword in &face.keywords {
                assert!(
                    has_keyword(keywords, keyword.kind()) || is_unused(keyword.kind()),
                    "{id}: the card's {keyword:?} would work in combat and its text does not say so"
                );
            }
        }
    }
    for tier in 1..=BG_TIER_MAX {
        let units = content
            .units
            .values()
            .filter(|unit| unit.tier == tier && !unit.token)
            .count();
        assert!(units >= 3, "tier {tier} has {units} Units to find among");
        assert!(BG_POOL_COPIES[tier as usize - 1] >= 3);
    }
}

#[test]
fn r9251002_no_unit_of_the_mode_is_giga_or_wide() {
    for unit in content().units.values() {
        for keywords in [&unit.keywords, &unit.radiant_keywords] {
            assert!(
                !has_keyword(keywords, KeywordKind::Giga) && !has_keyword(keywords, KeywordKind::Wide),
                "{} takes more than one lane",
                unit.id
            );
        }
    }
}

/// The card game rewords and rebalances a card on its own, and here its script plays with it. So an entry that copies
/// its card's words or keywords is refused: left out of the file, they are read from the card and cannot fall behind.
#[test]
fn bg4_an_entry_copies_no_words_or_keywords_of_its_card() {
    let content = content();
    let catalog = registered_catalog();
    let units = content.units.values();
    let backrow = content.backrow.values();
    let says: BTreeMap<_, _> = units
        .map(|unit| (&unit.id, [&unit.text, &unit.radiant_text]))
        .chain(backrow.map(|card| (&card.id, [&card.text, &card.radiant_text])))
        .collect();
    let mut read = 0;
    for entry in written(&UNIT_FILES).into_iter().chain(written(&[BACKROW_FILE])) {
        let (id, def) = (entry["id"].as_str().unwrap(), entry["def"].as_str().unwrap());
        assert!(
            !entry.contains_key("keywords") && !entry.contains_key("radiantKeywords"),
            "{id}: its keywords are its card's; write another in extraKeywords"
        );
        let faces = [("text", FaceKind::Base), ("radiantText", FaceKind::Radiant)];
        for ((key, face), said) in faces.into_iter().zip(says[&id.to_string()]) {
            let card = words_of(&catalog[def], face);
            match entry.get(key) {
                Some(own) => assert_ne!(*own, card, "{id}: {key} is its card's own, so leave it out"),
                None => {
                    let extra: Vec<Keyword> = entry.get("extraKeywords").map_or(Vec::new(), |extra| {
                        serde_json::from_value(extra.clone()).expect("keywords")
                    });
                    let names: Vec<String> = extra.iter().map(|extra| extra.kind().as_str().into()).collect();
                    assert_eq!(*said, with_keywords(card, &names), "{id}: {key}");
                    read += 1;
                }
            }
        }
    }
    assert!(read > 40, "{read} faces read from their cards");
}

#[test]
fn bg5_bg6_every_backrow_card_and_spell_is_the_catalogs() {
    let content = content();
    let catalog = registered_catalog();
    for card in content.backrow.values() {
        let kind = match catalog[&card.def].type_ {
            CardType::Trap => BgBackrowKind::Trap,
            CardType::FieldTrap => BgBackrowKind::FieldTrap,
            CardType::FieldSpell => BgBackrowKind::FieldSpell,
            other => panic!("{}: {other:?}", card.id),
        };
        assert_eq!(
            (card.kind, &card.name),
            (kind, &catalog[&card.def].name),
            "{}",
            card.id
        );
        assert!((1..=BG_TIER_MAX).contains(&card.tier) && !card.text.is_empty());
        // BG5's prices, as the plan says them.
        let prices = match card.kind {
            BgBackrowKind::Trap => 1..=3,
            BgBackrowKind::FieldTrap | BgBackrowKind::FieldSpell => 2..=7,
        };
        assert!(
            prices.contains(&card.price),
            "{} for {} gold",
            card.id,
            card.price
        );
    }
    for spell in content.spells.values() {
        assert_eq!(catalog[&spell.def].type_, CardType::Spell, "{}", spell.id);
        assert_eq!(catalog[&spell.def].name, spell.name);
        assert!((1..=BG_TIER_MAX).contains(&spell.tier) && spell.price >= 0 && !spell.text.is_empty());
        assert!(
            spell.rules.iter().all(|rule| rule.on == BgTrigger::Cast),
            "{}",
            spell.id
        );
    }
    // A tier 1 shop has one of each to show.
    assert!(content.backrow.values().any(|card| card.tier == 1));
    assert!(content.spells.values().any(|card| card.tier == 1));
}

#[test]
fn bg7_bg8_heroes_and_augments_are_enough_to_offer() {
    let content = content();
    let catalog = registered_catalog();
    assert!(content.heroes.len() >= BG_HERO_OPTIONS);
    for hero in content.heroes.values() {
        assert!(catalog.contains_key(&hero.def), "{}", hero.id);
        assert!(
            (0..=10).contains(&hero.armor) && !hero.power.text.is_empty(),
            "{}",
            hero.id
        );
        let active = hero.power.rules.iter().any(|rule| rule.on == BgTrigger::Power);
        assert_eq!(
            active,
            hero.power.price.is_some(),
            "{}: only a power with a price is used",
            hero.id
        );
        assert!(hero.power.price.is_none_or(|price| (0..=3).contains(&price)));
    }
    for tier in [
        BgAugmentTier::Silver,
        BgAugmentTier::Gold,
        BgAugmentTier::Prismatic,
    ] {
        let of_tier = content.augments.values().filter(|augment| augment.tier == tier);
        assert_eq!(of_tier.count(), 12, "{tier:?}");
    }
    for augment in content.augments.values() {
        let id = &augment.id;
        assert!(!augment.text.is_empty() && !augment.rounds.is_empty(), "{id}");
        assert!(
            augment
                .rounds
                .iter()
                .all(|round| BG_AUGMENT_ROUNDS.contains(round)),
            "{id}"
        );
        assert!(
            !augment.rules.is_empty() || !augment.passives.is_empty(),
            "{id} does nothing"
        );
        assert!(
            augment.rules.iter().all(|rule| rule.target.is_none()),
            "{id}: picking an augment aims at nothing"
        );
    }
}

/// Every augment has an icon of its own, so one added without its own fails here instead of rendering
/// nothing or another augment's.
#[test]
fn bg8_every_augment_has_its_own_icon() {
    let content = content();
    let mut icons = BTreeSet::new();
    for augment in content.augments.values() {
        assert!(!augment.icon.is_empty(), "{} has no icon", augment.id);
        assert!(
            icons.insert(augment.icon.clone()),
            "two augments share the {} icon",
            augment.icon
        );
    }
    assert_eq!(icons.len(), content.augments.len());
}

/// Every hero power has an icon of its own, for the same reason.
#[test]
fn bg7_every_hero_power_has_its_own_icon() {
    let content = content();
    let mut icons = BTreeSet::new();
    for hero in content.heroes.values() {
        assert!(!hero.power.icon.is_empty(), "{} has no power icon", hero.id);
        assert!(
            icons.insert(hero.power.icon.clone()),
            "two hero powers share the {} icon",
            hero.power.icon
        );
    }
    assert_eq!(icons.len(), content.heroes.len());
}

#[test]
fn every_rule_names_cards_there_are_and_ids_are_one_cards() {
    let content = content();
    let mut ids = BTreeSet::new();
    for id in content
        .units
        .keys()
        .chain(content.spells.keys())
        .chain(content.backrow.keys())
        .chain(content.heroes.keys())
        .chain(content.augments.keys())
    {
        assert!(ids.insert(id), "two entries are {id}");
    }
    for (id, rule) in every_rule(&content) {
        assert!(!rule.effects.is_empty(), "{id}");
        assert!(rule.every.is_none_or(|every| every > 0), "{id}");
        for effect in effects_of(std::slice::from_ref(rule)) {
            if let BgEffect::Add { card, .. } = effect {
                assert!(
                    content.units.contains_key(card) || content.spells.contains_key(card),
                    "{id}: {card}"
                );
            }
            if let BgEffect::Will { card, .. } = effect {
                assert!(content.spells.contains_key(card), "{id}: {card}");
            }
            if let BgEffect::Keep { less } = effect {
                assert!(rule.in_shop && *less > 0, "{id}: a card kept for nothing less");
            }
            if let BgEffect::Find { like_target, .. } = effect {
                assert!(
                    !like_target || rule.target.as_ref().is_some_and(|target| target.tribal),
                    "{id}: like a Unit that may have no tribe"
                );
            }
            if let BgEffect::CastOne { cards } = effect {
                for card in cards {
                    let spell = content.spells.get(card).unwrap_or_else(|| panic!("{id}: {card}"));
                    assert!(spell.token, "{id}: a shop could sell {card} too");
                }
            }
            if let BgEffect::NextCombat { effects } = effect {
                changes_only_warbands(id, effects);
            }
        }
        assert!(rule.most.is_none_or(|most| most > 0), "{id}");
        assert!(
            !rule.in_shop || rule.target.is_some(),
            "{id}: aims at no shop Unit"
        );
        if rule.on == BgTrigger::Combat {
            changes_only_warbands(id, &rule.effects);
        } else {
            let openings = effects_of(std::slice::from_ref(rule));
            let openings = openings
                .iter()
                .filter(|effect| matches!(effect, BgEffect::Opening { .. }));
            let built = rule.effects.iter().filter_map(|effect| match effect {
                BgEffect::NextCombat { effects } => Some(effects.iter()),
                _ => None,
            });
            let built = built
                .flatten()
                .filter(|effect| matches!(effect, BgEffect::Opening { .. }));
            assert_eq!(
                openings.count(),
                built.count(),
                "{id}: no warband is there to open"
            );
        }
    }
}

#[test]
fn every_passive_names_cards_there_are() {
    let content = content();
    let catalog = registered_catalog();
    let heroes = content
        .heroes
        .values()
        .map(|hero| (&hero.id, &hero.power.passives));
    let augments = content
        .augments
        .values()
        .map(|augment| (&augment.id, &augment.passives));
    let mut read = 0;
    for (id, passive) in heroes
        .chain(augments)
        .flat_map(|(id, all)| all.iter().map(move |one| (id, one)))
    {
        let def = match passive {
            BgPassive::Perk {
                perk: WarbandPerk::FallSummon { card, .. },
            } => card,
            BgPassive::Starship { card } => &content.units[card].def,
            _ => continue,
        };
        assert_eq!(catalog[def].type_, CardType::Unit, "{id}: {def}");
        read += 1;
    }
    assert_eq!(read, 2);
}

/// A warband is only a copy, so what is made for one combat may only change its Units or open it.
fn changes_only_warbands(id: &str, effects: &[BgEffect]) {
    for effect in effects {
        assert!(
            matches!(
                effect,
                BgEffect::Buff { .. } | BgEffect::RandomKeyword { .. } | BgEffect::Opening { .. }
            ),
            "{id}: {effect:?} outlives its combat"
        );
    }
}

#[test]
fn r9254005_what_happens_again_is_what_a_card_does() {
    let content = content();
    let backrow = content.backrow.values();
    let cards = backrow.flat_map(|card| card.passives.iter().chain(card.radiant_passives.iter().flatten()));
    let heroes = content.heroes.values().flat_map(|hero| &hero.power.passives);
    let augments = content.augments.values().flat_map(|augment| &augment.passives);
    let mut again = 0;
    for passive in cards.chain(heroes).chain(augments) {
        if let BgPassive::Again { on, times } = passive {
            assert!(
                matches!(
                    on,
                    BgTrigger::Cry | BgTrigger::ShopEnd | BgTrigger::Combat | BgTrigger::Death
                ),
                "{on:?} does not happen again"
            );
            assert!(*times > 0);
            again += 1;
        }
    }
    assert!(again >= 8);
}

/// R9254002: neither hero is on the board, so no Trap of the mode says a word of one.
#[test]
fn r9254002_no_trap_touches_a_heros_health_or_armor() {
    let content = content();
    for card in content.backrow.values() {
        for (text, radiant) in [(&card.text, false), (&card.radiant_text, true)] {
            assert!(!text.to_lowercase().contains("hero"), "{}: {text}", card.id);
            for effect in effects_of(card.rules_of(radiant)) {
                assert!(
                    !matches!(
                        effect,
                        BgEffect::Armor { .. } | BgEffect::LoseHealth { .. } | BgEffect::HalveHealth
                    ),
                    "{}: {effect:?}",
                    card.id
                );
            }
        }
    }
}

/// BG5 and BG6: every backrow card and tavern spell of the Battlegrounds set has an entry, and the two of the brief
/// that were left out have none.
#[test]
fn bg5_bg6_every_card_of_the_set_that_is_no_unit_is_dealt() {
    let content = content();
    let backrow = content.backrow.values().map(|card| (&card.def, &card.name));
    let spells = content.spells.values().map(|card| (&card.def, &card.name));
    let dealt: BTreeMap<&String, &String> = backrow.chain(spells).collect();
    let kinds = [
        CardType::Trap,
        CardType::FieldTrap,
        CardType::FieldSpell,
        CardType::Spell,
    ];
    let mut shipped = 0;
    for card in registered_catalog().values() {
        if card.set == SetName::Battlegrounds && kinds.contains(&card.type_) {
            assert_eq!(dealt.get(&card.id), Some(&&card.name), "{}", card.id);
            shipped += 1;
        }
    }
    assert_eq!(shipped, 30);
    for left_out in ["Bread and Butter", "Craft a Card"] {
        assert!(dealt.values().all(|name| *name != left_out), "{left_out} is here");
    }
    let sold = content.spells.values().filter(|spell| !spell.token).count();
    let traps = content
        .backrow
        .values()
        .filter(|card| card.kind == BgBackrowKind::Trap)
        .count();
    assert_eq!((traps, content.backrow.len() - traps, sold), (21, 19, 31));
}

/// The start of a round sets the gold and the free refreshes: `goldNext` is what a fight's end may pay.
#[test]
fn no_rule_of_a_fights_end_pays_what_the_round_then_wipes() {
    let content = content();
    let after = [
        BgTrigger::Won,
        BgTrigger::Lost,
        BgTrigger::FriendDied,
        BgTrigger::EnemyDied,
    ];
    for (id, rule) in every_rule(&content) {
        for effect in rule.effects.iter().filter(|_| after.contains(&rule.on)) {
            assert!(
                !matches!(effect, BgEffect::Gold { .. } | BgEffect::FreeRefreshes { .. }),
                "{id}: {effect:?} is gone before its player sees it"
            );
        }
    }
}

/// A refresh that costs nothing, or pays for itself, is gold without end: each is counted.
#[test]
fn no_refresh_is_free_without_a_bound() {
    let content = content();
    for augment in content.augments.values() {
        for passive in &augment.passives {
            if let BgPassive::WinningStreak {
                refresh_less,
                refreshes,
                ..
            } = passive
            {
                assert!(
                    *refresh_less == 0 || (1..BG_ACTIONS_MAX).contains(refreshes),
                    "{}",
                    augment.id
                );
                assert!(
                    augment.text.contains(&format!("first {refreshes} refreshes")),
                    "{}: its text does not say so",
                    augment.id
                );
            }
        }
    }
    for (id, rule) in every_rule(&content) {
        if rule.on == BgTrigger::Refreshed {
            for effect in effects_of(std::slice::from_ref(rule)) {
                assert!(
                    !matches!(effect, BgEffect::Gold { .. } | BgEffect::FreeRefreshes { .. }),
                    "{id}: {effect:?} pays for the next refresh"
                );
            }
        }
    }
}

/// Units whose own text adds to their stats by who else is on the field.
const SIZED_BY_THE_FIELD: [&str; 3] = ["bg-cosplayer", "bg-felinor-commander", "bg-felinor-fiender"];

fn wearing(unit: &BgUnit, lane: i32, radiant: bool) -> WarbandUnit {
    WarbandUnit {
        card: unit.def.clone(),
        lane,
        radiant,
        ..WarbandUnit::default()
    }
}

fn dummy(lane: i32, attack: i32, health: i32) -> WarbandUnit {
    WarbandUnit {
        card: "traininggrounds-001".into(),
        lane,
        stats: Some(AttackHealth { attack, health }),
        ..WarbandUnit::default()
    }
}

#[test]
fn every_unit_fights_at_its_entrys_stats_on_both_faces() {
    let content = content();
    for unit in content.units.values() {
        for radiant in [false, true] {
            let input = CombatInput {
                seed: format!("{}-{radiant}", unit.id),
                p1: Warband {
                    units: vec![wearing(unit, 2, radiant)],
                    ..Warband::default()
                },
                p2: Warband {
                    units: vec![dummy(1, 1, 1), dummy(2, 1, 1)],
                    ..Warband::default()
                },
                numbers: [(unit.def.clone(), unit.numbers())].into(),
            };
            let mut first = None;
            watch_combat(&input, &mut |state: &GameState| {
                first.get_or_insert_with(|| {
                    let units = jackioh_engine::skirmish::fighters_of(state, PLAYER_IDS[0]);
                    assert_eq!(units.len(), 1, "{} is on the field and awake", unit.id);
                    let view = jackioh_engine::layers::unit_view(state, units[0]);
                    (view.attack, view.health)
                });
            })
            .unwrap_or_else(|error| panic!("{}: {error}", unit.id));
            let first = first.expect("a first look");
            let own = unit.stats(radiant);
            if SIZED_BY_THE_FIELD.contains(&unit.id.as_str()) {
                assert!(
                    first.0 >= own.0 && first.1 >= own.1,
                    "{} radiant {radiant}",
                    unit.id
                );
            } else {
                assert_eq!(first, own, "{} radiant {radiant}", unit.id);
            }
        }
    }
}

#[test]
fn a_buff_and_a_keyword_the_shop_gave_reach_the_fight() {
    jackioh_cards::register_all();
    let input = CombatInput {
        seed: "carried".into(),
        p1: Warband {
            units: vec![WarbandUnit {
                buffs: Some(AttackHealth { attack: 5, health: 5 }),
                keywords: vec![Keyword::Armor { n: 1 }],
                ..dummy(1, 1, 1)
            }],
            ..Warband::default()
        },
        p2: Warband {
            units: vec![dummy(1, 1, 6), dummy(2, 1, 6)],
            ..Warband::default()
        },
        ..CombatInput::default()
    };
    let result = run_combat(&input).expect("a fight");
    assert_eq!(result.winner, Winner::P1);
    assert_eq!(result.survivors.p1[0].health, 6, "Armor 1 stops every 1");
}

#[test]
fn r9253003_the_beast_list_is_the_contents() {
    let content = content();
    let beasts = content
        .units
        .values()
        .filter(|unit| unit.tribes.contains(&BgTribe::Beast) || unit.tribes.contains(&BgTribe::All));
    let mut defs: Vec<&str> = beasts.map(|unit| unit.def.as_str()).collect();
    defs.sort_unstable();
    let mut listed = jackioh_cards::battlegrounds_beasts::BEASTS.to_vec();
    listed.sort_unstable();
    assert_eq!(listed, defs);
}

/// R10226000: what the mode calls a Beast or Fleet prints that tag in the card game, and so does the card a rewrite
/// looks like. An All Unit prints neither for being All (Tatches the Totem).
#[test]
fn r10226000_every_beast_and_fleet_unit_of_the_mode_prints_the_tag() {
    jackioh_cards::register_all();
    let mut seen = 0;
    for unit in content().units.values() {
        for (tribe, tag) in [(BgTribe::Beast, Tag::Beast), (BgTribe::Fleet, Tag::Fleet)] {
            if !unit.tribes.contains(&tribe) {
                continue;
            }
            seen += 1;
            let def = &jackioh_cards::CATALOG[unit.def.as_str()];
            assert!(def.tags.contains(&tag), "{} prints no {tag}", def.id);
            if let Some(original) = &def.look_of {
                let original = &jackioh_cards::CATALOG[original.as_str()];
                assert!(original.tags.contains(&tag), "{} prints no {tag}", original.id);
            }
        }
    }
    assert!(seen > 40, "{seen} Units");
}

/// The Fleet and Beast Units of `docs/battlegrounds-content.md`, in its order.
const FLEET: &str = "More Padding, Ultralight Chassis, Shield Booster, Felinor Containment Chamber, Spacemine, \
    Flaming Rounds, Shield Amplifier, Stratos, Servo Surge, Ultra Capacitor, Hull Booster, RR-5000, \
    Reality Stabilizer, Overdrive Module, Starport, Starfleet Commander, Trila 3, Splicing Matrix, Paragon-X, \
    Salvage Tug, Keel Layer, Anchor";
const BEASTS: &str = "A Wee Whelp, Jewelosco Scarab, Sheeople, Boulder Fist Ogre, Space Invader, Lone Drifter, \
    Corpse Eater, Vicious Fledgeling, Direwolf, Moths to the Flame, \
    Recessive Replicators, Gargantuar, Krul, Carnivorous Cube, Twin Tyrant, Mulch Muncher, High Evolutionary, \
    Blackclaw, Litter Runt, Alpha's Understudy, Apex Committee, Prem Panther, Lane Eater, Grumpjaw, The Kraken";

#[test]
fn every_fleet_and_beast_unit_of_the_brief_is_here() {
    let content = content();
    for (tribe, brief) in [(BgTribe::Fleet, FLEET), (BgTribe::Beast, BEASTS)] {
        let here: BTreeSet<&str> = content
            .units
            .values()
            .filter(|unit| !unit.token && unit.tribes.contains(&tribe))
            .map(|unit| unit.name.as_str())
            .collect();
        let brief: BTreeSet<&str> = brief.split(", ").collect();
        assert!(brief.is_subset(&here), "{:?} missing", brief.difference(&here));
    }
}

/// SPEC §18.11: a bot reads a Unit's worth off the keywords it has, through `BG_BOT_KEYWORDS`. Every keyword
/// the mode can show therefore needs a priced entry there, or a reason beside it for being priced elsewhere.
/// Wide is in neither: no Unit of the mode has it (`r9251002_no_unit_of_the_mode_is_giga_or_wide`), so leaving
/// it out makes this fail the moment one ever does.
#[test]
fn bg11_every_keyword_the_mode_shows_has_a_worth_to_the_bots() {
    let content = content();
    let mut shown: BTreeSet<KeywordKind> = BTreeSet::new();
    for unit in content.units.values() {
        for keyword in unit.keywords.iter().chain(&unit.radiant_keywords) {
            shown.insert(keyword.kind());
        }
    }
    for (_, rule) in every_rule(&content) {
        for effect in effects_of(std::slice::from_ref(rule)) {
            if let BgEffect::Buff { keywords, .. } = effect {
                for keyword in keywords {
                    shown.insert(keyword.kind());
                }
            }
        }
    }
    for keyword in skirmish_pool_keywords() {
        shown.insert(keyword.kind());
    }
    // Each with its reason: Starship Piece is priced through `launched` and `carries` (SPEC §18.11,
    // R9253000), and Equip adds no worth of its own (`unit_gain` reads it for where the card can go).
    let exempt: BTreeSet<KeywordKind> = [KeywordKind::StarshipPiece, KeywordKind::Equip]
        .into_iter()
        .collect();
    let priced: BTreeSet<KeywordKind> = BG_BOT_KEYWORDS.iter().map(|(kind, ..)| *kind).collect();
    for kind in &exempt {
        assert!(
            shown.contains(kind),
            "{kind:?} is exempt but nothing shows it any more: drop the exemption"
        );
        assert!(
            !priced.contains(kind),
            "{kind:?} is exempt but has a BG_BOT_KEYWORDS entry: drop the exemption"
        );
    }
    let missing: Vec<KeywordKind> = shown
        .iter()
        .filter(|kind| !priced.contains(kind) && !exempt.contains(kind))
        .copied()
        .collect();
    assert!(
        missing.is_empty(),
        "price each in BG_BOT_KEYWORDS, or exempt it with a reason: {missing:?}"
    );
}

/// Breaks compilation when a `BgTrigger` variant is added, so the list below cannot go stale.
fn assert_all_triggers_listed(trigger: BgTrigger) {
    match trigger {
        BgTrigger::Cry
        | BgTrigger::Cast
        | BgTrigger::Sold
        | BgTrigger::Picked
        | BgTrigger::Power
        | BgTrigger::RoundStart
        | BgTrigger::ShopEnd
        | BgTrigger::Bought
        | BgTrigger::FriendPlayed
        | BgTrigger::SpellCast
        | BgTrigger::TrapSet
        | BgTrigger::FriendSold
        | BgTrigger::Ate
        | BgTrigger::Refreshed
        | BgTrigger::TieredUp
        | BgTrigger::Won
        | BgTrigger::Lost
        | BgTrigger::FriendDied
        | BgTrigger::EnemyDied
        | BgTrigger::Combat
        | BgTrigger::Death => {}
    }
}

/// SPEC §18.11: a bot prices each shop rule off its trigger's entry in `BG_BOT_TRIGGERS`
/// (`Bot::over`), so every `BgTrigger` variant needs a priced entry there, or a reason beside it
/// for being priced where it fires instead of by the round.
#[test]
fn bg11_every_trigger_has_a_worth_to_the_bots() {
    let all = [
        BgTrigger::Cry,
        BgTrigger::Cast,
        BgTrigger::Sold,
        BgTrigger::Picked,
        BgTrigger::Power,
        BgTrigger::RoundStart,
        BgTrigger::ShopEnd,
        BgTrigger::Bought,
        BgTrigger::FriendPlayed,
        BgTrigger::SpellCast,
        BgTrigger::TrapSet,
        BgTrigger::FriendSold,
        BgTrigger::Ate,
        BgTrigger::Refreshed,
        BgTrigger::TieredUp,
        BgTrigger::Won,
        BgTrigger::Lost,
        BgTrigger::FriendDied,
        BgTrigger::EnemyDied,
        BgTrigger::Combat,
        BgTrigger::Death,
    ];
    for trigger in all {
        assert_all_triggers_listed(trigger);
    }
    // Each with its reason, naming where `bot/worth.rs` prices it at the moment it fires: Cry is
    // priced where played via `cry`/`played` (`aimed` on Cry, once not per round since `again`
    // divides by `BG_BOT_STAY`); Cast where cast via `card_worth`/`spell` (`aimed` on Cast); Sold
    // where sold via `weakest` (`aimed` on Sold); Picked where picked via `augment_worth` (`aimed`
    // on Picked); Power where used via `power`/`hero_worth` (`aimed` on Power); Death as fight
    // words via `words`/`again` (the `Death:` text line), not as a shop frequency.
    let exempt: [(BgTrigger, &str); 6] = [
        (BgTrigger::Cry, "priced where played via `cry`/`played`"),
        (BgTrigger::Cast, "priced where cast via `card_worth`/`spell`"),
        (BgTrigger::Sold, "priced where sold via `weakest`"),
        (BgTrigger::Picked, "priced where picked via `augment_worth`"),
        (BgTrigger::Power, "priced where used via `power`/`hero_worth`"),
        (BgTrigger::Death, "priced as fight words via `words`/`again`"),
    ];
    let priced: Vec<BgTrigger> = BG_BOT_TRIGGERS.iter().map(|(on, _)| *on).collect();
    for (trigger, reason) in &exempt {
        assert!(
            all.contains(trigger),
            "{trigger:?} is exempt but no trigger lists it any more: drop the exemption"
        );
        assert!(
            !priced.contains(trigger),
            "{trigger:?} is exempt ({reason}) but has a BG_BOT_TRIGGERS entry: drop the exemption"
        );
    }
    let missing: Vec<BgTrigger> = all
        .iter()
        .filter(|trigger| !priced.contains(trigger) && !exempt.iter().any(|(on, _)| on == *trigger))
        .copied()
        .collect();
    assert!(
        missing.is_empty(),
        "price each in BG_BOT_TRIGGERS, or exempt it with a reason: {missing:?}"
    );
}
