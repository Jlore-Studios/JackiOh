//! SPEC §8.16 VG #196 Certified Throwcon (R5865100, R5236000, R5359004, R7772005, R384, R8975000, R767000,
//! R10232002). Cry: a #116 Contraption into each backrow zone beside it that is open (outside
//! both its lanes when GIGA, and in the backrow wherever a fused Throwcon stands, R8975000), each
//! granted Durability 1 more (granted Durability sums, R5359004), Radiant on the Radiant face. Aura (engine
//! I's `replacesPlays`, E32): each Unit or Field Spell its controller plays may be played as a #114 Scout
//! Trap with Stack and Flexible (Radiant: a Radiant one), the player's choice since #10232 (R10232002) and every
//! such play's before (`script_before_10232`). A second Aura (R10742018) gives its controller's Traps and
//! Field Spells Stack, Flexible and Two-Man-R, in hand, as they are played and on the field, so they go on unit
//! zones too (`flexes_backrow`, R10742011); `script_before_10742` has none. The Radiant face adds "Activate: Tribute
//! this", the cost Tributing it past Indestructible (R384).

use jackioh_engine::giga::adjacent_slots;
use jackioh_engine::prelude::*;
use jackioh_engine::zones::is_open;

use crate::query::BACKROW_TYPES;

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

/// R10742018.
fn backrow_aura() -> AuraHook {
    aura_hook(|a| {
        let (state, controller) = (a.state, a.self_.controller);
        vec![AuraEntry {
            applies: Box::new(move |card: &CardInstance| {
                let theirs = match card.zone {
                    Zone::Field { .. } => card.controller == controller,
                    Zone::Resolving { player } | Zone::Hand { player } => player == controller,
                    _ => false,
                };
                theirs && BACKROW_TYPES.contains(&card_type_of_face(state, &card.def_id, card.radiant))
            }),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Stack, Keyword::Flexible, Keyword::TwoManR]),
                ..StatMod::default()
            },
        }]
    })
}

fn flexing(script: Script) -> Script {
    let flags = script.static_flags.unwrap_or_default();
    Script {
        static_flags: Some(StaticFlags {
            flexes_backrow: Some(true),
            ..flags
        }),
        aura: Some(backrow_aura()),
        ..script
    }
}

fn throwcon(radiant: bool, beside: Beside, optional: bool) -> Script {
    let mut replacement = json!({
        "defId": SCOUT_TRAP,
        "types": ["Unit", "Field Spell"],
        "keywords": [{ "kind": "Stack" }, { "kind": "Flexible" }],
    });
    if radiant {
        replacement["radiant"] = json!(true);
    }
    if optional {
        replacement["optional"] = json!(true);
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
        base: throwcon(false, beside, false),
        radiant: throwcon(true, beside, false),
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: flexing(throwcon(false, adjacent_slots, true)),
        radiant: flexing(throwcon(true, adjacent_slots, true)),
    }
}

/// R767000: before #10742.
pub fn script_before_10742() -> CardScripts {
    CardScripts {
        base: throwcon(false, adjacent_slots, true),
        radiant: throwcon(true, adjacent_slots, true),
    }
}

/// R767000: before #10232 every such play was replaced.
pub fn script_before_10232() -> CardScripts {
    throwcons(adjacent_slots)
}

#[cfg(test)]
mod tests {
    use super::{CONTRAPTION, ID, SCOUT_TRAP, script_before_10232, script_before_10742};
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

    /// The plays of `def` from p1's hand set as a Scout Trap (`RevealAt::Replaced`), then the rest.
    fn plays_by_kind(s: &Scenario, def: &str) -> (Vec<ActionBody>, Vec<ActionBody>) {
        s.plays_of(def).into_iter().partition(|action| {
            matches!(action, ActionBody::Play { face_down: Some(jackioh_engine::wire::RevealAt::Replaced), .. })
        })
    }

    /// `def` played from p1's hand as a Scout Trap, in `lane`.
    fn set_as_a_scout_trap(s: &mut Scenario, def: &str) {
        let play = plays_by_kind(s, def).0.into_iter().next().expect("the Scout Trap play is offered");
        s.act(play, P1, "the Scout Trap play");
    }

