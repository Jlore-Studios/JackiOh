//! SPEC §8.19 VG+ #12 Midnight Tumulation (R9652005, R9663050, R9663053, R5865403, R10232008, R10742000, R767000).
//! Disciple of Jafka: her Cry adds a new Jafka (`disciple_cry`), so a game holding her counts hits for that Jafka
//! (`counts_hits`, R9663050). All her damage Burns since #10232 (R10232008) and also
//! applied Toxic before (`script_before_10232`). The Cry then asks how much mana to spend, 0 up to
//! `most` or what is left, and splits the damage among the enemy Units (`damage_split`); with no enemy Unit it asks
//! and spends nothing, and with no mana left it splits its first number at once (R9663053).
//! Since #10742 the Cry also Overloads, whatever it then finds to hit (R10742000); `script_before_10742` is without.

use jackioh_engine::credit::spendable_mana;
use jackioh_engine::effects::{
    ChooseModeArgs, DamageSplitArgs, SpendExtraManaArgs, SplitAmong, choose_mode, chosen_options, damage_split,
    spend_extra_mana,
};
use jackioh_engine::mana::has_infinite_mana;
use jackioh_engine::prelude::*;

use crate::disciples::disciple_cry;
use crate::scripts::vainglorious_plus::c011_jafka::ID as JAFKA;

pub const ID: &str = "vaingloriousplus-012";

const SPEND_STEP: &str = "spend";
/// The damage for no mana, and what each mana spent adds; each one past the list adds its last.
const DAMAGE: i32 = 2;
const DAMAGE_STEPS: [i32; 3] = [2, 2, 4];
/// R767000: the damage for no mana before #10742; each mana spent then added one more than the last did.
const BASE_DAMAGE: i32 = 1;
const RADIANT_MULTIPLE: i32 = 2;
/// The flags of "damage also Burns" and "damage also applies Toxic".
const BURNS: &str = "damageAlsoBurns";
const TOXIC: &str = "damageAlsoToxic";

/// 2, 4, 6, 10 for 0 to 3 mana; Radiant doubles it.
fn damage_for(spent: i32, radiant: bool) -> i32 {
    let last = DAMAGE_STEPS[DAMAGE_STEPS.len() - 1];
    let steps = DAMAGE_STEPS.into_iter().chain(std::iter::repeat(last));
    doubled(DAMAGE + steps.take(spent.max(0) as usize).sum::<i32>(), radiant)
}

/// R767000: 1, 3, 6, 10 for 0 to 3 mana.
fn damage_before_10742(spent: i32, radiant: bool) -> i32 {
    doubled((1..=spent).map(|mana| mana + 1).sum::<i32>() + BASE_DAMAGE, radiant)
}

/// R767000: 1, 2, 4, 7, 11, 16 for 0 to 5 mana.
fn damage_before_10232(spent: i32, radiant: bool) -> i32 {
    doubled(BASE_DAMAGE + spent * (spent + 1) / 2, radiant)
}

fn doubled(damage: i32, radiant: bool) -> i32 {
    if radiant { damage * RADIANT_MULTIPLE } else { damage }
}

type DamageFor = fn(i32, bool) -> i32;

fn split(spent: i32, radiant: bool, damage_for: DamageFor) -> Vec<Effect> {
    vec![
        spend_extra_mana(SpendExtraManaArgs { amount: spent }),
        damage_split(DamageSplitArgs {
            amount: damage_for(spent, radiant),
            among: Some(SplitAmong::EnemyUnits),
            per_hit: None,
        }),
    ]
}

/// R10742000, before the prompt; no Overload under a definition that declares none (R767000).
fn overload(ctx: &EffectContext<'_>) -> Option<Effect> {
    let amount = param_or(ctx, "overload", 0);
    (amount != 0).then(|| next_turn_mana(json_as(json!({ "amount": -amount }))))
}

