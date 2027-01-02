//! §18.15: Battlegrounds puzzles.

use jackioh_engine::wire::{Keyword, Winner};

use super::combat::run_combat;
use super::content::{BgContent, BgEffect, BgSelect, BgWho, bg_content};
use super::puzzle::{SOLVER, Turn};
use super::shop::{price_of, stats_of, tier_up_price};
use super::testing::assert_whole;
use super::{
    BgAction, BgFightView, BgPhase, BgPuzzle, BgPuzzleCard, BgPuzzleFind, BgPuzzleGoal, BgPuzzleOffer,
    BgPuzzlePosition, BgPuzzleShop, BgPuzzleSide, BgPuzzleVerdict, BgState, bg_puzzle_fight, bg_puzzle_judge,
    bg_puzzle_seeds, bg_puzzle_table, bg_puzzle_turn, bg_puzzle_version, bg_view,
};
use crate::config::{
    BG_ACTIONS_MAX, BG_HAND_MAX, BG_HERO_HEALTH, BG_LANES, BG_PUZZLE_FIGHTS, BG_PUZZLE_NUMBER_MAX,
    BG_ROUNDS_MAX, BG_TIER_MAX,
};

/// A hero with a certain power and nothing in combat.
pub(super) const HERO: &str = "bg-hero-mr-vanilla";
/// Units with no text, by strength.
pub(super) const WHELP: &str = "bg-a-wee-whelp";
pub(super) const OGRE: &str = "bg-boulder-fist-ogre";
pub(super) const KRUL: &str = "bg-krul";
pub(super) const GARGANTUAR: &str = "bg-gargantuar";
pub(super) const WOLF: &str = "bg-direwolf";
pub(super) const COIN: &str = "bg-the-coin";
pub(super) const TRAP: &str = "bg-plagiarized-false-positive";

pub(super) fn content() -> BgContent {
    jackioh_cards::register_all();
    bg_content()
}

pub(super) fn card(id: &str) -> BgPuzzleCard {
    BgPuzzleCard {
        id: id.into(),
        ..BgPuzzleCard::default()
    }
}

fn radiant(id: &str) -> BgPuzzleCard {
    BgPuzzleCard {
        radiant: true,
        ..card(id)
    }
}

/// Cards on lanes 1 and on.
pub(super) fn row(cards: &[&str]) -> Vec<Option<BgPuzzleCard>> {
    let mut row: Vec<Option<BgPuzzleCard>> = cards.iter().map(|id| Some(card(id))).collect();
    row.resize(BG_LANES, None);
    row
}

pub(super) fn side(tier: i32, board: &[&str]) -> BgPuzzleSide {
    BgPuzzleSide {
        tier,
        health: BG_HERO_HEALTH,
        hero: HERO.into(),
        board: row(board),
        backrow: row(&[]),
        ..BgPuzzleSide::default()
    }
}

pub(super) fn shop(units: &[&str]) -> BgPuzzleShop {
    let offer = |id: &&str| BgPuzzleOffer {
        id: (*id).into(),
        ..BgPuzzleOffer::default()
    };
    BgPuzzleShop {
        units: units.iter().map(offer).collect(),
        ..BgPuzzleShop::default()
    }
}

/// Round 6, 10 gold, a Tier 2 tavern: an Ogre against a Whelp.
pub(super) fn position() -> BgPuzzlePosition {
    BgPuzzlePosition {
        round: 6,
        gold: 10,
        solver: side(2, &[OGRE]),
        enemy: side(1, &[WHELP]),
        shop: shop(&[WHELP]),
        ..BgPuzzlePosition::default()
    }
}

pub(super) fn puzzle_on(content: &BgContent, position: BgPuzzlePosition, goal: BgPuzzleGoal) -> BgPuzzle {
    BgPuzzle {
        version: bg_puzzle_version(content),
        position,
        goal,
        seeds: bg_puzzle_seeds("test").into_iter().take(12).collect(),
    }
}

fn turn(content: &BgContent, position: &BgPuzzlePosition, log: &[BgAction]) -> Result<BgState, String> {
    let puzzle = puzzle_on(content, position.clone(), BgPuzzleGoal::Win);
    let state = bg_puzzle_turn(&puzzle, log, content)?;
    assert_whole(&state, content);
    Ok(state)
}

fn judge(
    content: &BgContent,
    position: &BgPuzzlePosition,
    goal: BgPuzzleGoal,
    log: &[BgAction],
) -> BgPuzzleVerdict {
    let puzzle = puzzle_on(content, position.clone(), goal);
    let verdict = bg_puzzle_judge(&puzzle, log, content).expect("a verdict");
    assert_eq!(verdict.fights, puzzle.seeds.len());
    assert_eq!(verdict.solved, verdict.met == verdict.fights);
    assert_eq!(verdict.solved, verdict.missed.is_none());
    verdict
}

pub(super) fn play(uid: u32, lane: i32) -> BgAction {
    BgAction::Play {
        uid,
        lane: Some(lane),
        target: None,
    }
}

const REFRESH: BgAction = BgAction::Refresh { round: 6 };

/// The uid of the only card called `id` in the solver's shop, hand or find.
fn uid(state: &BgState, id: &str) -> u32 {
    let own = &state.seats[SOLVER];
    let found = own.finds.iter().flat_map(|find| &find.options);
    let shown = own.shop.units.iter().chain(&own.shop.spell);
    let shown = shown.chain(&own.shop.backrow).chain(&own.hand).chain(found);
    let uids: Vec<u32> = shown.filter(|card| card.id == id).map(|card| card.uid).collect();
    assert_eq!(uids.len(), 1, "{id}");
    uids[0]
}

fn shown(state: &BgState) -> Vec<&str> {
    let units = &state.seats[SOLVER].shop.units;
    units.iter().map(|unit| unit.id.as_str()).collect()
}

