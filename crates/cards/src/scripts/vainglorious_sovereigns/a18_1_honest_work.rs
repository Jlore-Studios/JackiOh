//! SPEC §8.16 VS #A18.1 Honest Work, an Artifact (R6063413, R6063400, R6063205, R6063204, §6.3 Discover).
//! Start of game (R6063204): the opponent Discovers one of their Obtainable artifacts (`discover_artifact` over
//! their live ones with `only`, R6063413; Obtainable is every artifact the census does not list Unobtainable,
//! R6063400), the opponent choosing. Base: the pick is disabled. Radiant: the pick stays and every other
//! Obtainable artifact of theirs is disabled, an Unobtainable one left as it is. With no Obtainable artifact
//! nothing is asked (R6063205).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-a18-1";

/// The resume step the Discover's answer re-enters.
pub(crate) const PICKED: &str = "picked";

/// R6063413: the live artifacts of `seat`'s opponent that are Obtainable, in zone order.
pub(crate) fn obtainable_of_the_opponent(state: &GameState, seat: PlayerId) -> Vec<String> {
    live_artifacts_of(state, seat.opponent())
        .filter(|card| {
            let def = def_of(Some(state), &card.def_id);
            !crate::census::is_unobtainable(def.set.as_str(), &def.index)
        })
        .map(|card| card.id.clone())
        .collect()
}

/// The Discover over the opponent's Obtainable artifacts, resumed at `PICKED`.
pub(crate) fn discover_obtainable(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    vec![discover_artifact(DiscoverArtifactArgs {
        step: PICKED.to_string(),
        only: Some(obtainable_of_the_opponent(&*ctx.state, ctx.controller)),
        ..DiscoverArtifactArgs::default()
    })]
}

/// "Every other one is disabled": the opponent's Obtainable artifacts but the pick.
pub(crate) fn disable_the_others(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let kept = chosen_artifact(ctx);
    obtainable_of_the_opponent(&*ctx.state, ctx.controller)
        .into_iter()
        .filter(|id| kept.as_ref() != Some(id))
        .map(|id| disable_artifact(DisableArtifactArgs { instance_id: Some(id) }))
        .collect()
}

fn honest_work(radiant: bool) -> Script {
    Script {
        start_of_game: Some(hook(discover_obtainable)),
        resume: [(
            PICKED,
            hook(move |ctx| {
                if radiant {
                    disable_the_others(ctx)
                } else {
                    vec![disable_artifact(DisableArtifactArgs::default())]
                }
            }),
        )]
        .into_iter()
        .collect(),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: honest_work(false),
        radiant: honest_work(true),
    }
}

/// The test seats: p1 holds two Obtainable artifacts and an Unobtainable Boss Aura, p2 the card under test.
#[cfg(test)]
pub(crate) mod seats {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    /// Lucky Clover, Obtainable.
    pub(crate) const CLOVER: &str = "vainglorioussovereigns-a6-1";
    /// Purge, Obtainable.
    pub(crate) const PURGE: &str = "vainglorioussovereigns-a17-2";
    /// Strong Aura, Unobtainable.
    pub(crate) const STRONG_AURA: &str = "vainglorioussovereigns-o3";

    pub(crate) fn begun(seed: &str, id: &str, radiant: bool) -> Scenario {
        crate::begun_with_artifacts(
            seed,
            &[(CLOVER, false), (PURGE, false), (STRONG_AURA, false)],
            &[(id, radiant)],
        )
    }

    /// p1's artifact of `def`.
    pub(crate) fn of(s: &Scenario, def: &str) -> String {
        must(
            artifacts_of(s.state(), P1).iter().find(|card| card.def_id == def),
            "p1's artifact",
        )
        .id
        .clone()
    }

    /// p1's artifacts, each with whether it is disabled, in zone order.
    pub(crate) fn disabled(s: &Scenario) -> Vec<(String, bool)> {
        artifacts_of(s.state(), P1)
            .iter()
            .map(|card| (card.def_id.clone(), is_disabled(card)))
            .collect()
    }

    /// The open Discover's offers, as p1's artifacts' catalog ids, sorted; it is p1's to answer.
    pub(crate) fn offered(s: &Scenario) -> Vec<String> {
        let pending = must(s.state().pending.clone(), "the Discover is open");
        assert_eq!(pending.player_id, P1, "the opponent chooses");
        assert_eq!(pending.kind, PromptKind::Discover);
        let mut offered: Vec<String> = pending
            .options
            .iter()
            .filter_map(|option| match &option.selection {
                Selection::Instance { instance_id } => Some(s.card(instance_id.as_str()).def_id.clone()),
                _ => None,
            })
            .collect();
        offered.sort();
        offered
    }

    pub(crate) fn flags(pairs: &[(&str, bool)]) -> Vec<(String, bool)> {
        pairs.iter().map(|(id, off)| ((*id).to_string(), *off)).collect()
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use super::ID;
    use super::seats::{CLOVER, PURGE, STRONG_AURA, begun, disabled, flags, of, offered};

    mod base {
        use super::*;

        #[test]
        fn r6063413_the_opponent_discovers_an_obtainable_artifact_and_it_is_disabled() {
            let mut s = begun("honest-work", ID, false);
            assert_eq!(offered(&s), vec![PURGE.to_string(), CLOVER.to_string()], "no Boss Aura on offer");
            let clover = of(&s, CLOVER);
            s.answer(pick::id(&clover));
            assert_eq!(disabled(&s), flags(&[(CLOVER, true), (PURGE, false), (STRONG_AURA, false)]));
        }

        #[test]
        fn r6063413_with_nothing_obtainable_nothing_is_asked() {
            let s = crate::begun_with_artifacts("honest-work-none", &[(STRONG_AURA, false)], &[(ID, false)]);
            assert!(s.state().pending.is_none());
            assert_eq!(disabled(&s), flags(&[(STRONG_AURA, false)]));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063413_the_pick_stays_and_every_other_obtainable_one_is_disabled() {
            let mut s = begun("honest-work-radiant", ID, true);
            assert_eq!(offered(&s), vec![PURGE.to_string(), CLOVER.to_string()]);
            let clover = of(&s, CLOVER);
            s.answer(pick::id(&clover));
            assert_eq!(disabled(&s), flags(&[(CLOVER, false), (PURGE, true), (STRONG_AURA, false)]));
        }
    }
}
