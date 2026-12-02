//! SPEC §8.12 S+ #4 Profe Yates (R1420, R3535000, R4440003).
//! Tribute 1 (§6.3; `play_choices.rs` validates it). The Cry is one `summon_random` non-token Trap,
//! face down in the leftmost open backrow zone (R3567001); the Death `shuffle_into`s the Prime (a full
//! deck takes none, R80). The exile Yates lost is the Prime's text (R4440004), built here by
//! `exile_then` and `exile_traps`, which the kept script shares.
//! Kept for replays (R767000): `script_v0_6_9n` is the Prime's text as Yates's own (a (4) 6/6 Cry,
//! R81, R3996000, R4154100, R33, R90); `script_v0_6_7k` a 7/7 whose Cry summoned two Traps;
//! `script_v0_6_6h` an any-permanent exile plus three Activates (R3996000, R1751000, R3567003,
//! R3567004, R3567002); `script_v0_6_5b` the named exile (`exile_named`, R3567000) and one remembered
//! Activate (R3567002).
//!
//! *{Spawn voiceline: Every pack needs an alpha I don't see anyone else stepping up}*
//! *{Attack voiceline: a mouse once bit my sister}*
//! *{Death voiceline: I will not see the Northern Lights again}*

use jackioh_engine::preview::is_face_down;
use jackioh_engine::prelude::*;

use crate::query::TRAP_TYPES;

pub const ID: &str = "stinkyscapeplus-004";

const PRIME: &str = "stinkyscapeplus-004-1";
/// §6.3 Tribute 1: a Unit, or a Sheep Token worth 2 (§3.2).
const TRIBUTE_COST: i32 = 1;
const TRAPS: i32 = 1;
const PRIMES: i32 = 1;
const MOUSE: &str = "MOUSE";
const MOUSE_CHECK: &str = "mouse";
const OVERWHELM: &str = "overwhelm";
const WOLFS_MAW: &str = "wolfsMaw";
const IRON_MANDATE: &str = "ironMandate";
/// Through v0.6.5b: the Cry's remembered Activate (R78).
const CHOSEN_KEY: &str = "yatesActivate";
/// Through v0.6.6h: §6.2 Activate N, the literal (`ActivationUses` has no param).
const OVERWHELM_USES: i32 = 1;
const WOLFS_MAW_USES: i32 = 3;
const IRON_MANDATE_USES: i32 = 1;
const EXILE_BASE_TRAPS: i32 = 1;
const EXILE_RADIANT_TRAPS: i32 = 3;
const BASE_TRAPS_V0_6_7K: i32 = 2;
const LANE_REACH: i32 = 1;
const FLYING: &str = "flying";

fn overwhelm_cards(ctx: &mut EffectContext<'_>) -> Vec<String> {
    let state: &GameState = &*ctx.state;
    let Some(lane) = ctx
        .self_
        .as_ref()
        .and_then(|me| slot_of(state, me))
        .map(|slot| slot.lane)
    else {
        return Vec::new();
    };
    [ctx.controller, opponent_of(ctx.controller)]
        .into_iter()
        .flat_map(|player| active_units_of(state, player))
        .filter(|unit| slot_of(state, unit).is_some_and(|slot| (slot.lane - lane).abs() <= LANE_REACH))
        .map(|unit| unit.id.clone())
        .collect()
}

fn chosen(mode: &'static str, chosen_only: bool) -> Option<HasHook> {
    chosen_only.then(|| read_hook(move |args| args.self_.memory.get(CHOSEN_KEY).and_then(Value::as_str) == Some(mode)))
}

fn overwhelm_ability(chosen_only: bool) -> ActivationDecl {
    ActivationDecl {
        id: OVERWHELM.to_string(),
        label: "Overwhelm".to_string(),
        uses: ActivationUses::Count(OVERWHELM_USES),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: chosen(OVERWHELM, chosen_only),
        run: hook(|_ctx| {
            vec![for_each_card(ForEachCardArgs {
                cards: Arc::new(overwhelm_cards),
                each: Arc::new(|instance_id: &str| {
                    freeze(FreezeArgs {
                        target: TargetSpec::Instance {
                            instance_id: instance_id.to_string(),
                        },
                        forever: None,
                    })
                }),
            })]
        }),
    }
}

fn wolfs_maw_ability(chosen_only: bool) -> ActivationDecl {
    let mut target = TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"], "check": FLYING }));
    target.required = Some(true);
    ActivationDecl {
        id: WOLFS_MAW.to_string(),
        label: "Wolf's Maw".to_string(),
        uses: ActivationUses::Count(WOLFS_MAW_USES),
        cost: None,
        targets: vec![target],
        modes: vec![],
        can_activate: None,
        has: chosen(WOLFS_MAW, chosen_only),
        run: hook(|ctx| {
            vec![
                lose_keyword(LoseKeywordArgs {
                    target: TargetSpec::Chosen { index: None },
                    kind: KeywordKind::Flying,
                }),
                damage(json_as(json!({
                    "to": { "of": "chosen" },
                    "amount": param(&*ctx, "damage"),
                }))),
            ]
        }),
    }
}

