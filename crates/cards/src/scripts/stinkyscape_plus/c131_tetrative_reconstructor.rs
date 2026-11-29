//! SPEC §8.12 S+ #131 Tetrative Reconstructor (§2.4, §5.1, §6.3 Tribute; R62, R65, R78, R101, R215, R382, R1420, R3535000,
//! R3563000, R3565000, R3565001, R5382005): (4) Field Spell, Mindustrial, Legendary, a card of the Stinkyscape+ set.
//!   Base:    "Cry: Overload ({mana}).
//!            Start of turn: Add a random Automa-Ω card to your hand. It has no Tribute cost." (mana 2)
//!   Radiant: "Cry: Overload ({mana}).
//!            Start of turn: Add a random Radiant Automa-Ω card to your hand. It has no Tribute cost."
//!
//! Since issue #5382 (R5382005) it asks no Tribute of its own, and its Cry costs its controller the declared
//! `mana` at their next refresh (`next_turn_mana`, R4353021's shape). Through v0.7.0 it printed Tribute 3, the
//! play validator's (§6.3, R101), read off `staticFlags.tribute`, with no Overload (`script_before_5382`), and
//! through v0.6.11c Tribute 4 (`script_v0_6_11c`, issue #4440; R767000). At the start of its controller's turn
//! (R62), before their draw, one `addRandomFromCatalog` from the Stinkyscape+ cards tagged Automa-Ω (R3565001),
//! tokens out (§5.1, R382: no Reignclipse), the pool naming its set so that it reaches them while the set is
//! held (R1420): Reign, Eclipse, Oct, Omura and Corvus. "It has no Tribute cost" is the add's `tribute` rider
//! set to 0 (R3565000): the card asks no Tribute while it is in a hand or a deck, and the field's reset (R78)
//! or a graveyard (R215) gives its printed one back. The Radiant face adds it Radiant. A full hand burns it
//! (§2.4).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-131";

/// "Tribute 3" (R101), from issue #4440 through v0.7.0 (issue #5382).
const TRIBUTE_BEFORE_5382: i32 = 3;
/// "Tribute 4", through v0.6.11c.
const TRIBUTE_V0_6_11C: i32 = 4;
/// R3565000: "it has no Tribute condition".
const NO_TRIBUTE: i32 = 0;

/// R3565001: "a random Automa-Ω card", the held set's.
fn automa_cards() -> CatalogQueryArgs {
    json_as(json!({ "set": SetName::StinkyscapePlus, "tags": [Tag::AutomaOmega] }))
}

/// R5382005: "Cry: Overload ({mana})." since issue #5382, its controller's own next refresh.
fn overload() -> Hook {
    hook(|ctx| vec![next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "mana") })))])
}

/// One face: `tribute` its own Tribute (none since issue #5382) and `overloads` its Cry.
fn reconstructor(radiant: bool, tribute: Option<i32>, overloads: bool) -> Script {
    Script {
        static_flags: tribute.map(|tribute| StaticFlags {
            tribute: Some(tribute),
            ..StaticFlags::default()
        }),
        cry: overloads.then(overload),
        start_of_turn: Some(hook(move |_ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": automa_cards(),
                "radiant": radiant,
                "tribute": NO_TRIBUTE,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: reconstructor(false, None, true),
        radiant: reconstructor(true, None, true),
    }
}

/// R767000: through v0.7.0 it was Tribute 3 with no Overload (issue #5382); `KEPT_SCRIPTS` folds those replays
/// under it.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: reconstructor(false, Some(TRIBUTE_BEFORE_5382), false),
        radiant: reconstructor(true, Some(TRIBUTE_BEFORE_5382), false),
    }
}

/// R767000: through v0.6.11c it was Tribute 4 (issue #4440); `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_6_11c() -> CardScripts {
    CardScripts {
        base: reconstructor(false, Some(TRIBUTE_V0_6_11C), false),
        radiant: reconstructor(true, Some(TRIBUTE_V0_6_11C), false),
    }
}

