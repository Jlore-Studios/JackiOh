//! Meditative+ #4 Jlockeed's Supply Drop (SPEC §8.9 row 4, R1181000, R1181001, R81,
//! R1431).
//! Modes `combat` and `supplies` are declared in play (R81); arms a delayed "in N turns" (R1181000).
//! Combat hits each enemy Unit and hero with Pierce and Lifesteal in one state check (R1181001, R59).
//! Supplies adds random Radiant Jlockeed cards (R387, M #77); Radiant Embiggened fills the hand.
//! R458: the delayed effect counts the caster's own turns started, an extra turn included, before the draw. R346, R85:
//! each combat hit is Pierce and Lifesteal.
//! R386: its damage, wait, supplies and costs read through `param`. Since issue #8341 (Stinkyscape++ Balance
//! Changes VI) the supplies cost (0) and Embiggen is (+1) (card data), and on the Radiant face each card the
//! supplies add is Buffed `SUPPLY_BUFFS` times as it arrives (R8341009); kept for replays (R767000):
//! `script_before_balance_vi`.

use indexmap::IndexSet;
use jackioh_engine::effects::{ForEachCardArgs, for_each_card, upgrade};
use jackioh_engine::prelude::*;

pub const ID: &str = "meditativeplus-004";

/// The two modes, in the order the card prints them (R81); each is also its delayed step.
const COMBAT: &str = "combat";
const SUPPLIES: &str = "supplies";

/// R8341009: "Buffed 3 times", a printed number (R1748003).
const SUPPLY_BUFFS: i32 = 3;

fn modes() -> Vec<ModeDecl> {
    vec![ModeDecl {
        kind: PromptKind::Mode,
        options: vec![COMBAT.to_string(), SUPPLIES.to_string()],
    }]
}

/// A declared number, the Embiggened one when played Embiggened (R81, R386).
fn number(ctx: &EffectContext<'_>, normal: &str, embiggened: &str) -> i32 {
    param(ctx, if ctx.embiggened { embiggened } else { normal })
}

fn stored(ctx: &EffectContext<'_>, key: &str) -> Option<i32> {
    ctx.data
        .get(key)
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
}

/// The data the chosen mode's step reads, and its countdown's caption (R1181000).
fn armed(ctx: &EffectContext<'_>, mode: &str, radiant: bool) -> Option<(Value, String)> {
    let name = def_of(Some(&*ctx.state), ID).name.clone();
    match mode {
        COMBAT => {
            let amount = number(ctx, "damage", "embiggenedDamage");
            Some((json!({ "amount": amount }), format!("{name}: {amount} damage to each enemy")))
        }
        // "… or fill your hand with them": counted as the step resolves.
        SUPPLIES if radiant && ctx.embiggened => Some((
            json!({ "fill": true, "cost": param(ctx, "suppliesCost") }),
            format!("{name}: a hand of Radiant Jlockeed cards"),
        )),
        SUPPLIES => {
            let count = number(ctx, "cards", "embiggenedCards");
            let noun = if count == 1 { "card" } else { "cards" };
            Some((
                json!({ "count": count, "cost": param(ctx, "suppliesCost") }),
                format!("{name}: {count} Radiant Jlockeed {noun}"),
            ))
        }
        _ => None,
    }
}

/// Combat: every enemy Unit, then the enemy hero, Pierce and Lifesteal (R1181001).
fn combat_step(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let Some(amount) = stored(ctx, "amount") else {
        return vec![];
    };
    vec![damage_all(json_as(json!({
        "amount": amount,
        "side": "enemy",
        "heroes": true,
        "ignoreArmor": true,
        "lifesteal": true,
    })))]
}

