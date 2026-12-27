//! SPEC §8.19 VG+ #12 Midnight Tumulation (R9652005, R9663050, R9663053, R5865403).
//! Disciple of Jafka: her Cry adds a new Jafka (`disciple_cry`), so a game holding her counts hits for that Jafka
//! (`counts_hits`, R9663050). All her damage also applies Toxic. The Cry then asks how much mana to spend, 0 up to
//! `most` or what is left, and splits the damage among the enemy Units (`damage_split`); with no enemy Unit it asks
//! and spends nothing, and with no mana left it splits its first number at once (R9663053).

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
/// The damage for no mana; each mana spent then adds one more than the last did.
const BASE_DAMAGE: i32 = 1;
const RADIANT_MULTIPLE: i32 = 2;

/// 1, 2, 4, 7, 11, 16 for 0 to 5 mana; Radiant doubles it.
fn damage_for(spent: i32, radiant: bool) -> i32 {
    let base = BASE_DAMAGE + spent * (spent + 1) / 2;
    if radiant { base * RADIANT_MULTIPLE } else { base }
}

fn split(spent: i32, radiant: bool) -> Vec<Effect> {
    vec![
        spend_extra_mana(SpendExtraManaArgs { amount: spent }),
        damage_split(DamageSplitArgs {
            amount: damage_for(spent, radiant),
            among: Some(SplitAmong::EnemyUnits),
            per_hit: None,
        }),
    ]
}

fn ask_mana(ctx: &EffectContext<'_>, radiant: bool) -> Vec<Effect> {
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
        return split(0, radiant);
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

fn face(radiant: bool) -> Script {
    Script {
        static_flags: Some(json_as(json!({ "countsHits": true, "damageAlsoToxic": true }))),
        cry: Some(disciple_cry(JAFKA, radiant, |ctx, radiant| ask_mana(ctx, radiant))),
        resume: IndexMap::from([(
            SPEND_STEP,
            hook(move |ctx| {
                let spent = chosen_options(ctx).first().and_then(|option| option.parse::<i32>().ok());
                spent.map_or_else(Vec::new, |spent| split(spent, radiant))
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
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
        assert_eq!(s.prompt_modes().len(), 6);
    }

    #[test]
    fn r9663053_the_mana_spent_sets_the_damage_split_among_enemy_units() {
        for (radiant, table) in [(false, [1, 2, 4, 7, 11, 16]), (true, [2, 4, 8, 14, 22, 32])] {
            for (spent, total) in table.into_iter().enumerate() {
                let mut s = board(radiant, 10, json!([{ "def": WALL, "lane": 1 }, { "def": WALL, "lane": 3 }]));
                let hero = s.state().players.p2.hero.health;
                s.play(ID, json!({}));
                assert_eq!(s.prompt_modes(), ["0", "1", "2", "3", "4", "5"]);
                s.answer(pick::mode(spent.to_string()));
                assert_eq!(dealt(&s), total);
                assert_eq!(units_of(&s, P2).iter().map(toxic_on).sum::<i32>(), total, "its damage applies Toxic");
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
        assert_eq!(dealt(&s), 4);
        s.expect_mana(P1, 0);
    }

    #[test]
    fn r9663053_with_no_mana_left_it_splits_the_first_number_unasked() {
        for (radiant, total) in [(false, 1), (true, 2)] {
            let mut s = board(radiant, COST, json!([WALL]));
            s.play(ID, json!({}));
            assert!(s.state().pending.is_none());
            assert_eq!(dealt(&s), total);
        }
    }

    #[test]
    fn it_pierces_armor() {
        let mut s = board(false, COST, json!([ARMORED]));
        s.play(ID, json!({}));
        assert_eq!(dealt(&s), 1);
    }

    #[test]
    fn r9663050_her_hits_count_for_the_jafka_she_adds() {
        let mut s = board(false, 10, json!([WALL]));
        s.play(ID, json!({}));
        s.answer(pick::mode("3"));
        let hits = s.count(GameEventType::Damage) as i32;
        assert!(hits > 0);
        assert_eq!(jackioh_engine::heroic::hits_dealt(s.state(), P1), hits);
        assert_eq!(braced_in_hand(&s, P1, JAFKA), format!("dealt damage 20 times this game {{{hits}}}"));
    }
}
