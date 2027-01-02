//! Jlore Jlards' complexity levels (§19.9, R10807000): what a level leaves out is in no card of it, nor in its
//! shop, its rewards, a seat's view or a game played at it.

use std::collections::{BTreeMap, BTreeSet};

use jackioh_cards::CATALOG;
use jackioh_engine::catalog::is_luck_based;
use jackioh_engine::config::{
    DRONE_CORE_XXX_DEF_ID, DRONE_CORE_XXX_ODDS_DENOMINATOR, DRONE_CORE_XXX_STREAM,
    GIGA_RUSH_ODDS_DENOMINATOR, GIGA_RUSH_STREAM, JLARDS_COPPER_DEF_ID, JLARDS_DRAFT_MYTHIC_DEF_ID,
    JLARDS_DRAFT_MYTHIC_PRICE, JLARDS_DRAFT_OWN_MIN, JLARDS_DRAFT_PERMANENT_MIN, JLARDS_DRAFT_PILES,
    JLARDS_DRAFT_SPELL_MIN, JLARDS_DRAFT_UNIT_MIN, JLARDS_GLORY_PRIZES, JLARDS_PROPHET_PILES,
    JLARDS_STARTING_COPPERS, JLARDS_STARTING_OTHERS, RANDOM_KEYWORD_POOL, RUSH_TOKEN_DEF_ID,
    TUNE_BUFF_ANY_KEYWORDS, TUNE_BUFF_HAND_KEYWORDS, TUNE_DAMAGE_KEYWORDS, TUNE_FIELD_SPELL_KEYWORDS,
    TUNE_NERF_HAND_KEYWORDS, TUNE_NERF_UNIT_KEYWORDS,
};
use jackioh_engine::jlards::deal::{Band, band_of, draft_price_of, is_backrow_type, starting_deck};
use jackioh_engine::jlards::levels::{LEVELS, LevelRules, draft_level_of, draft_pool, rules_of};
use jackioh_engine::jlards::pool::{DRAFT_POOL, PROPHET_POOL, RESOURCE_PILES, VALOR_PILES};
use jackioh_engine::jlards::shop::why_buy_refused;
use jackioh_engine::jlards::{PileKind, owned_cards_of, prophet_of};
use jackioh_engine::layers::{card_keywords, unit_view};
use jackioh_engine::testkit::*;
use jackioh_engine::zones::in_units_row_or_standing;
use jackioh_engine::{GameState, PlayerId, create_game, is_giga, legal_actions, rare_side_roll, view_for};

use super::jlards::{options_at, piles, played_at};
use super::scenario;

const P1: PlayerId = PlayerId::P1;
const COIN: &str = "core-t-coin";
const PIG: &str = "jlorejlards-013";
const TIX: &str = "jlorejlards-005";
const JOON_JUICER: &str = "meditative-061";
const NGMI_JOE: &str = "felinorsvshumans-001";
const ME_AND_MR_TOKEN: &str = "core-015";
const RUSH_TOKEN_BOSS: &str = "felinorsvshumans-108";
const DRONE_CORE_III: &str = "stinkyscape-029";
const SPELL: &str = "stand-in (1) Spell";
const LEVEL_RADIANT: u8 = 3;
const LEVEL_MOST: u8 = 4;

/// The lowest level that plays with each word a card prints for a mechanic, as §19.9's table has them. A
/// capitalized word of a card's text in neither this table nor `PLAIN` fails the test below, so a mechanic added
/// to the game is placed before a card of these pools may print it.
const MECHANICS: &[(u8, &[&str])] = &[
    (
        1,
        &[
            "Taunt",
            "Rush",
            "First Strike",
            "Divine Shield",
            "Cry",
            "Death",
            "Start of turn",
            "End of turn",
            "Valor",
            "Buy",
            "Buys",
            "Lock a draft pile",
            "Lock every draft pile",
            "Cast on draw",
            "Exile",
            "Discard",
            "Destroy",
            "Transform",
            "Steal",
            "Draw",
            "Heal",
            "Deal",
            "Summon",
            "Vanilla",
            "Choose one",
            "Replenish",
        ],
    ),
    (
        2,
        &[
            "Field Spell",
            "Trap",
            "Traps",
            "Reveals",
            "Aura",
            "Activate",
            "Durability",
            "Brittle",
            "Tribute",
            "Tributes",
            "Recruit",
            "Counter",
            "Freeze",
            "Burn",
            "Burns",
            "Allure",
            "Allured",
            "Nerf",
            "Fragile",
            "Dormant",
            "Crit",
            "Float",
            "Floats",
            "Lock",
            "Stack",
            "Tradable",
            "Spell Damage",
            "Animated on your turn",
            "Animated",
            "Evasive",
            "Can't attack",
            "Can't Defend",
            "Can't be forced",
            "Armor",
            "Charge",
            "Flying",
            "Ranged",
            "Poisonous",
            "Reborn",
            "Windfury",
            "Cleave",
            "Deft",
            "Lifesteal",
            "Pierce",
            "Trample",
            "Frenzy",
            "Discover",
            "Cloaked",
            "Defense Position",
            "Attack Position",
            "backrow",
            "Redirect",
            "Cancel",
            "Ignores Taunt",
        ],
    ),
    (3, &["Radiant", "Buff", "Immutable", "Indestructible", "Lucky", "Echo", "Flashback"]),
    (
        4,
        &[
            "Invoke",
            "Prophet",
            "GIGA",
            "Embiggened",
            "Equip",
            "Flexible",
            "Two-Man",
            "Two-Man-L",
            "Crater",
            "Fuse",
            "Toxic",
            "Overload",
            "Unlucky",
            "Immune to Spells",
            "Immune to Toxic",
            "Dash",
            "Alt-Attack",
            "Call to Chaos",
            "Calls to Chaos",
        ],
    ),
];

