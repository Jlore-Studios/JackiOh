//! R2197001: an adjacency aura (TG #21 Flame Tongue Totem) on §10.4's layer 5: only a pile's top gives or
//! gets it (R13), a backrow source reaches only standing Units (R1081000); nothing is stored. R8972000:
//! `your_units`.

use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::combat::{plain, stacker};
use crate::rules::fixtures::harness::{both, live, new_game, put_at, slot, spread, stack_on};

const BONUS: i32 = 3;

fn def(overrides: Value) -> CardDef {
    json_as(spread(
        json!({
            "set": "Core",
            "type": "Unit",
            "tags": [],
            "rarity": "Common",
            "token": false,
            "cost": 1,
            "base": { "keywords": [], "text": "" },
            "radiant": { "keywords": [], "text": "" },
        }),
        overrides,
    ))
}

fn totem() -> CardDef {
    def(json!({
        "id": "aa-totem",
        "index": "21971",
        "name": "Totem (adjacency fixture)",
        "base": { "attack": 0, "health": 4, "keywords": [], "text": "Aura: Adjacent Units have +3 Attack." },
        "radiant": { "attack": 0, "health": 8, "keywords": [], "text": "Aura: Adjacent Units have +3 Attack." },
    }))
}

/// The Totem with Flying, to stand in a backrow zone (R1081000).
fn flying_totem() -> CardDef {
    let flying = json!({ "attack": 0, "health": 4, "keywords": [{ "kind": "Flying" }], "text": "Flying" });
    def(json!({
        "id": "aa-flying-totem",
        "index": "21972",
        "name": "Flying Totem (adjacency fixture)",
        "base": flying,
        "radiant": flying,
    }))
}

fn flyer() -> CardDef {
    let flying = json!({ "attack": 2, "health": 2, "keywords": [{ "kind": "Flying" }], "text": "Flying" });
    def(json!({
        "id": "aa-flyer",
        "index": "21973",
        "name": "Flyer (adjacency fixture)",
        "base": flying,
        "radiant": flying,
    }))
}

/// A scriptless Trap: a backrow card that is no Unit.
fn trap() -> CardDef {
    def(json!({
        "id": "aa-trap",
        "index": "21974",
        "name": "Trap (adjacency fixture)",
        "type": "Trap",
    }))
}

/// R2197001: "Adjacent Units have +N Attack": the Units beside the source, its side and row.
fn adjacency_aura() -> AuraHook {
    aura_hook(|a| {
        let Some(at) = zones::slot_of(a.state, a.self_) else {
            return Vec::new();
        };
        let beside = zones::adjacent(at);
        let source = a.self_;
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| {
                unit.id != source.id
                    && zones::slot_of(a.state, unit).is_some_and(|at| beside.contains(&at))
                    && zones::in_units_row_or_standing(a.state, unit)
                    && zones::is_adjacent_card(a.state, source, unit)
            }),
            mod_: StatMod {
                attack: Some(BONUS),
                ..StatMod::default()
            },
        }]
    })
}

fn board(seed: &str) -> GameState {
    let state = new_game(seed, None);
    let mut catalog = catalog::registered_catalog().clone();
    for def in [totem(), flying_totem(), flyer(), trap()] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut scripts = scripts::registered_scripts();
    for id in [totem().id, flying_totem().id] {
        scripts.insert(
            id,
            both(Script {
                aura: Some(adjacency_aura()),
                ..Script::default()
            }),
        );
    }
    register_scripts(scripts);
    state
}

fn attack(state: &GameState, id: &str) -> i32 {
    layers::unit_view(state, &live(state, id)).attack
}

fn p1(row: Row, lane: i32) -> ZoneSlot {
    slot(P1, row, lane)
}

fn p2(row: Row, lane: i32) -> ZoneSlot {
    slot(P2, row, lane)
}

mod r2197001_adjacency_aura {
    use super::*;

    #[test]
    fn r2197001_the_units_in_lanes_n_minus_1_and_n_plus_1_have_it_and_no_other() {
        let mut state = board("r2197001-lanes");
        let source = put_at(&mut state, &totem().id, p1(Row::Units, 3));
        let left = put_at(&mut state, &plain.id, p1(Row::Units, 2));
        let right = put_at(&mut state, &plain.id, p1(Row::Units, 4));
        let far = put_at(&mut state, &plain.id, p1(Row::Units, 5));
        let across = put_at(&mut state, &plain.id, p2(Row::Units, 3));
        let enemy_beside = put_at(&mut state, &plain.id, p2(Row::Units, 2));
        let printed = plain.base.attack.unwrap_or(0);
        assert_eq!(attack(&state, &left.id), printed + BONUS);
        assert_eq!(attack(&state, &right.id), printed + BONUS);
        assert_eq!(
            layers::unit_view(&state, &live(&state, &left.id)).max_health,
            plain.base.health.unwrap_or(0)
        );
        assert_eq!(attack(&state, &source.id), 0, "never itself");
        assert_eq!(attack(&state, &far.id), printed, "two lanes away");
        assert_eq!(attack(&state, &across.id), printed, "never across sides");
        assert_eq!(
            attack(&state, &enemy_beside.id),
            printed,
            "an enemy Unit is never adjacent"
        );
    }

