//! Felinors vs Humans E2 (#5237; docs/felinors-vs-humans-set.md FV2, FV3) via fixture scripts: summon watcher
//! (R5237000), grants for turns (R5237001), last turn's Float (R5237002), raised mana cap (R5237003), staying
//! sick (R5237004), a play's hand place (R5237005), end of turn grant (R5237006), tagged Units' stats
//! (R5237007), a keyword lent to all cards (R5237008), harm passing a tag by (R5237009), tag immunity
//! (R5237010), bit-length aura (R5237011, R5237012), a Plagiarized card's recursion log (R5237013), a chaos
//! table casting them keeps it too (R7087000), a Felinors card arriving mid-game reads the Float before it
//! (R7186000). `install` registers each test's catalog: (0) fillers, then its
//! cards; ids `fvhl-…`.

use jackioh_engine::effects;
use jackioh_engine::prelude::*;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

/// The script-less (0) Spell in every library, so no turn ends itself or fatigues.
const FILLER: &str = "fvhl-filler-0";
/// A vanilla Unit that plays for (0).
const PAWN: &str = "stand-in (0) 1/1";
/// A sturdier vanilla Unit for the field.
const WALL: &str = "stand-in (0) 1/5";
/// The bit-length aura's Unit: (4), 5/8, each number with a shorter bit length.
const BIG: &str = "stand-in (4) 5/8";
/// The same numbers on the field, played for (1).
const BIG_ON_FIELD: &str = "stand-in (1) 5/8";

/// The summon watcher step's gift to each Unit it answers.
const WATCH_BUFF: i32 = 1;
/// The Attack a grant for turns gives.
const TIMED_ATTACK: i32 = 2;
/// The mana cap raise.
const CAP_RAISE: i32 = 2;
/// The end-of-turn grant's damage to the enemy hero per run.
const GRANT_DAMAGE: i32 = 2;
/// The tagged Units' stats.
const TAG_STATS: i32 = 2;
/// The tag-immunity tests' sweep.
const BLAST_DAMAGE: i32 = 2;

/// The step the summon watcher re-enters.
const SUMMONED_STEP: &str = "summoned";
/// The key of a granted end-of-turn ability on its granter's script.
const GRANT_KEY: &str = "endTurn";

/// A Core Common fixture, its Radiant face its base.
fn def(id: &str, index: u32, type_: &str, stats: Option<(i32, i32)>, tags: Vec<Tag>) -> CardDef {
    let face = match stats {
        Some((attack, health)) => {
            json!({ "attack": attack, "health": health, "keywords": [], "text": id })
        }
        None => json!({ "keywords": [], "text": id }),
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (FvH lasting fixture)"),
        "set": "Core",
        "type": type_,
        "tags": tags,
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face,
        "radiant": face,
    }))
}

fn spell(id: &str, index: u32) -> CardDef {
    def(id, index, "Spell", None, Vec::new())
}

/// A script-less (0) set Spell for a library: last turn's Float (R5237002) and a play's hand place (R5237005)
/// are kept only in a game holding a set card (FV3 E2, `fvh_kept`).
const FVH_KEEPER: &str = "fvhl-fvh-keeper";

fn fvh_keeper() -> CardDef {
    let face = json!({ "keywords": [], "text": FVH_KEEPER });
    json_as(json!({
        "id": FVH_KEEPER,
        "index": "523990",
        "name": "fvhl-fvh-keeper (FvH lasting fixture)",
        "set": "Felinors vs Humans",
        "type": "Spell",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face,
        "radiant": face,
    }))
}

/// p2's library with the keeper at its bottom: `fvh_kept` holds, no hand moves.
fn kept_library() -> Value {
    json!([FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FVH_KEEPER])
}

/// This thread's catalog: `DECK_SIZE` script-less (0) Spells, then `cards` on both faces.
fn install(cards: Vec<(CardDef, Script)>) {
    let mut catalog: CardDefs = IndexMap::new();
    for n in 0..DECK_SIZE {
        let filler = spell(&format!("fvhl-filler-{n}"), 523_900 + n as u32);
        catalog.insert(filler.id.clone(), filler);
    }
    let keeper = fvh_keeper();
    catalog.insert(keeper.id.clone(), keeper);
    let mut scripts: IndexMap<String, CardScripts> = IndexMap::new();
    for (card, script) in cards {
        scripts.insert(
            card.id.clone(),
            CardScripts {
                base: script.clone(),
                radiant: script,
            },
        );
        catalog.insert(card.id.clone(), card);
    }
    register_catalog(catalog);
    register_scripts(scripts);
}

/// p1's turn 9 main phase; sides as given, fillers to draw.
fn board(seed: &str, p1: Value, p2: Value) -> Scenario {
    let mut p1 = p1;
    let mut p2 = p2;
    for side in [&mut p1, &mut p2] {
        if side.get("library").is_none() {
            side["library"] = json!([FILLER, FILLER, FILLER, FILLER, FILLER, FILLER]);
        }
    }
    let mut s = scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn lane_id(s: &Scenario, player: PlayerId, lane: i32) -> String {
    s.unit_at(player, lane).id
}

fn has_taunt(s: &Scenario, id: &str) -> bool {
    unit_has(s.state(), s.card(id), KeywordKind::Taunt)
}

fn hero_health(s: &Scenario, player: PlayerId) -> i32 {
    s.state().players[player].hero.health
}

/// A Spell whose Cry is `effect`, fresh each play.
fn cast(effect: impl Fn() -> Effect + Send + Sync + 'static) -> Script {
    Script {
        cry: Some(hook(move |_ctx| vec![effect()])),
        ..Script::default()
    }
}

/// A Spell at one Unit of either side, Cry `effect`.
fn aimed(effect: impl Fn() -> Effect + Send + Sync + 'static) -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))],
        cry: Some(hook(move |_ctx| vec![effect()])),
        ..Script::default()
    }
}

mod r5237000_watch_summons {
    use super::*;

    const WATCHER: &str = "fvhl-watcher";

    /// Its Cry sets the watcher; the step gives the answered Unit +1/+1.
    fn watcher() -> (CardDef, Script) {
        let script = Script {
            cry: Some(hook(|_ctx| {
                vec![effects::delay::watch_summons(WatchSummonsArgs {
                    step: SUMMONED_STEP.to_string(),
                    label: "fvh summon watch".to_string(),
                    hook: None,
                    data: None,
                    units_only: None,
                })]
            })),
            resume: IndexMap::from([(
                SUMMONED_STEP,
                hook(|ctx| {
                    let Some(id) = ctx.data.get("instanceId").and_then(Value::as_str) else {
                        return Vec::new();
                    };
                    vec![effects::buff(json_as(json!({
                        "target": { "of": "instance", "instanceId": id },
                        "attack": WATCH_BUFF,
                        "health": WATCH_BUFF,
                    })))]
                }),
            )]),
            ..Script::default()
        };
        (spell(WATCHER, 523_000), script)
    }

