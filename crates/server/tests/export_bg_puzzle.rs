//! Generates `apps/web/src/wire/generated/bgPuzzleVerdict.json` (R9971003): Battlegrounds puzzles, a log of each and
//! the verdict this build reaches natively, which the client's `wasm/battlegrounds.test.ts` holds the browser's module
//! to. A JSON file has no header comment: it is generated, do not edit it.

use jackioh_run::battlegrounds::{
    BgAction, BgContent, BgPuzzle, BgPuzzleCard, BgPuzzleFind, BgPuzzleGoal, BgPuzzleOffer, BgPuzzlePosition,
    BgPuzzleShop, BgPuzzleSide, bg_content, bg_puzzle_judge, bg_puzzle_seeds, bg_puzzle_turn,
    bg_puzzle_version,
};
use jackioh_run::config::BG_LANES;
use serde_json::{Value, json};

const OUTPUT: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/web/src/wire/generated/bgPuzzleVerdict.json");

const OGRE: &str = "bg-boulder-fist-ogre";
const WHELP: &str = "bg-a-wee-whelp";

fn side(tier: i32, units: &[&str]) -> BgPuzzleSide {
    let mut board: Vec<Option<BgPuzzleCard>> =
        units.iter().map(|id| Some(BgPuzzleCard { id: (*id).into(), ..BgPuzzleCard::default() })).collect();
    board.resize(BG_LANES, None);
    BgPuzzleSide {
        tier,
        health: 20,
        hero: "bg-hero-mr-vanilla".into(),
        board,
        backrow: vec![None; BG_LANES],
        ..BgPuzzleSide::default()
    }
}

fn shop(units: &[&str]) -> BgPuzzleShop {
    let units =
        units.iter().map(|id| BgPuzzleOffer { id: (*id).into(), ..BgPuzzleOffer::default() }).collect();
    BgPuzzleShop { units, ..BgPuzzleShop::default() }
}

fn puzzle(content: &BgContent, name: &str, enemy: &[&str], goal: BgPuzzleGoal) -> BgPuzzle {
    BgPuzzle {
        version: bg_puzzle_version(content),
        position: BgPuzzlePosition {
            round: 6,
            gold: 9,
            solver: side(2, &[OGRE, WHELP]),
            enemy: side(2, enemy),
            shop: shop(&[OGRE]),
            refreshes: vec![shop(&[OGRE, WHELP])],
            finds: vec![BgPuzzleFind { tier: 3, options: vec!["bg-moths-to-the-flame".into()] }],
            ..BgPuzzlePosition::default()
        },
        goal,
        seeds: bg_puzzle_seeds(name),
    }
}

/// `puzzle` and `log` with their verdict, the version left out: with it every release would change the file.
fn judged(content: &BgContent, puzzle: &BgPuzzle, log: &[BgAction]) -> Value {
    let verdict = bg_puzzle_judge(puzzle, log, content).unwrap_or_else(|error| panic!("{error}"));
    let mut puzzle = json!(puzzle);
    puzzle.as_object_mut().unwrap_or_else(|| panic!("a puzzle")).remove("version");
    json!({ "puzzle": puzzle, "log": log, "verdict": verdict })
}

/// The first Ogre in the shop after `log`.
fn ogre_shown(content: &BgContent, puzzle: &BgPuzzle, log: &[BgAction]) -> u32 {
    let state = bg_puzzle_turn(puzzle, log, content).unwrap_or_else(|error| panic!("{error}"));
    let mut shown = state.seats[0].shop.units.iter();
    shown.find(|unit| unit.id == OGRE).unwrap_or_else(|| panic!("an Ogre")).uid
}

#[test]
fn r9971003_the_server_writes_the_verdict_the_browser_must_reach() {
    jackioh_cards::register_all();
    let content = bg_content();

    // Three Ogres fuse, the Radiant one finds a Unit, and both fight.
    let solved = puzzle(&content, "solved", &[OGRE], BgPuzzleGoal::WinWith { units: 2 });
    let mut log = vec![BgAction::Buy { uid: ogre_shown(&content, &solved, &[]) }];
    log.push(BgAction::Refresh { round: 6 });
    log.push(BgAction::Buy { uid: ogre_shown(&content, &solved, &log) });
    let state = bg_puzzle_turn(&solved, &log, &content).unwrap_or_else(|error| panic!("{error}"));
    let fused = state.seats[0].hand.last().unwrap_or_else(|| panic!("a Radiant Ogre"));
    log.push(BgAction::Play { uid: fused.uid, lane: Some(1), target: None });
    let state = bg_puzzle_turn(&solved, &log, &content).unwrap_or_else(|error| panic!("{error}"));
    let found = state.seats[0].finds[0].options[0].uid;
    log.push(BgAction::PickFind { uid: found });
    log.push(BgAction::Play { uid: found, lane: Some(3), target: None });
    let solved = judged(&content, &solved, &log);
    assert_eq!(solved["verdict"]["solved"], true, "{}", solved["verdict"]["reason"]);

    // As it stands, the draw decides.
    let even = puzzle(&content, "even", &[WHELP, "bg-litter-runt", WHELP], BgPuzzleGoal::Win);
    let even = judged(&content, &even, &[]);
    let (met, fights) = (even["verdict"]["met"].as_u64(), even["verdict"]["fights"].as_u64());
    assert!(met > Some(0) && met < fights, "{met:?} of {fights:?}");

    let text = serde_json::to_string_pretty(&[solved, even]).unwrap_or_else(|error| panic!("{error}")) + "\n";
    if std::fs::read_to_string(OUTPUT).unwrap_or_default() != text {
        std::fs::write(OUTPUT, text).unwrap_or_else(|error| panic!("{OUTPUT}: {error}"));
    }
}
