//! SPEC §8.16 VG #169 Meta Plays (R5865100, R7779000, R7779006, R7770007, R1869001; §6.3, R64, R129).
//! One random Unit of Roll Lock: Mid's six, then one of Support's, each into R64's leftmost open zone. The
//! pair is linked (`link_deaths`) before their Cries run, Mid's first, their controller's choices at random
//! (R1869001), so a Cry that kills one takes the other too. One that did not land links nothing.

use jackioh_engine::prelude::*;

use crate::query::{RollLock, roll_lock, roll_lock_units};

pub const ID: &str = "vainglorious-169";

const MID: &str = "vainglorious-165"; // Roll Lock: Mid
const SUPPORT: &str = "vainglorious-166"; // Roll Lock: Support

/// R7779006: the first Unit this cast summoned of `lock`'s six.
fn summoned_of(ctx: &mut EffectContext<'_>, lock: &RollLock) -> Option<String> {
    summoned_so_far(ctx).into_iter().find(|id| {
        find_instance(ctx.state, id)
            .is_some_and(|card| card.controller == ctx.controller && lock.units.contains(&card.def_id.as_str()))
    })
}

fn instance(id: &str) -> TargetSpec {
    json_as(json!({ "of": "instance", "instanceId": id }))
}

/// R7779006: link the pair, then trigger each one's Cry, Mid's first.
fn link_and_cry() -> Effect {
    jackioh_engine::lazy_part("metaPlays", |ctx, memo| {
        let ids: Vec<String> = match memo {
            Some(Value::Array(items)) => items.iter().filter_map(|id| id.as_str().map(str::to_string)).collect(),
            _ => [MID, SUPPORT]
                .into_iter()
                .filter_map(|lock| summoned_of(ctx, roll_lock(lock)))
                .collect(),
        };
        let mut effects = Vec::new();
        if let [mid, support] = ids.as_slice() {
            effects.push(link_deaths(LinkDeathsArgs {
                a: LinkedCard::Target(instance(mid)),
                b: LinkedCard::Target(instance(support)),
            }));
        }
        effects.extend(
            ids.iter()
                .map(|id| trigger_cry(json_as(json!({ "instanceId": id, "random": true })))),
        );
        EffectPart {
            effects,
            memo: Some(json!(ids)),
        }
    })
}

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            let mut effects: Vec<Effect> = [MID, SUPPORT]
                .into_iter()
                .map(|lock| {
                    summon_random(SummonRandomArgs {
                        query: Some(roll_lock_units(roll_lock(lock))),
                        radiant: Some(radiant),
                        ..SummonRandomArgs::default()
                    })
                })
                .collect();
            effects.push(link_and_cry());
            effects
        })),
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
    use jackioh_engine::effects::{has_triggerable_cry, linked_partner};
    use jackioh_engine::wire::HookKind;

    use super::{ID, MID, SUPPORT};
    use crate::query::roll_lock;
    use crate::testing::*;

    fn cast(radiant: bool, field: Value) -> Scenario {
        cast_seeded(radiant, field, "meta-plays")
    }

    fn cast_seeded(radiant: bool, field: Value, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": field, "library": filler(4), "mana": 10 },
            "p2": { "hand": [HIT_JOB, FILLER], "library": filler(4), "mana": 10 },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.play(ID, json!({}));
        s
    }

    fn indestructible(s: &Scenario, unit: &CardInstance) -> bool {
        s.stats(unit).keywords.contains(&Keyword::Indestructible)
    }

    /// A cast whose pair stands and whose Support Unit is Indestructible or not, as `wanted`.
    fn cast_where(radiant: bool, wanted: bool) -> Scenario {
        let seed = seed_where("meta-plays", |seed| {
            let s = cast_seeded(radiant, json!([]), seed);
            let (mid, support) = (find_of(&s, MID), find_of(&s, SUPPORT));
            match (mid, support) {
                (Some(mid), Some(support)) => {
                    !indestructible(&s, &mid) && indestructible(&s, &support) == wanted
                }
                _ => false,
            }
        });
        cast_seeded(radiant, json!([]), &seed)
    }

    fn find_of(s: &Scenario, lock: &str) -> Option<CardInstance> {
        (1..=5)
            .filter_map(|lane| s.unit(P1, lane))
            .find(|unit| roll_lock(lock).units.contains(&unit.def_id.as_str()))
    }

    /// The Mid and Support Units it summoned, by their Roll Locks.
    fn pair(s: &Scenario) -> (CardInstance, CardInstance) {
        let find = |lock: &str| find_of(s, lock).unwrap_or_else(|| panic!("no {lock} Unit summoned"));
        (find(MID), find(SUPPORT))
    }

    /// R7779006: one of Mid's six and one of Support's, Radiant on the Radiant face, linked.
    fn summons_a_linked_pair(radiant: bool) {
        let s = cast(radiant, json!([]));
        let (mid, support) = pair(&s);
        assert_eq!((mid.radiant, support.radiant), (radiant, radiant));
        assert_eq!(linked_partner(s.state(), &mid).map(|card| card.id.clone()), Some(support.id.clone()));
        assert_eq!(linked_partner(s.state(), &support).map(|card| card.id.clone()), Some(mid.id));
    }

    /// R7779006, R1869001: each one's Cry runs, its choices at random.
    fn triggers_their_cries(radiant: bool) {
        let s = cast(radiant, json!([]));
        let (mid, support) = pair(&s);
        let cried: Vec<String> = s
            .events_of("hookResolving")
            .into_iter()
            .filter_map(|event| match event {
                GameEvent::HookResolving { source_id, hook: HookKind::Cry, .. } => Some(source_id),
                _ => None,
            })
            .collect();
        for unit in [&mid, &support] {
            let has_cry = has_triggerable_cry(s.state(), unit);
            assert_eq!(cried.contains(&unit.id), has_cry, "{} cried: {has_cry}", unit.def_id);
        }
        assert!(s.state().pending.is_none(), "every choice of p1's was drawn at random");
    }

    /// R7770007: when one dies, the other is destroyed.
    fn when_one_dies_the_other_dies(radiant: bool) {
        let mut s = cast_where(radiant, false);
        let (mid, support) = pair(&s);
        s.end_turn();
        s.play(HIT_JOB, json!({ "targets": pick::instance(&mid) }));
        s.expect_in_zone(mid.id.as_str(), "graveyard");
        s.expect_in_zone(support.id.as_str(), "graveyard");
    }

    /// R7770007: an Indestructible partner (Ardan in its Gauntlet) survives the link.
    fn an_indestructible_partner_stays(radiant: bool) {
        let mut s = cast_where(radiant, true);
        let (mid, support) = pair(&s);
        s.end_turn();
        s.play(HIT_JOB, json!({ "targets": pick::instance(&mid) }));
        s.expect_in_zone(mid.id.as_str(), "graveyard");
        s.expect_in_zone(support.id.as_str(), "field");
    }

    /// R7779006, R129: with one zone open only Mid's lands, linked to nothing.
    fn one_open_zone_links_nothing(radiant: bool) {
        let s = cast(radiant, json!([VANILLA, VANILLA, VANILLA, VANILLA]));
        let mid = s.unit_at(P1, 5);
        assert!(roll_lock(MID).units.contains(&mid.def_id.as_str()));
        assert!(linked_partner(s.state(), &mid).is_none());
    }

    mod base {
        use super::*;

        #[test]
        fn r7779006_summons_a_linked_mid_and_support_pair() {
            summons_a_linked_pair(false);
        }

        #[test]
        fn r7779006_triggers_their_cries_at_random() {
            triggers_their_cries(false);
        }

        #[test]
        fn r7779006_when_one_dies_the_other_dies() {
            when_one_dies_the_other_dies(false);
        }

        #[test]
        fn r7779006_an_indestructible_partner_stays() {
            an_indestructible_partner_stays(false);
        }

        #[test]
        fn r7779006_one_open_zone_links_nothing() {
            one_open_zone_links_nothing(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7779006_summons_a_linked_radiant_pair() {
            summons_a_linked_pair(true);
        }

        #[test]
        fn r7779006_triggers_their_cries_at_random() {
            triggers_their_cries(true);
        }

        #[test]
        fn r7779006_when_one_dies_the_other_dies() {
            when_one_dies_the_other_dies(true);
        }

        #[test]
        fn r7779006_an_indestructible_partner_stays() {
            an_indestructible_partner_stays(true);
        }

        #[test]
        fn r7779006_one_open_zone_links_nothing() {
            one_open_zone_links_nothing(true);
        }
    }
}