fn ask_mana(ctx: &EffectContext<'_>, radiant: bool, damage_for: DamageFor) -> Vec<Effect> {
    if active_units_of(ctx.state, opponent_of(ctx.controller)).is_empty() {
        return vec![];
    }
    let printed = param(ctx, "most");
    let most = if has_infinite_mana(ctx.state, ctx.controller) {
        printed
    } else {
        printed.min(spendable_mana(ctx.state, ctx.controller))
    };
    if most <= 0 {
        return split(0, radiant, damage_for);
    }
    let options: Vec<String> = (0..=most).map(|spent| spent.to_string()).collect();
    let labels: IndexMap<String, String> =
        (0..=most).map(|spent| (spent.to_string(), format!("({spent}): {} damage", damage_for(spent, radiant)))).collect();
    vec![choose_mode(ChooseModeArgs {
        options,
        step: SPEND_STEP.to_string(),
        prompt: Some("Spend how much mana?".to_string()),
        data: None,
        by: None,
        labels: Some(labels),
    })]
}

fn face(radiant: bool, damage_for: DamageFor, rider: &str) -> Script {
    Script {
        static_flags: Some(json_as(json!({ "countsHits": true, rider: true }))),
        cry: Some(disciple_cry(JAFKA, radiant, move |ctx, radiant| {
            let mut effects: Vec<Effect> = overload(ctx).into_iter().collect();
            effects.extend(ask_mana(ctx, radiant, damage_for));
            effects
        })),
        resume: IndexMap::from([(
            SPEND_STEP,
            hook(move |ctx| {
                let spent = chosen_options(ctx).first().and_then(|option| option.parse::<i32>().ok());
                spent.map_or_else(Vec::new, |spent| split(spent, radiant, damage_for))
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, damage_for, BURNS),
        radiant: face(true, damage_for, BURNS),
    }
}

/// R767000: before #10742, 1 and 3 damage for 0 and 1 mana, and no Overload.
pub fn script_before_10742() -> CardScripts {
    CardScripts {
        base: face(false, damage_before_10742, BURNS),
        radiant: face(true, damage_before_10742, BURNS),
    }
}

/// R767000: before #10232 her damage applied Toxic, and the Cry's numbers were `damage_before_10232`.
pub fn script_before_10232() -> CardScripts {
    CardScripts {
        base: face(false, damage_before_10232, TOXIC),
        radiant: face(true, damage_before_10232, TOXIC),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::*;

    const WALL: &str = "stand-in (1) 0/40";
    const ARMORED: &str = "stand-in (1) 0/40 Armor 3";
    const COST: i32 = 2;

    fn board(radiant: bool, mana: i32, theirs: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": "midnight",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "mana": mana, "library": filler(6) },
            "p2": { "hand": filler(1), "field": theirs, "library": filler(6) },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        s
    }

    fn dealt(s: &Scenario) -> i32 {
        units_of(s, P2).iter().map(|unit| unit.damage).sum()
    }

    #[test]
    fn r9652005_she_always_adds_a_new_jafka() {
        for radiant in [false, true] {
            let mut s = board(radiant, 10, json!([]));
            s.play(ID, json!({}));
            assert!(s.state().pending.is_none(), "no enemy Unit, no question");
            let jafka = s.hand(P1).into_iter().find(|card| card.def_id == JAFKA).expect("a Jafka");
            assert_eq!(jafka.radiant, radiant);
            s.expect_mana(P1, 10 - COST);
        }
    }

    #[test]
    fn a_full_hand_burns_the_jafka_and_the_cry_still_asks() {
        let mut hand = vec![card_spec(ID, false)];
        hand.extend(vec![json!(FILLER); HAND_CAP as usize]);
        let mut s = scenario(json!({
            "p1": { "hand": hand, "mana": 10, "library": filler(6) },
            "p2": { "hand": filler(1), "field": [WALL], "library": filler(6) },
        }));
        s.play(ID, json!({}));
        assert!(s.hand(P1).iter().all(|card| card.def_id != JAFKA));
        assert_eq!(s.prompt_modes().len(), 4);
    }

    #[test]
    fn r10232008_r9663053_the_mana_spent_sets_the_damage_split_among_enemy_units() {
        for (radiant, table) in [(false, [2, 4, 6, 10]), (true, [4, 8, 12, 20])] {
            for (spent, total) in table.into_iter().enumerate() {
                let mut s = board(radiant, 10, json!([{ "def": WALL, "lane": 1 }, { "def": WALL, "lane": 3 }]));
                let hero = s.state().players.p2.hero.health;
                s.play(ID, json!({}));
                assert_eq!(s.prompt_modes(), ["0", "1", "2", "3"]);
                s.answer(pick::mode(spent.to_string()));
                assert_eq!(dealt(&s), total);
                let burning = units_of(&s, P2).iter().filter_map(|unit| unit.counters.burn).sum::<i32>();
                assert_eq!(burning, total, "its damage Burns");
                assert!(units_of(&s, P2).iter().all(|unit| toxic_on(unit) == 0));
                assert_eq!(s.state().players.p2.hero.health, hero, "Units alone");
                s.expect_mana(P1, 10 - COST - spent as i32);
            }
        }
    }

    #[test]
    fn r9663053_no_more_than_the_mana_left_is_offered() {
        let mut s = board(false, COST + 2, json!([WALL]));
        s.play(ID, json!({}));
        assert_eq!(s.prompt_modes(), ["0", "1", "2"]);
        s.answer(pick::mode("2"));
        assert_eq!(dealt(&s), 6);
        s.expect_mana(P1, 0);
    }

    #[test]
    fn r9663053_with_no_mana_left_it_splits_the_first_number_unasked() {
        for (radiant, total) in [(false, 2), (true, 4)] {
            let mut s = board(radiant, COST, json!([WALL]));
            s.play(ID, json!({}));
            assert!(s.state().pending.is_none());
            assert_eq!(dealt(&s), total);
        }
    }

    /// R10742000: with no enemy Unit to split among, too.
    #[test]
    fn r10742000_its_cry_overloads_whatever_it_hits() {
        for radiant in [false, true] {
            for theirs in [json!([]), json!([WALL])] {
                let mut s = board(radiant, COST, theirs);
                s.play(ID, json!({}));
                assert_eq!(s.state().players.p1.mana.next_turn_mod, -1, "radiant {radiant}");
            }
        }
    }

    #[test]
    fn r767000_before_10742_the_first_two_numbers_were_1_and_3() {
        crate::register_all();
        crate::under_kept(ID, script_before_10742(), || {
            for (spent, total) in [1, 3, 6, 10].into_iter().enumerate() {
                let mut s = board(false, 10, json!([WALL]));
                s.play(ID, json!({}));
                s.answer(pick::mode(spent.to_string()));
                assert_eq!(dealt(&s), total);
            }
        });
    }

    #[test]
    fn r767000_before_10232_the_damage_applied_toxic_on_the_old_numbers() {
        crate::register_all();
        crate::under_kept(ID, script_before_10232(), || {
            for (radiant, total) in [(false, 7), (true, 14)] {
                let mut s = board(radiant, 10, json!([WALL]));
                s.play(ID, json!({}));
                s.answer(pick::mode("3"));
                assert_eq!(dealt(&s), total);
                assert_eq!(units_of(&s, P2).iter().map(toxic_on).sum::<i32>(), total);
            }
        });
    }

    #[test]
    fn it_pierces_armor() {
        let mut s = board(false, COST, json!([ARMORED]));
        s.play(ID, json!({}));
        assert_eq!(dealt(&s), 2);
    }

    #[test]
    fn r9663050_her_hits_count_for_the_jafka_she_adds() {
        let mut s = board(false, 10, json!([WALL]));
        s.play(ID, json!({}));
        s.answer(pick::mode("3"));
        let hits = s.count(GameEventType::Damage) as i32;
        assert!(hits > 0);
        assert_eq!(jackioh_engine::heroic::hits_dealt(s.state(), P1), hits);
        assert_eq!(braced_in_hand(&s, P1, JAFKA), format!("dealt damage 30 times this game {{{hits}}}"));
    }
}
