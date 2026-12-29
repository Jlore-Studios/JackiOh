//! SPEC §8.16 VG #192 Call to Chaos (Vain Edition) (R28, R64, R87, R423, R436, R1080, R1143, R7784002, R7784003,
//! R7784004, R7784005, R7784007, R7784008, R7783003, R4453000, R9131011, R9994006, R767000). Core #95's
//! subsystem (`subsystems::call_to_chaos`) with this edition's table (`CHAOS_VAIN_EFFECTS`,
//! `subsystems/call_to_chaos_vain.rs`): the roll, the announcement both players read (R436), the chain cap
//! counting casts of every edition (R28) and the Radiant's three in list order (R423) are shared by every
//! edition.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-192";

/// R7784005: after each of its caster's Disenchants (R7783003's watch), a random Call to Chaos
/// `CHAOS_VAIN_DISENCHANT_CAST_PERCENT` of the time, a new chain (R28).
fn disenchant_step() -> Hook {
    hook(|ctx| {
        let chance = f64::from(CHAOS_VAIN_DISENCHANT_CAST_PERCENT) / f64::from(PERCENT);
        let cast = ctx.sink.rng.chance(chance);
        let mut effects = vec![report_chance(ChanceRoll::of(cast, chance, 0, "A Call to Chaos", "Nothing cast"))];
        if cast {
            effects.push(subsystems::cast_random_call_to_chaos());
        }
        effects
    })
}

fn face(radiant: bool, table: &'static [subsystems::ChaosEffectDef]) -> Script {
    let mut resume: IndexMap<&'static str, Hook> = IndexMap::new();
    resume.insert(subsystems::CHAOS_VAIN_DISENCHANT_STEP, disenchant_step());
    Script {
        resume,
        cry: Some(hook(move |_ctx| {
            vec![subsystems::call_to_chaos(subsystems::CallToChaosArgs {
                radiant: Some(radiant),
                table: Some(table),
            })]
        })),
        chaos_table: Some(table),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, subsystems::CHAOS_VAIN_EFFECTS),
        radiant: face(true, subsystems::CHAOS_VAIN_EFFECTS),
    }
}

/// R767000: from #9131 to #9994, 50% (R9131011, R9994006).
pub fn script_before_9994() -> CardScripts {
    CardScripts {
        base: face(false, subsystems::CHAOS_VAIN_EFFECTS_BEFORE_9994),
        radiant: face(true, subsystems::CHAOS_VAIN_EFFECTS_BEFORE_9994),
    }
}

