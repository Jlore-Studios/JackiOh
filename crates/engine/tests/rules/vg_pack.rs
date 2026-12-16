//! Vainglorious #98 ICE's card pack in game (E22, #7769; R7769020 to R7769023) on `vg-pack-` fixtures (Boss-X).

use jackioh_engine::card_pack::{pack_pity, pack_slot_rarity, pick_pack_card, roll_pack, roll_pack_rarities};
use jackioh_engine::effects::{OpenCardPackArgs, open_card_pack};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, setup_catalog};

const SET: SetName = SetName::BossX;
const UNIT_RARE: &str = "vg-pack-unit-rare";
const UNIT_COMMON: &str = "vg-pack-unit-common";
const TRAP_EPIC: &str = "vg-pack-trap-epic";
const SPELL_LEGEND: &str = "vg-pack-spell-legend";
const FIELD_MYTHIC: &str = "vg-pack-field-mythic";
const ICE: &str = "vg-pack-ice";
const FILLER: &str = "vg-pack-filler";
/// R7769023: a set of a lethal Common Spell and a Rare Unit, so a pack lands the Unit (its floored slot) and
/// casts the Spell, a Unit often after it.
const LETHAL_SET: SetName = SetName::Boss;
const LETHAL: &str = "vg-pack-lethal";
const LETHAL_UNIT: &str = "vg-pack-lethal-unit";
const ICE_LETHAL: &str = "vg-pack-ice-lethal";

const SPELL_HIT: i32 = 2;
/// ICE's Radiant face's declared bump ("Bump all pity counters by 5 beforehand").
const RADIANT_PITY_BUMP: i32 = 5;