fn in_hand(state: &BgState) -> Vec<&str> {
    let hand = &state.seats[SOLVER].hand;
    hand.iter().map(|card| card.id.as_str()).collect()
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "a row for each refusal, with the sentence it gives"
)]
fn r9971000_a_position_the_mode_could_not_hold_is_refused() {
    type Edit = fn(&mut BgPuzzlePosition);
    let content = content();
    let cases: Vec<(Edit, &str)> = vec![
        (|p| p.hand = vec![card("bg-nobody")], "No card is bg-nobody."),
        (
            |p| p.shop = shop(&["bg-nobody"]),
            "No shop shows bg-nobody there.",
        ),
        (
            |p| p.shop.spell = Some(OGRE.into()),
            "No shop shows bg-boulder-fist-ogre there.",
        ),
        (
            |p| p.shop.backrow = Some(COIN.into()),
            "No shop shows bg-the-coin there.",
        ),
        (
            |p| p.shop = shop(&["bg-sheep-token"]),
            "is a Token, which no shop shows.",
        ),
        (|p| p.shop = shop(&[WHELP; 5]), "This shop shows 4 Units at most."),
        (
            |p| p.shop = shop(&[KRUL]),
            "is of Tier 5, above what this shop shows.",
        ),
        (
            |p| p.shop.spell = Some("bg-new-wraps".into()),
            "is of Tier 3, above what this shop shows.",
        ),
        (
            |p| p.shop.backrow = Some("bg-tesla".into()),
            "is of Tier 3, above what this shop shows.",
        ),
        (
            |p| p.refreshes = vec![shop(&[WOLF])],
            "is of Tier 3, above what this shop shows.",
        ),
        (
            |p| p.shop.units[0].attack = 1,
            "The Attack a shop's Unit gained is 1: it goes from 0 to 0.",
        ),
        (
            |p| p.shop.units[0].health = 1,
            "The Health a shop's Unit gained is 1: it goes from 0 to 0.",
        ),
        (
            |p| p.shop.units[0].less = 1,
            "What a shop's Unit costs less is 1: it goes from 0 to 0.",
        ),
        (
            |p| p.hand = vec![card(COIN); BG_HAND_MAX + 1],
            "A hand holds 10 cards at most.",
        ),
        (|p| p.solver.board[1] = Some(card(TRAP)), "It does not go there."),
        (
            |p| p.solver.backrow[0] = Some(card(COIN)),
            "It does not go there.",
        ),
        (
            |p| p.solver.backrow[2] = Some(card(TRAP)),
            "That backrow slot opens at a higher tavern tier.",
        ),
        (
            |p| p.enemy.backrow[1] = Some(card("bg-paragon-x")),
            "That backrow slot opens at a higher tavern tier.",
        ),
        (
            |p| p.solver.backrow[0] = Some(card(OGRE)),
            "Only a Unit with Flexible or Flying can stand in the backrow.",
        ),
        (
            |p| {
                p.solver.tier = 4;
                p.solver.backrow = row(&["bg-paragon-x", "bg-paragon-x", "bg-paragon-x"]);
            },
            "Only 2 Units fit in your backrow.",
        ),
        (
            |p| p.solver.backrow = row(&[TRAP, TRAP]),
            "is already set: one of each Trap at a time.",
        ),
        (
            |p| p.solver.board = row(&[OGRE; 3]),
            "fuse: write the Radiant one.",
        ),
        (
            |p| p.enemy.board = row(&[OGRE; 3]),
            "fuse: write the Radiant one.",
        ),
        (
            |p| {
                p.solver.augments = vec!["bg-aug-selective-breeding".into()];
                p.hand = vec![card(WHELP); 2];
            },
            "fuse: write the Radiant one.",
        ),
        (
            |p| p.refreshes = vec![shop(&[WHELP; 4]); 4],
            "This takes 18 copies of A Wee Whelp, and the pool has 16.",
        ),
        (
            |p| {
                p.solver.tier = BG_TIER_MAX;
                p.solver.board = vec![Some(radiant("bg-blackclaw")); BG_LANES];
            },
            "This takes 15 copies of Blackclaw, and the pool has 7.",
        ),
        (
            |p| p.hand = vec![with_keywords(OGRE, Keyword::Lifesteal)],
            "Battlegrounds has no Lifesteal.",
        ),
        (
            |p| p.hand = vec![with_keywords(OGRE, Keyword::Stack)],
            "Battlegrounds has no Stack.",
        ),
        (
            |p| p.hand = vec![with_keywords(OGRE, Keyword::Armor { n: 0 })],
            "Armor is 0: it goes from 1 to 999.",
        ),
        (
            |p| p.hand = vec![with_keywords(COIN, Keyword::Taunt)],
            "only a Unit is Radiant or gains anything.",
        ),
        (
            |p| p.solver.backrow[0] = Some(radiant(TRAP)),
            "only a Unit is Radiant or gains anything.",
        ),
        (
            |p| {
                p.solver.board[0] = Some(BgPuzzleCard {
                    health: -6,
                    ..card(OGRE)
                })
            },
            "The Health a Unit gained is -6: it goes from 0 to 999.",
        ),
        (
            |p| {
                p.solver.board[0] = Some(BgPuzzleCard {
                    attack: BG_PUZZLE_NUMBER_MAX + 1,
                    ..card(OGRE)
                })
            },
            "The Attack a Unit gained is 1000: it goes from 0 to 999.",
        ),
        (
            |p| {
                p.solver.board[0] = Some(BgPuzzleCard {
                    find_tier: Some(3),
                    ..radiant(OGRE)
                })
            },
            "Only a copy still in hand has a find to give.",
        ),
        (
            |p| {
                p.hand = vec![BgPuzzleCard {
                    find_tier: Some(3),
                    ..card(OGRE)
                }]
            },
            "only a Radiant copy has a find to give.",
        ),
        (
            |p| {
                p.hand = vec![BgPuzzleCard {
                    find_tier: Some(4),
                    ..radiant(OGRE)
                }]
            },
            "The tier of a copy's find is 4: it goes from 2 to 3.",
        ),
        (
            |p| p.finds = vec![find(3, &[OGRE])],
            "A find of Tier 3 offers different Units of it",
        ),
        (
            |p| p.finds = vec![find(3, &[WOLF, WOLF])],
            "A find of Tier 3 offers different Units of it",
        ),
        (|p| p.finds = vec![find(3, &[])], "A find offers 1 to 3 Units."),
        (|p| p.round = 0, "The round is 0: it goes from 1 to 30."),
        (
            |p| p.round = BG_ROUNDS_MAX + 1,
            "The round is 31: it goes from 1 to 30.",
        ),
        (|p| p.gold = -1, "The gold is -1: it goes from 0 to 999."),
        (
            |p| p.spells_cast = -1,
            "The number of spells cast is -1: it goes from 0 to 999.",
        ),
        (
            |p| p.free_refreshes = -1,
            "The number of free refreshes is -1: it goes from 0 to 999.",
        ),
        (
            |p| p.tier_up_less = 6,
            "What the next tier costs less is 6: it goes from 0 to 5.",
        ),
        (|p| p.enemy.tier = 7, "A tavern tier is 7: it goes from 1 to 6."),
        (|p| p.solver.tier = 0, "A tavern tier is 0: it goes from 1 to 6."),
        (|p| p.solver.health = 0, "A hero's Health is 0: it goes from 1 to"),
        (
            |p| p.solver.armor = -1,
            "A hero's Armor is -1: it goes from 0 to 999.",
        ),
        (
            |p| p.wins = 6,
            "No rounds before this one leave those wins and that streak.",
        ),
        (
            |p| p.streak = i32::MIN,
            "No rounds before this one leave those wins and that streak.",
        ),
        (
            |p| p.streak = -6,
            "No rounds before this one leave those wins and that streak.",
        ),
        (
            |p| p.streak = 2,
            "No rounds before this one leave those wins and that streak.",
        ),
        (
            |p| (p.wins, p.streak) = (5, 3),
            "No rounds before this one leave those wins and that streak.",
        ),
        (
            |p| (p.wins, p.streak) = (5, 0),
            "No rounds before this one leave those wins and that streak.",
        ),
        (
            |p| (p.wins, p.streak) = (4, -2),
            "No rounds before this one leave those wins and that streak.",
        ),
        (
            |p| p.solver.hero = "bg-hero-nobody".into(),
            "No hero is bg-hero-nobody.",
        ),
        (
            |p| p.enemy.augments = vec!["bg-aug-nobody".into()],
            "No augment is bg-aug-nobody.",
        ),
        (
            |p| p.solver.augments = vec!["bg-aug-cull".into(); 2],
            "is held twice.",
        ),
        (
            |p| {
                p.solver.augments = ["bg-aug-cull", "bg-aug-extra-shelf", "bg-aug-handyman"]
                    .map(String::from)
                    .into()
            },
            "By round 6 nobody can have picked Handyman in that place.",
        ),
        (
            |p| p.solver.augments = vec!["bg-aug-unification-mandate".into()],
            "By round 6 nobody can have picked Unification Mandate in that place.",
        ),
        (
            |p| p.solver.board.truncate(4),
            "A board and a backrow have 5 places each.",
        ),
    ];
    assert!(turn(&content, &position(), &[]).is_ok());
    for (at, (edit, sentence)) in cases.into_iter().enumerate() {
        let mut position = position();
        edit(&mut position);
        let error = turn(&content, &position, &[]).expect_err(sentence);
        assert!(error.contains(sentence), "case {at}: {error} is not {sentence}");
    }
}

