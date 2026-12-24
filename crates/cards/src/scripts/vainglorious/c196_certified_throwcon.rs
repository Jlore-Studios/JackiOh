//! SPEC §8.16 VG #196 Certified Throwcon (R5865100, R5236000, R5359004, R7772005, R384, R8975000, R767000).
//! Brittle 3 is catalog data. Cry: a #116 Contraption into each backrow zone beside it that is open (outside
//! both its lanes when GIGA, and in the backrow wherever a fused Throwcon stands, R8975000), each
//! granted Durability 1 more (granted Durability sums, R5359004), Radiant on the Radiant face. Aura (engine
//! I's `replacesPlays`, E32): each Unit or Field Spell its controller plays is replaced as it is played by a
//! #114 Scout Trap with Stack and Flexible (Radiant: a Radiant one). The Radiant face adds "Activate: Tribute
//! this", the cost Tributing it past Indestructible (R384).

use jackioh_engine::giga::adjacent_slots;
use jackioh_engine::prelude::*;
use jackioh_engine::zones::is_open;

pub const ID: &str = "vainglorious-196";
pub const CONTRAPTION: &str = "vainglorious-116";
pub const SCOUT_TRAP: &str = "vainglorious-114";

/// The Durability each Contraption is granted.
const EXTRA_DURABILITY: i32 = 1;

type Beside = fn(&GameState, &CardInstance) -> Vec<ZoneSlot>;

fn cry(ctx: &mut EffectContext<'_>, radiant: bool, beside: Beside) -> Vec<Effect> {
    let zones = ctx.live_self().map_or_else(Vec::new, |me| beside(ctx.state, me));
    zones
        .into_iter()
        .map(|zone| ZoneSlot {
            row: Row::Backrow,
            ..zone
        })
        .filter(|zone| is_open(ctx.state, *zone))
        .map(|zone| {
            summon(json_as(json!({
                "defId": CONTRAPTION,
                "lane": zone.lane,
                "radiant": radiant,
                "keywords": [{ "kind": "Durability", "n": EXTRA_DURABILITY }],
            })))
        })
        .collect()
}

fn tribute() -> ActivationDecl {
    ActivationDecl {
        id: "tribute".to_string(),
        label: "Tribute this".to_string(),
        uses: ActivationUses::Count(1),
        cost: Some(ActivationCost {
            tribute_self: Some(true),
            ..ActivationCost::default()
        }),
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(|_ctx| vec![]),
    }
}

fn throwcon(radiant: bool, beside: Beside) -> Script {
    let mut replacement = json!({
        "defId": SCOUT_TRAP,
        "types": ["Unit", "Field Spell"],
        "keywords": [{ "kind": "Stack" }, { "kind": "Flexible" }],
    });
    if radiant {
        replacement["radiant"] = json!(true);
    }
    Script {
        static_flags: Some(json_as(json!({ "replacesPlays": replacement }))),
        cry: Some(hook(move |ctx| cry(ctx, radiant, beside))),
        activations: if radiant { vec![tribute()] } else { vec![] },
        ..Script::default()
    }
}

/// `history.rs` builds the script kept for replays from before #8975 over its own reader (R767000).
pub(crate) fn throwcons(beside: Beside) -> CardScripts {
    CardScripts {
        base: throwcon(false, beside),
        radiant: throwcon(true, beside),
    }
}

pub fn script() -> CardScripts {
    throwcons(adjacent_slots)
}

#[cfg(test)]
mod tests {
    use super::{CONTRAPTION, ID, SCOUT_TRAP};
    use crate::testing::*;
    use jackioh_engine::subsystems::activate::durability_left;

    const UNIT: &str = "stand-in (1) 2/2";

