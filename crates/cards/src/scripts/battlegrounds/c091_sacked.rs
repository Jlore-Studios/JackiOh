//! SPEC §8.18 BG #91 Sacked (R9249052, R9249053, R9254001, R9966002, R1850003).
//! The attacker leaves before it strikes, so its attack is over (R220). It waits as it stood in a Sack on this side,
//! which takes a free unit zone: with none, the Trap stays set.

use jackioh_engine::effects::hold_beneath;
use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{enemy_attacker, instance};

pub const ID: &str = "battlegrounds-091";

const SACK: &str = super::c091_1_sack::ID;

fn caught(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<String> {
    let attacker = enemy_attacker(ctx, event)?;
    let zones = open_zones(&*ctx.state, ctx.controller, Row::Units);
    (!zones.is_empty()).then_some(attacker)
}

fn sacked(release: &'static str) -> Script {
    let stuff = TriggerDef::new("sacked", &[GameEventType::AttackDeclared], move |ctx, event| {
        let Some(attacker) = caught(ctx, event) else {
            return Vec::new();
        };
        let args = json!({
            "target": instance(&attacker),
            "release": release,
            "holder": { "defId": SACK },
            "atDeath": true,
            "asItWas": true,
        });
        vec![hold_beneath(json_as(args))]
    })
    .with_when(|ctx, event| caught(ctx, event).is_some());
    Script {
        triggers: vec![stuff],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: sacked("itsController"),
        radiant: sacked("holdersController"),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, SACK};
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    const GIANT: &str = "stand-in (1) 3/3";

    fn stuffed(radiant: bool) -> (Scenario, String) {
        let mut s = staged(ID, radiant, &[WALL], &[GIANT, "stand-in (1) 9/90"]);
        let giant = s.unit_at(P2, 1).id;
        let card = s.card_mut(&giant);
        card.buffs = AttackHealth { attack: 20, health: 30 };
        card.damage = 4;
        card.granted_keywords.push(Keyword::Taunt);
        strike(&mut s, 1, 1);
        assert_eq!(springs(&s), 1);
        assert_eq!(board(&s, P1)[1], (SACK.to_string(), 0, 4));
        assert_eq!((hurt(&s, P1)[0], units_of(&s, P2).len()), (0, 1));
        strike(&mut s, 2, 2);
        (s, giant)
    }

    #[test]
    fn r9966002_base_it_is_back_as_it_was_when_the_sack_dies() {
        let (s, giant) = stuffed(false);
        let out = s.unit_at(P2, 1);
        assert_eq!((out.id.clone(), out.damage), (giant, 4));
        assert!(out.granted_keywords.contains(&Keyword::Taunt));
        assert!(!out.exertion.attacked, "R171: a new stay");
        let view = s.stats(&out);
        assert_eq!((view.attack, view.health), (23, 29));
        assert_eq!(units_of(&s, P1).len(), 1);
    }

    #[test]
    fn radiant_what_comes_out_is_yours() {
        let (s, giant) = stuffed(true);
        assert_eq!(s.unit_at(P1, 2).id, giant);
        assert_eq!(units_of(&s, P2).len(), 1);
    }

    #[test]
    fn r9966002_a_token_in_a_sack_is_gone() {
        let mut s = staged(ID, false, &[WALL], &[TOKEN, WALL]);
        strike(&mut s, 1, 1);
        assert_eq!(board(&s, P1)[1].0, SACK);
        assert!(s.state().held.is_none(), "R11: nothing waits in it");
    }

    #[test]
    fn r9966002_it_stays_set_while_your_side_is_full() {
        let mut s = staged(ID, false, &[WALL; 5], &[GIANT]);
        strike(&mut s, 1, 1);
        assert_eq!(springs(&s), 0);
    }
}