fn with_keywords(id: &str, keyword: Keyword) -> BgPuzzleCard {
    BgPuzzleCard {
        keywords: vec![keyword],
        ..card(id)
    }
}

fn find(tier: i32, options: &[&str]) -> BgPuzzleFind {
    BgPuzzleFind {
        tier,
        options: options.iter().map(|id| (*id).into()).collect(),
    }
}

/// A body the engine has no card for is a fault of the content, said before anyone plays.
#[test]
fn r9971000_a_warband_the_engine_will_not_start_is_refused() {
    let mut content = content();
    content.units.get_mut(OGRE).expect("the Ogre").def = "nobody".into();
    let error = turn(&content, &position(), &[]).expect_err("no such card");
    assert!(error.starts_with("These warbands cannot fight: "), "{error}");
}

#[test]
fn r9971000_a_goal_and_its_seeds_are_checked() {
    let content = content();
    let sound = puzzle_on(&content, position(), BgPuzzleGoal::Win);
    let nothing = BgPuzzleGoal::WinWithout {
        tier_up: false,
        refresh: false,
    };
    let goals = [
        BgPuzzleGoal::WinWith { units: 0 },
        BgPuzzleGoal::WinWith { units: 8 },
        nothing,
    ];
    let mut wrong: Vec<BgPuzzle> = goals
        .map(|goal| BgPuzzle {
            goal,
            ..sound.clone()
        })
        .into();
    let mut many = bg_puzzle_seeds("many");
    assert_eq!(many.len(), BG_PUZZLE_FIGHTS);
    many.push("one more".into());
    for seeds in [Vec::new(), vec!["twice".into(), "twice".into()], many] {
        wrong.push(BgPuzzle {
            seeds,
            ..sound.clone()
        });
    }
    for puzzle in wrong {
        assert!(
            bg_puzzle_turn(&puzzle, &[], &content).is_err(),
            "{:?}",
            puzzle.goal
        );
        assert!(
            bg_puzzle_judge(&puzzle, &[], &content).is_err(),
            "{:?}",
            puzzle.goal
        );
    }
}

