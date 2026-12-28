//! A refresh gives back one attack, never all of them (R9659000), and the view counts the attacks a Unit with
//! several has left (R9659001), on `attacks-left-` fixtures (#9659).

use jackioh_engine::effects;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, run_effect, setup_catalog};

/// Frenzy Units that attack once, twice (Windfury) and six times a turn.
const ONCE: &str = "attacks-left-once";
const WINDFURY: &str = "attacks-left-windfury";
const SIX: &str = "attacks-left-six";
/// `SIX`, summoned Dormant.
const DORMANT: &str = "attacks-left-dormant";
/// A 0/1 to kill, and a 0/20 no attack here kills.
const PREY: &str = "attacks-left-prey";
const WALL: &str = "attacks-left-wall";

const SIX_ATTACKS: i32 = 6;

fn unit(index: u32, id: &str, attack: i32, health: i32, keywords: Value) -> CardDef {
    let face = json!({ "attack": attack, "health": health, "keywords": keywords, "text": id });
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (attacks left fixture)"),
        "set": "Core",
        "type": "Unit",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    let frenzy = json!([{ "kind": "Frenzy" }]);
    for card in [
        unit(9659001, ONCE, 2, 10, frenzy.clone()),
        unit(
            9659002,
            WINDFURY,
            2,
            10,
            json!([{ "kind": "Windfury" }, { "kind": "Frenzy" }]),
        ),
        unit(9659003, SIX, 2, 10, frenzy.clone()),
        unit(9659004, DORMANT, 2, 10, frenzy),
        unit(9659005, PREY, 0, 1, json!([])),
        unit(9659006, WALL, 0, 20, json!([])),
    ] {
        catalog.insert(card.id.clone(), card);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    let six = both(Script {
        static_flags: Some(json_as(json!({ "attacksPerTurn": SIX_ATTACKS }))),
        ..Script::default()
    });
    scripts.insert(SIX.into(), six.clone());
    scripts.insert(DORMANT.into(), six);
    register_scripts(scripts);
}

/// p1's `attacker` in lane 1 facing four Units to kill and a wall in lane 5; no turn ends by itself.
fn board(seed: &str, attacker: &str) -> Scenario {
    register();
    let mut s = scenario(json!({
        "seed": seed,
        "active": "p1",
        "p1": { "field": [attacker], "library": [WALL, WALL, WALL, WALL] },
        "p2": { "field": [PREY, PREY, PREY, PREY, WALL], "library": [WALL, WALL, WALL, WALL] },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// The attacks left of the attacks a turn on the attacker's card, as both seats read them.
fn shown(s: &Scenario) -> Option<(i32, i32)> {
    let mine = s.view(P1).you.units[0]
        .as_ref()
        .expect("the attacker stands")
        .attacks;
    let theirs = s.view(P2).opponent.units[0]
        .as_ref()
        .expect("the attacker stands")
        .attacks;
    assert_eq!(mine, theirs, "both seats read one count");
    mine.map(|attacks| (attacks.left, attacks.of))
}

fn kill(s: &mut Scenario, lane: i32) {
    let attacker = s.unit_at(P1, 1).id;
    let prey = s.unit_at(P2, lane).id;
    s.attack(attacker.as_str(), prey.as_str());
    assert!(s.unit(P2, lane).is_none(), "the prey in lane {lane} died");
}

fn hit_hero(s: &mut Scenario) {
    let attacker = s.unit_at(P1, 1).id;
    s.attack(attacker.as_str(), "hero");
}

fn may_attack(s: &Scenario) -> bool {
    let attacker = s.unit_at(P1, 1).id;
    !s.attacks_of(attacker.as_str()).is_empty()
}

mod r9659000_a_refresh_gives_one_attack_back {
    use super::*;

    /// Two attacks: one on the hero, one on a kill, which gives itself back and not the first.
    #[test]
    fn r9659000_windfurys_kill_gives_back_the_kills_attack_and_not_the_one_before_it() {
        let mut s = board("r9659000-windfury", WINDFURY);
        hit_hero(&mut s);
        assert_eq!(shown(&s), Some((1, 2)));
        kill(&mut s, 1);
        assert_eq!(shown(&s), Some((1, 2)), "one back, not two");
        hit_hero(&mut s);
        assert_eq!(shown(&s), Some((0, 2)));
        assert!(!may_attack(&s), "the kill gave one attack");
    }

    #[test]
    fn r9659000_a_unit_with_six_attacks_gets_one_back_a_kill() {
        let mut s = board("r9659000-six", SIX);
        for left in [5, 4, 3] {
            hit_hero(&mut s);
            assert_eq!(shown(&s), Some((left, SIX_ATTACKS)));
        }
        for lane in [1, 2] {
            kill(&mut s, lane);
            assert_eq!(
                shown(&s),
                Some((3, SIX_ATTACKS)),
                "a kill costs nothing and gives no more"
            );
        }
        for left in [2, 1, 0] {
            hit_hero(&mut s);
            assert_eq!(shown(&s), Some((left, SIX_ATTACKS)));
        }
        assert!(!may_attack(&s));
    }

    #[test]
    fn r9659000_a_kill_with_the_first_attack_never_passes_the_attacks_a_turn() {
        for (def, of) in [(WINDFURY, 2), (SIX, SIX_ATTACKS)] {
            let mut s = board(&format!("r9659000-first-{def}"), def);
            kill(&mut s, 1);
            assert_eq!(shown(&s), Some((of, of)), "{def}");
        }
    }

    /// One attack is what it always was: a kill frees it, again and again, and a hero hit ends it.
    #[test]
    fn r9659000_a_unit_with_one_attack_gets_it_back_after_each_kill() {
        let mut s = board("r9659000-once", ONCE);
        for lane in [1, 2, 3] {
            kill(&mut s, lane);
            assert!(may_attack(&s), "the kill in lane {lane} frees another attack");
        }
        hit_hero(&mut s);
        assert!(!may_attack(&s));
    }

    /// Windfury lost after the second attack leaves nothing owed: the refresh still gives one attack.
    #[test]
    fn r9659000_a_lost_windfury_still_gets_its_one_attack_back() {
        let mut s = board("r9659000-lost", ONCE);
        let id = s.unit_at(P1, 1).id;
        if let Some(card) = find_instance_mut(s.state_mut(), &id) {
            card.granted_keywords.push(Keyword::Windfury);
        }
        hit_hero(&mut s);
        hit_hero(&mut s);
        assert!(!may_attack(&s));
        if let Some(card) = find_instance_mut(s.state_mut(), &id) {
            card.granted_keywords.clear();
        }
        let again = effects::may_attack_again(json_as(
            json!({ "target": { "of": "instance", "instanceId": id } }),
        ));
        run_effect(s.state_mut(), again, P1);
        assert!(may_attack(&s), "one attack back");
        hit_hero(&mut s);
        assert!(!may_attack(&s), "and only one");
    }
}

mod r9659001_the_view_counts_the_attacks_left {
    use super::*;

    #[test]
    fn r9659001_only_a_unit_with_several_attacks_has_a_count() {
        assert_eq!(shown(&board("r9659001-once", ONCE)), None);
        assert_eq!(shown(&board("r9659001-windfury", WINDFURY)), Some((2, 2)));
        assert_eq!(
            shown(&board("r9659001-six", SIX)),
            Some((SIX_ATTACKS, SIX_ATTACKS))
        );
    }

    #[test]
    fn r9659001_a_switch_leaves_none() {
        let mut s = board("r9659001-switch", SIX);
        let id = s.unit_at(P1, 1).id;
        s.switch_position(id.as_str());
        assert_eq!(shown(&s), Some((0, SIX_ATTACKS)));
    }

    /// Spent attacks come back at its controller's turn start (§4.1), so the other turn shows them all.
    #[test]
    fn r9659001_the_opponents_turn_shows_a_full_count() {
        let mut s = board("r9659001-turn", SIX);
        hit_hero(&mut s);
        assert_eq!(shown(&s), Some((5, SIX_ATTACKS)));
        s.end_turn();
        assert_eq!(shown(&s), Some((SIX_ATTACKS, SIX_ATTACKS)));
        s.end_turn();
        assert_eq!(shown(&s), Some((SIX_ATTACKS, SIX_ATTACKS)));
    }

    #[test]
    fn r9659001_a_dormant_unit_has_no_count() {
        let mut s = board("r9659001-dormant", DORMANT);
        let id = s.unit_at(P1, 1).id;
        assert_eq!(shown(&s), Some((SIX_ATTACKS, SIX_ATTACKS)));
        if let Some(card) = find_instance_mut(s.state_mut(), &id) {
            card.slumber = Some(json_as(json!({ "turns": 2 })));
        }
        assert_eq!(shown(&s), None);
    }
}