/// Supplies: random Radiant Jlockeed cards at the stored price, never this card (R387).
fn supplies_step(ctx: &mut EffectContext<'_>, buffs: i32) -> Vec<Effect> {
    let Some(cost) = stored(ctx, "cost") else {
        return vec![];
    };
    let count = if ctx.data.get("fill").and_then(Value::as_bool) == Some(true) {
        room_in(ctx.state, ctx.controller, OffFieldZone::Hand)
    } else {
        stored(ctx, "count").unwrap_or(0)
    };
    if count <= 0 {
        return vec![];
    }
    let held: IndexSet<String> = zone_cards(&*ctx.state, ctx.controller, OffFieldZone::Hand)
        .iter()
        .map(|card| card.id.clone())
        .collect();
    let mut effects = vec![add_random_from_catalog(json_as(json!({
        "query": crate::query::CardQuery {
            exclude_def_id: Some(OneOrMany::One(ID.to_string())),
            ..crate::query::jlockeed_cards()
        },
        "count": count,
        "radiant": true,
        "costOverride": cost,
    })))];
    if buffs > 0 {
        // R8341009: each card that arrived, in the order it did; a burned one is Buffed nowhere (§2.4).
        effects.push(for_each_card(ForEachCardArgs {
            cards: Arc::new(move |now: &mut EffectContext<'_>| {
                zone_cards(&*now.state, now.controller, OffFieldZone::Hand)
                    .iter()
                    .filter(|card| !held.contains(&card.id))
                    .map(|card| card.id.clone())
                    .collect()
            }),
            each: Arc::new(move |instance_id: &str| {
                upgrade(json_as(json!({ "instanceId": instance_id, "times": buffs })))
            }),
        }));
    }
    effects
}