#[test]
fn r9971000_a_position_stands_as_written() {
    let content = content();
    let mut position = position();
    position.solver.tier = 4;
    position.solver.armor = 3;
    position.solver.health = 17;
    position.solver.augments = vec!["bg-aug-all-in-on-red".into(), "bg-aug-the-usual".into()];
    position.solver.board[3] = Some(BgPuzzleCard {
        attack: 5,
        health: 2,
        keywords: vec![Keyword::Taunt, Keyword::Armor { n: 2 }],
        ..radiant(WOLF)
    });
    position.solver.backrow = vec![Some(card(TRAP)), None, Some(card("bg-paragon-x")), None, None];
    position.hand = vec![card(COIN), radiant(WHELP)];
    position.shop.units[0] = BgPuzzleOffer {
        id: WHELP.into(),
        attack: 1,
        health: 1,
        less: 1,
    };
    position.shop.spell = Some("bg-fortify".into());
    position.shop.backrow = Some("bg-mana-well".into());
    (position.wins, position.streak, position.tier_up_less) = (3, 2, 4);
    position.enemy.armor = 1;
    let state = turn(&content, &position, &[]).expect("a position the mode holds");

    let own = &state.seats[SOLVER];
    assert_eq!((state.round, state.phase, own.gold), (6, BgPhase::Shop, 10));
    assert_eq!((own.tier, own.health, own.armor), (4, 17, 3));
    assert_eq!((own.streak, own.results.len()), (2, 5));
    let wolf = own.board[3].as_ref().expect("on lane 4");
    assert_eq!(stats_of(&content, own, wolf), (2 * 4 + 5, 2 * 3 + 2));
    assert!(wolf.radiant && wolf.copies == 3);
    assert_eq!(wolf.keywords, [Keyword::Taunt, Keyword::Armor { n: 2 }]);
    let behind: Vec<Option<&str>> = own
        .backrow
        .iter()
        .map(|card| card.as_ref().map(|card| card.id.as_str()))
        .collect();
    assert_eq!(behind, [Some(TRAP), None, Some("bg-paragon-x"), None, None]);
    assert_eq!(in_hand(&state), [COIN, WHELP]);
    let whelp = &own.shop.units[0];
    assert_eq!(stats_of(&content, own, whelp), (3, 5));
    assert_eq!(price_of(&content, own, whelp), 2);
    assert_eq!(tier_up_price(&content, own), Some(10 - 4));
    // The view a player's screen reads shows it too, and keeps the enemy's board to itself.
    let view = bg_view(&state, &content, SOLVER);
    assert_eq!(view.own.shop.units.len(), 1);
    assert!(state.seats[1].fielded.is_some());
}

/// Whatever keyword the content gives, a position may write.
#[test]
fn r9971000_every_keyword_the_content_gives_is_the_modes() {
    let content = content();
    let rules = content
        .units
        .values()
        .flat_map(|unit| [unit.rules_of(false), unit.rules_of(true)])
        .chain(content.spells.values().map(|spell| spell.rules.as_slice()))
        .chain(content.heroes.values().map(|hero| hero.power.rules.as_slice()))
        .chain(content.augments.values().map(|augment| augment.rules.as_slice()));
    let mut given: Vec<Keyword> = Vec::new();
    for effect in rules.flatten().flat_map(|rule| &rule.effects) {
        if let BgEffect::Buff { keywords, .. } = effect {
            given.extend(keywords.iter().cloned());
        }
    }
    assert!(given.len() > 10);
    let mut position = position();
    for keyword in given {
        position.solver.board[0] = Some(with_keywords(OGRE, keyword.clone()));
        assert!(turn(&content, &position, &[]).is_ok(), "{keyword:?}");
    }
}

#[test]
fn r9971001_each_refresh_shows_the_offer_the_position_lists() {
    let content = content();
    let mut position = position();
    position.gold = 20;
    position.shop.spell = Some("bg-rain-check".into());
    let second = BgPuzzleShop {
        spell: Some(COIN.into()),
        backrow: Some(TRAP.into()),
        ..shop(&[OGRE, "bg-litter-runt"])
    };
    position.refreshes = vec![shop(&["bg-spikey-steven"]), second];

    let start = turn(&content, &position, &[]).expect("the position");
    let kept = start.seats[SOLVER].shop.units[0].uid;
    let check = uid(&start, "bg-rain-check");
    // The tavern going up deals no other shop, and a kept Unit stays beside what is listed.
    let mut log = vec![
        BgAction::TierUp { tier: 3 },
        BgAction::Buy { uid: check },
        BgAction::Play {
            uid: check,
            lane: None,
            target: Some(kept),
        },
        REFRESH,
    ];
    let first = turn(&content, &position, &log).expect("one refresh");
    assert_eq!(shown(&first), [WHELP, "bg-spikey-steven"]);
    assert_eq!(first.seats[SOLVER].shop.spell, None);
    log.push(REFRESH);
    let second = turn(&content, &position, &log).expect("two");
    assert_eq!(shown(&second), [WHELP, OGRE, "bg-litter-runt"]);
    let shop = &second.seats[SOLVER].shop;
    let beside = [&shop.spell, &shop.backrow].map(|card| card.as_ref().map(|card| card.id.as_str()));
    assert_eq!(beside, [Some(COIN), Some(TRAP)]);

    // A third is refused before it is paid for.
    let puzzle = puzzle_on(&content, position, BgPuzzleGoal::Win);
    let mut played = Turn::open(&puzzle, &content).expect("the position");
    for action in &log {
        played.step(|table| table.act(SOLVER, action)).expect("the log");
    }
    let before = played.state.clone();
    let refused = played.step(|table| table.act(SOLVER, &REFRESH));
    assert_eq!(refused, Err("This puzzle has no other shop to show.".into()));
    assert_eq!(played.state, before);
}

