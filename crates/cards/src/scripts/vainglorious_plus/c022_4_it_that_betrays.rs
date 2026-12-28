//! SPEC §8.19 VG+ #22.4 It That Betrays (R9663000, R9663011, R2285000, R60, R15, R4205000, R7781002). As it attacks,
//! before the hit, it steals `steals` random enemy permanents (`enemy_permanent_pool`, units and backrow), one with no
//! room being destroyed. If one is its target, the attack finds none. In hand it costs `step` less at each of its
//! holder's turn ends (`cheapens_in_hand`). Rush is catalog data.

use jackioh_engine::prelude::*;

use super::c022_the_otherworlds_champions::cheapens_in_hand;

pub const ID: &str = "vaingloriousplus-022-4";

/// `count` different random permanents of the opponent's (R60), read as the steal's turn comes.
fn betrayed(ctx: &mut EffectContext<'_>, count: i32) -> Vec<String> {
    let permanents = enemy_permanent_pool(ctx);
    ctx.rng
        .shuffle(&permanents)
        .into_iter()
        .take(usize::try_from(count).unwrap_or(0))
        .map(|card| card.id)
        .collect()
}

fn betrayer() -> Script {
    Script {
        when_attacks: Some(hook(|ctx| {
            let count = param(&*ctx, "steals");
            vec![for_each_card(ForEachCardArgs {
                cards: Arc::new(move |ctx: &mut EffectContext<'_>| betrayed(ctx, count)),
                each: Arc::new(|id: &str| steal(json_as(json!({ "instanceId": id })))),
            })]
        })),
        hand_triggers: vec![cheapens_in_hand("it-that-betrays-cheapens")],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: betrayer(),
        radiant: betrayer(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::scripts::vainglorious_plus::c022_the_otherworlds_champions::proof::*;
    use crate::testing::*;
    use jackioh_engine::effects::forced_attack;

    const BODY: &str = "stand-in (1) 2/3";

    fn table(radiant: bool, mine: &[i32], theirs: &[i32], backrow: &[&str]) -> Scenario {
        let mut field = vec![json!({ "def": ID, "radiant": radiant, "lane": 1 })];
        field.extend(mine.iter().map(|lane| json!({ "def": VANILLA, "lane": lane })));
        let bodies: Vec<Value> = theirs.iter().map(|lane| json!({ "def": BODY, "lane": lane })).collect();
        let mut s = scenario(json!({
            "p1": { "field": field, "hand": [FILLER], "library": filler(4) },
            "p2": { "field": bodies, "backrow": backrow, "hand": [FILLER], "library": filler(4) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s
    }

    fn steals_two_before_it_hits_the_hero(radiant: bool, attack: i32) {
        let mut s = table(radiant, &[], &[2, 3, 4], &["core-041"]);
        let hero = s.state().players[P2].hero.health;
        s.attack(ID, "hero");
        let taken = s.last_events_of("controlChanged");
        assert_eq!(taken.len(), 2);
        let left = units_of(&s, P2).len() + usize::from(s.backrow(P2, 1).is_some());
        assert_eq!(left, 2, "two of the four permanents");
        assert_eq!(s.state().players[P2].hero.health, hero - attack);
        let first_hit = s
            .last_events()
            .iter()
            .position(|event| matches!(event, GameEvent::Damage { .. }));
        let last_steal = s
            .last_events()
            .iter()
            .rposition(|event| matches!(event, GameEvent::ControlChanged { .. }));
        assert!(last_steal < first_hit, "stolen before the hit");
    }

    #[test]
    fn r9663011_base_it_steals_2_random_permanents_before_its_hit() {
        steals_two_before_it_hits_the_hero(false, 11);
    }

    #[test]
    fn r9663011_radiant_it_steals_2_random_permanents_before_its_hit() {
        steals_two_before_it_hits_the_hero(true, 22);
    }

    #[test]
    fn r9663011_with_its_target_stolen_it_hits_no_one() {
        let mut s = table(false, &[], &[2], &[]);
        let target = s.unit_at(P2, 2).id;
        let hero = s.state().players[P2].hero.health;
        s.attack(ID, target.as_str());
        assert_eq!(s.card(target.as_str()).controller, P1);
        assert_eq!((s.card(target.as_str()).damage, s.card(ID).damage), (0, 0));
        assert_eq!(s.state().players[P2].hero.health, hero);
        assert!(s.attacks_of(ID).is_empty(), "its attack is spent");
    }

    #[test]
    fn r9663011_a_forced_attack_whose_target_it_stole_hits_no_one() {
        let mut s = table(false, &[], &[2], &[]);
        let target = s.unit_at(P2, 2).id;
        let me = s.card(ID).id.clone();
        let forced = forced_attack(json_as(json!({
            "attacker": { "of": "instance", "instanceId": me },
            "target": { "of": "instance", "instanceId": target },
        })));
        run_as(&mut s, forced, P1);
        assert_eq!(s.card(target.as_str()).controller, P1);
        assert_eq!((s.card(target.as_str()).damage, s.card(ID).damage), (0, 0));
    }

    #[test]
    fn r4205000_with_no_room_the_stolen_units_are_destroyed() {
        let mut s = table(false, &[2, 3, 4, 5], &[2, 3], &[]);
        s.attack(ID, "hero");
        assert!(units_of(&s, P2).is_empty());
        assert_eq!(units_of(&s, P1).len(), 5);
    }

    #[test]
    fn with_nothing_to_steal_it_just_attacks() {
        let mut s = table(false, &[], &[], &[]);
        let hero = s.state().players[P2].hero.health;
        s.attack(ID, "hero");
        assert_eq!(s.state().players[P2].hero.health, hero - 11);
    }

    #[test]
    fn r7781002_in_hand_it_costs_1_less_at_each_of_its_holders_turn_ends() {
        costs_less_each_of_its_holders_turns(ID, 8);
    }
}