fn def(index: u32, id: &str, type_: &str, rarity: &str, set: &str) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": 1, "health": 3, "keywords": [], "text": id })
    } else {
        json!({ "keywords": [], "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (pack fixture)"),
        "set": set,
        "type": type_,
        "tags": [],
        "rarity": rarity,
        "token": false,
        "cost": 1,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    catalog.retain(|_, def| def.set != SET && def.set != LETHAL_SET);
    for card in [
        def(7769200, UNIT_RARE, "Unit", "Rare", SET.as_str()),
        def(7769201, UNIT_COMMON, "Unit", "Common", SET.as_str()),
        def(7769202, TRAP_EPIC, "Trap", "Epic", SET.as_str()),
        def(7769203, SPELL_LEGEND, "Spell", "Legendary", SET.as_str()),
        def(7769204, FIELD_MYTHIC, "Field Spell", "Mythic", SET.as_str()),
        def(7769205, ICE, "Spell", "Legendary", "Core"),
        def(7769206, FILLER, "Spell", "Common", "Core"),
        def(7769207, LETHAL, "Spell", "Common", LETHAL_SET.as_str()),
        def(7769208, LETHAL_UNIT, "Unit", "Rare", LETHAL_SET.as_str()),
        def(7769209, ICE_LETHAL, "Spell", "Legendary", "Core"),
    ] {
        catalog.insert(card.id.clone(), card);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(
        SPELL_LEGEND.into(),
        both(Script {
            cry: Some(hook(|_ctx| {
                vec![jackioh_engine::effects::damage(json_as(
                    json!({ "to": { "of": "enemyHero" }, "amount": SPELL_HIT }),
                ))]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        LETHAL.into(),
        both(Script {
            cry: Some(hook(|_ctx| {
                vec![jackioh_engine::effects::damage(json_as(
                    json!({ "to": { "of": "enemyHero" }, "amount": HERO_HEALTH }),
                ))]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        ICE_LETHAL.into(),
        both(Script {
            cry: Some(hook(|_ctx| {
                vec![open_card_pack(OpenCardPackArgs {
                    set: LETHAL_SET,
                    pity_bump: None,
                })]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        ICE.into(),
        both(Script {
            cry: Some(hook(|ctx| {
                let bump = if ctx.radiant { RADIANT_PITY_BUMP } else { 0 };
                vec![open_card_pack(OpenCardPackArgs {
                    set: SET,
                    pity_bump: Some(bump),
                })]
            })),
            ..Script::default()
        }),
    );
    register_scripts(scripts);
}

fn board(seed: &str) -> Scenario {
    board_with(seed, ICE)
}

fn board_with(seed: &str, ice: &str) -> Scenario {
    register();
    let mut s = scenario(json!({
        "seed": seed,
        "active": "p1",
        "p1": { "hand": [ice], "library": [FILLER, FILLER, FILLER] },
        "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER] },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

mod r7769020_a_packs_slots_roll_section_14_3s_rarities {
    use super::*;

    #[test]
    fn r7769020_a_draw_lands_on_the_first_rarity_its_running_weight_passes() {
        assert_eq!(pack_slot_rarity(0, None), PrintedRarity::Mythic);
        assert_eq!(pack_slot_rarity(9, None), PrintedRarity::Mythic);
        assert_eq!(pack_slot_rarity(10, None), PrintedRarity::Legendary);
        assert_eq!(pack_slot_rarity(30, None), PrintedRarity::Epic);
        assert_eq!(pack_slot_rarity(100, None), PrintedRarity::Rare);
        assert_eq!(pack_slot_rarity(399, None), PrintedRarity::Rare);
        assert_eq!(pack_slot_rarity(400, None), PrintedRarity::Common);
        assert_eq!(pack_slot_rarity(999, None), PrintedRarity::Common);
        assert_eq!(
            pack_slot_rarity(999, Some(PrintedRarity::Rare)),
            PrintedRarity::Rare
        );
        assert_eq!(
            pack_slot_rarity(0, Some(PrintedRarity::Rare)),
            PrintedRarity::Mythic
        );
    }

    #[test]
    fn r7769020_every_pack_holds_its_slots_and_a_rare_or_better_in_the_floored_one() {
        for n in 0..200 {
            let mut rng = Rng::new(&format!("r7769020-{n}"), 0);
            let slots = roll_pack_rarities(&mut rng, 0);
            assert_eq!(slots.len(), CARD_PACK_SLOTS);
            assert!(slots[CARD_PACK_FLOORED_SLOT] >= CARD_PACK_FLOOR_RARITY);
        }
    }
}

mod r7769021_pity_starts_from_zero_and_a_bump_raises_it {
    use super::*;

    #[test]
    fn r7769021_a_counter_forces_its_rarity_only_where_it_would_reach_its_threshold() {
        let commons = vec![PrintedRarity::Rare, PrintedRarity::Common, PrintedRarity::Common];
        // From 0 or 5, no threshold is reached.
        assert_eq!(pack_pity(0, commons.clone()), commons);
        assert_eq!(pack_pity(RADIANT_PITY_BUMP, commons.clone()), commons);
        // At 9 an Epic is forced into the floored slot.
        assert_eq!(
            pack_pity(9, commons.clone()),
            vec![PrintedRarity::Epic, PrintedRarity::Common, PrintedRarity::Common]
        );
        // At 29 all three force, Mythic first.
        let forced = pack_pity(
            29,
            vec![
                PrintedRarity::Rare,
                PrintedRarity::Common,
                PrintedRarity::Common,
                PrintedRarity::Common,
                PrintedRarity::Common,
            ],
        );
        assert_eq!(
            &forced[..3],
            [
                PrintedRarity::Mythic,
                PrintedRarity::Legendary,
                PrintedRarity::Epic
            ]
        );
    }
}

mod r7769022_each_slot_draws_a_card_of_its_rarity_from_the_set {
    use super::*;

    #[test]
    fn r7769022_a_rarity_the_set_lacks_falls_below_then_above() {
        let s = board("r7769022");
        let mut rng = Rng::new("r7769022", 0);
        let pick = |rng: &mut Rng, rolled, fallback| {
            pick_pack_card(s.state(), rng, SET, rolled, fallback).expect("a card")
        };
        assert_eq!(
            pick(&mut rng, PrintedRarity::Epic, PrintedRarity::Common),
            TRAP_EPIC
        );
        assert_eq!(
            pick(&mut rng, PrintedRarity::Mythic, PrintedRarity::Common),
            FIELD_MYTHIC
        );
        assert_eq!(
            pick(&mut rng, PrintedRarity::Common, PrintedRarity::Common),
            UNIT_COMMON
        );
        assert!(
            pick_pack_card(
                s.state(),
                &mut rng,
                SetName::BossX,
                PrintedRarity::Rare,
                PrintedRarity::Rare
            )
            .is_some()
        );
        // Core holds only the fixture Spells.
        let core = pick_pack_card(
            s.state(),
            &mut rng,
            SetName::Core,
            PrintedRarity::Mythic,
            PrintedRarity::Common,
        )
        .expect("a Core card");
        assert_eq!(def_of(None, &core).set, SetName::Core);
    }

    #[test]
    fn r7769022_a_pack_is_one_card_a_slot_all_of_its_set_and_replays() {
        let s = board("r7769022-pack");
        let mut rng = Rng::new("r7769022-pack", 0);
        let pack = roll_pack(s.state(), &mut rng, SET, 0);
        assert_eq!(pack.len(), CARD_PACK_SLOTS);
        assert!(pack.iter().all(|id| def_of(None, id).set == SET));
        let mut again = Rng::new("r7769022-pack", 0);
        assert_eq!(roll_pack(s.state(), &mut again, SET, 0), pack);
    }
}

mod r7769023_the_packs_contents_land_for_its_opener {
    use super::*;

    #[test]
    fn r7769023_units_and_permanents_are_summoned_a_trap_face_down_a_spell_cast_and_the_rest_to_hand() {
        let mut s = board("r7769023");
        s.play(ICE, json!({}));
        let state = s.state();
        let landed: Vec<CardInstance> = state.players[P1]
            .units
            .iter()
            .flatten()
            .filter_map(|pile| pile.first().cloned())
            .chain(state.players[P1].backrow.iter().flatten().cloned())
            .collect();
        let cast = s
            .events()
            .iter()
            .filter(|event| matches!(event, GameEvent::CardResolved { def_id, .. } if def_id == SPELL_LEGEND))
            .count();
        let in_hand = state.players[P1]
            .hand
            .iter()
            .filter(|card| def_of(None, &card.def_id).set == SET)
            .count();
        assert_eq!(
            landed.len() + cast + in_hand,
            CARD_PACK_SLOTS,
            "every card landed somewhere"
        );
        for card in &landed {
            let def = def_of(None, &card.def_id);
            assert_eq!(def.set, SET);
            if def.type_ == CardType::Trap {
                assert_ne!(card.face_up, Some(true), "a Trap lands face-down");
            }
        }
        assert_eq!(
            state.players[P2].hero.health,
            HERO_HEALTH - SPELL_HIT * cast as i32,
            "each Spell cast resolved"
        );
    }

    #[test]
    fn r7769023_a_spell_that_ends_the_game_lands_nothing_after_it() {
        let mut ended = 0;
        for n in 0..20 {
            let mut s = board_with(&format!("r7769023-over-{n}"), ICE_LETHAL);
            s.play(ICE_LETHAL, json!({}));
            let events = s.last_events();
            let Some(over) = events
                .iter()
                .position(|event| matches!(event, GameEvent::GameOver { .. }))
            else {
                continue;
            };
            ended += 1;
            let after: Vec<&GameEvent> = events[over + 1..]
                .iter()
                .filter(|event| {
                    matches!(
                        event,
                        GameEvent::Summoned { .. }
                            | GameEvent::AddedToHand { .. }
                            | GameEvent::CardPlayed { .. }
                    )
                })
                .collect();
            assert!(after.is_empty(), "seed {n}: landed after gameOver: {after:?}");
        }
        assert!(ended > 0, "some pack's Spell ends the game");
    }
}

mod r7769024_each_opening_is_recorded_on_its_openers_side {
    use jackioh_engine::card_pack::OpenedPack;

    use super::*;

    #[test]
    fn r7769024_the_opener_keeps_the_whole_pack_as_rolled() {
        let mut s = board("r7769024");
        assert_eq!(s.state().players[P1].opened_packs, None);
        s.play(ICE, json!({}));
        let packs = s.state().players[P1].opened_packs.clone().expect("a pack opened");
        assert_eq!(packs.len(), 1);
        let OpenedPack { set, slots } = &packs[0];
        assert_eq!(*set, SET);
        assert_eq!(slots.len(), CARD_PACK_SLOTS);
        assert!(slots[CARD_PACK_FLOORED_SLOT].rarity >= CARD_PACK_FLOOR_RARITY);
        assert!(slots.iter().all(|slot| def_of(None, &slot.def_id).set == SET));
        // Each recorded card is the one that landed: summoned, cast or added to hand.
        let landed: Vec<&str> = s
            .events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned { def_id, .. }
                | GameEvent::AddedToHand { def_id, .. }
                | GameEvent::CardResolved { def_id, .. } => Some(def_id.as_str()),
                _ => None,
            })
            .collect();
        for slot in slots {
            assert!(landed.contains(&slot.def_id.as_str()), "{} landed", slot.def_id);
        }
        assert_eq!(s.state().players[P2].opened_packs, None);
    }

    #[test]
    fn r7769024_a_pack_ended_by_its_own_spell_is_recorded_whole() {
        for n in 0..20 {
            let mut s = board_with(&format!("r7769024-over-{n}"), ICE_LETHAL);
            s.play(ICE_LETHAL, json!({}));
            if s.state().result.is_none() {
                continue;
            }
            let packs = s.state().players[P1].opened_packs.clone().expect("recorded");
            assert_eq!(packs[0].slots.len(), CARD_PACK_SLOTS, "seed {n}");
            return;
        }
        panic!("no seed ended the game");
    }
}
