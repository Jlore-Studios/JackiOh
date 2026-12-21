//! Meditative #44 CN Jade Well (SPEC §8.8 row 44; R62, R384, R386, R402, R767000, R964, R1438, R3140000, R3837005, R4154212).
//! An `ActivationDecl` (R384), once a turn and free, as M #40 Feng Shui's (R3140000), that `add_to_hand`s the
//! Rock (M #39.1). Through v0.6.2c it was a Field Spell's `start_of_turn` (R62, R3837005), kept as
//! `script_v0_6_2c` (R767000). MD-C15: an Activate needs a card that stays on the field as a start-of-turn text
//! does (R402).
//! From R4154212 until issue #8566 the Rock had Lucky 1 on both faces (the add's `lucky` rider, R1438),
//! kept as `script_before_balance_vg_ii` (R767000); since #8566 it has none again, as through v0.6.6h, and the
//! card costs (2).

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-044";

pub const ROCK: &str = "meditative-039-1";

/// R4154212: the Lucky its Rock printed until issue #8566.
const LUCKY_BEFORE_BALANCE_VG_II: i32 = 1;

/// R384, R3837005: once a turn, free, Radiant on the Radiant face; with `lucky`, the Rock has the declared
/// `lucky`, 1 where a version declares none (R4154212, R2657006).
fn rock(radiant: bool, lucky: bool) -> ActivationDecl {
    ActivationDecl {
        id: "rock".to_string(),
        label: if radiant {
            "Add a Radiant Auspicious Rock to your hand".to_string()
        } else {
            "Add an Auspicious Rock to your hand".to_string()
        },
        uses: ActivationUses::Count(1),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let mut args = json!({ "defId": ROCK, "radiant": radiant });
            if lucky {
                args["lucky"] = json!(param_or(&*ctx, "lucky", LUCKY_BEFORE_BALANCE_VG_II));
            }
            vec![add_to_hand(json_as(args))]
        }),
    }
}

fn well(radiant: bool, lucky: bool) -> Script {
    Script {
        activations: vec![rock(radiant, lucky)],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: well(false, false),
        radiant: well(true, false),
    }
}

/// R767000: from R4154212 through issue #8566 the Rock had Lucky 1.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: well(false, true),
        radiant: well(true, true),
    }
}

/// R767000: the Activate through v0.6.6h, whose Rock had no Lucky.
pub fn script_v0_6_6h() -> CardScripts {
    CardScripts {
        base: well(false, false),
        radiant: well(true, false),
    }
}

/// R767000: through v0.6.2c, the Rock at each of its controller's turn starts.
fn well_v0_6_2c(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |_ctx| {
            vec![add_to_hand(json_as(json!({ "defId": ROCK, "radiant": radiant })))]
        })),
        ..Script::default()
    }
}

