//! A puzzle on the practice machine (R8355000–R8355002, §17.7): hand-built positions on the real catalog,
//! played through `PracticeHost` as the practice worker plays them.

use jackioh_engine::PlayerId::{P1, P2};
use jackioh_engine::position::GamePosition;
use jackioh_engine::{Action, ActionBody, Difficulty, GameOverReason, GameState, PlayerId, Row, hash_state};
use jackioh_run::puzzle::{Goal, Puzzle, PuzzleSolution, Tier, judge};
use jackioh_shared::host::practice::{
    PracticeConfig, PracticeDeckChoice, PracticeEvent, PracticeHost, PracticeOutput,
};
use serde_json::{Value, json};

const EPOCH: i64 = 1_700_000_000_000;
/// Core #8, Mr. Vanilla: a 1-cost 4/4 with no text.
const VANILLA: &str = "core-008";

fn build() -> String {
    jackioh_cards::register_all();
    jackioh_cards::catalog_version().to_string()
}

fn puzzle_at(version: &str, goal: Goal, position: Value) -> Puzzle {
    Puzzle {
        id: format!("test-{goal:?}"),
        catalog_version: version.to_string(),
        generator_version: 1,
        policy_version: jackioh_engine::puzzle::PuzzlePolicy::V1,
        tier: Tier::Easy,
        goal,
        position: serde_json::from_value::<GamePosition>(position).expect("a position"),
        rating: 1000,
        solution: None,
    }
}

fn puzzle(goal: Goal, position: Value) -> Puzzle {
    puzzle_at(&build(), goal, position)
}

/// The config the page sends: a free game's, which the puzzle's position replaces.
fn config(puzzle: &Puzzle) -> PracticeConfig {
    jackioh_cards::register_all();
    let deck = PracticeDeckChoice::Random { lean_set: None, lean_newest: None };
    let mut config = PracticeConfig::free("ignored", Difficulty::Easy, P2, deck);
    config.puzzle = Some(puzzle.clone());
    config
}

/// The 4/4 at the enemy's 4-health hero wins; a turn passed does not.
fn lethal() -> Puzzle {
    puzzle(
        Goal::Lethal,
        json!({
            "seed": "r8355000-lethal", "turn": 9, "active": "p1",
            "p1": { "field": [VANILLA] },
            "p2": { "health": 4 },
        }),
    )
}

/// The 4/4 trades into the hurt enemy unit, then Submit.
fn clear_board() -> Puzzle {
    puzzle(
        Goal::ClearBoard,
        json!({
            "seed": "r8355000-clear", "turn": 9, "active": "p1",
            "p1": { "field": [VANILLA] },
            "p2": { "field": [{ "def": VANILLA, "lane": 2, "damage": 2 }] },
        }),
    )
}

/// The 4/4 trades with the enemy's before it can swing at a 4-health hero.
fn survive() -> Puzzle {
    puzzle(
        Goal::Survive,
        json!({
            "seed": "r8355000-survive", "turn": 9, "active": "p1",
            "p1": { "health": 4, "field": [VANILLA] },
            "p2": { "field": [VANILLA] },
        }),
    )
}

struct Session {
    host: PracticeHost,
    outputs: Vec<PracticeOutput>,
}

impl Session {
    fn start(puzzle: &Puzzle) -> Session {
        Session::try_start(&config(puzzle)).expect("the puzzle starts")
    }

    fn try_start(config: &PracticeConfig) -> Result<Session, String> {
        let (host, outputs) = PracticeHost::start(config, &build(), Some(Vec::new()), EPOCH)?;
        Ok(Session { host, outputs })
    }

    fn feed(&mut self, event: PracticeEvent) -> Vec<PracticeOutput> {
        let outputs = self.host.step(event, EPOCH);
        self.outputs.extend(outputs.iter().cloned());
        outputs
    }

    fn act(&mut self, body: ActionBody) {
        let outputs = self.feed(PracticeEvent::Act { body });
        let error = outputs.iter().find_map(|output| match output {
            PracticeOutput::Snapshot { snapshot } => snapshot.error.clone(),
            _ => None,
        });
        assert_eq!(error, None, "the action is accepted");
    }

    fn state(&self) -> &GameState {
        self.host.game()
    }

    fn hash(&self) -> String {
        hash_state(self.state())
    }

    fn unit(&self, player: PlayerId, lane: i32) -> String {
        let slot = jackioh_engine::zones::ZoneSlot { player, row: Row::Units, lane };
        jackioh_engine::zones::card_at(self.state(), slot).expect("a unit in that lane").id.clone()
    }

