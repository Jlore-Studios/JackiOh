//! VG hand growth (E12; R7767009, R7767010) on `vg-grow-` fixtures: a hand card's start-of-turn growth, and
//! growth a turn sooner for each card burned from a full hand.

use jackioh_engine::config::HAND_CAP;

use jackioh_engine::hand_growth::{
    AddToHandGrowingSoonerArgs, GrowHandSoonerArgs, add_to_hand_growing_sooner, grow_hand_sooner,
};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{Bench, both, setup_catalog};

/// (1) 1/1 Unit: "Start of turn, even while in hand: gain +`GROWTH`/+`GROWTH`" (VG #150's shape).
const SEED: &str = "vg-grow-seed";
/// (1) 1/1 Unit that does not grow.
const STONE: &str = "vg-grow-stone";
/// (0) Spell, for the libraries.
const BLANK: &str = "vg-grow-blank";

const GROWTH: i32 = 2;
/// Petal's adds (VG #154).
const SEEDS_ADDED: i32 = 4;

fn card(index: u32, id: &str, type_: &str) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": 1, "health": 1, "keywords": [], "text": id })
    } else {
        json!({ "keywords": [], "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (VG growth fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 1,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in [
        card(7767030, SEED, "Unit"),
        card(7767031, STONE, "Unit"),
        card(7767032, BLANK, "Spell"),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(
        SEED.to_string(),
        both(Script {
            static_flags: Some(json_as(
                json!({ "handGrowth": { "attack": GROWTH, "health": GROWTH } }),
            )),
            ..Script::default()
        }),
    );
    scripts.insert(STONE.to_string(), both(Script::default()));
    scripts.insert(BLANK.to_string(), both(Script::default()));
    register_scripts(scripts);
}

fn board(p1_hand: Value) -> Scenario {
    register();
    let mut s = scenario(json!({
        "seed": "vg-grow",
        "p1": { "hand": p1_hand, "library": [BLANK, BLANK, BLANK, BLANK] },
        "p2": { "hand": [], "library": [BLANK, BLANK, BLANK, BLANK] },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// One effect for `controller` outside any card, then settle, as a resolution does.
fn run(s: &mut Scenario, effect: Effect, controller: PlayerId) {
    let state = s.state_mut();
    let mut bench = Bench::new(state);
    {
        let mut engine = bench.sink(state);
        {
            let mut ctx = make_context(
                &mut engine,
                None,
                HookOptions {
                    controller: Some(controller),
                    ..Default::default()
                },
            );
            (effect.apply)(&mut ctx);
        }
        settle(&mut engine, Default::default());
    }
    state.rng_cursor = bench.rng.cursor();
}

fn buffs_of(s: &Scenario, def: &str) -> Vec<(i32, i32)> {
    s.hand(P1)
        .iter()
        .filter(|card| card.def_id == def)
        .map(|card| (card.buffs.attack, card.buffs.health))
        .collect()
}

mod r7767009_hand_growth {
    use super::*;

    /// R7767009: at the start of its holder's turn the hand card grows, for good; never at the opponent's.
    #[test]
    fn r7767009_a_hand_card_grows_at_its_holders_turn_start() {
        let mut s = board(json!([SEED, STONE]));
        s.end_turn();
        assert_eq!(
            buffs_of(&s, SEED),
            vec![(0, 0)],
            "not at the opponent's turn start"
        );
        s.end_turn();
        assert_eq!(buffs_of(&s, SEED), vec![(GROWTH, GROWTH)]);
        assert_eq!(buffs_of(&s, STONE), vec![(0, 0)]);
        s.end_turn().end_turn();
        assert_eq!(buffs_of(&s, SEED), vec![(2 * GROWTH, 2 * GROWTH)]);
    }

    /// R7767009: the growth is kept when the card is played.
    #[test]
    fn r7767009_the_growth_is_kept_on_the_field() {
        let mut s = board(json!([SEED]));
        s.end_turn().end_turn();
        let seed = s.hand(P1)[0].id.clone();
        s.play(seed.as_str(), json!({ "zone": 1 }));
        let view = unit_view(s.state(), s.card(seed.as_str()));
        assert_eq!((view.attack, view.health), (1 + GROWTH, 1 + GROWTH));
    }
}

mod r7767010_sooner {
    use super::*;

    /// R7767010: N turns sooner: every growing hand card takes its growth N more times now.
    #[test]
    fn r7767010_growing_cards_take_their_growth_now() {
        let mut s = board(json!([SEED, SEED, STONE]));
        run(
            &mut s,
            grow_hand_sooner(GrowHandSoonerArgs {
                player: None,
                times: 2,
                def_id: None,
            }),
            P1,
        );
        assert_eq!(buffs_of(&s, SEED), vec![(2 * GROWTH, 2 * GROWTH); 2]);
        assert_eq!(buffs_of(&s, STONE), vec![(0, 0)]);
    }

    /// R7767010 (VG #154 Petal): each of the adds burned from a full hand grows the seeds in hand once more.
    #[test]
    fn r7767010_each_burned_add_grows_the_hand_once() {
        let room = 1;
        let mut hand: Vec<&str> = vec![SEED];
        hand.extend(std::iter::repeat_n(
            STONE,
            usize::try_from(HAND_CAP - 1 - room).unwrap_or(0),
        ));
        let mut s = board(json!(hand));
        run(
            &mut s,
            add_to_hand_growing_sooner(AddToHandGrowingSoonerArgs {
                add: json_as(json!({ "defId": SEED })),
                count: SEEDS_ADDED,
            }),
            P1,
        );
        let burned = SEEDS_ADDED - room;
        assert_eq!(
            buffs_of(&s, SEED),
            vec![(burned * GROWTH, burned * GROWTH); 2],
            "the seed held and the one added"
        );
        assert_eq!(s.hand(P1).len(), usize::try_from(HAND_CAP).unwrap_or(0));
    }

    /// R7767010: with room for every add, nothing grows sooner.
    #[test]
    fn r7767010_no_burn_no_growth() {
        let mut s = board(json!([SEED]));
        run(
            &mut s,
            add_to_hand_growing_sooner(AddToHandGrowingSoonerArgs {
                add: json_as(json!({ "defId": SEED })),
                count: SEEDS_ADDED,
            }),
            P1,
        );
        assert_eq!(buffs_of(&s, SEED), vec![(0, 0); 5]);
    }
}
