//! Meditative+ #9 Magic Amplifier (SPEC §8.9 row 9, §6.3, R1180000, R1, R380, R767000).
//! Spell Damage aura for both players via spellDamageAura (R1180000, §4.4 step 0; M+ #11), read from its
//! declared `spellDamage` (R386). Embiggened adds a random damage Spell/Field Spell via dealsDamage (§6.3, R81, R1,
//! R1748001, R380, R60, §2.4). Keeps script_v0_5_2 (R767000).
//! R1175000: an embiggen card, its Embiggened Cry adding the random damage Spell. R5700001: its prices, (0) and
//! Embiggened (2) since issue #5700, are catalog data.
//! Since Stinkyscape++ Balance Changes VI (issue #8341) the Embiggened Cry adds two cards, a random Field Spell
//! that deals damage and then a random Spell that deals damage (`script_before_balance_vi` keeps the one card
//! from either pool, R767000); its Spell Damage, 3 and Radiant 6, is catalog data.

use jackioh_engine::prelude::*;

pub const ID: &str = "meditativeplus-009";

fn declared_spell_damage(radiant: bool) -> i32 {
    match crate::card_def(ID)
        .params
        .as_ref()
        .and_then(|params| params.iter().find(|entry| entry.key == "spellDamage"))
    {
        Some(param) if radiant => param.radiant,
        Some(param) => param.base,
        None => panic!("{ID} declares spellDamage (catalog params)"),
    }
}

/// The Embiggened Cry's pool: a random Spell or Field Spell that deals damage (R1748001).
fn damage_dealers() -> Value {
    json!({ "type": ["Spell", "Field Spell"], "dealsDamage": true })
}

/// The printed "a random": one card per Cry.
const CARDS: i32 = 1;

/// What the Embiggened Cry adds.
#[derive(Clone, Copy)]
enum Cry {
    /// Through v0.5.2: no Cry.
    None,
    /// Before Balance Changes VI: one card, a Spell or a Field Spell.
    Either,
    /// Since: a Field Spell, then a Spell.
    Both,
}

/// One random card from `types` that deals damage, Radiant on the Radiant face.
fn add_dealer(types: Value, radiant: bool) -> Effect {
    let mut args = json!({ "query": { "type": types, "dealsDamage": true }, "count": CARDS });
    if radiant {
        args["radiant"] = json!(true);
    }
    add_random_from_catalog(json_as(args))
}

fn amplifier(radiant: bool, embiggened_cry: Cry) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            spell_damage_aura: Some(SpellDamageAura {
                amount: declared_spell_damage(radiant),
                both: Some(true),
            }),
            ..StaticFlags::default()
        }),
        cry: match embiggened_cry {
            Cry::None => None,
            Cry::Either => Some(hook(move |ctx| {
                if !ctx.embiggened {
                    return vec![];
                }
                let mut args = json!({ "query": damage_dealers(), "count": CARDS });
                if radiant {
                    args["radiant"] = json!(true);
                }
                vec![add_random_from_catalog(json_as(args))]
            })),
            Cry::Both => Some(hook(move |ctx| {
                if !ctx.embiggened {
                    return vec![];
                }
                vec![add_dealer(json!(["Field Spell"]), radiant), add_dealer(json!(["Spell"]), radiant)]
            })),
        },
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: amplifier(false, Cry::Both),
        radiant: amplifier(true, Cry::Both),
    }
}

/// R767000: before Stinkyscape++ Balance Changes VI, the Embiggened Cry added one card from either pool.
pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: amplifier(false, Cry::Either),
        radiant: amplifier(true, Cry::Either),
    }
}