/// The capitalized words that are no mechanic: how a sentence opens, and what the cards are made of.
const PLAIN: &[&str] = &[
    "A",
    "AI",
    "Add",
    "Adjacent",
    "After",
    "All",
    "Also",
    "An",
    "At",
    "Attack",
    "Book",
    "Books",
    "CN",
    "Can",
    "Cast",
    "Choose",
    "Common",
    "Copper",
    "Coppers",
    "Cost",
    "Costs",
    "Damage",
    "Deck",
    "Diamonds",
    "Double",
    "E",
    "Each",
    "End",
    "Epic",
    "Felinor",
    "Felinors",
    "Fill",
    "For",
    "Fruit",
    "Fruits",
    "Gain",
    "Get",
    "Give",
    "Go",
    "Gold",
    "Golds",
    "Graveyard",
    "Grounds",
    "Has",
    "Have",
    "Health",
    "Human",
    "Humans",
    "If",
    "In",
    "It",
    "Its",
    "Legendary",
    "Lethal",
    "Lose",
    "M",
    "Make",
    "Mayor",
    "Nothing",
    "O",
    "Once",
    "One",
    "Pancake",
    "Pay",
    "Place",
    "Put",
    "Return",
    "S",
    "Set",
    "Shuffle",
    "Silver",
    "Silvers",
    "Spell",
    "Spells",
    "Start",
    "Take",
    "That",
    "The",
    "Then",
    "They",
    "This",
    "Those",
    "Token",
    "Tokens",
    "Training",
    "Two",
    "U",
    "Unit",
    "Unit's",
    "Units",
    "Until",
    "Vainglorious",
    "Weapon",
    "Weapons",
    "When",
    "Whenever",
    "Worth",
    "X",
    "You",
    "Your",
    // A made card that no `refs` names: the Drone Battleship, and Jade Beauty's other copies.
    "Battleship",
    "Beauties",
    "Drone",
    "Jade",
];

/// A made card that a card's text names but nothing in the mode can fill: the Jade Counter.
const NAMED_ALONE: &[&str] = &["Jade Counter"];

/// The mechanic a phrase of made cards needs: anything of the whole catalog is level 4's.
const FROM_THE_CATALOG: &str = "a card made at random from the catalog";

fn def(def_id: &str) -> &'static CardDef {
    jackioh_cards::register_all();
    CATALOG.get(def_id).unwrap_or_else(|| panic!("{def_id} is no card"))
}

/// The card and every card it makes or names, and those they do.
fn closure(def_id: &str) -> Vec<&'static CardDef> {
    let mut found: Vec<&CardDef> = vec![def(def_id)];
    let mut at = 0;
    while at < found.len() {
        for made in found[at].refs.iter().flatten() {
            if !found.iter().any(|card| card.id == *made) {
                found.push(def(made));
            }
        }
        at += 1;
    }
    found
}

/// `text` with each `{count|one|many}` as its words, and a bare `{count}` gone.
fn worded(text: &str) -> String {
    let mut out = String::new();
    for (at, part) in text.split('{').enumerate() {
        match part.split_once('}') {
            Some((inside, rest)) if at > 0 => {
                let words: Vec<&str> = inside.split('|').skip(1).collect();
                out.push_str(&words.join(" ; "));
                out.push_str(rest);
            }
            _ => out.push_str(part),
        }
    }
    out
}

/// Takes each whole-word `phrase` out of `text`, and answers whether there was one.
fn take_out(text: &mut String, phrase: &str) -> bool {
    let mut found = false;
    let mut from = 0;
    while let Some(at) = text[from..].find(phrase).map(|at| at + from) {
        let end = at + phrase.len();
        let letter = |next: Option<char>| next.is_some_and(|next| next.is_ascii_alphabetic());
        if letter(text[..at].chars().next_back()) || letter(text[end..].chars().next()) {
            from = end;
            continue;
        }
        text.replace_range(at..end, "_");
        found = true;
        from = at + 1;
    }
    found
}

