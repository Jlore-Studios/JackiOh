//! SPEC §8.14 FvH #111 Vicious Fledgeling (R5235000, R3536001, R2285001, R5261003, R5236030, R3536003, R21,
//! R5239004, R78, §10.6).
//! "Evolves after this attacks the enemy hero" (R3536001's card evolving itself): an `after_attack` hook,
//! run for a Fledgeling that survived the combat (R2285001), whose target was the enemy hero returns
//! `evolve` on itself, declared and forced attacks alike (R5261003). `StaticFlags.endless_evolve` (R5236030):
//! it evolves every time, one evolution with the multiplier (R3536003). The Evolve text: `discover_keyword`
//! of R21's combat keywords it lacks (R5239004), three offered, fewer with fewer left; the pick is granted
//! (`grant_keyword`), lost as it leaves the field (R78). Radiant opens a second Discover once the first
//! pick is in, which therefore never offers it again (§10.6).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-111";

/// The resume steps: the first Discover's answer, and the Radiant's second (§10.6).
const FIRST: &str = "first-keyword";
const SECOND: &str = "second-keyword";

fn discover(step: &str) -> Effect {
    discover_keyword(DiscoverKeywordArgs {
        step: step.to_string(),
        lacking_on: Some(TargetSpec::SelfCard),
        ..DiscoverKeywordArgs::default()
    })
}

fn gain_pick(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    match discovered_keyword(ctx) {
        Some(keyword) => vec![grant_keyword(GrantKeywordArgs {
            target: TargetSpec::SelfCard,
            keyword,
        })],
        None => vec![],
    }
}

/// R5261003: after an attack on the enemy hero it survived, it evolves.
fn evolves_after_hitting_the_hero(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let Some(combat) = after_attack_of(ctx) else {
        return vec![];
    };
    let enemy_hero = format!("hero-{}", opponent_of(ctx.controller).as_str());
    if combat.target_id != enemy_hero {
        return vec![];
    }
    vec![evolve(json_as(json!({ "target": { "of": "self" } })))]
}

