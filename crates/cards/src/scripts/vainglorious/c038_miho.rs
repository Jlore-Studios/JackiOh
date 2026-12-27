//! SPEC §8.16 VG #38 Miho (R8853000, R5865100, R5865020, R5865313, R5865401, R5865402, R5865403, R5865457, R5865754;
//! R8513000, R8907000, R767000, §6.3, R437, R963, R1140, R5238008).
//! Heroic, in printed order when Mighty, at the normal price but open once its holder has been Unlucky 5
//! times (Radiant twice, the tuned `unlucky`, R5865754) with Miho in hand. Options: Reizan, Charge and Divine
//! Shield; Shingetsu marks 4 random cards of the opponent's hand, stolen at her controller's next turn start;
//! Tsukuyomi Allures an enemy Unit and those beside it; Unguarded brings each delayed effect a turn closer,
//! last when Mighty, so they come due.
//! R9023000: her Unlucky outcomes so far show in hand.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-038";

const REIZAN: &str = "reizan";
const SHINGETSU: &str = "shingetsu";
const TSUKUYOMI: &str = "tsukuyomi";
const UNGUARDED: &str = "unguarded";
const OPTIONS: [&str; 4] = [REIZAN, SHINGETSU, TSUKUYOMI, UNGUARDED];

pub(crate) const UNLUCKY: i32 = 5;
const RADIANT_UNLUCKY: i32 = 2;
const STEAL: i32 = 4;
const STEAL_STEP: &str = "shingetsu";

/// R437: the pending steal's purple mark, as Meditative #76's.
fn steal_mark() -> Value {
    json!({ "mark": "steal", "color": "purple" })
}