#[test]
fn r9971001_three_of_a_name_fuse_and_find_what_is_listed() {
    let content = content();
    let mut position = position();
    position.gold = 20;
    position.solver.board = row(&[OGRE, OGRE]);
    position.shop = shop(&[OGRE, WHELP]);
    position.hand = vec![card(WHELP); 2];
    position.finds = vec![find(4, &[GARGANTUAR]), find(3, &[WOLF, "bg-corpse-eater"])];
    let start = turn(&content, &position, &[]).expect("the position");
    let mut log = vec![BgAction::Buy {
        uid: uid(&start, OGRE),
    }];
    let fused = turn(&content, &position, &log).expect("a third Ogre");
    assert_eq!(in_hand(&fused), [WHELP, WHELP, OGRE]);
    log.push(play(uid(&fused, OGRE), 1));
    let found = turn(&content, &position, &log).expect("the Radiant Ogre");
    let own = &found.seats[SOLVER];
    assert!(own.board[0].as_ref().is_some_and(|card| card.radiant));
    let options: Vec<&str> = own.finds[0].options.iter().map(|card| card.id.as_str()).collect();
    // The next one of its own tier, whatever is listed before it.
    assert_eq!((own.finds.len(), options), (1, vec![WOLF, "bg-corpse-eater"]));
    log.push(BgAction::PickFind {
        uid: uid(&found, WOLF),
    });
    let picked = turn(&content, &position, &log).expect("the pick");
    assert_eq!(in_hand(&picked), [WHELP, WHELP, WOLF]);
    // With no other of Tier 3 listed, a second copy finds nothing.
    log.push(BgAction::Buy {
        uid: picked.seats[SOLVER].shop.units[0].uid,
    });
    let again = turn(&content, &position, &log).expect("a third Whelp");
    log.push(play(uid(&again, WHELP), 2));
    let nothing = turn(&content, &position, &log).expect("the Radiant Whelp");
    assert!(nothing.seats[SOLVER].finds.is_empty());
    assert_eq!(in_hand(&nothing), [WOLF]);
}

#[test]
fn r9971001_a_card_that_leaves_something_to_luck_is_not_dealt() {
    type Edit = fn(&mut BgPuzzlePosition);
    let content = content();
    let luck = |content: &BgContent, edit: Edit| {
        let mut position = position();
        edit(&mut position);
        turn(content, &position, &[]).err()
    };
    let refused = |content: &BgContent, edit: Edit, name: &str| {
        let sentence = format!("{name} leaves something in the shop to luck, which no puzzle does.");
        assert_eq!(luck(content, edit), Some(sentence));
    };
    let scarab = &content.units["bg-jewelosco-scarab"].name;
    refused(&content, |p| p.hand = vec![card("bg-jewelosco-scarab")], scarab);
    refused(
        &content,
        |p| p.solver.board[1] = Some(card("bg-jewelosco-scarab")),
        scarab,
    );
    refused(&content, |p| p.shop = shop(&["bg-jewelosco-scarab"]), scarab);
    refused(
        &content,
        |p| p.refreshes = vec![shop(&["bg-jewelosco-scarab"])],
        scarab,
    );
    let tug = &content.units["bg-salvage-tug"].name;
    refused(&content, |p| p.finds = vec![find(4, &["bg-salvage-tug"])], tug);
    let gary = &content.heroes["bg-hero-gary"].name;
    refused(&content, |p| p.solver.hero = "bg-hero-gary".into(), gary);
    let punch = &content.augments["bg-aug-punch-card"].name;
    refused(
        &content,
        |p| p.solver.augments = vec!["bg-aug-punch-card".into()],
        punch,
    );
    let buyer = &content.backrow["bg-frequent-buyer-card"].name;
    refused(
        &content,
        |p| p.solver.backrow[0] = Some(card("bg-frequent-buyer-card")),
        buyer,
    );

    // The enemy's shop is over: of its rules only those that build its warband still run.
    assert_eq!(luck(&content, |p| p.enemy.hero = "bg-hero-gary".into()), None);
    assert_eq!(
        luck(&content, |p| p.enemy.board[1] = Some(card("bg-jewelosco-scarab"))),
        None
    );
    // What rolls only once the fight is over never does in a puzzle.
    assert_eq!(
        luck(&content, |p| p.solver.augments = vec!["bg-aug-cull".into()]),
        None
    );
    assert_eq!(
        luck(&content, |p| p.solver.augments = vec!["bg-aug-sore-loser".into()]),
        None
    );

    // A card another one adds, one a spell picks from, the Radiant face alone, and the enemy's start of combat.
    let sheeple = |p: &mut BgPuzzlePosition| p.hand = vec![card("bg-sheeople")];
    let mut adds = content.clone();
    adds.units.get_mut("bg-sheep-token").expect("the Sheep").rules =
        content.units["bg-jewelosco-scarab"].rules.clone();
    refused(&adds, sheeple, &content.units["bg-sheep-token"].name);
    let mut casts = content.clone();
    casts
        .spells
        .get_mut("bg-volcanic-potion")
        .expect("the Potion")
        .rules = content.spells["bg-joggs-box"].rules.clone();
    let potion = &content.spells["bg-volcanic-potion"].name;
    refused(&casts, |p| p.solver.hero = "bg-hero-jazakus".into(), potion);
    let mut face = content.clone();
    face.units.get_mut(WHELP).expect("the Whelp").radiant_rules =
        Some(content.units["bg-jewelosco-scarab"].rules.clone());
    refused(&face, |_| {}, &content.units[WHELP].name);
    let mut rolls = content.clone();
    let guard = rolls
        .units
        .get_mut("bg-commander-of-the-guard")
        .expect("the Commander");
    for rule in &mut guard.rules {
        rule.effects = vec![BgEffect::MakeRadiant {
            to: BgSelect {
                who: BgWho::Board,
                filter: Default::default(),
                random: Some(1),
            },
        }];
    }
    let name = &content.units["bg-commander-of-the-guard"].name;
    refused(
        &rolls,
        |p| p.enemy.board[1] = Some(card("bg-commander-of-the-guard")),
        name,
    );
}