    fn attack(&mut self, lane: i32, target: String) {
        let attacker_id = self.unit(P1, lane);
        self.act(ActionBody::Attack { attacker_id, target_id: target });
    }

    fn failed(&self) -> Vec<String> {
        self.outputs
            .iter()
            .filter_map(|output| match output {
                PracticeOutput::Failed { message } => Some(message.clone()),
                _ => None,
            })
            .collect()
    }

    fn report(&mut self) -> Option<jackioh_run::puzzle::Verdict> {
        self.feed(PracticeEvent::PuzzleReport).into_iter().find_map(|output| match output {
            PracticeOutput::PuzzleReport { verdict, log } => {
                assert_eq!(log, self.host.log(), "R8355002: the report carries the log it judged");
                Some(*verdict)
            }
            _ => None,
        })
    }
}

#[test]
fn r8355000_a_puzzle_plays_act_undo_reset_and_submit_through_the_host() {
    let clear = clear_board();
    let mut session = Session::start(&clear);
    // The solver is the position's active player, whatever seat the page asked for.
    assert_eq!(session.host.human_seat(), P1);
    assert!(session.outputs.contains(&PracticeOutput::Began { ai_seat: P2 }));
    let opening = session.hash();
    let enemy = session.unit(P2, 2);

    session.attack(1, enemy.clone());
    let attacked = session.hash();
    session.feed(PracticeEvent::Undo);
    assert_eq!(session.hash(), opening);
    assert!(session.host.log().is_empty());

    session.attack(1, enemy);
    assert_eq!(session.hash(), attacked);
    session.feed(PracticeEvent::Reset);
    assert_eq!(session.hash(), opening);

    let enemy = session.unit(P2, 2);
    session.attack(1, enemy);
    session.act(ActionBody::EndTurn);
    let result = session.state().result.expect("Submit ends the puzzle");
    assert_eq!(result.reason, GameOverReason::PuzzleSubmitted);
    let verdict = session.report().expect("a report");
    assert!(verdict.solved, "{}", verdict.reason);
    assert!(session.failed().is_empty(), "{:?}", session.failed());
}

#[test]
fn r8355000_a_survive_puzzles_enemy_turn_plays_inside_submit() {
    let mut session = Session::start(&survive());
    session.act(ActionBody::EndTurn);
    // One action in the log, the solver's Submit: the enemy's turn played inside it, by no AI.
    assert_eq!(session.host.log().len(), 1);
    assert!(!session.outputs.iter().any(|output| matches!(output, PracticeOutput::Decide { .. })));
    assert!(session.host.is_over());
    // The enemy's 4/4 swung at the 4-health hero.
    assert!(session.state().players[P1].hero.health <= 0);
    let verdict = session.report().expect("a report");
    assert!(!verdict.solved);
    assert!(verdict.reason.contains("hero was lost"), "{}", verdict.reason);
}

/// The newest version the build carries (R767000).
fn carried() -> String {
    jackioh_cards::register_all();
    jackioh_cards::carried_versions().last().expect("the build carries an older version").to_string()
}

/// A Unit whose Attack or Health `version` prints otherwise than the build does, and which stands under it: one
/// printed at 0 Health dies as the puzzle opens.
fn changed_unit(version: &str) -> Option<String> {
    let shipped = jackioh_engine::shipped_catalog(version)?;
    let now = jackioh_engine::registered_catalog();
    let stats = |face: &jackioh_engine::CardFace| face.attack.zip(face.health);
    shipped.defs().values().find_map(|old| {
        let new = now.get(&old.id)?;
        let stands = stats(&old.base).is_some_and(|(_, health)| health > 0);
        (!old.token && stands && stats(&old.base) != stats(&new.base)).then(|| old.id.clone())
    })
}

/// The Attack and Health of the solver's one unit in `puzzle`'s opening view.
fn shown(view: &jackioh_engine::PlayerView) -> (i32, i32) {
    let unit = view.you.units.iter().flatten().next().expect("the unit is shown");
    (unit.attack, unit.max_health)
}