/// Whether a sentence makes cards the catalog picks. Its own deck, a random target and a random keyword are not
/// the catalog's.
fn picks_from_the_catalog(sentence: &str) -> bool {
    let mut text = sentence.to_lowercase();
    if text.contains("into ones") {
        return true;
    }
    for other in ["random combat keyword", "at random", "random enemy", "attacks a random", "random cost"] {
        text = text.replace(other, "");
    }
    let made = ["add", "summon", "cast", "set", "fill", "discover"].into_iter().filter_map(|verb| {
        let found = text.match_indices(verb).map(|(at, _)| at).find(|at| {
            let letter = |next: Option<char>| next.is_some_and(|next| next.is_ascii_alphabetic());
            !letter(text[..*at].chars().next_back()) && !letter(text[at + verb.len()..].chars().next())
        });
        found.map(|at| (verb, at))
    });
    let picked = made.into_iter().any(|(verb, at)| {
        verb == "discover" || text[at..].contains("random") || text[at..].contains("discover")
    });
    picked && !text.contains("from your")
}

fn level_of(word: &str) -> Option<u8> {
    MECHANICS.iter().find(|(_, words)| words.contains(&word)).map(|(complexity, _)| *complexity)
}

/// The keywords `text` can give that it does not name: a random one's pool, and what the engine's Buff and Nerf
/// draw from. A card that Nerfs "this" is a Unit on the field, where Crater is not live (R3888000) and Unlucky
/// needs a luck roll (R5236021); any other Buff or Nerf is taken to reach every kind of card in every zone.
fn given_by(card: &CardDef, text: &str) -> Vec<&'static str> {
    let has = |phrase: &str| take_out(&mut text.to_string(), phrase);
    let mut given: Vec<&str> = Vec::new();
    let mut add = |kinds: &[KeywordKind]| given.extend(kinds.iter().map(|kind| kind.as_str()));
    if has("Buff") {
        add(TUNE_BUFF_ANY_KEYWORDS);
        add(TUNE_BUFF_HAND_KEYWORDS);
        add(TUNE_FIELD_SPELL_KEYWORDS);
        add(TUNE_DAMAGE_KEYWORDS);
    }
    if has("Nerf") {
        let itself = card.type_ == CardType::Unit
            && text.matches("Nerf").count() == text.matches("of turn: Nerf this.").count();
        add(TUNE_NERF_UNIT_KEYWORDS);
        if !itself {
            add(TUNE_NERF_HAND_KEYWORDS);
        }
        if !itself || is_luck_based(card) {
            add(&[KeywordKind::Unlucky]);
        }
    }
    if has("Buff") || text.contains("random combat keyword") {
        given.extend(RANDOM_KEYWORD_POOL);
    }
    given
}

/// What one face of `card` needs: each mechanic with its level. A word or keyword with no level is an `Err`.
fn face_needs(card: &CardDef, radiant: bool) -> Result<BTreeMap<String, u8>, String> {
    let face = if radiant { &card.radiant } else { &card.base };
    let mut needs = BTreeMap::new();
    for keyword in &face.keywords {
        let name =
            serde_json::to_value(keyword).expect("a keyword")["kind"].as_str().unwrap_or("").to_string();
        let complexity =
            level_of(&name).ok_or_else(|| format!("{} ({}): keyword {name}", card.name, card.id))?;
        needs.insert(name, complexity);
    }
    let mut text = worded(&face.text);
    for name in given_by(card, &text) {
        let complexity =
            level_of(name).ok_or_else(|| format!("{} ({}): gives {name}", card.name, card.id))?;
        needs.insert(name.to_string(), complexity);
    }
    if text.split(['.', '\n']).any(picks_from_the_catalog) {
        needs.insert(FROM_THE_CATALOG.to_string(), LEVEL_MOST);
    }
    let named = card.refs.iter().flatten().map(|made| def(made).name.as_str());
    let mut names: Vec<&str> = named.chain([card.name.as_str()]).chain(NAMED_ALONE.iter().copied()).collect();
    names.sort_by_key(|name| std::cmp::Reverse(name.len()));
    for name in names {
        take_out(&mut text, &format!("{name}s"));
        take_out(&mut text, name);
    }
    let mut words: Vec<(u8, &str)> = MECHANICS
        .iter()
        .flat_map(|(complexity, words)| words.iter().map(|word| (*complexity, *word)))
        .collect();
    words.sort_by_key(|(_, word)| std::cmp::Reverse(word.len()));
    for (complexity, word) in words {
        if take_out(&mut text, word) {
            needs.insert(word.to_string(), complexity);
        }
    }
    let unplaced = text
        .split(|letter: char| !letter.is_ascii_alphabetic() && letter != '\'')
        .filter(|word| word.starts_with(|first: char| first.is_ascii_uppercase()))
        .find(|word| !PLAIN.contains(word));
    match unplaced {
        Some(word) => Err(format!("{} ({}): \"{word}\" has no level in {:?}", card.name, card.id, face.text)),
        None => Ok(needs),
    }
}