/// Every action worth trying from `state`: each place and each target, for what is held, shown or found.
fn moves(state: &BgState) -> Vec<BgAction> {
    let own = &state.seats[SOLVER];
    let round = state.round;
    let mut targets: Vec<Option<u32>> = vec![None];
    targets.extend(own.board.iter().flatten().map(|card| Some(card.uid)));
    targets.extend(own.shop.units.iter().map(|card| Some(card.uid)));
    let mut out = Vec::new();
    if let Some(find) = own.finds.first() {
        out.push(BgAction::PickFind {
            uid: find.options[0].uid,
        });
    }
    for card in &own.hand {
        for lane in std::iter::once(None).chain((1..=2 * BG_LANES as i32).map(Some)) {
            out.extend(targets.iter().map(|target| BgAction::Play {
                uid: card.uid,
                lane,
                target: *target,
            }));
        }
    }
    out.extend(targets.iter().map(|target| BgAction::HeroPower {
        round,
        target: *target,
    }));
    out.extend(own.shop.units.iter().map(|card| BgAction::Buy { uid: card.uid }));
    out.push(BgAction::TierUp { tier: own.tier + 1 });
    out.push(BgAction::Refresh { round });
    let sold = own.board.iter().flatten().last();
    out.extend(sold.map(|card| BgAction::Sell { uid: card.uid }));
    out
}

/// Plays whatever `position` lets it, each kind of action until none of it is left, then Submit; `false` where the
/// position leaves something to luck.
fn plays_with_no_draw(content: &BgContent, position: BgPuzzlePosition, what: &str) -> bool {
    let puzzle = puzzle_on(content, position, BgPuzzleGoal::Win);
    let mut turn = match Turn::open(&puzzle, content) {
        Ok(turn) => turn,
        Err(error) => {
            assert!(error.contains(" to luck"), "{what}: {error}");
            return false;
        }
    };
    for _ in 0..14 {
        let took = moves(&turn.state).into_iter().any(|action| {
            let answer = turn.step(|table| table.act(SOLVER, &action));
            let drew = answer.as_ref().err().filter(|error| error.contains(" to luck"));
            assert_eq!(drew, None, "{what}: {action:?}");
            answer.is_ok()
        });
        assert_whole(&turn.state, content);
        if !took {
            break;
        }
    }
    let closed = turn.step(|table| {
        table.close_shop(SOLVER);
        Ok(())
    });
    assert_eq!(closed, Ok(()), "{what}");
    true
}

#[test]
fn r9971001_no_entry_called_certain_ever_draws() {
    let content = content();
    let base = || {
        let mut position = position();
        (position.round, position.gold) = (12, 60);
        // Every tribe, a Cry to its left and room to play into.
        position.solver = side(5, &["bg-tatches-the-totem", "bg-personal-trainer", KRUL]);
        position.solver.backrow[0] = Some(card(TRAP));
        position.shop = shop(&[OGRE, WHELP]);
        position.refreshes = vec![shop(&["bg-litter-runt"]), shop(&["bg-spikey-steven"])];
        position.finds = vec![find(6, &["bg-the-kraken"])];
        position
    };
    let mut tried: Vec<(String, bool)> = Vec::new();
    let mut add = |id: &str, position| tried.push((id.into(), plays_with_no_draw(&content, position, id)));
    for id in content.units.keys() {
        let mut position = base();
        // One plain and one Radiant, whose find is listed.
        let fused = BgPuzzleCard {
            find_tier: Some(6),
            ..radiant(id)
        };
        position.hand = vec![card(id), fused];
        position
            .solver
            .board
            .retain(|held| held.as_ref().is_none_or(|held| held.id != *id));
        position.solver.board.resize(BG_LANES, None);
        add(id, position);
    }
    for id in content.spells.keys().chain(content.backrow.keys()) {
        let mut position = base();
        position.solver.backrow[0] = None;
        position.hand = vec![card(id), card(COIN)];
        add(id, position);
    }
    for id in content.heroes.keys() {
        let mut position = base();
        position.solver.hero.clone_from(id);
        add(id, position);
    }
    for id in content.augments.keys() {
        let mut position = base();
        position.solver.augments = vec![id.clone()];
        add(id, position);
    }
    let refused: Vec<&String> = tried.iter().filter(|(_, sure)| !sure).map(|(id, _)| id).collect();
    // The pool stays wide: about one entry in ten rolls.
    assert!(
        refused.len() * 6 < tried.len(),
        "{} of {}: {refused:?}",
        refused.len(),
        tried.len()
    );
    assert!(refused.iter().any(|id| *id == "bg-azoth"), "{refused:?}");
}

#[test]
fn r9971001_an_illegal_move_refuses_the_log() {
    let content = content();
    let mut position = position();
    position.gold = 3;
    position.shop = shop(&[WHELP, OGRE]);
    let start = turn(&content, &position, &[]).expect("the position");
    let bought = BgAction::Buy {
        uid: uid(&start, WHELP),
    };
    let too_dear = BgAction::Buy {
        uid: uid(&start, OGRE),
    };
    let ready = BgAction::Ready {
        round: 6,
        phase: BgPhase::Shop,
    };
    let no_move = "action 1: That is no move in a puzzle.";
    let cases = [
        (too_dear, "action 1: Not enough gold: this costs 3."),
        (
            BgAction::Buy { uid: 999 },
            "action 1: That card is not in your shop.",
        ),
        (
            BgAction::Refresh { round: 5 },
            "action 1: That came too late: the game has moved on.",
        ),
        (BgAction::Freeze { on: true }, no_move),
        (ready, no_move),
        (BgAction::Concede, no_move),
        (BgAction::PickHero { id: HERO.into() }, no_move),
        (
            BgAction::PickAugment {
                id: "bg-aug-cull".into(),
            },
            no_move,
        ),
        (
            BgAction::SwapAugment {
                id: "bg-aug-cull".into(),
            },
            no_move,
        ),
    ];
    let puzzle = puzzle_on(&content, position, BgPuzzleGoal::Win);
    for (action, sentence) in cases {
        let log = [bought.clone(), action];
        assert_eq!(bg_puzzle_turn(&puzzle, &log, &content), Err(sentence.into()));
        assert_eq!(bg_puzzle_judge(&puzzle, &log, &content), Err(sentence.into()));
    }
    let long = vec![BgAction::Concede; BG_ACTIONS_MAX as usize + 1];
    let sentence = "A puzzle takes 300 actions at most.".to_string();
    assert_eq!(bg_puzzle_judge(&puzzle, &long, &content), Err(sentence));
}

