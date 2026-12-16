//! SPEC §8.16 VG #96.1 The Last Hero (R5865020, R5865403, R7760030, R7781010, R7781012, R7781013, R1842000,
//! R1873003).
//! Heroic (E3) with four options. Its Cry first exiles its controller's hand, deck and graveyard
//! (`exile_matching` over the three piles) and every other card of theirs on the board (`exile_all_piles`), a
//! card that Can't be Exiled staying (R7781010); then its options run (R7781013): Verdant Aria summons
//! Meditative #39.5 Jade Beauty; Starlight Sonata the Drone Battleship's three layers as one pile (S #36's
//! `summon_pile`, R1842000); Iron Requiem S+ #121 Toxopid, then its Cry (R1873003); Static Lullaby adds 3 from
//! [[CARDS#terminus-tokens]]. Its summons and cards are Radiant on the Radiant face. Mighty while its controller's
//! deck is empty, its Radiant face always (E9's `emptyDeck` and `always`, R7760030).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-096-1";

const VERDANT_ARIA: &str = "verdantAria";
const STARLIGHT_SONATA: &str = "starlightSonata";
const IRON_REQUIEM: &str = "ironRequiem";
const STATIC_LULLABY: &str = "staticLullaby";
const OPTIONS: [&str; 4] = [VERDANT_ARIA, STARLIGHT_SONATA, IRON_REQUIEM, STATIC_LULLABY];

const JADE_BEAUTY: &str = "meditative-039-5";
const MELTDOWN: &str = "stinkyscape-t-meltdown-layer";
const PROPAGATION: &str = "stinkyscape-t-propagation-layer";
const SHIELD: &str = "stinkyscape-t-shield-layer";
const TOXOPID: &str = "stinkyscapeplus-121";
const LULLABY_CARDS: i32 = 3;

fn toxopid_of(ctx: &EffectContext<'_>) -> Vec<String> {
    summoned_so_far(ctx)
        .into_iter()
        .filter(|id| find_instance(&*ctx.state, id).is_some_and(|card| card.def_id == TOXOPID))
        .take(1)
        .collect()
}