/// What the engine's rare rolls may make of `card` where they are rolled, which neither its text nor its `refs`
/// says (R8190003, R8566018).
fn rarely(card: &CardDef) -> Option<&'static str> {
    if card.id == RUSH_TOKEN_DEF_ID {
        return Some("GIGA");
    }
    card.tags.contains(&Tag::DroneCore).then_some("Drone Core XXX")
}

/// The mechanics `def_id` needs that `rules` leaves out, the cards it makes included.
fn left_out_by(rules: &LevelRules, def_id: &str) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for card in closure(def_id) {
        if is_backrow_type(card.type_) && !rules.permanents {
            found.push(format!("{}: a {:?}", card.name, card.type_));
        }
        if let Some(rare) = rarely(card).filter(|_| rules.rare_rolls && rules.complexity < LEVEL_MOST) {
            found.push(format!("{}: rarely {rare}", card.name));
        }
        for radiant in [false, true] {
            // A level without Radiant shows one face alone.
            if radiant && !rules.radiant {
                continue;
            }
            for (word, least) in face_needs(card, radiant)? {
                if least > rules.complexity {
                    found.push(format!("{}: {word}, level {least}", card.name));
                }
            }
        }
    }
    Ok(found)
}

/// Every card a game at `rules` starts from: its shop's, its starting deck's and its rewards'.
fn cards_of(rules: &LevelRules) -> Vec<&'static str> {
    let fixed = RESOURCE_PILES.iter().chain(VALOR_PILES).map(|row| row.def_id);
    let prophets = PROPHET_POOL.iter().filter(|_| rules.prophet).map(|row| row.def_id);
    let prizes = JLARDS_GLORY_PRIZES.iter().copied().filter(|_| rules.glory);
    draft_pool(rules.complexity)
        .into_iter()
        .chain(fixed)
        .chain(prophets)
        .chain(prizes)
        .chain([JLARDS_COPPER_DEF_ID, rules.starter, COIN, PIG])
        .collect()
}

#[test]
fn r10807000_no_card_needs_a_mechanic_its_level_leaves_out() {
    let mut wrong: Vec<String> = Vec::new();
    for rules in LEVELS.iter().filter(|rules| rules.complexity < LEVEL_MOST) {
        for def_id in cards_of(rules) {
            match left_out_by(rules, def_id) {
                Ok(found) if found.is_empty() => {}
                Ok(found) => wrong.push(format!("level {}: {def_id} needs {found:?}", rules.complexity)),
                Err(unplaced) => wrong.push(unplaced),
            }
        }
    }
    assert!(wrong.is_empty(), "{} of them:\n{}", wrong.len(), wrong.join("\n"));
}

/// The test above can fail: a doctored row, a made card, and a word it was never told of.
#[test]
fn r10807000_a_card_on_too_low_a_level_is_caught() {
    let one = rules_of(1);
    let needs = |def_id: &str| left_out_by(one, def_id).expect("every word is placed");
    assert!(needs("jlorejlards-008").iter().any(|found| found.contains("Invoke")), "Novice Acolyte");
    assert!(needs("jlorejlards-036").iter().any(|found| found.contains("Trap")), "Ambush Bid");
    assert!(needs("jlorejlards-034").iter().any(|found| found.contains("Reborn")), "Tilted Towers");
    let mut made = def("jlorejlards-030").clone();
    made.base.text = "Cry: Add a random Spell to your hand.".to_string();
    assert_eq!(face_needs(&made, false).expect("placed")[FROM_THE_CATALOG], LEVEL_MOST);
    made.base.text = "Cry: Nerf a card in your hand.".to_string();
    let nerfed = face_needs(&made, false).expect("placed");
    assert_eq!([nerfed["Fragile"], nerfed["Crater"], nerfed["Unlucky"]], [2, LEVEL_MOST, LEVEL_MOST]);
    made.base.text = "Cry: Zorble a Unit.".to_string();
    assert!(face_needs(&made, false).expect_err("no level").contains("Zorble"));
    // What its Buff can give, and not only the word.
    let juicer = left_out_by(rules_of(2), JOON_JUICER).expect("every word is placed");
    assert!(juicer.iter().any(|found| found.contains("Flashback")), "{juicer:?}");
    // And what the engine's rare rolls would make, were they rolled there.
    let rolled = LevelRules { rare_rolls: true, ..*rules_of(2) };
    for (def_id, rare) in [(ME_AND_MR_TOKEN, "GIGA"), (DRONE_CORE_III, "Drone Core XXX")] {
        let found = left_out_by(&rolled, def_id).expect("every word is placed");
        assert!(found.iter().any(|found| found.contains(rare)), "{def_id}: {found:?}");
    }
}