    #[test]
    fn r5237000_every_unit_its_owner_summons_later_takes_the_step_for_the_rest_of_the_game() {
        install(vec![watcher()]);
        let mut s = board(
            "r5237000-later",
            json!({ "hand": [WATCHER, PAWN, PAWN, PAWN] }),
            json!({ "hand": [FILLER] }),
        );
        s.play(WATCHER, json!({}));
        s.play(PAWN, json!({}));
        let first = lane_id(&s, P1, 1);
        s.expect_stats(
            first.as_str(),
            json!({ "attack": 1 + WATCH_BUFF, "health": 1 + WATCH_BUFF }),
        );
        s.play(PAWN, json!({}));
        let second = lane_id(&s, P1, 2);
        s.expect_stats(
            second.as_str(),
            json!({ "attack": 1 + WATCH_BUFF, "health": 1 + WATCH_BUFF }),
        );
        // A turn each later, the watcher still answers.
        s.end_turn().end_turn();
        s.play(PAWN, json!({}));
        let third = lane_id(&s, P1, 3);
        s.expect_stats(
            third.as_str(),
            json!({ "attack": 1 + WATCH_BUFF, "health": 1 + WATCH_BUFF }),
        );
        // Each answer is once: earlier Units took nothing more.
        s.expect_stats(
            first.as_str(),
            json!({ "attack": 1 + WATCH_BUFF, "health": 1 + WATCH_BUFF }),
        );
    }

    #[test]
    fn r5237000_units_on_the_field_before_it_and_the_opponents_summons_take_nothing() {
        install(vec![watcher()]);
        let mut s = board(
            "r5237000-not",
            json!({ "hand": [WATCHER], "field": [PAWN] }),
            json!({ "hand": [PAWN] }),
        );
        let before = lane_id(&s, P1, 1);
        s.play(WATCHER, json!({}));
        s.expect_stats(before.as_str(), json!({ "attack": 1, "health": 1 }));
        s.end_turn();
        s.play(PAWN, json!({}));
        let theirs = lane_id(&s, P2, 1);
        s.expect_stats(theirs.as_str(), json!({ "attack": 1, "health": 1 }));
        s.expect_stats(before.as_str(), json!({ "attack": 1, "health": 1 }));
    }
}

mod r5237001_grant_for_turns {
    use super::*;

    const ONE_TURN: &str = "fvhl-for-a-turn";
    const TWO_TURNS: &str = "fvhl-for-two-turns";

    fn timed(id: &'static str, index: u32, turns: i32) -> (CardDef, Script) {
        let script = aimed(move || {
            effects::turn_buff::grant_for_turns(GrantForTurnsArgs {
                target: TargetSpec::Chosen { index: None },
                keywords: vec![Keyword::Taunt],
                attack: Some(TIMED_ATTACK),
                turns,
            })
        });
        (spell(id, index), script)
    }

    fn cards() -> Vec<(CardDef, Script)> {
        vec![timed(ONE_TURN, 523_010, 1), timed(TWO_TURNS, 523_011, 2)]
    }

    fn holds(s: &Scenario, id: &str) -> bool {
        let attack = s.stats(id).attack;
        let taunt = has_taunt(s, id);
        assert_eq!(
            attack == 1 + TIMED_ATTACK,
            taunt,
            "the Attack and the keyword go together"
        );
        taunt
    }

    #[test]
    fn r5237001_one_turn_holds_through_the_opponents_turn_and_ends_as_the_caster_starts_their_next() {
        install(cards());
        let mut s = board(
            "r5237001-one",
            json!({ "hand": [ONE_TURN, FILLER], "field": [WALL] }),
            json!({ "hand": [FILLER] }),
        );
        let wall = lane_id(&s, P1, 1);
        assert!(!holds(&s, &wall));
        s.play(ONE_TURN, pick::targets(pick::id(&wall)));
        assert!(holds(&s, &wall), "it holds as cast");
        s.end_turn();
        assert!(holds(&s, &wall), "and through the opponent's turn");
        s.end_turn();
        assert!(
            !holds(&s, &wall),
            "gone once the caster has started one more turn"
        );
    }

    #[test]
    fn r5237001_two_turns_hold_through_the_casters_next_turn() {
        install(cards());
        let mut s = board(
            "r5237001-two",
            json!({ "hand": [TWO_TURNS, FILLER], "field": [WALL] }),
            json!({ "hand": [FILLER] }),
        );
        let wall = lane_id(&s, P1, 1);
        s.play(TWO_TURNS, pick::targets(pick::id(&wall)));
        s.end_turn().end_turn();
        assert!(holds(&s, &wall), "the caster has started one more turn of two");
        s.end_turn();
        assert!(holds(&s, &wall));
        s.end_turn();
        assert!(
            !holds(&s, &wall),
            "gone at the start of the caster's second turn from now"
        );
    }

    #[test]
    fn r5237001_the_count_is_the_casters_turns_not_the_holders() {
        install(cards());
        let mut s = board(
            "r5237001-enemy",
            json!({ "hand": [ONE_TURN, FILLER] }),
            json!({ "hand": [FILLER], "field": [WALL] }),
        );
        let theirs = lane_id(&s, P2, 1);
        s.play(ONE_TURN, pick::targets(pick::id(&theirs)));
        s.end_turn();
        assert!(holds(&s, &theirs), "the holder starting a turn does not end it");
        s.end_turn();
        assert!(!holds(&s, &theirs), "the caster's next start does");
    }
}

mod r5237002_float_last_turn {
    use super::*;

    fn unspent_at_end(s: &Scenario, player: PlayerId) -> i32 {
        must(
            s.last_events().iter().find_map(|event| match event {
                GameEvent::TurnEnded {
                    player: ended,
                    unspent_mana,
                    ..
                } if *ended == player => Some(*unspent_mana),
                _ => None,
            }),
            "the turnEnded event",
        )
    }

    #[test]
    fn r5237002_is_the_mana_its_player_left_unspent_at_the_end_of_their_last_turn() {
        install(vec![]);
        let mut s = board(
            "r5237002-float",
            json!({ "mana": 3, "hand": [FILLER] }),
            json!({ "hand": [FILLER], "library": kept_library() }),
        );
        s.end_turn();
        assert_eq!(float_last_turn(s.state(), P1), 3);
        assert_eq!(unspent_at_end(&s, P1), 3);
        s.end_turn();
        let theirs = unspent_at_end(&s, P2);
        assert_eq!(float_last_turn(s.state(), P2), theirs);
        // On p1's next turn, their last turn is still the one leaving 3.
        assert_eq!(
            float_last_turn(s.state(), P1),
            3,
            "never reset by the turn that follows"
        );
    }

    #[test]
    fn r5237002_is_0_before_its_player_has_ended_a_turn() {
        install(vec![]);
        let mut s = board(
            "r5237002-none",
            json!({ "hand": [FILLER] }),
            json!({ "hand": [FILLER], "library": kept_library() }),
        );
        assert_eq!(float_last_turn(s.state(), P1), 0);
        assert_eq!(float_last_turn(s.state(), P2), 0);
        s.end_turn();
        assert_eq!(float_last_turn(s.state(), P2), 0, "p2 has ended no turn yet");
    }

    #[test]
    fn r5237002_a_turn_that_spent_everything_floats_0() {
        install(vec![]);
        let mut s = board(
            "r5237002-spent",
            json!({ "mana": 0, "hand": [FILLER] }),
            json!({ "hand": [FILLER], "library": kept_library() }),
        );
        s.end_turn().end_turn();
        assert_eq!(float_last_turn(s.state(), P1), 0);
    }
}

mod r5237003_raise_mana_cap {
    use super::*;

    const RAISE: &str = "fvhl-raise";
    const RAISE_THEIRS: &str = "fvhl-raise-theirs";

