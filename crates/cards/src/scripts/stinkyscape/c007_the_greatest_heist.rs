//! Stinkyscape #7 The Greatest Heist (SPEC §8.10 row 7; R78, R1837000, R1855000, R2250000, R1748003, R386, R9722000).
//! A staged Quest (R1854000, `next_stage`). Cry (R5382012): two `addRandomFromCatalog`s into the hand,
//! an Acclaimed Unit and a Jelly Bean (tokens out, R382), a full hand burning what does not fit (R4);
//! `script_before_5382` keeps the old one-pool Discover for replays (R1873001, R380, R767000).
//! Stage 1: `unitsMadeRadiant` (R1854002); the reward summons a random Acclaimed Unit (R64, R1).
//! Stage 2: `unitsDied`, read off what the card was on the field as it died (R4423000), so an Acclaimed
//! Unit set face-down by its Cloaked and destroyed unrevealed is not counted (`script_v0_6_9i` reads the
//! printed card); the reward rolls Anomaly Found! or a Resource (R1873002, §2.4, R1840002, R1840000).
//! Stage 3: `cardsStolen`; the reward steals mana crystals past the cap (R1854003, R4331001), then the
//! spent Heist goes to the graveyard (`end_quest_line`, R4331000); `script_v0_6_9c` keeps the capped steal.

use jackioh_engine::effects::{AddToHandArgs, GainResourcesArgs, SummonRandomArgs, gain_resources, summon_random};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-007";

/// Stage 2's other find.
const ANOMALY_FOUND: &str = "stinkyscape-t-anomaly-found";

/// R1873002: even odds per find.
const ANOMALY_CHANCE: f64 = 0.5;

/// The Discover's resume step.
const PICKED: &str = "picked";

/// R1854000.
const INITIATION: u32 = 1;
const COMRADERY: u32 = 2;
const VAULTS: u32 = 3;

/// Stage 2's and Stage 3's goals.
const DEATHS: i32 = 2;
const STOLEN: i32 = 1;

/// As the view shows it (R4331001); `kept`: `script_v0_6_9c`'s words, without the exception (R767000).
fn vaults_reward(kept: bool) -> String {
    const STEAL: &str = "Steal your opponent's mana crystals";
    if kept { STEAL.to_string() } else { format!("{STEAL}, even past {MAX_MANA}") }
}

/// `by_print`: Stage 2 reads the dead card where it lies, as `script_v0_6_9i` does (R767000).
fn stages(kept: bool, by_print: bool) -> Vec<QuestStage> {
    let mut deaths = json!({ "kind": "unitsDied", "count": DEATHS, "tag": Tag::Acclaimed });
    if by_print {
        deaths["byPrint"] = json!(true);
    }
    json_as(json!([
        {
            "name": "Initiation",
            "goals": [{ "id": "radiant", "text": "Make an Acclaimed Unit Radiant",
                        "goal": { "kind": "unitsMadeRadiant", "count": 1, "tag": Tag::Acclaimed } }],
            "reward": { "id": "initiation", "text": "Summon a random Acclaimed Unit" },
        },
        {
            "name": "Comradery",
            "goals": [{ "id": "deaths", "text": "Have 2 Acclaimed Units you control die", "goal": deaths }],
            "reward": { "id": "comradery",
                        "text": "At random, add an Anomaly Found! to your hand or gain a random Stinkyscape Resource" },
        },
        {
            "name": "Empty the Vaults",
            "goals": [{ "id": "steal", "text": "Steal an enemy card",
                        "goal": { "kind": "cardsStolen", "count": STOLEN } }],
            "reward": { "id": "vaults", "text": vaults_reward(kept) },
        },
    ]))
}

/// R5382012: one add from each pool.
fn gains(radiant: bool) -> Vec<Effect> {
    [json!({ "type": CardType::Unit, "tags": [Tag::Acclaimed] }), json!({ "tags": [Tag::JellyBean] })]
        .into_iter()
        .map(|query| {
            add_random_from_catalog(json_as(json!({ "query": query, "radiant": radiant })))
        })
        .collect()
}

/// R1873001: the kept scripts' Discover, one pool, drawn on the face it gives (R9722000).
fn discover(radiant: bool) -> Effect {
    discover_from_catalog(json_as(json!({
        "step": PICKED,
        "query": { "anyTags": [Tag::Acclaimed, Tag::JellyBean] },
        "prompt": if radiant {
            "Discover a Radiant Acclaimed Unit or a Radiant Jelly Bean"
        } else {
            "Discover an Acclaimed Unit or a Jelly Bean"
        },
        "radiant": radiant,
    })))
}