fn fledgeling(twice: bool) -> Script {
    let mut resume: IndexMap<&'static str, Hook> = IndexMap::new();
    if twice {
        resume.insert(
            FIRST,
            hook(|ctx| {
                let mut effects = gain_pick(ctx);
                effects.push(discover(SECOND));
                effects
            }),
        );
        resume.insert(SECOND, hook(gain_pick));
    } else {
        resume.insert(FIRST, hook(gain_pick));
    }
    Script {
        after_attack: Some(hook(evolves_after_hitting_the_hero)),
        evolve: Some(hook(|_ctx| vec![discover(FIRST)])),
        resume,
        static_flags: Some(StaticFlags {
            endless_evolve: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: fledgeling(false),
        radiant: fledgeling(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SPONGE: &str = "stand-in (1) 0/30";

    fn board(radiant: bool, theirs: Value) -> Scenario {
        scenario(json!({
            "seed": "vicious-fledgeling",
            "p1": {
                "field": [{ "def": ID, "lane": 1, "radiant": radiant }],
                "hand": [FILLER],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "field": theirs, "library": filler(6) },
        }))
    }

    fn has(s: &Scenario, card: &CardInstance, name: &str) -> bool {
        s.stats(card).keywords.iter().any(|keyword| keyword.kind().as_str() == name)
    }

    fn keyword_offer(s: &Scenario) -> Vec<String> {
        let pending = must(s.state().pending.clone(), "an open Discover");
        assert_eq!(pending.kind, PromptKind::Discover);
        assert_eq!(pending.player_id, P1);
        s.prompt_modes()
    }

    fn pick_first(s: &mut Scenario) -> String {
        let modes = keyword_offer(s);
        let first = must(modes.first().cloned(), "a keyword offered");
        s.answer(pick::mode(&first));
        first
    }

    fn offers_combat_keywords_it_lacks(s: &Scenario, fledgeling: &CardInstance) {
        let pool: Vec<String> = jackioh_engine::effects::random_pool_keywords()
            .iter()
            .map(|keyword| keyword.kind().as_str().to_string())
            .collect();
        let modes = keyword_offer(s);
        assert_eq!(modes.len(), DISCOVER_OPTIONS as usize);
        for mode in nonempty(modes, "the offered keywords") {
            assert!(pool.contains(&mode), "{mode} is a combat keyword (R21)");
            assert!(!has(s, fledgeling, &mode), "{mode} is one it lacks");
        }
    }

    /// S+ #3 High Evolutionary: "Your evolutions trigger twice" (R3536003).
    const HIGH_EVOLUTIONARY: &str = "stinkyscapeplus-003";

    /// Every Discover open now answered with its first option, until none is open: the keywords gained.
    fn pick_all(s: &mut Scenario) -> Vec<String> {
        let mut picked: Vec<String> = Vec::new();
        while s.state().pending.is_some() {
            picked.push(pick_first(s));
        }
        picked
    }

    /// R5261003: a forced attack on the enemy hero, its owner's turn or not, evolves it as a declared one does.
    fn a_forced_attack_on_the_hero_evolves_it(radiant: bool) {
        let mut s = board(radiant, json!([]));
        let fledgeling = s.unit_at(P1, 1);
        let attacker = TargetSpec::Instance {
            instance_id: fledgeling.id.clone(),
        };
        let forced = jackioh_engine::effects::forced_attack_random(ForcedAttackRandomArgs {
            attacker,
            among: None,
            times: None,
        });
        let events = run_as(&mut s, forced, P1);
        let attacks: Vec<bool> = collect_events!(events, GameEvent::AttackDeclared { attacker_id, target_id, forced, .. } if *attacker_id == fledgeling.id && target_id == "hero-p2" => *forced);
        assert_eq!(attacks, vec![true], "one forced attack, on the enemy hero");
        let evolved = events
            .iter()
            .filter(|event| event.event_type() == GameEventType::Evolved)
            .count();
        assert_eq!(evolved, 1, "it evolved");
        let picked = pick_all(&mut s);
        assert_eq!(picked.len(), if radiant { 2 } else { 1 });
        for keyword in nonempty(picked, "the keywords gained") {
            assert!(has(&s, &fledgeling, &keyword), "it gained {keyword}");
        }
    }

    /// R3536003: under "your evolutions trigger twice" it evolves once and its Evolve text runs twice, each
    /// run its own Discover (two each on the Radiant face).
    fn the_multiplier_runs_its_evolve_text_twice(radiant: bool) {
        let mut s = scenario(json!({
            "seed": "vicious-fledgeling-twice",
            "p1": {
                "field": [{ "def": ID, "lane": 1, "radiant": radiant }, { "def": HIGH_EVOLUTIONARY, "lane": 2 }],
                "hand": [FILLER],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        let fledgeling = s.unit_at(P1, 1);
        s.attack(&fledgeling, "hero");
        let picked = pick_all(&mut s);
        assert_eq!(s.count(GameEventType::Evolved), 1, "one evolution");
        assert_eq!(picked.len(), if radiant { 4 } else { 2 }, "{picked:?}");
        let mut distinct = picked.clone();
        distinct.sort();
        distinct.dedup();
        assert_eq!(
            distinct.len(),
            picked.len(),
            "no keyword it holds is offered again: {picked:?}"
        );
        for keyword in nonempty(picked, "the keywords gained") {
            assert!(has(&s, &fledgeling, &keyword), "it gained {keyword}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5261003_a_forced_attack_on_the_enemy_hero_evolves_it_too() {
            a_forced_attack_on_the_hero_evolves_it(false);
        }

        #[test]
        fn r3536003_your_evolutions_trigger_twice_runs_its_evolve_text_twice() {
            the_multiplier_runs_its_evolve_text_twice(false);
        }

        #[test]
        fn declares_no_tuned_numbers() {
            assert!(crate::card_def(ID).params.is_none());
        }

        #[test]
        fn r5261003_after_it_attacks_the_enemy_hero_it_discovers_a_combat_keyword_and_gains_it() {
            let mut s = board(false, json!([]));
            let fledgeling = s.unit_at(P1, 1);
            s.attack(&fledgeling, "hero");
            offers_combat_keywords_it_lacks(&s, &fledgeling);
            let picked = pick_first(&mut s);
            assert!(has(&s, &fledgeling, &picked), "it gained {picked}");
            assert!(s.state().pending.is_none(), "one Discover on the base face");
        }

        #[test]
        fn r5261003_attacking_a_unit_evolves_nothing() {
            let mut s = board(false, json!([SPONGE]));
            let fledgeling = s.unit_at(P1, 1);
            let sponge = s.unit_at(P2, 1);
            s.attack(&fledgeling, &sponge);
            assert!(s.state().pending.is_none(), "no Discover");
            assert_eq!(s.count(GameEventType::Evolved), 0);
        }

        #[test]
        fn r5236030_endless_evolve_it_evolves_again_after_each_attack_on_the_hero() {
            let mut s = board(false, json!([]));
            let fledgeling = s.unit_at(P1, 1);
            s.attack(&fledgeling, "hero");
            let first = pick_first(&mut s);
            s.end_turn();
            s.end_turn();
            s.attack(&fledgeling, "hero");
            assert_eq!(s.count(GameEventType::Evolved), 2, "it evolved a second time");
            let modes = keyword_offer(&s);
            assert!(!modes.contains(&first), "the keyword it gained is not offered again");
            let second = pick_first(&mut s);
            assert!(has(&s, &fledgeling, &first));
            assert!(has(&s, &fledgeling, &second));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5261003_after_it_attacks_the_enemy_hero_it_discovers_a_combat_keyword_then_another() {
            let mut s = board(true, json!([]));
            let fledgeling = s.unit_at(P1, 1);
            s.attack(&fledgeling, "hero");
            offers_combat_keywords_it_lacks(&s, &fledgeling);
            let first = pick_first(&mut s);
            assert!(has(&s, &fledgeling, &first));
            let modes = keyword_offer(&s);
            assert!(!modes.contains(&first), "the second Discover leaves out the first pick");
            let second = pick_first(&mut s);
            assert!(has(&s, &fledgeling, &first));
            assert!(has(&s, &fledgeling, &second), "it gained both");
            assert!(s.state().pending.is_none(), "two Discovers in all");
        }

        #[test]
        fn r5261003_a_forced_attack_on_the_enemy_hero_evolves_it_too() {
            a_forced_attack_on_the_hero_evolves_it(true);
        }

        #[test]
        fn r3536003_your_evolutions_trigger_twice_runs_its_evolve_text_twice() {
            the_multiplier_runs_its_evolve_text_twice(true);
        }

        #[test]
        fn r5236030_endless_evolve_it_evolves_again_after_each_attack_on_the_hero() {
            let mut s = board(true, json!([]));
            let fledgeling = s.unit_at(P1, 1);
            s.attack(&fledgeling, "hero");
            let first = pick_all(&mut s);
            assert_eq!(first.len(), 2, "two Discovers on the Radiant face");
            s.end_turn();
            s.end_turn();
            s.attack(&fledgeling, "hero");
            assert_eq!(s.count(GameEventType::Evolved), 2, "it evolved a second time");
            let modes = keyword_offer(&s);
            assert!(
                first.iter().all(|keyword| !modes.contains(keyword)),
                "what it gained is not offered again"
            );
            let second = pick_all(&mut s);
            assert_eq!(second.len(), 2, "two Discovers again");
            for keyword in nonempty([first, second].concat(), "the keywords gained") {
                assert!(has(&s, &fledgeling, &keyword), "it holds {keyword}");
            }
        }

        #[test]
        fn r5261003_attacking_a_unit_evolves_nothing() {
            let mut s = board(true, json!([SPONGE]));
            let fledgeling = s.unit_at(P1, 1);
            let sponge = s.unit_at(P2, 1);
            s.attack(&fledgeling, &sponge);
            assert!(s.state().pending.is_none(), "no Discover");
        }
    }
}