pub fn script_v0_6_2c() -> CardScripts {
    CardScripts {
        base: well_v0_6_2c(false),
        radiant: well_v0_6_2c(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::subsystems::activate::why_cannot_activate_ability;
    use crate::testing::*;
    use super::ROCK;

    const FILLER: &str = "core-008";
    const LIBRARY: [&str; 3] = ["core-025", "core-008", "core-020"];

    fn standing(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "mana": 10, "hand": [FILLER], "backrow": [card_spec(ID, radiant)], "library": LIBRARY },
            "p2": { "hand": [FILLER], "library": LIBRARY },
        }))
    }

    fn rocks_of(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
        s.hand(player).into_iter().filter(|card| card.def_id == ROCK).collect()
    }

    fn listed_for(s: &Scenario, player: PlayerId) -> bool {
        let id = s.card(ID).id.clone();
        legal_actions(s.state(), player)
            .into_iter()
            .any(|body| matches!(body, ActionBody::Activate { instance_id, .. } if instance_id == id))
    }

    #[test]
    fn r964_r3837005_a_field_spell_that_stays_and_activates_a_rock_once_a_turn() {
        crate::register_all();
        assert_eq!(crate::card_def(ID).type_, CardType::FieldSpell);
        let mut s = standing(false);
        let id = s.card(ID).id.clone();
        let mana = s.view(P1).you.mana.current;
        assert!(listed_for(&s, P1));

        s.activate(ID, json!({}));

        let rocks = rocks_of(&s, P1);
        assert_eq!(rocks.len(), 1);
        assert!(!rocks[0].radiant);
        assert_eq!(s.view(P1).you.mana.current, mana, "the Activate is free");
        s.expect_in_zone(&id, "field");
        // R384: once a turn.
        assert!(!listed_for(&s, P1));
        let refused = why_cannot_activate_ability(s.state(), P1, &id, None).err().map(|error| error.message);
        assert_eq!(refused.as_deref(), Some("that ability has already been used this turn"));
        // And again on its controller's next turn.
        s.end_turn();
        s.end_turn();
        assert!(listed_for(&s, P1));
        s.activate(ID, json!({}));
        assert_eq!(rocks_of(&s, P1).len(), 2);
    }

    #[test]
    fn r3837005_its_start_of_turn_adds_nothing() {
        let mut s = standing(false);

        // Refresh, start-of-turn triggers, then the draw (§2.2): only the draw lands now.
        s.start_turn();

        let hand = def_ids(&s.hand(P1));
        assert_eq!(hand.len(), 2, "the filler and the draw");
        assert!(!hand.contains(&ROCK.to_string()));
    }

    #[test]
    fn r384_only_its_controller_activates_it() {
        let mut s = standing(false);
        s.end_turn();
        assert_eq!(s.state().active, P2);
        let id = s.card(ID).id.clone();
        let refused = why_cannot_activate_ability(s.state(), P2, &id, Some("rock")).err().map(|error| error.message);
        assert_eq!(refused.as_deref(), Some("that card is not yours"));
        assert!(!listed_for(&s, P2));
    }

    #[test]
    fn destroyed_it_stops() {
        let mut s = scenario(json!({
            // Mana to spare after the (4) exile, so the turn does not auto-end (R82).
            "p1": { "mana": 8, "hand": ["core-034", FILLER], "backrow": [ID], "library": LIBRARY },
            "p2": { "hand": [FILLER], "library": LIBRARY },
        }));
        let well = s.backrow(P1, 1).expect("the Well").id.clone();

        // #34 Collateral Damage exiles the Well.
        s.play("core-034", json!({ "targets": [{ "pick": "instance", "instanceId": well }] }));
        assert_eq!(s.state().active, P1);

        // Exiled, it is no longer offered and cannot be activated.
        assert!(
            !legal_actions(s.state(), P1)
                .into_iter()
                .any(|body| matches!(body, ActionBody::Activate { instance_id, .. } if instance_id == well))
        );
        assert!(why_cannot_activate_ability(s.state(), P1, &well, None).is_err());
    }

    #[test]
    fn radiant_rock() {
        let mut s = standing(true);

        s.activate(ID, json!({}));

        let rocks = rocks_of(&s, P1);
        assert_eq!(rocks.len(), 1);
        assert!(rocks[0].radiant);
    }

    fn rock_lucky(radiant: bool) -> i32 {
        let mut s = standing(radiant);
        s.activate(ID, json!({}));
        let rock = rocks_of(&s, P1).into_iter().next().expect("a Rock");
        assert_eq!(rock.radiant, radiant);
        lucky_on(s.state(), &rock)
    }

    /// The Rock's own Lucky (none on its base face; its Radiant face prints some).
    fn printed_rock_lucky(radiant: bool) -> i32 {
        let def = crate::card_def(ROCK);
        let face = if radiant { &def.radiant } else { &def.base };
        face.keywords
            .iter()
            .find_map(|keyword| match keyword {
                Keyword::Lucky { n } => Some(*n),
                _ => None,
            })
            .unwrap_or(0)
    }

    #[test]
    fn the_rock_has_no_lucky_beyond_its_own_on_either_face() {
        for radiant in [false, true] {
            assert_eq!(rock_lucky(radiant), printed_rock_lucky(radiant), "radiant {radiant}");
        }
        assert_eq!(rock_lucky(false), 0);
    }

    #[test]
    fn r4154212_r767000_kept_before_balance_vg_ii_the_rock_has_lucky_1_more() {
        crate::under_kept(ID, script_before_balance_vg_ii(), || {
            for radiant in [false, true] {
                assert_eq!(rock_lucky(radiant), printed_rock_lucky(radiant) + 1, "radiant {radiant}");
            }
        });
    }

    #[test]
    fn r767000_the_script_kept_for_v0_6_6h_adds_a_rock_without_lucky() {
        crate::under_kept(ID, script_v0_6_6h(), || {
            let mut s = standing(false);
            s.activate(ID, json!({}));
            let rock = rocks_of(&s, P1).into_iter().next().expect("a Rock");
            assert_eq!(lucky_on(s.state(), &rock), 0);
        });
    }

    #[test]
    fn r767000_the_kept_v0_6_2c_script_adds_a_rock_at_the_start_of_turn() {
        crate::under_kept(ID, script_v0_6_2c(), || {
            for radiant in [false, true] {
                let mut s = standing(radiant);
                assert!(!listed_for(&s, P1));

                s.start_turn();

                let rocks = rocks_of(&s, P1);
                assert_eq!(rocks.len(), 1);
                assert_eq!(rocks[0].radiant, radiant);
            }
        });
    }
}
