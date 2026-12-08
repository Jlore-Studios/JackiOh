//! SPEC §8.16 VS #A18.2 Bootstraps, an Artifact, Unobtainable (R6063413, R6063400, R6063205, R6063204).
//! Start of game (R6063204), Honest Work's (VS #A18.1) shape: base, the opponent Discovers one of their
//! Obtainable artifacts, which stays, and every other Obtainable one of theirs is disabled (Honest Work's
//! Radiant face); Radiant, no Discover: every Obtainable artifact the opponent holds is disabled. An
//! Unobtainable one is always left as it is (R6063413).

use jackioh_engine::prelude::*;

use super::a18_1_honest_work::{PICKED, disable_the_others, discover_obtainable, obtainable_of_the_opponent};

pub const ID: &str = "vainglorioussovereigns-a18-2";

fn bootstraps() -> Script {
    Script {
        start_of_game: Some(hook(discover_obtainable)),
        resume: [(PICKED, hook(disable_the_others))].into_iter().collect(),
        ..Script::default()
    }
}

fn radiant_bootstraps() -> Script {
    Script {
        start_of_game: Some(hook(|ctx| {
            obtainable_of_the_opponent(&*ctx.state, ctx.controller)
                .into_iter()
                .map(|id| disable_artifact(DisableArtifactArgs { instance_id: Some(id) }))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: bootstraps(),
        radiant: radiant_bootstraps(),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use super::super::a18_1_honest_work::seats::{CLOVER, PURGE, STRONG_AURA, begun, disabled, flags, of, offered};
    use super::ID;

    mod base {
        use super::*;

        #[test]
        fn r6063413_the_pick_stays_and_every_other_obtainable_one_is_disabled() {
            let mut s = begun("bootstraps", ID, false);
            assert_eq!(offered(&s), vec![PURGE.to_string(), CLOVER.to_string()]);
            let purge = of(&s, PURGE);
            s.answer(pick::id(&purge));
            assert_eq!(disabled(&s), flags(&[(CLOVER, true), (PURGE, false), (STRONG_AURA, false)]));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063413_every_obtainable_artifact_is_disabled_unasked() {
            let s = begun("bootstraps-radiant", ID, true);
            assert!(s.state().pending.is_none(), "no Discover");
            assert_eq!(disabled(&s), flags(&[(CLOVER, true), (PURGE, true), (STRONG_AURA, false)]));
        }
    }
}
