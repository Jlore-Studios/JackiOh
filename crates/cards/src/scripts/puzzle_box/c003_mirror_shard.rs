//! SPEC §8.17 PB #3 Mirror Shard (R8363000, R8363001).
//! The copy (`summonCopy`, R57) lands in the caster's zone of the target's lane, so only a Unit whose lane is
//! open on the caster's side may be named.

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-003";

const OPPOSITE_OPEN: &str = "oppositeOpen";

/// R8363001: `player`'s Unit zone across from `unit`, when it can take a Unit.
fn opposite(state: &GameState, player: PlayerId, unit: &CardInstance) -> Option<ZoneSlot> {
    let slot = ZoneSlot { player, row: Row::Units, lane: slot_of(state, unit)?.lane };
    takes_move(state, slot).then_some(slot)
}

fn mirror(rush: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit"], "check": OPPOSITE_OPEN }),
        )],
        target_checks: IndexMap::from([(
            OPPOSITE_OPEN,
            target_check(|args| {
                args.candidate.is_some_and(|unit| opposite(args.state, args.player, unit).is_some())
            }),
        )]),
        cry: Some(hook(move |ctx| {
            let slot = instance_of(ctx, &TargetSpec::Chosen { index: None })
                .and_then(|unit| opposite(&*ctx.state, ctx.controller, &unit));
            let Some(slot) = slot else {
                return vec![];
            };
            let mut effects =
                vec![summon_copy(json_as(json!({ "of": { "of": "chosen" }, "lane": slot.lane })))];
            if rush {
                effects.push(for_each_card(ForEachCardArgs {
                    // Read once the copy stands; the zone was empty, so whatever is in it is the copy.
                    cards: Arc::new(move |ctx| {
                        card_at(&*ctx.state, slot).map(|copy| copy.id.clone()).into_iter().collect()
                    }),
                    each: Arc::new(|id: &str| {
                        grant_keyword(json_as(json!({
                            "target": { "of": "instance", "instanceId": id },
                            "keyword": { "kind": "Rush" },
                        })))
                    }),
                }));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: mirror(false), radiant: mirror(true) }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const THREE: &str = "stand-in (1) 3/5";

    /// The enemy's Units in lanes 2 and 4; the caster's own Unit in lane 4.
    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "field": [{ "def": VANILLA, "lane": 4 }],
                "library": crate::filler(2),
            },
            "p2": {
                "field": [{ "def": THREE, "lane": 2 }, { "def": VANILLA, "lane": 4 }],
                "library": crate::filler(2),
            },
        }))
    }

    fn cast(radiant: bool) -> Scenario {
        let mut s = board(radiant);
        let seen = s.unit_at(P2, 2);
        s.card_mut(&seen).buffs = AttackHealth { attack: 1, health: 1 };
        s.play(ID, pick::targets(pick::instance(&seen)));
        s
    }

    #[test]
    fn r8363001_base_copies_an_enemy_unit_into_the_zone_across_from_it() {
        let mut s = cast(false);
        let copy = s.unit_at(P1, 2);
        assert_eq!(copy.def_id, s.unit_at(P2, 2).def_id);
        s.expect_stats(&copy, json!({ "attack": 4, "health": 6 }));
        assert!(s.attacks_of(&copy).is_empty(), "summoned this turn");
    }

    #[test]
    fn r8363001_a_unit_across_from_a_filled_zone_is_no_legal_pick() {
        let s = board(false);
        let offered = pick::instance_ids(&s.play_targets(ID));
        assert_eq!(offered, vec![s.unit_at(P2, 2).id]);
    }

    #[test]
    fn radiant_gives_the_copy_rush() {
        let s = cast(true);
        let copy = s.unit_at(P1, 2);
        assert!(has_keyword(&s.stats(&copy).keywords, KeywordKind::Rush));
        assert!(!s.attacks_of(&copy).is_empty());
        assert!(!has_keyword(&s.stats(s.unit_at(P1, 4)).keywords, KeywordKind::Rush));
    }
}
