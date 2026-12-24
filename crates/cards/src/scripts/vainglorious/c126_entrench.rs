//! SPEC §8.16 VG #126 Entrench (R5865100, R380, R384, R386, R688, R7777001, R9131016).
//! The Cry Locks its controller's unlocked unit zones and remembers them; its Death Unlocks them (R7777001).
//! The Activate's cost is `price` mana and Tributing it (R384, R9131016). Before #9131 (`script_before_9131`,
//! R767000) the base one `delay`ed the Tribute to its next turn and neither cost mana.

use jackioh_engine::effects::{LockArgs, UnlockArgs, ZoneSpec, lock, summon_random, unlock};
use jackioh_engine::prelude::*;
use jackioh_engine::zones::is_locked;

use crate::query::BACKROW_TYPES;

pub const ID: &str = "vainglorious-126";

const LOCKED_KEY: &str = "entrenchLocked";
const TRIBUTE_STEP: &str = "entrenchTribute";
const CARD_KEY: &str = "card";
const ACTIVATE: &str = "tribute";
const PRICE_KEY: &str = "price";
const PRICE: i32 = 2;
const RADIANT_PRICE: i32 = 1;

fn own_lane(row: Row, lane: i64) -> ZoneSpec {
    ZoneSpec::Lane {
        row,
        lane: lane as i32,
        player: Some(PlayerSpec::SelfSide),
    }
}

fn cry(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    let mut effects: Vec<Effect> = (0..param(&*ctx, "items"))
        .map(|_| {
            summon_random(json_as(json!({
                "query": { "type": BACKROW_TYPES, "tags": [Tag::DefenseItem] },
                "player": "self",
                "radiant": radiant,
            })))
        })
        .collect();
    let controller = ctx.controller;
    let open: Vec<i64> = (1..=UNIT_ZONES)
        .filter(|lane| {
            !is_locked(
                ctx.state,
                ZoneSlot {
                    player: controller,
                    row: Row::Units,
                    lane: *lane,
                },
            )
        })
        .map(i64::from)
        .collect();
    effects.extend(open.iter().map(|lane| {
        lock(LockArgs {
            zone: own_lane(Row::Units, *lane),
        })
    }));
    effects.push(remember(json_as(json!({ "key": LOCKED_KEY, "value": open }))));
    effects
}

/// R7777001: the zones its Cry Locked open again as it leaves.
fn death() -> Hook {
    hook(|ctx| {
        let lanes: Vec<i64> = ctx
            .self_
            .as_ref()
            .and_then(|me| me.memory.get(LOCKED_KEY))
            .and_then(Value::as_array)
            .map(|lanes| lanes.iter().filter_map(Value::as_i64).collect())
            .unwrap_or_default();
        lanes
            .into_iter()
            .map(|lane| {
                unlock(UnlockArgs {
                    zone: own_lane(Row::Units, lane),
                })
            })
            .collect()
    })
}

fn tribute_later() -> ActivationDecl {
    ActivationDecl {
        id: ACTIVATE.to_string(),
        label: "Tribute this at the start of your next turn".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(|ctx| {
            let Some(me) = ctx.live_self() else {
                return vec![];
            };
            vec![delay(json_as(json!({
                "at": { "phase": "start", "player": "self" },
                "step": TRIBUTE_STEP,
                "hook": RESUME_HOOK,
                "data": { CARD_KEY: me.id },
                "watch": me.id,
                "next": true,
            })))]
        }),
    }
}

/// `price`: what the Activate costs, R9131016's `price` as a tune moves it.
fn tribute_now(price: Option<i32>) -> ActivationDecl {
    ActivationDecl {
        id: ACTIVATE.to_string(),
        label: "Tribute this".to_string(),
        uses: ActivationUses::Count(1),
        cost: Some(ActivationCost {
            mana: price,
            mana_param: price.map(|_| PRICE_KEY),
            tribute_self: Some(true),
            ..ActivationCost::default()
        }),
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(|_ctx| vec![]),
    }
}

fn tribute_step(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let Some(card) = ctx.data.get(CARD_KEY).and_then(Value::as_str).map(str::to_string) else {
        return vec![];
    };
    vec![sacrifice(json_as(
        json!({ "target": { "of": "instance", "instanceId": card } }),
    ))]
}

