//! SPEC §8.16 VG #194 Diamond Hands (R5865100, R7772000, R1840005).
//! `StaticFlags.holds_at_half` (R7772000): the first hit that would take each of its controller's Units below
//! half its max Health leaves it at half, once a Unit, and gains its declared `credits`. The Radiant face's
//! Cry draws a card.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-194";

/// The declared `credits` each face prints (R386).
const CREDITS: i32 = 1;
const RADIANT_CREDITS: i32 = 3;
/// The Radiant Credits through #8853.
const RADIANT_CREDITS_BEFORE_8853: i32 = 10;

fn hands(credits: i32, draws: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            holds_at_half: Some(credits),
            ..StaticFlags::default()
        }),
        cry: draws.then(|| hook(|_ctx| vec![draw(json_as(json!({ "count": 1 })))])),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: hands(CREDITS, false),
        radiant: hands(RADIANT_CREDITS, true),
    }
}

/// R767000: the Radiant Credits before the Radiant pass (#8853).
pub fn script_before_8853() -> CardScripts {
    CardScripts {
        base: hands(CREDITS, false),
        radiant: hands(RADIANT_CREDITS_BEFORE_8853, true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_8853};
    use crate::testing::*;

    const MINE: &str = "stand-in (1) 1/10";
    const HITTER: &str = "stand-in (1) 8/8";

    fn held(radiant: bool, credits: i32) {
        let mut s = scenario(json!({
            "seed": "diamond-hands",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": [MINE], "library": crate::filler(3), "mana": 10 },
            "p2": { "hand": [FILLER], "field": [HITTER, HITTER], "library": crate::filler(3) },
        }));
        s.play(ID, json!({}));
        if radiant {
            assert_eq!(s.hand(P1).len(), 2, "its Cry drew a card");
        }
        s.end_turn();
        let mine = s.unit_at(P1, 1).id;
        let first = s.unit_at(P2, 1).id;
        s.attack(&first, &mine);
        assert_eq!(s.unit_at(P1, 1).damage, 5, "8 damage cut to leave it at half of 10");
        assert_eq!(market_credits_of(s.state(), P1), credits);
        let second = s.unit_at(P2, 2).id;
        s.attack(&second, &mine);
        s.expect_in_zone(mine.as_str(), "graveyard");
        assert_eq!(market_credits_of(s.state(), P1), credits, "once a Unit");
    }

    #[test]
    fn r7772000_base_the_first_hit_below_half_stops_at_half_and_gains_1_credit() {
        held(false, 1);
    }

    #[test]
    fn r7772000_radiant_the_first_hit_below_half_stops_at_half_gains_3_credits_and_its_cry_draws() {
        held(true, 3);
    }

    #[test]
    fn r767000_the_script_before_8853_gains_10_on_its_radiant_face() {
        crate::under_kept(ID, script_before_8853(), || held(true, 10));
    }
}
