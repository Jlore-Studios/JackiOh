//! SPEC §8.16 VG #80.5 Mechanic Break mk3 (R5865100, R5865304, R5865312, R5865311, R81, R7694000, R64,
//! Also R8566010.
//! R5865964, R5865966, R5865967, R8688001).
//! A Spell token of #80.2 printing four effects: (0) summon Classic #41 and Core #66 in Defense Position, no
//! exertion (R20), their Taunt working though Indestructible (R5865966 waives R347, R2179000); (1) add M #21
//! and S #154 to the hand, then `gain_infinite_luck`; (2) summon a Fusatron-3000 (#80.6), its Cry run as this
//! Spell's; (3) fill the unit zones with the strongest Units (R5865967). Base: stamped, else drawn. Radiant:
//! Choose one, its Fusatron-3000 mode drawn as that plain card (R8688001).

use jackioh_engine::layers::TAUNT_WORKS_KEY;
use jackioh_engine::prelude::*;

use super::c080_3_mechanic_break_v1::{chosen_effect, fixed_effect};
use super::c080_6_fusatron_3000::exile_graveyards;

pub const ID: &str = "vainglorious-080-5";

const STATE_OF_THE_GAME: &str = "classic-041";
const THE_ROCK: &str = "core-066";
const API_KEY_FISHING: &str = "meditative-021";
const DICE_OF_DOOM: &str = "stinkyscape-154";
const FUSATRON: &str = "vainglorious-080-6";

/// The four effects' modes, in the order printed (the stamped index).
pub(crate) const MODES: [&str; 4] = [
    "State of the Game and The Rock",
    "Infinite luck",
    "Fusatron-3000",
    "The strongest Units",
];

const WALL_KEYS: [&str; 2] = ["wall0", "wall1"];

fn recalled_ids(ctx: &mut EffectContext<'_>, keys: &[&str]) -> Vec<String> {
    keys.iter()
        .filter_map(|key| recalled(ctx, key))
        .filter_map(|id| id.as_str().map(str::to_string))
        .collect()
}

fn walls() -> Vec<Effect> {
    let mut effects: Vec<Effect> = [STATE_OF_THE_GAME, THE_ROCK]
        .iter()
        .zip(WALL_KEYS)
        .map(|(def_id, key)| {
            summon(json_as(json!({
                "defId": def_id,
                "rememberAs": key,
                "memory": { TAUNT_WORKS_KEY: true },
            })))
        })
        .collect();
    effects.push(for_each_card(ForEachCardArgs {
        cards: Arc::new(|ctx| recalled_ids(ctx, &WALL_KEYS)),
        each: Arc::new(|id| {
            switch_position_of(json_as(json!({
                "to": "DEF",
                "target": { "of": "instance", "instanceId": id },
            })))
        }),
    }));
    effects
}

fn luck() -> Vec<Effect> {
    vec![
        add_to_hand(json_as(json!({ "defId": API_KEY_FISHING }))),
        add_to_hand(json_as(json!({ "defId": DICE_OF_DOOM }))),
        gain_infinite_luck(),
    ]
}

/// Its Cry's effect run as this Spell's: a trigger would be turned away by its Immune to Spells.
fn fusatron() -> Vec<Effect> {
    let mut effects = vec![summon(json_as(json!({ "defId": FUSATRON })))];
    effects.extend(exile_graveyards());
    effects
}

fn sort_cost(def: &CardDef) -> i32 {
    match def.cost {
        CardCost::Fixed(cost) => cost,
        CardCost::Embiggen { base, .. } => base,
        CardCost::X => 0,
    }
}

