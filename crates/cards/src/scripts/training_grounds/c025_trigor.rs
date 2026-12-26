//! SPEC §8.11 TG #25 Trigor (R1420, R2194000, R2197002, R2197004; §6.3, §10.4, §10.5, R57, R64, R78, R101,
//! R391, R767000, R1181, R1828003, R2198000, R2198001, R2206000, R2476000, R3538002, R9157000,
//! R9234000).
//! Tribute 3 play cost (C #61). Death (§10.4 layer 1) summons a fresh Trigor in the leftmost zone, only if no
//! other Trigor has died this turn: the engine counts them by `death_name`, which also ends a chain.
//! From #8341 its Cry gave it Rush (`grant_keyword`), so one its Death summoned had none; since #8566 Rush and
//! Can't Defend are catalog keywords, so every Trigor has them and the Cry is gone. R767000 keeps the older
//! faces (`script_before_first_death`, `script_before_balance_vi`, `script_before_balance_vg_ii`): their
//! chain mark (S #24), not the count, ends their loops.

use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-025";

const TRIBUTE_COST: i32 = 3;

/// R2206000, R767000: in the kept faces, the memory key the Death's summon sets on the Trigor it makes,
/// holding the turn.
const CHAIN_MARK: &str = "trigorChain";

fn next_stats(state: &GameState, this: &CardInstance, grow: i32) -> AttackHealth {
    let base = base_stats_of(state, this);
    AttackHealth { attack: base.attack + grow, health: base.health + grow }
}

fn chained(state: &GameState, this: &CardInstance) -> bool {
    this.memory.get(CHAIN_MARK).and_then(Value::as_i64) == Some(i64::from(state.turn))
}

/// R2476000, R9234000: after the words that name the summon, the base stats its Death would summon one with
/// ("6/6"), its own base stats down the lineage plus `grow`. Its value is that Health. Base stats are public.
/// A kept face (`marked`) prints its dash and 0 while its chain mark holds this turn, as it summons nothing
/// then.
fn preview(marked: bool) -> PreviewHook {
    condition_hook(move |ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        let label = if marked { "Summon a Trigor" } else { "summon one" }.to_string();
        if marked && chained(ctx.state, ctx.self_) {
            return vec![PreviewValue {
                label,
                value: 0,
                display: Some(NOTHING_REMEMBERED.to_string()),
                ids: None,
            }];
        }
        let next = next_stats(ctx.state, ctx.self_, param(&ctx, "grow"));
        vec![PreviewValue {
            label,
            value: next.health,
            display: Some(format!("{}/{}", next.attack, next.health)),
            ids: None,
        }]
    })
}

/// R9234000: the turn's first Trigor death ends a chain; in a kept face (`marked`), its chain mark does.
fn trigor(rushes: bool, marked: bool) -> Script {
    Script {
        cry: rushes.then(|| {
            hook(|_ctx| {
                vec![grant_keyword(json_as(
                    json!({ "target": { "of": "self" }, "keyword": { "kind": "Rush" } }),
                ))]
            })
        }),
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTE_COST),
            death_name: (!marked).then(|| ID.to_string()),
            ..StaticFlags::default()
        }),
        death: Some(hook(move |ctx| {
            let Some(this) = ctx.self_.clone() else {
                return vec![];
            };
            // R9234000: only the first Trigor to die this turn summons one. R2197004: a kept face's chain body
            // summons nothing when it dies the turn it was summoned.
            let stops = if marked {
                chained(ctx.state, &this)
            } else {
                !first_of_name_to_die(ctx.state, ID, &this.id)
            };
            if stops {
                return vec![];
            }
            // R2197002: cumulative, so each body is larger than the last.
            let next = next_stats(ctx.state, &this, param(&*ctx, "grow"));
            let turn = ctx.state.turn;
            let mut body = json!({
                "defId": ID,
                "player": "self",
                "radiant": false,
                "statsOverride": { "attack": next.attack, "health": next.health },
            });
            if marked {
                body["memory"] = json!({ CHAIN_MARK: turn });
            }
            vec![summon(json_as(body))]
        })),
        preview: Some(preview(marked)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: trigor(false, false),
        radiant: trigor(false, false),
    }
}

