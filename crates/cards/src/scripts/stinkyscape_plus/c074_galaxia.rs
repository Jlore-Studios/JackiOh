//! SPEC §8.12 S+ #74 Galaxia (§6.2, §10.5 step 7; R83, R119, R174, R1420, R2179002, R3568000, R4826000,
//! R826). A trigger on her controller's resolved plays (§10.5 step 7, like #11 Double Header): the first Unit
//! played while she stands each turn gets a permanent buff (§10.4 layer 4) once its play resolves, its Cry
//! included (R3568000). "First" is the first play she hears, so a Unit played before she arrived this turn
//! does not count (the designer's note). She ignores her own play (R119) and a play that resolved as she
//! arrived. `GRANTED_TURN` remembers the turn of her last grant; a new turn or arrival is a new offer. A
//! card set face-down is no Unit (R783004), a cast on draw no play (R2179002). A first Unit that leaves the
//! field before resolving spends the offer unbuffed (R4826000); one that came back (Reborn) is a new
//! arrival, not in play on that stay (R83, R174).
//! R8686001 (R2476000): whether this turn's buff is spent shows after "The first Unit you play each turn".

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-074";

const GRANTED_TURN: &str = "grantedTurn";

/// Her controller's counted resolved Unit play: its id, and whether it stayed in play (`permanent`, R174).
fn played_unit(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<(String, bool)> {
    let GameEvent::CardResolved {
        player,
        instance_id,
        permanent,
        ..
    } = event
    else {
        return None;
    };
    // R2179002: a card cast on draw is no play. R119: she does not answer her own play.
    let this = ctx.self_.as_ref()?;
    if *player != ctx.controller
        || cast_on_draw_event(event)
        || *instance_id == this.id
        || played_type_of(&*ctx.state, event) != Some(CardType::Unit)
    {
        return None;
    }
    Some((instance_id.clone(), *permanent))
}

fn first_unit() -> TriggerDef {
    TriggerDef::new("g74-first-unit", &[GameEventType::CardResolved], |ctx, event| {
        let Some((unit_id, permanent)) = played_unit(&*ctx, event) else {
            return vec![];
        };
        let turn = ctx.state.turn;
        if recalled(&*ctx, GRANTED_TURN) == Some(json!(turn)) {
            return vec![];
        }
        let mut effects = vec![remember(json_as(json!({ "key": GRANTED_TURN, "value": turn })))];
        // R83, R174, R4826000: buff only if the Unit stayed in play (`permanent`) and still stands face-up
        // under her controller; one that left during resolution (e.g. Reborn after its Cry) is a new arrival.
        let state: &GameState = &*ctx.state;
        let standing = permanent
            && find_instance(state, &unit_id).is_some_and(|unit| {
                unit.zone.z() == ZoneName::Field
                    && unit.controller == ctx.controller
                    && card_type_of(state, unit) == CardType::Unit
            });
        if standing {
            effects.push(buff(json_as(json!({
                "target": { "of": "instance", "instanceId": unit_id },
                "attack": param(&*ctx, "attack"),
            }))));
        }
        effects
    })
}

/// R8686001: whether this turn's buff is spent.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let spent = i32::from(ctx.self_.memory.get(GRANTED_TURN) == Some(&json!(ctx.state.turn)));
        vec![PreviewValue {
            label: "The first Unit you play each turn".to_string(),
            value: spent,
            display: Some(format!("{spent}/1")),
            ids: None,
        }]
    })
}