#[test]
fn r8355000_a_puzzle_on_an_older_carried_version_builds_and_plays_under_it() {
    let version = carried();
    let mut older = lethal();
    older.catalog_version = version.clone();
    let mut session = Session::start(&older);
    session.attack(1, "hero-p2".to_string());
    let verdict = session.report().expect("a report");
    assert!(verdict.solved, "{}", verdict.reason);
    assert_eq!(verdict.final_hash, Some(session.hash()));
    assert_eq!(verdict, judge(&older, session.host.log()));

    // The newest carried version that prints a Unit's stats otherwise: the snapshot shows its stats.
    let (version, card) = jackioh_cards::carried_versions()
        .into_iter()
        .rev()
        .find_map(|version| Some((version.to_string(), changed_unit(version)?)))
        .expect("a carried version prints some Unit otherwise");
    let position = json!({
        "seed": "r8355000-carried", "turn": 9, "active": "p1",
        "p1": { "field": [card] },
        "p2": {},
    });
    let at = puzzle_at(&version, Goal::Lethal, position);
    let snapshot = Session::start(&at).host.snapshot_now();
    let view_under = |shipped| {
        jackioh_engine::with_shipped(shipped, || {
            let game = jackioh_engine::puzzle::build_puzzle_game(&at.position, at.stop()).expect("builds");
            jackioh_engine::view_for(&game, P1)
        })
    };
    let carried_view = view_under(jackioh_engine::shipped_catalog(&version));
    assert_eq!(shown(&snapshot.view), shown(&carried_view), "{card} under {version}");
    assert_ne!(shown(&snapshot.view), shown(&view_under(None)), "{card} under {version}");
}

#[test]
fn r8355000_a_puzzle_on_an_uncarried_version_is_refused() {
    let mut gone = lethal();
    gone.catalog_version = "v-gone".to_string();
    let refused = Session::try_start(&config(&gone)).err().expect("refused");
    assert!(refused.contains("cannot play catalog version v-gone"), "{refused}");
}

#[test]
fn r8355000_a_puzzle_leaves_no_save_no_kept_game_no_lethal_ask_and_never_asks_the_ai() {
    let mut solved = lethal();
    let opening = jackioh_engine::puzzle::build_puzzle_game(&solved.position, solved.stop()).expect("builds");
    solved.solution = Some(PuzzleSolution { log: Vec::new(), final_hash: hash_state(&opening) });
    let mut session = Session::start(&solved);
    // The host's JSON never carries the solution.
    let held = serde_json::to_string(&session.host).expect("the host as JSON");
    assert!(!held.contains("finalHash") && !held.contains("solution"), "{held}");

    session.feed(PracticeEvent::AiTurn);
    session.feed(PracticeEvent::Decided {
        moved: jackioh_shared::host::practice::AiMove { body: Some(ActionBody::EndTurn), rng_cursor: 0 },
    });
    assert_eq!(session.failed().len(), 2, "{:?}", session.failed());
    session.attack(1, "hero-p2".to_string());
    assert!(session.host.is_over());
    for output in &session.outputs {
        assert!(
            !matches!(
                output,
                PracticeOutput::Save { .. }
                    | PracticeOutput::Keep { .. }
                    | PracticeOutput::Lethal { .. }
                    | PracticeOutput::Decide { .. }
            ),
            "{output:?}"
        );
        if let PracticeOutput::Snapshot { snapshot } = output {
            assert!(!snapshot.ai_to_act && snapshot.last_board.is_none() && snapshot.replay.is_none());
        }
    }

    // A puzzle resumes nothing and rides no other mode.
    let asked = config(&solved);
    assert!(PracticeHost::resume(&asked, None, &build(), None, EPOCH).is_err());
    let mut sandboxed = asked;
    sandboxed.sandbox = Some(true);
    assert!(Session::try_start(&sandboxed).is_err());
}

#[test]
fn r8355001_undo_and_reset_refold_to_the_same_hash() {
    let mut session = Session::start(&lethal());
    let opening = session.hash();
    session.feed(PracticeEvent::Undo);
    assert_eq!(session.failed(), vec!["there is no action to undo".to_string()]);
    assert_eq!(session.hash(), opening);

    // Undo after the end reopens the game, and the freed nonce is minted again.
    session.attack(1, "hero-p2".to_string());
    assert!(session.host.is_over());
    session.feed(PracticeEvent::Undo);
    assert!(!session.host.is_over());
    assert_eq!(session.hash(), opening);
    session.act(ActionBody::EndTurn);
    let nonces: Vec<&str> = session.host.log().iter().map(|action: &Action| action.nonce.as_str()).collect();
    assert_eq!(nonces, vec!["h0"]);
    assert!(session.host.is_over());

    session.feed(PracticeEvent::Reset);
    assert_eq!(session.hash(), opening);
    assert!(!session.host.is_over() && session.host.log().is_empty());
    assert_eq!(session.failed().len(), 1);
}

/// Whether the page is told there is an action to take back, in the snapshot as it is now.
fn can_rewind(session: &Session) -> Option<bool> {
    session.host.snapshot_now().can_rewind
}

