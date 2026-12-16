//! SPEC §8.16 VG #4.5 Bot Mobile Loser (R5865100, R961, R962).
//! Its controller's end of turn raises their Meditative Jade Counter (`add_jade`), whose 5 and 10 summon and ascend
//! the Jade Beauty once a game (R962).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-004-5";

pub fn script() -> CardScripts {
    let base = Script {
        end_of_turn: Some(hook(|ctx| vec![add_jade(json_as(json!({ "amount": param(ctx, "jade") })))])),
        ..Script::default()
    };
    // The Radiant face's `jade` is larger: catalog data only.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn seated(radiant_face: bool, jade: Option<i32>) -> Scenario {
        crate::register_all();
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": ID, "radiant": radiant_face }], "hand": [FILLER], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.state_mut().players[P1].jade = jade;
        s
    }

    #[test]
    fn r961_each_end_of_its_controller_s_turn_raises_their_jade_by_its_face() {
        for (radiant_face, amount) in [(false, 1), (true, 2)] {
            let mut s = seated(radiant_face, None);
            s.end_turn();
            assert_eq!(s.state().players[P1].jade, Some(amount));
            assert_eq!(s.state().players[P2].jade, None);
        }
    }

    #[test]
    fn r962_reaching_5_summons_the_jade_beauty() {
        let mut s = seated(false, Some(4));
        s.end_turn();
        assert!(s.events().iter().any(|e| matches!(e, GameEvent::Summoned { def_id, .. } if def_id == JADE_BEAUTY_DEF_ID)));
    }
}