fn entrench(radiant: bool, activation: ActivationDecl) -> Script {
    Script {
        cry: Some(hook(move |ctx| cry(ctx, radiant))),
        death: Some(death()),
        activations: vec![activation],
        resume: IndexMap::from([(TRIBUTE_STEP, hook(tribute_step))]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: entrench(false, tribute_now(Some(PRICE))),
        radiant: entrench(true, tribute_now(Some(RADIANT_PRICE))),
    }
}

/// R767000: before #9131.
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: entrench(false, tribute_later()),
        radiant: entrench(true, tribute_now(None)),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_9131};
    use crate::testing::*;
    use jackioh_engine::zones::is_locked;

    const UNIT: &str = "stand-in (1) 2/2";

    fn board(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "entrench",
            "p1": {
                "hand": [card_spec(ID, radiant), UNIT, UNIT, FILLER],
                "field": [{ "def": VANILLA, "lane": 2 }],
                "library": crate::filler(6),
                "mana": 10,
            },
            "p2": { "hand": [FILLER, HIT_JOB], "library": crate::filler(6), "mana": 10 },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn unit_row_locked(s: &Scenario, player: PlayerId) -> Vec<bool> {
        (1..=UNIT_ZONES)
            .map(|lane| {
                is_locked(
                    s.state(),
                    ZoneSlot {
                        player,
                        row: Row::Units,
                        lane,
                    },
                )
            })
            .collect()
    }

    fn entrench_of(s: &Scenario) -> Option<CardInstance> {
        (1..=UNIT_ZONES)
            .filter_map(|lane| s.backrow(P1, lane))
            .find(|card| card.def_id == ID)
    }

    fn defense_items(s: &Scenario) -> Vec<CardInstance> {
        (1..=UNIT_ZONES)
            .filter_map(|lane| s.backrow(P1, lane))
            .filter(|card| card.def_id != ID)
            .collect()
    }

    fn cry_summons_three_defense_items_and_locks_the_unit_row(radiant: bool) {
        // The Defense-Items are Vainglorious cards, in no pool until the set ships.
        let mut s = board(radiant);
        s.play(ID, json!({ "zone": 1 }));
        let items = defense_items(&s);
        assert_eq!(items.len(), 3);
        for item in items {
            assert!(crate::card_def(&item.def_id).tags.contains(&Tag::DefenseItem));
            assert_eq!(item.radiant, radiant);
        }
        assert_eq!(unit_row_locked(&s, P1), vec![true; 5]);
        assert_eq!(unit_row_locked(&s, P2), vec![false; 5]);
        s.expect_refused(|s| s.play(UNIT, json!({ "zone": 1 })));
    }

    #[test]
    fn base_cry_summons_three_defense_items_and_locks_its_unit_row() {
        cry_summons_three_defense_items_and_locks_the_unit_row(false);
    }

    #[test]
    fn radiant_cry_summons_three_radiant_defense_items_and_locks_its_unit_row() {
        cry_summons_three_defense_items_and_locks_the_unit_row(true);
    }

    #[test]
    fn r9131016_its_activate_spends_2_and_radiant_1_to_tribute_it_and_the_row_opens() {
        for (radiant, price) in [(false, 2), (true, 1)] {
            let mut s = board(radiant);
            s.play(ID, json!({ "zone": 1 }));
            let me = entrench_of(&s).expect("Entrench stands").id;
            let mana = s.state().players[P1].mana.current;
            s.activate(me.as_str(), json!({ "ability": "tribute" }));
            assert_eq!(s.state().players[P1].mana.current, mana - price, "radiant {radiant}");
            s.expect_in_zone(me.as_str(), "graveyard");
            assert_eq!(unit_row_locked(&s, P1), vec![false; 5]);
            s.play(UNIT, json!({ "zone": 1 }));
        }
    }

    #[test]
    fn r9131016_without_the_mana_it_cannot_be_used() {
        for (radiant, price) in [(false, 2), (true, 1)] {
            let mut s = board(radiant);
            s.play(ID, json!({ "zone": 1 }));
            let me = entrench_of(&s).expect("Entrench stands").id;
            s.state_mut().players[P1].mana.current = price - 1;
            s.expect_refused(|s| s.activate(me.as_str(), json!({ "ability": "tribute" })));
            assert!(entrench_of(&s).is_some());
        }
    }

    #[test]
    fn r386_the_price_reads_through_param() {
        let mut s = board(false);
        s.play(ID, json!({ "zone": 1 }));
        let me = entrench_of(&s).expect("Entrench stands").id;
        step_param(s.card_mut(&me), "price", 1);
        let mana = s.state().players[P1].mana.current;
        s.activate(me.as_str(), json!({ "ability": "tribute" }));
        assert_eq!(s.state().players[P1].mana.current, mana - 3);
    }

    #[test]
    fn r767000_the_kept_scripts_activate_costs_no_mana_and_the_base_ones_waits_a_turn() {
        crate::under_kept(ID, script_before_9131(), || {
            tributes_at_the_start_of_the_next_turn();
            let mut s = board(true);
            s.play(ID, json!({ "zone": 1 }));
            let me = entrench_of(&s).expect("Entrench stands").id;
            let mana = s.state().players[P1].mana.current;
            s.activate(me.as_str(), json!({ "ability": "tribute" }));
            assert_eq!(s.state().players[P1].mana.current, mana);
            s.expect_in_zone(me.as_str(), "graveyard");
        });
    }

    fn tributes_at_the_start_of_the_next_turn() {
        let mut s = board(false);
        s.play(ID, json!({ "zone": 1 }));
        let me = entrench_of(&s).expect("Entrench stands").id;
        s.activate(me.as_str(), json!({ "ability": "tribute" }));
        assert!(
            entrench_of(&s).is_some(),
            "it stays until the start of the next turn"
        );
        assert_eq!(unit_row_locked(&s, P1), vec![true; 5]);
        s.end_turn();
        assert!(
            entrench_of(&s).is_some(),
            "the opponent's turn is not the next one"
        );
        s.end_turn();
        s.expect_in_zone(me.as_str(), "graveyard");
        assert_eq!(unit_row_locked(&s, P1), vec![false; 5]);
        s.play(UNIT, json!({ "zone": 1 }));
    }

    /// R7777001: a zone Locked before it stood stays Locked when it leaves.
    #[test]
    fn r7777001_it_unlocks_only_the_zones_it_locked() {
        let mut s = board(true);
        jackioh_engine::zones::lock_zone(
            s.state_mut(),
            ZoneSlot {
                player: P1,
                row: Row::Units,
                lane: 4,
            },
        );
        s.play(ID, json!({ "zone": 1 }));
        let me = entrench_of(&s).expect("Entrench stands").id;
        s.activate(me.as_str(), json!({ "ability": "tribute" }));
        assert_eq!(unit_row_locked(&s, P1), vec![false, false, false, true, false]);
    }
}
