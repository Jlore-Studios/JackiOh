//! SPEC §8.16 VG #54.1 Harmony Note (R5865100, R5865450; §6.3, R757, R5237001).
//! A Spell token Viola (#54) deals. Its caster's hero and Units are healed {heal}; each Unit
//! and the hero gain Armor {armor} for good (R9131010). Spell Damage raises both. Radiant's Echo 2 resolves it
//! three times, the Armor stacking. `script_before_9131` keeps the Armor that lasted until its caster's next
//! turn, the hero's a modifier through the opponent's next turn (R767000).

use jackioh_engine::damage::spell_damage_of;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-054-1";

const RADIANT_ECHO: i32 = 2;
/// "Until the start of your next turn": one of the caster's turns starting.
const ARMOR_TURNS: i32 = 1;

fn harmony(ctx: &mut EffectContext<'_>, lasts: bool) -> Vec<Effect> {
    let raised = spell_damage_of(ctx.state, ctx.controller).max(0);
    let heal_amount = param(ctx, "heal") + raised;
    let armor = param(ctx, "armor") + raised;
    let units: Vec<String> = cards_in_scope(ctx, &json_as(json!({ "side": "self" })))
        .into_iter()
        .map(|card| card.id)
        .collect();
    let mut effects = vec![heal(json_as(json!({ "target": { "of": "selfHero" }, "amount": heal_amount })))];
    for id in &units {
        effects.push(heal(json_as(json!({
            "target": { "of": "instance", "instanceId": id },
            "amount": heal_amount,
        }))));
    }
    if lasts {
        effects.extend(units.iter().map(|id| {
            grant_keyword(json_as(json!({
                "target": { "of": "instance", "instanceId": id },
                "keyword": { "kind": "Armor", "n": armor },
            })))
        }));
        effects.push(gain_hero_armor(json_as(json!({ "amount": armor }))));
        return effects;
    }
    for id in &units {
        effects.push(grant_for_turns(GrantForTurnsArgs {
            target: json_as(json!({ "of": "instance", "instanceId": id })),
            keywords: vec![Keyword::Armor { n: armor }],
            attack: None,
            turns: ARMOR_TURNS,
        }));
    }
    let opponent = opponent_of(ctx.controller);
    effects.push(add_player_modifier(json_as(json!({
        "mod": {
            "kind": "heroArmor",
            "amount": armor,
            "expiry": { "until": "nextTurnOf", "player": opponent, "fromTurn": ctx.sink.state.turn }
        }
    }))));
    effects
}

fn face(radiant: bool, lasts: bool) -> Script {
    Script {
        static_flags: radiant.then(|| StaticFlags {
            echo: Some(RADIANT_ECHO),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| harmony(ctx, lasts))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, true),
    }
}

/// R767000: before #9131, Armor until the caster's next turn.
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;
    use jackioh_engine::damage::hero_armor_of;

    use super::{ID, script_before_9131};

    /// Arch Mage: Spell Damage +3.
    const ARCH_MAGE: &str = "meditativeplus-008";

    fn board(radiant: bool, mine: Value) -> Scenario {
        scenario(json!({
            "p1": { "health": 20, "hand": [{ "def": ID, "radiant": radiant }], "field": mine, "mana": 10, "library": filler(6) },
            "p2": { "hand": filler(1), "field": [VANILLA], "library": filler(6) },
        }))
    }

    fn armor_of_unit(s: &Scenario, unit: &CardInstance) -> i32 {
        s.stats(unit).keywords.iter().map(|keyword| match keyword {
            Keyword::Armor { n } => *n,
            _ => 0,
        }).sum()
    }

    /// R9131010: the hero and each friendly Unit healed 2 and given 2 Armor for good.
    #[test]
    fn r9131010_heals_allies_and_armors_them_for_good() {
        let mut s = board(false, json!([{ "def": VANILLA, "damage": 3 }]));
        let (mine, theirs) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
        s.state_mut().players[P2].hero.health = 20;
        s.play(ID, json!({}));
        s.expect_health(P1, 22);
        s.expect_health(P2, 20);
        assert_eq!(s.card(&mine).damage, 1);
        assert_eq!(armor_of_unit(&s, &theirs), 0);
        for _ in 0..4 {
            assert_eq!(armor_of_unit(&s, &mine), 2);
            assert_eq!(hero_armor_of(s.state(), P1), 2);
            s.end_turn();
        }
    }

    /// R5865450, R767000: before #9131 the Armor lasted until p1's next turn started.
    #[test]
    fn r5865450_r767000_the_kept_scripts_armor_ends_as_your_next_turn_starts() {
        crate::under_kept(ID, script_before_9131(), armor_until_your_next_turn);
    }

    fn armor_until_your_next_turn() {
        let mut s = board(false, json!([{ "def": VANILLA, "damage": 3 }]));
        let (mine, theirs) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
        s.state_mut().players[P2].hero.health = 20;
        s.play(ID, json!({}));
        s.expect_health(P1, 22);
        s.expect_health(P2, 20);
        assert_eq!(s.card(&mine).damage, 1);
        assert_eq!(armor_of_unit(&s, &mine), 2);
        assert_eq!(armor_of_unit(&s, &theirs), 0);
        assert_eq!(hero_armor_of(s.state(), P1), 2);
        s.end_turn();
        assert_eq!(hero_armor_of(s.state(), P1), 2, "it holds through the opponent's turn");
        assert_eq!(armor_of_unit(&s, &mine), 2);
        s.end_turn();
        assert_eq!(s.state().active, P1);
        assert_eq!(hero_armor_of(s.state(), P1), 0, "gone as p1's next turn starts");
        assert_eq!(armor_of_unit(&s, &mine), 0);
    }

    /// R5865450: Spell Damage +3 raises the heal and the Armor alike.
    #[test]
    fn r5865450_spell_damage_raises_the_heal_and_the_armor() {
        let mut s = board(false, json!([ARCH_MAGE]));
        let mage = s.unit_at(P1, 1);
        s.play(ID, json!({}));
        s.expect_health(P1, 25);
        assert_eq!(armor_of_unit(&s, &mage), 5);
        assert_eq!(hero_armor_of(s.state(), P1), 5);
    }

    #[test]
    fn radiant_resolves_three_times() {
        let mut s = board(true, json!([]));
        s.play(ID, json!({}));
        s.expect_health(P1, 26);
        assert_eq!(hero_armor_of(s.state(), P1), 6, "the Armor adds up");
    }
}