#[test]
fn r8355001_a_snapshot_says_when_there_is_an_action_to_take_back() {
    let mut session = Session::start(&clear_board());
    assert_eq!(can_rewind(&session), None, "the opening");
    let sent = serde_json::to_value(session.host.snapshot_now()).expect("the snapshot as JSON");
    assert!(sent.get("canRewind").is_none(), "{sent}");

    // A refused action still sends a snapshot, with the log as it was.
    let refused = ActionBody::Attack { attacker_id: "nobody".to_string(), target_id: "hero-p2".to_string() };
    let outputs = session.feed(PracticeEvent::Act { body: refused });
    let snapshot = outputs
        .iter()
        .find_map(|output| match output {
            PracticeOutput::Snapshot { snapshot } => Some(snapshot),
            _ => None,
        })
        .expect("a snapshot");
    assert!(snapshot.error.is_some());
    assert_eq!(snapshot.can_rewind, None, "after a refused action");

    let enemy = session.unit(P2, 2);
    session.attack(1, enemy.clone());
    assert!(!session.host.is_over());
    assert_eq!(can_rewind(&session), Some(true), "after one action");
    let sent = serde_json::to_value(session.host.snapshot_now()).expect("the snapshot as JSON");
    assert_eq!(sent.get("canRewind"), Some(&Value::Bool(true)));
    session.feed(PracticeEvent::Undo);
    assert_eq!(can_rewind(&session), None, "the only action undone");

    session.attack(1, enemy);
    session.act(ActionBody::EndTurn);
    session.feed(PracticeEvent::Undo);
    assert_eq!(can_rewind(&session), None, "R9269002: a solving Submit undone with its move");

    session.attack(1, "hero-p2".to_string());
    session.act(ActionBody::EndTurn);
    session.feed(PracticeEvent::Undo);
    assert_eq!(session.host.log().len(), 1);
    assert_eq!(can_rewind(&session), Some(true), "one of two actions undone");
    session.feed(PracticeEvent::Reset);
    assert_eq!(can_rewind(&session), None, "after a reset");

    // A Submit that missed: the enemy unit still stands.
    session.act(ActionBody::EndTurn);
    assert!(!session.report().expect("a report").solved);
    assert_eq!(can_rewind(&session), Some(true), "after a missed Submit");
}

#[test]
fn r8355002_the_report_equals_judge_and_the_hosts_final_hash() {
    let clear = clear_board();
    let mut session = Session::start(&clear);
    assert_eq!(session.report(), None);
    assert_eq!(session.failed(), vec!["a puzzle is judged only once its game is over".to_string()]);
    session.act(ActionBody::EndTurn);
    let failed = session.report().expect("a report");
    assert_eq!(failed, judge(&clear, session.host.log()));
    assert_eq!(failed.final_hash, Some(session.hash()));
    assert!(!failed.solved);

    session.feed(PracticeEvent::Reset);
    let enemy = session.unit(P2, 2);
    session.attack(1, enemy);
    session.act(ActionBody::EndTurn);
    let solved = session.report().expect("a report");
    assert_eq!(solved, judge(&clear, session.host.log()));
    assert_eq!(solved.final_hash, Some(session.hash()));
    assert!(solved.solved, "{}", solved.reason);
}

fn asks_to_submit(session: &Session) -> bool {
    session.host.snapshot_now().submits == Some(true)
}

#[test]
fn r9269002_a_board_that_submit_solves_asks_to_be_submitted() {
    let mut session = Session::start(&clear_board());
    assert!(!asks_to_submit(&session), "the opening");
    let enemy = session.unit(P2, 2);
    session.attack(1, enemy.clone());
    assert!(asks_to_submit(&session));

    // Undo takes the solving move back too, or the board would submit again.
    session.act(ActionBody::EndTurn);
    assert!(!asks_to_submit(&session), "a finished puzzle");
    session.feed(PracticeEvent::Undo);
    assert!(session.host.log().is_empty() && !asks_to_submit(&session));

    session.act(ActionBody::EndTurn);
    session.feed(PracticeEvent::Undo);
    assert!(session.host.log().is_empty() && !session.host.is_over(), "an unsolved Submit is undone alone");

    let mut session = Session::start(&survive());
    let enemy = session.unit(P2, 1);
    session.attack(1, enemy);
    assert!(asks_to_submit(&session), "the enemy's turn is weighed too");

    let mut session = Session::start(&lethal());
    session.attack(1, "hero-p2".to_string());
    assert!(
        session.host.is_over() && !asks_to_submit(&session),
        "the hero's death ends a Lethal puzzle by itself"
    );
}
