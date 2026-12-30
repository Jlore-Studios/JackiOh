//! SPEC §8.20 JJ #11 Mythmaker.
//! Prophet (§19.4).

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-011";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|ctx| {
            let amount = param(&*ctx, "prophet");
            vec![invoke(JlardsAmountArgs { amount, player: None })]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const KILL: &str = "core-016"; // Hit Job: the removal

    /// The Prophet its controller has once this dies.
    fn prophet_after(radiant: bool) -> i32 {
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": ID, "lane": 3, "radiant": radiant }] },
            "p2": { "hand": [KILL] },
            "active": "p2",
        }));
        let unit = s.unit_at(PlayerId::P1, 3).id;
        s.jlards().play(KILL, pick::targets(pick::id(&unit)));
        jackioh_engine::jlards::prophet_of(s.state(), PlayerId::P1)
    }

    #[test]
    fn base_invokes_as_it_dies() {
        assert_eq!(prophet_after(false), 2);
    }

    #[test]
    fn radiant_invokes_twice_as_much() {
        assert_eq!(prophet_after(true), 4);
    }
}