fn galaxia() -> Script {
    Script {
        triggers: vec![first_unit()],
        preview: Some(preview()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = galaxia();
    // Same script: the Radiant face's +6 is its declared `attack`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// S+ #74 Galaxia — SPEC §8.12 row 74 (R83, R119, R174, R2179002, R3568000, R4826000).
#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const FIRST: &str = "stand-in (1) 2/2";
    const SECOND: &str = "stand-in (1) 3/3";
    const THIRD: &str = "stand-in (1) 4/4";
    const FOURTH: &str = "stand-in (1) 5/5";
    const ENEMY: &str = "stand-in (1) 6/6"; // p2's own Unit
    const SPELL: &str = "stand-in (0) Spell";
    const OCCIDENTAL: &str = "traininggrounds-028";
    const EXILE: &str = "classic-010";

    fn bonus(radiant: bool) -> i32 {
        if radiant { 6 } else { 3 }
    }

    fn board(radiant: bool, hand: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": hand,
                "field": [card_spec(ID, radiant)],
                "mana": 10,
                "library": [FILLER, FILLER, FILLER],
            },
            "p2": { "hand": [ENEMY, FILLER], "mana": 10, "library": [FILLER, FILLER, FILLER] },
        }))
    }

    #[test]
    fn r3568000_first_unit_each_turn_gets_the_buff() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = board(radiant, json!([FIRST, SECOND, FILLER]));
            s.play(FIRST, json!({}));
            s.expect_stats(FIRST, json!({ "attack": 2 + bonus(radiant), "health": 2 }));
            s.play(SECOND, json!({}));
            s.expect_stats(SECOND, json!({ "attack": 3, "health": 3 }));
        }
    }

    #[test]
    fn r3568000_the_buff_is_permanent() {
        crate::register_all();
        let mut s = board(false, json!([FIRST, SECOND, FILLER]));
        s.play(FIRST, json!({}));
        s.end_turn().end_turn();
        s.expect_stats(FIRST, json!({ "attack": 2 + bonus(false) }));
    }

    #[test]
    fn r3568000_a_spell_is_not_a_unit() {
        crate::register_all();
        let mut s = board(false, json!([SPELL, FIRST, FILLER]));
        s.play(SPELL, json!({}));
        s.play(FIRST, json!({}));
        s.expect_stats(FIRST, json!({ "attack": 2 + bonus(false) }));
    }

    #[test]
    fn r3568000_a_unit_before_a_mid_turn_arrival_does_not_consume_it() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [FIRST, card_spec(ID, radiant), SECOND, FILLER],
                    "mana": 10,
                    "library": [FILLER, FILLER, FILLER],
                },
                "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
            }));
            s.play(FIRST, json!({}));
            s.play(ID, json!({}));
            // Neither the Unit before her nor she herself (R119) took the aura, base attack 4, Radiant 8.
            s.expect_stats(FIRST, json!({ "attack": 2 }));
            s.expect_stats(ID, json!({ "attack": if radiant { 8 } else { 4 } }));
            s.play(SECOND, json!({}));
            s.expect_stats(SECOND, json!({ "attack": 3 + bonus(radiant) }));
            s.expect_stats(FIRST, json!({ "attack": 2 }));
        }
    }

    #[test]
    fn r3568000_the_buff_returns_next_turn() {
        crate::register_all();
        let mut s = board(false, json!([FIRST, SECOND, THIRD, FOURTH, FILLER]));
        s.play(FIRST, json!({})).play(SECOND, json!({}));
        s.expect_stats(FIRST, json!({ "attack": 2 + bonus(false) }));
        s.expect_stats(SECOND, json!({ "attack": 3 }));
        s.end_turn().end_turn();
        // A new turn of p1's: the first Unit takes it again, the next does not.
        s.play(THIRD, json!({})).play(FOURTH, json!({}));
        s.expect_stats(THIRD, json!({ "attack": 4 + bonus(false) }));
        s.expect_stats(FOURTH, json!({ "attack": 5 }));
        s.expect_stats(FIRST, json!({ "attack": 2 + bonus(false) }));
    }

    #[test]
    fn r3568000_enemy_units_are_untouched() {
        crate::register_all();
        let mut s = board(false, json!([FILLER]));
        s.end_turn();
        // p2's turn: their first Unit is not her controller's play.
        s.play(ENEMY, json!({}));
        s.expect_stats(ENEMY, json!({ "attack": 6 }));
    }

    #[test]
    fn r4826000_first_unit_dying_to_its_cry_spends_the_buff_so_second_unit_gets_nothing() {
        crate::under_kept(OCCIDENTAL, crate::scripts::training_grounds::c028_occidental::script_before_balance_vg_ii(), || {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [OCCIDENTAL, SECOND, FILLER],
                    "field": [{ "def": ID, "lane": 1 }],
                    "mana": 10,
                    "library": [FILLER, FILLER, FILLER],
                },
                "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
            }));
            s.play(OCCIDENTAL, json!({ "zone": 5 }));
            s.expect_in_zone(OCCIDENTAL, "graveyard");
            s.play(SECOND, json!({ "zone": 2 }));
            let second_id = s.unit_at(P1, 2).id;
            assert_eq!(
                s.stats(second_id.as_str()).attack,
                3,
                "the second Unit played this turn is not the first"
            );
        });
    }

    #[test]
    fn r4826000_a_countered_first_unit_never_resolved_so_second_unit_gets_the_buff() {
        let mut s = scenario(json!({
            "p1": {
                "hand": [FIRST, SECOND, FILLER],
                "field": [{ "def": ID, "lane": 1 }],
                "mana": 10,
                "library": [FILLER, FILLER, FILLER],
            },
            "p2": {
                "backrow": [{ "def": EXILE, "faceUp": false, "lane": 2 }],
                "hand": [FILLER],
                "library": [FILLER, FILLER],
            },
        }));
        // p1 plays FIRST (cost 1) into lane 2; p2's Exile trap counters and exiles it.
        s.play(FIRST, json!({ "zone": 2 }));
        s.expect_in_zone(FIRST, "exile");
        // R448: a countered play was never resolved and never played; the next Unit to resolve is the first.
        s.play(SECOND, json!({ "zone": 3 }));
        let second_id = s.unit_at(P1, 3).id;
        assert_eq!(
            s.stats(second_id.as_str()).attack,
            3 + bonus(false),
            "the first Unit to resolve gets the buff"
        );
    }

    #[test]
    fn r174_r4826000_first_unit_with_reborn_dying_to_its_cry_is_not_buffed() {
        crate::under_kept(OCCIDENTAL, crate::scripts::training_grounds::c028_occidental::script_before_balance_vg_ii(), || {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [OCCIDENTAL, SECOND, FILLER],
                    "field": [{ "def": ID, "lane": 1 }],
                    "mana": 10,
                    "library": [FILLER, FILLER, FILLER],
                },
                "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
            }));
            s.card_mut(OCCIDENTAL).granted_keywords.push(Keyword::Reborn);
            s.play(OCCIDENTAL, json!({ "zone": 5 }));
            let occ_id = s.unit_at(P1, 5).id;
            assert_eq!(
                s.stats(occ_id.as_str()).attack,
                9,
                "Occidental returned via Reborn does not receive the first-unit buff"
            );
            s.play(SECOND, json!({ "zone": 2 }));
            let second_id = s.unit_at(P1, 2).id;
            assert_eq!(
                s.stats(second_id.as_str()).attack,
                3,
                "the second Unit played this turn is not the first"
            );
        });
    }

    mod r8686001_shows_what_it_remembers {
        use super::*;
        fn board(def: Value) -> Scenario {
            scenario(json!({
                "seed": "remembered",
                "p1": { "field": [def], "hand": [FILLER, FILLER], "library": crate::filler(4), "mana": 10 },
                "p2": idle(),
            }))
        }

        #[test]
        fn r8686001_it_shows_whether_this_turns_offer_is_spent() {
            let mut s = board(json!({ "def": super::super::ID, "lane": 1 }));
            let id = s.card(super::super::ID).id.clone();
            let shown = |spent: i32| vec![("The first Unit you play each turn".to_string(), spent, Some(format!("{spent}/1")))];
            assert_eq!(crate::preview_seen(&s, P1, &id), shown(0));
            let turn = s.state().turn;
            crate::remembering(&mut s, &id, super::super::GRANTED_TURN, json!(turn));
            assert_eq!(crate::preview_seen(&s, P2, &id), shown(1));
            crate::remembering(&mut s, &id, super::super::GRANTED_TURN, json!(turn - 1));
            assert_eq!(crate::preview_seen(&s, P1, &id), shown(0));
        }
    }
}
