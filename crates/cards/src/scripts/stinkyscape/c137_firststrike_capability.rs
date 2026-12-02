//! S #137 Starfleet Commander (SPEC §8.10 row 137; R1, R70, R113, R1839002, R1852003, R1852005,
//! R1852006, R1857002, R1859006, R3869001, R5106000). File keeps its pre-#2521 name.
//! Cry (R1): with a Dormant Starship (`building_a_ship`, R1852005), `awaken` launches it for nothing
//! (R1839002, R1852003, R1852006); then a Discover (§6.3) of all four War Doctrines (R1857002, R5382011;
//! `script_before_5382` offers three) from `query::war_doctrines` (R3869001), and a free `cast_new` of the
//! pick counted as played (R70), Radiant on the Radiant face. The Doctrine resolves inside the Cry, before
//! the Starship's fused When launched answers (R113), so its Starship line reads the Starship before those
//! (R1859006). The Discover's prompt names the card as the catalog version spells it (`def_of`, R767000),
//! so a pre-rename replay asks as it did. S #176 casts the same effect via `crate::war_doctrine`.
//!
//! R5106000: the Dormant Starship is read once, as the Cry begins, so a fused Cry that asks during the
//! launch (S #40 Poison Capsule) is answered and the Discover follows (`script_before_launch_read_once`,
//! R767000, rebuilt after the answer and lost the Discover).
use jackioh_engine::prelude::*;

use crate::war_doctrine::{PICKED, Read, cast_the_pick, doctrine_text, launch_then_discover};

pub const ID: &str = "stinkyscape-137";

/// One face: `read` when it reads its Starship (R5106000), `every` whether its Discover offers all four.
fn firststrike(radiant: bool, read: Read, every: bool) -> Script {
    let doctrine = doctrine_text(radiant);
    Script {
        // R4189000: in hand the card glows while its controller has a Dormant Starship.
        condition_met: Some(condition_hook(|ctx: ConditionContext<'_>| {
            ctx.zone == ConditionZone::Hand
                && dormant_starship_of(ctx.state, ctx.controller).is_some()
        })),
        cry: Some(hook(move |ctx| {
            let name = &def_of(Some(&*ctx.state), ID).name;
            let prompt = format!("{name}: Discover {doctrine} to cast");
            launch_then_discover(ctx, prompt, read, every)
        })),
        resume: IndexMap::from([(PICKED, cast_the_pick(radiant))]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: firststrike(false, Read::Once, true),
        radiant: firststrike(true, Read::Once, true),
    }
}

/// R767000: v0.7.0 and before, its Discover offering three War Doctrines (R5382011); `KEPT_SCRIPTS`.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: firststrike(false, Read::Once, false),
        radiant: firststrike(true, Read::Once, false),
    }
}

