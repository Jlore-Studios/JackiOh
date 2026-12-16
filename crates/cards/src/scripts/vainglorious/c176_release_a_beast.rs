//! SPEC §8.16 VG #176 Release a Beast (R5865100, R7779005; §6.3 Summon, forced attack, R53, R64, R129).
//! One draw from the Frenzy Units (`query::frenzy_units`) into R64's leftmost open zone, then forced attacks
//! (R53) on a random enemy Unit each, drawn as each begins, until it dies or leaves the field, no enemy Unit
//! is left, or `LIBRARY_CAP` attacks are made (`forced_attack_random`).

use jackioh_engine::config::LIBRARY_CAP;
use jackioh_engine::prelude::*;

use crate::query::frenzy_units;

pub const ID: &str = "vainglorious-176";

/// R7779005: the Frenzy Unit this cast summoned.
fn the_beast(ctx: &mut EffectContext<'_>) -> Vec<String> {
    let frenzied = crate::query::query(&frenzy_units());
    summoned_so_far(ctx)
        .into_iter()
        .filter(|id| {
            find_instance(ctx.state, id)
                .is_some_and(|card| card.controller == ctx.controller && frenzied.iter().any(|def| def.id == card.def_id))
        })
        .take(1)
        .collect()
}

fn release(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![
                summon_random(SummonRandomArgs {
                    query: Some(frenzy_units()),
                    radiant: Some(radiant),
                    ..SummonRandomArgs::default()
                }),
                for_each_card(ForEachCardArgs {
                    cards: Arc::new(the_beast),
                    each: Arc::new(|id: &str| {
                        forced_attack_random(ForcedAttackRandomArgs {
                            attacker: json_as(json!({ "of": "instance", "instanceId": id })),
                            among: Some(AttackAmong::EnemyUnits),
                            times: Some(LIBRARY_CAP),
                        })
                    }),
                }),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: release(false),
        radiant: release(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::query::{frenzy_units, query};
    use crate::testing::*;

    /// A Unit no Frenzy Unit survives striking.
    const GIANT: &str = "stand-in (1) 99/99";
    /// One-hit Units.
    const WISP: &str = "stand-in (1) 1/1";

    fn release(radiant: bool, theirs: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "field": theirs, "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn beast(s: &Scenario) -> CardInstance {
        s.unit_at(P1, 1)
    }

    /// R7779005: a Frenzy Unit, Radiant on the Radiant face.
    fn summons_a_frenzy_unit(radiant: bool) {
        let s = release(radiant, json!([]));
        let frenzied: Vec<String> = query(&frenzy_units()).iter().map(|def| def.id.clone()).collect();
        let unit = beast(&s);
        assert!(frenzied.contains(&unit.def_id), "{} prints no Frenzy", unit.def_id);
        assert_eq!(unit.radiant, radiant);
        assert_eq!(s.count("attackDeclared"), 0, "no enemy Unit, no attack");
    }

    /// R7779005: it attacks until no enemy Unit is left; the hero is never attacked.
    fn attacks_until_none_is_left(radiant: bool) {
        let s = release(radiant, json!([WISP, WISP, WISP]));
        let hero = s.state().players[P2].hero.health;
        assert!((1..=5).all(|lane| s.unit(P2, lane).is_none()), "every enemy Unit died");
        assert_eq!(s.state().players[P2].hero.health, hero, "the hero is no Unit");
        assert!(s.unit(P1, 1).is_some(), "the beast survived three 1/1s");
    }

    /// R7779005: it stops when it dies.
    fn stops_when_it_dies(radiant: bool) {
        let s = release(radiant, json!([GIANT, GIANT]));
        assert!(s.unit(P1, 1).is_none(), "the beast died");
        assert_eq!(s.count("attackDeclared"), 1, "one attack, then no more");
    }

    mod base {
        use super::*;

        #[test]
        fn r7779005_summons_a_frenzy_unit() {
            summons_a_frenzy_unit(false);
        }

        #[test]
        fn r7779005_attacks_enemy_units_until_none_is_left() {
            attacks_until_none_is_left(false);
        }

        #[test]
        fn r7779005_stops_when_it_dies() {
            stops_when_it_dies(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7779005_summons_a_radiant_frenzy_unit() {
            summons_a_frenzy_unit(true);
        }

        #[test]
        fn r7779005_attacks_enemy_units_until_none_is_left() {
            attacks_until_none_is_left(true);
        }

        #[test]
        fn r7779005_stops_when_it_dies() {
            stops_when_it_dies(true);
        }
    }
}