fn iron_mandate_ability(chosen_only: bool) -> ActivationDecl {
    let mut target = TargetDecl::target(
        1,
        1,
        json!({ "side": "ally", "of": ["unit"], "excludeSelf": true }),
    );
    target.required = Some(true);
    ActivationDecl {
        id: IRON_MANDATE.to_string(),
        label: "Iron Mandate".to_string(),
        uses: ActivationUses::Count(IRON_MANDATE_USES),
        cost: None,
        targets: vec![target],
        modes: vec![],
        can_activate: None,
        has: chosen(IRON_MANDATE, chosen_only),
        run: hook(|ctx| {
            let Some(me) = ctx.self_.as_ref().map(|me| me.id.clone()) else {
                return Vec::new();
            };
            let Some(Selection::Instance { instance_id: target }) = ctx.targets.first().cloned() else {
                return Vec::new();
            };
            vec![fuse_cards(FuseCardsArgs {
                instance_ids: Some(vec![me]),
                target_instance_id: Some(target),
                ..FuseCardsArgs::default()
            })]
        }),
    }
}

fn summon_traps(count: i32, radiant_traps: bool) -> Vec<Effect> {
    (0..count)
        .map(|_| {
            let mut summon = json!({ "query": { "type": TRAP_TYPES }, "player": "self" });
            if radiant_traps {
                summon["radiant"] = json!(true);
            }
            summon_random(json_as(summon))
        })
        .collect()
}

/// R3567001, R4440004: the traps after the exile, none Radiant; Yates's through v0.6.9n, the Prime's now.
pub(crate) fn exile_traps(radiant: bool) -> Vec<Effect> {
    summon_traps(if radiant { EXILE_RADIANT_TRAPS } else { EXILE_BASE_TRAPS }, false)
}

fn traps_v0_6_7k(radiant: bool) -> Vec<Effect> {
    if radiant {
        summon_traps(EXILE_RADIANT_TRAPS, true)
    } else {
        summon_traps(BASE_TRAPS_V0_6_7K, false)
    }
}

fn flying_check() -> IndexMap<&'static str, TargetCheck> {
    IndexMap::from([(
        FLYING,
        target_check(|args| {
            args.candidate
                .is_some_and(|c| unit_has(args.state, c, KeywordKind::Flying))
        }),
    )])
}

/// R4154100: a permanent the Cry may exile: face-up (R33), not CN, its name and worn-face text
/// (declared numbers filled in) holding every letter of `MOUSE` in either case.
fn holds_mouse(state: &GameState, card: &CardInstance) -> bool {
    if is_face_down(state, card) || tags_of(state, card).contains(&Tag::Cn) {
        return false;
    }
    let def = def_of(Some(state), &card.def_id);
    let face = if card.radiant { FaceKind::Radiant } else { FaceKind::Base };
    let words = format!("{} {}", def.name, fill_params(def, face, None)).to_lowercase();
    MOUSE.chars().all(|letter| words.contains(letter.to_ascii_lowercase()))
}

/// R4154100: the exile, then the traps (`exile_traps`; `summon` for v0.6.7k's), no Activate; the
/// Prime's script builds its faces here (R4440004).
pub(crate) fn exile_then(radiant: bool, summon: fn(bool) -> Vec<Effect>) -> Script {
    Script {
        // Either side, as TG #26's "Exile a permanent" (R81), that `holds_mouse` admits.
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "any", "of": ["unit", "backrow"], "check": MOUSE_CHECK }),
        )],
        cry: Some(hook(move |_ctx| {
            let mut effects = vec![exile(json_as(json!({ "target": { "of": "chosen" } })))];
            effects.extend(summon(radiant));
            effects
        })),
        target_checks: IndexMap::from([(
            MOUSE_CHECK,
            target_check(|args| args.candidate.is_some_and(|card| holds_mouse(args.state, card))),
        )]),
        ..Script::default()
    }
}

fn yates_v0_6_6h(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "backrow"] }))],
        cry: Some(hook(move |_ctx| {
            let mut effects = vec![exile(json_as(json!({ "target": { "of": "chosen" } })))];
            effects.extend(traps_v0_6_7k(radiant));
            effects
        })),
        activations: vec![
            overwhelm_ability(false),
            wolfs_maw_ability(false),
            iron_mandate_ability(false),
        ],
        target_checks: flying_check(),
        ..Script::default()
    }
}

fn yates_v0_6_5b(radiant: bool) -> Script {
    Script {
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: vec![
                OVERWHELM.to_string(),
                WOLFS_MAW.to_string(),
                IRON_MANDATE.to_string(),
            ],
        }],
        cry: Some(hook(move |ctx| {
            let mut effects = vec![exile_named(ExileNamedArgs {
                letters: MOUSE.to_string(),
                spare_tags: vec![Tag::Cn],
            })];
            effects.extend(traps_v0_6_7k(radiant));
            if let Some(mode) = ctx.modes.first().cloned() {
                effects.push(remember(RememberArgs {
                    key: CHOSEN_KEY.to_string(),
                    value: json!(mode),
                }));
            }
            effects
        })),
        activations: vec![
            overwhelm_ability(true),
            wolfs_maw_ability(true),
            iron_mandate_ability(true),
        ],
        target_checks: flying_check(),
        ..Script::default()
    }
}