    fn cards() -> Vec<(CardDef, Script)> {
        vec![
            (
                spell(RAISE, 523_020),
                cast(|| {
                    effects::mana::raise_mana_cap(RaiseManaCapArgs {
                        amount: CAP_RAISE,
                        player: None,
                    })
                }),
            ),
            (
                spell(RAISE_THEIRS, 523_021),
                cast(|| {
                    effects::mana::raise_mana_cap(RaiseManaCapArgs {
                        amount: CAP_RAISE,
                        player: Some(PlayerSpec::Enemy),
                    })
                }),
            ),
        ]
    }

    #[test]
    fn r5237003_raises_its_players_cap_for_the_rest_of_the_game() {
        install(cards());
        let mut s = board(
            "r5237003-raise",
            json!({ "hand": [RAISE, FILLER] }),
            json!({ "hand": [FILLER] }),
        );
        s.play(RAISE, json!({}));
        assert_eq!(s.state().players[P1].mana_cap_bonus, Some(CAP_RAISE));
        s.end_turn().end_turn();
        assert_eq!(
            s.state().players[P1].mana.max,
            MAX_MANA + 1,
            "a turn started, a crystal more"
        );
        s.end_turn().end_turn();
        assert_eq!(s.state().players[P1].mana.max, MAX_MANA + CAP_RAISE);
        s.end_turn().end_turn();
        assert_eq!(
            s.state().players[P1].mana.max,
            MAX_MANA + CAP_RAISE,
            "still raised, and the raised cap holds it there"
        );
    }

    #[test]
    fn r5237003_without_it_the_cap_holds_at_max_mana() {
        install(cards());
        let mut s = board(
            "r5237003-none",
            json!({ "hand": [FILLER] }),
            json!({ "hand": [FILLER] }),
        );
        s.end_turn().end_turn();
        assert_eq!(s.state().players[P1].mana.max, MAX_MANA);
        assert_eq!(s.state().players[P1].mana_cap_bonus, None);
    }

    #[test]
    fn r5237003_the_enemy_option_raises_the_opponents_cap_alone() {
        install(cards());
        let mut s = board(
            "r5237003-theirs",
            json!({ "hand": [RAISE_THEIRS, FILLER] }),
            json!({ "hand": [FILLER] }),
        );
        s.play(RAISE_THEIRS, json!({}));
        assert_eq!(s.state().players[P2].mana_cap_bonus, Some(CAP_RAISE));
        assert_eq!(s.state().players[P1].mana_cap_bonus, None);
        s.end_turn().end_turn().end_turn().end_turn().end_turn();
        assert_eq!(s.state().players[P2].mana.max, MAX_MANA + CAP_RAISE);
        assert_eq!(
            s.state().players[P1].mana.max,
            MAX_MANA,
            "the caster's cap is untouched"
        );
    }
}

mod r5237004_stays_sick {
    use super::*;

    /// A 2/5 Unit summoning-sick while undamaged.
    const SULKER: &str = "fvhl-sulker";

    fn sulker() -> (CardDef, Script) {
        let script = Script {
            stays_sick: Some(read_hook(|a| a.self_.damage == 0)),
            ..Script::default()
        };
        (def(SULKER, 523_030, "Unit", Some((2, 5)), Vec::new()), script)
    }

    #[test]
    fn r5237004_a_unit_whose_hook_holds_is_sick_and_cannot_attack() {
        install(vec![sulker()]);
        let mut s = board(
            "r5237004-sick",
            json!({ "field": [SULKER], "hand": [FILLER] }),
            json!({ "field": [WALL] }),
        );
        let sulker = lane_id(&s, P1, 1);
        let wall = lane_id(&s, P2, 1);
        assert!(is_sick(s.state(), s.card(sulker.as_str())));
        assert!(s.attacks_of(sulker.as_str()).is_empty(), "no attack is offered");
        s.expect_refused(|s| s.attack(sulker.as_str(), "hero"));
        s.expect_refused(|s| s.attack(sulker.as_str(), wall.as_str()));
        // A turn later it is still sick: the hook holds it, not its arrival.
        s.end_turn().end_turn();
        assert!(s.attacks_of(sulker.as_str()).is_empty());
    }

    #[test]
    fn r5237004_once_its_hook_no_longer_holds_it_attacks() {
        install(vec![sulker()]);
        let mut s = board(
            "r5237004-well",
            json!({ "field": [{ "def": SULKER, "damage": 1 }], "hand": [FILLER] }),
            json!({ "field": [WALL] }),
        );
        let sulker = lane_id(&s, P1, 1);
        assert!(!is_sick(s.state(), s.card(sulker.as_str())));
        assert!(!s.attacks_of(sulker.as_str()).is_empty());
        let health = hero_health(&s, P2);
        s.attack(sulker.as_str(), "hero");
        assert_eq!(hero_health(&s, P2), health - 2);
    }
}

mod r5237005_hand_place {
    use super::*;

    fn played(s: &Scenario, id: &str) -> GameEvent {
        must(
            s.last_events()
                .iter()
                .find(|event| matches!(event, GameEvent::CardPlayed { instance_id, .. } if instance_id == id))
                .cloned(),
            "the cardPlayed event",
        )
    }

    /// The play event's place: (index, hand size before).
    fn place_of(event: &GameEvent) -> (i32, i32) {
        let GameEvent::CardPlayed { from_hand, .. } = event else {
            panic!("not a cardPlayed event: {event:?}");
        };
        let place = must(from_hand.as_ref(), "the place it left the hand from");
        (place.index, place.of)
    }

    fn three_in_hand(seed: &str) -> Scenario {
        install(vec![]);
        board(
            seed,
            json!({ "hand": [FILLER, FILLER, FILLER] }),
            json!({ "hand": [FILLER], "library": kept_library() }),
        )
    }

    #[test]
    fn r5237005_the_leftmost_and_rightmost_plays_record_their_place() {
        let mut s = three_in_hand("r5237005-ends");
        let hand = s.hand(P1);
        s.play(hand[0].clone(), json!({}));
        let left = played(&s, &hand[0].id);
        assert_eq!(place_of(&left), (0, 3));
        assert!(played_leftmost(&left));
        assert!(!played_rightmost(&left));

        let mut s = three_in_hand("r5237005-right");
        let hand = s.hand(P1);
        s.play(hand[2].clone(), json!({}));
        let right = played(&s, &hand[2].id);
        assert_eq!(place_of(&right), (2, 3));
        assert!(played_rightmost(&right));
        assert!(!played_leftmost(&right));
    }

    #[test]
    fn r5237005_a_one_card_hand_is_both() {
        install(vec![]);
        let mut s = board(
            "r5237005-one",
            json!({ "hand": [FILLER] }),
            json!({ "hand": [FILLER], "library": kept_library() }),
        );
        let only = s.hand(P1)[0].clone();
        s.play(only.clone(), json!({}));
        let event = played(&s, &only.id);
        assert_eq!(place_of(&event), (0, 1));
        assert!(played_leftmost(&event));
        assert!(played_rightmost(&event));
    }

    #[test]
    fn r5237005_a_middle_card_is_neither() {
        let mut s = three_in_hand("r5237005-middle");
        let hand = s.hand(P1);
        s.play(hand[1].clone(), json!({}));
        let middle = played(&s, &hand[1].id);
        assert_eq!(place_of(&middle), (1, 3));
        assert!(!played_leftmost(&middle));
        assert!(!played_rightmost(&middle));
    }

