//! S T-gellium Gellium (SPEC §7; §3, §5, §6.3; R1840000, R2250000, R2250001, R386, R1840002, R1840001,
//! R2521009, R9455000). A Resource (R1840000) played from hand at (0) for its Credits (R2250000, R2250001). "Heal your
//! hero" is §6.3 Heal on a hero, which has no cap (§3), so it heals past 30.

use jackioh_engine::effects::heal;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-t-gellium";

fn face() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            vec![heal(json_as(
                json!({ "target": { "of": "selfHero" }, "amount": param(&*ctx, "heal") }),
            ))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(),
        radiant: face(),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::effects::{discard, gain_market_credits};
    use crate::testing::*;

    use super::ID;

    fn in_hand(radiant: bool, health: i32) -> Scenario {
        scenario(
            json!({ "p1": { "hand": [card_spec(ID, radiant), FILLER], "health": health } }),
        )
    }

    #[test]
    fn heals_past_30() {
        let mut s = in_hand(false, 20);
        play_resource(&mut s, P1, ID, Value::Null);
        s.expect_health(P1, 24);
        let mut s = in_hand(false, 30);
        play_resource(&mut s, P1, ID, Value::Null);
        s.expect_health(P1, 34);
    }

    #[test]
    fn heal_reads_through_param() {
        let mut s = in_hand(false, 20);
        let id = crate::resources_in_hand(&s, P1)[0].id.clone();
        set_param(s.card_mut(id.as_str()), "heal", 6);
        play_resource(&mut s, P1, ID, Value::Null);
        s.expect_health(P1, 26);
    }

    #[test]
    fn radiant_heals_8() {
        let mut s = in_hand(true, 20);
        play_resource(&mut s, P1, ID, Value::Null);
        s.expect_health(P1, 28);
    }

    /// Its quote in hand, and what `how` pays, with the Marketplace open.
    fn quoted_and_paid(radiant: bool, fused: bool, discarded: bool) -> (i32, i32) {
        let mut s = in_hand(radiant, 20);
        run_as(&mut s, gain_market_credits(json_as(json!({ "amount": 10 }))), P1);
        let id = s.card(ID).id.clone();
        if fused {
            assert_ne!(s.fuse_in(id.as_str(), MENACE).def_id, ID);
        }
        let shown = preview_seen(&s, P1, &id);
        let quote = shown.iter().find(|(label, ..)| label == SELL_QUOTE_LABEL).expect("its quote").1;
        let held = market_credits_of(s.state(), P1);
        if discarded {
            let target = json!({ "target": { "of": "instance", "instanceId": id } });
            run_as(&mut s, discard(json_as(target)), P1);
        } else {
            s.play(id.as_str(), json!({}));
        }
        (quote, market_credits_of(s.state(), P1) - held)
    }

    #[test]
    fn r9455000_fused_it_pays_when_played_and_discarded_and_shows_its_quote() {
        for radiant in [false, true] {
            let plain = quoted_and_paid(radiant, false, false);
            assert!(plain.0 > 0 && plain.0 == plain.1, "{plain:?}");
            for discarded in [false, true] {
                let fused = quoted_and_paid(radiant, true, discarded);
                assert_eq!(fused, plain, "radiant {radiant}, discarded {discarded}");
            }
        }
    }

    #[test]
    fn r9455000_fused_into_another_card_it_makes_no_resource() {
        let mut s = scenario(json!({ "p1": { "hand": [MENACE, FILLER], "mana": 10 } }));
        run_as(&mut s, gain_market_credits(json_as(json!({ "amount": 10 }))), P1);
        let host = s.fuse_in(MENACE, ID);
        assert!(!is_resource_card(s.state(), &host));
        assert_eq!(preview_seen(&s, P1, &host.id), []);
        let held = market_credits_of(s.state(), P1);
        s.play(host.id.as_str(), json!({}));
        assert_eq!(market_credits_of(s.state(), P1), held, "no Credits");
    }
}
