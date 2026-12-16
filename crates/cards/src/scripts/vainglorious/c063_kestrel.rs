//! SPEC §8.16 VG #63 Kestrel (R5865100, R5865208, R5865210, R5237001). Base Cry: Evasive until its controller
//! starts one more turn; Radiant prints it. Activate Attack, in place of an attack: its Attack to each enemy
//! in its path, each its own hit: the Unit across its lane, the backrow Unit there, then the hero.

use jackioh_engine::damage::DamageTarget;
use jackioh_engine::items::enemies_in_path;
use jackioh_engine::layers::unit_view;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-063";

const EVASIVE_TURNS: i32 = 1;

fn sweep(ctx: &EffectContext<'_>) -> Vec<Effect> {
    let Some(me) = ctx.live_self() else {
        return vec![];
    };
    let amount = unit_view(ctx.state, me).attack;
    enemies_in_path(ctx.state, me)
        .into_iter()
        .map(|target| {
            let to = match target {
                DamageTarget::Unit { instance } => json!({ "of": "instance", "instanceId": instance.id }),
                DamageTarget::Hero { .. } => json!({ "of": "enemyHero" }),
            };
            damage(json_as(json!({ "to": to, "amount": amount })))
        })
        .collect()
}

fn path_shot() -> ActivationDecl {
    ActivationDecl {
        id: "path".to_string(),
        label: "Activate Attack: Deal this one's Attack in damage to each enemy in its path".to_string(),
        uses: ActivationUses::Count(1),
        cost: Some(json_as(json!({ "attack": true }))),
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(|ctx| sweep(&*ctx)),
    }
}

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|_ctx| {
            vec![grant_for_turns(GrantForTurnsArgs {
                target: TargetSpec::SelfCard,
                keywords: vec![Keyword::Evasive],
                attack: None,
                turns: EVASIVE_TURNS,
            })]
        })),
        activations: vec![path_shot()],
        ..Script::default()
    };
    // Radiant: Evasive is printed, so no Cry.
    let radiant = Script {
        activations: vec![path_shot()],
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const WALL: &str = "stand-in (1) 0/30";

    fn board(radiant: bool, theirs: Value, back: Value) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "kestrel",
            "p1": { "field": [{ "def": ID, "radiant": radiant, "position": "ATK", "lane": 2 }],
                    "hand": [FILLER], "library": crate::filler(4) },
            "p2": { "field": theirs, "backrow": back, "hand": [FILLER], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn check(radiant: bool, attack: i32) {
        let wall = |lane: i32| json!({ "def": WALL, "position": "ATK", "lane": lane });
        let mut s = board(radiant, json!([wall(1), wall(2), wall(3)]), json!([]));
        let kestrel = s.unit_at(P1, 2).id;
        let hero = s.state().players[P2].hero.health;
        s.activate(kestrel.as_str(), json!({}));
        assert_eq!([1, 2, 3].map(|lane| s.unit_at(P2, lane).damage), [0, attack, 0]);
        assert_eq!(s.state().players[P2].hero.health, hero - attack);
        // It spent its attack: no attack and no second use.
        assert!(s.attacks_of(kestrel.as_str()).is_empty());
        assert!(s.activations_of(kestrel.as_str()).is_empty());
        // Kestrel took no strike back.
        assert_eq!(s.unit_at(P1, 2).damage, 0);
    }

    fn through_the_backrow(radiant: bool, attack: i32) {
        const BACK: &str = "stand-in (1) 0/30 Flying";
        let mut s = board(
            radiant,
            json!([
                { "def": WALL, "position": "ATK", "lane": 2 },
                { "def": BACK, "row": "backrow", "lane": 2 },
                { "def": BACK, "row": "backrow", "lane": 3 },
            ]),
            json!([]),
        );
        let kestrel = s.unit_at(P1, 2).id;
        let hero = s.state().players[P2].hero.health;
        s.activate(kestrel.as_str(), json!({}));
        assert_eq!(s.unit_at(P2, 2).damage, attack, "the Unit across");
        let behind = s.backrow(P2, 2).expect("the backrow Unit in its lane");
        assert_eq!(
            behind.damage, attack,
            "the backrow Unit in its lane is on the path"
        );
        let beside = s.backrow(P2, 3).expect("the backrow Unit in the next lane");
        assert_eq!(beside.damage, 0, "the next lane's backrow is not");
        assert_eq!(s.state().players[P2].hero.health, hero - attack);
    }

    #[test]
    fn base_its_path_runs_through_the_backrow_unit_in_its_lane() {
        through_the_backrow(false, 5);
    }

    #[test]
    fn radiant_its_path_runs_through_the_backrow_unit_in_its_lane() {
        through_the_backrow(true, 10);
    }

    #[test]
    fn base_activate_attack_hits_the_unit_across_then_the_hero() {
        check(false, 5);
    }

    #[test]
    fn radiant_activate_attack_hits_the_unit_across_then_the_hero() {
        check(true, 10);
    }

    #[test]
    fn base_after_an_attack_it_is_refused() {
        let mut s = board(false, json!([]), json!([]));
        let kestrel = s.unit_at(P1, 2).id;
        s.attack(kestrel.as_str(), "hero");
        assert!(s.activations_of(kestrel.as_str()).is_empty());
    }

    fn evasive(s: &Scenario, id: &str) -> bool {
        let card = s.card(id).clone();
        has_keyword(
            &jackioh_engine::layers::unit_view(s.state(), &card).keywords,
            KeywordKind::Evasive,
        )
    }

    #[test]
    fn base_its_cry_gives_evasive_through_the_opponents_turn() {
        let mut s = crate::scenario(json!({
            "seed": "kestrel-cry",
            "p1": { "hand": [ID, FILLER], "library": crate::filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let kestrel = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == ID)
            .expect("in hand")
            .id;
        s.play(kestrel.as_str(), json!({ "zone": 1 }));
        assert!(evasive(&s, kestrel.as_str()));
        s.end_turn();
        assert!(evasive(&s, kestrel.as_str()));
        s.end_turn();
        assert!(!evasive(&s, kestrel.as_str()));
    }

    #[test]
    fn radiant_it_prints_evasive() {
        let s = board(true, json!([]), json!([]));
        let kestrel = s.unit_at(P1, 2).id;
        assert!(evasive(&s, kestrel.as_str()));
    }
}