    #[test]
    fn r5237005_an_event_that_is_no_play_is_neither() {
        let mut s = three_in_hand("r5237005-other");
        s.end_turn();
        let ended = must(
            s.last_events()
                .iter()
                .find(|event| matches!(event, GameEvent::TurnEnded { .. }))
                .cloned(),
            "the turnEnded event",
        );
        assert!(!played_leftmost(&ended));
        assert!(!played_rightmost(&ended));
    }
}

mod r5237006_end_of_turn_grant {
    use super::*;

    const AT_END: &str = "fvhl-grant-end";
    const AT_DEATH: &str = "fvhl-grant-death";

    /// "Give a Unit: End of turn: deal 2 damage to the enemy hero", `on: EndOfTurn` if `at_end`, else no
    /// `on`.
    fn granter(id: &'static str, index: u32, at_end: bool) -> (CardDef, Script) {
        let script = Script {
            targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))],
            cry: Some(hook(move |_ctx| {
                let mut args: GrantAbilityArgs = json_as(json!({
                    "target": { "of": "chosen" },
                    "grant": format!("{id}#{GRANT_KEY}"),
                }));
                args.on = at_end.then_some(GrantOn::EndOfTurn);
                vec![effects::grant_ability(args)]
            })),
            grants: IndexMap::from([(
                GRANT_KEY,
                hook(|_ctx| {
                    vec![effects::damage(json_as(
                        json!({ "to": { "of": "enemyHero" }, "amount": GRANT_DAMAGE }),
                    ))]
                }),
            )]),
            ..Script::default()
        };
        (spell(id, index), script)
    }

    fn cards() -> Vec<(CardDef, Script)> {
        vec![granter(AT_END, 523_040, true), granter(AT_DEATH, 523_041, false)]
    }

    #[test]
    fn r5237006_runs_at_each_end_of_its_holders_controllers_turn() {
        install(cards());
        let mut s = board(
            "r5237006-end",
            json!({ "hand": [AT_END, FILLER], "field": [WALL] }),
            json!({ "hand": [FILLER] }),
        );
        let wall = lane_id(&s, P1, 1);
        s.play(AT_END, pick::targets(pick::id(&wall)));
        assert!(jackioh_engine::grants::end_of_turn_hook_of(s.state(), s.card(wall.as_str())).is_some());
        let health = hero_health(&s, P2);
        s.end_turn();
        assert_eq!(
            hero_health(&s, P2),
            health - GRANT_DAMAGE,
            "its controller's end of turn"
        );
        s.end_turn().end_turn();
        assert_eq!(hero_health(&s, P2), health - 2 * GRANT_DAMAGE, "and the next one");
    }

    #[test]
    fn r5237006_never_at_the_other_sides_end_of_turn() {
        install(cards());
        let mut s = board(
            "r5237006-theirs",
            json!({ "hand": [AT_END, FILLER], "field": [WALL] }),
            json!({ "hand": [FILLER] }),
        );
        let wall = lane_id(&s, P1, 1);
        s.play(AT_END, pick::targets(pick::id(&wall)));
        s.end_turn();
        let p1_health = hero_health(&s, P1);
        let p2_health = hero_health(&s, P2);
        s.end_turn();
        assert_eq!(
            hero_health(&s, P2),
            p2_health,
            "p2's end of turn runs nothing on p1's Unit"
        );
        assert_eq!(hero_health(&s, P1), p1_health);
    }

    #[test]
    fn r5237006_absent_is_a_death_grant_that_never_runs_at_the_end_of_turn() {
        install(cards());
        let mut s = board(
            "r5237006-death",
            json!({ "hand": [AT_DEATH, FILLER], "field": [WALL] }),
            json!({ "hand": [FILLER] }),
        );
        let wall = lane_id(&s, P1, 1);
        s.play(AT_DEATH, pick::targets(pick::id(&wall)));
        assert!(
            s.card(wall.as_str())
                .grants
                .as_ref()
                .is_some_and(|grants| !grants.is_empty()),
            "the grant is held"
        );
        assert!(jackioh_engine::grants::end_of_turn_hook_of(s.state(), s.card(wall.as_str())).is_none());
        let health = hero_health(&s, P2);
        s.end_turn();
        assert_eq!(hero_health(&s, P2), health);
    }
}

mod r5237007_give_units_stats {
    use super::*;

    const HUMAN: &str = "fvhl-human";
    const HUMANS_GROW: &str = "fvhl-humans-grow";

    fn cards() -> Vec<(CardDef, Script)> {
        vec![
            (
                def(HUMAN, 523_050, "Unit", Some((1, 1)), vec![Tag::Human]),
                Script::default(),
            ),
            (
                spell(HUMANS_GROW, 523_051),
                cast(|| {
                    effects::player_mods::give_units_stats(GiveUnitsStatsArgs {
                        player: None,
                        attack: TAG_STATS,
                        health: TAG_STATS,
                        tags: Some(vec![Tag::Human]),
                        expiry: ModifierExpiry::Never,
                    })
                }),
            ),
        ]
    }

    #[test]
    fn r5237007_the_tagged_units_and_later_arrivals_take_the_stats() {
        install(cards());
        let mut s = board(
            "r5237007-tagged",
            json!({ "hand": [HUMANS_GROW, HUMAN, FILLER], "field": [HUMAN] }),
            json!({ "hand": [FILLER] }),
        );
        let standing = lane_id(&s, P1, 1);
        s.play(HUMANS_GROW, json!({}));
        let grown = json!({ "attack": 1 + TAG_STATS, "health": 1 + TAG_STATS });
        s.expect_stats(standing.as_str(), grown.clone());
        s.play(HUMAN, json!({}));
        let later = lane_id(&s, P1, 2);
        s.expect_stats(later.as_str(), grown.clone());
        s.end_turn().end_turn();
        s.expect_stats(standing.as_str(), grown);
    }

    #[test]
    fn r5237007_untagged_and_enemy_units_take_nothing() {
        install(cards());
        let mut s = board(
            "r5237007-untagged",
            json!({ "hand": [HUMANS_GROW], "field": [PAWN] }),
            json!({ "field": [HUMAN] }),
        );
        let pawn = lane_id(&s, P1, 1);
        let theirs = lane_id(&s, P2, 1);
        s.play(HUMANS_GROW, json!({}));
        s.expect_stats(pawn.as_str(), json!({ "attack": 1, "health": 1 }));
        s.expect_stats(theirs.as_str(), json!({ "attack": 1, "health": 1 }));
    }
}

mod r5237008_give_cards_keyword {
    use super::*;

    const LEND: &str = "fvhl-lend-taunt";

    fn cards() -> Vec<(CardDef, Script)> {
        vec![(
            spell(LEND, 523_060),
            cast(|| {
                effects::player_mods::give_cards_keyword(json_as(json!({ "keyword": { "kind": "Taunt" } })))
            }),
        )]
    }

    #[test]
    fn r5237008_every_card_its_player_controls_has_the_keyword_later_ones_too() {
        install(cards());
        let mut s = board(
            "r5237008-lent",
            json!({ "hand": [LEND, PAWN, FILLER], "field": [PAWN] }),
            json!({ "hand": [FILLER] }),
        );
        let standing = lane_id(&s, P1, 1);
        assert!(!has_taunt(&s, &standing));
        s.play(LEND, json!({}));
        assert!(has_taunt(&s, &standing));
        s.play(PAWN, json!({}));
        let later = lane_id(&s, P1, 2);
        assert!(has_taunt(&s, &later), "a card arriving later has it too");
    }