    #[test]
    fn r2197001_r13_only_a_piles_top_has_it_and_a_source_beneath_a_pile_gives_none() {
        let mut state = board("r2197001-piles");
        put_at(&mut state, &totem().id, p1(Row::Units, 2));
        let under = put_at(&mut state, &plain.id, p1(Row::Units, 1));
        let top = stack_on(&mut state, &stacker.id, p1(Row::Units, 1));
        assert_eq!(attack(&state, &top.id), stacker.base.attack.unwrap_or(0) + BONUS);
        assert_eq!(
            attack(&state, &under.id),
            plain.base.attack.unwrap_or(0),
            "a dormant card gets none"
        );

        let mut buried = board("r2197001-buried-source");
        let neighbour = put_at(&mut buried, &plain.id, p1(Row::Units, 3));
        put_at(&mut buried, &totem().id, p1(Row::Units, 2));
        assert_eq!(
            attack(&buried, &neighbour.id),
            plain.base.attack.unwrap_or(0) + BONUS
        );
        stack_on(&mut buried, &stacker.id, p1(Row::Units, 2));
        assert_eq!(
            attack(&buried, &neighbour.id),
            plain.base.attack.unwrap_or(0),
            "a buried source projects none"
        );
    }

    #[test]
    fn r2197001_r1081000_a_source_standing_in_the_backrow_reaches_only_the_units_standing_beside_it() {
        let mut state = board("r2197001-backrow");
        let source = put_at(&mut state, &flying_totem().id, p1(Row::Backrow, 2));
        assert!(zones::stands_in_backrow(&state, &source));
        let wing = put_at(&mut state, &flyer().id, p1(Row::Backrow, 1));
        put_at(&mut state, &trap().id, p1(Row::Backrow, 3));
        let front = put_at(&mut state, &plain.id, p1(Row::Units, 2));
        assert_eq!(attack(&state, &wing.id), flyer().base.attack.unwrap_or(0) + BONUS);
        assert_eq!(
            attack(&state, &front.id),
            plain.base.attack.unwrap_or(0),
            "another row is not adjacent"
        );
    }

    #[test]
    fn r2197001_it_follows_the_zones_as_they_stand_and_is_stored_nowhere() {
        let mut state = board("r2197001-moves");
        let source = put_at(&mut state, &totem().id, p1(Row::Units, 2));
        let neighbour = put_at(&mut state, &plain.id, p1(Row::Units, 3));
        let printed = plain.base.attack.unwrap_or(0);
        assert_eq!(attack(&state, &neighbour.id), printed + BONUS);

        // The neighbour moves two lanes off: the bonus goes at once.
        let moved = live(&state, &neighbour.id);
        zones::remove_from_field(&mut state, &moved, Default::default());
        let moved = put_at(&mut state, &plain.id, p1(Row::Units, 5));
        assert_eq!(attack(&state, &moved.id), printed);

        // A new neighbour gets it, the source leaving takes it; nothing is stored.
        let next = put_at(&mut state, &plain.id, p1(Row::Units, 1));
        assert_eq!(attack(&state, &next.id), printed + BONUS);
        let source = live(&state, &source.id);
        zones::remove_from_field(&mut state, &source, Default::default());
        assert_eq!(attack(&state, &next.id), printed);
        assert_eq!(
            live(&state, &next.id).buffs,
            AttackHealth { attack: 0, health: 0 }
        );
    }
}

mod r8972000_your_units {
    use super::*;

    #[test]
    fn r8972000_your_units_reaches_units_in_either_row_and_no_other_card() {
        let mut state = board("r8972000-your-units");
        let source = put_at(&mut state, &totem().id, p1(Row::Units, 1));
        let unit = put_at(&mut state, &plain.id, p1(Row::Units, 2));
        let standing = put_at(&mut state, &flyer().id, p1(Row::Backrow, 1));
        let set = put_at(&mut state, &trap().id, p1(Row::Backrow, 2));
        let enemy = put_at(&mut state, &plain.id, p2(Row::Units, 2));
        let zones = [
            Zone::Resolving { player: P1 },
            Zone::Hand { player: P1 },
            Zone::Library { player: P1 },
            Zone::Graveyard { player: P1 },
        ];
        let off = zones.map(|zone| new_instance(&mut state, &plain.id, P1, zone));
        let self_ = live(&state, &source.id);
        let reaches = your_units(&HookArgs {
            state: &state,
            self_: &self_,
            radiant: false,
        });
        for card in [&source, &unit, &standing] {
            assert!(reaches(&live(&state, &card.id)), "{:?}", card.zone);
        }
        for card in [&set, &enemy] {
            assert!(!reaches(&live(&state, &card.id)), "{:?}", card.zone);
        }
        for card in &off {
            assert!(!reaches(card), "{:?}", card.zone);
        }
    }
}