    fn board(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "certified-throwcon",
            "p1": {
                "hand": [card_spec(ID, radiant), UNIT, FILLER],
                "library": crate::filler(6),
                "mana": 10,
            },
            "p2": { "hand": [FILLER, UNIT], "library": crate::filler(6), "mana": 10 },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn cry_summons_a_contraption_on_each_side_with_a_durability_more(radiant: bool) {
        let mut s = board(radiant);
        s.play(ID, json!({ "zone": 3 }));
        for lane in [2, 4] {
            let contraption = s.backrow(P1, lane).expect("a Contraption beside it");
            assert_eq!(contraption.def_id, CONTRAPTION);
            assert_eq!(contraption.radiant, radiant);
            assert_eq!(durability_left(s.state(), &contraption), Some(3));
        }
        assert!(s.backrow(P1, 1).is_none() && s.backrow(P1, 5).is_none());
    }

    #[test]
    fn base_cry_summons_a_contraption_on_each_side_with_durability_3() {
        cry_summons_a_contraption_on_each_side_with_a_durability_more(false);
    }

    #[test]
    fn radiant_cry_summons_radiant_contraptions_with_durability_3() {
        cry_summons_a_contraption_on_each_side_with_a_durability_more(true);
    }

    #[test]
    fn at_the_edge_it_summons_one() {
        let mut s = board(false);
        s.play(ID, json!({ "zone": 1 }));
        assert_eq!(
            s.backrow(P1, 2).map(|card| card.def_id),
            Some(CONTRAPTION.to_string())
        );
    }

    /// Made GIGA in hand and played into lanes 2 and 3; the lanes of the backrow holding a Contraption.
    fn contraptions_of_a_giga_throwcon(radiant: bool) -> Vec<i32> {
        let mut s = board(radiant);
        let id = s.card(ID).id.clone();
        crate::give_giga(&mut s, &id);
        s.play(ID, json!({ "zone": 2 }));
        assert_eq!(s.card(&id).giga, Some(true));
        (1..=UNIT_ZONES)
            .filter(|lane| {
                s.backrow(P1, *lane).is_some_and(|card| card.def_id == CONTRAPTION && card.radiant == radiant)
            })
            .collect()
    }

    #[test]
    fn r8975000_a_giga_throwcon_summons_a_contraption_on_both_sides() {
        for radiant in [false, true] {
            assert_eq!(contraptions_of_a_giga_throwcon(radiant), vec![1, 4], "radiant {radiant}");
        }
    }

    #[test]
    fn r8975000_r767000_the_script_kept_from_before_it_summons_on_the_left_only() {
        crate::register_all();
        crate::under_kept(ID, crate::history::certified_throwcon_before_8975(), || {
            assert_eq!(contraptions_of_a_giga_throwcon(false), vec![1]);
        });
    }

    fn a_unit_it_plays_becomes_a_scout_trap(radiant: bool) {
        let mut s = board(radiant);
        s.play(ID, json!({ "zone": 3 }));
        s.play(UNIT, json!({ "zone": 1 }));
        let scouts: Vec<CardInstance> = (1..=UNIT_ZONES)
            .flat_map(|lane| [s.unit(P1, lane), s.backrow(P1, lane)])
            .flatten()
            .filter(|card| card.def_id == SCOUT_TRAP)
            .collect();
        assert_eq!(scouts.len(), 1, "the Unit was played as a Scout Trap");
        let scout = &scouts[0];
        assert_eq!(scout.radiant, radiant);
        for keyword in [KeywordKind::Stack, KeywordKind::Flexible] {
            assert!(unit_has(s.state(), scout, keyword));
        }
    }

    #[test]
    fn base_its_controllers_unit_plays_become_scout_traps_with_stack_and_flexible() {
        a_unit_it_plays_becomes_a_scout_trap(false);
    }

    #[test]
    fn radiant_its_controllers_unit_plays_become_radiant_scout_traps() {
        a_unit_it_plays_becomes_a_scout_trap(true);
    }

    const FIELD_SPELL: &str = "stand-in (0) Field Spell";
    const SPELL: &str = "stand-in (0) Spell";

    /// R7772005: its own `types` reach a Field Spell as they do a Unit, and never a Spell.
    fn a_field_spell_it_plays_becomes_a_scout_trap(radiant: bool) {
        let mut s = crate::scenario(json!({
            "seed": "certified-throwcon-field",
            "p1": {
                "hand": [card_spec(ID, radiant), FIELD_SPELL, SPELL],
                "library": crate::filler(6),
                "mana": 10,
            },
            "p2": { "library": crate::filler(6), "mana": 10 },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s.play(ID, json!({ "zone": 3 }));
        s.play(FIELD_SPELL, json!({ "zone": 1 }));
        let backrow: Vec<CardInstance> = (1..=UNIT_ZONES).filter_map(|lane| s.backrow(P1, lane)).collect();
        assert!(backrow.iter().all(|card| card.def_id != FIELD_SPELL), "the Field Spell never stands");
        let scouts: Vec<&CardInstance> = backrow.iter().filter(|card| card.def_id == SCOUT_TRAP).collect();
        assert_eq!(scouts.len(), 1, "the Field Spell was played as a Scout Trap");
        assert_eq!(scouts[0].radiant, radiant);
        for keyword in [KeywordKind::Stack, KeywordKind::Flexible] {
            assert!(unit_has(s.state(), scouts[0], keyword));
        }
        s.play(SPELL, json!({}));
        let scouts = (1..=UNIT_ZONES)
            .filter_map(|lane| s.backrow(P1, lane))
            .filter(|card| card.def_id == SCOUT_TRAP)
            .count();
        assert_eq!(scouts, 1, "a Spell is not replaced");
    }

    #[test]
    fn r7772005_base_its_controllers_field_spell_plays_become_scout_traps() {
        a_field_spell_it_plays_becomes_a_scout_trap(false);
    }

    #[test]
    fn r7772005_radiant_its_controllers_field_spell_plays_become_radiant_scout_traps() {
        a_field_spell_it_plays_becomes_a_scout_trap(true);
    }

    #[test]
    fn the_opponents_plays_are_not_replaced() {
        let mut s = board(false);
        s.play(ID, json!({ "zone": 3 }));
        s.end_turn();
        s.play(UNIT, json!({ "zone": 1 }));
        assert_eq!(s.unit(P2, 1).map(|card| card.def_id), Some(UNIT.to_string()));
    }

    #[test]
    fn radiant_its_activate_tributes_it() {
        let mut s = board(true);
        s.play(ID, json!({ "zone": 3 }));
        let me = s.backrow(P1, 3).expect("it stands").id;
        s.activate(me.as_str(), json!({ "ability": "tribute" }));
        s.expect_in_zone(me.as_str(), "graveyard");
    }

    #[test]
    fn base_it_has_no_activate() {
        let mut s = board(false);
        s.play(ID, json!({ "zone": 3 }));
        let me = s.backrow(P1, 3).expect("it stands").id;
        s.expect_refused(|s| s.activate(me.as_str(), json!({ "ability": "tribute" })));
    }
}