    #[test]
    fn r5237008_the_opponents_cards_take_nothing() {
        install(cards());
        let mut s = board(
            "r5237008-theirs",
            json!({ "hand": [LEND] }),
            json!({ "field": [PAWN] }),
        );
        let theirs = lane_id(&s, P2, 1);
        s.play(LEND, json!({}));
        assert!(!has_taunt(&s, &theirs));
    }
}

mod r5237009_harm_ignores_tags {
    use super::*;

    /// A Felinor Unit that harm naming Felinor passes by.
    const WARDED: &str = "fvhl-warded-felinor";
    const FELINOR: &str = "fvhl-felinor";
    /// A Felinor and Human Unit only harm naming Felinor passes by.
    const BOTH_TAGS: &str = "fvhl-felinor-human";
    const PURGE_FELINORS: &str = "fvhl-purge-felinors";
    const PURGE_HUMANS: &str = "fvhl-purge-humans";

    fn ignores_felinor() -> Script {
        Script {
            static_flags: Some(StaticFlags {
                harm_ignores_tags: Some(vec![Tag::Felinor]),
                ..StaticFlags::default()
            }),
            ..Script::default()
        }
    }

    fn purge(tag: Tag) -> Script {
        cast(move || {
            effects::destroy_all(BoardScope {
                tags: Some(vec![tag]),
                ..BoardScope::default()
            })
        })
    }

    fn cards() -> Vec<(CardDef, Script)> {
        vec![
            (
                def(WARDED, 523_070, "Unit", Some((1, 3)), vec![Tag::Felinor]),
                ignores_felinor(),
            ),
            (
                def(FELINOR, 523_071, "Unit", Some((1, 3)), vec![Tag::Felinor]),
                Script::default(),
            ),
            (
                def(
                    BOTH_TAGS,
                    523_072,
                    "Unit",
                    Some((1, 3)),
                    vec![Tag::Felinor, Tag::Human],
                ),
                ignores_felinor(),
            ),
            (spell(PURGE_FELINORS, 523_073), purge(Tag::Felinor)),
            (spell(PURGE_HUMANS, 523_074), purge(Tag::Human)),
        ]
    }

    #[test]
    fn r5237009_a_harmful_filter_naming_the_tag_passes_the_card_by() {
        install(cards());
        let mut s = board(
            "r5237009-passed",
            json!({ "hand": [PURGE_FELINORS] }),
            json!({ "field": [WARDED, FELINOR] }),
        );
        let warded = lane_id(&s, P2, 1);
        let plain = lane_id(&s, P2, 2);
        assert!(tribal_hate_cannot_reach(
            s.state(),
            s.card(warded.as_str()),
            Some(&[Tag::Felinor][..]),
            None
        ));
        s.play(PURGE_FELINORS, json!({}));
        s.expect_in_zone(warded.as_str(), "field");
        s.expect_in_zone(plain.as_str(), "graveyard");
    }

    #[test]
    fn r5237009_a_card_without_the_flag_is_reached() {
        install(cards());
        let s = board("r5237009-plain", json!({}), json!({ "field": [FELINOR] }));
        let plain = lane_id(&s, P2, 1);
        assert!(!tribal_hate_cannot_reach(
            s.state(),
            s.card(plain.as_str()),
            Some(&[Tag::Felinor][..]),
            None
        ));
    }

    #[test]
    fn r5237009_a_filter_naming_another_tag_still_reaches_it() {
        install(cards());
        let mut s = board(
            "r5237009-other",
            json!({ "hand": [PURGE_HUMANS] }),
            json!({ "field": [BOTH_TAGS] }),
        );
        let both = lane_id(&s, P2, 1);
        assert!(!tribal_hate_cannot_reach(
            s.state(),
            s.card(both.as_str()),
            Some(&[Tag::Human][..]),
            None
        ));
        s.play(PURGE_HUMANS, json!({}));
        s.expect_in_zone(both.as_str(), "graveyard");
    }
}

mod r5237010_immune_to_tag {
    use super::*;

    /// A 1/6 Unit no Human card can affect or damage.
    const WARDED: &str = "fvhl-immune-to-humans";
    /// A Human Spell: 2 damage to every enemy Unit.
    const HUMAN_BLAST: &str = "fvhl-human-blast";
    /// The same with no tag.
    const PLAIN_BLAST: &str = "fvhl-plain-blast";
    /// A 3/3 Human Unit.
    const HUMAN_BRUTE: &str = "fvhl-human-brute";

    fn blast() -> Script {
        cast(|| effects::damage_all(json_as(json!({ "amount": BLAST_DAMAGE, "side": "enemy" }))))
    }

    fn cards() -> Vec<(CardDef, Script)> {
        vec![
            (
                def(WARDED, 523_080, "Unit", Some((1, 6)), Vec::new()),
                Script {
                    static_flags: Some(StaticFlags {
                        immune_to_tag: Some(Tag::Human),
                        ..StaticFlags::default()
                    }),
                    ..Script::default()
                },
            ),
            (
                def(HUMAN_BLAST, 523_081, "Spell", None, vec![Tag::Human]),
                blast(),
            ),
            (spell(PLAIN_BLAST, 523_082), blast()),
            (
                def(HUMAN_BRUTE, 523_083, "Unit", Some((3, 3)), vec![Tag::Human]),
                Script::default(),
            ),
        ]
    }

    /// The seat's forecast of `attacker` attacking `target`.
    fn forecast(s: &Scenario, attacker: &str, target: &str) -> AttackForecast {
        must(
            combat_forecast(s.state(), P1)
                .attacks
                .into_iter()
                .find(|entry| entry.attacker_id == attacker && entry.target_id == target),
            "the attack's forecast",
        )
    }

    #[test]
    fn r5237010_the_forecast_reads_a_human_strike_back_on_it_as_the_hit_does() {
        install(cards());
        let mut s = board(
            "r5237010-forecast-back",
            json!({ "field": [WARDED], "hand": [FILLER] }),
            json!({ "field": [HUMAN_BRUTE] }),
        );
        let (warded, brute) = (lane_id(&s, P1, 1), lane_id(&s, P2, 1));
        let shown = forecast(&s, &warded, &brute);
        assert_eq!((shown.dealt, shown.taken, shown.survives), (1, 0, true));
        s.attack(warded.as_str(), brute.as_str());
        s.expect_stats(warded.as_str(), json!({ "health": 6 }));
        s.expect_stats(brute.as_str(), json!({ "health": 2 }));
    }

    #[test]
    fn r5237010_the_forecast_reads_a_human_blow_on_it_as_the_hit_does() {
        install(cards());
        let mut s = board(
            "r5237010-forecast-blow",
            json!({ "field": [HUMAN_BRUTE], "hand": [FILLER] }),
            json!({ "field": [WARDED] }),
        );
        let (brute, warded) = (lane_id(&s, P1, 1), lane_id(&s, P2, 1));
        let shown = forecast(&s, &brute, &warded);
        assert_eq!((shown.dealt, shown.taken, shown.kills), (0, 1, false));
        s.attack(brute.as_str(), warded.as_str());
        s.expect_stats(warded.as_str(), json!({ "health": 6 }));
        s.expect_stats(brute.as_str(), json!({ "health": 2 }));
    }

