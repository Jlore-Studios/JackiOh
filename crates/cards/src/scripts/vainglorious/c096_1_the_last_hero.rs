//! SPEC §8.16 VG #96.1 The Last Hero (R5865020, R5865403, R7760030, R7781010, R7781012, R7781013, R1842000,
//! R1873003, R8486000, R8513000, R4353000). The exiles come before `heroic_option_effects`; Mighty by `emptyDeck`, Radiant `always`.
//! Both faces summon and add base cards: the Radiant text names no Radiant card (R8486000). Through the version
//! before #8486 the Radiant face made Radiant ones; `script_before_8486` keeps that for those versions' replays
//! (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-096-1";

const VERDANT_ARIA: &str = "verdantAria";
const STARLIGHT_SONATA: &str = "starlightSonata";
const IRON_REQUIEM: &str = "ironRequiem";
const STATIC_LULLABY: &str = "staticLullaby";
const OPTIONS: [&str; 4] = [VERDANT_ARIA, STARLIGHT_SONATA, IRON_REQUIEM, STATIC_LULLABY];

const JADE_BEAUTY: &str = "meditative-039-5";
const MELTDOWN: &str = "stinkyscape-t-meltdown-layer";
const PROPAGATION: &str = "stinkyscape-t-propagation-layer";
const SHIELD: &str = "stinkyscape-t-shield-layer";
const TOXOPID: &str = "stinkyscapeplus-121";
const LULLABY_CARDS: i32 = 3;

fn toxopid_of(ctx: &EffectContext<'_>) -> Vec<String> {
    summoned_so_far(ctx)
        .into_iter()
        .filter(|id| find_instance(&*ctx.state, id).is_some_and(|card| identity_of(&card.def_id) == TOXOPID))
        .take(1)
        .collect()
}

