//! SPEC §8.12 S+ #17 Smoothie (R1420; R3558003, R3566001, R4440006, R7600000).
//! E8's `fuseRandomInto` with `unfusedOnly`, `asText`: added to a hand, two random Fruit Spells are
//! drawn and their text minted as a definition of its own (R1850000's record), so it stays a Smoothie,
//! no fusion. Played, each Fruit's effect runs in turn, each asking its own targets (R77). The pool
//! excludes both Smoothies (R3566001) and this card (R387); a filled one is not refilled, and its record
//! resets on landing (R215). Radiant Fruits go in Radiant (R469). `script_v0_6_11d` fused them (R767000).
//! The Fruits are of the pool's simplest level, both from the one narrowed pool (`simplest`, R5560000);
//! `script_before_5560` drew every Fruit Spell (R767000). R6216002: until #9280 it Overloaded by its declared
//! `mana` as it resolved, filled (the record's `overloadKey`) or not (its own Cry), kept by `script_before_9280`
//! (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-017";

const FRUITS: i32 = 2;

/// R3566001: the Fruit Spells a Smoothie is filled from.
pub(crate) fn fruit_pool() -> Value {
    json!({
        "tags": ["Fruit"],
        "type": "Spell",
        "excludeDefId": [ID, super::c018_large_smoothie::ID],
    })
}

/// R6216002: the number its Overload reads.
const OVERLOAD_KEY: &str = "mana";

/// `count` random Fruits: their text it gains (R4440006), or, `as_text` false, fused (R3558003); only the
/// pool's simplest with `simplest` (R5560000); with `overload`, it Overloads by its `mana` (R6216002).
fn filled(count: i32, radiant: bool, as_text: bool, simplest: bool, overload: bool) -> Script {
    Script {
        cry: overload.then(|| {
            hook(|ctx| {
                vec![next_turn_mana(json_as(
                    json!({ "amount": -param(&*ctx, OVERLOAD_KEY) }),
                ))]
            })
        }),
        enters_hand: Some(hook(move |_ctx| {
            let mut args = json!({
                "into": { "target": { "of": "self" } },
                "query": fruit_pool(),
                "count": count,
                "unfusedOnly": true,
                "radiant": radiant,
                "simplest": simplest,
            });
            if as_text {
                args["asText"] = json!(true);
            }
            if overload {
                args["overloadKey"] = json!(OVERLOAD_KEY);
            }
            vec![fuse_random_into(json_as(args))]
        })),
        ..Script::default()
    }
}

/// R6216002: the pool's simplest Fruits, and its Overload: S+ #18's, and this card's before #9280.
pub(crate) fn overloading_smoothie(count: i32, radiant: bool) -> Script {
    filled(count, radiant, true, true, true)
}

/// The pool's simplest Fruits, no Overload.
pub(crate) fn simplest_smoothie(count: i32, radiant: bool) -> Script {
    filled(count, radiant, true, true, false)
}

/// R767000: the whole pool's Fruits, as before R5560000.
pub(crate) fn smoothie_before_5560(count: i32, radiant: bool) -> Script {
    filled(count, radiant, true, false, false)
}

/// R767000: through v0.6.11d, `count` Fruits fused into the card (R3558003).
pub(crate) fn smoothie_v0_6_11d(count: i32, radiant: bool) -> Script {
    filled(count, radiant, false, false, false)
}

pub fn script() -> CardScripts {
    CardScripts {
        base: simplest_smoothie(FRUITS, false),
        radiant: simplest_smoothie(FRUITS, true),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: overloading_smoothie(FRUITS, false),
        radiant: overloading_smoothie(FRUITS, true),
    }
}

/// R767000: before issue #6216 it had no Overload (R6216002); `KEPT_SCRIPTS` keeps it.
pub fn script_before_6216() -> CardScripts {
    CardScripts {
        base: simplest_smoothie(FRUITS, false),
        radiant: simplest_smoothie(FRUITS, true),
    }
}

/// R767000: before issue #5560 its Fruits were any of the pool (R5560000); `KEPT_SCRIPTS` keeps it.
pub fn script_before_5560() -> CardScripts {
    CardScripts {
        base: smoothie_before_5560(FRUITS, false),
        radiant: smoothie_before_5560(FRUITS, true),
    }
}