/// R767000: before #9131 its 40%, today's.
pub fn script_before_9131() -> CardScripts {
    script()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use jackioh_engine::crit::crit_on;
    use jackioh_engine::zones::active_units_of;

    const SEED: &str = "chaos-vain";
    const SPELL: &str = "stand-in (1) Spell";
    const WALL: &str = "stand-in (1) 0/30";
    const TREANTS: [&str; 4] = ["vainglorious-141", "vainglorious-142", "vainglorious-143", "vainglorious-144"];
    const DRAKES: [&str; 4] = ["vainglorious-045", "vainglorious-046", "vainglorious-047", "vainglorious-048"];
    const GIANTS: [&str; 2] = ["vainglorious-149", "vainglorious-189"];
    const CHANCE_SAMPLE: u32 = 120;
    const GOLEMS: [&str; 2] = ["vainglorious-192-1", "vainglorious-192-2"];

    fn rolled_names(seed: &str, cursor: u32, radiant: bool) -> Vec<&'static str> {
        let mut rng = Rng::new(seed, cursor);
        subsystems::roll_chaos_effects(&mut rng, radiant, Some(subsystems::CHAOS_VAIN_EFFECTS))
            .iter()
            .map(|effect| effect.name)
            .collect()
    }

    fn cursor_in(name: &str) -> u32 {
        cursor_where(SEED, |cursor| rolled_names(SEED, cursor, false).first() == Some(&name))
    }

    fn chaos(entry: &str, p1: Value) -> Scenario {
        let mut hand = vec![card_spec(ID, false), json!(SPELL)];
        if let Some(more) = p1.get("hand").and_then(Value::as_array) {
            hand.extend(more.iter().cloned());
        }
        let side = merged(merged(json!({ "library": filler(6), "mana": 10 }), p1), json!({ "hand": hand }));
        let mut s = scenario(json!({ "seed": SEED, "p1": side, "p2": { "library": filler(6) } }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s.state_mut().rng_cursor = cursor_in(entry);
        s.play(ID, json!({}));
        s
    }

    fn units(s: &Scenario) -> Vec<CardInstance> {
        active_units_of(s.state(), P1).into_iter().cloned().collect()
    }

    #[test]
    fn declares_no_tuned_numbers() {
        assert!(crate::card_def(ID).params.is_none());
    }

    #[test]
    fn r423_base_rolls_one_and_radiant_three_different_entries_in_list_order() {
        let table: Vec<&str> = subsystems::CHAOS_VAIN_EFFECTS.iter().map(|entry| entry.name).collect();
        for cursor in 0..20 {
            assert_eq!(rolled_names(SEED, cursor, false).len(), 1);
            let three = rolled_names(SEED, cursor, true);
            assert_eq!(three.len(), 3);
            let places: Vec<usize> = three.iter().filter_map(|name| table.iter().position(|entry| entry == name)).collect();
            assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "different, in list order: {three:?}");
        }
    }

    #[test]
    fn r7784003_minions_fill_the_board() {
        let s = chaos("minions", json!({ "field": [WALL] }));
        let ids: Vec<&str> = MINION_ODDS.iter().map(|odds| odds.def_id).collect();
        let board = units(&s);
        assert_eq!(board.len(), 5, "the wall and four Minions");
        assert_eq!(board.iter().filter(|card| ids.contains(&card.def_id.as_str())).count(), 4);
    }

    #[test]
    fn r1080_radiant_treants_fill_the_board() {
        let s = chaos("treants", json!({}));
        let board = nonempty(units(&s), "Treants");
        assert!(board.iter().all(|card| TREANTS.contains(&card.def_id.as_str()) && card.radiant), "{board:?}");
    }

    #[test]
    fn r1143_the_printed_hand_size_is_the_one_the_player_gets_then_one_of_each_drake() {
        let s = chaos("drakes", json!({}));
        let cap = jackioh_engine::query::hand_cap_of(s.state(), P1);
        assert_eq!(cap, HAND_CAP_MAX, "R1143: the largest hand size");
        assert_eq!(CHAOS_VAIN_HAND_CAP, cap, "the effect sets what the player gets, unclamped");

        let def = crate::card_def(ID);
        let entry = must(
            subsystems::CHAOS_VAIN_EFFECTS.iter().find(|entry| entry.name == "drakes"),
            "the Drakes entry",
        );
        let chinese: Value = serde_json::from_str(crate::chinese_json()).expect("chinese.json is JSON");
        let zh = |face: &str| must(chinese[ID][face].as_str(), "a Chinese face");
        let english = format!("hand size to {cap},");
        let translated = format!("手牌上限设为{cap}，");
        for (place, text, printed) in [
            ("base", def.base.text.as_str(), &english),
            ("Radiant", def.radiant.text.as_str(), &english),
            ("label", entry.label, &english),
            ("Chinese base", zh("base"), &translated),
            ("Chinese Radiant", zh("radiant"), &translated),
        ] {
            assert!(text.contains(printed.as_str()), "{place} prints {printed:?}: {text}");
        }

        let hand: Vec<String> = s.hand(P1).into_iter().map(|card| card.def_id).collect();
        for drake in DRAKES {
            assert_eq!(hand.iter().filter(|id| id.as_str() == drake).count(), 1, "{drake}");
        }
    }

    #[test]
    fn r7784002_a_radiant_rush_token_then_crit_25_and_lucky_2_on_the_hand_board_and_deck() {
        let s = chaos("rush", json!({ "field": [WALL] }));
        let token = must(units(&s).into_iter().find(|card| card.def_id == RUSH_TOKEN), "the Rush Token");
        assert!(token.radiant);
        let side = &s.state().players[P1];
        let cards: Vec<&CardInstance> = side.hand.iter().chain(side.library.iter()).collect();
        for card in nonempty(cards, "hand and deck cards").into_iter().chain(units(&s).iter()) {
            assert_eq!(crit_on(s.state(), card), 25, "{}", card.def_id);
            assert_eq!(lucky_on(s.state(), card), 2, "{}", card.def_id);
        }
    }

    #[test]
    fn r7784004_the_kraken_or_blackclaw_lands_in_the_middle_lane_exiling_the_card_there() {
        let s = chaos("giant", json!({ "field": [WALL, WALL, WALL] }));
        assert_eq!(subsystems::MIDDLE_LANE, 3);
        assert!(GIANTS.contains(&s.unit_at(P1, 3).def_id.as_str()), "{}", s.unit_at(P1, 3).def_id);
        assert!(s.pile(P1, "exile").iter().any(|card| card.def_id == WALL), "the card there is exiled");
        assert_eq!(s.unit_at(P1, 1).def_id, WALL);
        assert_eq!(s.unit_at(P1, 2).def_id, WALL);
    }

    /// R4453000 (E35): a Spell's run passes a card Immune to Spells by, so the pile there stays and the summon
    /// fizzles, as on a Dormant pile (R7784004).
    #[test]
    fn r4453000_r7784004_a_card_immune_to_spells_in_the_middle_lane_stays_and_the_summon_fizzles() {
        const IMMUNE: &str = "stand-in (1) 4/4 Immune to Spells";
        let s = chaos("giant", json!({ "field": [WALL, WALL, IMMUNE] }));
        assert_eq!(s.unit_at(P1, 3).def_id, IMMUNE, "the immune card stays");
        assert!(!s.pile(P1, "exile").iter().any(|card| card.def_id == IMMUNE));
        assert!(
            !units(&s).iter().any(|unit| GIANTS.contains(&unit.def_id.as_str())),
            "no giant lands"
        );
    }

    #[test]
    fn r7784007_traces_fill_the_hand_each_costing_0() {
        let s = chaos("traces", json!({}));
        let hand = s.hand(P1);
        assert_eq!(i32::try_from(hand.len()).ok(), Some(HAND_CAP), "a full hand");
        let traces: Vec<CardInstance> = hand.into_iter().filter(|card| card.def_id != SPELL).collect();
        for trace in nonempty(traces, "the Traces") {
            assert!(card_def(&trace.def_id).tags.contains(&Tag::Trace), "{}", trace.def_id);
            assert_eq!(trace.cost_override, Some(CHAOS_VAIN_TRACE_COST));
        }
    }

    #[test]
    fn r7784008_r9994006_a_vain_crystal_at_its_40_percent_level_and_no_health_lost() {
        assert_eq!(CHAOS_VAIN_INFUSION_KEY, crate::infusion::INFUSION, "VG #191's key");
        assert_eq!(usize::try_from(CHAOS_VAIN_INFUSION_LEVEL).ok(), Some(crate::infusion::HALF));
        let health = scenario(json!({})).state().players[P1].hero.health;
        let s = chaos("crystal", json!({}));
        let crystal = must(units(&s).into_iter().find(|card| card.def_id == "vainglorious-191"), "the Crystal");
        assert_eq!(crystal.memory.get(CHAOS_VAIN_INFUSION_KEY), Some(&json!(CHAOS_VAIN_INFUSION_LEVEL)));
        assert_eq!(s.state().players[P1].hero.health, health, "without its Cry");
        assert!(rolled_clause(&s).contains("infused with 40% of your life"));
        for (kept, share) in [(script_before_9994(), "50%"), (script_before_9131(), "40%")] {
            crate::under_kept(ID, kept, || {
                let s = chaos("crystal", json!({}));
                assert!(rolled_clause(&s).contains(&format!("infused with {share} of your life")), "R767000");
            });
        }
    }

    fn rolled_clause(s: &Scenario) -> String {
        let rolled = s.events().iter().find_map(|event| match event {
            GameEvent::ChaosRolled { effects, .. } => effects.first().cloned(),
            _ => None,
        });
        must(rolled, "a roll announced")
    }

    #[test]
    fn r64_one_of_the_golems() {
        let s = chaos("golem", json!({}));
        let board = units(&s);
        assert_eq!(board.len(), 1);
        assert!(GOLEMS.contains(&board[0].def_id.as_str()));
    }

    #[test]
    fn r7784005_the_hand_and_deck_gain_disenchant_and_a_watcher_is_held() {
        let s = chaos("disenchant", json!({}));
        let side = &s.state().players[P1];
        for card in nonempty(side.hand.iter().chain(side.library.iter()).collect(), "cards") {
            assert!(jackioh_engine::disenchant::is_disenchantable(s.state(), card), "{}", card.def_id);
        }
        assert_eq!(subsystems::disenchant_watches_held(s.state(), P1), 1);
        assert_eq!(subsystems::disenchant_watches_held(s.state(), P2), 0);
    }

    #[test]
    fn r7784005_a_disenchant_casts_a_random_call_to_chaos_some_of_the_time() {
        let casts = |cursor: u32| {
            let mut s = chaos("disenchant", json!({}));
            let spell = must(s.hand(P1).into_iter().find(|card| card.def_id == SPELL), "the spare Spell").id;
            s.state_mut().rng_cursor = cursor;
            s.disenchant(&spell);
            s.last_events().iter().filter(|event| matches!(event, GameEvent::ChaosRolled { .. })).count()
        };
        let hit = cursor_where(SEED, |cursor| casts(cursor) > 0);
        let miss = cursor_where(SEED, |cursor| casts(cursor) == 0);
        assert!(casts(hit) > 0 && casts(miss) == 0);
        let rate = u32::try_from((0..CHANCE_SAMPLE).filter(|cursor| casts(*cursor) > 0).count()).unwrap_or(u32::MAX);
        assert!((CHANCE_SAMPLE / 10..=CHANCE_SAMPLE * 2 / 5).contains(&rate), "about a quarter of {CHANCE_SAMPLE}: {rate}");
    }

    /// R436: the def of each card whose roll was announced, in order.
    fn rollers(s: &Scenario) -> Vec<String> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::ChaosRolled { def_id, .. } => Some(def_id.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn r28_the_last_entry_casts_a_random_call_to_chaos() {
        let s = chaos("recast", json!({}));
        let rollers = rollers(&s);
        assert_eq!(rollers.first().map(String::as_str), Some(ID), "its own roll first");
        let cast = must(rollers.get(1), "a second roll, by the cast Call to Chaos");
        assert!(card_def(cast).tags.contains(&Tag::CallToChaos), "{cast}");
    }

    #[test]
    fn r7784005_the_watchers_stack_to_three() {
        let mut s = chaos("disenchant", json!({ "hand": [card_spec(ID, false), card_spec(ID, false), card_spec(ID, false)] }));
        for _ in 0..3 {
            s.state_mut().players[P1].mana.current = 10;
            s.state_mut().rng_cursor = cursor_in("disenchant");
            s.play(ID, json!({}));
        }
        assert_eq!(subsystems::disenchant_watches_held(s.state(), P1), CHAOS_VAIN_DISENCHANT_WATCH_CAP);
    }
}