/// `act` at `complexity`, with the next card made one whose GIGA roll hits: the Rush Tokens on P1's board.
fn rush_tokens(complexity: u8, setup: Value, act: fn(&mut Scenario)) -> Vec<CardInstance> {
    let mut s = scenario(setup);
    s.jlards_at(complexity);
    let seed = s.state().seed.clone();
    let hits =
        |id: &u32| rare_side_roll(&seed, GIGA_RUSH_STREAM, &id.to_string(), GIGA_RUSH_ODDS_DENOMINATOR);
    s.state_mut().next_id = (s.state().next_id..u32::MAX).find(hits).expect("an id");
    act(&mut s);
    let units = s.state().players[P1].units.iter().flatten().flatten();
    units.filter(|card| card.def_id == RUSH_TOKEN_DEF_ID).cloned().collect()
}

#[test]
fn r10807000_a_rush_token_is_giga_at_level_4_alone() {
    for rules in LEVELS {
        let played =
            rush_tokens(rules.complexity, json!({ "p1": { "hand": [ME_AND_MR_TOKEN], "mana": 10 } }), |s| {
                s.play(ME_AND_MR_TOKEN, json!({}));
            });
        let ended = rush_tokens(rules.complexity, json!({ "p1": { "field": [RUSH_TOKEN_BOSS] } }), |s| {
            s.end_turn();
        });
        for tokens in [played, ended] {
            assert!(!tokens.is_empty(), "PREMISE: a Rush Token lands");
            let giga = tokens.iter().any(is_giga);
            assert_eq!(giga, rules.complexity == LEVEL_MOST, "level {}: {tokens:?}", rules.complexity);
        }
    }
}

#[test]
fn r10807000_a_drone_core_becomes_drone_core_xxx_at_level_4_alone() {
    for rules in LEVELS {
        let mut s = scenario(json!({ "p1": { "hand": [DRONE_CORE_III] } }));
        s.jlards_at(rules.complexity);
        let mut core = s.card(DRONE_CORE_III).clone();
        let state = s.state_mut();
        state.players[P1].hand.clear();
        core.zone = Zone::Gone { player: P1 };
        let key = format!("{}:{}", core.id, state.rng_cursor);
        state.seed = (0..20 * DRONE_CORE_XXX_ODDS_DENOMINATOR)
            .map(|n| format!("r10807000-xxx-{n}"))
            .find(|seed| rare_side_roll(seed, DRONE_CORE_XXX_STREAM, &key, DRONE_CORE_XXX_ODDS_DENOMINATOR))
            .expect("some seed hits");
        let mut events = Vec::new();
        let mut rng = Rng::new(&state.seed, state.rng_cursor);
        jackioh_engine::draw::add_to_hand(&mut EngineSink::new(state, &mut events, &mut rng), &mut core);
        let wanted = if rules.complexity == LEVEL_MOST { DRONE_CORE_XXX_DEF_ID } else { DRONE_CORE_III };
        assert_eq!(s.hand(P1)[0].def_id, wanted, "level {}", rules.complexity);
    }
}

/// The keywords `card` has now that `rules` leaves out, or that no level has. What Defense Position gives is the
/// board's own at every level (§4.1), so a Unit is read as it stands in Attack Position.
fn keywords_left_out(state: &GameState, rules: &LevelRules, card: &CardInstance) -> Vec<&'static str> {
    let held = if in_units_row_or_standing(state, card) {
        unit_view(state, &CardInstance { position: Some(Position::Atk), ..card.clone() }).keywords
    } else {
        card_keywords(state, card)
    };
    let names = held.iter().map(|keyword| keyword.kind().as_str());
    names.filter(|name| level_of(name).is_none_or(|least| least > rules.complexity)).collect()
}

/// Enough for each keyword a Buff or a Nerf can give to come up.
const TUNES: usize = 300;

/// `def_id` beside a plain Unit, each of `TUNES` seeds ending a turn: what both boards were given that `rules`
/// leaves out, and every keyword seen.
fn given_in_play(rules: &LevelRules, def_id: &str) -> (BTreeSet<&'static str>, BTreeSet<&'static str>) {
    let (mut wrong, mut seen) = (BTreeSet::new(), BTreeSet::new());
    for seed in 0..TUNES {
        let mut s = scenario(json!({
            "seed": format!("tune-{seed}"),
            "p1": { "field": [def_id, "core-011"] },
        }));
        s.jlards_at(rules.complexity);
        s.end_turn();
        for card in s.state().players[P1].units.iter().flatten().flatten() {
            wrong.extend(keywords_left_out(s.state(), rules, card));
            seen.extend(unit_view(s.state(), card).keywords.iter().map(|keyword| keyword.kind().as_str()));
        }
    }
    (wrong, seen)
}