/// R767000: through v0.5.2 it had one price and no Cry; `KEPT_SCRIPTS`.
pub fn script_v0_5_2() -> CardScripts {
    CardScripts {
        base: amplifier(false, Cry::None),
        radiant: amplifier(true, Cry::None),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::damage::spell_damage_of;
    use crate::testing::*;

    const ECHOES: &str = "core-040";
    const TESLA: &str = "classic-005";
    const FILLER: &str = "core-008";

    fn game(seed: &str, p1: Value, p2: Value) -> Scenario {
        let mut sides = json!({
            "seed": seed,
            "p1": { "library": [FILLER, FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER] },
        });
        for (seat, extra) in [("p1", p1), ("p2", p2)] {
            if let Value::Object(entries) = extra {
                for (key, value) in entries {
                    sides[seat][key.as_str()] = value;
                }
            }
        }
        crate::scenario(sides)
    }

    fn health(s: &Scenario, player: PlayerId) -> i32 {
        s.state().players[player].hero.health
    }

    fn added(s: &Scenario) -> Vec<CardInstance> {
        let ids: Vec<String> = collect_events!(s.events(), GameEvent::AddedToHand { player: PlayerId::P1, instance_id, .. } => instance_id.clone());
        ids.iter().map(|id| s.card(id.as_str()).clone()).collect()
    }

    fn deals_damage(card: &CardInstance) -> bool {
        let def = crate::card_def(&card.def_id);
        def.deals_damage == Some(true) && matches!(def.type_, CardType::Spell | CardType::FieldSpell) && !def.token
    }

    mod base {
        use super::*;

    #[test]
    fn r1180000_your_spells_deal_3_more_per_hit() {
        let mut s = game(
            "m+009-yours",
            json!({ "backrow": [ID], "hand": [TRUE_STRIKE] }),
            json!({}),
        );
        s.play(TRUE_STRIKE, json!({ "targets": pick::hero(P2) }));
        assert_eq!(health(&s, P2), 23);
    }

    #[test]
    fn r1180000_the_opponents_spells_deal_3_more_too() {
        let mut s = game(
            "m+009-theirs",
            json!({ "backrow": [ID] }),
            json!({ "hand": [TRUE_STRIKE, FILLER] }),
        );
        s.end_turn();
        s.play(TRUE_STRIKE, json!({ "targets": pick::hero(P1) }));
        assert_eq!(health(&s, P1), 23);
    }

    #[test]
    fn r1180000_it_adds_to_units_spell_damage() {
        let mut s = game(
            "m+009-solarius",
            json!({ "backrow": [ID], "field": [SOLARIUS], "hand": [TRUE_STRIKE] }),
            json!({}),
        );
        assert_eq!(spell_damage_of(s.state(), P1), 5);
        s.play(TRUE_STRIKE, json!({ "targets": pick::hero(P2) }));
        assert_eq!(health(&s, P2), 21);
    }

    #[test]
    fn r1180000_a_field_spells_hit_is_not_raised() {
        let mut s = game(
            "m+009-field-spell",
            json!({ "backrow": [ID, ECHOES], "exile": [FILLER] }),
            json!({}),
        );
        s.start_turn();
        assert_eq!(health(&s, P2), 29);
    }

    #[test]
    fn r1180000_a_traps_hit_is_not_raised() {
        let mut s = game(
            "m+009-trap",
            json!({ "backrow": [ID, { "def": TESLA, "faceUp": false, "lane": 3 }] }),
            json!({ "hand": [FILLER, FILLER] }),
        );
        s.end_turn();
        s.play(FILLER, json!({ "zone": 2 }));
        let hits: Vec<i32> = collect_events!(s.events(), GameEvent::Damage { amount, .. } => *amount);
        assert_eq!(hits, vec![4]);
    }

    #[test]
    fn r1180000_face_down_it_gives_nothing() {
        let mut s = game("m+009-face-down", json!({ "backrow": [ID] }), json!({}));
        let amp = s.backrow(P1, 1).expect("the amplifier");
        s.card_mut(&amp.id).set_as = Some(SetAs {
            reveal: RevealAt::Cloaked,
            set_turn: 1,
            echo: None,
            revealing: None,
        });
        s.card_mut(&amp.id).face_up = Some(false);
        assert_eq!(spell_damage_of(s.state(), P1), 0);
        assert_eq!(spell_damage_of(s.state(), P2), 0);
    }

    #[test]
    fn r1180000_gone_it_gives_nothing() {
        let mut s = game(
            "m+009-gone",
            json!({ "backrow": [ID] }),
            json!({ "hand": [COLLATERAL, FILLER], "mana": 9 }),
        );
        s.end_turn();
        let amp = s.backrow(P1, 1).expect("the amplifier");
        s.play(COLLATERAL, json!({ "targets": [{ "pick": "instance", "instanceId": amp.id }] }));
        s.expect_in_zone(amp.id.as_str(), "exile");
        assert_eq!(spell_damage_of(s.state(), P1), 0);
        assert_eq!(spell_damage_of(s.state(), P2), 0);
    }

    #[test]
    fn r386_spell_damage_reads_through_param() {
        let mut s = game("m+009-param", json!({ "backrow": [ID] }), json!({}));
        let amp = s.backrow(P1, 1).expect("the amplifier").id.clone();
        set_param(s.card_mut(&amp), "spellDamage", 3);
        assert_eq!(spell_damage_of(s.state(), P1), 3);
        assert_eq!(spell_damage_of(s.state(), P2), 3);
    }

    #[test]
    fn r81_played_plain_it_adds_nothing() {
        let mut s = game("m+009-plain", json!({ "hand": [ID, FILLER] }), json!({}));
        s.play(ID, json!({}));
        assert!(added(&s).is_empty());
        assert_eq!(spell_damage_of(s.state(), P1), 3);
    }

    #[test]
    fn r81_r1748001_embiggened_its_cry_adds_a_random_field_spell_and_a_random_spell_that_deal_damage() {
        for n in 0..12 {
            let mut s = game(&format!("m+009-embiggened-{n}"), json!({ "hand": [ID, FILLER] }), json!({}));
            s.play(ID, json!({ "embiggen": true }));
            let made = added(&s);
            let types: Vec<CardType> = made.iter().map(|card| crate::card_def(&card.def_id).type_).collect();
            assert_eq!(types, vec![CardType::FieldSpell, CardType::Spell]);
            for card in &made {
                assert!(deals_damage(card), "{}", card.def_id);
                assert!(!card.radiant);
            }
            assert_eq!(spell_damage_of(s.state(), P1), 3);
        }
    }

    #[test]
    fn r767000_before_balance_vi_embiggened_its_cry_added_one_random_spell_or_field_spell_that_deals_damage() {
        crate::under_kept(ID, super::super::script_before_balance_vi(), || {
            let mut types: Vec<CardType> = Vec::new();
            for n in 0..30 {
                let mut s = game(&format!("m+009-embiggened-{n}"), json!({ "hand": [ID, FILLER] }), json!({}));
                s.play(ID, json!({ "embiggen": true }));
                let made = added(&s);
                assert_eq!(made.len(), 1);
                assert!(deals_damage(&made[0]), "{}", made[0].def_id);
                assert!(!made[0].radiant);
                let type_ = crate::card_def(&made[0].def_id).type_;
                if !types.contains(&type_) {
                    types.push(type_);
                }
            }
            assert!(types.contains(&CardType::Spell), "{types:?}");
        });
    }

    #[test]
    fn r767000_a_game_on_v0_5_2_embiggened_adds_nothing() {
        crate::under_kept(ID, super::super::script_v0_5_2(), || {
            let mut s = game("m+009-kept", json!({ "hand": [ID, FILLER] }), json!({}));
            s.play(ID, json!({ "embiggen": true }));
            assert!(added(&s).is_empty());
        });
    }

    /// R767000: the script kept for v0.5.2 still gives both players its Spell Damage, the catalog's.
    #[test]
    fn r767000_r1180000_a_game_on_v0_5_2_keeps_the_aura_for_both_players() {
        for (radiant, amount) in [(false, 3), (true, 6)] {
            crate::under_kept(ID, super::super::script_v0_5_2(), || {
                let mut s = game(
                    "m+009-kept-aura",
                    json!({ "hand": [card_spec(ID, radiant), FILLER] }),
                    json!({}),
                );
                s.play(ID, json!({}));
                assert_eq!(spell_damage_of(s.state(), P1), amount, "radiant {radiant}");
                assert_eq!(spell_damage_of(s.state(), P2), amount, "radiant {radiant}");
            });
        }
    }
    }

    mod radiant {
        use super::*;

    #[test]
    fn radiant_both_players_have_spell_damage_6() {
        let mut s = game(
            "m+009-radiant",
            json!({ "backrow": [card_spec(ID, true)], "hand": [TRUE_STRIKE] }),
            json!({}),
        );
        assert_eq!(spell_damage_of(s.state(), P2), 6);
        s.play(TRUE_STRIKE, json!({ "targets": pick::hero(P2) }));
        assert_eq!(health(&s, P2), 20);
    }

    #[test]
    fn r81_radiant_embiggened_both_cards_are_radiant() {
        let mut s = game(
            "m+009-radiant-embiggened",
            json!({ "hand": [card_spec(ID, true), FILLER] }),
            json!({}),
        );
        s.play(ID, json!({ "embiggen": true }));
        let made = added(&s);
        assert_eq!(made.len(), 2);
        for card in &made {
            assert!(card.radiant);
            assert!(deals_damage(card), "{}", card.def_id);
        }
        assert_eq!(spell_damage_of(s.state(), P1), 6);
    }
    }
}
