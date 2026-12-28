//! R9689000: the lab against the engine: the same moves listed and the same board after each, on random boards of
//! the kit's cards.

use jackioh_engine::catalog::find_def;
use jackioh_engine::position::{FieldEntry, FieldSetup, GamePosition, PileSetup, SideSetup};
use jackioh_engine::puzzle::{PuzzleStop, build_puzzle_game};
use jackioh_engine::reduce::{legal_actions, reduce};
use jackioh_engine::rng::Rng;
use jackioh_engine::state::GameState;
use jackioh_engine::wire::{Action, ActionBody, CardType, PlayerId, Position, Row, opponent_of};

use super::super::judge::is_solver_move;
use super::kit::Kit;
use super::step::{Bench, Board, Move, Scratch, Slot};
use super::{read, table};

const SOLVER: PlayerId = PlayerId::P1;
/// The most moves of one playout, and the failures a sweep shows.
const LONGEST: usize = 16;
const SHOWN: usize = 4;

fn pick(rng: &mut Rng, from: &[&'static str]) -> &'static str {
    from[rng.int(from.len() as i32) as usize]
}

fn placed(id: &str, row: Row, lane: i32, rng: &mut Rng) -> FieldSetup {
    let unit = row == Row::Units;
    FieldSetup::Entry(FieldEntry {
        card: jackioh_engine::position::DefRef {
            def: Some(id.to_string()),
            def_id: None,
        },
        row: Some(row),
        lane: Some(lane),
        radiant: (rng.int(4) == 0).then_some(true),
        position: (unit && rng.int(5) == 0).then_some(Position::Def),
        damage: (unit && rng.int(3) == 0).then_some(1),
        ..FieldEntry::default()
    })
}

/// A board of the kit's cards at random, crowded with the ones that answer each other.
fn random_board(kit: &Kit, rng: &mut Rng, seed: &str) -> GamePosition {
    let of = |kind: &dyn Fn(CardType) -> bool| -> Vec<&'static str> {
        kit.all()
            .filter(|(_, piece)| !piece.token && kind(piece.kind))
            .map(|(_, piece)| piece.id)
            .collect()
    };
    let units = of(&|kind| kind == CardType::Unit);
    let fields = of(&|kind| kind == CardType::FieldSpell);
    let hand: Vec<&'static str> = kit
        .all()
        .filter(|(_, piece)| piece.held())
        .map(|(_, piece)| piece.id)
        .collect();
    let side = |rng: &mut Rng, own: bool| {
        let mut entries = Vec::new();
        for lane in 1..=5 {
            if rng.int(3) > 0 {
                let id = pick(rng, &units);
                entries.push(placed(id, Row::Units, lane, rng));
            }
        }
        let mut backrow = Vec::new();
        for lane in 1..=5 {
            if rng.int(3) == 0 {
                let id = pick(rng, &fields);
                backrow.push(placed(id, Row::Backrow, lane, rng));
            }
        }
        let mut pile = |count: i32| -> Vec<PileSetup> {
            (0..count)
                .map(|_| PileSetup::Name(pick(rng, &hand).to_string()))
                .collect()
        };
        SideSetup {
            hand: own.then(|| pile(6)),
            library: own.then(|| pile(3)),
            field: Some(entries),
            backrow: Some(backrow),
            health: Some(if own { 40 } else { 60 }),
            mana: own.then_some(8),
            ..SideSetup::default()
        }
    };
    let p1 = side(rng, true);
    let p2 = side(rng, false);
    GamePosition {
        seed: seed.to_string(),
        rng_cursor: None,
        turn: 9,
        active: SOLVER,
        p1,
        p2,
    }
}

/// `board` in words, for a failure to show.
pub(super) fn told(kit: &Kit, board: &Board) -> String {
    let name = |piece: u8| find_def(None, kit.piece(piece).id).map_or("?", |def| def.name.as_str());
    let row = |slots: &[Slot]| -> String {
        let cells: Vec<String> = slots
            .iter()
            .map(|slot| match slot.piece() {
                Some(piece) => format!("{}{}", name(piece), slot.told()),
                None => "-".to_string(),
            })
            .collect();
        cells.join(" | ")
    };
    let pile = |cards: Vec<u8>| cards.into_iter().map(name).collect::<Vec<_>>().join(", ");
    format!(
        "  enemy backrow: {}\n  enemy units:   {}\n  own units:     {}\n  own backrow:   {}\n  hand: {}\n  deck: {}\n  mana {} health {:?}\n",
        row(&board.fields[1]),
        row(&board.units[1]),
        row(&board.units[0]),
        row(&board.fields[0]),
        pile(board.hand().collect()),
        pile(board.library().collect()),
        board.mana,
        board.health
    )
}

fn listed(kit: &Kit, board: &Board) -> Vec<Move> {
    let mut moves = Vec::new();
    let mut here = *board;
    Bench {
        kit,
        board: &mut here,
        scratch: &mut Scratch::default(),
    }
    .moves(&mut moves);
    moves.sort();
    moves
}

/// Whether `body` asks for a target and finds none, which does nothing and the lab leaves out.
fn idle(body: &ActionBody) -> bool {
    match body {
        ActionBody::Play { targets, .. } | ActionBody::Activate { targets, .. } => {
            targets.as_ref().is_some_and(Vec::is_empty)
        }
        _ => false,
    }
}

/// The engine's moves the lab makes, two copies of a card and two alike backrow zones once.
fn legal(kit: &Kit, state: &GameState, board: &Board) -> Vec<Move> {
    let mut moves: Vec<Move> = legal_actions(state, SOLVER)
        .iter()
        .filter(|body| is_solver_move(body) && !matches!(body, ActionBody::EndTurn | ActionBody::Concede))
        .filter(|body| !idle(body))
        .map(|body| {
            table::move_of(kit, state, SOLVER, body).unwrap_or_else(|| panic!("no lab move for {body:?}"))
        })
        .collect();
    moves.sort();
    moves.dedup();
    let ours = listed(kit, board);
    // A Field Spell's zones the lab merges.
    moves.retain(|played| {
        ours.contains(played)
            || !matches!(played, Move::Play { piece, at: super::step::Aim::Zone(_) }
                if kit.piece(*piece).kind == CardType::FieldSpell
                    && ours.iter().any(|other| matches!(other, Move::Play { piece: same, .. } if same == piece)))
    });
    moves
}

/// Plays `seed`'s board out at random on both, or says where they part.
fn play_out(kit: &Kit, seed: &str) -> Result<usize, String> {
    let mut rng = Rng::new(seed, 0);
    let position = random_board(kit, &mut rng, seed);
    let mut state = build_puzzle_game(&position, PuzzleStop::AfterSubmit)?;
    let mut board = read::read(kit, &state, SOLVER).ok_or("the board does not read")?;
    let mut log = String::new();
    for step in 0..LONGEST {
        let moves = listed(kit, &board);
        let engine = legal(kit, &state, &board);
        if moves != engine {
            return Err(format!(
                "{seed}\n{log}{}\nlab {moves:?}\nengine {engine:?}",
                told(kit, &board)
            ));
        }
        if moves.is_empty() {
            return Ok(step);
        }
        let played = moves[rng.int(moves.len() as i32) as usize];
        let body = table::body_of(kit, &state, SOLVER, played).ok_or("the engine does not list the move")?;
        log = format!("{}{played:?}\n", told(kit, &board));
        let stepped = reduce(&state, &Action::new(body, SOLVER, step.to_string()));
        if let Some(error) = stepped.error {
            return Err(format!("{seed}\n{log}{error:?}"));
        }
        state = stepped.state;
        Bench {
            kit,
            board: &mut board,
            scratch: &mut Scratch::default(),
        }
        .make(played);
        if state.result.is_some() || board.over() {
            let heroes = [SOLVER, opponent_of(SOLVER)].map(|player| state.players[player].hero.health <= 0);
            let ours = board.health.map(|health| health <= 0);
            return if state.result.is_some() && heroes == ours {
                Ok(step)
            } else {
                Err(format!("{seed}\n{log}the lab: {ours:?}, the engine: {heroes:?}"))
            };
        }
        let read = read::read(kit, &state, SOLVER)
            .ok_or(format!("{seed}\n{log}the engine's board does not read"))?;
        if read.squared() != board.squared() {
            return Err(format!(
                "{seed}\n{log}the lab:\n{}the engine:\n{}",
                told(kit, &board),
                told(kit, &read)
            ));
        }
    }
    Ok(LONGEST)
}

fn sweep(seeds: std::ops::Range<u32>) -> usize {
    jackioh_cards::register_all();
    let kit = Kit::new().expect("the kit reads the catalog");
    let mut made = 0;
    let mut parted = Vec::new();
    for seed in seeds {
        match play_out(&kit, &format!("lab-{seed}")) {
            Ok(moves) => made += moves,
            Err(why) => parted.push(why),
        }
    }
    let shown: Vec<&String> = parted.iter().take(SHOWN).collect();
    assert!(
        parted.is_empty(),
        "{} boards part\n{}",
        parted.len(),
        shown
            .iter()
            .map(|why| why.as_str())
            .collect::<Vec<_>>()
            .join("\n\n")
    );
    made
}

#[test]
fn r9689000_the_lab_plays_each_card_as_the_engine_does() {
    assert!(sweep(0..60) > 200);
}

#[test]
#[ignore = "daily: r9689000_the_lab_plays_each_card_as_the_engine_does holds the same on fewer boards"]
fn r9689000_the_lab_and_the_engine_agree_over_many_boards() {
    assert!(sweep(1000..9000) > 20_000);
}