#[test]
fn r10807000_a_buff_or_nerf_gives_only_its_levels_keywords() {
    let (wrong, seen) = given_in_play(rules_of(2), NGMI_JOE);
    assert!(wrong.is_empty() && seen.contains("Fragile"), "NGMI Joe: {wrong:?} of {seen:?}");
    let (wrong, seen) = given_in_play(rules_of(LEVEL_RADIANT), JOON_JUICER);
    assert!(wrong.is_empty() && seen.contains("Flashback"), "Joon Juicer: {wrong:?} of {seen:?}");
    // And so it is no card of level 2.
    assert!(given_in_play(rules_of(2), JOON_JUICER).0.contains("Flashback"));
    assert_eq!([draft_level_of(NGMI_JOE), draft_level_of(JOON_JUICER)], [2, LEVEL_RADIANT]);
}

#[test]
fn r10807000_each_level_holds_the_ones_below_and_level_4_is_the_whole_mode() {
    let pool = |complexity: u8| draft_pool(complexity).into_iter().collect::<BTreeSet<_>>();
    let levels: Vec<u8> = LEVELS.iter().map(|rules| rules.complexity).collect();
    assert_eq!(levels, [1, 2, 3, 4]);
    for pair in LEVELS.windows(2) {
        let (low, high) = (pair[0], pair[1]);
        let lost: Vec<_> = pool(low.complexity)
            .difference(&pool(high.complexity))
            .copied()
            .filter(|def_id| *def_id != JLARDS_DRAFT_MYTHIC_DEF_ID)
            .collect();
        assert!(lost.is_empty(), "level {} loses {lost:?}", high.complexity);
        assert!(pool(low.complexity).len() < pool(high.complexity).len(), "level {} adds", high.complexity);
        for has in [
            |rules: &LevelRules| rules.permanents,
            |rules: &LevelRules| rules.glory,
            |rules: &LevelRules| rules.radiant,
            |rules: &LevelRules| rules.prophet,
            |rules: &LevelRules| rules.chaos,
            |rules: &LevelRules| rules.rare_rolls,
        ] {
            assert!(!has(&low) || has(&high), "level {} drops a mechanic", high.complexity);
        }
    }
    assert_eq!(draft_pool(LEVEL_MOST), DRAFT_POOL, "in the same order, which the deal shuffles");
    // Its lower home is a draft pile, and level 4's a Prophet pile.
    assert!(PROPHET_POOL.iter().any(|row| row.def_id == JLARDS_DRAFT_MYTHIC_DEF_ID));
    // Every starter below level 4 is a card level 4 deals too.
    for rules in LEVELS.iter().filter(|rules| !rules.prophet) {
        assert!(DRAFT_POOL.contains(&rules.starter));
    }
    assert!(DRAFT_POOL.iter().all(|def_id| (1..=LEVEL_MOST).contains(&draft_level_of(def_id))));
}

#[test]
fn r10807000_level_1_has_a_card_for_every_deck_building_mechanic() {
    /// What the mechanic is, and the words of a card that has it, all of them on one face.
    const DECK_BUILDING: &[(&str, &[&str])] = &[
        ("Resources", &["Gain", "mana"]),
        ("gaining Valor", &["Gain", "Valor"]),
        ("stealing Valor", &["Steal", "Valor"]),
        ("extra Buys", &["Gain", "Buy"]),
        ("a cheaper next purchase", &["The next card you buy this turn costs", "less"]),
        ("a purchase to the hand", &["The next card you buy this turn goes to your hand"]),
        ("drawing", &["Draw"]),
        ("exiling your own cards", &["Exile a card in your hand"]),
        ("upgrading Resources", &["ransform", "Copper", "in your graveyard", "Silver"]),
        ("putting cards into your graveyard", &["Put a", "into your graveyard"]),
        ("putting cards on top of the deck", &["from your graveyard on top of your deck"]),
        ("taking copies from a pile", &["Choose a draft pile", "Take"]),
        ("Locking piles", &["Lock a draft pile"]),
        ("giving Cursed Pigs", &["Cursed Pig", "opponent's graveyard"]),
    ];
    let texts: Vec<&str> = draft_pool(1).into_iter().map(|def_id| def(def_id).base.text.as_str()).collect();
    for (mechanic, words) in DECK_BUILDING {
        assert!(
            texts.iter().any(|text| words.iter().all(|word| text.contains(word))),
            "no level 1 card has {mechanic}"
        );
    }
}