/// R767000: before #5106, the Starship was read again as the list was built (R5106000).
pub fn script_before_launch_read_once() -> CardScripts {
    CardScripts {
        base: firststrike(false, Read::EachBuild, false),
        radiant: firststrike(true, Read::EachBuild, false),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;

    /// R3869001: the War Doctrine pool, pinned so a change to it is deliberate.
    const WAR_DOCTRINES: [&str; 4] = [
        "stinkyscape-137-1",
        "stinkyscape-137-2",
        "stinkyscape-137-3",
        "stinkyscape-137-4",
    ];

    #[test]
    fn r3869001_the_war_doctrine_pool_is_the_four_it_named_in_the_same_order() {
        crate::register_all();
        let pool = with_pool_shift(0, || crate::query::pool_ids(&crate::query::war_doctrines()));
        assert_eq!(pool, WAR_DOCTRINES.map(str::to_string).to_vec());
    }
    use crate::built_starship;
    use jackioh_engine::prelude::{building_a_ship, is_launched_starship};
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const CHASSIS: &str = "stinkyscape-048"; // Ultralight Chassis
    const CAPACITOR: &str = "stinkyscape-133"; // Ultra Capacitor
    const VANILLA: &str = "core-008"; // Mr. Vanilla
    const CAPSULE: &str = "stinkyscape-040"; // Poison Capsule: asks where its counters go

    fn played(seed: &str, radiant: bool) -> (Scenario, String) {
        let (mut s, ship) = built_starship(
            seed,
            json!([{ "def": CHASSIS, "lane": 1 }, { "def": CAPACITOR, "lane": 2 }]),
            json!({ "hand": [{ "def": ID, "radiant": radiant }] }),
            json!({ "field": [{ "def": VANILLA, "lane": 1 }] }),
        );
        let mana = s.state().players.p1.mana.current;
        s.play(ID, json!({ "zone": 4 }));
        assert_eq!(
            s.state().players.p1.mana.current,
            mana - 4,
            "the launch costs nothing beside the card"
        );
        (s, ship)
    }

    /// p1's Starship fused from a Poison Capsule and an Ultralight Chassis; the Capsule's fused Cry asks
    /// where its counters go.
    fn played_with_a_capsule(seed: &str) -> (Scenario, String) {
        let (mut s, ship) = built_starship(
            seed,
            json!([{ "def": CAPSULE, "lane": 1 }, { "def": CHASSIS, "lane": 2 }]),
            json!({ "hand": [ID] }),
            json!({ "field": [{ "def": VANILLA, "lane": 1 }] }),
        );
        s.play(ID, json!({ "zone": 4 }));
        assert!(is_launched_starship(s.card(ship.as_str())));
        let prompt = &s.state().pending.as_ref().expect("the Capsule's placement").prompt;
        assert!(!prompt.starts_with("Starfleet Commander:"), "the placement asks first: {prompt}");
        s.answer(json!(ship));
        (s, ship)
    }

    #[test]
    fn r5106000_a_fused_cry_that_asks_during_the_launch_is_answered_then_the_discover_opens() {
        let (mut s, ship) = played_with_a_capsule("r5106000-s137");
        assert_eq!(s.card(ship.as_str()).counters.plague, Some(2), "the Capsule's counters");
        let prompt = &s.state().pending.as_ref().expect("the Discover").prompt;
        assert!(prompt.starts_with("Starfleet Commander:"), "{prompt}");
        let options = s.prompt_modes();
        assert!(options.iter().all(|option| WAR_DOCTRINES.contains(&option.as_str())), "{options:?}");
        let pick = options[0].clone();
        s.answer(json!(pick));
        assert!(
            s.state().players.p1.graveyard.iter().any(|card| card.def_id == pick),
            "the Doctrine cast"
        );
    }

    /// R767000: the kept pre-#5106 script rebuilt its list after the answer and lost the Discover.
    #[test]
    fn r767000_r5106000_the_kept_script_loses_the_discover_after_a_fused_cry_asks() {
        crate::under_kept(ID, super::script_before_launch_read_once(), || {
            let (s, _ship) = played_with_a_capsule("r767000-s137-kept");
            assert!(s.state().pending.is_none(), "no Discover");
            let graveyard = &s.state().players.p1.graveyard;
            assert!(
                !graveyard.iter().any(|card| WAR_DOCTRINES.contains(&card.def_id.as_str())),
                "no Doctrine cast"
            );
        });
    }

    #[test]
    fn r1859006_r5382011_with_a_dormant_starship_its_cry_launches_it_then_discovers_all_four_war_doctrines() {
        let (s, ship) = played("r1859006-launch", false);
        assert!(is_launched_starship(s.card(ship.as_str())));
        assert!(!building_a_ship(s.state(), P1));
        let prompt = &s.state().pending.as_ref().expect("the Discover").prompt;
        assert!(prompt.starts_with("Starfleet Commander:"), "{prompt}");
        let mut options = s.prompt_modes();
        options.sort();
        let mut every: Vec<String> = WAR_DOCTRINES.iter().map(|id| id.to_string()).collect();
        every.sort();
        assert_eq!(options, every, "all four, each once");
    }

    #[test]
    fn r767000_r5382011_the_kept_script_discovers_three() {
        crate::under_kept(ID, super::script_before_5382(), || {
            let (s, _ship) = played("r1859006-kept-three", false);
            assert_eq!(s.prompt_modes().len(), 3);
        });
    }

    #[test]
    fn r1859006_the_pick_is_cast_free_before_the_starships_when_launched() {
        for radiant in [false, true] {
            let (mut s, ship) = played("r1859006-cast", radiant);
            let max_health = s.stats(ship.as_str()).max_health;
            let mana = s.state().players.p1.mana.current;
            let pick = s.prompt_modes()[0].clone();
            s.answer(json!(pick));
            assert_eq!(s.state().players.p1.mana.current, mana, "the cast is free");
            let types: Vec<GameEventType> = s.last_events().iter().map(GameEvent::event_type).collect();
            let cast = types
                .iter()
                .position(|kind| *kind == GameEventType::CardResolved)
                .expect("the Doctrine resolved");
            let buffed = types
                .iter()
                .rposition(|kind| *kind == GameEventType::Buffed)
                .expect("the Capacitor's When launched");
            assert!(cast < buffed, "the Doctrine first, then the When launched: {types:?}");
            assert_eq!(s.stats(ship.as_str()).max_health, max_health + 1);
            let doctrine = s
                .state()
                .players
                .p1
                .graveyard
                .iter()
                .find(|card| card.def_id == pick)
                .expect("the Doctrine in the graveyard")
                .clone();
            assert_eq!(doctrine.radiant, radiant);
            assert_eq!(s.stats(s.unit_at(P1, 4).id.as_str()).attack, if radiant { 14 } else { 7 });
        }
    }

    #[test]
    fn radiant_14_14_and_the_doctrine_cast_radiant() {
        let (mut s, _ship) = played("s137-radiant", true);
        assert_eq!(s.stats(s.unit_at(P1, 4).id.as_str()).attack, 14);
        assert_eq!(s.stats(s.unit_at(P1, 4).id.as_str()).health, 14);
        let pick = s.prompt_modes()[0].clone();
        s.answer(json!(pick));
        let doctrine = s
            .state()
            .players
            .p1
            .graveyard
            .iter()
            .find(|card| card.def_id == pick)
            .expect("the Doctrine in the graveyard")
            .clone();
        assert!(doctrine.radiant, "the Doctrine is cast Radiant");
    }

    #[test]
    fn r1859006_the_launch_spends_no_launch_price() {
        let (mut s, _ship) = built_starship(
            "r1859006-price",
            json!([{ "def": CHASSIS, "lane": 1 }]),
            json!({ "hand": [ID] }),
            json!({}),
        );
        s.state_mut().players.p1.mods.push(PlayerModifier {
            id: "liftoff".to_string(),
            expiry: ModifierExpiry::Used,
            kind: ModifierKind::StarshipLaunchCost { cost: 0 },
        });
        s.play(ID, json!({ "zone": 4 }));
        assert_eq!(s.state().players.p1.mods.len(), 1, "the price stays for a later launch");
    }

    #[test]
    fn r1859006_with_no_dormant_starship_it_does_nothing() {
        let mut s = crate::scenario(json!({
            "seed": "r1859006-none",
            "active": "p1",
            "p1": { "hand": [ID, VANILLA], "mana": 10, "library": crate::filler(4) },
            "p2": { "hand": crate::filler(1), "library": crate::filler(4) },
        }));
        s.play(ID, json!({ "zone": 1 }));
        assert!(s.state().pending.is_none(), "no Discover");
        assert!(
            !s.last_events()
                .iter()
                .any(|event| event.event_type() == GameEventType::StarshipLaunched)
        );
    }

    fn holding(seed: &str, radiant: bool) -> (Scenario, String) {
        built_starship(
            seed,
            json!([{ "def": CHASSIS, "lane": 1 }, { "def": CAPACITOR, "lane": 2 }]),
            json!({ "hand": [{ "def": ID, "radiant": radiant }] }),
            json!({ "field": [{ "def": VANILLA, "lane": 1 }] }),
        )
    }

    /// R4189000: with a Dormant Starship the Commander glows in hand; the play opens the Discover.
    #[test]
    fn r4189000_glows_with_a_dormant_starship_and_the_cry_then_launches_it() {
        for radiant in [false, true] {
            let (mut s, ship) = holding(&format!("r4189000-glow-{radiant}"), radiant);
            let commander = s.card(ID).id.clone();
            assert!(hand_glows(&s, &commander, P1), "radiant {radiant}");
            assert!(
                !serde_json::to_string(&s.view(PlayerId::P2)).unwrap().contains("conditionActive"),
                "the opponent never sees the flag"
            );
            s.play(ID, json!({ "zone": 4 }));
            assert!(is_launched_starship(s.card(ship.as_str())), "radiant {radiant}");
            assert!(s.state().pending.is_some(), "the Discover opens");
        }
    }

    #[test]
    fn r4189000_dark_without_a_dormant_starship_and_the_cry_then_does_nothing() {
        for radiant in [false, true] {
            let mut s = crate::scenario(json!({
                "seed": format!("r4189000-dark-{radiant}"),
                "active": "p1",
                "p1": { "hand": [{ "def": ID, "radiant": radiant }, VANILLA], "mana": 10, "library": crate::filler(4) },
                "p2": { "hand": crate::filler(1), "library": crate::filler(4) },
            }));
            let commander = s.card(ID).id.clone();
            assert!(!hand_glows(&s, &commander, P1), "radiant {radiant}");
            s.play(ID, json!({ "zone": 1 }));
            assert!(s.state().pending.is_none(), "no Discover");
            assert!(
                !s.last_events()
                    .iter()
                    .any(|event| event.event_type() == GameEventType::StarshipLaunched)
            );
        }
    }
}