fn option(option: &str, radiant: bool) -> Vec<Effect> {
    match option {
        VERDANT_ARIA => vec![summon(SummonArgs {
            def_id: Some(JADE_BEAUTY.to_string()),
            radiant: Some(radiant),
            ..SummonArgs::default()
        })],
        STARLIGHT_SONATA => vec![summon_pile(json_as(json!({
            "defIds": [MELTDOWN, PROPAGATION, SHIELD],
            "radiant": radiant,
        })))],
        IRON_REQUIEM => vec![
            summon(SummonArgs {
                def_id: Some(TOXOPID.to_string()),
                radiant: Some(radiant),
                ..SummonArgs::default()
            }),
            for_each_card(ForEachCardArgs {
                cards: Arc::new(|ctx: &mut EffectContext<'_>| toxopid_of(ctx)),
                each: Arc::new(|instance_id: &str| {
                    trigger_cry(json_as(json!({ "instanceId": instance_id })))
                }),
            }),
        ],
        STATIC_LULLABY => (0..LULLABY_CARDS)
            .map(|_| {
                add_random_from_catalog(json_as(json!({
                    "query": crate::query::terminus_tokens(),
                    "radiant": radiant,
                })))
            })
            .collect(),
        _ => vec![],
    }
}

fn cry(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    let mut effects = vec![
        exile_matching(json_as(json!({ "zones": ["hand", "library", "graveyard"] }))),
        exile_all_piles(json_as(
            json!({ "side": "self", "rows": ["units", "backrow"], "excludeSelf": true }),
        )),
    ];
    effects.extend(heroic_option_effects(ctx, &OPTIONS, |picked| {
        option(picked, radiant)
    }));
    effects
}

fn face(radiant: bool) -> Script {
    let terms = if radiant {
        json!({ "always": true })
    } else {
        json!({ "emptyDeck": true })
    };
    Script {
        modes: vec![heroic_modes(&OPTIONS)],
        static_flags: Some(json_as(json!({ "mighty": terms }))),
        cry: Some(hook(move |ctx| cry(ctx, radiant))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 3/3";

    fn hero(radiant: bool, option: &str) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "field": [BODY],
                "backrow": ["stand-in (1) Trap"],
                "graveyard": [FILLER],
                "library": filler(4),
                "mana": 10,
            },
            "p2": { "field": [BODY], "library": filler(4) },
        }));
        s.play(ID, json!({ "modes": [option] }));
        s
    }

    fn my_units(s: &Scenario) -> Vec<String> {
        (1..=UNIT_ZONES)
            .filter_map(|lane| s.unit(P1, lane))
            .map(|card| card.def_id)
            .collect()
    }

    #[test]
    fn r7781013_its_cry_exiles_its_controllers_hand_deck_graveyard_and_board_first() {
        let mut s = hero(false, VERDANT_ARIA);
        assert!(s.hand(P1).is_empty());
        assert!(s.pile(P1, "library").is_empty());
        assert!(s.pile(P1, "graveyard").is_empty());
        assert!(
            !my_units(&s).iter().any(|id| id.starts_with("stand-in")),
            "its other Units exiled"
        );
        assert!(
            (1..=UNIT_ZONES).all(|lane| s.backrow(P1, lane).is_none()),
            "its backrow exiled"
        );
        assert!(s.unit(P2, 1).is_some(), "the enemy's board stays");
        s.expect_in_zone(ID, "field");
    }

    #[test]
    fn r7781013_verdant_aria_summons_the_jade_beauty() {
        let s = hero(false, VERDANT_ARIA);
        assert!(my_units(&s).iter().any(|id| id == JADE_BEAUTY));
    }

    #[test]
    fn r1842000_starlight_sonata_summons_the_drone_battleship() {
        let s = hero(false, STARLIGHT_SONATA);
        assert!(
            my_units(&s).iter().any(|id| id == SHIELD),
            "the Shield Layer tops the pile"
        );
    }

    #[test]
    fn r1873003_iron_requiem_summons_the_toxopid() {
        let s = hero(false, IRON_REQUIEM);
        assert!(my_units(&s).iter().any(|id| id == TOXOPID));
    }

    #[test]
    fn r7781012_static_lullaby_adds_three_terminus_tokens() {
        let s = hero(false, STATIC_LULLABY);
        let hand = s.hand(P1);
        assert_eq!(hand.len(), 3);
        let pool = crate::query::pool_ids(&crate::query::terminus_tokens());
        assert!(hand.iter().all(|card| pool.contains(&card.def_id)));
    }

    #[test]
    fn r7760030_base_mighty_once_its_deck_is_empty() {
        let s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "library": [], "mana": 10 },
            "p2": { "library": filler(4) },
        }));
        assert!(is_mighty(s.state(), &s.card(ID).clone()));
        let s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "library": filler(2), "mana": 10 },
            "p2": { "library": filler(4) },
        }));
        assert!(!is_mighty(s.state(), &s.card(ID).clone()));
    }

    #[test]
    fn r7760030_radiant_always_mighty_and_runs_every_option() {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": true }], "library": filler(2), "mana": 10 },
            "p2": { "library": filler(4) },
        }));
        assert!(is_mighty(s.state(), &s.card(ID).clone()));
        s.play(ID, json!({ "embiggen": true, "modes": [MIGHTY] }));
        let units = my_units(&s);
        assert!(units.iter().any(|id| id == JADE_BEAUTY));
        assert!(units.iter().any(|id| id == TOXOPID));
        assert_eq!(s.hand(P1).len(), 3, "Static Lullaby's three");
    }

    #[test]
    fn r7781013_radiant_its_summons_are_radiant() {
        let s = hero(true, VERDANT_ARIA);
        let beauty = (1..=UNIT_ZONES)
            .filter_map(|lane| s.unit(P1, lane))
            .find(|card| card.def_id == JADE_BEAUTY)
            .expect("the Jade Beauty");
        assert!(beauty.radiant);
    }
}
