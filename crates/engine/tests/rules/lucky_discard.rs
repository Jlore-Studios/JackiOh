//! R8487000: a `discardRandom` naming `luckyPrefers` draws each card at its source's net luck (§6.1) and keeps
//! the better draw, a card that casts when discarded over one that does not. Without the field the discard
//! reads no luck and draws once a card (R16), as it always did.

use jackioh_engine::effects::{self, discard_random};
use jackioh_engine::resolve::make_context;
use jackioh_engine::script::EngineSink;
use jackioh_engine::testkit::PlayerId::P1;
use jackioh_engine::testkit::*;

use super::fixtures::combat::plain;
use super::fixtures::harness::{in_hand, live_mut, new_game, run_effect, set_library};

/// Seeds tried before a roll that lands the wanted way is given up on (no roll is pinned, #848).
const SEARCH: usize = 400;
/// The hand's size; the middle card holds Cast on Discard.
const HAND: usize = 3;
const CAST_AT: usize = 1;

/// A game whose hand holds `HAND` cards, the middle one given Cast on Discard, and the source of the discard
/// (a card in the library) given `lucky` net luck (negative: Unlucky).
struct Rig {
    state: GameState,
    source: CardInstance,
    cast: String,
}

fn rig(seed: &str, lucky: i32) -> Rig {
    let mut state = new_game(seed, None);
    state.players.p1.hand.clear();
    let hand = in_hand(&mut state, &plain.id, P1, HAND as i32);
    let cast = hand[CAST_AT].id.clone();
    run_effect(
        &mut state,
        effects::enchant(json_as(json!({
            "instanceId": cast,
            "enchantment": { "kind": "castOnDiscard" },
        }))),
        P1,
    );
    let source = set_library(&mut state, P1, &[plain.id.as_str()]).remove(0);
    let kind = if lucky < 0 { "Unlucky" } else { "Lucky" };
    run_effect(
        &mut state,
        effects::grant_keyword(json_as(json!({
            "target": { "of": "instance", "instanceId": source.id },
            "keyword": { "kind": kind, "n": lucky.abs() },
        }))),
        P1,
    );
    let source = live_mut(&mut state, &source.id).clone();
    Rig { state, source, cast }
}

impl Rig {
    /// `args` as p1's `discardRandom` from the source card; the cursor moves as the game's does.
    fn discard(&mut self, args: Value) {
        let mut events = Vec::new();
        let mut rng = Rng::new(&self.state.seed, self.state.rng_cursor);
        {
            let mut sink = EngineSink::new(&mut self.state, &mut events, &mut rng);
            let mut ctx = make_context(
                &mut sink,
                Some(&self.source),
                HookOptions {
                    controller: Some(P1),
                    ..Default::default()
                },
            );
            (discard_random(json_as(args)).apply)(&mut ctx);
        }
        self.state.rng_cursor = rng.cursor();
    }

    /// The hand cards the next `n` plain picks would land on, from the cursor on, and the cursor after them.
    fn picks(&self, n: usize) -> (Vec<String>, u32) {
        let mut rng = Rng::new(&self.state.seed, self.state.rng_cursor);
        let hand = &self.state.players.p1.hand;
        let picks = (0..n)
            .map(|_| rng.pick(hand).expect("a hand").id.clone())
            .collect();
        (picks, rng.cursor())
    }

    fn graveyard(&self) -> Vec<String> {
        self.state
            .players
            .p1
            .graveyard
            .iter()
            .map(|card| card.id.clone())
            .collect()
    }
}

/// The first rig, at `lucky`, whose three draws satisfy `accept` (given the draws and the cast card's id).
fn search(lucky: i32, accept: impl Fn(&[String], &str) -> bool) -> Rig {
    (0..SEARCH)
        .map(|n| rig(&format!("r8487000-{lucky}-{n}"), lucky))
        .find(|rig| accept(&rig.picks(3).0, &rig.cast))
        .expect("a seed whose draws land that way")
}

fn prefer() -> Value {
    json!({ "count": 1, "luckyPrefers": "castsOnDiscard" })
}

#[test]
fn r8487000_lucky_2_keeps_a_card_that_casts_when_discarded_if_any_of_three_lands_on_one() {
    // The first draw misses it, a later one hits.
    let mut rig = search(2, |picks, cast| {
        picks[0] != cast && picks[1..].iter().any(|id| id == cast)
    });
    let (_, after) = rig.picks(3);
    rig.discard(prefer());
    assert_eq!(rig.graveyard(), vec![rig.cast.clone()]);
    assert_eq!(rig.state.rng_cursor, after, "three picks from the stream");
}

#[test]
fn r8487000_a_net_luck_of_0_draws_once_and_discards_that_draw() {
    let mut rig = search(0, |picks, cast| {
        picks[0] != cast && picks[1..].iter().any(|id| id == cast)
    });
    let (picks, after) = rig.picks(1);
    rig.discard(prefer());
    assert_eq!(rig.graveyard(), vec![picks[0].clone()]);
    assert_eq!(rig.state.rng_cursor, after, "one pick from the stream");
}

#[test]
fn r8487000_lucky_keeps_the_earlier_draw_on_a_tie() {
    // No draw of the three is the cast card: the first stands.
    let mut rig = search(2, |picks, cast| {
        picks.iter().all(|id| id != cast) && picks[0] != picks[1]
    });
    let (picks, _) = rig.picks(3);
    rig.discard(prefer());
    assert_eq!(rig.graveyard(), vec![picks[0].clone()]);
}

#[test]
fn r8487000_unlucky_keeps_a_card_without_cast_on_discard_when_one_landed() {
    // The first draw is the cast card and a later one is not: Unlucky 2 keeps the one that is not.
    let mut rig = search(-2, |picks, cast| {
        picks[0] == cast && picks[1..].iter().any(|id| id != cast)
    });
    let (_, after) = rig.picks(3);
    rig.discard(prefer());
    let kept = rig.graveyard();
    assert_eq!(kept.len(), 1);
    assert_ne!(kept[0], rig.cast);
    assert_eq!(rig.state.rng_cursor, after, "|X| more picks, as Lucky's");
}

#[test]
fn r8487000_without_the_field_a_lucky_source_discards_as_it_always_did() {
    let mut rig = search(2, |picks, cast| {
        picks[0] != cast && picks[1..].iter().any(|id| id == cast)
    });
    let (picks, after) = rig.picks(1);
    rig.discard(json!({ "count": 1 }));
    assert_eq!(rig.graveyard(), vec![picks[0].clone()]);
    assert_eq!(rig.state.rng_cursor, after, "no luck read: one pick");
}

#[test]
fn r8487000_a_count_draws_each_card_at_the_luck() {
    let mut rig = rig("r8487000-count", 1);
    let before = rig.state.rng_cursor;
    rig.discard(json!({ "count": 2, "luckyPrefers": "castsOnDiscard" }));
    assert_eq!(rig.graveyard().len(), 2);
    assert_eq!(
        rig.state.rng_cursor - before,
        4,
        "two cards, each drawn twice at Lucky 1"
    );
}