fn still_watched(ctx: &EffectContext<'_>) -> Vec<String> {
    ctx.data
        .get(HAND_WATCH_KEY)
        .and_then(Value::as_array)
        .map(|ids| ids.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default()
}

/// Each marked card still in the opponent's hand becomes her controller's (R1140).
fn steal_step(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let ids = still_watched(ctx);
    if ids.is_empty() {
        return vec![];
    }
    vec![give_from_hand(json_as(json!({ "from": "enemy", "ids": ids })))]
}

fn shingetsu(picked: &[String]) -> Vec<Effect> {
    if picked.is_empty() {
        return vec![];
    }
    vec![delay(json_as(json!({
        "at": { "phase": "start", "player": "self" },
        "step": STEAL_STEP,
        "hook": RESUME_HOOK,
        "handWatch": picked,
        "mark": steal_mark(),
    })))]
}

fn tsukuyomi(allured: &[String]) -> Vec<Effect> {
    allured
        .iter()
        .map(|id| allure_unit(AllureUnitArgs { instance_id: Some(id.clone()), random_enemy: None }))
        .collect()
}

fn cry(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let running = heroic_options(ctx, &OPTIONS);
    let picked: Vec<String> = if running.iter().any(|option| option == SHINGETSU) {
        let hand: Vec<String> = zone_cards(ctx.state, opponent_of(ctx.controller), OffFieldZone::Hand)
            .into_iter()
            .map(|card| card.id)
            .collect();
        let marks = usize::try_from(param_or(&*ctx, "steal", STEAL)).unwrap_or_default();
        ctx.rng.shuffle(&hand).into_iter().take(marks).collect()
    } else {
        Vec::new()
    };
    let allured: Vec<String> = if running.iter().any(|option| option == TSUKUYOMI) {
        let chosen = json_as(json!({ "of": "chosen" }));
        match instance_of(ctx, &chosen) {
            Some(unit) => std::iter::once(unit.id.clone())
                .chain(
                    adjacent_to(ctx, &chosen, &json_as(json!({ "side": "enemy" })))
                        .into_iter()
                        .map(|card| card.id),
                )
                .collect(),
            None => Vec::new(),
        }
    } else {
        Vec::new()
    };
    heroic_option_effects(ctx, &OPTIONS, |option| match option {
        SHINGETSU => shingetsu(&picked),
        TSUKUYOMI => tsukuyomi(&allured),
        UNGUARDED => vec![bring_effects_forward()],
        _ => vec![],
    })
}

pub(crate) fn face(unlucky: i32) -> Script {
    let mut tsukuyomi_target = TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }));
    tsukuyomi_target.for_modes = Some(vec![TSUKUYOMI.to_string(), MIGHTY.to_string()]);
    Script {
        modes: vec![heroic_modes(&OPTIONS)],
        targets: vec![tsukuyomi_target],
        static_flags: Some(json_as(json!({ "mighty": { "unlucky": unlucky } }))),
        conditional_keywords: Some(keywords_by_option(vec![(REIZAN, vec![Keyword::Charge, Keyword::DivineShield])])),
        cry: Some(hook(cry)),
        resume: IndexMap::from([(STEAL_STEP, hook(steal_step))]),
        preview: Some(preview()),
        ..Script::default()
    }
}

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Hand {
            return vec![];
        }
        let unlucky = ctx.self_.heroic.as_ref().and_then(|memory| memory.unlucky).unwrap_or(0);
        vec![count_preview("while this is in your hand", unlucky)]
    })
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(UNLUCKY),
        radiant: face(RADIANT_UNLUCKY),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;
    use jackioh_engine::heroic::HeroicMemory;

    use super::*;

    const MARKS: usize = 4;

    fn board(radiant: bool, theirs: Value, their_hand: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": "miho",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "mana": 10, "library": filler(6) },
            "p2": { "hand": their_hand, "field": theirs, "mana": 10, "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn miho(s: &Scenario) -> CardInstance {
        s.card(ID).clone()
    }

    fn unlucky_in_hand(s: &mut Scenario, times: i32) {
        s.card_mut(ID).heroic = Some(HeroicMemory { unlucky: Some(times), ..HeroicMemory::default() });
    }

    fn back_to_p1(s: &mut Scenario) {
        s.end_turn();
        s.end_turn();
        assert_eq!(s.state().active, P1);
    }

    #[test]
    fn the_unlucky_constants_are_the_catalogs_param() {
        let def = card_def(ID);
        let param = def.params.iter().flatten().find(|param| param.key == "unlucky").expect("an unlucky param");
        assert_eq!((param.base, param.radiant), (UNLUCKY, RADIANT_UNLUCKY));
    }

    #[test]
    fn reizan_gives_charge_and_divine_shield() {
        for radiant in [false, true] {
            let mut s = board(radiant, json!([]), json!(filler(1)));
            s.play(ID, json!({ "modes": [REIZAN] }));
            let keywords = s.stats(miho(&s)).keywords;
            assert!(keywords.contains(&Keyword::Charge));
            assert!(keywords.contains(&Keyword::DivineShield));
        }
    }

    #[test]
    fn r5865401_mighty_spends_mihos_printed_cost_and_no_premium() {
        let mut s = board(false, json!([VANILLA]), json!(filler(1)));
        let target = s.unit_at(P2, 1);
        unlucky_in_hand(&mut s, UNLUCKY);
        let before = s.state().players.p1.mana.current;
        s.play(ID, json!({ "embiggen": true, "modes": [MIGHTY], "targets": pick::instance(&target) }));
        let CardCost::Fixed(cost) = card_def(ID).cost else { panic!("Miho prints a fixed cost") };
        assert_eq!(before - s.state().players.p1.mana.current, cost);
    }

    /// Shingetsu: 4 of the opponent's 5 hand cards are marked and stolen at p1's next turn start.
    #[test]
    fn shingetsu_steals_four_marked_hand_cards_next_turn() {
        let mut s = board(false, json!([]), json!(filler(5)));
        let theirs: Vec<String> = s.hand(P2).into_iter().map(|card| card.id).collect();
        s.play(ID, json!({ "modes": [SHINGETSU] }));
        let watched = s.state().delayed[0].hand_watch.clone().expect("a hand watch");
        assert_eq!(watched.len(), MARKS);
        back_to_p1(&mut s);
        let mine: Vec<String> = s.hand(P1).into_iter().map(|card| card.id).collect();
        let stolen = theirs.iter().filter(|id| mine.contains(id)).count();
        assert_eq!(stolen, MARKS);
    }

    /// Shingetsu: a marked card that left the opponent's hand before the steal stays theirs.
    #[test]
    fn shingetsu_leaves_a_marked_card_that_left_the_hand() {
        let mut s = board(false, json!([]), json!(filler(4)));
        let theirs: Vec<String> = s.hand(P2).into_iter().map(|card| card.id).collect();
        s.play(ID, json!({ "modes": [SHINGETSU] }));
        s.end_turn();
        let played = theirs[0].clone();
        s.play(played.as_str(), json!({}));
        assert!(!s.hand(P2).iter().any(|card| card.id == played), "it left the hand");
        s.end_turn();
        assert_eq!(s.state().active, P1);
        let mine: Vec<String> = s.hand(P1).into_iter().map(|card| card.id).collect();
        assert!(!mine.contains(&played), "the played card is not stolen");
        assert_eq!(theirs.iter().filter(|id| mine.contains(id)).count(), MARKS - 1, "the three still held");
    }

    /// Unguarded alone brings an earlier Miho's pending Shingetsu steal forward to now.
    #[test]
    fn unguarded_alone_brings_a_pending_steal_forward() {
        let mut s = scenario(json!({
            "seed": "miho",
            "p1": { "hand": [ID, ID, FILLER], "mana": 10, "library": filler(6) },
            "p2": { "hand": filler(4), "mana": 10, "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let theirs: Vec<String> = s.hand(P2).into_iter().map(|card| card.id).collect();
        let mihos: Vec<String> = s.hand(P1).into_iter().filter(|card| card.def_id == ID).map(|card| card.id).collect();
        s.play(mihos[0].as_str(), json!({ "modes": [SHINGETSU] }));
        assert_eq!(s.state().delayed.len(), 1, "the steal waits for p1's next turn");
        s.play(mihos[1].as_str(), json!({ "modes": [UNGUARDED] }));
        assert!(s.state().delayed.is_empty(), "the steal came due");
        let mine: Vec<String> = s.hand(P1).into_iter().map(|card| card.id).collect();
        assert_eq!(theirs.iter().filter(|id| mine.contains(id)).count(), MARKS, "stolen now");
    }

    /// Tsukuyomi: the declared enemy Unit and both beside it are Allured, stolen at p1's next turn start.
    #[test]
    fn tsukuyomi_allures_a_unit_and_those_beside_it() {
        let mut s = board(false, json!([VANILLA, VANILLA, VANILLA, VANILLA]), json!(filler(1)));
        let (left, middle, right, far) = (s.unit_at(P2, 1), s.unit_at(P2, 2), s.unit_at(P2, 3), s.unit_at(P2, 4));
        s.play(ID, json!({ "modes": [TSUKUYOMI], "targets": pick::instance(&middle) }));
        assert_eq!(s.state().delayed.len(), 3);
        back_to_p1(&mut s);
        for unit in [&left, &middle, &right] {
            assert_eq!(s.card(unit).controller, P1, "{} stolen", unit.id);
        }
        assert_eq!(s.card(&far).controller, P2);
    }

    /// R5865401: Mighty is closed until its holder has been Unlucky 5 times with Miho in hand.
    #[test]
    fn mighty_opens_after_five_unlucky_outcomes_in_hand() {
        let mut s = board(false, json!([]), json!(filler(1)));
        let id = miho(&s).id;
        let offers = |s: &Scenario| {
            plays_in(s.state(), P1, &id)
                .into_iter()
                .any(|action| matches!(action, ActionBody::Play { embiggen: Some(true), .. }))
        };
        unlucky_in_hand(&mut s, UNLUCKY - 1);
        assert!(!offers(&s));
        unlucky_in_hand(&mut s, UNLUCKY);
        assert!(offers(&s));
    }

    #[test]
    fn r8513000_met_unlucky_plays_only_mighty() {
        for (radiant, need) in [(false, UNLUCKY), (true, RADIANT_UNLUCKY)] {
            let mut s = board(radiant, json!([VANILLA]), json!(filler(1)));
            let id = miho(&s).id;
            unlucky_in_hand(&mut s, need - 1);
            assert_eq!(embiggens_in(s.state(), P1, &id), vec![false], "radiant {radiant}: shut");
            unlucky_in_hand(&mut s, need);
            assert_eq!(embiggens_in(s.state(), P1, &id), vec![true], "radiant {radiant}: only Mighty");
            s.expect_refused_with(|s| s.play(id.as_str(), json!({ "modes": [REIZAN] })), "is played Mighty now");
            let target = s.unit_at(P2, 1);
            s.play(id.as_str(), json!({ "embiggen": true, "modes": [MIGHTY], "targets": pick::instance(&target) }));
            let options = miho(&s).heroic.and_then(|memory| memory.options).unwrap_or_default();
            assert_eq!(options.len(), OPTIONS.len(), "radiant {radiant}: every option");
        }
    }

    #[test]
    fn r8513000_the_script_kept_for_before_8513_offers_the_choice() {
        crate::under_kept(ID, crate::history::miho_before_8513(), || {
            let mut s = board(false, json!([]), json!(filler(1)));
            let id = miho(&s).id;
            unlucky_in_hand(&mut s, UNLUCKY);
            assert_eq!(embiggens_in(s.state(), P1, &id), vec![false, true]);
            s.play(id.as_str(), json!({ "modes": [REIZAN] }));
            assert!(s.stats(miho(&s)).keywords.contains(&Keyword::Charge));
        });
    }

    /// P1 with Miho and a DC Glitch, `counted` Unlucky outcomes in; the Glitch is played.
    fn glitch(seed: &str, counted: Option<i32>) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [ID, "vainglorious-082", FILLER], "mana": 10, "library": filler(6) },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        if let Some(times) = counted {
            unlucky_in_hand(&mut s, times);
            s.state_mut().players[P1].unlucky = Some(times);
        }
        s.play("vainglorious-082", json!({}));
        s
    }

    fn immune(s: &Scenario) -> bool {
        s.state().players[P1].mods.iter().any(|held| matches!(held.kind, ModifierKind::HeroImmune))
    }

    fn count_in_hand(s: &Scenario) -> i32 {
        miho(s).heroic.and_then(|memory| memory.unlucky).unwrap_or(0)
    }

    #[test]
    fn r8907000_dc_glitch_counts_unless_immune() {
        let (mut banned, mut nothing, mut won) = (0, 0, 0);
        for n in 0..60 {
            let s = glitch(&format!("miho-glitch-{n}"), None);
            let failed = !immune(&s);
            assert_eq!(count_in_hand(&s), i32::from(failed), "seed {n}");
            match (failed, s.state().result.is_some()) {
                (true, true) => banned += 1,
                (true, false) => nothing += 1,
                (false, _) => won += 1,
            }
        }
        assert!(banned > 0 && nothing > 0 && won > 0, "{banned} {nothing} {won}");
    }

    /// The count standing before the roll opens nothing either.
    #[test]
    fn r8907000_r767000_the_kept_scripts_count_no_failed_roll() {
        for kept in [crate::history::miho_before_8907, crate::history::miho_before_8513] {
            crate::under_kept(ID, kept(), || {
                for counted in [None, Some(1)] {
                    let mut failed = 0;
                    for n in 0..20 {
                        let s = glitch(&format!("miho-glitch-{n}"), counted);
                        failed += i32::from(!immune(&s));
                        assert_eq!(count_in_hand(&s), counted.unwrap_or(0), "seed {n}");
                        assert_eq!(s.state().players[P1].unlucky, counted, "seed {n}");
                    }
                    assert!(failed > 0, "some roll failed");
                }
            });
        }
    }

    /// R5865754: a tuned `unlucky` moves the count Mighty waits for, down and up.
    #[test]
    fn r5865754_mighty_waits_for_the_tuned_unlucky_count() {
        for (steps, need) in [(-2, UNLUCKY - 2), (1, UNLUCKY + 1)] {
            let mut s = board(false, json!([]), json!(filler(1)));
            let id = miho(&s).id;
            jackioh_engine::params::step_param(s.card_mut(ID), "unlucky", steps);
            let offers = |s: &Scenario| {
                plays_in(s.state(), P1, &id)
                    .into_iter()
                    .any(|action| matches!(action, ActionBody::Play { embiggen: Some(true), .. }))
            };
            unlucky_in_hand(&mut s, need - 1);
            assert!(!offers(&s), "steps {steps}: closed at {}", need - 1);
            unlucky_in_hand(&mut s, need);
            assert!(offers(&s), "steps {steps}: open at {need}");
        }
    }

    /// R5865457: Mighty runs Unguarded last, so Shingetsu's steal and Tsukuyomi's Allure happen now.
    #[test]
    fn r5865457_mighty_unguarded_brings_the_steals_forward_to_now() {
        let mut s = board(true, json!([VANILLA]), json!(filler(4)));
        let theirs: Vec<String> = s.hand(P2).into_iter().map(|card| card.id).collect();
        let target = s.unit_at(P2, 1);
        unlucky_in_hand(&mut s, RADIANT_UNLUCKY);
        s.play(ID, json!({ "embiggen": true, "modes": [MIGHTY], "targets": pick::instance(&target) }));
        assert_eq!(s.card(&target).controller, P1, "Allured now");
        let mine: Vec<String> = s.hand(P1).into_iter().map(|card| card.id).collect();
        assert_eq!(theirs.iter().filter(|id| mine.contains(id)).count(), MARKS, "stolen now");
        let keywords = s.stats(miho(&s)).keywords;
        assert!(keywords.contains(&Keyword::Charge));
        assert!(s.state().delayed.is_empty());
    }

    #[test]
    fn r9023000_in_hand_it_counts_her_unlucky_outcomes() {
        let shown = |n: i32| format!("while this is in your hand {{{n}}}");
        for (radiant, needed) in [(false, UNLUCKY), (true, RADIANT_UNLUCKY)] {
            let mut s = board(radiant, json!([]), json!(filler(1)));
            assert_eq!(braced_in_hand(&s, P1, ID), shown(0));
            for times in [needed - 1, needed] {
                unlucky_in_hand(&mut s, times);
                assert_eq!(braced_in_hand(&s, P1, ID), shown(times));
                assert_eq!(mighty_open(s.state(), &miho(&s)), times == needed);
            }
            unlucky_in_hand(&mut s, 0);
            s.play(ID, json!({ "modes": [REIZAN] }));
            assert_eq!(braced(&s, P1, ID), "", "on the field the count is spent");
        }
    }
}
