//! SPEC §8.16 VG #191 Vain Crystal (R7776003, R7776004, R7053001, R81, R384, R452, R78, R5865100).
//! The Infusion is a Choose one declared with the play (R81; a cast's at random, R452): its Cry remembers the
//! level (`INFUSION`) and `lose_health` of that share of its hero's Health, rounded down. The level's stats are a
//! layer-2 `set_stat` over the printed ones, its Armor and Immune to Spells `conditional_keywords`, and its Activate
//! the one decl the level `has`. A Crystal with no level remembered (summoned, or returned, R78) is at None.
//! Since issue #8389 the Health is lost on its Death, not with its Cry (R8389006): the Cry remembers the level
//! and marks the Crystal owing it (`SACRIFICE`), and its Death loses that share of its hero's Health as it
//! stands then, All its controller's game; a Crystal summoned at a level owes nothing.
//! `script_before_balance_vg_i` keeps the Cry's loss for replays (R767000). Since #9131 the levels are None, 50%
//! and All (R9131011); `script_before_9131` keeps the 40% and 80% and the Armor of then. Since
//! #9686 no level gives Armor (R9686007); `script_before_9686` keeps it. Since #9994 the middle level is 40%
//! and the stats differ (R9994006); `script_before_9994` keeps the 50%.

use jackioh_engine::effects::{CastHow, CastNewArgs, CastNewDef, LoseHealthArgs, lose_health};
use jackioh_engine::prelude::*;

use crate::infusion::INFUSION;
use crate::live_counts::{on_field, worded};

pub const ID: &str = "vainglorious-191";

const RUPTURE_CASCADE: &str = "vainglorious-191-1";
const HALCYON_MISSILES: &str = "vainglorious-191-2";

/// One Infusion level, as the base face prints it; the Radiant face's numbers are `RADIANT_MULTIPLE` times.
struct Infusion {
    mode: &'static str,
    /// The share of its hero's current Health lost, in percent.
    percent: i32,
    attack: i32,
    health: i32,
    armor: i32,
    immune_to_spells: bool,
    /// Whether the Activate casts both Spells, and how many times a turn.
    both: bool,
    uses: i32,
}

/// A face's levels, by the index `INFUSION` holds.
type Infusions = &'static [Infusion];

const INFUSIONS: Infusions = &[
    Infusion {
        mode: "None",
        percent: 0,
        attack: 3,
        health: 8,
        armor: 0,
        immune_to_spells: false,
        both: false,
        uses: 1,
    },
    Infusion {
        mode: "40%",
        percent: 40,
        attack: 5,
        health: 16,
        armor: 0,
        immune_to_spells: true,
        both: true,
        uses: 1,
    },
    Infusion {
        mode: "All",
        percent: 100,
        attack: 7,
        health: 18,
        armor: 0,
        immune_to_spells: true,
        both: true,
        uses: 2,
    },
];

/// R767000: from #9686 to #9994.
const INFUSIONS_BEFORE_9994: Infusions = &[
    Infusion {
        mode: "None",
        percent: 0,
        attack: 4,
        health: 8,
        armor: 0,
        immune_to_spells: false,
        both: false,
        uses: 1,
    },
    Infusion {
        mode: "50%",
        percent: 50,
        attack: 6,
        health: 14,
        armor: 0,
        immune_to_spells: true,
        both: true,
        uses: 1,
    },
    Infusion {
        mode: "All",
        percent: 100,
        attack: 8,
        health: 20,
        armor: 0,
        immune_to_spells: true,
        both: true,
        uses: 2,
    },
];

const INFUSIONS_BEFORE_9686: Infusions = &[
    Infusion {
        mode: "None",
        percent: 0,
        attack: 4,
        health: 8,
        armor: 2,
        immune_to_spells: false,
        both: false,
        uses: 1,
    },
    Infusion {
        mode: "50%",
        percent: 50,
        attack: 6,
        health: 14,
        armor: 5,
        immune_to_spells: true,
        both: true,
        uses: 1,
    },
    Infusion {
        mode: "All",
        percent: 100,
        attack: 8,
        health: 20,
        armor: 7,
        immune_to_spells: true,
        both: true,
        uses: 2,
    },
];

