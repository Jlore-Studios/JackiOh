//! Stinkyscape #77 Yuma (SPEC §8.10 row 77, §6.1, R1, R1845002, R76, R12, R1877001, R1438, R1852000).
//! Cry: `trade_offer` (R1845002): a delayed effect due at the start of the opponent's next turn, a
//! countdown badge on its side, that comes whatever becomes of Yuma (R76); with a card in each hand its
//! controller gives one of theirs, drawn at random since it is not on turn (R5710000), to the opponent's hand
//! as theirs (R12), then the opponent
//! Discovers one of their other hand cards and it comes to its controller's; either hand empty, nothing
//! is asked. R1877001: the offer carries the Lucky Yuma has as it is made, so Radiant's Lucky 1 draws the
//! Discover's options twice and keeps the set whose cheapest card costs most. Declares no numbers.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-077";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|_ctx| vec![trade_offer()])),
        ..Script::default()
    };
    // Same script: Radiant's Lucky 1 is printed, and the offer reads it (R1877001).
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::{filler, scenario};

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const FILLER: &str = "core-005"; // Stockpile
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const MENACE: &str = "core-019"; // Midrange Menace
    const FREEBIE: &str = "core-010"; // Rapid Replenish
    const HIT_JOB: &str = "core-016"; // Hit Job
    const FLOOD: &str = "core-017"; // Flood

    /// p1 plays Yuma beside a vanilla Unit, holding `mine`, p2 holding `theirs`, then ends the turn.
    fn offered(radiant: bool, seed: &str, mine: Value, theirs: Value) -> Scenario {
        let mut hand = vec![json!({ "def": ID, "radiant": radiant })];
        hand.extend(mine.as_array().cloned().unwrap_or_default());
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "field": [VANILLA], "library": filler(8), "mana": 10 },
            "p2": { "hand": theirs, "library": filler(8) },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        s.play(ID, json!({ "zone": 2 }));
        s.end_turn();
        s
    }

    fn option_ids(s: &Scenario) -> Vec<String> {
        s.state()
            .pending
            .as_ref()
            .expect("a prompt is open")
            .options
            .iter()
            .filter_map(|option| match &option.selection {
                Selection::Instance { instance_id } => Some(instance_id.clone()),
                _ => None,
            })
            .collect()
    }

    fn held(s: &Scenario, player: PlayerId, def_id: &str) -> String {
        s.hand(player)
            .into_iter()
            .find(|card| card.def_id == def_id)
            .map(|card| card.id)
            .unwrap_or_else(|| panic!("{player:?} holds a {def_id}"))
    }

    fn pick(s: &mut Scenario, id: &str) {
        s.answer(json!(format!("instance:{id}")));
    }

    #[test]
    fn r1845002_r5710000_its_cry_makes_a_trade_offer_you_give_at_random_then_they_discover_one_back() {
        let mut s = scenario(json!({
            "seed": "yuma-badge",
            "p1": { "hand": [ID, FILLER], "field": [VANILLA], "library": filler(8), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(8) },
        }));
        s.play(ID, json!({ "zone": 2 }));
        assert_eq!(s.state().delayed.len(), 1, "the offer waits");
        assert_eq!(s.state().delayed[0].resume.hook, TRADE_OFFER_HOOK);
        assert!(s.state().pending.is_none(), "nothing asked on p1's turn");

        // R5710000: the offer comes at p2's turn start, when p1 is not on turn, so p1 is not asked: the card it
        // gives is drawn at random from its hand. p2, on turn, Discovers as before.
        let mut s = scenario(json!({
            "seed": "yuma",
            "p1": { "hand": [ID, MENACE, FILLER], "field": [VANILLA], "library": filler(8), "mana": 10 },
            "p2": { "hand": [VANILLA, HIT_JOB], "library": filler(8) },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        s.play(ID, json!({ "zone": 2 }));
        let mine = [held(&s, P1, MENACE), held(&s, P1, FILLER)];
        s.end_turn();
        let given: Vec<&String> = mine
            .iter()
            .filter(|id| s.card(id.as_str()).zone == Zone::Hand { player: P2 })
            .collect();
        assert_eq!(given.len(), 1, "p1 gave one of its two cards");
        let pending = s.state().pending.clone().expect("p2 Discovers");
        assert_eq!((pending.player_id, pending.kind), (P2, PromptKind::Discover));
        assert!(!option_ids(&s).contains(given[0]), "never the given card back");
        let hit_job = held(&s, P2, HIT_JOB);
        pick(&mut s, &hit_job);
        assert_eq!(s.card(hit_job.as_str()).zone, Zone::Hand { player: P1 });
        assert!(s.state().pending.is_none());
    }

    #[test]
    fn its_death_fuses_nothing_it_is_no_starship_piece() {
        let mut s = scenario(json!({
            "p1": { "hand": [HIT_JOB, FILLER], "field": [ID], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        let me = s.card(ID).clone();
        assert!(!has_keyword(&s.stats(&me).keywords, KeywordKind::StarshipPiece));
        // The testkit's `pick` named in full: this module's own `pick` answers prompts.
        s.play(HIT_JOB, json!({ "targets": jackioh_engine::testkit::pick::instance(&me) }));
        s.expect_in_zone(&me, "graveyard");
        assert!(dormant_starship_of(s.state(), P1).is_none(), "no Dormant Starship");
        assert!(!s.events().iter().any(|event| matches!(event, GameEvent::StarshipFused { .. })));
    }

    #[test]
    fn r1845002_either_hand_empty_nothing_is_asked() {
        let s = offered(false, "yuma-empty-mine", json!([]), json!([VANILLA]));
        assert!(s.state().pending.is_none());
        let s = offered(false, "yuma-empty-theirs", json!([FILLER]), json!([]));
        assert!(s.state().pending.is_none());
        assert_eq!(s.hand(P1).len(), 1);
    }

    #[test]
    fn r1877001_radiant_is_a_2_6_with_lucky_1_carried_into_the_offer() {
        let mut s = scenario(json!({
            "seed": "yuma-radiant",
            "p1": { "hand": [{ "def": ID, "radiant": true }, FILLER], "field": [VANILLA], "library": filler(8), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(8) },
        }));
        s.play(ID, json!({ "zone": 2 }));
        let me = s.unit(P1, 2).expect("Yuma").id;
        let stats = s.stats(me.as_str());
        assert_eq!((stats.attack, stats.health), (2, 6));
        assert_eq!(lucky_on(s.state(), s.card(me.as_str())), 1);
        assert_eq!(
            s.state().delayed[0].resume.data.get(TRADE_OFFER_LUCKY_KEY),
            Some(&json!(1))
        );

        let s = offered(false, "yuma-base", json!([FILLER]), json!([VANILLA]));
        assert!(
            s.state().pending.is_some()
                && !s.state().delayed.iter().any(|offer| offer.resume.data.contains_key(TRADE_OFFER_LUCKY_KEY)),
            "the base face carries none"
        );
    }

    #[test]
    fn r1877001_radiant_offers_a_set_no_cheaper_than_the_base_face_on_the_same_seed() {
        let theirs = json!([FREEBIE, FILLER, VANILLA, HIT_JOB, MENACE, FLOOD, FREEBIE]);
        let cheapest = |radiant: bool, seed: &str| {
            // R5710000: p1's one card is given unasked, off turn; p2 Discovers.
            let s = offered(radiant, seed, json!([FILLER]), theirs.clone());
            assert_eq!(option_ids(&s).len(), DISCOVER_OPTIONS as usize);
            option_ids(&s)
                .iter()
                .map(|id| effective_cost(s.state(), s.card(id.as_str()), Default::default()))
                .min()
                .expect("options")
        };
        let mut dearer = 0;
        for n in 0..12 {
            let seed = format!("yuma-lucky-{n}");
            let (base, radiant) = (cheapest(false, &seed), cheapest(true, &seed));
            assert!(radiant >= base, "{seed}");
            if radiant > base {
                dearer += 1;
            }
        }
        assert!(dearer > 0);
    }
}