/// R1873002: Stage 2's finds, each rolled as it is found.
fn finds(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    (0..param(&*ctx, "finds"))
        .flat_map(|_| {
            let anomaly = ctx.rng.chance(ANOMALY_CHANCE);
            let told = ChanceRoll::of(anomaly, ANOMALY_CHANCE, 0, "Anomaly Found!", "A Resource");
            let find = if anomaly {
                add_to_hand(AddToHandArgs {
                    def_id: Some(ANOMALY_FOUND.to_string()),
                    radiant: radiant.then_some(true),
                    ..AddToHandArgs::default()
                })
            } else {
                gain_resources(GainResourcesArgs {
                    count: 1,
                    radiant: radiant.then_some(true),
                    ..GainResourcesArgs::default()
                })
            };
            [report_chance(told), find]
        })
        .collect()
}

/// On the card's own `questCompleted` (R1854000); `kept`: `script_v0_6_9c`'s last reward (R767000).
fn rewards(radiant: bool, kept: bool) -> TriggerDef {
    TriggerDef::new(
        "stage-completed",
        &[GameEventType::QuestCompleted],
        move |ctx, event| match subsystems::completed_stage_of(ctx, event) {
            Some(INITIATION) => vec![
                summon_random(SummonRandomArgs {
                    query: Some(json_as(json!({ "type": CardType::Unit, "tags": [Tag::Acclaimed] }))),
                    radiant: radiant.then_some(true),
                    ..SummonRandomArgs::default()
                }),
                next_stage(),
            ],
            Some(COMRADERY) => {
                let mut out = finds(ctx, radiant);
                out.push(next_stage());
                out
            }
            Some(VAULTS) if kept => vec![steal_mana_crystals_to_cap()],
            Some(VAULTS) => vec![steal_mana_crystals(), end_quest_line()],
            _ => vec![],
        },
    )
}

/// The pick arrives as a `mode` selection carrying a catalog id (§10.6).
fn add_the_pick(radiant: bool) -> Hook {
    hook(move |ctx| {
        let Some(picked) = chosen_options(ctx).into_iter().next() else {
            return vec![];
        };
        vec![add_to_hand(AddToHandArgs {
            def_id: Some(picked),
            radiant: radiant.then_some(true),
            ..AddToHandArgs::default()
        })]
    })
}

/// `kept`, `by_print`: the older Stage rules (R767000); `discovers`: the kept Discover Cry, else the two
/// gains (R5382012).
fn heist(radiant: bool, kept: bool, by_print: bool, discovers: bool) -> Script {
    Script {
        stages: stages(kept, by_print),
        triggers: vec![rewards(radiant, kept)],
        cry: Some(hook(move |_ctx| if discovers { vec![discover(radiant)] } else { gains(radiant) })),
        resume: IndexMap::from([(PICKED, add_the_pick(radiant))]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: heist(false, false, false, false),
        radiant: heist(true, false, false, false),
    }
}

/// R767000: the Discover Cry.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: heist(false, false, false, true),
        radiant: heist(true, false, false, true),
    }
}

/// R767000: kept for replays whose Stage 2 read the dead card where it lay (R4423000).
pub fn script_v0_6_9i() -> CardScripts {
    CardScripts {
        base: heist(false, false, true, true),
        radiant: heist(true, false, true, true),
    }
}

