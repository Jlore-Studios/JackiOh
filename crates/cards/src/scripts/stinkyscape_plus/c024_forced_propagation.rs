//! SPEC §8.12 S+ #24 Forced Propagation (R1420, R3535000, R6510000, R767000, R10232007).
//! Target: any card of your hand, or your own Unit or backrow card on the field (R81, R3557001). Since #10232 a
//! fused card is copied too, and the copies are whole ones (`ShuffleIntoArgs.exact`): the chosen card's Buffs,
//! enchantments and cost changes, each Buffed once more by the Radiant face.
//! `script_before_10232`: a fused card (R179) is not copied. Copies are fresh cards of its definition (`shuffle_into`, R57 riders left out), on its
//! face, with its printed numbers (R8973000). The Radiant face marks them by the resolution and Buffs each once, silent in the deck (R440).

use std::sync::Arc;

use jackioh_engine::effects::{shuffle_into, upgrade};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-024";

/// The key one resolution's copies carry (R3557001), so the Radiant sweep Buffs them alone.
const MARK_KEY: &str = "propagation";

const BUFFS: i32 = 1;

fn chosen_card(ctx: &EffectContext<'_>) -> Option<CardInstance> {
    let chosen = match ctx.targets.first() {
        Some(Selection::Instance { instance_id }) => find_instance(&*ctx.state, instance_id)?.clone(),
        _ => return None,
    };
    if jackioh_engine::subsystems::fused_ingredients(&*ctx.state, &chosen.def_id).is_some() {
        return None;
    }
    Some(chosen)
}

/// This resolution's mark: card id, turn and where this run's events begin (R136), so an Echo repeat differs.
fn cast_mark(ctx: &EffectContext<'_>) -> String {
    let id = ctx.self_.as_ref().map_or("", |card| card.id.as_str());
    format!("{id}@{turn}@{from}", turn = ctx.state.turn, from = ctx.events_from)
}

fn propagation(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "ally", "of": ["unit", "backrow", "hand"] }),
        )],
        cry: Some(hook(move |ctx| {
            let Some(Selection::Instance { instance_id }) = ctx.targets.first() else {
                return vec![];
            };
            let Some(chosen) = find_instance(&*ctx.state, instance_id) else {
                return vec![];
            };
            let copies = param(&*ctx, if ctx.embiggened { "copy2" } else { "copy" });
            let mut args = json!({
                "defId": chosen.def_id,
                "count": copies,
                "copyOf": chosen.id,
                "exact": true,
                "copiedStamp": numbers_of(chosen),
            });
            if radiant {
                args["buffs"] = json!(BUFFS);
            }
            vec![shuffle_into(json_as(args))]
        })),
        ..Script::default()
    }
}

fn propagation_before_10232(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "ally", "of": ["unit", "backrow", "hand"] }),
        )],
        cry: Some(hook(move |ctx| {
            let Some(chosen) = chosen_card(ctx) else {
                return vec![];
            };
            let copies = if ctx.embiggened { param(ctx, "copy2") } else { param(ctx, "copy") };
            let mark = cast_mark(ctx);
            let mut args = json!({
                "defId": chosen.def_id,
                "count": copies,
                "radiant": chosen.radiant,
                "copiedStamp": numbers_of(&chosen),
            });
            let mut effects = Vec::new();
            if radiant {
                args["memory"] = json!({ MARK_KEY: mark.clone() });
            }
            effects.push(shuffle_into(json_as(args)));
            if radiant {
                effects.push(for_each_card(ForEachCardArgs {
                    cards: Arc::new(move |now: &mut EffectContext<'_>| {
                        let player = now.controller;
                        zone_cards(now.state, player, OffFieldZone::Library)
                            .into_iter()
                            .filter(|card| card.memory.get(MARK_KEY).and_then(Value::as_str) == Some(mark.as_str()))
                            .map(|card| card.id)
                            .collect()
                    }),
                    each: Arc::new(|instance_id: &str| {
                        upgrade(json_as(json!({ "instanceId": instance_id, "times": BUFFS })))
                    }),
                }));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: propagation(false),
        radiant: propagation(true),
    }
}

/// R767000: before #10232, fresh copies as printed, of a card that is not fused.
pub fn script_before_10232() -> CardScripts {
    CardScripts {
        base: propagation_before_10232(false),
        radiant: propagation_before_10232(true),
    }
}

/// R767000: the mark through v0.6.13c: card id and turn only, so an Echo repeat shared one.
fn cast_mark_v0_6_13c(ctx: &EffectContext<'_>) -> String {
    let id = ctx.self_.as_ref().map_or("", |card| card.id.as_str());
    format!("{id}@{turn}", turn = ctx.state.turn)
}

fn propagation_v0_6_13c(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "ally", "of": ["unit", "backrow", "hand"] }),
        )],
        cry: Some(hook(move |ctx| {
            let Some(chosen) = chosen_card(ctx) else {
                return vec![];
            };
            let copies = if ctx.embiggened { param(ctx, "copy2") } else { param(ctx, "copy") };
            let mark = cast_mark_v0_6_13c(ctx);
            let mut args = json!({ "defId": chosen.def_id, "count": copies, "radiant": chosen.radiant });
            let mut effects = Vec::new();
            if radiant {
                args["memory"] = json!({ MARK_KEY: mark.clone() });
            }
            effects.push(shuffle_into(json_as(args)));
            if radiant {
                effects.push(for_each_card(ForEachCardArgs {
                    cards: Arc::new(move |now: &mut EffectContext<'_>| {
                        let player = now.controller;
                        zone_cards(now.state, player, OffFieldZone::Library)
                            .into_iter()
                            .filter(|card| card.memory.get(MARK_KEY).and_then(Value::as_str) == Some(mark.as_str()))
                            .map(|card| card.id)
                            .collect()
                    }),
                    each: Arc::new(|instance_id: &str| {
                        upgrade(json_as(json!({ "instanceId": instance_id, "times": BUFFS })))
                    }),
                }));
            }
            effects
        })),
        ..Script::default()
    }
}