    /// R5344003 (fuzz seed 1798, FvH #100.2): a Human's blow on it is no damage instance, so its Divine
    /// Shield stays up, forecast and hit alike; an untagged blow pops it.
    #[test]
    fn r5344003_a_blow_that_cannot_reach_it_pops_no_divine_shield_in_the_forecast_either() {
        install(cards());
        let mut s = board(
            "r5344003-shield",
            json!({ "field": [HUMAN_BRUTE, BIG_ON_FIELD], "hand": [FILLER] }),
            json!({ "field": [WARDED] }),
        );
        let (brute, big, warded) = (lane_id(&s, P1, 1), lane_id(&s, P1, 2), lane_id(&s, P2, 1));
        s.card_mut(warded.as_str())
            .granted_keywords
            .push(Keyword::DivineShield);
        assert!(!forecast(&s, &brute, &warded).pops, "the Human's blow");
        assert!(forecast(&s, &big, &warded).pops, "the plain blow");
        let shield_lost = |s: &Scenario| {
            s.last_events()
                .iter()
                .any(|event| matches!(event, GameEvent::DivineShieldLost { instance_id } if *instance_id == warded))
        };
        s.attack(brute.as_str(), warded.as_str());
        assert!(!shield_lost(&s), "the Human's blow pops nothing");
        s.attack(big.as_str(), warded.as_str());
        assert!(shield_lost(&s), "the plain blow pops the shield");
        s.expect_stats(warded.as_str(), json!({ "health": 6 }));
    }

    #[test]
    fn r5237010_a_card_whose_source_carries_the_tag_cannot_damage_it() {
        install(cards());
        let mut s = board(
            "r5237010-human",
            json!({ "hand": [HUMAN_BLAST] }),
            json!({ "field": [WARDED, WALL] }),
        );
        let warded = lane_id(&s, P2, 1);
        let wall = lane_id(&s, P2, 2);
        s.play(HUMAN_BLAST, json!({}));
        s.expect_stats(warded.as_str(), json!({ "health": 6 }));
        s.expect_stats(wall.as_str(), json!({ "health": 5 - BLAST_DAMAGE }));
    }

    #[test]
    fn r5237010_a_source_without_the_tag_still_damages_it() {
        install(cards());
        let mut s = board(
            "r5237010-plain",
            json!({ "hand": [PLAIN_BLAST] }),
            json!({ "field": [WARDED] }),
        );
        let warded = lane_id(&s, P2, 1);
        s.play(PLAIN_BLAST, json!({}));
        s.expect_stats(warded.as_str(), json!({ "health": 6 - BLAST_DAMAGE }));
    }

    #[test]
    fn r5237010_tag_cannot_reach_reads_the_sources_tags() {
        install(cards());
        let s = board(
            "r5237010-read",
            json!({ "hand": [HUMAN_BLAST, PLAIN_BLAST] }),
            json!({ "field": [WARDED, WALL] }),
        );
        let warded = s.unit_at(P2, 1);
        let wall = s.unit_at(P2, 2);
        let human = s.card(HUMAN_BLAST).clone();
        let plain = s.card(PLAIN_BLAST).clone();
        assert!(tag_cannot_reach(s.state(), Some(&human), &warded));
        assert!(
            !tag_cannot_reach(s.state(), Some(&plain), &warded),
            "a source without the tag"
        );
        assert!(
            !tag_cannot_reach(s.state(), None, &warded),
            "no source carries no tag"
        );
        assert!(
            !tag_cannot_reach(s.state(), Some(&human), &wall),
            "a card without the flag"
        );
    }
}

mod r5237011_log2_utility_all {
    use super::*;

    const BITS: &str = "fvhl-bits";

    pub fn bits(id: &'static str, index: u32, mode: Log2Utility) -> (CardDef, Script) {
        let script = Script {
            static_flags: Some(StaticFlags {
                log2_utility: Some(mode),
                ..StaticFlags::default()
            }),
            ..Script::default()
        };
        (def(id, index, "Field Spell", None, Vec::new()), script)
    }

    pub fn cost_now(s: &Scenario, card: &CardInstance) -> i32 {
        effective_cost(s.state(), card, CostOptions::default())
    }

    pub fn held(s: &Scenario, player: PlayerId, def_id: &str) -> CardInstance {
        must(
            s.hand(player).into_iter().find(|card| card.def_id == def_id),
            "the card in hand",
        )
    }

    #[test]
    fn r5237011_log2_utility_is_the_bit_length_and_leaves_n_at_or_below_0() {
        for (n, bits) in [(1, 1), (2, 2), (3, 2), (4, 3), (5, 3), (7, 3), (8, 4), (16, 5)] {
            assert_eq!(log2_utility(n), bits, "{n}");
        }
        for n in [0, -1, -5] {
            assert_eq!(log2_utility(n), n, "{n} is unchanged");
        }
    }

    #[test]
    fn r5237011_attack_health_and_own_cost_count_as_their_bit_length_on_both_sides() {
        install(vec![bits(BITS, 523_090, Log2Utility::All)]);
        let mut s = board(
            "r5237011-all",
            json!({ "hand": [BITS, BIG], "field": [BIG_ON_FIELD] }),
            json!({ "hand": [BIG], "field": [BIG_ON_FIELD] }),
        );
        let mine = lane_id(&s, P1, 1);
        let theirs = lane_id(&s, P2, 1);
        s.play(BITS, json!({}));
        let bit_stats = json!({ "attack": 3, "maxHealth": 4, "health": 4 });
        s.expect_stats(mine.as_str(), bit_stats.clone());
        s.expect_stats(theirs.as_str(), bit_stats);
        assert_eq!(cost_now(&s, &held(&s, P1, BIG)), 3, "your (4) costs (3)");
        assert_eq!(cost_now(&s, &held(&s, P2, BIG)), 3, "and so does theirs");
    }

    #[test]
    fn r5237011_a_unit_in_hand_keeps_its_printed_attack_and_health_while_its_cost_counts() {
        install(vec![bits(BITS, 523_090, Log2Utility::All)]);
        let mut s = board(
            "r5237011-hand",
            json!({ "hand": [BITS, BIG], "field": [BIG_ON_FIELD] }),
            json!({ "hand": [BIG] }),
        );
        let mine = lane_id(&s, P1, 1);
        s.play(BITS, json!({}));
        s.expect_stats(mine.as_str(), json!({ "attack": 3, "maxHealth": 4, "health": 4 }));
        for player in [P1, P2] {
            let card = held(&s, player, BIG);
            let view = jackioh_engine::layers::unit_view(s.state(), &card);
            assert_eq!(view.attack, 5, "{player:?}'s hand Unit keeps its printed Attack");
            assert_eq!(view.max_health, 8, "and its printed max Health");
            assert_eq!(cost_now(&s, &card), 3, "while its (4) cost counts as 3");
        }
    }

    #[test]
    fn r5237011_without_it_nothing_changes() {
        install(vec![bits(BITS, 523_090, Log2Utility::All)]);
        let mut s = board(
            "r5237011-none",
            json!({ "hand": [BIG], "field": [BIG_ON_FIELD] }),
            json!({}),
        );
        let mine = lane_id(&s, P1, 1);
        s.expect_stats(mine.as_str(), json!({ "attack": 5, "maxHealth": 8, "health": 8 }));
        assert_eq!(cost_now(&s, &held(&s, P1, BIG)), 4);
    }

