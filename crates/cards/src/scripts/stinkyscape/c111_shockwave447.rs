//! Stinkyscape #111 Shockwave447 (SPEC §8.10 row 111). (4) Unit, Human, Acclaimed, Mythic, 4/7 → 8/14.
//!   Base:    "Has {keywords|random combat keyword|random combat keywords}.\nCry: Replace both
//!            players' hands with random complicated cards." — keywords 3
//!   Radiant: "… Cry: Replace both players' hands with random complicated cards. Make yours Radiant." — 3
//!
//! The Aura is M #65 Keymaster Keenus's (R781004): §10.4's layers read with no rng, so the keywords are
//! drawn as it arrives on the field (played, summoned, Flickered, back through Reborn, or made there by a
//! Transform, R4991000), different ones from the combat keyword pool, none it has, into one list kept on
//! it until it leaves the field (R78).
//! The Aura gives the first `keywords` of it: a Buff of the number, a number set higher or the Radiant
//! face draws only the rest, a lower number takes the newest off and the number back returns them
//! (R3778000). The Aura reads them back (`conditionalKeywords`), so a Vanilla takes them.
//! Cry (R1): C+ #65.5's `replace_hand_with_random` for each player, its controller's first: each hand is
//! moved to its owner's graveyard (no discard) and as many random cards of
//! `{ complexity: ["Complicated", "Busted"] }` (R5558000, R5559000: the alias `complicated: true`
//! draws as R1846000 drew) added, repeats allowed (R60), never this card (R387); an empty hand gets
//! none (R129). The pool is the sets that ship, as no `everySet` is asked (R1846001). The Radiant
//! face makes its
//! controller's new cards Radiant, the opponent's not. The count is the declared `keywords` (R386).

