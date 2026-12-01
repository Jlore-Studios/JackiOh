//! S T-meltdown-layer Drone Battleship (Meltdown Layer) (SPEC §8.10 row T-meltdown-layer; §4.4, §6.1; R1842000, R3038002, R385, R638, R62, R13, R11).
//! Bottom of the Drone Battleship's pile (S #36, R1842000): acts once both layers above are gone; all keywords
//! are catalog data. No Starship tag (R3038002), so never launched and nothing fuses into it. Brittle 3
//! (R385) starts on summon (R638) and ticks only on a pile's top (`brittle::ticked_cards`). End of turn
//! (R62): one `selfDamage` hit on itself (§4.4), its own hook, which a buried card does not run (R13).
//! A unit token (R11).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-t-meltdown-layer";

fn meltdown() -> Script {
    Script {
        end_of_turn: Some(hook(|ctx| {
            vec![damage(json_as(json!({
                "to": { "of": "self" },
                "amount": param(&*ctx, "selfDamage"),
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // One script: the Radiant face's 24/24 and Brittle 6 are catalog data.
    CardScripts {
        base: meltdown(),
        radiant: meltdown(),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::{filler, scenario};

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const MELTDOWN: &str = "stinkyscape-t-meltdown-layer";
    const CORE_X: &str = "stinkyscape-036";
    const HIT_JOB: &str = "core-016"; // Hit Job: destroy a Unit
    const STRIKER: &str = "classic-049"; // Anti-Greed Machine: Rush
    const FILLER: &str = "core-005";

    fn alone(radiant: bool) -> (Scenario, String) {
        let s = scenario(json!({
            "p1": { "hand": [FILLER], "field": [{ "def": MELTDOWN, "radiant": radiant }], "library": filler(6) },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        let id = s.unit(P1, 1).expect("the Meltdown Layer").id;
        (s, id)
    }

    fn battleship(p2: Value) -> (Scenario, String) {
        let mut p2 = p2;
        p2["library"] = filler(6);
        let mut s = scenario(json!({
            "p1": { "hand": [CORE_X, HIT_JOB, HIT_JOB, FILLER], "library": filler(6), "mana": 40 },
            "p2": p2,
        }));
        s.play(CORE_X, json!({}));
        let meltdown = pile_at(s.state(), ZoneSlot { player: P1, row: Row::Units, lane: 1 })
            .and_then(|pile| pile.last().cloned())
            .expect("the pile's bottom");
        assert_eq!(meltdown.def_id, MELTDOWN);
        (s, meltdown.id)
    }

    fn clear_top(s: &mut Scenario) {
        let top = s.unit(P1, 1).expect("the pile's top").id;
        s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": top }] }));
    }

    fn brittle(s: &Scenario, id: &str) -> Option<i32> {
        active_brittle_count(s.card(id))
    }

    #[test]
    fn resumed_it_attacks_twice_the_turn_it_lands_striking_first() {
        let (mut s, meltdown) = battleship(json!({ "hand": [FILLER], "field": [STRIKER] }));
        clear_top(&mut s);
        clear_top(&mut s);
        assert_eq!(s.unit(P1, 1).expect("the top").id, meltdown, "both layers above are gone");
        s.attack(meltdown.as_str(), STRIKER);
        s.expect_in_zone(STRIKER, "graveyard");
        assert_eq!(s.card(meltdown.as_str()).damage, 0);
        s.attack(meltdown.as_str(), "hero");
        s.expect_health(P2, HERO_HEALTH - 12);
        s.expect_refused(|s| s.attack(meltdown.as_str(), "hero"));
    }

    #[test]
    fn it_takes_6_at_its_controllers_end_of_turn_and_dies_in_two() {
        let (mut s, id) = alone(false);
        s.end_turn();
        assert_eq!(s.card(id.as_str()).damage, 6, "its controller's end of turn");
        s.expect_health(P1, HERO_HEALTH);
        s.end_turn();
        assert_eq!(s.card(id.as_str()).damage, 6, "the opponent's end of turn hits nothing");
        s.end_turn();
        s.expect_in_zone(id.as_str(), "gone");
    }

    #[test]
    fn r13_buried_it_takes_nothing_and_its_brittle_waits() {
        let (mut s, meltdown) = battleship(json!({ "hand": [FILLER] }));
        assert_eq!(brittle(&s, &meltdown), Some(3), "the count starts as it is summoned");
        s.end_turn();
        assert_eq!(s.card(meltdown.as_str()).damage, 0, "buried, no end of turn");
        s.end_turn();
        assert_eq!(brittle(&s, &meltdown), Some(3), "buried, no tick");
        s.state_mut().players.p1.mana.current = 10;
        clear_top(&mut s);
        clear_top(&mut s);
        s.end_turn();
        assert_eq!(s.card(meltdown.as_str()).damage, 6, "on top, its end of turn runs");
        s.end_turn();
        assert_eq!(brittle(&s, &meltdown), Some(2), "on top, it ticks");
    }

    #[test]
    fn selfdamage_reads_through_param() {
        let (mut s, id) = alone(false);
        set_param(s.card_mut(id.as_str()), "selfDamage", 2);
        s.end_turn();
        assert_eq!(s.card(id.as_str()).damage, 2);
    }

    #[test]
    fn radiant_24_24_brittle_6() {
        let (mut s, id) = alone(true);
        let stats = s.stats(id.as_str());
        assert_eq!((stats.attack, stats.health), (24, 24));
        assert_eq!(brittle(&s, &id), Some(6));
        s.end_turn();
        assert_eq!(s.card(id.as_str()).damage, 6);
    }

    /// R3038002: no Starship. It prints Flying and Ranged and has no Starship tag, so it offers no launch
    /// and takes no piece: a dying piece summons its controller a Dormant Starship instead.
    #[test]
    fn r3038002_it_has_flying_and_ranged_is_never_launched_and_takes_no_piece() {
        use jackioh_engine::prelude::{STARSHIP_LAUNCH_ABILITY, is_launched_starship, tags_of};
        const AP_ROUNDS: &str = "stinkyscape-100"; // AP Rounds: Starship Piece, Pierce
        for radiant in [false, true] {
            let (mut s, ship) = crate::built_starship(
                "r3038002-meltdown",
                json!([{ "def": AP_ROUNDS, "lane": 2 }]),
                json!({ "field": [{ "def": MELTDOWN, "lane": 1, "radiant": radiant }] }),
                json!({}),
            );
            let layer = s.unit_at(P1, 1);
            assert_eq!(layer.def_id, MELTDOWN);
            let stats = s.stats(layer.id.as_str());
            let kinds: Vec<KeywordKind> = stats.keywords.iter().map(Keyword::kind).collect();
            assert!(kinds.contains(&KeywordKind::Flying), "{kinds:?}");
            assert!(kinds.contains(&KeywordKind::Ranged), "{kinds:?}");
            assert!(!kinds.contains(&KeywordKind::Starship), "{kinds:?}");
            assert!(!tags_of(s.state(), &layer).contains(&Tag::Starship));
            // The dead piece went into a Dormant Starship of its own, not into this.
            assert_ne!(ship, layer.id);
            assert!(is_dormant_starship(s.card(ship.as_str())));
            let after = s.card(layer.id.as_str()).clone();
            assert_eq!(after.starship, None, "no piece is fused into it");
            assert_eq!(after.def_id, MELTDOWN);
            let printed = if radiant { (24, 24) } else { (12, 12) };
            assert_eq!((stats.attack, stats.health), printed, "radiant {radiant}");
            // And no launch: neither offered nor taken.
            assert!(!is_dormant_starship(&after) && !is_launched_starship(&after));
            let launch = ActionBody::Activate {
                instance_id: layer.id.clone(),
                ability: Some(STARSHIP_LAUNCH_ABILITY.to_string()),
                targets: None,
                modes: None,
                tributes: None,
            };
            assert!(!legal_actions(s.state(), P1).contains(&launch));
            s.expect_refused(|s| {
                s.activate(
                    layer.id.as_str(),
                    json!({ "ability": STARSHIP_LAUNCH_ABILITY }),
                )
            });
        }
    }
}