/// R767000: before #9234 a chain mark, not the turn's first death, ended the chain; `KEPT_SCRIPTS`.
pub fn script_before_first_death() -> CardScripts {
    CardScripts {
        base: trigor(false, true),
        radiant: trigor(false, true),
    }
}

/// R767000: from #8341 through #8566 its Cry gave it Rush; `KEPT_SCRIPTS`.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: trigor(true, true),
        radiant: trigor(true, true),
    }
}

pub fn script_before_balance_vi() -> CardScripts {
    script_before_first_death()
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_balance_vg_ii, script_before_balance_vi, script_before_first_death};
    use crate::testing::*;

    const VANILLA: &str = "core-008";
    const SUPPRESSIVE: &str = "core-046"; // Suppressive Aura: Aura: shrinks all Units; Radiant: shrinks enemy Units
    /// TG #34 Dino-size.
    const DINO: &str = "traininggrounds-034";
    /// S #24 Warp Disruptor II.
    const DISRUPTOR_II: &str = "stinkyscape-024";

    fn game(field: Value, hand: Value) -> Scenario {
        crate::scenario(json!({
            "seed": "trigor",
            "p1": { "field": field, "hand": hand, "library": crate::filler(4), "mana": 30 },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }))
    }

    fn hit(s: &mut Scenario, id: &str) {
        s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": id }] }));
    }

    fn trigors(s: &Scenario) -> Vec<(i32, i32, i32, bool)> {
        (1..=5)
            .filter_map(|lane| s.unit(P1, lane).filter(|unit| unit.def_id == ID).map(|unit| (lane, unit)))
            .map(|(lane, unit)| {
                let view = s.stats(&unit);
                (lane, view.attack, view.max_health, unit.radiant)
            })
            .collect()
    }

    fn summoned_in_last(s: &Scenario) -> Vec<(PlayerId, i32)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned { player, def_id, lane, .. } if def_id == ID => Some((*player, *lane)),
                _ => None,
            })
            .collect()
    }

    fn trigor_id(s: &Scenario) -> String {
        (1..=5)
            .filter_map(|lane| s.unit(P1, lane))
            .find(|unit| unit.def_id == ID)
            .map(|unit| unit.id)
            .unwrap_or_else(|| panic!("no Trigor on p1's side"))
    }

    /// R2476000, R9234000: the stats its Death would summon show to both seats (6/6 on a 3/3), the next
    /// ones ({9/9} on a 6/6) on the turn it is summoned and later, after the words that name the summon.
    #[test]
    fn r2476000_r9234000_it_previews_the_stats_of_the_next_trigor_the_turn_it_is_summoned_too() {
        let mut s = game(json!([VANILLA, VANILLA, { "def": ID, "lane": 3 }]), json!([HIT_JOB, FILLER]));
        let first = trigor_id(&s);
        let shown = |value: i32, display: &str| {
            vec![("summon one".to_string(), value, Some(display.to_string()))]
        };
        for seat in [P1, P2] {
            assert_eq!(crate::preview_seen(&s, seat, &first), shown(6, "6/6"));
        }
        hit(&mut s, &first);
        let second = trigor_id(&s);
        assert_ne!(second, first);
        for seat in [P1, P2] {
            assert_eq!(crate::preview_seen(&s, seat, &second), shown(9, "9/9"));
        }
        crate::next_turn_of(&mut s, P1);
        for seat in [P1, P2] {
            assert_eq!(crate::preview_seen(&s, seat, &second), shown(9, "9/9"));
        }
        for radiant in [false, true] {
            let def = crate::card_def(ID);
            let face = if radiant { FaceKind::Radiant } else { FaceKind::Base };
            assert!(fill_params(&def, face, None).contains("summon one"), "radiant {radiant}");
        }
    }

    /// R767000: the older faces keep the chain mark and the dash: a second played Trigor still summons.
    #[test]
    fn r767000_r9234000_kept_before_it_the_chain_mark_ends_the_chain_and_the_preview_dashes() {
        crate::under_kept(ID, script_before_first_death(), || {
            let mut s = game(json!([ID, ID]), json!([HIT_JOB, HIT_JOB, FILLER]));
            let first = trigor_id(&s);
            hit(&mut s, &first);
            assert_eq!(summoned_in_last(&s).len(), 1);
            let chain = s.unit_at(P1, 1).id;
            assert_eq!(
                crate::preview_seen(&s, P1, &chain),
                vec![("Summon a Trigor".to_string(), 0, Some("—".to_string()))]
            );
            let second = s.unit_at(P1, 2).id;
            hit(&mut s, &second);
            assert_eq!(summoned_in_last(&s).len(), 1, "no count of the turn's deaths");
            assert!(s.state().named_deaths.is_none(), "so an older game hashes as before");
        });
    }

    /// R9234000: the Death summons only if no other Trigor has died earlier this turn.
    mod r9234000_only_the_first_trigor_to_die_in_a_turn_summons {
        use super::*;

        /// p1 holds Trigors in lanes 1 and 2, p2 one in lane 1.
        fn board() -> Scenario {
            crate::scenario(json!({
                "seed": "trigor-first",
                "p1": {
                    "field": [ID, ID],
                    "hand": [HIT_JOB, HIT_JOB, HIT_JOB, FILLER],
                    "library": crate::filler(4),
                    "mana": 30,
                },
                "p2": { "field": [ID], "hand": [FILLER], "library": crate::filler(4) },
            }))
        }

        #[test]
        fn r9234000_the_one_its_death_summoned_dying_that_turn_summons_none() {
            let mut s = board();
            let first = trigor_id(&s);
            hit(&mut s, &first);
            assert_eq!(summoned_in_last(&s), vec![(P1, 1)]);
            let made = s.unit_at(P1, 1).id;
            hit(&mut s, &made);
            assert!(summoned_in_last(&s).is_empty());
        }

        #[test]
        fn r9234000_a_second_played_one_dying_that_turn_summons_none() {
            let mut s = board();
            let (first, second) = (s.unit_at(P1, 1).id, s.unit_at(P1, 2).id);
            hit(&mut s, &first);
            hit(&mut s, &second);
            assert!(summoned_in_last(&s).is_empty());
        }

        #[test]
        fn r9234000_one_on_the_other_side_dying_that_turn_summons_none() {
            let mut s = board();
            let (first, theirs) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
            hit(&mut s, &first);
            hit(&mut s, &theirs);
            assert!(summoned_in_last(&s).is_empty());
        }

        #[test]
        fn r9234000_on_a_later_turn_the_first_to_die_summons_again() {
            let mut s = board();
            let (first, second) = (s.unit_at(P1, 1).id, s.unit_at(P1, 2).id);
            hit(&mut s, &first);
            crate::next_turn_of(&mut s, P1);
            hit(&mut s, &second);
            assert_eq!(summoned_in_last(&s).len(), 1);
        }

        #[test]
        fn r9234000_two_dying_together_leave_exactly_one_new_trigor() {
            let mut s = board();
            let (mine, theirs) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
            s.attack(mine.as_str(), theirs.as_str());
            s.expect_in_zone(mine.as_str(), "graveyard");
            s.expect_in_zone(theirs.as_str(), "graveyard");
            assert_eq!(summoned_in_last(&s), vec![(P1, 1)], "the active side's Death resolves first");
        }

        #[test]
        fn r9234000_a_vanilla_one_counts_and_dying_with_another_leaves_that_one_to_summon() {
            let mut s = board();
            let (first, second) = (s.unit_at(P1, 1).id, s.unit_at(P1, 2).id);
            s.card_mut(first.as_str()).vanilla = true;
            hit(&mut s, &first);
            assert!(summoned_in_last(&s).is_empty(), "no Death to resolve");
            hit(&mut s, &second);
            assert!(summoned_in_last(&s).is_empty(), "another Trigor died first");

            let mut s = board();
            let (mine, theirs) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
            s.card_mut(mine.as_str()).vanilla = true;
            s.attack(mine.as_str(), theirs.as_str());
            assert_eq!(summoned_in_last(&s), vec![(P2, 1)], "the first whose Death resolves");
        }

        /// Fuses the card in p1's lane `part` into the one in lane `kept`; the kept card's instance id.
        fn fuse_into(s: &mut Scenario, kept: i32, part: i32) -> String {
            let (target, part) = (s.unit_at(P1, kept), s.unit_at(P1, part));
            let mut events: Vec<GameEvent> = Vec::new();
            let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
            let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
            let args = json_as(json!({ "ingredients": [part], "target": target }));
            subsystems::fuse(&mut sink, args).expect("the fused card").id
        }

        /// R3538002: a past version runs its own older text, and is a Trigor all the same.
        #[test]
        fn r9234000_r3538002_a_past_version_dying_counts_as_a_trigor() {
            let past = jackioh_engine::catalog::past_ids_of(ID);
            assert!(!past.is_empty());
            for past in past {
                let mut s = board();
                let (first, second) = (s.unit_at(P1, 1).id, s.unit_at(P1, 2).id);
                s.card_mut(first.as_str()).def_id = past.clone();
                hit(&mut s, &first);
                assert_eq!(summoned_in_last(&s).len(), 1, "{past}: its own text asks nothing");
                hit(&mut s, &second);
                assert!(summoned_in_last(&s).is_empty(), "{past}");
            }
        }

        /// R9157000: a card something is fused into stays itself.
        #[test]
        fn r9234000_r9157000_a_trigor_with_a_card_fused_into_it_counts() {
            let mut s = game(json!([ID, VANILLA, ID]), json!([HIT_JOB, HIT_JOB, FILLER]));
            let fused = fuse_into(&mut s, 1, 2);
            hit(&mut s, &fused);
            assert_eq!(summoned_in_last(&s).len(), 1);
            let other = s.unit_at(P1, 3).id;
            hit(&mut s, &other);
            assert!(summoned_in_last(&s).is_empty());
        }

        #[test]
        fn r9234000_r9157000_a_card_trigor_is_fused_into_is_none_and_summons_only_before_one_dies() {
            for trigor_first in [false, true] {
                let mut s = game(json!([VANILLA, ID, ID]), json!([HIT_JOB, HIT_JOB, FILLER]));
                let fused = fuse_into(&mut s, 1, 2);
                let real = s.unit_at(P1, 3).id;
                let (first, second) = if trigor_first { (&real, &fused) } else { (&fused, &real) };
                hit(&mut s, first);
                assert_eq!(summoned_in_last(&s).len(), 1, "trigor first: {trigor_first}");
                hit(&mut s, second);
                assert_eq!(summoned_in_last(&s).len(), usize::from(!trigor_first), "trigor first: {trigor_first}");
            }
        }

        #[test]
        fn r9234000_a_reborn_one_that_dies_again_summons_again_unless_another_has_died() {
            for other_dies_between in [false, true] {
                let mut s = game(json!([ID]), json!([HIT_JOB, HIT_JOB, HIT_JOB, FILLER]));
                let first = trigor_id(&s);
                s.card_mut(first.as_str()).granted_keywords = vec![Keyword::Reborn];
                hit(&mut s, &first);
                assert_eq!(summoned_in_last(&s), vec![(P1, 2), (P1, 1)], "the new one, then its return");
                assert_eq!(s.unit_at(P1, 1).id, first);
                if other_dies_between {
                    let made = s.unit_at(P1, 2).id;
                    hit(&mut s, &made);
                }
                hit(&mut s, &first);
                assert_eq!(summoned_in_last(&s).is_empty(), other_dies_between);
            }
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r101_it_cant_be_played_without_3_units_to_tribute() {
            let mut s = game(json!([VANILLA, VANILLA]), json!([ID, FILLER]));
            let trigor = s.card(ID).clone();
            let two: Vec<String> = (1..=2).map(|lane| s.unit_at(P1, lane).id).collect();
            s.expect_refused_with(|s| s.play(&trigor, json!({ "tributes": two })), "Tribute");
            s.expect_in_zone(ID, "hand");
        }

        #[test]
        fn s6_3_with_3_units_tributed_it_enters_3_3() {
            let mut s = game(json!([VANILLA, VANILLA, VANILLA]), json!([ID, FILLER]));
            let three: Vec<String> = (1..=3).map(|lane| s.unit_at(P1, lane).id).collect();
            s.play(ID, json!({ "tributes": three, "zone": 1 }));
            assert_eq!(s.state().players[P1].graveyard.len(), 3, "the three Tributes");
            assert_eq!(trigors(&s), vec![(1, 3, 3, false)]);
        }

        #[test]
        fn it_has_rush_and_cant_defend_on_both_faces() {
            for radiant in [false, true] {
                let mut s = game(json!([VANILLA, VANILLA, VANILLA]), json!([card_spec(ID, radiant), FILLER]));
                let three: Vec<String> = (1..=3).map(|lane| s.unit_at(P1, lane).id).collect();
                s.play(ID, json!({ "tributes": three, "zone": 1 }));
                let trigor = s.unit_at(P1, 1);
                let keywords = keywords_of(s.state(), &trigor);
                assert!(keywords.contains(&Keyword::Rush), "radiant {radiant}");
                assert!(keywords.contains(&Keyword::CantDefend), "radiant {radiant}");
                assert!(trigor.granted_keywords.is_empty(), "no Cry grants it anything");
            }
        }

        #[test]
        fn the_one_its_death_summons_has_rush_too() {
            let mut s = game(json!([ID]), json!([HIT_JOB, FILLER]));
            let first = trigor_id(&s);
            hit(&mut s, &first);
            let next = s.unit_at(P1, 1);
            assert!(keywords_of(s.state(), &next).contains(&Keyword::Rush));
        }

        #[test]
        fn r767000_kept_before_balance_vg_ii_its_cry_grants_rush() {
            crate::under_kept(ID, script_before_balance_vg_ii(), || {
                let mut s = game(json!([VANILLA, VANILLA, VANILLA]), json!([ID, FILLER]));
                let three: Vec<String> = (1..=3).map(|lane| s.unit_at(P1, lane).id).collect();
                s.play(ID, json!({ "tributes": three, "zone": 1 }));
                let trigor = s.unit_at(P1, 1);
                assert!(trigor.granted_keywords.contains(&Keyword::Rush));
            });
        }

        #[test]
        fn r767000_kept_before_balance_vi_its_cry_grants_nothing() {
            crate::under_kept(ID, script_before_balance_vi(), || {
                let mut s = game(json!([VANILLA, VANILLA, VANILLA]), json!([ID, FILLER]));
                let three: Vec<String> = (1..=3).map(|lane| s.unit_at(P1, lane).id).collect();
                s.play(ID, json!({ "tributes": three, "zone": 1 }));
                let trigor = s.unit_at(P1, 1);
                assert!(trigor.granted_keywords.is_empty());
            });
        }

        #[test]
        fn r2197002_destroyed_at_3_3_a_base_6_6_arrives_in_the_leftmost_open_zone_then_on_a_later_turn_a_9_9() {
            let mut s = game(json!([{ "def": ID, "lane": 3 }]), json!([HIT_JOB, HIT_JOB, FILLER]));
            let first = trigor_id(&s);
            hit(&mut s, &first);
            s.expect_in_zone(first.as_str(), "graveyard");
            assert_eq!(trigors(&s), vec![(1, 6, 6, false)]);
            crate::next_turn_of(&mut s, P1);
            let second = trigor_id(&s);
            hit(&mut s, &second);
            assert_eq!(trigors(&s), vec![(1, 9, 9, false)]);
        }

        #[test]
        fn r2197002_r57_buffs_and_granted_keywords_on_the_dying_one_are_not_carried() {
            let mut s = game(json!([ID]), json!([HIT_JOB, FILLER]));
            let first = trigor_id(&s);
            s.card_mut(first.as_str()).buffs = AttackHealth { attack: 5, health: 5 };
            s.card_mut(first.as_str()).granted_keywords = vec![Keyword::Taunt];
            hit(&mut s, &first);
            assert_eq!(trigors(&s), vec![(1, 6, 6, false)]);
            let next = s.unit_at(P1, 1);
            assert_eq!(next.buffs, AttackHealth::default());
            assert!(next.granted_keywords.is_empty());
            assert!(!keywords_of(s.state(), &next).contains(&Keyword::Taunt));
        }

        #[test]
        fn s6_3_the_new_one_is_summoned_so_it_fires_no_cry_and_pays_no_tribute() {
            let mut s = game(json!([VANILLA, VANILLA, VANILLA, ID]), json!([HIT_JOB, FILLER]));
            let first = trigor_id(&s);
            hit(&mut s, &first);
            assert_eq!(trigors(&s), vec![(4, 6, 6, false)]);
            assert!((1..=3).all(|lane| s.unit_at(P1, lane).def_id == VANILLA), "no Tribute taken");
            let played = s
                .last_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::CardPlayed { .. }))
                .count();
            assert_eq!(played, 1, "no play but the Hit Job");
        }

        #[test]
        fn r64_a_full_row_summons_none() {
            // The Trigor tops a pile in lane 1; when it dies the Mr. Vanilla under it resumes there (§3.2).
            let mut s = game(
                json!([VANILLA, { "def": ID, "stack": true }, VANILLA, VANILLA, VANILLA, VANILLA]),
                json!([HIT_JOB, FILLER]),
            );
            let first = trigor_id(&s);
            hit(&mut s, &first);
            s.expect_in_zone(first.as_str(), "graveyard");
            assert!(trigors(&s).is_empty());
        }

        #[test]
        fn r2197004_under_an_aura_taking_7_health_the_6_6_dies_and_none_follows() {
            // Three Radiant Suppressive Auras (−2/−2) and a base one (−1/−1) take 7; the first is buffed.
            let mut s = crate::scenario(json!({
                "seed": "trigor-aura",
                "active": "p2",
                "p1": { "field": [ID], "hand": [FILLER], "library": crate::filler(4) },
                "p2": {
                    "hand": [
                        { "def": SUPPRESSIVE, "radiant": true },
                        { "def": SUPPRESSIVE, "radiant": true },
                        { "def": SUPPRESSIVE, "radiant": true },
                        SUPPRESSIVE,
                        HIT_JOB,
                        FILLER,
                    ],
                    "library": crate::filler(4),
                    "mana": 30,
                },
            }));
            let first = trigor_id(&s);
            s.card_mut(first.as_str()).buffs = AttackHealth { attack: 0, health: 10 };
            for lane in 1..=4 {
                s.play(SUPPRESSIVE, json!({ "zone": lane }));
            }
            assert_eq!(s.stats(first.as_str()).max_health, 13 - 7);
            s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": first }] }));
            // The 6/6 the 3/3's Death summons dies to the aura in the same check and summons nothing.
            let summoned = s
                .last_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Summoned { def_id, .. } if def_id == ID))
                .count();
            assert_eq!(summoned, 1, "one body, then it stops");
            assert!(trigors(&s).is_empty());
        }

        #[test]
        fn s6_3_bounced_it_has_no_death_and_summons_none() {
            let mut s = game(json!([ID]), json!([FLOOD, FILLER]));
            s.play(FLOOD, json!({}));
            s.expect_in_zone(ID, "hand");
            assert!(trigors(&s).is_empty());
        }

        #[test]
        fn s6_3_exiled_it_has_no_death_and_summons_none() {
            let mut s = game(json!([ID]), json!([COLLATERAL, FILLER]));
            let first = trigor_id(&s);
            s.play(COLLATERAL, json!({ "targets": [{ "pick": "instance", "instanceId": first }] }));
            s.expect_in_zone(first.as_str(), "exile");
            assert!(trigors(&s).is_empty());
        }

        #[test]
        fn grow_reads_through_param() {
            let mut s = game(json!([ID]), json!([HIT_JOB, FILLER]));
            let first = trigor_id(&s);
            assert_eq!(crate::upgrade_number(&mut s, &first, "grow"), 4);
            hit(&mut s, &first);
            assert_eq!(trigors(&s), vec![(1, 7, 7, false)]);
        }
    }

    /// R2197004: the chains the handicap fuzz found endless on R2197002's growth alone.
    mod r2197004_the_chain_ends {
        use super::*;

        fn trigors_summoned(s: &Scenario) -> usize {
            s.last_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Summoned { def_id, .. } if def_id == ID))
                .count()
        }

        /// Fuzz seed 1543 (`--handicap`): a Poisonous Unit forced into each new Trigor.
        #[test]
        fn r2197004_a_poisonous_unit_forced_into_each_new_trigor_ends_the_chain_after_one_body() {
            let mut s = crate::scenario(json!({
                "seed": "trigor-poison",
                "p1": { "field": [ID], "hand": [HIT_JOB, FILLER], "library": crate::filler(4), "mana": 30 },
                "p2": {
                    "field": [MOTHS],
                    "backrow": [DISRUPTOR_II],
                    "hand": [FILLER],
                    "library": crate::filler(4),
                },
            }));
            let moths = s.unit_at(P2, 1).id;
            s.card_mut(moths.as_str()).granted_keywords = vec![Keyword::Poisonous];
            let first = trigor_id(&s);
            hit(&mut s, &first);
            assert_eq!(trigors_summoned(&s), 1);
            assert!(trigors(&s).is_empty());
            assert!(s.state().result.is_none());
        }

        /// Fuzz seed 9463 (`--handicap`): with a Warp Disruptor II each side, new Trigors meet and both die.
        #[test]
        fn r2197004_two_trigors_forced_into_each_other_end_after_one_body_each() {
            let mut s = crate::scenario(json!({
                "seed": "trigor-mutual",
                "p1": {
                    "field": [ID],
                    "backrow": [DISRUPTOR_II],
                    "hand": [HIT_JOB, FILLER],
                    "library": crate::filler(4),
                    "mana": 30,
                },
                "p2": { "field": [ID], "backrow": [DISRUPTOR_II], "hand": [FILLER], "library": crate::filler(4) },
            }));
            let first = trigor_id(&s);
            hit(&mut s, &first);
            assert_eq!(trigors_summoned(&s), 1, "only the first Trigor to die adds a body");
            assert!(s.state().result.is_none());
        }

        #[test]
        fn r2197004_a_trigor_summoned_on_an_earlier_turn_still_summons() {
            let mut s = game(json!([ID]), json!([HIT_JOB, HIT_JOB, FILLER]));
            let first = trigor_id(&s);
            hit(&mut s, &first);
            let second = trigor_id(&s);
            hit(&mut s, &second);
            assert!(trigors(&s).is_empty(), "the second died the turn it arrived");
            let mut s = game(json!([{ "def": ID, "statsOverride": { "attack": 6, "health": 6 } }]), json!([HIT_JOB, FILLER]));
            let veteran = trigor_id(&s);
            hit(&mut s, &veteran);
            assert_eq!(trigors(&s), vec![(1, 9, 9, false)], "set up on an earlier turn, it is no chain body");
        }

        /// REVIEW B-1: a stat override is no chain mark; the successor is the chain's and carries one (R767000).
        #[test]
        fn r2206000_r767000_kept_a_played_trigor_set_to_10_10_this_turn_still_summons_a_13_13() {
            crate::under_kept(ID, script_before_first_death(), || {
                let mut s = game(json!([VANILLA, VANILLA, VANILLA]), json!([ID, DINO, HIT_JOB, HIT_JOB, FILLER]));
                let three: Vec<String> = (1..=3).map(|lane| s.unit_at(P1, lane).id).collect();
                s.play(ID, json!({ "tributes": three, "zone": 1 }));
                let played = trigor_id(&s);
                s.play(DINO, json!({ "targets": [{ "pick": "instance", "instanceId": played }] }));
                assert_eq!(trigors(&s), vec![(1, 10, 10, false)]);
                assert!(s.card(played.as_str()).stats_override.is_some());
                hit(&mut s, &played);
                assert_eq!(trigors(&s), vec![(1, 13, 13, false)], "a played Trigor summons its successor");
                let successor = trigor_id(&s);
                assert_eq!(
                    s.card(successor.as_str()).memory.get(super::super::CHAIN_MARK),
                    Some(&json!(s.state().turn))
                );
                hit(&mut s, &successor);
                assert!(trigors(&s).is_empty(), "the chain's body summons nothing this turn");
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r2197002_r1828003_it_is_6_6_its_death_summons_a_base_12_12_whose_death_on_a_later_turn_summons_15_15() {
            let mut s = game(json!([{ "def": ID, "radiant": true }]), json!([HIT_JOB, HIT_JOB, FILLER]));
            assert_eq!(trigors(&s), vec![(1, 6, 6, true)]);
            let first = trigor_id(&s);
            hit(&mut s, &first);
            assert_eq!(trigors(&s), vec![(1, 12, 12, false)]);
            crate::next_turn_of(&mut s, P1);
            let second = trigor_id(&s);
            hit(&mut s, &second);
            assert_eq!(trigors(&s), vec![(1, 15, 15, false)]);
        }
    }
}