fn option(option: &str, lullaby_cards: i32) -> Vec<Effect> {
    match option {
        VERDANT_ARIA => vec![summon(SummonArgs {
            def_id: Some(JADE_BEAUTY.to_string()),
            ..SummonArgs::default()
        })],
        STARLIGHT_SONATA => vec![summon_pile(json_as(json!({
            "defIds": [MELTDOWN, PROPAGATION, SHIELD],
        })))],
        IRON_REQUIEM => vec![
            summon(SummonArgs {
                def_id: Some(TOXOPID.to_string()),
                ..SummonArgs::default()
            }),
            for_each_card(ForEachCardArgs {
                cards: Arc::new(|ctx: &mut EffectContext<'_>| toxopid_of(ctx)),
                each: Arc::new(|instance_id: &str| {
                    trigger_cry(json_as(json!({ "instanceId": instance_id })))
                }),
            }),
        ],
        STATIC_LULLABY => (0..lullaby_cards)
            .map(|_| add_random_from_catalog(json_as(json!({ "query": crate::query::terminus_tokens() }))))
            .collect(),
        _ => vec![],
    }
}

fn cry(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let mut effects = vec![
        exile_matching(json_as(json!({ "zones": ["hand", "library", "graveyard"] }))),
        exile_all_piles(json_as(
            json!({ "side": "self", "rows": ["units", "backrow"], "excludeSelf": true }),
        )),
    ];
    let lullaby_cards = param_or(&*ctx, "tokens", LULLABY_CARDS);
    effects.extend(heroic_option_effects(ctx, &OPTIONS, |picked| option(picked, lullaby_cards)));
    effects
}

fn face(radiant: bool) -> Script {
    let terms = if radiant {
        json!({ "always": true })
    } else {
        json!({ "emptyDeck": true })
    };
    Script {
        modes: vec![heroic_modes(&OPTIONS)],
        static_flags: Some(json_as(json!({ "mighty": terms }))),
        cry: Some(hook(cry)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

/// R767000: through the version before #8486 the Radiant face summoned and added Radiant cards.
mod before_8486 {
    use super::*;

    fn option(option: &str, radiant: bool, lullaby_cards: i32) -> Vec<Effect> {
        match option {
            VERDANT_ARIA => vec![summon(SummonArgs {
                def_id: Some(JADE_BEAUTY.to_string()),
                radiant: Some(radiant),
                ..SummonArgs::default()
            })],
            STARLIGHT_SONATA => vec![summon_pile(json_as(json!({
                "defIds": [MELTDOWN, PROPAGATION, SHIELD],
                "radiant": radiant,
            })))],
            IRON_REQUIEM => vec![
                summon(SummonArgs {
                    def_id: Some(TOXOPID.to_string()),
                    radiant: Some(radiant),
                    ..SummonArgs::default()
                }),
                for_each_card(ForEachCardArgs {
                    cards: Arc::new(|ctx: &mut EffectContext<'_>| toxopid_of(ctx)),
                    each: Arc::new(|instance_id: &str| {
                        trigger_cry(json_as(json!({ "instanceId": instance_id })))
                    }),
                }),
            ],
            STATIC_LULLABY => (0..lullaby_cards)
                .map(|_| {
                    add_random_from_catalog(json_as(json!({
                        "query": crate::query::terminus_tokens(),
                        "radiant": radiant,
                    })))
                })
                .collect(),
            _ => vec![],
        }
    }

    fn cry(ctx: &mut EffectContext<'_>, radiant: bool, declared: bool) -> Vec<Effect> {
        let mut effects = vec![
            exile_matching(json_as(json!({ "zones": ["hand", "library", "graveyard"] }))),
            exile_all_piles(json_as(
                json!({ "side": "self", "rows": ["units", "backrow"], "excludeSelf": true }),
            )),
        ];
        let lullaby_cards = if declared {
            param_or(&*ctx, "tokens", LULLABY_CARDS)
        } else {
            LULLABY_CARDS
        };
        effects.extend(heroic_option_effects(ctx, &OPTIONS, |picked| {
            option(picked, radiant, lullaby_cards)
        }));
        effects
    }

    /// `declared`: the version declares the `tokens` number (it does from v0.9.1; R767000, a kept script
    /// reads only the numbers its version declares).
    pub(super) fn face(radiant: bool, declared: bool) -> Script {
        Script {
            cry: Some(hook(move |ctx| cry(ctx, radiant, declared))),
            ..super::face(radiant)
        }
    }
}

/// R767000, R8513000.
pub fn script_before_8486() -> CardScripts {
    optional_mighty(CardScripts {
        base: before_8486::face(false, true),
        radiant: before_8486::face(true, true),
    })
}

/// R767000: `script_before_8486` for the versions before #8454 declared `tokens` (through v0.9.0b), which
/// add the printed 3.
pub fn script_v0_9_0b() -> CardScripts {
    optional_mighty(CardScripts {
        base: before_8486::face(false, false),
        radiant: before_8486::face(true, false),
    })
}

/// R767000, R8513000.
pub fn script_before_8513() -> CardScripts {
    optional_mighty(script())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 3/3";

    fn hero(radiant: bool, option: &str) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "field": [BODY],
                "backrow": ["stand-in (1) Trap"],
                "graveyard": [FILLER],
                "library": filler(4),
                "mana": 10,
            },
            "p2": { "field": [BODY], "library": filler(4) },
        }));
        s.play(ID, json!({ "modes": [option] }));
        s
    }

    fn my_units(s: &Scenario) -> Vec<String> {
        (1..=UNIT_ZONES)
            .filter_map(|lane| s.unit(P1, lane))
            .map(|card| card.def_id)
            .collect()
    }

    #[test]
    fn r7781013_its_cry_exiles_its_controllers_hand_deck_graveyard_and_board_first() {
        let mut s = hero(false, VERDANT_ARIA);
        assert!(s.hand(P1).is_empty());
        assert!(s.pile(P1, "library").is_empty());
        assert!(s.pile(P1, "graveyard").is_empty());
        assert!(
            !my_units(&s).iter().any(|id| id.starts_with("stand-in")),
            "its other Units exiled"
        );
        assert!(
            (1..=UNIT_ZONES).all(|lane| s.backrow(P1, lane).is_none()),
            "its backrow exiled"
        );
        assert!(s.unit(P2, 1).is_some(), "the enemy's board stays");
        s.expect_in_zone(ID, "field");
    }

    #[test]
    fn r7781013_verdant_aria_summons_the_jade_beauty() {
        let s = hero(false, VERDANT_ARIA);
        assert!(my_units(&s).iter().any(|id| id == JADE_BEAUTY));
    }

    #[test]
    fn r1842000_starlight_sonata_summons_the_drone_battleship() {
        let s = hero(false, STARLIGHT_SONATA);
        assert!(
            my_units(&s).iter().any(|id| id == SHIELD),
            "the Shield Layer tops the pile"
        );
    }

    #[test]
    fn r1873003_iron_requiem_summons_the_toxopid() {
        let s = hero(false, IRON_REQUIEM);
        assert!(my_units(&s).iter().any(|id| id == TOXOPID));
    }

    /// Stinkyscape+ #121.1 Toxopid Leg, which only the Toxopid's Cry summons.
    const TOXOPID_LEG: &str = "stinkyscapeplus-121-1";

    #[test]
    fn r1873003_iron_requiem_triggers_the_toxopids_cry() {
        let s = hero(false, IRON_REQUIEM);
        let summoned = collect_events!(s.events(), GameEvent::Summoned { def_id, .. } => def_id.clone());
        let toxopid = summoned.iter().position(|id| id == TOXOPID).expect("the Toxopid summoned");
        assert!(
            summoned[toxopid..].iter().any(|id| id == TOXOPID_LEG),
            "its Cry ran and summoned its Legs: {summoned:?}"
        );
    }

    #[test]
    fn r7781012_static_lullaby_adds_three_terminus_tokens() {
        let s = hero(false, STATIC_LULLABY);
        let hand = s.hand(P1);
        assert_eq!(hand.len(), 3);
        let pool = crate::query::pool_ids(&crate::query::terminus_tokens());
        assert!(hand.iter().all(|card| pool.contains(&card.def_id)));
    }

    #[test]
    fn r7760030_base_mighty_once_its_deck_is_empty() {
        let s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "library": [], "mana": 10 },
            "p2": { "library": filler(4) },
        }));
        assert!(is_mighty(s.state(), &s.card(ID).clone()));
        let s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "library": filler(2), "mana": 10 },
            "p2": { "library": filler(4) },
        }));
        assert!(!is_mighty(s.state(), &s.card(ID).clone()));
    }

    #[test]
    fn r7760030_radiant_always_mighty_and_runs_every_option() {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": true }], "library": filler(2), "mana": 10 },
            "p2": { "library": filler(4) },
        }));
        assert!(is_mighty(s.state(), &s.card(ID).clone()));
        s.play(ID, json!({ "embiggen": true, "modes": [MIGHTY] }));
        let units = my_units(&s);
        assert!(units.iter().any(|id| id == JADE_BEAUTY));
        assert!(units.iter().any(|id| id == TOXOPID));
        assert_eq!(s.hand(P1).len(), 3, "Static Lullaby's three");
    }

    #[test]
    fn r8513000_an_empty_deck_or_always_plays_only_mighty() {
        for (radiant, library) in [(false, json!([])), (true, json!(filler(2)))] {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": library, "mana": 10 },
                "p2": { "library": filler(4) },
            }));
            let id = s.card(ID).id.clone();
            assert_eq!(embiggens_in(s.state(), P1, &id), vec![true], "radiant {radiant}");
            s.expect_refused_with(|s| s.play(id.as_str(), json!({ "modes": [VERDANT_ARIA] })), "is played Mighty now");
            s.play(id.as_str(), json!({ "embiggen": true, "modes": [MIGHTY] }));
            assert!(my_units(&s).iter().any(|def_id| def_id == TOXOPID), "radiant {radiant}: every option");
        }
        let s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "library": filler(2), "mana": 10 },
            "p2": { "library": filler(4) },
        }));
        assert_eq!(embiggens_in(s.state(), P1, &s.card(ID).id), vec![false], "a deck left: the normal plays");
    }

    #[test]
    fn r8513000_the_script_kept_for_before_8513_offers_the_choice() {
        for kept in [script_before_8513(), script_before_8486(), script_v0_9_0b()] {
            crate::under_kept(ID, kept, || {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": ID, "radiant": true }], "library": filler(2), "mana": 10 },
                    "p2": { "library": filler(4) },
                }));
                let id = s.card(ID).id.clone();
                assert_eq!(embiggens_in(s.state(), P1, &id), vec![false, true]);
                s.play(id.as_str(), json!({ "modes": [VERDANT_ARIA] }));
                assert!(my_units(&s).iter().any(|def_id| def_id == JADE_BEAUTY));
            });
        }
    }

    /// Every Radiant The Last Hero option played at once (Always Mighty), its controller's cards after it.
    fn radiant_mighty() -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": true }], "library": filler(2), "mana": 10 },
            "p2": { "library": filler(4) },
        }));
        s.play(ID, json!({ "embiggen": true, "modes": [MIGHTY] }));
        s
    }

    fn radiant_of(s: &Scenario, def_id: &str) -> Vec<bool> {
        // A pile holds its covered cards too (the Drone Battleship's layers).
        let cards: Vec<_> = s
            .state()
            .players
            .p1
            .units
            .iter()
            .flatten()
            .flatten()
            .filter(|card| card.def_id == def_id)
            .map(|card| card.radiant)
            .collect();
        assert!(!cards.is_empty(), "{def_id} stands");
        cards
    }

    #[test]
    fn r8486000_a_radiant_last_hero_summons_and_adds_plain_cards() {
        crate::register_all();
        let s = radiant_mighty();
        let hero = s.card(ID).clone();
        assert!(hero.radiant, "it is the Radiant face");
        assert!(is_mighty(s.state(), &hero));
        let stats = jackioh_engine::layers::stats_with_buffs(s.state(), &hero);
        assert_eq!((stats.attack, stats.max_health), (20, 20), "twice the plain card's 10/10");
        for def_id in [JADE_BEAUTY, MELTDOWN, PROPAGATION, SHIELD, TOXOPID] {
            assert!(
                radiant_of(&s, def_id).iter().all(|radiant| !radiant),
                "{def_id} is the base card"
            );
        }
        let hand = s.hand(P1);
        assert_eq!(hand.len(), 3, "Static Lullaby's three");
        assert!(hand.iter().all(|card| !card.radiant), "its Terminus tokens are base");
        let summoned = collect_events!(s.events(), GameEvent::Summoned { def_id, .. } => def_id.clone());
        assert!(summoned.iter().any(|id| id == TOXOPID_LEG), "the Toxopid's Cry still ran: {summoned:?}");
    }

    /// R767000: through the version before #8486 the Radiant face's summons and cards were Radiant.
    #[test]
    fn r767000_a_game_on_the_version_before_8486_still_makes_radiant_cards() {
        crate::under_kept(ID, script_before_8486(), || {
            let s = radiant_mighty();
            for def_id in [JADE_BEAUTY, MELTDOWN, PROPAGATION, SHIELD, TOXOPID] {
                assert!(radiant_of(&s, def_id).iter().all(|radiant| *radiant), "{def_id} is Radiant");
            }
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 3);
            assert!(hand.iter().all(|card| card.radiant));
        });
    }

    /// R767000: through v0.9.0b, before `tokens` was declared, the same Radiant cards and the printed three.
    #[test]
    fn r767000_a_game_through_v0_9_0b_still_makes_three_radiant_cards() {
        crate::under_kept(ID, script_v0_9_0b(), || {
            let s = radiant_mighty();
            assert!(radiant_of(&s, JADE_BEAUTY).iter().all(|radiant| *radiant));
            let hand = s.hand(P1);
            assert_eq!(hand.len(), LULLABY_CARDS as usize);
            assert!(hand.iter().all(|card| card.radiant));
        });
    }
}