#[test]
fn r9971001_the_log_less_its_last_action_is_undo() {
    let content = content();
    let mut position = position();
    position.refreshes = vec![shop(&[OGRE]), shop(&["bg-litter-runt"])];
    let start = turn(&content, &position, &[]).expect("the position");
    let whelp = uid(&start, WHELP);
    let log = [BgAction::Buy { uid: whelp }, play(whelp, 2), REFRESH, REFRESH];
    let states: Vec<BgState> = (0..=log.len())
        .map(|kept| turn(&content, &position, &log[..kept]).expect("the log"))
        .collect();
    assert_eq!(states[0], start);
    let mut again = log[..3].to_vec();
    assert_eq!(turn(&content, &position, &again), Ok(states[3].clone()));
    // Another way from there goes on as if the undone move had never been.
    again.push(BgAction::Sell { uid: whelp });
    again.push(REFRESH);
    let other = turn(&content, &position, &again).expect("another way");
    assert_eq!(shown(&other), shown(&states[4]));
}

#[test]
fn r9971002_each_goal_is_met_and_missed() {
    let content = content();
    let with = |ours: &[&str], theirs: &[&str]| {
        let mut position = position();
        position.solver.board = row(ours);
        position.enemy.board = row(theirs);
        position
    };
    let met = |position: &BgPuzzlePosition, goal| {
        let verdict = judge(&content, position, goal, &[]);
        // Certain either way: these fights go one way whatever the seed.
        assert!(verdict.solved || verdict.met == 0, "{goal:?}: {}", verdict.met);
        verdict.solved
    };
    let (ahead, behind, even) = (
        with(&[KRUL, GARGANTUAR], &[WHELP]),
        with(&[WHELP], &[KRUL]),
        with(&[OGRE], &[OGRE]),
    );
    assert!(met(&ahead, BgPuzzleGoal::Win));
    assert!(!met(&behind, BgPuzzleGoal::Win));
    // A tie is no win.
    assert!(!met(&even, BgPuzzleGoal::Win));

    assert!(met(&ahead, BgPuzzleGoal::WinWith { units: 2 }));
    assert!(!met(&ahead, BgPuzzleGoal::WinWith { units: 3 }));
    // Units left on a side that did not win count for nothing.
    assert!(!met(&behind, BgPuzzleGoal::WinWith { units: 1 }));

    // A Tier 1 tavern and a Tier 5 Unit left: 6 damage, which no cap holds with two players in the game.
    let mut hurt = behind.clone();
    for (health, armor, lives) in [
        (7, 0, true),
        (6, 0, false),
        (6, 1, true),
        (1, 5, false),
        (1, 6, true),
    ] {
        (hurt.solver.health, hurt.solver.armor) = (health, armor);
        assert_eq!(met(&hurt, BgPuzzleGoal::Survive), lives, "{health} and {armor}");
    }
    let mut dying = even;
    dying.solver.health = 1;
    assert!(met(&dying, BgPuzzleGoal::Survive));
    let mut won = ahead.clone();
    won.solver.health = 1;
    assert!(met(&won, BgPuzzleGoal::Survive));

    let mut ahead = ahead;
    ahead.refreshes = vec![shop(&[])];
    let up = [BgAction::TierUp { tier: 3 }];
    let goal = |tier_up, refresh| BgPuzzleGoal::WinWithout { tier_up, refresh };
    for (goal, log, solved) in [
        (goal(true, true), &[][..], true),
        (goal(true, false), &up, false),
        (goal(false, true), &up, true),
        (goal(false, true), &[REFRESH], false),
        (goal(true, false), &[REFRESH], true),
        (goal(true, true), &[REFRESH], false),
    ] {
        let verdict = judge(&content, &ahead, goal, log);
        assert_eq!(verdict.solved, solved, "{goal:?} after {log:?}");
        // The move is legal: it is the goal it misses, in every fight.
        assert!(solved || (verdict.met == 0 && verdict.reason.contains("without")));
    }
    assert!(!judge(&content, &behind, goal(true, true), &[]).solved);
}

/// The tavern's tier is read as the shop closes, however it came to go up.
#[test]
fn r9971002_a_cards_free_tier_up_breaks_a_win_without_one() {
    let mut content = content();
    let coin = content.spells.get_mut(COIN).expect("the Coin");
    coin.rules[0].effects = vec![BgEffect::TierUp { n: 1 }];
    let mut position = position();
    position.solver.board = row(&[KRUL]);
    position.hand = vec![card(COIN)];
    let start = turn(&content, &position, &[]).expect("the position");
    let log = [BgAction::Play {
        uid: uid(&start, COIN),
        lane: None,
        target: None,
    }];
    let goal = BgPuzzleGoal::WinWithout {
        tier_up: true,
        refresh: false,
    };
    assert!(judge(&content, &position, goal, &[]).solved);
    assert_eq!(judge(&content, &position, goal, &log).met, 0);
    assert!(judge(&content, &position, BgPuzzleGoal::Win, &log).solved);
}

/// Submit is the end of the shop: what runs then runs, and a pick left open is the first.
#[test]
fn r9971002_submit_closes_the_shop_by_the_modes_rules() {
    let content = content();
    let mut position = position();
    position.solver.board = row(&["bg-plagiarized-seedling-mind"]);
    position.solver.hero = "bg-hero-jazakus".into();
    let power = [BgAction::HeroPower {
        round: 6,
        target: None,
    }];
    let grown = |log: &[BgAction]| {
        let watch = judge(&content, &position, BgPuzzleGoal::Survive, log).watch;
        let buffs = watch.p1.units[0].buffs.expect("it grew");
        (buffs.attack, buffs.health)
    };
    assert_eq!(grown(&[]), (1, 1));
    // The first Potion: +2 Attack.
    assert_eq!(grown(&power), (3, 1));
}