/// R767000: the scripts through v0.6.13c.
pub fn script_v0_6_13c() -> CardScripts {
    CardScripts {
        base: propagation_v0_6_13c(false),
        radiant: propagation_v0_6_13c(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, MARK_KEY, script_before_10232, script_v0_6_13c};

    const SEED: &str = "r3557001";
    const BODY: &str = "core-019";
    const SPELL: &str = "core-088"; // Twisting Nether: a Spell, never Buffed.
    const PROJECTOR: &str = "stinkyscapeplus-062"; // Overdrive Projector: its Spell Echo aura

    fn pick_embiggened(id: &str) -> Value {
        json!({ "embiggen": true, "targets": [{ "pick": "instance", "instanceId": id }] })
    }

    fn fused_in_hand(s: &mut Scenario, ingredients: &[&str]) -> CardInstance {
        use jackioh_engine::subsystems::{self, FuseArgs};
        let mut events: Vec<GameEvent> = vec![];
        let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
        let made = {
            let state = s.state_mut();
            let parts: Vec<CardInstance> = ingredients
                .iter()
                .map(|def_id| new_instance(&mut *state, def_id, P1, Zone::Gone { player: P1 }))
                .collect();
            let mut sink = EngineSink::new(state, &mut events, &mut rng);
            subsystems::fuse(&mut sink, FuseArgs { ingredients: parts, to_hand: Some(P1), ..FuseArgs::default() })
        };
        s.state_mut().rng_cursor = rng.cursor();
        made.expect("the fused card")
    }

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": SEED,
            "p1": {
                "hand": [card_spec(ID, radiant), SPELL, FILLER],
                "field": [BODY],
                "library": filler(3),
                "mana": 10,
            },
            "p2": idle(),
        }))
    }

    fn copies(s: &Scenario, def_id: &str) -> Vec<CardInstance> {
        s.state().players[P1].library.iter().filter(|card| card.def_id == def_id).cloned().collect()
    }

    /// p1 casts Radiant Forced Propagation with an awake Overdrive Projector behind it: the Spell
    /// resolves twice (Echo +1, R3556001); a scenario-placed Projector carries no slumber.
    fn echo_board() -> Scenario {
        scenario(json!({
            "seed": "r3557001-echo",
            "p1": {
                "hand": [card_spec(ID, true), FILLER],
                "field": [BODY],
                "backrow": [{ "def": PROJECTOR, "faceUp": true }],
                "library": filler(3),
                "mana": 10,
            },
            "p2": idle(),
        }))
    }

    fn before_10232(run: impl FnOnce()) {
        crate::register_all();
        crate::under_kept(ID, script_before_10232(), run);
    }

    /// R10232007: the copies are of the card as it stands: its Buffs, its cost change and what it is
    /// enchanted with, the Radiant face's Buffed once more.
    #[test]
    fn r10232007_the_copies_keep_what_the_card_was_given() {
        for radiant in [false, true] {
            let mut s = board(radiant);
            let body = s.unit_at(P1, 1).id;
            let card = s.card_mut(&body);
            card.cost_mod = 2;
            card.buffs = AttackHealth { attack: 3, health: 4 };
            card.granted_keywords.push(json_as(json!({ "kind": "Pierce" })));
            s.play(ID, pick::targets(pick::id(&body)));
            let made = copies(&s, BODY);
            assert_eq!(made.len(), 8, "radiant {radiant}");
            for copy in &made {
                let AttackHealth { attack, health } = copy.buffs;
                if radiant {
                    // Each copy's own Buff may raise its stats or lower its cost.
                    assert!(attack >= 3 && health >= 4 && copy.cost_mod <= 2, "{copy:?}");
                    let given = (attack, health, copy.cost_mod);
                    assert!(given != (3, 4, 2) || copy.tuning.is_some(), "each is Buffed: {copy:?}");
                } else {
                    assert_eq!((attack, health, copy.cost_mod), (3, 4, 2));
                }
                assert!(has_keyword(&copy.granted_keywords, KeywordKind::Pierce), "radiant {radiant}");
            }
        }
    }

    #[test]
    fn r10232007_a_fused_card_is_copied_whole() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(3), "mana": 10 },
                "p2": idle(),
            }));
            let fused = fused_in_hand(&mut s, &[BODY, SPELL]);
            s.play(ID, pick::targets(pick::id(&fused.id)));
            assert_eq!(copies(&s, &fused.def_id).len(), 8, "radiant {radiant}");
            s.expect_in_zone(&fused.id, "hand");
        }
    }

    #[test]
    fn r3557001_an_echo_repeat_buffs_only_the_copies_it_made() {
        let mut s = echo_board();
        let body = s.unit_at(P1, 1).id;
        s.play(ID, pick::targets(pick::id(&body)));
        while s.state().pending.is_some() {
            s.answer(pick::id(&body));
        }
        let made = copies(&s, BODY);
        assert_eq!(made.len(), 16, "Echo +1: two resolutions of eight copies");
        let mut buffed: Vec<String> = collect_events!(s.events(), GameEvent::Upgraded { instance_id, .. } => instance_id.clone());
        buffed.sort();
        assert_eq!(buffed.len(), 16, "each copy is Buffed once, by the resolution that made it");
        let mut ids: Vec<String> = made.iter().map(|card| card.id.clone()).collect();
        ids.sort();
        assert_eq!(buffed, ids, "each copy exactly once");
    }

    /// R767000: the v0.6.13c script shares one mark across Echo repeats, so the repeat re-Buffs the first ten.
    #[test]
    fn r767000_the_script_kept_for_v0_6_13c_shares_one_mark_across_echo_repeats() {
        crate::under_kept(ID, script_v0_6_13c(), || {
            let mut s = echo_board();
            let body = s.unit_at(P1, 1).id;
            s.play(ID, pick::targets(pick::id(&body)));
            while s.state().pending.is_some() {
                s.answer(pick::id(&body));
            }
            assert_eq!(copies(&s, BODY).len(), 16, "Echo +1: two resolutions of eight copies");
            let buffed = s.events().iter().filter(|event| event.event_type().as_str() == "upgraded").count();
            assert_eq!(buffed, 24, "the old mark is shared, so the repeat re-Buffs the first eight");
        });
    }

    #[test]
    fn r3557001_eight_fresh_copies_of_a_field_card_shuffle_into_the_deck() {
        before_10232(|| {
        crate::register_all();
        let mut s = board(false);
        let body = s.unit_at(P1, 1).id;
        s.card_mut(&body).cost_mod = 2;
        s.play(ID, pick::targets(pick::id(&body)));
        let made = copies(&s, BODY);
        assert_eq!(made.len(), 8);
        assert!(made.iter().all(|card| card.cost_mod == 0 && card.buffs == AttackHealth { attack: 0, health: 0 }));
        assert!(made.iter().all(|card| card.memory.get(MARK_KEY).is_none()));
        s.expect_in_zone(&body, "field");
        });
    }

    #[test]
    fn r3557001_a_card_of_your_hand_is_copied_too() {
        crate::register_all();
        let mut s = board(false);
        let spell = s.card(SPELL).id.clone();
        s.play(ID, pick::targets(pick::id(&spell)));
        assert_eq!(copies(&s, SPELL).len(), 8);
        s.expect_in_zone(&spell, "hand");
    }

    const FIELD_SPELL: &str = "core-073"; // Anti-oneshot Armor: a Field Spell for the backrow

    /// p1 and p2 each hold a Menace on the field and an Anti-oneshot Armor in the backrow.
    fn both_sides_board(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": SEED,
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "field": [BODY],
                "backrow": [{ "def": FIELD_SPELL, "faceUp": true, "lane": 1 }],
                "library": filler(3),
                "mana": 10,
            },
            "p2": {
                "hand": [FILLER],
                "field": [BODY],
                "backrow": [{ "def": FIELD_SPELL, "faceUp": true, "lane": 1 }],
                "library": filler(4),
            },
        }))
    }

    #[test]
    fn r3557001_an_enemy_unit_or_backrow_card_is_no_target() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = both_sides_board(radiant);
            let own = [s.unit_at(P1, 1).id, s.backrow(P1, 1).expect("p1's Field Spell").id];
            let enemy = [s.unit_at(P2, 1).id, s.backrow(P2, 1).expect("p2's Field Spell").id];
            let offered = pick::instance_ids(&s.play_targets(ID));
            for id in &own {
                assert!(offered.contains(id), "radiant {radiant}: p1's {id} is offered");
            }
            for id in &enemy {
                assert!(!offered.contains(id), "radiant {radiant}: p2's {id} is no target");
                s.expect_refused(|s| s.play(ID, pick::targets(pick::id(id))));
            }
            assert_eq!(s.pile(P1, "library").len(), 3, "radiant {radiant}: nothing was copied");
            assert_eq!(s.pile(P2, "library").len(), 4, "radiant {radiant}");
        }
    }

    #[test]
    fn r3557001_an_own_backrow_card_is_copied_into_its_controllers_deck() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = both_sides_board(radiant);
            let field_spell = s.backrow(P1, 1).expect("p1's Field Spell").id;
            s.play(ID, pick::targets(pick::id(&field_spell)));
            assert_eq!(copies(&s, FIELD_SPELL).len(), 8, "radiant {radiant}: eight copies of the Field Spell");
            assert_eq!(copies(&s, BODY).len(), 0, "radiant {radiant}");
            assert!(
                s.pile(P2, "library").iter().all(|card| card.def_id != FIELD_SPELL),
                "radiant {radiant}: none reach p2's deck"
            );
            s.expect_in_zone(&field_spell, "field");
        }
    }

    #[test]
    fn r3557001_embiggened_it_shuffles_twenty() {
        crate::register_all();
        let mut s = board(false);
        let body = s.unit_at(P1, 1).id;
        s.play(ID, pick_embiggened(&body));
        assert_eq!(copies(&s, BODY).len(), 20);
    }

    #[test]
    fn r3557001_the_radiant_face_buffs_each_copy_once_and_no_other_card() {
        crate::register_all();
        let mut s = board(true);
        let body = s.unit_at(P1, 1).id;
        s.play(ID, pick::targets(pick::id(&body)));
        let made = copies(&s, BODY);
        assert_eq!(made.len(), 8);
        let buffed = s.events().iter().filter(|event| event.event_type().as_str() == "upgraded").count();
        assert_eq!(buffed, 8, "one Buff for each copy");
        assert_eq!(s.state().players[P1].library.iter().filter(|card| card.def_id == FILLER).count(), 3);
        let original = s.card(&body);
        assert_eq!(original.buffs, AttackHealth { attack: 0, health: 0 }, "the chosen card is not Buffed");
    }

    #[test]
    fn r3557001_a_second_radiant_cast_buffs_its_own_copies_and_none_the_first_made() {
        let mut s = scenario(json!({
            "seed": SEED,
            "p1": {
                "hand": [card_spec(ID, true), card_spec(ID, true), FILLER],
                "field": [BODY],
                "library": filler(3),
                "mana": 10,
            },
            "p2": idle(),
        }));
        let body = s.unit_at(P1, 1).id;
        s.play(ID, pick::targets(pick::id(&body)));
        s.play(ID, pick::targets(pick::id(&body)));
        assert_eq!(copies(&s, BODY).len(), 16);
        let buffed = s.last_events().iter().filter(|event| event.event_type().as_str() == "upgraded").count();
        assert_eq!(buffed, 8, "the second cast Buffs its eight copies alone");
    }

    #[test]
    fn r3557001_r767000_before_10232_a_fused_card_is_copied_into_nothing() {
        before_10232(|| {
        let mut s = scenario(json!({
            "seed": SEED,
            "p1": { "hand": [ID, FILLER], "library": filler(3), "mana": 10 },
            "p2": idle(),
        }));
        let fused = fused_in_hand(&mut s, &[BODY, SPELL]);
        let before = s.state().players[P1].library.len();
        s.play(ID, pick::targets(pick::id(&fused.id)));
        assert_eq!(s.state().players[P1].library.len(), before, "nothing was copied");
        s.expect_in_zone(&fused.id, "hand");
        });
    }

    #[test]
    fn r8973000_the_copies_keep_the_numbers_of_the_card_chosen() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": { "hand": [card_spec(ID, radiant), crate::JOLT, FILLER], "library": filler(3), "mana": 10 },
                "p2": idle(),
            }));
            let jolt = crate::numbered_jolt(&mut s, crate::JOLT);
            s.play(ID, pick::targets(pick::id(&jolt)));
            let made = copies(&s, crate::JOLT);
            assert!(!made.is_empty());
            for copy in &made {
                crate::expect_numbers(copy, Some(4));
            }
        }
    }
}