    #[test]
    fn r5237011_a_damaged_unit_whose_health_falls_to_0_dies() {
        install(vec![bits(BITS, 523_090, Log2Utility::All)]);
        let mut s = board(
            "r5237011-dies",
            json!({ "hand": [BITS] }),
            json!({ "field": [{ "def": BIG_ON_FIELD, "damage": 4 }, BIG_ON_FIELD] }),
        );
        let damaged = lane_id(&s, P2, 1);
        let whole = lane_id(&s, P2, 2);
        s.play(BITS, json!({}));
        s.expect_in_zone(damaged.as_str(), "graveyard");
        s.expect_in_zone(whole.as_str(), "field");
    }

    #[test]
    fn r5237011_two_do_not_stack() {
        install(vec![bits(BITS, 523_090, Log2Utility::All)]);
        let mut s = board(
            "r5237011-two",
            json!({ "hand": [BITS, BITS], "field": [BIG_ON_FIELD] }),
            json!({}),
        );
        let mine = lane_id(&s, P1, 1);
        s.play(BITS, json!({}));
        s.play(BITS, json!({}));
        s.expect_stats(mine.as_str(), json!({ "attack": 3, "maxHealth": 4 }));
    }
}

mod r5237012_log2_utility_helpful {
    use super::r5237011_log2_utility_all::{bits, cost_now, held};
    use super::*;

    const HELPFUL: &str = "fvhl-bits-helpful";

    #[test]
    fn r5237012_only_your_costs_and_the_enemys_attack_and_health_are_transformed() {
        install(vec![bits(HELPFUL, 523_095, Log2Utility::Helpful)]);
        let mut s = board(
            "r5237012-helpful",
            json!({ "hand": [HELPFUL, BIG], "field": [BIG_ON_FIELD] }),
            json!({ "hand": [BIG], "field": [BIG_ON_FIELD] }),
        );
        let theirs = lane_id(&s, P2, 1);
        s.play(HELPFUL, json!({}));
        s.expect_stats(theirs.as_str(), json!({ "attack": 3, "maxHealth": 4 }));
        assert_eq!(cost_now(&s, &held(&s, P1, BIG)), 3);
    }

    #[test]
    fn r5237012_never_your_units_or_the_enemys_costs() {
        install(vec![bits(HELPFUL, 523_095, Log2Utility::Helpful)]);
        let mut s = board(
            "r5237012-not",
            json!({ "hand": [HELPFUL], "field": [BIG_ON_FIELD] }),
            json!({ "hand": [BIG] }),
        );
        let mine = lane_id(&s, P1, 1);
        s.play(HELPFUL, json!({}));
        s.expect_stats(mine.as_str(), json!({ "attack": 5, "maxHealth": 8 }));
        assert_eq!(cost_now(&s, &held(&s, P2, BIG)), 4);
    }
}

mod r5237013_plagiarized_keeps_the_recursion_log {
    use super::*;

    const PLAGIARIZED: &str = "fvhl-plagiarized";
    const HUMAN_CARD: &str = "fvhl-human-card";

    fn cards() -> Vec<(CardDef, Script)> {
        vec![
            (
                def(PLAGIARIZED, 523_100, "Spell", None, vec![Tag::Plagiarized]),
                Script::default(),
            ),
            (
                def(HUMAN_CARD, 523_101, "Spell", None, vec![Tag::Human]),
                Script::default(),
            ),
        ]
    }

    #[test]
    fn r5237013_kept_in_a_game_holding_a_plagiarized_card_and_no_infinite_assault_card() {
        assert!(RECURSION_LOG_TAGS.contains(&Tag::Plagiarized));
        install(cards());
        let mut s = board(
            "r5237013-kept",
            json!({ "hand": [FILLER], "library": [PLAGIARIZED, FILLER, FILLER, FILLER] }),
            json!({}),
        );
        assert!(jackioh_engine::recursion_log::kept(s.state()));
        s.play(FILLER, json!({}));
        assert!(s.state().players[P1].recursion.is_some(), "the play is logged");
    }

    #[test]
    fn r5237013_not_kept_in_a_game_with_neither() {
        install(cards());
        let mut s = board(
            "r5237013-not",
            json!({ "hand": [FILLER], "library": [HUMAN_CARD, FILLER, FILLER, FILLER] }),
            json!({}),
        );
        assert!(!jackioh_engine::recursion_log::kept(s.state()));
        s.play(FILLER, json!({}));
        assert!(s.state().players[P1].recursion.is_none());
    }
}

mod r7087000_a_chaos_table_casting_plagiarized_cards_keeps_the_recursion_log {
    use super::*;

    use jackioh_engine::recursion_log::{casts_log_readers, deaths_this_game, kept, played_this_game};

    const MAKER: &str = "fvhl-chaos-maker";

    /// A script-less Spell tagged Call to Chaos (R5698000) carrying `table`, in p1's library only.
    fn maker(table: &'static [subsystems::ChaosEffectDef]) -> Vec<(CardDef, Script)> {
        vec![(
            def(MAKER, 708_700, "Spell", None, vec![Tag::CallToChaos]),
            Script {
                chaos_table: Some(table),
                ..Script::default()
            },
        )]
    }

    /// p1 holds a filler and the maker in its library; a 1/1 a side, so one attack kills both.
    fn game(seed: &str) -> Scenario {
        board(
            seed,
            json!({ "hand": [FILLER], "field": [PAWN], "library": [MAKER, FILLER, FILLER, FILLER] }),
            json!({ "field": [PAWN] }),
        )
    }

    /// Plays the filler, then trades the two 1/1s.
    fn play_and_trade(s: &mut Scenario) {
        let mine = lane_id(s, P1, 1);
        let theirs = lane_id(s, P2, 1);
        s.play(FILLER, json!({}));
        s.attack(mine.as_str(), theirs.as_str());
        s.expect_in_zone(mine.as_str(), "graveyard");
        s.expect_in_zone(theirs.as_str(), "graveyard");
    }

    #[test]
    fn r7087000_kept_in_a_game_holding_a_chaos_table_that_casts_plagiarized_cards() {
        assert!(casts_log_readers(subsystems::CHAOS_FVH_EFFECTS));
        install(maker(subsystems::CHAOS_FVH_EFFECTS));
        let mut s = game("r7087000-kept");
        assert!(kept(s.state()), "the decked maker keeps the log from the start");
        play_and_trade(&mut s);
        let played: Vec<String> = played_this_game(s.state(), P1)
            .iter()
            .map(|play| play.def_id.clone())
            .collect();
        assert_eq!(played, vec![FILLER.to_string()], "the play is logged");
        assert_eq!(deaths_this_game(s.state(), P1).len(), 1, "p1's 1/1 is logged");
        assert_eq!(deaths_this_game(s.state(), P2).len(), 1, "p2's 1/1 is logged");
    }

    #[test]
    fn r7087000_not_kept_for_a_chaos_table_without_such_an_entry() {
        assert!(!casts_log_readers(subsystems::CHAOS_EFFECTS));
        install(maker(subsystems::CHAOS_EFFECTS));
        let mut s = game("r7087000-not");
        assert!(!kept(s.state()));
        play_and_trade(&mut s);
        assert!(s.state().players[P1].recursion.is_none());
        assert!(s.state().players[P2].recursion.is_none());
    }
}

mod r7186000_a_felinors_card_arriving_mid_game_reads_the_float_before_it {
    use super::*;

    use jackioh_engine::recursion_log::fvh_kept;
    use jackioh_engine::state::every_instance;