#[test]
fn r9971002_an_answer_that_wins_only_sometimes_is_no_solution() {
    let content = content();
    let mut position = position();
    position.solver.board = row(&[OGRE, WHELP]);
    position.enemy.board = row(&[WHELP, WOLF]);
    let mut puzzle = puzzle_on(&content, position, BgPuzzleGoal::Win);
    puzzle.seeds = bg_puzzle_seeds("sometimes");
    let verdict = bg_puzzle_judge(&puzzle, &[], &content).expect("a verdict");
    assert!(!verdict.solved);
    assert_eq!(verdict.fights, BG_PUZZLE_FIGHTS);
    assert!(0 < verdict.met && verdict.met < verdict.fights, "{}", verdict.met);
    let missed = verdict.missed.expect("a fight that missed");
    assert_eq!(verdict.watch.seed, missed);
    let again = run_combat(&verdict.watch).expect("the same fight");
    assert_ne!(again.winner, Winner::P1);
    // The same question has the same answer, and over the seeds it won it is a solution.
    let same = bg_puzzle_judge(&puzzle, &[], &content).expect("a verdict");
    assert_eq!((same.met, same.missed.as_ref()), (verdict.met, Some(&missed)));
    puzzle.seeds.retain(|seed| {
        let mut fight = verdict.watch.clone();
        fight.seed.clone_from(seed);
        run_combat(&fight).expect("a fight").winner == Winner::P1
    });
    assert_eq!(puzzle.seeds.len(), verdict.met);
    assert!(bg_puzzle_judge(&puzzle, &[], &content).expect("a verdict").solved);
}

#[test]
fn r9971003_another_version_is_refused() {
    let content = content();
    let sound = puzzle_on(&content, position(), BgPuzzleGoal::Win);
    let mut catalog = sound.clone();
    catalog.version.catalog = "v0.0.0".into();
    let mut cards = sound;
    cards.version.content = "00000000".into();
    for puzzle in [catalog, cards] {
        let error = bg_puzzle_turn(&puzzle, &[], &content).expect_err("another version");
        assert!(error.starts_with("This "), "{error}");
        assert_eq!(bg_puzzle_judge(&puzzle, &[], &content), Err(error));
    }
    // Any word of the content makes another version of it.
    let mut reworded = content.clone();
    reworded.units.get_mut(OGRE).expect("the Ogre").text = "Reworded.".into();
    let puzzle = puzzle_on(&content, position(), BgPuzzleGoal::Win);
    assert!(bg_puzzle_judge(&puzzle, &[], &content).is_ok());
    assert!(bg_puzzle_judge(&puzzle, &[], &reworded).is_err());
}

#[test]
fn r9974000_a_puzzle_shows_the_enemy_and_what_the_next_refresh_shows() {
    let content = content();
    let at = |gold| BgPuzzlePosition {
        gold,
        enemy: BgPuzzleSide {
            backrow: row(&[TRAP]),
            ..side(1, &[WHELP])
        },
        refreshes: vec![shop(&[OGRE, WHELP]), shop(&[WHELP])],
        ..position()
    };
    let table = |gold, log: &[BgAction]| {
        let puzzle = puzzle_on(&content, at(gold), BgPuzzleGoal::Win);
        bg_puzzle_table(&puzzle, log, &content).expect("a table")
    };
    let refresh = BgAction::Refresh { round: 6 };

    let start = table(10, &[]);
    assert_eq!(
        start.view,
        bg_view(&turn(&content, &at(10), &[]).expect("a turn"), &content, SOLVER)
    );
    let seen = |card: &Option<super::BgCardView>| card.as_ref().and_then(|card| card.id.clone());
    assert_eq!(seen(&start.enemy.board[0]).as_deref(), Some(WHELP));
    assert_eq!(seen(&start.enemy.backrow[0]).as_deref(), Some(TRAP));

    let once = table(10, std::slice::from_ref(&refresh));
    assert_eq!(start.next.expect("a shop to come"), once.view.own.shop);
    let twice = table(10, &[refresh.clone(), refresh]);
    assert_eq!(once.next.expect("another"), twice.view.own.shop);
    assert_eq!(twice.next, None);

    // No gold for it: it is shown all the same, and nothing is spent.
    let poor = table(0, &[]);
    let ids = |shop: super::BgShopView| -> Vec<_> { shop.units.into_iter().map(|card| card.id).collect() };
    assert_eq!(
        ids(poor.next.expect("a shop to come")),
        [OGRE, WHELP].map(|id| Some(id.to_string()))
    );
    assert_eq!(poor.view.own.gold, 0);
}

#[test]
fn r9974000_the_fight_watched_is_the_judges() {
    let content = content();
    let (mut won, mut lost) = (0, 0);
    for enemy in [side(3, &[WHELP]), side(3, &[GARGANTUAR, OGRE])] {
        let at = BgPuzzlePosition { enemy, ..position() };
        let puzzle = puzzle_on(&content, at, BgPuzzleGoal::Win);
        let verdict = bg_puzzle_judge(&puzzle, &[], &content).expect("a verdict");
        let state = bg_puzzle_fight(&puzzle, &[], &verdict.watch.seed, &content).expect("a fight");
        assert_eq!(state.phase, BgPhase::Combat);
        let fight = BgFightView::of(&state, SOLVER).expect("its fight");
        assert_eq!(fight.input, verdict.watch);
        assert_eq!(fight.result, run_combat(&verdict.watch).expect("a combat"));
        let parts = fight.parts.expect("no tie");
        let (tier, hero) = if verdict.solved { (2, 1) } else { (3, 0) };
        assert_eq!(parts.tier, tier);
        // Two players are left, so the whole of it lands.
        assert_eq!(parts.cap, None);
        assert_eq!(fight.damage, tier + parts.survivors.iter().sum::<i32>());
        assert_eq!(
            parts.left.expect("no ghost").health,
            state.seats[hero].health - fight.damage
        );
        if verdict.solved { won += 1 } else { lost += 1 }
    }
    assert_eq!((won, lost), (1, 1));

    let puzzle = puzzle_on(&content, position(), BgPuzzleGoal::Win);
    let error = bg_puzzle_fight(&puzzle, &[], "another", &content).expect_err("no fight of its");
    assert_eq!(error, "That is none of this puzzle's fights.");
}