/// R767000: the four before #9131.
const INFUSIONS_BEFORE_9131: Infusions = &[
    Infusion {
        mode: "None",
        percent: 0,
        attack: 4,
        health: 8,
        armor: 3,
        immune_to_spells: false,
        both: false,
        uses: 1,
    },
    Infusion {
        mode: "40%",
        percent: 40,
        attack: 4,
        health: 10,
        armor: 4,
        immune_to_spells: false,
        both: true,
        uses: 1,
    },
    Infusion {
        mode: "80%",
        percent: 80,
        attack: 6,
        health: 14,
        armor: 6,
        immune_to_spells: true,
        both: true,
        uses: 1,
    },
    Infusion {
        mode: "All",
        percent: 100,
        attack: 8,
        health: 20,
        armor: 8,
        immune_to_spells: true,
        both: true,
        uses: 2,
    },
];

/// The Radiant face's stats and Armor against the base face's.
const RADIANT_MULTIPLE: i32 = 2;
/// The whole of a percentage.
const PERCENT: i32 = 100;
const SACRIFICE: &str = "sacrifice";

/// The level `card` remembers, None (0) when it remembers none.
fn level_of(card: &CardInstance, infusions: Infusions) -> usize {
    card.memory
        .get(INFUSION)
        .and_then(Value::as_u64)
        .and_then(|level| usize::try_from(level).ok())
        .filter(|level| *level < infusions.len())
        .unwrap_or(0)
}

fn multiple(radiant: bool) -> i32 {
    if radiant { RADIANT_MULTIPLE } else { 1 }
}

fn infuse(ctx: &mut EffectContext<'_>, infusions: Infusions, now: bool) -> Vec<Effect> {
    let Some(level) = ctx
        .modes
        .first()
        .and_then(|chosen| infusions.iter().position(|level| level.mode == chosen))
    else {
        return vec![];
    };
    let mut effects = vec![remember(RememberArgs {
        key: INFUSION.to_string(),
        value: json!(level),
    })];
    if now {
        effects.extend(sacrifice(ctx, infusions[level].percent));
    } else {
        effects.push(remember(RememberArgs {
            key: SACRIFICE.to_string(),
            value: json!(true),
        }));
    }
    effects
}

fn sacrifice(ctx: &EffectContext<'_>, percent: i32) -> Vec<Effect> {
    if percent == PERCENT {
        return vec![win_game(json_as(json!({ "player": "enemy" })))];
    }
    let health = hero_of(&*ctx.state, ctx.controller).health.max(0);
    let lost = health * percent / PERCENT;
    if lost <= 0 {
        return vec![];
    }
    vec![lose_health(LoseHealthArgs {
        player: PlayerSpec::SelfSide,
        amount: lost,
    })]
}

fn death(ctx: &mut EffectContext<'_>, infusions: Infusions) -> Vec<Effect> {
    let Some(me) = ctx.self_.as_ref() else {
        return vec![];
    };
    if me.memory.get(SACRIFICE) != Some(&json!(true)) {
        return vec![];
    }
    let level = level_of(me, infusions);
    sacrifice(ctx, infusions[level].percent)
}

fn cast_spell(def_id: &str, radiant: bool) -> Effect {
    cast_new(CastNewArgs {
        def: CastNewDef::Id(def_id.to_string()),
        radiant: Some(radiant),
        how: CastHow::default(),
    })
}