#[test]
fn r10807000_every_level_has_every_rarity() {
    for rules in LEVELS {
        let prophets = PROPHET_POOL.iter().filter(|_| rules.prophet).map(|row| row.def_id);
        let rarities: BTreeSet<String> = draft_pool(rules.complexity)
            .into_iter()
            .chain(prophets)
            .map(|def_id| format!("{:?}", def(def_id).rarity))
            .collect();
        for rarity in ["Common", "Rare", "Epic", "Legendary", "Mythic"] {
            assert!(rarities.contains(rarity), "level {} has no {rarity}", rules.complexity);
        }
    }
}

/// Enough that every card of a level's pool is in one.
const SHOPS: usize = 2_000;

#[test]
fn r10807000_every_shop_of_every_level_is_full() {
    jackioh_cards::register_all();
    // Level 4's is `r10373001_every_shop_keeps_the_dealing_rules`.
    for rules in LEVELS.iter().filter(|rules| !rules.prophet) {
        let level = rules.complexity;
        let pool = draft_pool(level);
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for shop in 0..SHOPS {
            let state = create_game(&options_at(&format!("shop-{shop}"), level));
            let of_kind = |kind: PileKind| piles(&state).iter().filter(move |pile| pile.kind == kind);
            assert_eq!(of_kind(PileKind::Resource).count(), RESOURCE_PILES.len());
            assert_eq!(of_kind(PileKind::Valor).count(), VALOR_PILES.len());
            assert_eq!(
                of_kind(PileKind::Prophet).count(),
                0,
                "JLARDS_PROPHET_PILES is {JLARDS_PROPHET_PILES}"
            );
            let cards: Vec<&CardDef> = of_kind(PileKind::Draft).map(|pile| def(&pile.def_id)).collect();
            let named: Vec<&str> = cards.iter().map(|card| card.id.as_str()).collect();
            let count = |wanted: &dyn Fn(&CardDef) -> bool| cards.iter().filter(|card| wanted(card)).count();
            let band = |band: Band| count(&|card| band_of(draft_price_of(card)) == band);
            assert_eq!(cards.len(), JLARDS_DRAFT_PILES, "level {level}, shop {shop}");
            assert_eq!(
                [band(Band::Cheap), band(Band::Middling), band(Band::Dear)],
                [4, 4, 2],
                "level {level}, shop {shop}: {named:?}"
            );
            assert!(count(&|card| card.type_ == CardType::Unit) >= JLARDS_DRAFT_UNIT_MIN, "{named:?}");
            assert!(count(&|card| card.type_ == CardType::Spell) >= JLARDS_DRAFT_SPELL_MIN, "{named:?}");
            assert!(count(&|card| card.set == SetName::JloreJlards) >= JLARDS_DRAFT_OWN_MIN, "{named:?}");
            let permanents = count(&|card| is_backrow_type(card.type_));
            assert!(permanents >= JLARDS_DRAFT_PERMANENT_MIN * usize::from(rules.permanents), "{named:?}");
            assert!(named.iter().all(|def_id| pool.contains(def_id)), "level {level}: {named:?}");
            for pile in of_kind(PileKind::Draft).filter(|pile| pile.def_id == JLARDS_DRAFT_MYTHIC_DEF_ID) {
                assert_eq!((pile.price, pile.left), (JLARDS_DRAFT_MYTHIC_PRICE, 3));
            }
            seen.extend(named.into_iter().map(str::to_string));
        }
        assert_eq!(seen.len(), pool.len(), "level {level}: some card of its pool was never dealt");
    }
}

#[test]
fn r10807000_both_decks_start_from_the_levels_cards() {
    for rules in LEVELS {
        let state = create_game(&options_at("decks", rules.complexity));
        for seat in PLAYER_IDS {
            let own = owned_cards_of(&state, seat);
            let count = |def_id: &str| own.iter().filter(|card| card.def_id == def_id).count();
            assert_eq!(
                (count(JLARDS_COPPER_DEF_ID), count(rules.starter)),
                (JLARDS_STARTING_COPPERS, JLARDS_STARTING_OTHERS)
            );
        }
        assert_eq!(starting_deck(rules.complexity).len(), JLARDS_STARTING_COPPERS + JLARDS_STARTING_OTHERS);
    }
    let refused = |complexity: u8| {
        let options = options_at("refused", complexity);
        std::panic::catch_unwind(|| create_game(&options)).is_err()
    };
    assert!(refused(0) && refused(5) && !refused(1), "no level but 1 to 4");
}

