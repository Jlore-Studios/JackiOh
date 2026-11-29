//! The Automa Units' text since issue #5382 (SPEC §8.12, R5382004): a Tribute (R101), "Damage also Burns
//! N" (R3540002) and "Cry: Overload ({mana})." (R4353021), each where the card prints one. The Automa-α,
//! -β and -ζ Units build their faces from `automa`, so each card's file keeps only its numbers, and
//! `before_5382` builds the faces they ran before the patch for their kept scripts (R767000).

use jackioh_engine::play_choices::overload_waived_on;
use jackioh_engine::prelude::*;

/// R5382004: "Cry: Overload ({mana})." on the card's own controller, the declared `mana`, unless the card
/// was added with no Overload (Stinkyscape+ #129 Multiplicative Reconstructor's "It has no Overload").
fn overload_cry() -> Hook {
    hook(|ctx| {
        if ctx.self_.as_ref().is_some_and(overload_waived_on) {
            return vec![];
        }
        vec![next_turn_mana(json_as(
            json!({ "amount": -param(&*ctx, "mana") }),
        ))]
    })
}

/// An Automa Unit's face: its `tribute` (R101), its `burns` (R3540002) and, with `overload`, its Cry.
pub(crate) fn automa(tribute: Option<i32>, burns: Option<i32>, overload: bool) -> Script {
    let flagged = tribute.is_some() || burns.is_some();
    Script {
        static_flags: flagged.then(|| StaticFlags {
            tribute,
            burns_on_damage: burns,
            ..StaticFlags::default()
        }),
        cry: overload.then(overload_cry),
        ..Script::default()
    }
}

/// R767000: an Automa Unit's faces before issue #5382, its Tribute and its Burns, both faces alike but for
/// the Burns.
pub(crate) fn before_5382(tribute: Option<i32>, burns: Option<[i32; 2]>) -> CardScripts {
    CardScripts {
        base: automa(tribute, burns.map(|[base, _]| base), false),
        radiant: automa(tribute, burns.map(|[_, radiant]| radiant), false),
    }
}

/// The Automa Units' shared test bodies since issue #5382, one body per rule, which each card's tests run
/// on its own id (`stinkyscape_family`'s shape, #3483).
#[cfg(test)]
pub(crate) mod checks {
    use jackioh_engine::play_choices::NO_OVERLOAD_KEY;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    const WALL: &str = "stand-in (0) 40/60";

    /// `id` in p1's hand on face `radiant`, with no Unit to pay a Tribute, p2 holding a wall.
    fn in_hand(id: &str, radiant: bool) -> Scenario {
        crate::weapon_board(
            "automa-5382",
            json!({ "hand": [{ "def": id, "radiant": radiant }] }),
            json!({ "field": [WALL] }),
        )
    }

    /// R5382004: its Cry costs its controller the declared `mana` next turn, and only its controller.
    pub(crate) fn r5382004_its_cry_overloads_its_controller(id: &str, mana: i32) {
        for radiant in [false, true] {
            let mut s = in_hand(id, radiant);
            s.play(id, json!({ "zone": 1 }));
            assert_eq!(s.unit_at(P1, 1).def_id, id, "radiant {radiant}");
            assert_eq!(
                s.state().players.p1.mana.next_turn_mod,
                -mana,
                "radiant {radiant}"
            );
            assert_eq!(
                s.state().players.p2.mana.next_turn_mod,
                0,
                "radiant {radiant}: its own side"
            );
        }
    }

    /// R5382004: a card added with no Overload (Stinkyscape+ #129's rider) pays none for its Cry.
    pub(crate) fn r5382004_added_with_no_overload_its_cry_pays_none(id: &str) {
        for radiant in [false, true] {
            let mut s = in_hand(id, radiant);
            s.card_mut(id)
                .memory
                .insert(NO_OVERLOAD_KEY.to_string(), json!(true));
            s.play(id, json!({ "zone": 1 }));
            assert_eq!(s.unit_at(P1, 1).def_id, id, "radiant {radiant}");
            assert_eq!(s.state().players.p1.mana.next_turn_mod, 0, "radiant {radiant}");
        }
    }

    /// Issue #5382: it asks no Tribute and is played into an empty board.
    pub(crate) fn r5382004_it_asks_no_tribute(id: &str) {
        for radiant in [false, true] {
            let mut s = in_hand(id, radiant);
            let card = s.card(id).clone();
            assert_eq!(
                jackioh_engine::play_choices::tribute_cost_of(s.state(), &card),
                0,
                "radiant {radiant}"
            );
            s.play(id, json!({ "zone": 1 }));
            assert_eq!(s.unit_at(P1, 1).def_id, id, "radiant {radiant}");
        }
    }

    /// Issue #5382: the Radiant face prints Rush, so it attacks the turn it is played; the base face waits.
    pub(crate) fn r5382004_only_the_radiant_face_attacks_the_turn_it_is_played(id: &str, base_rush: bool) {
        for radiant in [false, true] {
            let mut s = in_hand(id, radiant);
            assert_eq!(
                tribute_of(&s, id),
                0,
                "{id} asks a Tribute: this body plays it with no fodder"
            );
            s.play(id, json!({ "zone": 1 }));
            let wall = s.unit_at(P2, 1).id;
            if radiant || base_rush {
                s.attack(id, wall.as_str());
            } else {
                s.expect_refused(|s| s.attack(id, wall.as_str()));
            }
        }
    }

    /// The Tribute `id` asks in `s`.
    pub(crate) fn tribute_of(s: &Scenario, id: &str) -> i32 {
        jackioh_engine::play_choices::tribute_cost_of(s.state(), s.card(id))
    }

    /// Issue #5382: it prints neither Immutable nor Immune to Spells, so a Spell reaches it.
    pub(crate) fn r5382004_a_spell_reaches_it(id: &str) {
        for radiant in [false, true] {
            let s = crate::weapon_board(
                "automa-5382",
                json!({ "field": [{ "def": id, "radiant": radiant }], "hand": ["stand-in (0) Spell"] }),
                json!({}),
            );
            let card = s.unit_at(P1, 1);
            let spell = s.card("stand-in (0) Spell").clone();
            assert!(!immune_to_spells(s.state(), &card), "radiant {radiant}");
            assert!(
                !spell_cannot_reach(s.state(), Some(&spell), &card),
                "radiant {radiant}"
            );
            assert!(
                !keywords_of(s.state(), &card).contains(&Keyword::Immutable),
                "radiant {radiant}"
            );
        }
    }

    /// Issue #5382: it may stand in Defense Position, no Can't Defend left on it.
    pub(crate) fn r5382004_it_may_defend(id: &str) {
        for radiant in [false, true] {
            let mut s = crate::weapon_board(
                "automa-5382",
                json!({ "field": [{ "def": id, "radiant": radiant }] }),
                json!({}),
            );
            s.switch_position(id);
            assert!(
                !keywords_of(s.state(), s.card(id)).contains(&Keyword::CantDefend),
                "radiant {radiant}"
            );
        }
    }
}