/// R7776003: the Activate at `level`, offered only while the Crystal is at it.
fn activate(infusions: Infusions, level: usize, radiant: bool) -> ActivationDecl {
    let infusion = &infusions[level];
    let spells = [RUPTURE_CASCADE, HALCYON_MISSILES];
    let (id, label, modes) = if infusion.both {
        ("both", "Cast Rupture Cascade and Halcyon Missiles", Vec::new())
    } else {
        let options = vec!["Rupture Cascade".to_string(), "Halcyon Missiles".to_string()];
        (
            "either",
            "Cast Rupture Cascade or Halcyon Missiles",
            vec![ModeDecl {
                kind: PromptKind::Mode,
                options,
            }],
        )
    };
    let both = infusion.both;
    ActivationDecl {
        id: format!("{id}-{level}"),
        label: label.to_string(),
        uses: ActivationUses::Count(infusion.uses),
        cost: None,
        targets: Vec::new(),
        modes,
        can_activate: None,
        has: Some(read_hook(move |args: HookArgs<'_>| level_of(args.self_, infusions) == level)),
        run: hook(move |ctx| {
            if both {
                return spells.iter().map(|spell| cast_spell(spell, radiant)).collect();
            }
            let chosen = ctx.modes.first().cloned().unwrap_or_default();
            let spell = if chosen == "Halcyon Missiles" {
                HALCYON_MISSILES
            } else {
                RUPTURE_CASCADE
            };
            vec![cast_spell(spell, radiant)]
        }),
    }
}

fn face(radiant: bool, infusions: Infusions, on_death: bool) -> Script {
    let times = multiple(radiant);
    Script {
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: infusions.iter().map(|level| level.mode.to_string()).collect(),
        }],
        cry: Some(hook(move |ctx| infuse(ctx, infusions, !on_death))),
        death: on_death.then(|| hook(move |ctx| death(ctx, infusions))),
        set_stat: Some(read_hook(move |args: HookArgs<'_>| {
            let level = &infusions[level_of(args.self_, infusions)];
            SetStat {
                attack: Some((level.attack - infusions[0].attack) * times),
                max_health: Some((level.health - infusions[0].health) * times),
            }
        })),
        conditional_keywords: Some(read_hook(move |args: HookArgs<'_>| {
            let level = &infusions[level_of(args.self_, infusions)];
            let mut keywords = Vec::new();
            if level.armor > 0 {
                keywords.push(Keyword::Armor {
                    n: level.armor * times,
                });
            }
            if level.immune_to_spells {
                keywords.push(Keyword::ImmuneToSpells);
            }
            keywords
        })),
        activations: (0..infusions.len())
            .map(|level| activate(infusions, level, radiant))
            .collect(),
        preview: Some(on_field(move |ctx| {
            let share = infusions[level_of(ctx.self_, infusions)].percent;
            [worded("that much Health", share, format!("{share}%"))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, INFUSIONS, true),
        radiant: face(true, INFUSIONS, true),
    }
}

pub fn script_before_9994() -> CardScripts {
    CardScripts {
        base: face(false, INFUSIONS_BEFORE_9994, true),
        radiant: face(true, INFUSIONS_BEFORE_9994, true),
    }
}

pub fn script_before_9686() -> CardScripts {
    CardScripts {
        base: face(false, INFUSIONS_BEFORE_9686, true),
        radiant: face(true, INFUSIONS_BEFORE_9686, true),
    }
}

pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(false, INFUSIONS_BEFORE_9131, true),
        radiant: face(true, INFUSIONS_BEFORE_9131, true),
    }
}

