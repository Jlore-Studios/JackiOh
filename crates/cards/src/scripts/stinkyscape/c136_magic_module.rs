//! S #136 Magic Module (SPEC §8.10 row 136; R380, R1086, R1748001, R1852000, R1852003, R1859001,
//! R1859005, R4334000, R77, R102, R1852001, R767000).
//! Keywords are catalog data. It prints no Equip (R4285001): an Equip pick, a lent Equip (S #16) or a granted one
//! fuses it into a Unit (R1086), its Spell Damage going with it, and its
//! death fuses a copy into its owner's Dormant Starship (R1852000). `spells` is read through `param` on the
//! face the piece fused on (R4334000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-136";

fn magic_module() -> Script {
    Script {
        triggers: vec![when_launched("magic-module", |ctx, _event| {
            vec![add_random_from_catalog(json_as(json!({
                "query": { "type": "Spell", "dealsDamage": true },
                "count": param(ctx, "spells"),
            })))]
        })],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = magic_module();
    CardScripts {
        base: base.clone(),
        radiant: base,
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn added_on_launch(seed: &str, radiant: bool) -> Vec<CardDef> {
        let (mut s, ship) = built_starship(
            seed,
            json!([{ "def": ID, "lane": 1, "radiant": radiant }]),
            json!({}),
            json!({}),
        );
        let before: Vec<String> = s.state().players.p1.hand.iter().map(|card| card.id.clone()).collect();
        launch_starship(&mut s, &ship);
        s.state()
            .players
            .p1
            .hand
            .iter()
            .filter(|card| !before.contains(&card.id))
            .map(|card| card_def(&card.def_id))
            .collect()
    }

    fn assert_damage_spells(added: &[CardDef]) {
        for def in added {
            assert_eq!(def.type_, CardType::Spell, "{}", def.id);
            assert_eq!(def.deals_damage, Some(true), "{}", def.id);
            assert!(!def.token, "{}", def.id);
        }
    }

    #[test]
    fn r1859005_when_launched_one_random_spell_that_deals_damage_goes_to_the_hand() {
        let added = added_on_launch("r1859005-base", false);
        assert_eq!(added.len(), 1);
        assert_damage_spells(&added);
    }

    #[test]
    fn r1859001_a_radiant_piece_adds_two_read_on_the_face_it_fused_on() {
        let added = added_on_launch("r1859005-radiant", true);
        assert_eq!(added.len(), 2);
        assert_damage_spells(&added);
    }

    #[test]
    fn r1859005_on_the_field_its_spell_damage_raises_its_controllers_spell_hits_and_launches_add_nothing() {
        for (radiant, spell_damage) in [(false, 2), (true, 4)] {
            let (mut s, ship) = built_starship(
                "r1859005-field",
                json!([{ "def": AP_ROUNDS, "lane": 1 }]),
                json!({
                    "hand": [LUNAR],
                    "field": [{ "def": ID, "lane": 2, "radiant": radiant }],
                }),
                json!({}),
            );
            let health = s.state().players.p2.hero.health;
            s.play(LUNAR, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
            assert_eq!(s.state().players.p2.hero.health, health - 3 - spell_damage);
            let hand = s.state().players.p1.hand.len();
            launch_starship(&mut s, &ship);
            assert_eq!(s.state().players.p1.hand.len(), hand, "a Module on the field adds nothing");
            assert_eq!(s.state().players.p2.hero.health, health - 3 - spell_damage);
        }
    }

    /// R1086, R1852000: its Spell Damage goes with it into a host and into the Starship.
    #[test]
    fn r1086_r1852000_its_spell_damage_goes_into_a_host_and_into_the_starship() {
        for (radiant, spell_damage) in [(false, 2), (true, 4)] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [{ "def": ID, "radiant": radiant }, LUNAR],
                    // R77: the fused card wears its host's face, so a Radiant Module goes into a Radiant host.
                    "field": [{ "def": VANILLA, "radiant": radiant }],
                    "mana": 10,
                    "library": filler(4),
                },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            crate::give_equip(&mut s, ID);
            s.play(ID, json!({ "zone": 1, "equip": true }));
            let health = s.state().players.p2.hero.health;
            s.play(LUNAR, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
            assert_eq!(s.state().players.p2.hero.health, health - 3 - spell_damage, "in a host, radiant {radiant}");

            let (mut s, ship) = built_starship(
                "r1852000-module-ship",
                json!([{ "def": ID, "lane": 1, "radiant": radiant }]),
                json!({ "hand": [LUNAR] }),
                json!({}),
            );
            launch_starship(&mut s, &ship);
            let health = s.state().players.p2.hero.health;
            s.play(LUNAR, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
            assert_eq!(s.state().players.p2.hero.health, health - 3 - spell_damage, "in the Starship, radiant {radiant}");
        }
    }
}