/// R767000: through v0.6.11d.
pub fn script_v0_6_11d() -> CardScripts {
    CardScripts {
        base: smoothie_v0_6_11d(FRUITS, false),
        radiant: smoothie_v0_6_11d(FRUITS, true),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::state::PlayRecord;
    use jackioh_engine::subsystems::fuse::fused_ingredients;
    use jackioh_engine::subsystems::unit_text::unit_text_of;
    use jackioh_engine::testkit::golden::{events_text, view_texts};

    /// Fruits that add cards to a hand and ask for no target.
    const ADDING_FRUITS: &[&str] = &[
        "classicplus-058",
        "classicplus-065",
        "classicplus-066",
        "meditative-055",
    ];

    pub(crate) fn handed(seed: &str, id: &str, radiant: bool) -> (Scenario, CardInstance) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [FILLER], "library": [{ "def": id, "radiant": radiant }, FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.start_turn();
        let card = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id != FILLER)
            .expect("it was drawn");
        (s, card)
    }

    /// R4440006: the Fruits whose text `card` gained, in order; it is still `own`.
    pub(crate) fn fruits_in(s: &Scenario, card: &CardInstance, own: &str) -> Vec<String> {
        assert_eq!(card.def_id, own, "it stays itself");
        assert!(
            fused_ingredients(s.state(), &card.def_id).is_none(),
            "it is no fusion"
        );
        let gained = unit_text_of(card).expect("a filled Smoothie runs its Fruits' text");
        fused_ingredients(s.state(), &gained.def_id).expect("the Fruits' fusion, minted alone")
    }

    pub(crate) fn gained_text(s: &Scenario, card: &CardInstance) -> String {
        let gained = unit_text_of(card).expect("a filled Smoothie");
        let def = def_of(Some(s.state()), &gained.def_id).clone();
        if gained.radiant {
            def.radiant.text
        } else {
            def.base.text
        }
    }

    pub(crate) fn assert_fruits(s: &Scenario, fruits: &[String], count: usize) {
        assert_eq!(fruits.len(), count, "{fruits:?}");
        for fruit in fruits {
            let def = def_of(Some(s.state()), fruit);
            assert!(def.tags.contains(&Tag::Fruit), "{fruit}");
            assert_eq!(def.type_, CardType::Spell, "{fruit}");
            assert!(set_ships(def.set), "{fruit}");
            assert!(
                ![
                    super::ID,
                    crate::scripts::stinkyscape_plus::c018_large_smoothie::ID
                ]
                .contains(&fruit.as_str()),
                "{fruit}: never a Smoothie"
            );
        }
    }

    /// R5560000: the Fruit Spells' simplest level, which a Smoothie draws from, and the Fruits of it.
    pub(crate) fn simplest() -> (Option<Complexity>, Vec<String>) {
        crate::register_all();
        let pool = crate::query::query(&json_as(super::fruit_pool()));
        let level = simplest_level(&pool);
        let ids = pool
            .iter()
            .filter(|def| complexity_of(&def.id) == level)
            .map(|def| def.id.clone())
            .collect();
        (level, ids)
    }

    /// R5560000: six seeds' Fruits of the Smoothie `id` on the `radiant` face, each of the pool's simplest
    /// level, Simple.
    pub(crate) fn all_simplest(id: &str, radiant: bool) {
        let (level, ids) = simplest();
        assert_eq!(level, Some(Complexity::Simple));
        for n in 0..6 {
            let (s, card) = handed(&format!("r5560000-{id}-{n}"), id, radiant);
            for fruit in fruits_in(&s, &card, id) {
                assert!(ids.contains(&fruit), "r5560000-{id}-{n}: {fruit}");
                assert_eq!(complexity_of(&fruit), level, "r5560000-{id}-{n}: {fruit}");
            }
        }
    }

    /// R767000, R5560000: under `kept`, the Smoothie `id`'s script before issue #5560, some Fruit is past the
    /// simplest level, so the games played on it fold as they were.
    pub(crate) fn kept_draws_past_the_simplest_level(id: &str, kept: CardScripts) {
        let (level, _) = simplest();
        crate::under_kept(id, kept, || {
            let picks: Vec<String> = (0..8)
                .flat_map(|n| {
                    let (s, card) = handed(&format!("r5560000-{id}-kept-{n}"), id, false);
                    fruits_in(&s, &card, id)
                })
                .collect();
            assert!(
                picks.iter().any(|fruit| complexity_of(fruit) > level),
                "{picks:?}"
            );
        });
    }

    /// R5560000: since issue #5560 both Fruits are of the pool's simplest level, from the one narrowed pool.
    #[test]
    fn r5560000_its_picks_are_of_the_simplest_level() {
        all_simplest(ID, false);
    }

    /// R5560000: the Radiant face's Fruits are of the simplest level too.
    #[test]
    fn r5560000_radiant_picks_are_of_the_simplest_level() {
        all_simplest(ID, true);
    }

    /// R767000, R5560000: the script kept before issue #5560 draws every Fruit Spell.
    #[test]
    fn r5560000_the_script_kept_before_issue_5560_draws_past_the_simplest_level() {
        kept_draws_past_the_simplest_level(ID, super::script_before_5560());
    }

    #[test]
    fn r3566001_r4440006_added_to_a_hand_it_stays_itself_gains_two_fruits_text_and_keeps_its_price() {
        for n in 0..8 {
            let (s, card) = handed(&format!("r3566001-smoothie-{n}"), ID, false);
            let fruits = fruits_in(&s, &card, ID);
            assert_fruits(&s, &fruits, 2);
            let text = gained_text(&s, &card);
            for fruit in &fruits {
                assert!(text.contains(&crate::card_def(fruit).base.text), "{n}: {fruit}");
            }
            assert_eq!(def_of(Some(s.state()), &card.def_id).name, "Smoothie");
            assert_eq!(effective_cost(s.state(), &card, Default::default()), 4);
        }
    }

    #[test]
    fn r3566001_r4440006_radiant_it_gains_its_fruits_radiant_text() {
        for n in 0..4 {
            let (s, card) = handed(&format!("r3566001-smoothie-radiant-{n}"), ID, true);
            assert!(card.radiant);
            let fruits = fruits_in(&s, &card, ID);
            assert_fruits(&s, &fruits, 2);
            let text = gained_text(&s, &card);
            for fruit in &fruits {
                assert!(text.contains(&crate::card_def(fruit).radiant.text), "{fruit}");
            }
        }
    }

    /// R4440006: its owner's view shows the Fruits' text (`copies`); the opponent's names nothing.
    #[test]
    fn r4440006_its_owner_sees_the_fruits_text_and_the_opponent_sees_none_of_it() {
        let (s, card) = handed("r4440006-view", ID, false);
        let gained = unit_text_of(&card).expect("filled");
        let mine = serde_json::to_value(s.view(P1)).unwrap_or_default();
        let shown = mine["you"]["hand"]
            .as_array()
            .and_then(|hand| {
                hand.iter()
                    .find(|entry| entry["instanceId"] == card.id.as_str())
                    .cloned()
            })
            .expect("in its owner's hand");
        assert_eq!(shown["defId"], ID);
        assert_eq!(shown["copies"]["defId"], gained.def_id.as_str());
        let theirs = serde_json::to_value(s.view(PlayerId::P2)).unwrap_or_default();
        assert!(
            !theirs.to_string().contains(&gained.def_id),
            "the opponent reads no Fruit"
        );
    }

    /// R4440006: played, it does its Fruits' effects, plays no Fruit and lands as itself, record reset (R215).
    #[test]
    fn r4440006_played_it_does_its_fruits_effects_plays_no_fruit_and_lands_as_a_smoothie() {
        let found = (0..200).find_map(|n| {
            let (s, card) = handed(&format!("r4440006-play-{n}"), ID, false);
            let fruits = fruits_in(&s, &card, ID);
            fruits
                .iter()
                .all(|fruit| ADDING_FRUITS.contains(&fruit.as_str()))
                .then_some((s, card, fruits))
        });
        let (mut s, card, fruits) = found.expect("a seed whose Fruits both add cards");
        s.state_mut().players.p1.mana.current = MAX_MANA;
        let before = s.hand(P1).len();
        s.play(card.id.as_str(), json!({}));
        let played: Vec<String> =
            collect_events!(s.events(), GameEvent::CardPlayed { def_id, .. } => def_id.clone());
        for fruit in &fruits {
            assert!(!played.contains(fruit), "{fruit} is not played");
        }
        assert!(played.contains(&ID.to_string()));
        assert!(s.hand(P1).len() > before, "{fruits:?} added cards to the hand");
        let landed = s
            .pile(P1, "graveyard")
            .into_iter()
            .find(|entry| entry.id == card.id)
            .expect("it lands in its owner's graveyard");
        assert_eq!(landed.def_id, ID);
        assert!(unit_text_of(&landed).is_none(), "R215 resets its record");
    }

    fn runs_seen(s: &Scenario, seat: PlayerId, card: &str) -> Vec<Option<Vec<PlayRecord>>> {
        collect_events!(
            s.view(seat).events,
            GameEvent::CardPlayed { instance_id, runs, .. } if instance_id == card => runs.clone()
        )
    }

    fn no_leak(s: &Scenario) {
        for seat in [P1, P2] {
            let view = s.view(seat);
            let legal = legal_actions(s.state(), seat);
            assert_eq!(
                hidden_information_violations(s.state(), seat, &view, &legal),
                Vec::<String>::new(),
                "{seat:?}"
            );
        }
    }

    /// R7600000: played, its `cardPlayed` names its Fruits on its face to both seats, leaking nothing.
    pub(crate) fn names_its_fruits_once_played(id: &str, count: usize, radiant: bool) {
        let (mut s, card) = handed(&format!("r7600000-{id}-{radiant}"), id, radiant);
        let fruits = fruits_in(&s, &card, id);
        assert_fruits(&s, &fruits, count);
        s.state_mut().players.p1.library[0].def_id = fruits[0].clone();
        s.state_mut().players.p1.mana.current = MAX_MANA;
        let play = s.plays_of(card.id.as_str()).into_iter().next().expect("a legal play");
        s.act(play, P1, "play the Smoothie");
        let named: Vec<PlayRecord> = fruits
            .iter()
            .map(|fruit| PlayRecord {
                def_id: fruit.clone(),
                radiant,
            })
            .collect();
        for seat in [P1, P2] {
            assert_eq!(runs_seen(&s, seat, &card.id), vec![Some(named.clone())], "{seat:?}");
        }
        no_leak(&s);
        assert!(!events_text(s.events()).contains("\"runs\""));
        for text in view_texts(s.state()) {
            assert!(!text.contains("\"runs\""));
        }
    }

    #[test]
    fn r7600000_played_its_cardplayed_names_its_two_fruits_to_both_seats() {
        names_its_fruits_once_played(ID, 2, false);
        names_its_fruits_once_played(ID, 2, true);
    }

    /// R7600000: in a hand the opponent reads no `copies` and no Fruit.
    #[test]
    fn r7600000_in_hand_the_opponent_reads_no_copies_and_no_fruit() {
        for radiant in [false, true] {
            let (s, card) = handed(&format!("r7600000-hand-{radiant}"), ID, radiant);
            let gained = unit_text_of(&card).expect("filled");
            let theirs = serde_json::to_value(s.view(P2)).unwrap_or_default().to_string();
            assert!(!theirs.contains("\"copies\""), "{theirs}");
            assert!(!theirs.contains(&gained.def_id));
            for fruit in fruits_in(&s, &card, ID) {
                assert!(!theirs.contains(&format!("\"{fruit}\"")), "{fruit}");
            }
        }
    }

    /// R7600000, R97: a play its opponent can no longer read names no Fruit.
    #[test]
    fn r7600000_a_play_unread_since_names_no_fruits() {
        let found = (0..200).find_map(|n| {
            let (s, card) = handed(&format!("r7600000-unread-{n}"), ID, false);
            let fruits = fruits_in(&s, &card, ID);
            fruits
                .iter()
                .all(|fruit| ADDING_FRUITS.contains(&fruit.as_str()))
                .then_some((s, card))
        });
        let (mut s, card) = found.expect("a seed whose Fruits ask no target");
        s.state_mut().players.p1.mana.current = MAX_MANA;
        s.play(card.id.as_str(), json!({}));
        assert!(matches!(runs_seen(&s, P2, &card.id).as_slice(), [Some(_)]));
        let side = &mut s.state_mut().players.p1;
        let at = side
            .graveyard
            .iter()
            .position(|entry| entry.id == card.id)
            .expect("it landed");
        let mut landed = side.graveyard.remove(at);
        landed.zone = Zone::Library { player: P1 };
        side.library.push(landed);
        let plays: Vec<Option<Vec<PlayRecord>>> =
            collect_events!(s.view(P2).events, GameEvent::CardPlayed { runs, .. } => runs.clone());
        assert!(!plays.is_empty(), "its play is still in the window, hidden");
        assert!(plays.iter().all(Option::is_none), "{plays:?}");
        assert!(runs_seen(&s, P2, &card.id).is_empty(), "its id is hidden");
        no_leak(&s);
    }

    /// R6216002: its caster's next-refresh rider once the Smoothie `id`, drawn and filled, is played: its
    /// record pointed at Three Grapes, which asks no target, or (`filled` false) taken off.
    pub(crate) fn rider_after_play(id: &str, seed: &str, filled: bool, radiant: bool) -> i32 {
        const THREE_GRAPES: &str = "classicplus-065";
        let key = jackioh_engine::subsystems::unit_text::UNIT_TEXT_KEY;
        let (mut s, card) = handed(seed, id, radiant);
        let live = s.card_mut(card.id.as_str());
        if filled {
            let record = live
                .memory
                .get_mut(key)
                .and_then(Value::as_object_mut)
                .expect("filled");
            record.insert("defId".to_string(), json!(THREE_GRAPES));
        } else {
            live.memory.shift_remove(key);
        }
        s.state_mut().players.p1.mana.current = MAX_MANA;
        s.play(card.id.as_str(), json!({}));
        s.state().players[P1].mana.next_turn_mod
    }

    /// R6216002: the Smoothie `id` Overloads by `overload` as it resolves, filled (its record's key) or not
    /// (its own Cry), on both faces; the kept script (R767000) by none.
    pub(crate) fn overloads(id: &str, overload: i32, kept: CardScripts) {
        for (filled, radiant) in [(true, false), (false, false), (true, true), (false, true)] {
            let seed = format!("r6216002-{id}-{filled}-{radiant}");
            let rider = rider_after_play(id, &seed, filled, radiant);
            assert_eq!(rider, -overload, "filled {filled}, radiant {radiant}");
            let before = crate::under_kept(id, kept.clone(), || rider_after_play(id, &seed, filled, radiant));
            assert_eq!(before, 0, "kept, filled {filled}, radiant {radiant}");
        }
    }

    /// R6216002, R767000: from #6216 until #9280 it Overloaded (1); now, and before #6216, by none.
    #[test]
    fn r6216002_r767000_the_script_kept_before_9280_overloads_1_filled_or_not_and_the_others_none() {
        for (filled, radiant) in [(true, false), (false, false), (true, true), (false, true)] {
            let seed = format!("r6216002-{ID}-{filled}-{radiant}");
            let rider = || rider_after_play(ID, &seed, filled, radiant);
            assert_eq!(rider(), 0, "filled {filled}, radiant {radiant}");
            let kept = crate::under_kept_as(
                ID,
                super::script_before_9280(),
                |def| {
                    def.params = json_as(json!([
                        { "key": "mana", "base": 1, "radiant": 1, "better": "down", "step": 1, "min": 1 }
                    ]));
                },
                rider,
            );
            assert_eq!(kept, -1, "before #9280, filled {filled}, radiant {radiant}");
            let first = crate::under_kept(ID, super::script_before_6216(), rider);
            assert_eq!(first, 0, "before #6216, filled {filled}, radiant {radiant}");
        }
    }

    #[test]
    fn r767000_the_script_kept_for_v0_6_11d_fuses_its_fruits_into_it() {
        crate::under_kept(ID, super::script_v0_6_11d(), || {
            let (s, card) = handed("r767000-smoothie-kept", ID, false);
            assert_ne!(card.def_id, ID, "a fusion");
            let ingredients = fused_ingredients(s.state(), &card.def_id).expect("a filled Smoothie");
            assert!(ingredients.contains(&ID.to_string()), "{ingredients:?}");
            assert_eq!(ingredients.len(), 3, "{ingredients:?}");
            assert!(unit_text_of(&card).is_none());
        });
    }
}