pub fn script_before_balance_vg_i() -> CardScripts {
    CardScripts {
        base: face(false, INFUSIONS_BEFORE_9131, false),
        radiant: face(true, INFUSIONS_BEFORE_9131, false),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, INFUSIONS, INFUSIONS_BEFORE_9686, INFUSIONS_BEFORE_9994, script_before_9131, script_before_9686, script_before_9994};
    use crate::infusion::{ALL, HALF, INFUSION, summon_crystal_at};
    use crate::testing::*;
    use jackioh_engine::effects::destroy;

    const BIG: &str = "stand-in (1) 20/20";

    fn crystal(radiant: bool, health: i32) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }],
                "library": filler(4),
                "mana": 10,
                "health": health,
            },
            "p2": { "field": [BIG, BIG], "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn infused(radiant: bool, mode: &str, health: i32) -> Scenario {
        let mut s = crystal(radiant, health);
        s.play(ID, json!({ "zone": 1, "modes": [mode] }));
        s
    }

    fn armor_of(view: &UnitView) -> i32 {
        view.keywords
            .iter()
            .map(|keyword| match keyword {
                Keyword::Armor { n } => *n,
                _ => 0,
            })
            .sum()
    }

    fn kill_crystal(s: &mut Scenario) -> Vec<GameEvent> {
        let crystal = s.card(ID).id.clone();
        run_as(s, destroy(json_as(json!({ "target": { "of": "instance", "instanceId": crystal } }))), P2);
        let mut events: Vec<GameEvent> = Vec::new();
        let state = s.state_mut();
        let mut rng = jackioh_engine::rng::Rng::new(&state.seed, state.rng_cursor);
        {
            let mut sink = jackioh_engine::EngineSink::new(&mut *state, &mut events, &mut rng);
            jackioh_engine::state_check::state_check(&mut sink);
        }
        state.rng_cursor = rng.cursor();
        events
    }

    #[test]
    fn r8389006_the_cry_loses_no_health_and_its_death_loses_the_levels_share_rounded_down() {
        for (mode, lost) in [("None", 0), ("40%", 9)] {
            let mut s = infused(false, mode, 23);
            assert_eq!(hero_of(s.state(), P1).health, 23, "{mode}: nothing lost with the Cry");
            kill_crystal(&mut s);
            assert!(s.card(ID).zone.z() == ZoneName::Graveyard, "{mode}: it died");
            assert_eq!(hero_of(s.state(), P1).health, 23 - lost, "{mode}");
            assert!(s.state().result.is_none());
        }
    }

    #[test]
    fn r8389006_r7053001_all_loses_its_controller_the_game_on_its_death_named_for_it() {
        let mut s = infused(false, "All", 30);
        assert!(s.state().result.is_none(), "the Cry alone loses nothing");
        assert_eq!(hero_of(s.state(), P1).health, 30);
        let checked = kill_crystal(&mut s);
        let result = must(s.state().result, "the game is over");
        assert_eq!(result.winner, Winner::P2, "Losecon: its controller loses");
        let won_by = s.events().iter().chain(checked.iter()).rev().find_map(|event| match event {
            GameEvent::GameOver { won_by, .. } => Some(won_by.clone()),
            _ => None,
        });
        assert_eq!(won_by.flatten().as_deref(), Some(ID), "R7053001: its win piece's card");
    }

    #[test]
    fn r8389006_a_crystal_summoned_at_a_level_loses_nothing_on_its_death() {
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "library": filler(4) },
            "p2": idle(),
        }));
        let health = hero_of(s.state(), P1).health;
        run_as(&mut s, summon_crystal_at(HALF, false), P1);
        kill_crystal(&mut s);
        assert_eq!(hero_of(s.state(), P1).health, health);
    }

    #[test]
    fn r7776003_r9686007_base_each_level_takes_its_stats_and_keywords_and_no_armor() {
        for (level, infusion) in INFUSIONS.iter().enumerate() {
            let s = infused(false, infusion.mode, 30);
            let view = s.stats(ID);
            assert_eq!(
                (view.attack, view.max_health),
                (infusion.attack, infusion.health),
                "{}",
                infusion.mode
            );
            assert_eq!(armor_of(&view), 0, "R9686007: {}", infusion.mode);
            assert_eq!(
                view.keywords.contains(&Keyword::ImmuneToSpells),
                infusion.immune_to_spells
            );
            assert!(view.keywords.contains(&Keyword::CantAttack));
            assert_eq!(s.card(ID).memory.get(INFUSION), Some(&json!(level)));
        }
    }

    #[test]
    fn r7776003_r9686007_radiant_each_level_doubles_its_stats_with_no_armor() {
        for infusion in INFUSIONS {
            let s = infused(true, infusion.mode, 30);
            let view = s.stats(ID);
            assert_eq!(
                (view.attack, view.max_health),
                (infusion.attack * 2, infusion.health * 2),
                "{}",
                infusion.mode
            );
            assert_eq!(armor_of(&view), 0, "R9686007: {}", infusion.mode);
        }
    }

    /// The Attack each face printed until #9994, which the level's stats are laid over.
    fn printed_4(def: &mut CardDef) {
        def.base.attack = Some(4);
        def.radiant.attack = Some(8);
    }

    #[test]
    fn r9994006_the_levels_are_3_8_then_5_16_at_40_percent_then_7_18_and_the_kept_scripts_are_not() {
        let stats = |mode: &str| {
            let view = infused(false, mode, 30).stats(ID);
            (view.attack, view.max_health)
        };
        assert_eq!(["None", "40%", "All"].map(stats), [(3, 8), (5, 16), (7, 18)]);
        crate::under_kept_as(ID, script_before_9994(), printed_4, || {
            let modes: Vec<&str> = INFUSIONS_BEFORE_9994.iter().map(|infusion| infusion.mode).collect();
            assert_eq!(modes, ["None", "50%", "All"]);
            assert_eq!(stats("50%"), (6, 14));
        });
    }

    #[test]
    fn r9686007_r767000_an_older_games_levels_give_armor() {
        crate::under_kept(ID, script_before_9686(), || {
            for infusion in INFUSIONS_BEFORE_9686 {
                assert!(infusion.armor > 0);
                for (radiant, times) in [(false, 1), (true, 2)] {
                    let s = infused(radiant, infusion.mode, 30);
                    assert_eq!(armor_of(&s.stats(ID)), infusion.armor * times, "{}", infusion.mode);
                }
            }
        });
    }

    #[test]
    fn r7776003_summoned_without_its_cry_it_stands_at_none() {
        let s = scenario(json!({
            "p1": { "field": [ID], "hand": [FILLER], "library": filler(4) },
            "p2": idle(),
        }));
        let view = s.stats(ID);
        assert_eq!((view.attack, view.max_health, armor_of(&view)), (3, 8, 0));
    }

    fn enemy_damage(s: &Scenario) -> i32 {
        let units: i32 = active_units_of(s.state(), P2)
            .iter()
            .map(|unit| {
                let view = s.stats(&unit.id);
                view.max_health - view.health
            })
            .sum();
        units + starting_health_of(s.state(), P2) - hero_of(s.state(), P2).health
    }

    #[test]
    fn r7776004_base_none_casts_the_chosen_spell_once_a_turn() {
        let mut s = infused(false, "None", 30);
        s.end_turn();
        s.end_turn();
        s.activate(ID, json!({ "modes": ["Rupture Cascade"] }));
        assert_eq!(enemy_damage(&s), 4, "2 to each of two Units");
        s.expect_refused(|s| s.activate(ID, json!({ "modes": ["Halcyon Missiles"] })));
    }

    #[test]
    fn r7776004_base_40_percent_casts_both_once_a_turn() {
        let mut s = infused(false, "40%", 30);
        s.end_turn();
        s.end_turn();
        s.activate(ID, json!({}));
        assert_eq!(enemy_damage(&s), 4 + 3);
        s.expect_refused(|s| s.activate(ID, json!({})));
    }

    #[test]
    fn r7776004_radiant_casts_radiant_spells() {
        let mut s = infused(true, "40%", 30);
        s.end_turn();
        s.end_turn();
        s.activate(ID, json!({}));
        assert_eq!(enemy_damage(&s), 8 + 6);
    }

    #[test]
    fn r7776003_all_activates_twice_a_turn() {
        let mut s = scenario(json!({
            "p1": { "field": [ID], "hand": [FILLER], "library": filler(4) },
            "p2": { "field": [BIG, BIG], "hand": [FILLER], "library": filler(4) },
        }));
        s.card_mut(ID).memory.insert(INFUSION.to_string(), json!(ALL));
        s.activate(ID, json!({}));
        s.activate(ID, json!({}));
        assert_eq!(enemy_damage(&s), 2 * (4 + 3));
        s.expect_refused(|s| s.activate(ID, json!({})));
    }

    #[test]
    fn r7776003_radiant_40_percent_is_immune_to_spells_and_none_is_not() {
        for (mode, immune) in [("None", false), ("40%", true)] {
            let s = infused(true, mode, 30);
            let view = s.stats(ID);
            assert_eq!(view.keywords.contains(&Keyword::ImmuneToSpells), immune, "{mode}");
            assert!(view.keywords.contains(&Keyword::CantAttack));
        }
    }

    #[test]
    fn r7776004_radiant_none_casts_the_chosen_radiant_spell_once_a_turn() {
        let mut s = infused(true, "None", 30);
        s.end_turn();
        s.end_turn();
        s.activate(ID, json!({ "modes": ["Rupture Cascade"] }));
        assert_eq!(enemy_damage(&s), 8, "a Radiant Cascade: 4 to each of two Units");
        s.expect_refused(|s| s.activate(ID, json!({ "modes": ["Halcyon Missiles"] })));
    }

    #[test]
    fn r7776003_radiant_all_activates_twice_a_turn() {
        // Two Radiant casts of both: 2 × (4 + 4) and 2 × 6 missiles, 40 Health each so none dies.
        let tough = "stand-in (1) 1/40";
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": ID, "radiant": true }], "hand": [FILLER], "library": filler(4) },
            "p2": { "field": [tough, tough], "hand": [FILLER], "library": filler(4) },
        }));
        s.card_mut(ID).memory.insert(INFUSION.to_string(), json!(ALL));
        s.activate(ID, json!({}));
        s.activate(ID, json!({}));
        assert_eq!(enemy_damage(&s), 2 * (8 + 6));
        s.expect_refused(|s| s.activate(ID, json!({})));
    }

    #[test]
    fn r7776003_a_crystal_summoned_at_40_percent_takes_the_level_and_loses_no_health() {
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "library": filler(4) },
            "p2": idle(),
        }));
        let health = hero_of(s.state(), P1).health;
        run_as(&mut s, summon_crystal_at(HALF, false), P1);
        let view = s.stats(ID);
        assert_eq!((view.attack, view.max_health, armor_of(&view)), (5, 16, 0));
        assert_eq!(s.card(ID).memory.get(INFUSION), Some(&json!(HALF)));
        assert_eq!(hero_of(s.state(), P1).health, health);
    }

    #[test]
    fn r9131011_the_levels_are_none_half_and_all_and_the_kept_script_has_the_old_four() {
        fn offered(s: &Scenario) -> Vec<String> {
            let mut modes: Vec<String> = plays_in(s.state(), P1, &s.card(ID).id)
                .into_iter()
                .filter_map(|action| match action {
                    ActionBody::Play { modes, .. } => modes?.into_iter().next(),
                    _ => None,
                })
                .collect();
            modes.sort();
            modes.dedup();
            modes
        }
        for radiant in [false, true] {
            assert_eq!(offered(&crystal(radiant, 30)), ["40%", "All", "None"]);
        }
        crate::under_kept_as(ID, script_before_9131(), printed_4, || {
            assert_eq!(offered(&crystal(false, 30)), ["40%", "80%", "All", "None"]);
            let s = infused(false, "80%", 30);
            let view = s.stats(ID);
            assert_eq!((view.attack, view.max_health, armor_of(&view)), (6, 14, 6));
        });
    }
}