    #[test]
    fn r10232002_a_unit_or_field_spell_may_be_played_as_a_scout_trap_or_as_itself() {
        for radiant in [false, true] {
            for (def, mut s) in [(UNIT, board(radiant)), (FIELD_SPELL, field_board(radiant))] {
                s.play(ID, json!({ "zone": 3 }));
                let (traps, itself) = plays_by_kind(&s, def);
                assert!(!traps.is_empty() && !itself.is_empty(), "radiant {radiant}: {def} both ways");
                s.act(itself[0].clone(), P1, "played as itself");
                let stands = (1..=UNIT_ZONES)
                    .flat_map(|lane| [s.unit(P1, lane), s.backrow(P1, lane)])
                    .flatten()
                    .filter(|card| card.def_id == def)
                    .count();
                assert_eq!(stands, 1, "radiant {radiant}: {def} stands as itself");
            }
        }
    }

    #[test]
    fn r767000_before_10232_every_such_play_became_a_scout_trap() {
        crate::register_all();
        crate::under_kept(ID, script_before_10232(), || {
            let mut s = board(false);
            s.play(ID, json!({ "zone": 3 }));
            assert!(plays_by_kind(&s, UNIT).0.is_empty());
            s.play(UNIT, json!({ "zone": 1 }));
            assert!((1..=UNIT_ZONES).all(|lane| s.unit(P1, lane).is_none_or(|unit| unit.def_id != UNIT)));
        });
    }

    fn a_unit_it_plays_becomes_a_scout_trap(radiant: bool) {
        let mut s = board(radiant);
        s.play(ID, json!({ "zone": 3 }));
        set_as_a_scout_trap(&mut s, UNIT);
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

    /// The unit zones and ways in the engine lists for a face-up play of `def`.
    fn unit_zone_ways(s: &Scenario, def: &str, lane: i32) -> usize {
        plays_by_kind(s, def)
            .1
            .iter()
            .filter(|action| {
                matches!(action, ActionBody::Play { zone: Some(zone), .. } if zone.row == Row::Units && zone.lane == lane)
            })
            .count()
    }

    #[test]
    fn r10742018_your_traps_and_field_spells_go_on_unit_zones_and_beside_your_units() {
        let set = |radiant: bool| {
            let mut s = crate::scenario(json!({
                "seed": "certified-throwcon-flexes",
                "p1": {
                    "hand": [card_spec(ID, radiant), FIELD_SPELL, SCOUT_TRAP, UNIT],
                    "field": [{ "def": UNIT, "lane": 1 }],
                    "library": crate::filler(6),
                    "mana": 10,
                },
                "p2": { "hand": [FIELD_SPELL], "library": crate::filler(6), "mana": 10 },
            }));
            s.state_mut().players[P1].auto_end_turn = Some(false);
            s.play(ID, json!({ "zone": 3 }));
            s
        };
        for radiant in [false, true] {
            let mut s = set(radiant);
            for def in [FIELD_SPELL, SCOUT_TRAP] {
                assert_eq!(unit_zone_ways(&s, def, 1), 2, "{def}: on top or at the right");
                assert_eq!(unit_zone_ways(&s, def, 2), 1, "{def}: an open unit zone");
                for keyword in [KeywordKind::Stack, KeywordKind::Flexible, KeywordKind::TwoManR] {
                    assert!(unit_has(s.state(), &s.card(def).clone(), keyword), "{def}: {keyword:?}");
                }
            }
            s.play(SCOUT_TRAP, json!({ "zone": 1, "row": "units", "place": "right" }));
            let slot = ZoneSlot { player: P1, row: Row::Units, lane: 1 };
            assert_eq!(jackioh_engine::zones::rears_at(s.state(), slot).len(), 1);
            let theirs = s.hand(P2).into_iter().next().expect("their Field Spell");
            assert!(!unit_has(s.state(), &theirs, KeywordKind::Flexible), "never the opponent's");
        }
        crate::under_kept(ID, script_before_10742(), || {
            assert_eq!(unit_zone_ways(&set(false), FIELD_SPELL, 2), 0);
        });
    }

    const FIELD_SPELL: &str = "stand-in (0) Field Spell";
    const SPELL: &str = "stand-in (0) Spell";

    fn field_board(radiant: bool) -> Scenario {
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
        s
    }

    /// R7772005: its own `types` reach a Field Spell as they do a Unit, and never a Spell.
    fn a_field_spell_it_plays_becomes_a_scout_trap(radiant: bool) {
        let mut s = field_board(radiant);
        s.play(ID, json!({ "zone": 3 }));
        assert!(plays_by_kind(&s, SPELL).0.is_empty(), "a Spell is no Scout Trap");
        set_as_a_scout_trap(&mut s, FIELD_SPELL);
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
