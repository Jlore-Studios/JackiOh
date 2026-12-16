//! SPEC §8.16 VG #146 Living Forest (R5865100, R7775000, R7775001, R64).
//! One `summon` of each Treant (`query::treant_ids`, R7775000) for its caster's opponent, in §5 index order,
//! each into R64's leftmost free zone of their unit row; one that finds none is not summoned (R7775001).
//! The Radiant face's Treants arrive with Can't attack, for good.

use jackioh_engine::prelude::*;

use crate::query::treant_ids;

pub const ID: &str = "vainglorious-146";

/// R7775001: one summon of each Treant for `to`, Radiant if `radiant`, each arriving with `keywords`.
pub(crate) fn each_treant(to: PlayerSpec, radiant: bool, keywords: &[Keyword]) -> Vec<Effect> {
    treant_ids()
        .into_iter()
        .map(|def_id| {
            summon(SummonArgs {
                def_id: Some(def_id),
                player: Some(to),
                radiant: radiant.then_some(true),
                keywords: (!keywords.is_empty()).then(|| keywords.to_vec()),
                ..SummonArgs::default()
            })
        })
        .collect()
}

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            cry: Some(hook(|_ctx| each_treant(PlayerSpec::Enemy, false, &[]))),
            ..Script::default()
        },
        radiant: Script {
            cry: Some(hook(|_ctx| each_treant(PlayerSpec::Enemy, false, &[Keyword::CantAttack]))),
            ..Script::default()
        },
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::ID;
    use crate::query::TREANTS;
    use crate::testing::*;

    /// The Treants on `seat`'s unit row, lane by lane.
    pub(crate) fn treants_on(s: &Scenario, seat: PlayerId) -> Vec<CardInstance> {
        (1..=jackioh_engine::config::UNIT_ZONES)
            .filter_map(|lane| s.unit(seat, lane))
            .filter(|card| TREANTS.contains(&card.def_id.as_str()))
            .collect()
    }

    pub(crate) fn cast(id: &str, radiant: bool, field: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": "treants",
            "p1": { "hand": [card_spec(id, radiant), FILLER], "library": crate::filler(3), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(3), "field": field },
        }));
        s.play(id, json!({}));
        s
    }

    fn summons_each_treant_for_the_opponent(radiant: bool) {
        let s = cast(ID, radiant, json!([]));
        let theirs = treants_on(&s, P2);
        assert_eq!(def_ids(&theirs), TREANTS.to_vec(), "one of each, in index order");
        assert!(treants_on(&s, P1).is_empty());
        for treant in &theirs {
            assert!(!treant.radiant);
            assert_eq!(treant.controller, P2);
            let cant = s.attacks_of(treant.id.as_str()).is_empty();
            if radiant {
                assert!(cant, "{} can't attack", treant.def_id);
            }
        }
    }

    #[test]
    fn base_summons_each_treant_for_your_opponent() {
        summons_each_treant_for_the_opponent(false);
    }

    #[test]
    fn radiant_summons_each_treant_for_your_opponent_and_they_cant_attack() {
        summons_each_treant_for_the_opponent(true);
        let mut s = cast(ID, true, json!([]));
        s.end_turn();
        for treant in treants_on(&s, P2) {
            assert!(s.attacks_of(treant.id.as_str()).is_empty(), "{} can't attack on their turn", treant.def_id);
        }
    }

    #[test]
    fn r7775001_a_treant_that_finds_no_free_zone_is_not_summoned() {
        let s = cast(ID, false, json!([VANILLA, VANILLA]));
        assert_eq!(def_ids(&treants_on(&s, P2)), TREANTS[..3].to_vec());
    }
}