fn supply_drop(radiant: bool, buffs: i32) -> Script {
    Script {
        modes: modes(),
        cry: Some(hook(move |ctx| {
            let Some(mode) = chosen_options(ctx).into_iter().next() else {
                return vec![];
            };
            let Some((data, label)) = armed(ctx, &mode, radiant) else {
                return vec![];
            };
            vec![delay(json_as(json!({
                "at": { "phase": "start", "player": "self" },
                "step": mode,
                "hook": RESUME_HOOK,
                "data": data,
                "turns": number(ctx, "turns", "embiggenedTurns"),
                "label": label,
            })))]
        })),
        resume: IndexMap::from([
            (COMBAT, hook(combat_step)),
            (SUPPLIES, hook(move |ctx| supplies_step(ctx, buffs))),
        ]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: supply_drop(false, 0),
        radiant: supply_drop(true, SUPPLY_BUFFS),
    }
}

/// R767000: before Stinkyscape++ Balance Changes VI, no Buffs.
pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: supply_drop(false, 0),
        radiant: supply_drop(true, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::{COMBAT, ID, SUPPLIES, SUPPLY_BUFFS, script_before_balance_vi};
    use crate::testing::*;

    const FILLER: &str = "core-008";

    fn library() -> Value {
        json!([FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER])
    }

    fn game(seed: &str, radiant: bool, p1: Value, p2: Value) -> Scenario {
        let p1 = crate::merged(
            json!({
                "hand": [card_spec(ID, radiant), FILLER],
                "library": library(),
                "mana": 4,
                "health": 20,
            }),
            p1,
        );
        let p2 = crate::merged(
            json!({
                "hand": [FILLER],
                "library": library(),
                "armor": 3,
                "field": [{ "def": FILLER, "lane": 1 }, { "def": FILLER, "lane": 2 }],
            }),
            p2,
        );
        crate::scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }))
    }

    fn cast(s: &mut Scenario, mode: &str, embiggen: bool) {
        let mut action = json!({ "modes": [mode] });
        if embiggen {
            action["embiggen"] = json!(true);
        }
        s.play(ID, action);
    }

    fn hits(events: &[GameEvent]) -> Vec<(String, i32)> {
        collect_events!(events, GameEvent::Damage { target_id, amount, .. } => (target_id.clone(), *amount))
    }

    fn pass_own_turns(s: &mut Scenario, turns: usize) {
        for _ in 0..turns {
            s.end_turn().end_turn();
        }
    }

    fn p1_badges(s: &Scenario, viewer: PlayerId) -> Vec<String> {
        let view = s.view(viewer);
        let seat = if viewer == P1 { view.you } else { view.opponent };
        seat.modifiers.into_iter().map(|badge| badge.label).collect()
    }

    fn supplies(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1)
            .into_iter()
            .filter(|card| card.def_id != FILLER)
            .collect()
    }

    fn health(s: &Scenario, player: PlayerId) -> i32 {
        s.state().players[player].hero.health
    }

    /// The Buffs the last step gave `id`.
    fn buffed(s: &Scenario, id: &str) -> usize {
        s.last_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Upgraded { instance_id, .. } if instance_id == id))
            .count()
    }

    fn assert_supplies(cards: &[CardInstance], cost: i32) {
        for card in cards {
            let def = crate::card_def(&card.def_id);
            assert!(def.tags.contains(&Tag::Jlockeed), "{} is Jlockeed", card.def_id);
            assert!(!def.is_token(), "{} is no token", card.def_id);
            assert_ne!(card.def_id, ID, "never Supply Drop itself (R387)");
            assert!(card.radiant, "{} is Radiant", card.def_id);
            assert_eq!(card.cost_override, Some(cost), "{} costs ({cost})", card.def_id);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r1181001_combat_waits_two_turns_then_hits_each_enemy_through_armor_before_the_draw() {
            let mut s = game("m+004-combat", false, json!({}), json!({}));
            let lane1 = s.unit(P2, 1).expect("p2's first 4/4").id;
            let lane2 = s.unit(P2, 2).expect("p2's second 4/4").id;
            cast(&mut s, COMBAT, false);
            pass_own_turns(&mut s, 2);
            assert!(hits(s.events()).is_empty(), "nothing on the next two of p1's turns");
            assert_eq!(health(&s, P2), 30);

            pass_own_turns(&mut s, 1);
            let events = s.last_events().to_vec();
            assert_eq!(
                hits(&events),
                vec![(lane1.clone(), 4), (lane2.clone(), 4), ("hero-p2".to_string(), 4)],
                "each enemy Unit, then the enemy hero"
            );
            assert_eq!(health(&s, P2), 26, "Pierce: the Armor takes none of it");
            assert_eq!(s.state().players[P2].hero.armor, 3);
            assert_eq!(health(&s, P1), 32, "Lifesteal heals p1's hero 4 per hit");
            let last_hit = events
                .iter()
                .rposition(|event| matches!(event, GameEvent::Damage { .. }))
                .expect("a hit");
            let first_death = events
                .iter()
                .position(|event| matches!(event, GameEvent::Destroyed { .. }))
                .expect("the 4/4s die");
            assert!(last_hit < first_death, "every hit before one state check (R59)");
            let draw = events
                .iter()
                .position(|event| matches!(event, GameEvent::Drawn { player, .. } if *player == P1))
                .expect("p1 draws");
            assert!(last_hit < draw, "before the draw");
            s.expect_in_zone(lane1.as_str(), "graveyard");
            s.expect_in_zone(lane2.as_str(), "graveyard");
        }

        #[test]
        fn r1181000_the_countdown_is_a_badge_on_the_casters_side_in_both_views() {
            let mut s = game("m+004-badge", false, json!({}), json!({}));
            cast(&mut s, COMBAT, false);
            let label = "Jlockeed's Supply Drop: 4 damage to each enemy in 3 turns".to_string();
            assert_eq!(p1_badges(&s, P1), vec![label.clone()]);
            assert_eq!(p1_badges(&s, P2), vec![label]);
            pass_own_turns(&mut s, 1);
            assert_eq!(
                p1_badges(&s, P2),
                vec!["Jlockeed's Supply Drop: 4 damage to each enemy in 2 turns".to_string()]
            );
            pass_own_turns(&mut s, 2);
            assert!(p1_badges(&s, P1).is_empty(), "the badge goes as the effect resolves");
        }

        #[test]
        fn r1181000_the_supplies_badge_counts_one_card() {
            let mut s = game("m+004-badge-supplies", false, json!({}), json!({}));
            cast(&mut s, SUPPLIES, false);
            assert_eq!(
                p1_badges(&s, P2),
                vec!["Jlockeed's Supply Drop: 1 Radiant Jlockeed card in 3 turns".to_string()]
            );
        }

        #[test]
        fn r1181000_an_extra_turn_counts() {
            let mut s = game("m+004-extra", false, json!({}), json!({}));
            cast(&mut s, COMBAT, false);
            s.state_mut().players[P1].extra_turns = Some(1);
            s.end_turn();
            assert!(hits(s.events()).is_empty());
            s.end_turn().end_turn().end_turn();
            assert!(hits(s.events()).is_empty(), "two of p1's turns have started");
            s.end_turn();
            assert_eq!(health(&s, P2), 26, "the third start of p1's turns, the extra one counted");
        }

        #[test]
        fn r1181001_the_hits_carry_spell_damage() {
            let mut s = game(
                "m+004-spell-damage",
                false,
                json!({ "field": [{ "def": SOLARIUS, "lane": 3 }] }),
                json!({ "field": [] }),
            );
            cast(&mut s, COMBAT, false);
            pass_own_turns(&mut s, 3);
            assert_eq!(health(&s, P2), 24, "4 damage and Spell Damage +2 (R1180000)");
        }

        #[test]
        fn r1181001_supplies_adds_a_radiant_jlockeed_card_at_0_never_supply_drop() {
            let mut s = game("m+004-supplies", false, json!({}), json!({}));
            cast(&mut s, SUPPLIES, false);
            pass_own_turns(&mut s, 2);
            assert!(supplies(&s).is_empty(), "nothing on the next two of p1's turns");
            pass_own_turns(&mut s, 1);
            let added = supplies(&s);
            assert_eq!(added.len(), 1);
            assert_supplies(&added, 0);
            assert_eq!(buffed(&s, &added[0].id), 0, "the base face Buffs nothing");
        }

        #[test]
        fn r387_supplies_never_adds_supply_drop_over_five_seeds() {
            for seed in 0..5 {
                let mut s = game(
                    &format!("m+004-never-itself-{seed}"),
                    true,
                    json!({}),
                    json!({}),
                );
                cast(&mut s, SUPPLIES, true);
                pass_own_turns(&mut s, 5);
                let added = supplies(&s);
                assert_eq!(added.len(), 5, "the hand of 5 filled to 10");
                assert_supplies(&added, 0);
            }
        }

        #[test]
        fn embiggened_combat_waits_five_turns_and_deals_9() {
            let mut s = game("m+004-embiggened-combat", false, json!({}), json!({ "field": [] }));
            cast(&mut s, COMBAT, true);
            pass_own_turns(&mut s, 4);
            assert_eq!(health(&s, P2), 30, "nothing for four of p1's turns");
            pass_own_turns(&mut s, 1);
            assert_eq!(health(&s, P2), 21);
        }

        #[test]
        fn embiggened_supplies_adds_5_cards_after_five_turns() {
            let mut s = game("m+004-embiggened-supplies", false, json!({}), json!({}));
            cast(&mut s, SUPPLIES, true);
            pass_own_turns(&mut s, 4);
            assert!(supplies(&s).is_empty());
            pass_own_turns(&mut s, 1);
            let added = supplies(&s);
            assert_eq!(added.len(), 5);
            assert_supplies(&added, 0);
        }

        #[test]
        fn r386_an_upgrade_raises_the_damage_and_a_degrade_lengthens_the_wait() {
            let mut s = game("m+004-tuned", false, json!({}), json!({ "field": [] }));
            let drop = s.hand(P1)[0].id.clone();
            assert_eq!(crate::upgrade_number(&mut s, &drop, "damage"), 5);
            assert_eq!(crate::degrade_number(&mut s, &drop, "turns"), 4);
            cast(&mut s, COMBAT, false);
            pass_own_turns(&mut s, 3);
            assert_eq!(health(&s, P2), 30, "four turns now");
            pass_own_turns(&mut s, 1);
            assert_eq!(health(&s, P2), 25);
        }

        #[test]
        fn r386_supplies_cards_and_cost_read_through_param() {
            let mut s = game("m+004-tuned-supplies", false, json!({}), json!({}));
            let drop = s.hand(P1)[0].id.clone();
            assert_eq!(crate::upgrade_number(&mut s, &drop, "cards"), 2);
            assert_eq!(crate::degrade_number(&mut s, &drop, "suppliesCost"), 1);
            cast(&mut s, SUPPLIES, false);
            pass_own_turns(&mut s, 3);
            let added = supplies(&s);
            assert_eq!(added.len(), 2);
            assert_supplies(&added, 1);
        }

        #[test]
        fn r386_the_embiggened_combat_numbers_read_through_param() {
            let mut s = game("m+004-tuned-embiggened-combat", false, json!({}), json!({ "field": [] }));
            let drop = s.hand(P1)[0].id.clone();
            assert_eq!(crate::upgrade_number(&mut s, &drop, "embiggenedDamage"), 10);
            assert_eq!(crate::degrade_number(&mut s, &drop, "embiggenedTurns"), 6);
            cast(&mut s, COMBAT, true);
            pass_own_turns(&mut s, 5);
            assert_eq!(health(&s, P2), 30, "six turns now");
            pass_own_turns(&mut s, 1);
            assert_eq!(health(&s, P2), 20);
        }

        #[test]
        fn r386_the_embiggened_supplies_count_reads_through_param() {
            let mut s = game("m+004-tuned-embiggened-supplies", false, json!({}), json!({}));
            let drop = s.hand(P1)[0].id.clone();
            assert_eq!(crate::degrade_number(&mut s, &drop, "embiggenedCards"), 4);
            assert_eq!(crate::upgrade_number(&mut s, &drop, "embiggenedTurns"), 4);
            cast(&mut s, SUPPLIES, true);
            pass_own_turns(&mut s, 3);
            assert!(supplies(&s).is_empty(), "four turns now");
            pass_own_turns(&mut s, 1);
            let added = supplies(&s);
            assert_eq!(added.len(), 4);
            assert_supplies(&added, 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn combat_deals_9() {
            let mut s = game("m+004-radiant-combat", true, json!({}), json!({ "field": [] }));
            cast(&mut s, COMBAT, false);
            pass_own_turns(&mut s, 3);
            assert_eq!(health(&s, P2), 21);
            assert_eq!(health(&s, P1), 29, "Lifesteal heals the 9");
        }

        #[test]
        fn embiggened_combat_deals_15_after_five_turns() {
            let mut s = game("m+004-radiant-embiggened", true, json!({}), json!({ "field": [] }));
            cast(&mut s, COMBAT, true);
            pass_own_turns(&mut s, 4);
            assert_eq!(health(&s, P2), 30);
            pass_own_turns(&mut s, 1);
            assert_eq!(health(&s, P2), 15);
        }

        #[test]
        fn r8341009_supplies_adds_2_cards_at_0_each_buffed_3_times() {
            let mut s = game("m+004-radiant-supplies", true, json!({}), json!({}));
            cast(&mut s, SUPPLIES, false);
            pass_own_turns(&mut s, 3);
            let added = supplies(&s);
            assert_eq!(added.len(), 2);
            assert_supplies(&added, 0);
            for card in &added {
                assert_eq!(buffed(&s, &card.id), SUPPLY_BUFFS as usize, "R8341009: {}", card.def_id);
            }
        }

        #[test]
        fn r767000_kept_before_balance_vi_radiant_supplies_buff_nothing() {
            crate::under_kept(ID, script_before_balance_vi(), || {
                let mut s = game("m+004-radiant-kept", true, json!({}), json!({}));
                cast(&mut s, SUPPLIES, false);
                pass_own_turns(&mut s, 3);
                let added = supplies(&s);
                assert_eq!(added.len(), 2);
                assert!(added.iter().all(|card| buffed(&s, &card.id) == 0));
            });
        }

        #[test]
        fn r1181000_the_supplies_badge_counts_two_cards() {
            let mut s = game("m+004-radiant-badge-supplies", true, json!({}), json!({}));
            cast(&mut s, SUPPLIES, false);
            assert_eq!(
                p1_badges(&s, P2),
                vec!["Jlockeed's Supply Drop: 2 Radiant Jlockeed cards in 3 turns".to_string()]
            );
        }

        #[test]
        fn r1181001_embiggened_supplies_fills_the_hand_counted_as_it_resolves() {
            let mut s = game("m+004-radiant-fill", true, json!({}), json!({}));
            cast(&mut s, SUPPLIES, true);
            assert_eq!(
                p1_badges(&s, P2),
                vec!["Jlockeed's Supply Drop: a hand of Radiant Jlockeed cards in 5 turns".to_string()]
            );
            pass_own_turns(&mut s, 5);
            assert_eq!(s.hand(P1).len(), 10);
            assert_supplies(&supplies(&s), 0);
        }
    }
}