/// R5865967: one of the strongest Units per open unit zone, left to right.
fn strongest(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let slots = fill_board_zones(ctx.state, ctx.controller);
    if slots.is_empty() {
        return vec![];
    }
    let pool: Vec<&'static CardDef> = query_whole(&CatalogQueryArgs::default())
        .into_iter()
        .filter(|def| def.type_ == CardType::Unit && def.id != FUSATRON)
        .collect();
    let mut drawn: Vec<&'static CardDef> = ctx.rng.shuffle(&pool);
    drawn.sort_by_key(|def| std::cmp::Reverse(sort_cost(def)));
    slots
        .iter()
        .zip(drawn)
        .map(|(slot, def)| summon(json_as(json!({ "defId": def.id, "lane": slot.lane }))))
        .collect()
}

fn effect(ctx: &mut EffectContext<'_>, index: usize) -> Vec<Effect> {
    match index {
        0 => walls(),
        1 => luck(),
        2 => fusatron(),
        3 => strongest(ctx),
        _ => vec![],
    }
}

fn base() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let index = fixed_effect(ctx, MODES.len());
            effect(ctx, index)
        })),
        ..Script::default()
    }
}

fn radiant() -> Script {
    Script {
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: MODES.iter().map(|mode| (*mode).to_string()).collect(),
        }],
        mode_cards: vec![ModeCard::plain(MODES[2], FUSATRON)],
        cry: Some(hook(|ctx| match chosen_effect(ctx, &MODES) {
            Some(index) => effect(ctx, index),
            None => vec![],
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: base(),
        radiant: radiant(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::c080_3_mechanic_break_v1::EFFECT_KEY;
    use jackioh_engine::query::has_infinite_luck;
    use crate::testing::*;

    const ATTACKER: &str = "stand-in (1) 5/5";

    fn board(card: Value, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [card, FILLER], "mana": 10, "graveyard": [FILLER] },
            "p2": { "hand": [FILLER], "field": [ATTACKER], "graveyard": [FILLER] },
        }))
    }

    fn stamped(index: i32, seed: &str) -> Scenario {
        let mut s = board(json!(ID), seed);
        let id = s.card(ID).id.clone();
        s.card_mut(&id).stamped = Some(IndexMap::from([(EFFECT_KEY.to_string(), index)]));
        s
    }

    fn play(s: &mut Scenario, radiant: bool, index: usize) {
        if radiant {
            s.play(ID, json!({ "modes": [MODES[index]] }));
        } else {
            s.play(ID, json!({}));
        }
    }

    fn face(radiant: bool, index: usize, seed: &str) -> Scenario {
        if radiant {
            board(json!({ "def": ID, "radiant": true }), seed)
        } else {
            stamped(index as i32, seed)
        }
    }

    fn r5865966_the_walls_taunt_works(radiant: bool) {
        let mut s = face(radiant, 0, "vg-080-5-walls");
        play(&mut s, radiant, 0);
        let mine: Vec<CardInstance> = active_units_of(s.state(), P1).into_iter().cloned().collect();
        assert_eq!(mine.len(), 2);
        for unit in &mine {
            assert_eq!(unit.position, Some(Position::Def), "{}", unit.def_id);
            let view = unit_view(s.state(), unit);
            assert!(view.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Taunt));
        }
        s.end_turn();
        let attacker = s.unit_at(P2, 1).id;
        assert!(
            s.attacks_of(attacker.as_str()).iter().all(|action| !js(action).to_string().contains("\"hero\"")),
            "the Taunt binds the attacker"
        );
    }

    fn luck_effect(radiant: bool) {
        let mut s = face(radiant, 1, "vg-080-5-luck");
        play(&mut s, radiant, 1);
        let hand: Vec<String> = s.hand(P1).iter().map(|card| card.def_id.clone()).collect();
        assert!(hand.contains(&API_KEY_FISHING.to_string()));
        assert!(hand.contains(&DICE_OF_DOOM.to_string()));
        assert!(has_infinite_luck(s.state(), P1));
    }

    fn r7694000_fusatron_effect(radiant: bool) {
        let mut s = face(radiant, 2, "vg-080-5-fusatron");
        play(&mut s, radiant, 2);
        let mine: Vec<CardInstance> = active_units_of(s.state(), P1).into_iter().cloned().collect();
        assert!(mine.iter().any(|card| card.def_id == FUSATRON));
        for player in [P1, P2] {
            let graveyard = s.pile(player, "graveyard");
            assert!(graveyard.iter().all(|card| card.def_id != FILLER), "both graveyards exiled");
            assert!(s.pile(player, "exile").iter().any(|card| card.def_id == FILLER));
        }
    }

    fn strongest_effect(radiant: bool) {
        let played = |seed: &str| {
            let mut s = face(radiant, 3, seed);
            play(&mut s, radiant, 3);
            s
        };
        // A GIGA Unit drawn at the cut stands in two zones or none (R3546001): search for five that stand alone.
        let seed = seed_where("vg-080-5-strongest", |seed| {
            let s = played(seed);
            let units = active_units_of(s.state(), P1);
            units.len() as i32 == UNIT_ZONES && !units.iter().any(|card| jackioh_engine::giga::is_giga(card))
        });
        let s = played(&seed);
        let mine: Vec<CardInstance> = active_units_of(s.state(), P1).into_iter().cloned().collect();
        assert_eq!(mine.len() as i32, UNIT_ZONES);
        // The costliest five of the pool's Units, whichever ties at the cut were drawn.
        let mut pool: Vec<i32> = query_whole(&CatalogQueryArgs::default())
            .into_iter()
            .filter(|def| def.type_ == CardType::Unit)
            .map(sort_cost)
            .collect();
        pool.sort_by_key(|cost| std::cmp::Reverse(*cost));
        let defs: Vec<&CardDef> = mine.iter().map(|card| def_of(Some(s.state()), &card.def_id)).collect();
        let mut costs: Vec<i32> = defs.iter().map(|def| sort_cost(def)).collect();
        costs.sort_by_key(|cost| std::cmp::Reverse(*cost));
        assert_eq!(costs, pool[..UNIT_ZONES as usize].to_vec(), "the costliest");
        let distinct: IndexSet<&str> = defs.iter().map(|def| def.id.as_str()).collect();
        assert_eq!(distinct.len(), defs.len(), "each a different Unit");
        assert!(defs.iter().all(|def| !def.token), "no token");
    }

    mod base {
        use super::*;

        #[test]
        fn r5865966_its_walls_stand_in_defense_and_their_taunt_works() {
            r5865966_the_walls_taunt_works(false);
        }

        #[test]
        fn its_luck_effect_adds_the_two_cards_and_infinite_luck() {
            luck_effect(false);
        }

        #[test]
        fn r7694000_its_fusatron_effect_summons_it_and_exiles_both_graveyards() {
            r7694000_fusatron_effect(false);
        }

        #[test]
        fn r5865967_its_strongest_effect_fills_the_board_with_the_costliest_units() {
            strongest_effect(false);
        }
    }

    mod radiant {
        use super::*;

        /// R8688001: the Fusatron-3000 mode is drawn as that card, plain as it is summoned; the others as words.
        #[test]
        fn r8688001_the_fusatron_mode_is_drawn_as_the_plain_card() {
            let s = face(true, 2, "vg-080-5-modes");
            let view = serde_json::to_value(s.view(P1)).expect("a view serializes");
            let held = view["you"]["hand"]
                .as_array()
                .and_then(|hand| hand.iter().find(|card| card["defId"] == ID))
                .cloned()
                .expect("the card in hand");
            assert_eq!(held["modeCards"], json!({ MODES[2]: { "defId": FUSATRON } }));
        }

        #[test]
        fn r5865966_the_chosen_walls_taunt_works() {
            r5865966_the_walls_taunt_works(true);
        }

        #[test]
        fn the_chosen_luck_effect() {
            luck_effect(true);
        }

        #[test]
        fn r7694000_the_chosen_fusatron_effect() {
            r7694000_fusatron_effect(true);
        }

        #[test]
        fn r5865967_the_chosen_strongest_effect() {
            strongest_effect(true);
        }
    }
}
