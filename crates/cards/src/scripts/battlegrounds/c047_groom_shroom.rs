//! SPEC §8.18 BG #47 Groom Shroom (R9249052, R9249053, R9254001, R129).
//! The Tokens stand on their base face, with Taunt and the declared `buff`.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{instance, my_last_unit_died};

pub const ID: &str = "battlegrounds-047";

const FELINOR_TOKEN: &str = "core-t-felinor";

fn groom_shroom() -> TriggerDef {
    TriggerDef::new("groom-shroom", &[GameEventType::Destroyed], |ctx, _event| {
        let gain = param(&*ctx, "buff");
        vec![
            fill_board(json_as(json!({ "defId": FELINOR_TOKEN }))),
            for_each_card(ForEachCardArgs {
                cards: Arc::new(|now: &mut EffectContext<'_>| summoned_so_far(now)),
                each: Arc::new(|id: &str| {
                    grant_keyword(json_as(
                        json!({ "target": instance(id), "keyword": { "kind": "Taunt" } }),
                    ))
                }),
            }),
            for_each_card(ForEachCardArgs {
                cards: Arc::new(|now: &mut EffectContext<'_>| summoned_so_far(now)),
                each: Arc::new(move |id: &str| {
                    buff(json_as(
                        json!({ "target": instance(id), "attack": gain, "health": gain }),
                    ))
                }),
            }),
        ]
    })
    .with_when(my_last_unit_died)
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![groom_shroom()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    const TOKEN: &str = "core-t-felinor";

    fn filled(radiant: bool) -> Vec<(String, i32, i32)> {
        let mut s = staged(ID, radiant, &[PREY], &["stand-in (1) 1/9"]);
        strike(&mut s, 1, 1);
        assert_eq!(springs(&s), 1);
        for token in units_of(&s, P1) {
            assert!(!token.radiant && has_keyword(&s.stats(&token).keywords, KeywordKind::Taunt));
        }
        board(&s, P1)
    }

    fn tokens(gain: i32) -> Vec<(String, i32, i32)> {
        let printed = card_def(TOKEN).base;
        let (attack, health) = (printed.attack.expect("one"), printed.health.expect("one"));
        vec![(TOKEN.to_string(), attack + gain, health + gain); 5]
    }

    #[test]
    fn base_the_last_death_fills_the_board() {
        assert_eq!(filled(false), tokens(1));
    }

    #[test]
    fn radiant_gives_2_2() {
        assert_eq!(filled(true), tokens(2));
    }

    #[test]
    fn a_death_that_leaves_one_standing_leaves_it_set() {
        let mut s = staged(ID, false, &[PREY, WALL], &["stand-in (1) 1/9"]);
        strike(&mut s, 1, 1);
        assert_eq!(springs(&s), 0);
    }
}