// S+ #131 Tetrative Reconstructor — SPEC §8.12 row S+ 131 (R3565000, R3565001; R62, R101, R1420, §2.4).
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::play_choices::{legal_tribute_sets, tribute_cost_of};
    use jackioh_engine::testkit::*;

    use crate::{filler, weapon_board};

    const P1: PlayerId = PlayerId::P1;
    const FILLER: &str = "core-005";
    const VANILLA: &str = "stand-in (0) 1/1";
    /// "Cry: Overload (2)", its declared `mana` (R5382005).
    const OVERLOAD: i32 = 2;
    /// Reign, Eclipse, Oct, Omura and Corvus: the Automa-Ω cards that are no token.
    const POOL: [&str; 5] = ["stinkyscapeplus-114", "stinkyscapeplus-119", "stinkyscapeplus-123", "stinkyscapeplus-125", "stinkyscapeplus-127"];
    /// What each asks for when nothing has set it (R101), two each since issue #5382.
    const PRINTED_TRIBUTE: [i32; 5] = [2, 2, 2, 2, 2];

    /// The Field Spell already standing in p1's backrow.
    fn reconstructing(radiant: bool, seed: &str) -> Scenario {
        weapon_board(
            seed,
            json!({
                "hand": [FILLER],
                "library": filler(6),
                "backrow": [{ "def": ID, "radiant": radiant }],
            }),
            json!({ "hand": [FILLER], "library": filler(6) }),
        )
    }

    /// The Field Spell in p1's hand, `fodder` Units on the field.
    fn to_play(radiant: bool, seed: &str, fodder: usize) -> Scenario {
        weapon_board(
            seed,
            json!({
                "hand": [{ "def": ID, "radiant": radiant }],
                "library": filler(6),
                "field": vec![VANILLA; fodder],
                "mana": 10,
            }),
            json!({ "hand": [FILLER], "library": filler(6) }),
        )
    }

    /// The Stinkyscape+ cards p1 gained in the last step (the turn's draw reaches the hand too, as a Core
    /// filler).
    fn gained(s: &Scenario) -> Vec<CardInstance> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::AddedToHand { player: P1, instance_id, .. } => Some(s.card(instance_id).clone()),
                _ => None,
            })
            .filter(|card| crate::card_def(&card.def_id).set == SetName::StinkyscapePlus)
            .collect()
    }

    /// p1's next turn start, from their main phase; the one card it adds.
    fn next_turn(s: &mut Scenario) -> CardInstance {
        s.end_turn().end_turn();
        let mut cards = gained(s);
        assert_eq!(cards.len(), 1, "one card");
        cards.remove(0)
    }

    fn check_added(card: &CardInstance, radiant: bool) {
        assert!(POOL.contains(&card.def_id.as_str()), "{}", card.def_id);
        let def = crate::card_def(&card.def_id);
        assert!(def.tags.contains(&Tag::AutomaOmega) && !def.is_token(), "{}", card.def_id);
        assert_eq!(card.zone.z(), ZoneName::Hand);
        assert_eq!(card.radiant, radiant, "{}", card.def_id);
    }

    /// The card asks no Tribute, and is played onto an empty field, which its printed one would refuse.
    fn check_asks_no_tribute(s: &mut Scenario, card: &CardInstance) {
        let at = POOL.iter().position(|id| *id == card.def_id).expect("a pool card");
        assert!(PRINTED_TRIBUTE[at] > 0, "{} prints a Tribute", card.def_id);
        assert_eq!(tribute_cost_of(s.state(), s.card(card)), 0, "{}", card.def_id);
        assert_eq!(legal_tribute_sets(s.state(), P1, s.card(card)), vec![Vec::<String>::new()]);
        s.state_mut().players.p1.mana.current = MAX_MANA;
        s.play(card.id.as_str(), json!({ "zone": 1 }));
        s.expect_in_zone(card.id.as_str(), "field");
    }

    /// R5382005: since issue #5382 it asks no Tribute, and its Cry Overloads its controller 2.
    #[test]
    fn r5382005_it_asks_no_tribute_and_its_cry_overloads_2() {
        for radiant in [false, true] {
            let mut s = to_play(radiant, "s131-tribute", 0);
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), 0, "radiant {radiant}");
            s.play(ID, json!({ "zone": 5 }));
            s.expect_in_zone(ID, "field");
            assert_eq!(s.state().players.p1.mana.next_turn_mod, -OVERLOAD, "radiant {radiant}");
            assert_eq!(s.state().players.p2.mana.next_turn_mod, 0, "radiant {radiant}: its own side");
        }
    }

    /// R767000: through v0.7.0 three Units paid it and it Overloaded nothing (issue #5382).
    #[test]
    fn r767000_the_script_kept_for_v0_7_0_needs_tribute_3_and_overloads_nothing() {
        crate::under_kept(ID, script_before_5382(), || {
            let mut s = to_play(false, "s131-kept-5382", TRIBUTE_BEFORE_5382 as usize);
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE_BEFORE_5382);
            let fodder: Vec<String> = (1..=TRIBUTE_BEFORE_5382).map(|lane| s.unit_at(P1, lane).id).collect();
            s.play(ID, json!({ "zone": 5, "tributes": fodder }));
            s.expect_in_zone(ID, "field");
            assert_eq!(s.state().players.p1.mana.next_turn_mod, 0);
        });
    }

    /// R767000: through v0.6.11c four Units paid it (issue #4440), and three are refused.
    #[test]
    fn r767000_the_script_kept_for_v0_6_11c_needs_tribute_4() {
        crate::under_kept(ID, script_v0_6_11c(), || {
            let mut s = weapon_board(
                "s131-kept",
                json!({
                    "hand": [ID],
                    "library": filler(6),
                    "field": vec![VANILLA; TRIBUTE_V0_6_11C as usize],
                    "mana": 10,
                }),
                json!({ "hand": [FILLER], "library": filler(6) }),
            );
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE_V0_6_11C);
            let fodder: Vec<String> = (1..=TRIBUTE_V0_6_11C).map(|lane| s.unit_at(P1, lane).id).collect();
            s.expect_refused(|s| s.play(ID, json!({ "zone": 5, "tributes": fodder[1..].to_vec() })));
            s.play(ID, json!({ "zone": 5, "tributes": fodder }));
            s.expect_in_zone(ID, "field");
        });
    }

    #[test]
    fn r3565001_the_pool_is_the_five_automa_omega_cards() {
        // The scenario registers the catalog, which the pool reads.
        let _registered = reconstructing(false, "s131-pool");
        let mut found: Vec<String> =
            crate::query::pool(ID, &automa_cards()).iter().map(|def| def.id.clone()).collect();
        found.sort();
        let mut expected: Vec<String> = POOL.iter().map(|id| id.to_string()).collect();
        expected.sort();
        assert_eq!(found, expected);
    }

    #[test]
    fn nothing_at_the_opponents_start_of_turn() {
        let mut s = reconstructing(false, "s131-opponent");
        s.end_turn();
        assert!(gained(&s).is_empty());
    }

    mod base {
        use super::*;

        #[test]
        fn r3565001_adds_an_automa_omega() {
            let mut kinds: IndexSet<String> = IndexSet::new();
            for i in 0..40 {
                let mut s = reconstructing(false, &format!("s131-{i}"));
                let card = next_turn(&mut s);
                assert!(s.state().pending.is_none(), "no prompt opens");
                check_added(&card, false);
                kinds.insert(card.def_id.clone());
            }
            assert!(kinds.len() >= 3, "the cards vary: {kinds:?}");
        }

        #[test]
        fn r3565000_it_asks_no_tribute() {
            for i in 0..4 {
                let mut s = reconstructing(false, &format!("s131-no-tribute-{i}"));
                let card = next_turn(&mut s);
                check_added(&card, false);
                check_asks_no_tribute(&mut s, &card);
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3565001_radiant_adds_a_radiant_automa_omega() {
            for i in 0..10 {
                let mut s = reconstructing(true, &format!("s131-r{i}"));
                let card = next_turn(&mut s);
                check_added(&card, true);
            }
        }

        #[test]
        fn r3565000_radiant_it_asks_no_tribute() {
            for i in 0..4 {
                let mut s = reconstructing(true, &format!("s131-rno-tribute-{i}"));
                let card = next_turn(&mut s);
                check_added(&card, true);
                check_asks_no_tribute(&mut s, &card);
            }
        }
    }
}