/// R767000: kept for replays whose Stage 3 steal stopped at the cap (R1854003) and left the Heist.
pub fn script_v0_6_9c() -> CardScripts {
    CardScripts {
        base: heist(false, true, true, true),
        radiant: heist(true, true, true, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const TYLANNT: &str = "stinkyscape-006";
    const WARDRUM: &str = "classicplus-037"; // Wardrum: an Acclaimed Unit
    const JELLY: &str = "core-026"; // Glowy Jelly Bean: makes a card Radiant
    const MIND_CONTROL: &str = "core-049";
    const CORE_SYSTEM: &str = "stinkyscape-117"; // Core System: bounces all permanents

    const MANA: i32 = 20;

    /// The Acclaimed Unit and Jelly Bean pool of the sets that ship, tokens out (R382).
    const POOL: [&str; 32] = [
        "core-026",
        "core-027",
        "core-028",
        "core-029",
        "classic-080",
        "classicplus-037",
        "meditative-049",
        "stinkyscape-006",
        "stinkyscape-026",
        "stinkyscape-037",
        "stinkyscape-087",
        "stinkyscape-088",
        "stinkyscape-109",
        "stinkyscape-110",
        "stinkyscape-111",
        "stinkyscape-115",
        "traininggrounds-027",
        "traininggrounds-050",
        "stinkyscapeplus-004",
        "stinkyscapeplus-005",
        "stinkyscapeplus-061",
        "stinkyscapeplus-069",
        "felinorsvshumans-074",
        "felinorsvshumans-107",
        // S++ #25 Jelly Bean Crumb, since Stinkyscape++ ships (R5677000).
        "stinkyscapeplusplus-025",
        // VG #14, #36, #38, #69, #80, #112 and #179, since Vainglorious ships (R8144000).
        "vainglorious-014",
        "vainglorious-036",
        "vainglorious-038",
        "vainglorious-069",
        "vainglorious-080",
        "vainglorious-112",
        "vainglorious-179",
    ];

    /// Each turn ends when the test ends it (R82).
    fn holding(radiant: bool, seed: &str, hand: &[&str]) -> Scenario {
        let mut cards = vec![json!(card_spec(ID, radiant))];
        cards.extend(hand.iter().map(|card| json!(card)));
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": cards, "library": filler(8), "mana": MANA },
            "p2": { "hand": [VANILLA], "field": [VANILLA], "library": filler(8) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    #[test]
    fn it_costs_2_on_both_faces() {
        for radiant in [false, true] {
            let s = holding(radiant, "heist-cost", &[]);
            assert_eq!(effective_cost(s.state(), s.card(ID), Default::default()), 2, "radiant {radiant}");
        }
    }

    fn assert_discover(s: &Scenario) {
        let pending = s.state().pending.as_ref().expect("the Heist's Discover");
        assert_eq!((pending.kind, pending.player_id), (PromptKind::Discover, P1));
    }

    /// A kept script's Discover is answered with its first option; the live Cry asks nothing (R5382012).
    fn played(s: &mut Scenario) {
        s.play(ID, json!({ "zone": 1 }));
        if s.state().pending.is_some() {
            assert_discover(s);
            let first = s.prompt_modes()[0].clone();
            s.answer(json!(first));
        }
    }

    /// By the last step.
    fn added(s: &Scenario) -> Vec<CardInstance> {
        collect_events!(s.last_events(), GameEvent::AddedToHand { player: P1, instance_id, .. } => s.card(instance_id).clone())
    }

    fn stage(s: &Scenario) -> Option<u32> {
        let heist = s.state().players.p1.backrow[0].as_ref()?;
        subsystems::quest_memory_of(heist).and_then(|line| line.stage)
    }

    fn tylannt(s: &mut Scenario, lane: i32) {
        s.play(
            TYLANNT,
            json!({ "zone": lane, "modes": [crate::scripts::stinkyscape::c006_tylannt::COMPLETE] }),
        );
    }

    /// R5382012: over the seeds every Jelly Bean comes.
    #[test]
    fn r5382012_its_cry_gains_a_random_acclaimed_unit_and_a_random_jelly_bean() {
        let jelly_beans: IndexSet<&str> = POOL.iter().copied().filter(|id| crate::card_def(id).tags.contains(&Tag::JellyBean)).collect();
        let mut seen: IndexSet<String> = IndexSet::new();
        for seed in 0..60 {
            let mut s = holding(false, &format!("heist-{seed}"), &[]);
            s.play(ID, json!({ "zone": 1 }));
            assert!(s.state().pending.is_none(), "no Discover");
            let cards = added(&s);
            assert_eq!(cards.len(), 2, "{cards:?}");
            let (unit, bean) = (crate::card_def(&cards[0].def_id), crate::card_def(&cards[1].def_id));
            assert!(unit.type_ == CardType::Unit && unit.tags.contains(&Tag::Acclaimed), "{}", unit.id);
            assert!(bean.tags.contains(&Tag::JellyBean) && !bean.is_token(), "{}", bean.id);
            assert!(cards.iter().all(|card| !card.radiant));
            seen.insert(bean.id.clone());
        }
        assert_eq!(seen.len(), jelly_beans.len(), "{seen:?}");
    }

    #[test]
    fn r767000_r1873001_the_kept_script_discovers_an_acclaimed_unit_or_a_jelly_bean() {
        crate::under_kept(ID, script_before_5382(), || {
            let mut s = holding(false, "heist-kept", &[]);
            s.play(ID, json!({ "zone": 1 }));
            assert_discover(&s);
            let offer = s.prompt_modes();
            assert_eq!(offer.len(), DISCOVER_OPTIONS as usize, "{offer:?}");
            assert!(offer.iter().all(|id| POOL.contains(&id.as_str())), "{offer:?}");
        });
    }

    #[test]
    fn r9722000_the_kept_scripts_discover_shows_the_face_it_gives() {
        for kept in [script_before_5382, script_v0_6_9i, script_v0_6_9c] {
            let mut offers = Vec::new();
            for (radiant, prompt) in [
                (false, "Discover an Acclaimed Unit or a Jelly Bean"),
                (true, "Discover a Radiant Acclaimed Unit or a Radiant Jelly Bean"),
            ] {
                crate::under_kept(ID, kept(), || {
                    let mut s = holding(radiant, "heist-kept-face", &[]);
                    s.play(ID, json!({ "zone": 1 }));
                    assert_discover(&s);
                    let Some(PendingView::ForYou(shown)) = s.view(P1).pending else {
                        panic!("p1 is asked");
                    };
                    assert_eq!(shown.prompt, prompt);
                    assert_eq!(shown.options.len(), DISCOVER_OPTIONS as usize);
                    for option in &shown.options {
                        assert_eq!(option.radiant, radiant.then_some(true), "{}", option.key);
                    }
                    offers.push(s.prompt_modes());
                    let first = s.prompt_modes()[0].clone();
                    s.answer(json!(first));
                    let cards = added(&s);
                    assert_eq!(cards.len(), 1, "{cards:?}");
                    assert_eq!((&cards[0].def_id, cards[0].radiant), (&first, radiant));
                });
            }
            assert_eq!(offers[0], offers[1], "the mark changes no draw and no order");
        }
    }

    #[test]
    fn r1854000_stage_1_opens_as_it_enters() {
        let mut s = holding(false, "heist-open", &[]);
        played(&mut s);
        assert_eq!(stage(&s), Some(INITIATION));
    }

    #[test]
    fn r1854000_leaving_the_field_resets_the_line_and_played_again_it_starts_at_stage_1() {
        let mut s = holding(false, "heist-reset", &[TYLANNT, CORE_SYSTEM]);
        played(&mut s);
        tylannt(&mut s, 1);
        assert_eq!(stage(&s), Some(COMRADERY));
        s.play(CORE_SYSTEM, json!({}));
        let bounced = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == ID)
            .expect("the Heist back in hand");
        assert!(
            subsystems::quest_memory_of(&bounced).is_none(),
            "R78: the line went with the stay"
        );
        played(&mut s);
        assert_eq!(stage(&s), Some(INITIATION));
    }

    #[test]
    fn r1854002_a_jelly_bean_on_an_acclaimed_hand_card_meets_stage_1_and_a_random_acclaimed_unit_is_summoned() {
        let mut s = holding(false, "heist-stage-1", &[JELLY, WARDRUM]);
        played(&mut s);
        let wardrum = s.hand(P1).into_iter().find(|card| card.def_id == WARDRUM).expect("Wardrum").id;
        s.play(JELLY, json!({ "targets": pick::id(&wardrum) }));
        assert_eq!(stage(&s), Some(COMRADERY));
        let summoned: Vec<String> = collect_events!(s.last_events(), GameEvent::Summoned { player: P1, def_id, .. } => def_id.clone());
        assert_eq!(summoned.len(), 1, "{summoned:?}");
        let def = crate::card_def(&summoned[0]);
        assert!(def.tags.contains(&Tag::Acclaimed) && def.type_ == CardType::Unit, "{}", def.id);
    }

    /// Tylannt in lane 1 meets Stage 1; returns the game and p1's Acclaimed Units on the field.
    fn at_stage_1(seed: &str) -> (Scenario, Vec<String>) {
        let mut s = holding(false, seed, &[TYLANNT, HIT_JOB, HIT_JOB]);
        played(&mut s);
        tylannt(&mut s, 1);
        let acclaimed: Vec<String> = (1..=5)
            .filter_map(|lane| s.unit(P1, lane))
            .filter(|unit| crate::card_def(&unit.def_id).tags.contains(&Tag::Acclaimed))
            .map(|unit| unit.id)
            .collect();
        (s, acclaimed)
    }

    #[test]
    fn r1854002_two_acclaimed_units_of_yours_dying_meet_stage_2() {
        // Stage 1's Unit is random and an Indestructible one survives the Hit Job; which seed gives one that
        // dies moves as the pool grows (#848), so the seed is searched.
        let seed = seed_where("heist-stage-2", |seed| {
            let (mut s, acclaimed) = at_stage_1(seed);
            if acclaimed.len() != 2 {
                return false;
            }
            for id in &acclaimed {
                s.play(HIT_JOB, json!({ "targets": pick::id(id) }));
            }
            acclaimed.iter().all(|id| s.card(id).zone.z() == ZoneName::Graveyard)
        });
        let (mut s, acclaimed) = at_stage_1(&seed);
        assert_eq!(stage(&s), Some(COMRADERY));
        assert_eq!(acclaimed.len(), 2, "Tylannt and the Unit Stage 1 summoned");
        s.play(HIT_JOB, json!({ "targets": pick::id(&acclaimed[0]) }));
        assert_eq!(stage(&s), Some(COMRADERY));
        s.play(HIT_JOB, json!({ "targets": pick::id(&acclaimed[1]) }));
        assert_eq!(stage(&s), Some(VAULTS));
    }

    const MAGIC_JAMMED: &str = "core-036";

    /// Stage 2, then two Tylannts given Cloaked, set face-down into backrow lanes 2 and 3 (no Cry, R3806000)
    /// and jammed before they reveal.
    fn set_and_jam(seed: &str) -> Scenario {
        let mut s = holding(false, seed, &[TYLANNT, TYLANNT, TYLANNT, MAGIC_JAMMED, MAGIC_JAMMED]);
        played(&mut s);
        tylannt(&mut s, 1);
        assert_eq!(stage(&s), Some(COMRADERY));
        let held: Vec<String> = s
            .hand(P1)
            .into_iter()
            .filter(|card| card.def_id == TYLANNT)
            .map(|card| card.id)
            .take(2)
            .collect();
        assert_eq!(held.len(), 2, "two Tylannts still in hand");
        let mut set = Vec::new();
        for (lane, id) in [2, 3].into_iter().zip(&held) {
            crate::give_cloaked(&mut s, id);
            set.push(crate::set_cloaked(&mut s, P1, id, lane));
        }
        for id in &set {
            s.play(MAGIC_JAMMED, json!({ "targets": pick::id(id) }));
            assert_eq!(crate::died_as_of(&s, id), Some(CardType::FieldTrap));
        }
        s
    }

    /// R4423000: an Acclaimed Unit set face-down by its Cloaked died as a Field Trap, no Unit.
    #[test]
    fn r4423000_acclaimed_units_destroyed_while_set_by_cloaked_do_not_meet_stage_2() {
        let s = set_and_jam("heist-stage-2");
        assert_eq!(stage(&s), Some(COMRADERY));
    }

    /// R767000: the kept script reads the dead card in its graveyard, a Unit there.
    #[test]
    fn r767000_the_script_kept_for_v0_6_9i_counts_set_cloaked_deaths_toward_stage_2() {
        crate::under_kept(ID, script_v0_6_9i(), || {
            let s = set_and_jam("heist-stage-2");
            assert_eq!(stage(&s), Some(VAULTS));
        });
    }

    #[test]
    fn r1854002_an_enemy_acclaimed_unit_dying_counts_for_nothing() {
        let mut s = holding(false, "heist-enemy", &[TYLANNT, HIT_JOB, HIT_JOB]);
        s.state_mut().players.p2.auto_end_turn = Some(false);
        played(&mut s);
        tylannt(&mut s, 1);
        assert_eq!(stage(&s), Some(COMRADERY));
        let p1_acclaimed = s.unit(P1, 2).expect("the Unit Stage 1 summoned").id;
        s.play(HIT_JOB, json!({ "targets": pick::id(&p1_acclaimed) }));
        let enemy = s.unit(P2, 1).expect("p2's Vanilla").id;
        s.card_mut(enemy.as_str()).granted_tags.get_or_insert_with(Vec::new).push(Tag::Acclaimed);
        s.play(HIT_JOB, json!({ "targets": pick::id(&enemy) }));
        assert_eq!(stage(&s), Some(COMRADERY));
    }

    fn at_the_vaults(radiant: bool, seed: &str, hand: &[&str]) -> Scenario {
        let mut cards = vec![TYLANNT, TYLANNT];
        cards.extend_from_slice(hand);
        let mut s = holding(radiant, seed, &cards);
        played(&mut s);
        tylannt(&mut s, 1);
        tylannt(&mut s, 3);
        assert_eq!(stage(&s), Some(VAULTS));
        s
    }

    fn found(s: &Scenario) -> (Vec<bool>, Vec<bool>) {
        let anomalies = s.hand(P1).into_iter().filter(|card| card.def_id == ANOMALY_FOUND).map(|card| card.radiant).collect();
        let resources = resources_in_hand_of(s.state(), P1).into_iter().map(|card| card.radiant).collect();
        (anomalies, resources)
    }

    #[test]
    fn r1873002_stage_2s_reward_is_3_finds_each_an_anomaly_found_or_a_resource() {
        let mut kinds: IndexSet<(usize, usize)> = IndexSet::new();
        for seed in 0..8 {
            let s = at_the_vaults(false, &format!("heist-finds-{seed}"), &[]);
            let (anomalies, resources) = found(&s);
            assert_eq!(anomalies.len() + resources.len(), 3, "seed {seed}");
            assert!(anomalies.iter().chain(&resources).all(|radiant| !radiant));
            kinds.insert((anomalies.len(), resources.len()));
        }
        assert!(kinds.len() > 1, "both kinds are found: {kinds:?}");
    }

    #[test]
    fn r386_finds_reads_through_param() {
        let mut s = holding(false, "heist-param", &[TYLANNT, TYLANNT]);
        step_param(s.card_mut(ID), "finds", 1);
        played(&mut s);
        tylannt(&mut s, 1);
        tylannt(&mut s, 3);
        let (anomalies, resources) = found(&s);
        assert_eq!(anomalies.len() + resources.len(), 4);
    }

    #[test]
    fn r1854002_r1854003_r4331000_r4331001_stealing_an_enemy_card_meets_stage_3_which_steals_their_mana_crystals_past_the_cap_and_spends_the_heist() {
        let (s, theirs, mine) = vaults_stolen();
        let lost = theirs - s.state().players.p2.mana.max;
        assert!(lost > 0, "their crystals taken");
        assert!(mine + lost > MAX_MANA, "a steal that only the new rule takes past the cap");
        assert_eq!(s.state().players.p1.mana.max, mine + lost, "given to p1, past the cap");
        // R4331000: its last reward was single-use, so the spent Heist went to the graveyard.
        assert!(s.state().players.p1.backrow[0].is_none(), "the Heist left the field");
        assert!(
            s.state().players.p1.graveyard.iter().any(|card| card.def_id == ID),
            "the Heist is in p1's graveyard"
        );
    }

    /// The quest view's Stage 3 reward, the card text's last line.
    fn vaults_shown(radiant: bool) -> String {
        let mut s = holding(radiant, "heist-text", &[]);
        played(&mut s);
        let heist = s.state().players.p1.backrow[0].as_ref().expect("the Heist");
        let stages = subsystems::quest_view_of(s.state(), heist).and_then(|view| view.stages).expect("its stages");
        stages[2].reward.clone()
    }

    #[test]
    fn r4331001_stage_3s_reward_prints_that_the_steal_goes_past_the_cap_on_both_faces() {
        for radiant in [false, true] {
            let shown = vaults_shown(radiant);
            assert_eq!(shown, "Steal your opponent's mana crystals, even past 5", "radiant {radiant}");
            let def = crate::card_def(ID);
            let text = if radiant { def.radiant.text } else { def.base.text };
            assert!(text.ends_with(&format!("Reward: {shown}.")), "radiant {radiant}: {text}");
        }
    }

    /// R767000: the kept steal stopped at the cap and the Heist stayed.
    #[test]
    fn r767000_the_script_kept_for_v0_6_9c_shows_stage_3s_reward_without_the_cap_exception() {
        crate::under_kept(ID, script_v0_6_9c(), || {
            for radiant in [false, true] {
                assert_eq!(vaults_shown(radiant), "Steal your opponent's mana crystals", "radiant {radiant}");
            }
        });
    }

    #[test]
    fn r767000_the_script_kept_for_v0_6_9c_steals_to_the_cap_and_keeps_the_heist() {
        crate::under_kept(ID, script_v0_6_9c(), || {
            let (s, theirs, mine) = vaults_stolen();
            let lost = theirs - s.state().players.p2.mana.max;
            assert!(lost > 0, "their crystals taken");
            assert_eq!(s.state().players.p1.mana.max, (mine + lost).min(MAX_MANA), "never past the cap");
            let line = subsystems::quest_memory_of(s.state().players.p1.backrow[0].as_ref().expect("the Heist"))
                .expect("its line");
            assert_eq!(line.done.len(), 3, "the line is done: {line:?}");
            assert!(line.active.is_empty());
        });
    }

    /// Stage 3 on `seed`, then a round, so each side holds crystals (R1854003: no maximum mana, nothing to
    /// steal).
    fn vaults_a_round_later(seed: &str) -> Scenario {
        let mut s = at_the_vaults(false, seed, &[MIND_CONTROL]);
        // Stage 1's Unit may be a Wardrum, whose end of turn casts a copy of the Heist, asking its
        // Discover again.
        for _ in 0..2 {
            s.end_turn();
            while s.state().pending.is_some() {
                assert_discover(&s);
                let first = s.prompt_modes()[0].clone();
                s.answer(json!(first));
            }
        }
        s
    }

    /// Returns the game and each side's maximum mana before the steal.
    fn vaults_stolen() -> (Scenario, i32, i32) {
        // Stage 1's random Unit may kill p2's Vanilla during the round; which seed leaves it moves as the pool
        // grows (#848), so the seed is searched.
        let seed = seed_where("heist-vaults", |seed| vaults_a_round_later(seed).unit(P2, 1).is_some());
        let mut s = vaults_a_round_later(&seed);
        // Both at the cap, so the crystals p1 steals can only stand past it.
        let players = &mut s.state_mut().players;
        for side in [&mut players.p1, &mut players.p2] {
            side.turns_started = MAX_MANA;
            side.mana.max = MAX_MANA;
        }
        s.state_mut().players.p1.mana.current = MANA;
        let theirs = s.state().players.p2.mana.max;
        let mine = s.state().players.p1.mana.max;
        let target = s.unit(P2, 1).expect("p2's Vanilla").id;
        s.play(MIND_CONTROL, json!({ "targets": pick::id(&target) }));
        (s, theirs, mine)
    }

    /// Also whether the two cards its Cry added were Radiant as they joined the hand (R5382012).
    fn radiant_to_stage_1(seed: &str) -> (Scenario, bool) {
        let mut s = holding(true, seed, &[TYLANNT, TYLANNT]);
        s.play(ID, json!({ "zone": 1 }));
        let cards = added(&s);
        let radiant = cards.len() == 2 && cards.iter().all(|card| card.radiant);
        tylannt(&mut s, 1);
        (s, radiant)
    }

    /// The Unit Stage 1's reward summoned: the first Unit summoned that is not a Tylannt, since the one the
    /// test plays is told apart by its def alone.
    fn stage_1s_unit(s: &Scenario) -> Option<CardInstance> {
        s.last_events().iter().find_map(|event| match event {
            GameEvent::Summoned { player: P1, instance_id, .. } if s.card(instance_id).def_id != TYLANNT => {
                Some(s.card(instance_id).clone())
            }
            _ => None,
        })
    }

    #[test]
    fn radiant_the_options_stage_1s_unit_and_stage_2s_finds_are_radiant() {
        // Stage 1's Unit may itself be a Tylannt, which `stage_1s_unit` cannot tell apart: the seed is one
        // where it is not (#848).
        let seed = seed_where("heist-radiant", |seed| stage_1s_unit(&radiant_to_stage_1(seed).0).is_some());
        let (mut s, pick_is_radiant) = radiant_to_stage_1(&seed);
        assert!(pick_is_radiant);
        let summoned = stage_1s_unit(&s).expect("Stage 1's Unit");
        assert!(summoned.radiant);
        tylannt(&mut s, 3);
        let (anomalies, resources) = found(&s);
        assert_eq!(anomalies.len() + resources.len(), 3);
        assert!(anomalies.iter().chain(&resources).all(|radiant| *radiant));
    }
}
