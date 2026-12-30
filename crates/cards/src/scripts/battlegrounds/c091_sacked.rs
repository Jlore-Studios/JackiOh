//! SPEC §8.18 BG #91 Sacked (R9249052, R9249053, R9254001, R9966002, R1850003).
//! The attacker leaves before it strikes, so its attack is over (R220). It waits, healed, in a Sack on this side,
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
    const KILLER: &str = "stand-in (1) 9/90";

    /// p1's Unit, which p2 took, in p1's Sack in lane 2.
    fn stuffed(radiant: bool, theirs: &[&str]) -> (Scenario, String) {
        let mut s = staged(ID, radiant, &[WALL], theirs);
        let giant = s.unit_at(P2, 1).id;
        let card = s.card_mut(&giant);
        card.owner = P1;
        card.buffs = AttackHealth { attack: 20, health: 30 };
        card.damage = 4;
        card.granted_keywords.push(Keyword::Taunt);
        strike(&mut s, 1, 1);
        assert_eq!(springs(&s), 1);
        assert_eq!(board(&s, P1)[1], (SACK.to_string(), 0, 4));
        assert_eq!((hurt(&s, P1)[0], units_of(&s, P2).len()), (0, theirs.len() - 1));
        (s, giant)
    }

    fn opened(radiant: bool) -> (Scenario, String) {
        let (mut s, giant) = stuffed(radiant, &[GIANT, KILLER]);
        strike(&mut s, 2, 2);
        (s, giant)
    }

    fn exiled_as_printed(s: &mut Scenario, giant: &str) {
        s.expect_in_zone(giant, "exile");
        let card = s.card(giant);
        assert_eq!((card.owner, card.controller, card.damage), (P1, P1, 0));
        assert_eq!((card.buffs.attack, card.granted_keywords.len()), (0, 0));
        assert!(s.state().held.is_none());
    }

    #[test]
    fn r9966002_base_it_is_back_healed_with_its_gains_when_the_sack_dies() {
        let (s, giant) = opened(false);
        let out = s.unit_at(P2, 1);
        assert_eq!((out.id.clone(), out.damage), (giant, 0));
        assert!(out.granted_keywords.contains(&Keyword::Taunt));
        assert!(!out.exertion.attacked, "R171: a new stay");
        let view = s.stats(&out);
        assert_eq!((view.attack, view.health), (23, 33));
        assert_eq!(units_of(&s, P1).len(), 1);
    }

    #[test]
    fn radiant_what_comes_out_is_yours() {
        let (s, giant) = opened(true);
        assert_eq!(s.unit_at(P1, 2).id, giant);
        assert_eq!(units_of(&s, P2).len(), 1);
    }

    #[test]
    fn r9966002_with_no_free_zone_it_is_exiled_as_printed() {
        let (mut s, giant) = stuffed(false, &[GIANT, KILLER, WALL, WALL, WALL]);
        let slot = ZoneSlot { player: P2, row: Row::Units, lane: 1 };
        let mut late = new_instance(s.state_mut(), WALL, P2, Zone::Hand { player: P2 });
        assert!(place_on_field(s.state_mut(), &mut late, slot, json_as(json!({}))));
        strike(&mut s, 2, 2);
        exiled_as_printed(&mut s, &giant);
    }

    #[test]
    fn r9966002_a_sack_gone_without_its_death_leaves_it_exiled_as_printed_on_either_face() {
        for radiant in [false, true] {
            let (mut s, giant) = stuffed(radiant, &[GIANT, KILLER]);
            let sack = s.unit_at(P1, 2).id;
            s.card_mut(&sack).vanilla = true;
            strike(&mut s, 2, 2);
            exiled_as_printed(&mut s, &giant);
        }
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