use jackioh_engine::effects::{
    DrawCombatKeywordsArgs, aura_combat_keywords, draw_combat_keywords, drawn_combat_keywords,
    top_up_combat_keywords,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-111";

/// R781004, R4991000: what the Aura draws on as it arrives (`self_arrived_on_field`): a `summoned`, or
/// the `transformed` of a Transform that made it on the field. The kept scripts draw on `summoned` alone.
const ARRIVALS: &[GameEventType] = &[GameEventType::Summoned, GameEventType::Transformed];

/// R3778000: `top_up` draws what the number asks beyond the list; the kept script's draw keeps any it
/// holds (R781004).
fn draw_on_arrival(top_up: bool, on: &[GameEventType]) -> TriggerDef {
    TriggerDef::new(
        "shockwave447-combat-keywords",
        on,
        move |ctx, event| {
            if !self_arrived_on_field(ctx, event) {
                return vec![];
            }
            let args = DrawCombatKeywordsArgs {
                count: param(&*ctx, "keywords"),
                key: None,
            };
            vec![if top_up {
                top_up_combat_keywords(args)
            } else {
                draw_combat_keywords(args)
            }]
        },
    )
    .with_when(|ctx, event| self_arrived_on_field(ctx, event))
}

fn shockwave(radiant: bool, top_up: bool, on: &[GameEventType]) -> Script {
    Script {
        triggers: vec![draw_on_arrival(top_up, on)],
        // R3778000: a Buff, a number set or the Radiant face that raises its number draws the rest.
        combat_keywords_follow: top_up.then_some("keywords"),
        conditional_keywords: Some(if top_up {
            read_hook(|args| aura_combat_keywords(&args, "keywords", None))
        } else {
            read_hook(|args| drawn_combat_keywords(args.self_, None))
        }),
        cry: Some(hook(move |_ctx| {
            let mut yours = json!({ "query": { "complexity": ["Complicated", "Busted"] } });
            if radiant {
                yours["radiant"] = json!(true);
            }
            vec![
                replace_hand_with_random(json_as(yours)),
                replace_hand_with_random(json_as(json!({ "query": { "complexity": ["Complicated", "Busted"] }, "player": "enemy" }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: shockwave(false, true, ARRIVALS),
        radiant: shockwave(true, true, ARRIVALS),
    }
}

/// R4991000: in every version before this change's, a Shockwave447 a Transform made drew nothing;
/// `KEPT_SCRIPTS` folds those replays under it, keyed by the change's fragment (R767000, R4779000).
pub fn script_before_transform_draw() -> CardScripts {
    CardScripts {
        base: shockwave(false, true, &[GameEventType::Summoned]),
        radiant: shockwave(true, true, &[GameEventType::Summoned]),
    }
}

/// R767000: through v0.6.0c the Aura drew once as it arrived and kept its keywords whatever its
/// number did (R781004); `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_6_0c() -> CardScripts {
    CardScripts {
        base: shockwave(false, false, &[GameEventType::Summoned]),
        radiant: shockwave(true, false, &[GameEventType::Summoned]),
    }
}

// Stinkyscape #111 Shockwave447 — SPEC §8.10 row 111, BUILD M12 row S 111 (R1846000, R781004).
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::catalog::is_complicated;
    use jackioh_engine::testkit::*;

    use crate::{filler, ids, scenario};

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const FILLER: &str = "core-005"; // Stockpile: a Spell
    use crate::BOOK_OF_BUFF;
    const VANILLA: &str = "core-008"; // Mr. Vanilla

    fn played(radiant: bool, seed: &str, theirs: usize) -> (Scenario, Vec<String>, Vec<String>) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER, VANILLA], "library": filler(6), "mana": 10 },
            "p2": { "hand": vec![FILLER; theirs], "library": filler(6) },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        let mine: Vec<String> = s.hand(P1).into_iter().skip(1).map(|card| card.id).collect();
        let their: Vec<String> = s.hand(P2).into_iter().map(|card| card.id).collect();
        s.play(ID, json!({ "zone": 1 }));
        (s, mine, their)
    }

    fn me(s: &Scenario) -> String {
        s.unit(P1, 1).expect("Shockwave447").id
    }

    fn drawn(s: &Scenario, id: &str) -> Vec<KeywordKind> {
        drawn_combat_keywords(s.card(id), None)
            .iter()
            .map(Keyword::kind)
            .collect()
    }

    /// R3778000: the drawn keywords it acts with, in draw order: what its Aura gives.
    fn aura(s: &Scenario, id: &str) -> Vec<KeywordKind> {
        let acting: Vec<KeywordKind> = keywords_of(s.state(), s.card(id)).iter().map(Keyword::kind).collect();
        drawn(s, id).into_iter().filter(|kind| acting.contains(kind)).collect()
    }

    /// Shockwave447 on the field and, as its Cry replaces the hands, the Book of Buff drawn the next turn
    /// (a library's first card is drawn first).
    fn with_book(seed: &str) -> (Scenario, String) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [ID], "library": [BOOK_OF_BUFF, FILLER, FILLER, FILLER], "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        s.play(ID, json!({ "zone": 1 }));
        s.end_turn();
        s.end_turn();
        let id = me(&s);
        (s, id)
    }

    /// (1) Spell: Transform a permanent into one that costs (1) more (S+ #104 Tireless Cultivation).
    const CULTIVATION: &str = "stinkyscapeplus-104";
    /// (3) 4/6 Unit with no keywords, which a Transform may touch: one costing (1) more costs (4), as
    /// Shockwave447 does.
    const RENO: &str = "core-053";

    /// Tireless Cultivation cast on p1's Reno on `seed`: the id of the Unit standing in its zone after, and
    /// both hands' ids before the cast, Tireless Cultivation's left out.
    fn cultivated(seed: &str) -> (Scenario, String, Vec<String>, Vec<String>) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [CULTIVATION, FILLER], "field": [RENO], "library": filler(6), "mana": 10 },
            "p2": { "hand": [FILLER, FILLER], "library": filler(6) },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        let mine = ids(&s.hand(P1)[1..]);
        let theirs = ids(&s.hand(P2));
        let old = me(&s);
        s.play(CULTIVATION, pick::targets(pick::id(&old)));
        let id = me(&s);
        (s, id, mine, theirs)
    }

    /// The first seed whose Tireless Cultivation turns the Reno into Shockwave447.
    fn shockwave_seed() -> String {
        seed_where("shockwave-4991", |seed| {
            let (s, id, _, _) = cultivated(seed);
            s.card(id.as_str()).def_id == ID
        })
    }

    /// R4991000: a Transform's new card on the field arrives (R4816000), so the Aura draws its 3 (R781004);
    /// it is no summon, so the Cry replaces neither hand (R1).
    #[test]
    fn r4991000_a_transform_that_makes_it_on_the_field_draws_3_and_runs_no_cry() {
        let seed = shockwave_seed();
        let (s, id, mine, theirs) = cultivated(&seed);

        let three = drawn(&s, &id);
        assert_eq!(three.len(), 3, "{three:?}");
        let mut unique = three.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), 3, "different ones: {three:?}");
        assert_eq!(aura(&s, &id), three, "the Aura gives them");
        assert_eq!(ids(&s.hand(P1)), mine, "no Cry replaced your hand");
        assert_eq!(ids(&s.hand(P2)), theirs, "nor theirs");

        let (again, again_id, _, _) = cultivated(&seed);
        assert_eq!(drawn(&again, &again_id), three, "the same seed draws the same");
    }

    #[test]
    fn r767000_the_kept_script_draws_nothing_for_a_shockwave447_a_transform_makes() {
        let seed = shockwave_seed();
        crate::under_kept(ID, script_before_transform_draw(), || {
            let (s, id, _, _) = cultivated(&seed);
            assert_eq!(s.card(id.as_str()).def_id, ID);
            assert!(drawn(&s, &id).is_empty(), "before this change a Transform's Shockwave447 drew nothing");

            let (s, _, _) = played(false, "shockwave-kept-4991", 2);
            assert_eq!(drawn(&s, &me(&s)).len(), 3, "and played it drew its 3");
        });
    }

    #[test]
    fn r781004_it_arrives_with_three_different_combat_keywords_the_same_seed_the_same() {
        let (s, _, _) = played(false, "shockwave", 2);
        let drawn: Vec<KeywordKind> = drawn_combat_keywords(s.card(me(&s).as_str()), None)
            .iter()
            .map(Keyword::kind)
            .collect();
        assert_eq!(drawn.len(), 3);
        let mut unique = drawn.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), 3, "different ones");
        let acting: Vec<KeywordKind> = keywords_of(s.state(), s.card(me(&s).as_str()))
            .iter()
            .map(Keyword::kind)
            .collect();
        assert!(drawn.iter().all(|kind| acting.contains(kind)), "the Aura gives them");
        let (again, _, _) = played(false, "shockwave", 2);
        let replayed: Vec<KeywordKind> = drawn_combat_keywords(again.card(me(&again).as_str()), None)
            .iter()
            .map(Keyword::kind)
            .collect();
        assert_eq!(replayed, drawn);
    }

    #[test]
    fn r1846000_its_cry_replaces_both_hands_card_for_card_with_complicated_cards_no_discard() {
        let (s, mine, theirs) = played(false, "shockwave-hands", 3);
        for (player, old) in [(P1, &mine), (P2, &theirs)] {
            let hand = s.hand(player);
            assert_eq!(hand.len(), old.len(), "{player:?}: as many as it held");
            assert!(hand.iter().all(|card| is_complicated(&card.def_id) && card.def_id != ID));
            assert!(hand.iter().all(|card| !card.radiant), "the base face makes none Radiant");
            for id in old.iter() {
                assert_eq!(s.card(id.as_str()).zone, Zone::Graveyard { player });
            }
        }
        assert!(
            !s.events()
                .iter()
                .any(|event| matches!(event, GameEvent::Discarded { .. })),
            "moved, not discarded"
        );
    }

    #[test]
    fn keywords_reads_through_param() {
        let mut s = scenario(json!({
            "seed": "shockwave-param",
            "p1": { "hand": [ID], "library": filler(6), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        let keywords = crate::upgrade_number(&mut s, ID, "keywords");
        s.play(ID, json!({ "zone": 1 }));
        let id = me(&s);
        let list = drawn(&s, &id);
        assert_eq!(list.len(), usize::try_from(keywords).expect("a count"));
        // R3778000: and on the field it follows the number, a Nerf taking the newest off.
        assert_eq!(crate::degrade_number(&mut s, &id, "keywords"), keywords - 1);
        assert_eq!(aura(&s, &id), list[..list.len() - 1]);
    }

    #[test]
    fn r3778000_a_buff_of_its_number_keeps_its_3_and_draws_a_4th() {
        let (seed, s, id) = crate::buff_number_once("shockwave-3778", "keywords", with_book);
        let (before, first) = with_book(&seed);
        let three = drawn(&before, &first);
        assert_eq!(three.len(), 3);

        let four = drawn(&s, &id);
        assert_eq!(four.len(), 4, "{four:?}");
        assert_eq!(four[..3], three[..], "it keeps the 3 it drew, in their order");
        assert!(!three.contains(&four[3]), "the 4th is none it had: {four:?}");
        assert_eq!(aura(&s, &id), four, "it acts with all 4");
    }

    #[test]
    fn r3778000_a_nerf_takes_off_only_its_newest_and_a_buff_back_returns_it() {
        let (mut s, _, _) = played(false, "shockwave-3778-nerf", 2);
        let id = me(&s);
        let three = drawn(&s, &id);

        assert_eq!(crate::degrade_number(&mut s, &id, "keywords"), 2);
        assert_eq!(aura(&s, &id), three[..2], "only the newest, {:?}, comes off", three[2]);
        assert_eq!(drawn(&s, &id), three, "the list stays whole");

        assert_eq!(crate::upgrade_number(&mut s, &id, "keywords"), 3);
        assert_eq!(aura(&s, &id), three, "the same one comes back");
    }

    #[test]
    fn r767000_the_script_kept_for_v0_6_0c_keeps_its_3_whatever_its_number() {
        crate::under_kept(ID, script_v0_6_0c(), || {
            let (mut s, _, _) = played(false, "shockwave-kept", 2);
            let id = me(&s);
            let three = drawn(&s, &id);
            assert_eq!(three.len(), 3);
            assert_eq!(crate::degrade_number(&mut s, &id, "keywords"), 2);
            assert_eq!(aura(&s, &id), three, "it kept all 3 through v0.6.0c");
        });
    }

    #[test]
    fn r1846000_an_empty_hand_gets_none() {
        let (s, _, _) = played(false, "shockwave-empty", 0);
        assert!(s.hand(P2).is_empty());
        assert_eq!(s.hand(P1).len(), 2);
    }

    /// R5558000: `complicated: true` is the alias of `complexity: ["Complicated", "Busted"]`, so
    /// the respelled Cry draws the same pool. No ruling number: no behavior change.
    #[test]
    fn complexity_filter_draws_the_complicated_pool() {
        crate::register_all();
        let mut aliased: Vec<&str> = query(&json_as(json!({ "complicated": true })))
            .iter()
            .map(|def| def.id.as_str())
            .collect();
        let mut named: Vec<&str> = query(&json_as(json!({ "complexity": ["Complicated", "Busted"] })))
            .iter()
            .map(|def| def.id.as_str())
            .collect();
        aliased.sort_unstable();
        named.sort_unstable();
        assert!(!aliased.is_empty(), "the complicated pool is non-empty");
        assert_eq!(named, aliased, "the respelled query draws the same pool");
    }

    #[test]
    fn r1846000_radiant_is_an_8_14_and_only_your_new_cards_are_radiant() {
        let (s, _, _) = played(true, "shockwave-radiant", 2);
        assert!(s.hand(P1).iter().all(|card| card.radiant && is_complicated(&card.def_id)));
        assert!(s.hand(P2).iter().all(|card| !card.radiant));
        let stats = s.stats(me(&s).as_str());
        assert_eq!((stats.attack, stats.health), (8, 14));
        let drawn = drawn_combat_keywords(s.card(me(&s).as_str()), None);
        assert_eq!(drawn.len(), 3, "the Radiant face's 3");
    }
}