#[test]
fn r10807000_a_left_out_mechanic_is_absent_from_the_view() {
    for rules in LEVELS {
        let mut s = scenario(json!({ "p1": { "mana": 10 } }));
        s.jlards_at(rules.complexity);
        for seat in PLAYER_IDS {
            let view = serde_json::to_value(view_for(s.state(), seat)).expect("a view");
            let mode = &view["jlards"];
            let named = (rules.complexity != LEVEL_MOST).then_some(u64::from(rules.complexity));
            assert_eq!(
                mode["complexity"].as_u64(),
                named,
                "level 4's view is the one from before the levels"
            );
            let text = mode.to_string();
            for (has, words) in [
                (rules.radiant, "\"radiantPrice\""),
                (rules.prophet, "\"prophet\":"),
                (rules.prophet, "\"kind\":\"prophet\""),
            ] {
                assert_eq!(text.contains(words), has, "level {}: {words}", rules.complexity);
            }
            assert_eq!(rules.glory, mode["thresholds"].as_array().is_some_and(|owed| !owed.is_empty()));
            if !rules.radiant {
                assert!(!text.contains("radiantReason") && !text.contains("\"buy\",\"radiant\":true"));
            }
        }
        let radiant = legal_actions(s.state(), P1)
            .iter()
            .any(|action| matches!(action, ActionBody::Buy { radiant: Some(true), .. }));
        assert_eq!(radiant, rules.radiant, "level {}", rules.complexity);
        assert_eq!(why_buy_refused(s.state(), P1, "jlorejlards-002", true).is_ok(), rules.radiant);
        assert!(why_buy_refused(s.state(), P1, "jlorejlards-002", false).is_ok());
    }
}

/// A turn begun at `valor`, with every reward below it but the last paid.
fn rewarded(complexity: u8, place: usize) -> Scenario {
    let valor = JLARDS_GLORY_THRESHOLDS[place];
    let mut s = scenario(json!({ "p1": { "library": [TIX, SPELL, SPELL, SPELL, SPELL], "hand": [] } }));
    s.jlards_at(complexity);
    s.set_valor(P1, valor - 1, 0);
    let side = &mut s.state_mut().jlards.as_mut().expect("the mode").sides[P1];
    (side.glory, side.glory_paid) = (place as i32, place as i32);
    s.end_turn().end_turn();
    s
}

#[test]
fn r10807000_glory_pays_what_the_level_has() {
    for (place, threshold) in JLARDS_GLORY_THRESHOLDS.iter().enumerate() {
        let s = rewarded(1, place);
        let side = &s.state().jlards.as_ref().expect("the mode").sides[P1];
        assert!(side.valor >= *threshold && s.state().pending.is_none());
        assert_eq!((side.glory as usize, side.glory_paid as usize), (place, place), "none is reached");
    }
    for complexity in [2, 3, LEVEL_MOST] {
        let pool = draft_pool(complexity);
        assert!(rewarded(complexity, 0).prompt_modes().iter().all(|option| pool.contains(&option.as_str())));
        for place in [1, 2] {
            let last = place == 2;
            let mut s = rewarded(complexity, place);
            let modes = s.prompt_modes();
            let chaos = modes.iter().any(|option| option == "callsToChaos");
            assert_eq!(chaos, last && rules_of(complexity).chaos, "level {complexity}, reward {place}");
            assert_eq!(modes[..2], *JLARDS_GLORY_PRIZES);
            s.answer(json!([modes[0].as_str()]));
            let hand = s.hand("p1");
            let prize = hand.iter().find(|card| card.def_id == modes[0]).expect("in hand");
            assert_eq!(prize.radiant, last && rules_of(complexity).radiant, "level {complexity}");
        }
    }
}

/// Games of a pull request's run, at each level.
const GAMES: usize = 12;

/// Below level 4.
fn check_cards(state: &GameState, rules: &LevelRules, held: &BTreeSet<&str>) {
    for seat in PLAYER_IDS {
        for card in owned_cards_of(state, seat).into_iter().chain(&state.players[seat].exile) {
            let level = rules.complexity;
            assert!(held.contains(card.def_id.as_str()), "level {level} holds {}", card.def_id);
            assert!(rules.radiant || !card.radiant, "level {level} holds a Radiant {}", card.def_id);
            assert!(!is_giga(card), "level {level} holds a GIGA {}", card.def_id);
            let gained = keywords_left_out(state, rules, card);
            assert!(gained.is_empty(), "level {level}: {} has {gained:?}", card.def_id);
        }
        assert!(rules.prophet || prophet_of(state, seat) == 0);
    }
}

#[test]
fn r10807000_random_games_hold_only_their_levels_cards_and_replay() {
    jackioh_cards::register_all();
    for rules in LEVELS.iter().filter(|rules| rules.complexity < LEVEL_MOST) {
        let held: BTreeSet<&str> =
            cards_of(rules).into_iter().flat_map(closure).map(|card| card.id.as_str()).collect();
        for seed in 0..GAMES {
            // `played_at` folds the log and compares the hashes.
            let end = played_at(seed, rules.complexity, &|state| check_cards(state, rules, &held));
            assert_eq!(end.jlards.expect("the mode").complexity, rules.complexity);
        }
    }
    // Level 4's games are `s19_random_games_end_and_replay_to_the_same_hash`.
    assert_eq!(LEVEL_RADIANT, LEVELS.iter().find(|rules| rules.radiant).expect("a level").complexity);
}