fn yates(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTE_COST),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |_ctx| summon_traps(TRAPS, radiant))),
        death: Some(hook(move |_ctx| {
            vec![shuffle_into(json_as(json!({
                "defId": PRIME,
                "count": PRIMES,
                "radiant": radiant,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: yates(false),
        radiant: yates(true),
    }
}

/// R767000: v0.6.7k to v0.6.9n replays; `KEPT_SCRIPTS` folds them.
pub fn script_v0_6_9n() -> CardScripts {
    CardScripts {
        base: exile_then(false, exile_traps),
        radiant: exile_then(true, exile_traps),
    }
}

/// R767000: v0.6.6h to v0.6.7k replays; `KEPT_SCRIPTS` folds them.
pub fn script_v0_6_7k() -> CardScripts {
    CardScripts {
        base: exile_then(false, traps_v0_6_7k),
        radiant: exile_then(true, traps_v0_6_7k),
    }
}

/// R767000: v0.6.5b to v0.6.6h replays; `KEPT_SCRIPTS` folds them.
pub fn script_v0_6_6h() -> CardScripts {
    CardScripts {
        base: yates_v0_6_6h(false),
        radiant: yates_v0_6_6h(true),
    }
}

/// R767000: through v0.6.5b replays; `KEPT_SCRIPTS` folds them.
pub fn script_v0_6_5b() -> CardScripts {
    CardScripts {
        base: yates_v0_6_5b(false),
        radiant: yates_v0_6_5b(true),
    }
}

// S+ #4 Profe Yates — SPEC §8.12 row 4 (R4440003; R4154100, R3996000, R3567000–R3567004, R767000).
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::subsystems::activate::activate_actions_for;
    use jackioh_engine::subsystems::ai_policy::policy_actions;
    use jackioh_engine::testkit::*;

    use crate::{filler, give_flying, scenario};

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const TYLANNT: &str = "stinkyscape-006"; // Tylannt
    const RAPID: &str = "classic-026"; // Rapid Draw
    const STOCKPILE: &str = "core-005"; // Stockpile
    const PEPTIDES: &str = "meditative-036"; // CN Peptides
    const MANA_WELL: &str = "core-006"; // Mana Well
    const SHEEPISH: &str = "core-041"; // Sheepish
    const MUSHROOM: &str = "classicplus-020"; // Mushroom Power
    /// R82: a Spell always affordable, so a turn with it in hand never ends by itself.
    const ANCHOR: &str = "core-010"; // Rapid Replenish
    const HIT_JOB: &str = "core-016"; // Hit Job: the removal

    const MODES: [&str; 3] = [OVERWHELM, WOLFS_MAW, IRON_MANDATE];

    fn abilities(s: &Scenario, id: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for ability in activate_actions_for(s.state(), P1, s.card(id))
            .into_iter()
            .filter_map(|action| action.ability)
        {
            if !out.contains(&ability) {
                out.push(ability);
            }
        }
        out
    }

    fn backrow_count(s: &Scenario, player: PlayerId) -> usize {
        s.state().players[player].backrow.iter().flatten().count()
    }

    fn exile_count(s: &Scenario, player: PlayerId) -> usize {
        s.pile(player, "exile").len()
    }

    fn unplayed(seed: &str, radiant: bool) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "mana": 10,
                "hand": [{ "def": ID, "radiant": radiant }, RAPID, STOCKPILE],
                "field": [{ "def": TYLANNT, "lane": 2 }],
                "library": filler(4),
            },
            "p2": {
                "hand": [RAPID, STOCKPILE, PEPTIDES],
                "field": [{ "def": TYLANNT, "lane": 4 }],
                "backrow": [{ "def": MANA_WELL, "lane": 1 }],
                "library": filler(4),
            },
        }))
    }

    fn play_exiling_their_backrow(s: &mut Scenario, zone: i32) {
        let well = s.backrow(P2, 1).expect("p2's backrow card").id;
        s.play(ID, json!({ "zone": zone, "targets": pick::id(&well) }));
    }

    fn played(seed: &str, radiant: bool) -> Scenario {
        let mut s = unplayed(seed, radiant);
        play_exiling_their_backrow(&mut s, 1);
        s
    }

    fn sets_traps(s: &Scenario, count: usize, radiant_traps: bool) {
        let traps: Vec<CardInstance> = s.state().players[P1].backrow.iter().flatten().cloned().collect();
        assert_eq!(traps.len(), count);
        for trap in &traps {
            assert!(trap.face_up != Some(true), "face down");
            assert_eq!(trap.radiant, radiant_traps, "{}", trap.def_id);
            assert!(
                matches!(
                    crate::card_def(&trap.def_id).type_,
                    CardType::Trap | CardType::FieldTrap
                ),
                "a Trap"
            );
        }
    }

    fn tributing(seed: &str, radiant: bool) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "mana": 10,
                "hand": [{ "def": ID, "radiant": radiant }, ANCHOR],
                "field": [{ "def": TYLANNT, "lane": 2 }],
                "library": filler(4),
            },
            "p2": {
                "field": [{ "def": MUSHROOM, "lane": 4 }],
                "library": filler(4),
            },
        }))
    }

    fn tributed(seed: &str, radiant: bool) -> Scenario {
        let mut s = tributing(seed, radiant);
        let tylannt = s.unit_at(P1, 2).id;
        s.play(ID, json!({ "zone": 1, "tributes": [tylannt.as_str()] }));
        s
    }

    fn standing(seed: &str, radiant: bool, library: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "mana": 10,
                "hand": [HIT_JOB, ANCHOR],
                "field": [{ "def": ID, "radiant": radiant, "lane": 2 }],
                "library": library,
            },
            "p2": { "library": filler(4) },
        }))
    }

    fn primes_in_library(s: &Scenario) -> Vec<CardInstance> {
        s.pile(P1, "library")
            .into_iter()
            .filter(|card| card.def_id == PRIME)
            .collect()
    }

    mod since_issue_4440 {
        use super::*;

        #[test]
        fn r4440003_it_asks_tribute_1_on_both_faces() {
            for radiant in [false, true] {
                let mut s = tributing("s004-tribute", radiant);
                let tylannt = s.unit_at(P1, 2).id;
                s.expect_refused_with(|s| s.play(ID, json!({ "zone": 1 })), "ribute");
                s.play(ID, json!({ "zone": 1, "tributes": [tylannt.as_str()] }));
                s.expect_in_zone(tylannt.as_str(), "graveyard");
                assert!(s.unit(P1, 1).is_some_and(|unit| unit.def_id == ID), "radiant {radiant}");
            }
        }

        #[test]
        fn r4440003_its_cry_sets_one_random_trap_radiant_on_the_radiant_face() {
            sets_traps(&tributed("s004-trap", false), TRAPS as usize, false);
            sets_traps(&tributed("s004-trap-radiant", true), TRAPS as usize, true);
        }

        #[test]
        fn r4440003_it_exiles_nothing_and_names_no_target() {
            for radiant in [false, true] {
                let s = tributing("s004-no-exile", radiant);
                for play in nonempty(s.plays_of(ID), "Yates's plays") {
                    let ActionBody::Play { targets, .. } = &play else {
                        unreachable!()
                    };
                    assert!(targets.as_ref().is_none_or(Vec::is_empty), "{play:?}");
                }
                let s = tributed("s004-no-exile", radiant);
                assert_eq!(exile_count(&s, P1) + exile_count(&s, P2), 0, "radiant {radiant}");
                assert!(s.unit(P2, 4).is_some_and(|unit| unit.def_id == MUSHROOM));
                assert!(script().base.activations.is_empty() && script().radiant.activations.is_empty());
            }
        }

        #[test]
        fn r4440003_its_death_shuffles_a_profe_yates_prime_into_its_deck_radiant_on_the_radiant_face() {
            for radiant in [false, true] {
                let mut s = standing("s004-death", radiant, filler(4));
                let yates = s.unit_at(P1, 2).id;
                let library = s.pile(P1, "library").len();
                s.play(HIT_JOB, json!({ "targets": pick::id(&yates) }));
                s.expect_in_zone(yates.as_str(), "graveyard");
                let primes = primes_in_library(&s);
                assert_eq!(primes.len(), PRIMES as usize, "radiant {radiant}");
                assert_eq!(primes[0].radiant, radiant);
                assert_eq!(s.pile(P1, "library").len(), library + 1);
            }
        }

        #[test]
        fn r80_r4440003_a_full_deck_takes_no_prime() {
            let mut s = standing("s004-death-full", false, filler(LIBRARY_CAP as usize));
            let yates = s.unit_at(P1, 2).id;
            s.play(HIT_JOB, json!({ "targets": pick::id(&yates) }));
            s.expect_in_zone(yates.as_str(), "graveyard");
            assert_eq!(s.pile(P1, "library").len(), LIBRARY_CAP as usize, "the cap holds");
            assert!(primes_in_library(&s).is_empty());
        }

        #[test]
        fn it_is_a_3_7_and_radiant_6_14() {
            for (radiant, attack, health) in [(false, 3, 7), (true, 6, 14)] {
                let mut s = tributed("s004-stats", radiant);
                let yates = s.unit_at(P1, 1).id;
                s.expect_stats(&yates, json!({ "attack": attack, "health": health }));
            }
        }
    }

    fn v0_6_9n_def(def: &mut CardDef) {
        def.cost = CardCost::Fixed(4);
        def.base.attack = Some(6);
        def.base.health = Some(6);
        def.radiant.attack = Some(12);
        def.radiant.health = Some(12);
    }

    /// R767000: kept for the replays v0.6.7k to v0.6.9n (R4440004; the Prime's tests prove the exile).
    mod v0_6_9n {
        use super::*;

        fn kept<T>(run: impl FnOnce() -> T) -> T {
            crate::under_kept_as(ID, script_v0_6_9n(), v0_6_9n_def, run)
        }

        #[test]
        fn r767000_r4154100_it_exiled_a_mouse_permanent_then_set_one_trap_three_on_the_radiant_face() {
            kept(|| {
                let faces = [(false, EXILE_BASE_TRAPS, 6), (true, EXILE_RADIANT_TRAPS, 12)];
                for (radiant, traps, stats) in faces {
                    // No Unit of p1's to Tribute: it asked for none.
                    let mut s = scenario(json!({
                        "seed": "s004-v0-6-9g",
                        "p1": {
                            "mana": 10,
                            "hand": [{ "def": ID, "radiant": radiant }, ANCHOR],
                            "library": filler(4),
                        },
                        "p2": { "field": [{ "def": MUSHROOM, "lane": 4 }], "library": filler(4) },
                    }));
                    let mushroom = s.unit_at(P2, 4).id;
                    s.play(ID, json!({ "zone": 1, "targets": pick::id(&mushroom) }));
                    s.expect_in_zone(mushroom.as_str(), "exile");
                    sets_traps(&s, traps as usize, false);
                    let yates = s.unit_at(P1, 1).id;
                    s.expect_stats(&yates, json!({ "attack": stats, "health": stats }));
                }
            });
        }

        #[test]
        fn r767000_its_death_shuffled_in_no_prime() {
            kept(|| {
                let mut s = standing("s004-v0-6-9g-death", false, filler(4));
                let yates = s.unit_at(P1, 2).id;
                s.play(HIT_JOB, json!({ "targets": pick::id(&yates) }));
                s.expect_in_zone(yates.as_str(), "graveyard");
                assert!(primes_in_library(&s).is_empty());
            });
        }
    }

    /// R767000: kept for the replays v0.6.6h to v0.6.7k.
    mod v0_6_7k {
        use super::*;

        #[test]
        fn r3567001_r767000_base_set_two_traps_and_radiant_three_radiant_ones() {
            crate::under_kept_as(ID, script_v0_6_7k(), old_stats, || {
                sets_traps(&played("s004-traps", false), BASE_TRAPS_V0_6_7K as usize, false);
                sets_traps(&played("s004-traps-radiant", true), EXILE_RADIANT_TRAPS as usize, true);
                let mut s = played("s004-stats", true);
                let yates = s.unit_at(P1, 1).id;
                s.expect_stats(&yates, json!({ "attack": 14, "health": 14 }));
            });
        }
    }

    fn old_stats(def: &mut CardDef) {
        def.base.attack = Some(7);
        def.base.health = Some(7);
        def.radiant.attack = Some(14);
        def.radiant.health = Some(14);
    }

    /// R767000: kept for the replays v0.6.5b to v0.6.6h.
    mod v0_6_6h {
        use super::*;

        fn kept<T>(run: impl FnOnce() -> T) -> T {
            crate::under_kept_as(
                ID,
                script_v0_6_6h(),
                |def| {
                    def.params = serde_json::from_value(json!([
                        { "key": "damage", "base": 4, "radiant": 4, "better": "up", "step": 1, "min": 1 }
                    ]))
                    .expect("the v0.6.6h params");
                    old_stats(def);
                },
                run,
            )
        }

        #[test]
        fn r3996000_the_cry_exiles_the_declared_enemy_unit_and_nothing_else() {
            kept(|| {
                let mut s = unplayed("s004-exile-unit", false);
                let theirs = s.unit_at(P2, 4).id;
                s.play(ID, json!({ "zone": 1, "targets": pick::id(&theirs) }));
                s.expect_in_zone(theirs.as_str(), "exile");
                assert_eq!(exile_count(&s, P2), 1);
                assert_eq!(exile_count(&s, P1), 0);
                for player in [P1, P2] {
                    assert!(s.hand(player).iter().any(|card| card.def_id == STOCKPILE));
                }
                assert!(s.backrow(P2, 1).is_some_and(|card| card.def_id == MANA_WELL));
                assert!(s.unit(P1, 2).is_some_and(|unit| unit.def_id == TYLANNT));
            });
        }

        #[test]
        fn r3996000_its_pick_may_be_a_permanent_of_its_own_side() {
            kept(|| {
                let mut s = unplayed("s004-exile-own", false);
                let mine = s.unit_at(P1, 2).id;
                s.play(ID, json!({ "zone": 1, "targets": pick::id(&mine) }));
                s.expect_in_zone(mine.as_str(), "exile");
                assert!(s.unit(P2, 4).is_some(), "the enemy Unit stands");
            });
        }

        #[test]
        fn r3996000_its_pick_may_be_a_face_down_trap_and_a_cn_card_is_no_longer_spared() {
            kept(|| {
                let mut s = scenario(json!({
                    "seed": "s004-exile-trap",
                    "p1": { "mana": 10, "hand": [ID], "library": filler(4) },
                    "p2": {
                        "backrow": [{ "def": SHEEPISH, "faceUp": false, "lane": 3 }],
                        "field": [{ "def": "meditative-047", "lane": 1 }],
                        "library": filler(4),
                    },
                }));
                let trap = s.backrow(P2, 3).expect("the face-down Trap").id;
                s.play(ID, json!({ "zone": 1, "targets": pick::id(&trap) }));
                s.expect_in_zone(trap.as_str(), "exile");
                // 饕餮 carries the CN tag: a pick of its own, never spared.
                let mut s = scenario(json!({
                    "seed": "s004-exile-cn",
                    "p1": { "mana": 10, "hand": [ID], "library": filler(4) },
                    "p2": { "field": [{ "def": "meditative-047", "lane": 1 }], "library": filler(4) },
                }));
                let cn = s.unit_at(P2, 1).id;
                s.play(ID, json!({ "zone": 1, "targets": pick::id(&cn) }));
                s.expect_in_zone(cn.as_str(), "exile");
            });
        }

        #[test]
        fn r3996000_a_permanent_standing_must_be_picked_and_with_none_the_cry_still_summons_its_traps() {
            kept(|| {
                let s = unplayed("s004-offers", false);
                let yates = s
                    .hand(P1)
                    .into_iter()
                    .find(|card| card.def_id == ID)
                    .expect("Yates")
                    .id;
                let offered: Vec<ActionBody> = policy_actions(s.state(), P1, Default::default())
                    .into_iter()
                    .filter(|action| is_play_of(action, &yates))
                    .collect();
                assert!(!offered.is_empty());
                for action in &offered {
                    let ActionBody::Play { targets, modes, .. } = action else {
                        unreachable!()
                    };
                    assert_eq!(targets.as_ref().map(Vec::len), Some(1), "{action:?}");
                    assert!(modes.as_ref().is_none_or(Vec::is_empty), "{action:?}");
                }
                let mut s = scenario(json!({
                    "seed": "s004-no-permanent",
                    "p1": { "mana": 10, "hand": [ID], "library": filler(4) },
                    "p2": { "library": filler(4) },
                }));
                s.play(ID, json!({ "zone": 1 }));
                assert_eq!(exile_count(&s, P1) + exile_count(&s, P2), 0);
                assert_eq!(backrow_count(&s, P1), BASE_TRAPS_V0_6_7K as usize);
            });
        }

        #[test]
        fn r3996000_radiant_exiles_one_declared_permanent_too() {
            kept(|| {
                let mut s = unplayed("s004-exile-radiant", true);
                let theirs = s.unit_at(P2, 4).id;
                s.play(ID, json!({ "zone": 1, "targets": pick::id(&theirs) }));
                s.expect_in_zone(theirs.as_str(), "exile");
                assert_eq!(exile_count(&s, P1) + exile_count(&s, P2), 1);
            });
        }

        #[test]
        fn r3996000_all_three_activates_are_offered_on_both_faces() {
            kept(|| {
                for radiant in [false, true] {
                    let mut s = unplayed("s004-all-three", radiant);
                    let flyer = s.unit_at(P2, 4).id;
                    give_flying(&mut s, &flyer);
                    play_exiling_their_backrow(&mut s, 1);
                    let yates = s.unit_at(P1, 1).id;
                    assert_eq!(
                        abilities(&s, &yates),
                        MODES.map(String::from).to_vec(),
                        "radiant {radiant}"
                    );
                }
            });
        }

        #[test]
        fn r3996000_each_activate_needs_its_own_target() {
            kept(|| {
                let s = played("s004-no-flyer", false);
                let yates = s.unit_at(P1, 1).id;
                assert_eq!(
                    abilities(&s, &yates),
                    vec![OVERWHELM.to_string(), IRON_MANDATE.to_string()]
                );
                let mut s = scenario(json!({
                    "seed": "s004-alone",
                    "p1": { "mana": 10, "hand": [ID], "library": filler(4) },
                    "p2": { "field": [{ "def": TYLANNT, "lane": 3 }], "backrow": [MANA_WELL], "library": filler(4) },
                }));
                play_exiling_their_backrow(&mut s, 1);
                let yates = s.unit_at(P1, 1).id;
                assert_eq!(abilities(&s, &yates), vec![OVERWHELM.to_string()]);
            });
        }

        #[test]
        fn r3996000_each_activate_spends_its_own_uses_and_a_frozen_yates_uses_none() {
            kept(|| {
                let mut s = scenario(json!({
                    "seed": "s004-each-own",
                    "p1": {
                        "mana": 10,
                        "hand": [ID],
                        "field": [{ "def": TYLANNT, "lane": 5 }],
                        "library": filler(4),
                    },
                    "p2": {
                        "field": [
                            { "def": TYLANNT, "radiant": true, "lane": 1 },
                            { "def": TYLANNT, "radiant": true, "lane": 2 },
                            { "def": TYLANNT, "radiant": true, "lane": 3 },
                        ],
                        "backrow": [MANA_WELL],
                        "library": filler(4),
                    },
                }));
                for lane in 1..=3 {
                    let id = s.unit_at(P2, lane).id;
                    give_flying(&mut s, &id);
                }
                play_exiling_their_backrow(&mut s, 1);
                let yates = s.unit_at(P1, 1).id;
                for lane in 1..=3 {
                    let target = s.unit_at(P2, lane).id;
                    s.activate(&yates, json!({ "ability": WOLFS_MAW, "targets": pick::id(&target) }));
                }
                assert_eq!(
                    abilities(&s, &yates),
                    vec![OVERWHELM.to_string(), IRON_MANDATE.to_string()]
                );
                // Overwhelm freezes Yates too (R3567003): it uses no Activate until it thaws (R2246000).
                s.activate(&yates, json!({ "ability": OVERWHELM }));
                assert!(s.card(&yates).frozen.is_some());
                assert!(abilities(&s, &yates).is_empty());
                let host = s.unit_at(P1, 5).id;
                s.expect_refused_with(
                    |s| s.activate(&yates, json!({ "ability": IRON_MANDATE, "targets": pick::id(&host) })),
                    "Frozen",
                );
            });
        }

        #[test]
        fn r3567002_iron_mandate_fuses_yates_into_an_ally_without_its_cry() {
            kept(|| {
                let mut s = scenario(json!({
                    "seed": "s004-iron",
                    "p1": {
                        "mana": 10,
                        "hand": [ID],
                        "field": [{ "def": TYLANNT, "lane": 2 }],
                        "library": filler(4),
                    },
                    "p2": { "hand": [RAPID], "backrow": [MANA_WELL], "library": filler(4) },
                }));
                play_exiling_their_backrow(&mut s, 1);
                let yates = s.unit_at(P1, 1).id;
                let host = s.unit_at(P1, 2).id;
                let exiled = exile_count(&s, P1) + exile_count(&s, P2);
                let backrow = backrow_count(&s, P1) + backrow_count(&s, P2);
                let pick = pick::instance(s.card(&host));
                s.activate(&yates, json!({ "ability": IRON_MANDATE, "targets": pick }));
                s.expect_stats(&host, json!({ "attack": 13 }));
                s.expect_in_zone(&yates, "gone");
                assert_eq!(exile_count(&s, P1) + exile_count(&s, P2), exiled);
                assert_eq!(backrow_count(&s, P1) + backrow_count(&s, P2), backrow);
            });
        }

        #[test]
        fn r3567003_overwhelm_freezes_its_lane_and_the_adjacent_ones_on_both_sides() {
            kept(|| {
                let mut s = scenario(json!({
                    "seed": "s004-overwhelm",
                    "p1": {
                        "mana": 10,
                        "hand": [ID],
                        "field": [{ "def": TYLANNT, "lane": 1 }, { "def": TYLANNT, "lane": 4 }],
                        "library": filler(4),
                    },
                    "p2": {
                        "field": [{ "def": TYLANNT, "lane": 2 }, { "def": TYLANNT, "lane": 5 }],
                        "backrow": [MANA_WELL],
                        "library": filler(4),
                    },
                }));
                play_exiling_their_backrow(&mut s, 2);
                let yates = s.unit_at(P1, 2).id;
                s.activate(&yates, json!({ "ability": OVERWHELM }));
                assert!(s.card(&s.unit_at(P1, 1).id).frozen.is_some(), "lane 1 frozen");
                assert!(s.card(&s.unit_at(P1, 4).id).frozen.is_none(), "lane 4 open");
                assert!(s.card(&s.unit_at(P2, 2).id).frozen.is_some(), "lane 2 frozen");
                assert!(s.card(&s.unit_at(P2, 5).id).frozen.is_none(), "lane 5 open");
                assert!(s.card(&yates).frozen.is_some(), "Yates freezes too");
            });
        }

        #[test]
        fn r3567003_overwhelm_from_the_middle_lane_leaves_the_outer_lanes_open() {
            kept(|| {
                let mut s = scenario(json!({
                    "seed": "s004-overwhelm-middle",
                    "p1": {
                        "mana": 10,
                        "hand": [ID],
                        "field": [{ "def": TYLANNT, "lane": 1 }, { "def": TYLANNT, "lane": 5 }],
                        "library": filler(4),
                    },
                    "p2": {
                        "field": [
                            { "def": TYLANNT, "lane": 2 },
                            { "def": TYLANNT, "lane": 4 },
                            { "def": TYLANNT, "lane": 5 },
                        ],
                        "backrow": [MANA_WELL],
                        "library": filler(4),
                    },
                }));
                play_exiling_their_backrow(&mut s, 3);
                let yates = s.unit_at(P1, 3).id;
                s.activate(&yates, json!({ "ability": OVERWHELM }));
                assert!(s.card(&s.unit_at(P1, 1).id).frozen.is_none(), "lane 1 open");
                assert!(s.card(&s.unit_at(P1, 5).id).frozen.is_none(), "lane 5 open");
                assert!(s.card(&s.unit_at(P2, 2).id).frozen.is_some(), "lane 2 frozen");
                assert!(s.card(&s.unit_at(P2, 4).id).frozen.is_some(), "lane 4 frozen");
                assert!(s.card(&s.unit_at(P2, 5).id).frozen.is_none(), "lane 5 open");
                assert!(s.card(&yates).frozen.is_some(), "Yates freezes too");
            });
        }

        #[test]
        fn r3567004_wolfs_maw_grounds_a_flying_unit_and_deals_it_damage() {
            kept(|| {
                let mut s = scenario(json!({
                    "seed": "s004-wolf",
                    "p1": { "mana": 10, "hand": [ID], "library": filler(4) },
                    "p2": {
                        "field": [{ "def": TYLANNT, "radiant": true }],
                        "backrow": [MANA_WELL],
                        "library": filler(4),
                    },
                }));
                let flyer = s.unit_at(P2, 1).id;
                give_flying(&mut s, &flyer);
                play_exiling_their_backrow(&mut s, 1);
                let yates = s.unit_at(P1, 1).id;
                let pick = pick::instance(s.card(&flyer));
                s.activate(&yates, json!({ "ability": WOLFS_MAW, "targets": pick }));
                assert!(
                    !unit_has(s.state(), s.card(&flyer), KeywordKind::Flying),
                    "grounded"
                );
                assert_eq!(s.card(&flyer).damage, 4);
            });
        }

        #[test]
        fn r3567004_with_no_flying_unit_wolfs_maw_is_not_listed() {
            kept(|| {
                let s = played("s004-wolf-none", false);
                let yates = s.unit_at(P1, 1).id;
                assert!(
                    !abilities(&s, &yates).contains(&WOLFS_MAW.to_string()),
                    "no Flying Unit, no Wolf's Maw"
                );
            });
        }

        #[test]
        fn wolfs_maw_is_used_at_most_three_times_a_turn() {
            kept(|| {
                let mut s = scenario(json!({
                    "seed": "s004-wolf-uses",
                    "p1": { "mana": 10, "hand": [ID], "library": filler(4) },
                    "p2": {
                        "field": [
                            { "def": TYLANNT, "radiant": true },
                            { "def": TYLANNT, "radiant": true },
                            { "def": TYLANNT, "radiant": true },
                        ],
                        "backrow": [MANA_WELL],
                        "library": filler(4),
                    },
                }));
                for lane in 1..=3 {
                    let id = s.unit_at(P2, lane).id;
                    give_flying(&mut s, &id);
                }
                play_exiling_their_backrow(&mut s, 1);
                let yates = s.unit_at(P1, 1).id;
                for lane in 1..=3 {
                    let target = s.unit_at(P2, lane).id;
                    let pick = pick::instance(s.card(&target));
                    s.activate(&yates, json!({ "ability": WOLFS_MAW, "targets": pick }));
                }
                assert!(
                    !abilities(&s, &yates).contains(&WOLFS_MAW.to_string()),
                    "all three uses spent"
                );
                let target = s.unit_at(P2, 1).id;
                let pick = pick::instance(s.card(&target));
                s.expect_refused(|s| s.activate(&yates, json!({ "ability": WOLFS_MAW, "targets": pick })));
            });
        }
    }


    /// R767000: kept for the replays through v0.6.5b.
    mod v0_6_5b {
        use super::*;

        fn kept_unplayed(seed: &str, radiant: bool) -> Scenario {
            scenario(json!({
                "seed": seed,
                "p1": {
                    "mana": 10,
                    "hand": [{ "def": ID, "radiant": radiant }, RAPID, STOCKPILE],
                    "field": [{ "def": TYLANNT, "lane": 2 }],
                    "library": filler(4),
                },
                "p2": {
                    "hand": [RAPID, STOCKPILE, PEPTIDES],
                    "field": [{ "def": TYLANNT, "lane": 4 }],
                    "library": filler(4),
                },
            }))
        }

        #[test]
        fn r3567000_r767000_the_cry_exiles_named_cards_and_spares_cn_unnamed_and_itself() {
            crate::under_kept(ID, script_v0_6_5b(), || {
                let mut s = kept_unplayed("s004-exile", false);
                s.play(ID, json!({ "zone": 1, "modes": [OVERWHELM] }));
                assert!(s.hand(P1).iter().any(|card| card.def_id == RAPID));
                assert!(s.hand(P2).iter().any(|card| card.def_id == RAPID));
                assert!(s.hand(P2).iter().any(|card| card.def_id == PEPTIDES));
                for player in [P1, P2] {
                    assert!(s.hand(player).iter().all(|card| card.def_id != STOCKPILE));
                    assert!(
                        s.state().players[player]
                            .library
                            .iter()
                            .all(|card| card.def_id != STOCKPILE)
                    );
                    assert_eq!(
                        s.pile(player, "exile")
                            .iter()
                            .filter(|card| card.def_id == STOCKPILE)
                            .count(),
                        5,
                        "{player} exiled its hand and library Stockpiles"
                    );
                }
                assert!(s.unit(P1, 2).is_some_and(|unit| unit.def_id == TYLANNT));
                assert!(s.unit(P1, 1).is_some_and(|unit| unit.def_id == ID));
                assert!(s.unit(P2, 4).is_some_and(|unit| unit.def_id == TYLANNT));
            });
        }

        #[test]
        fn r3567002_r767000_only_the_chosen_activate_is_listed() {
            crate::under_kept(ID, script_v0_6_5b(), || {
                for radiant in [false, true] {
                    let s = kept_unplayed("s004-modes", radiant);
                    let yates = s
                        .hand(P1)
                        .into_iter()
                        .find(|card| card.def_id == ID)
                        .expect("Yates")
                        .id;
                    let offered: Vec<Vec<String>> = policy_actions(s.state(), P1, Default::default())
                        .into_iter()
                        .filter_map(|action| match action {
                            ActionBody::Play {
                                instance_id,
                                modes: Some(modes),
                                ..
                            } if instance_id == yates => Some(modes),
                            _ => None,
                        })
                        .collect();
                    for mode in MODES {
                        assert!(
                            offered.iter().any(|m| m.len() == 1 && m[0] == mode),
                            "{mode} is offered"
                        );
                    }
                    for mode in [OVERWHELM, IRON_MANDATE] {
                        let mut s = kept_unplayed(&format!("s004-mode-{mode}"), radiant);
                        s.play(ID, json!({ "zone": 1, "modes": [mode] }));
                        let yates = s.unit_at(P1, 1).id;
                        assert_eq!(abilities(&s, &yates), vec![mode.to_string()]);
                    }
                    // Wolf's Maw needs a Flying Unit to be offered at all.
                    let mut s = kept_unplayed("s004-mode-wolf", radiant);
                    let flyer = s.unit_at(P2, 4).id;
                    give_flying(&mut s, &flyer);
                    s.play(ID, json!({ "zone": 1, "modes": [WOLFS_MAW] }));
                    let yates = s.unit_at(P1, 1).id;
                    assert_eq!(abilities(&s, &yates), vec![WOLFS_MAW.to_string()]);
                }
            });
        }
    }
}