    /// A (0) Core Spell adding the set keeper to its caster's hand: the game's first set card.
    const BRING: &str = "fvhl-r7186-bring";
    /// A (0) Core Spell summoning `FVH_TOKEN` for its caster.
    const SUMMON: &str = "fvhl-r7186-summon";
    /// A vanilla 1/1 set Unit token, which ceases off the field (R11).
    const FVH_TOKEN: &str = "fvhl-r7186-token";

    fn fvh_token() -> CardDef {
        let face = json!({ "attack": 1, "health": 1, "keywords": [], "text": FVH_TOKEN });
        json_as(json!({
            "id": FVH_TOKEN,
            "index": "718602",
            "name": "fvhl-r7186-token (FvH lasting fixture)",
            "set": "Felinors vs Humans",
            "type": "Unit",
            "tags": ["Token"],
            "rarity": "Common",
            "token": true,
            "cost": 0,
            "base": face,
            "radiant": face,
        }))
    }

    fn cards() -> Vec<(CardDef, Script)> {
        vec![
            (
                spell(BRING, 718_600),
                cast(|| effects::add_to_hand(json_as(json!({ "defId": FVH_KEEPER })))),
            ),
            (
                spell(SUMMON, 718_601),
                cast(|| effects::summon(json_as(json!({ "defId": FVH_TOKEN })))),
            ),
            (fvh_token(), Script::default()),
        ]
    }

    /// No set card on either side; both libraries fillers only.
    fn game(seed: &str, p1: Value, p2: Value) -> Scenario {
        install(cards());
        let s = board(seed, p1, p2);
        assert!(!fvh_kept(s.state()), "no set card at setup");
        s
    }

    fn unspent(s: &Scenario, player: PlayerId) -> Option<i32> {
        s.state().players[player].turn_log.unspent_at_end
    }

    fn from_hand_of(s: &Scenario, id: &str) -> Option<(i32, i32)> {
        let event = must(
            s.last_events()
                .iter()
                .find(|event| matches!(event, GameEvent::CardPlayed { instance_id, .. } if instance_id == id))
                .cloned(),
            "the cardPlayed event",
        );
        let GameEvent::CardPlayed { from_hand, .. } = event else {
            unreachable!("matched a cardPlayed event");
        };
        from_hand.map(|place| (place.index, place.of))
    }

    #[test]
    fn r7186000_a_felinors_card_arriving_on_the_opponents_turn_reads_the_float_before_it() {
        let mut s = game(
            "r7186000-their-turn",
            json!({ "mana": 3, "hand": [FILLER] }),
            json!({ "hand": [BRING, FILLER] }),
        );
        s.end_turn();
        assert_eq!(s.state().players[P1].last_float, None, "not kept yet");
        s.play(BRING, json!({}));
        assert!(fvh_kept(s.state()), "the keeper is in p2's hand");
        assert_eq!(
            float_last_turn(s.state(), P1),
            3,
            "p1's Float from before the arrival"
        );
        s.end_turn();
        assert_eq!(s.state().active, P1);
        assert_eq!(
            s.state().players[P1].last_float,
            Some(3),
            "caught up as p1's turn began"
        );
        assert_eq!(
            float_last_turn(s.state(), P1),
            3,
            "still p1's last turn through their next"
        );
        assert_eq!(
            float_last_turn(s.state(), P2),
            must(unspent(&s, P2), "p2's Float")
        );
    }

    #[test]
    fn r7186000_a_felinors_card_arriving_on_its_controllers_turn_reads_0_until_that_cleanup() {
        let mut s = game(
            "r7186000-own-turn",
            json!({ "mana": 3, "hand": [FILLER], "library": [BRING, FILLER, FILLER, FILLER, FILLER, FILLER] }),
            json!({ "hand": [FILLER] }),
        );
        s.end_turn().end_turn();
        let theirs = must(unspent(&s, P2), "p2's Float");
        s.play(BRING, json!({}));
        assert!(fvh_kept(s.state()));
        assert_eq!(
            float_last_turn(s.state(), P1),
            0,
            "p1's last Float was cleared as this turn began, unkept"
        );
        assert_eq!(float_last_turn(s.state(), P2), theirs, "p2's last Float");
        s.end_turn();
        let mine = must(unspent(&s, P1), "p1's Float");
        assert_eq!(s.state().players[P1].last_float, Some(mine));
        assert_eq!(float_last_turn(s.state(), P1), mine);
    }

    #[test]
    fn r7186000_the_float_keeps_being_written_after_the_last_felinors_card_ceases() {
        let mut s = game(
            "r7186000-ceases",
            json!({ "mana": 3, "hand": [FILLER], "field": [PAWN] }),
            json!({ "hand": [SUMMON, FILLER] }),
        );
        s.end_turn();
        s.play(SUMMON, json!({}));
        let token = lane_id(&s, P2, 1);
        s.end_turn();
        assert_eq!(s.state().players[P1].last_float, Some(3));
        let pawn = lane_id(&s, P1, 1);
        s.attack(pawn.as_str(), token.as_str());
        assert!(
            !every_instance(s.state()).any(|card| card.def_id == FVH_TOKEN),
            "the token ceased (R11)"
        );
        assert!(
            fvh_kept(s.state()),
            "a kept Float keeps the record with no set card left"
        );
        s.end_turn();
        let mine = must(unspent(&s, P1), "p1's Float");
        assert_ne!(mine, 3, "the test needs a new Float");
        assert_eq!(s.state().players[P1].last_float, Some(mine), "never stale");
        assert_eq!(float_last_turn(s.state(), P1), mine);
    }

    #[test]
    fn r7186000_a_game_with_no_felinors_card_writes_neither_record() {
        let mut s = game(
            "r7186000-none",
            json!({ "mana": 3, "hand": [FILLER, FILLER, FILLER] }),
            json!({ "hand": [FILLER, FILLER] }),
        );
        let mut played = Vec::new();
        for _ in 0..2 {
            for player in [P1, P2] {
                let hand = s.hand(player);
                let edge = must(hand.last().cloned(), "a card to play");
                s.play(edge.clone(), json!({}));
                played.push(from_hand_of(&s, &edge.id));
                s.end_turn();
                // Read through the cleanup's own record, written in every game.
                assert_eq!(
                    float_last_turn(s.state(), player),
                    must(unspent(&s, player), "the Float")
                );
            }
        }
        assert!(!fvh_kept(s.state()));
        assert_eq!(played, vec![None; 4], "no play records its hand place");
        for player in [P1, P2] {
            assert_eq!(s.state().players[player].last_float, None);
        }
        let serialized = must(serde_json::to_string(s.state()).ok(), "the state as JSON");
        assert!(!serialized.contains("lastFloat"), "no Float in the state");
    }

    #[test]
    fn r7186000_hand_place_is_recorded_from_the_first_felinors_cards_arrival() {
        let mut s = game(
            "r7186000-hand",
            json!({ "hand": [BRING, FILLER, FILLER] }),
            json!({ "hand": [FILLER] }),
        );
        let hand = s.hand(P1);
        s.play(hand[2].clone(), json!({}));
        assert_eq!(from_hand_of(&s, &hand[2].id), None, "before the arrival");
        s.play(hand[0].clone(), json!({}));
        assert_eq!(
            from_hand_of(&s, &hand[0].id),
            None,
            "announced before its Cry brings the keeper"
        );
        assert!(fvh_kept(s.state()));
        s.play(hand[1].clone(), json!({}));
        assert_eq!(from_hand_of(&s, &hand[1].id), Some((0, 2)), "after it");
    }
}
