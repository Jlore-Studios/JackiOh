//! SPEC §8.16 VS #A6.1 Lucky Clover, an Artifact (R987, R3140000, R6063203).
//! "You have Luck X" from its zone: the `luck` static flag, each face's flag its printed `luck` (4, Radiant 8),
//! moved as tunes move it (`params::declared_or`, R386), which `query::luck_of` sums over its seat's acting
//! texts, artifacts among them (R6063203), so every best-of roll its seat's cards make rolls X more times (R987).
//! The engine kept the read when Feng Shui stopped giving Luck (R3140000).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-a6-1";

/// The base face's printed Luck: the declared `luck`'s base value, which `params::declared_or` moves by its tunes.
const PRINTED_LUCK: i32 = 4;
/// The Radiant face's printed Luck: the declared `luck`'s Radiant value.
const PRINTED_RADIANT_LUCK: i32 = 8;

fn clover(luck: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            luck: Some(luck),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: clover(PRINTED_LUCK),
        radiant: clover(PRINTED_RADIANT_LUCK),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    fn held(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "lucky-clover",
            "p1": { "library": crate::filler(4), "artifacts": [{ "def": ID, "radiant": radiant }] },
            "p2": { "library": crate::filler(4) },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn r987_its_seat_has_luck_4() {
            let s = held(false);
            assert_eq!(luck_of(s.state(), P1), 4);
            assert_eq!(luck_of(s.state(), P2), 0, "the opponent has none");
            assert_eq!(s.view(P1).you.luck, Some(4), "shown beside the hero");
        }

        #[test]
        fn r6063205_disabled_it_gives_none() {
            let mut s = held(false);
            let clover = artifacts_of(s.state(), P1)[0].id.clone();
            jackioh_engine::state::find_instance_mut(s.state_mut(), &clover)
                .expect("the artifact")
                .disabled = Some(true);
            assert_eq!(luck_of(s.state(), P1), 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r987_its_seat_has_luck_8() {
            let s = held(true);
            assert_eq!(luck_of(s.state(), P1), 8);
            assert_eq!(luck_of(s.state(), P2), 0);
        }
    }
}
