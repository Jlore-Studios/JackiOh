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
use super::board::{Aim, BIG, Board, ENEMY, LANES, Move, OWN, Slot};
use super::kit::Kit;
use super::step::{Bench, Scratch};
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

/// A side's cards at random, each where it fits, a GIGA with two lanes of both rows to itself.
fn random_rows(
    kit: &Kit,
    rng: &mut Rng,
    units: &[&'static str],
    fields: &[&'static str],
) -> [Vec<FieldSetup>; 2] {
    let mut filled = [[false; LANES]; 2];
    let mut rows = [Vec::new(), Vec::new()];
    for lane in 0..LANES {
        let id = pick(rng, units);
        let big = kit
            .find(id)
            .is_some_and(|piece| kit.standing(piece, false).has(BIG));
        if rng.int(3) == 0 || filled[0][lane] || big && lane + 1 == LANES {
            continue;
        }
        for row in &mut filled[..1 + usize::from(big)] {
            row[lane..=lane + usize::from(big)].fill(true);
        }
        rows[0].push(placed(id, Row::Units, lane as i32 + 1, rng));
    }
    for (lane, filled) in filled[1].into_iter().enumerate() {
        if rng.int(3) == 0 && !filled {
            rows[1].push(placed(pick(rng, fields), Row::Backrow, lane as i32 + 1, rng));
        }
    }
    rows
}

/// One zone in four, in half the rows.
fn random_locks(rng: &mut Rng) -> Option<Vec<i32>> {
    (rng.int(2) == 0).then(|| (1..=LANES as i32).filter(|_| rng.int(4) == 0).collect())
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
        let [field, backrow] = random_rows(kit, rng, &units, &fields);
        let mut pile = |count: i32| -> Vec<PileSetup> {
            (0..count)
                .map(|_| PileSetup::Name(pick(rng, &hand).to_string()))
                .collect()
        };
        let (held, deck) = (pile(6), pile(3));
        SideSetup {
            hand: own.then_some(held),
            library: own.then_some(deck),
            field: Some(field),
            backrow: Some(backrow),
            health: Some(if own { 40 } else { 60 }),
            mana: own.then_some(9),
            locked_units: random_locks(rng),
            locked_backrow: random_locks(rng),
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
        "  enemy backrow: {}\n  enemy units:   {}\n  own units:     {}\n  own backrow:   {}\n  hand: {}\n  deck: {}\n  mana {} health {:?} locked {:?}\n",
        row(&board.fields[1]),
        row(&board.units[1]),
        row(&board.units[0]),
        row(&board.fields[0]),
        pile(board.hand().collect()),
        pile(board.library().collect()),
        board.mana,
        board.health,
        board.locked.map(|side| side.map(|row| format!("{row:05b}")))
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
    // A Field Spell's zones the lab merges where no card asks for a lane.
    let merged = !kit.lanes_matter(board);
    moves.retain(|played| {
        ours.contains(played)
            || !merged
            || !matches!(played, Move::Play { piece, at: Aim::Zone(_) }
                if kit.piece(*piece).kind == CardType::FieldSpell
                    && ours.iter().any(|other| matches!(other, Move::Play { piece: same, .. } if same == piece)))
    });
    moves
}

/// Whether the engine stands where the lab does, or ended as it did.
fn alike(kit: &Kit, state: &GameState, board: &Board) -> bool {
    if state.result.is_some() {
        let heroes = [SOLVER, opponent_of(SOLVER)].map(|player| state.players[player].hero.health <= 0);
        let won =
            [SOLVER, opponent_of(SOLVER)].map(|player| state.players[player].won_by_effect == Some(true));
        return heroes == board.health.map(|health| health <= 0)
            && won == [OWN, ENEMY].map(|side| board.won == Some(side as u8));
    }
    !board.over() && read::read(kit, state, SOLVER).is_some_and(|read| read.squared() == board.squared())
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
        // Where a coin nothing decides falls, the engine's board is one of the two.
        let mut scratch = Scratch::default();
        let mut ends = [false, true].map(|heads| {
            let mut end = board;
            scratch.heads = heads;
            Bench {
                kit,
                board: &mut end,
                scratch: &mut scratch,
            }
            .make(played);
            (end, scratch.gambled, scratch.astray)
        });
        if ends.iter().any(|(_, _, astray)| *astray) {
            return Ok(step);
        }
        if ends[0].1 && alike(kit, &state, &ends[0].0) {
            ends.swap(0, 1);
        }
        board = ends[1].0;
        if state.result.is_some() || board.over() {
            return if alike(kit, &state, &board) {
                Ok(step)
            } else {
                Err(format!(
                    "{seed}\n{log}the lab: {:?} {:?}, the engine: {:?}",
                    board.health, board.won, state.result
                ))
            };
        }
        let read = read::read(kit, &state, SOLVER)
            .ok_or(format!("{seed}\n{log}the engine's board does not read"))?;
        if !alike(kit, &state, &board) {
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
