//! S #137.3 Air Doctrine (SPEC §8.10 row 137.3; R59, R60, R1748001, R1852005, R1859007, R1859010).
//! `give_units_keyword { Rush }` is a player modifier for the rest of the game (R1859007). Then §4.4's
//! `damage_split`: N hits of 1, N = multiplier × the launched Starship's Attack (`launched_starship_of`,
//! R1852005), each to a random enemy still standing by the match rng (R60), the caster's Spell Damage
//! raising each hit (R1859010); no launched Starship, nothing.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-137-3";

fn air_doctrine() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let mut effects = vec![give_units_keyword(GiveUnitsKeywordArgs { keyword: Keyword::Rush })];
            let Some(ship) = launched_starship_of(&*ctx.state, ctx.controller) else {
                return effects;
            };
            let amount = param(&*ctx, "multiplier") * unit_view(&*ctx.state, ship).attack;
            if amount > 0 {
                effects.push(damage_split(json_as(json!({ "amount": amount }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script: the Radiant face's twice is its declared multiplier, read by `param`.
    let base = air_doctrine();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::{built_starship, launch_starship};
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const AP_ROUNDS: &str = "stinkyscape-100"; // AP Rounds
    const VANILLA: &str = "core-008"; // Mr. Vanilla
    const SOLARIUS: &str = "classicplus-038"; // Solarius: Spell Damage +2

    fn hits(s: &Scenario) -> Vec<String> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Damage { target_id, amount: 1, .. } => Some(target_id.clone()),
                _ => None,
            })
            .collect()
    }

    /// p1's Starship (two AP Rounds, 6/2), launched if `launch`; p2 with two Mr. Vanillas; the Doctrine in
    /// p1's hand. Returns the scenario and what an enemy hit may name: p2's hero and Units.
    fn board(seed: &str, radiant: bool, launch: bool) -> (Scenario, Vec<String>) {
        let (mut s, ship) = built_starship(
            seed,
            json!([{ "def": AP_ROUNDS, "lane": 1 }, { "def": AP_ROUNDS, "lane": 2 }]),
            json!({
                "hand": [{ "def": ID, "radiant": radiant }, VANILLA],
                "field": [{ "def": VANILLA, "lane": 3 }],
            }),
            json!({ "field": [{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }] }),
        );
        if launch {
            launch_starship(&mut s, &ship);
        }
        let enemies = vec![
            "hero-p2".to_string(),
            s.unit_at(PlayerId::P2, 1).id,
            s.unit_at(PlayerId::P2, 2).id,
        ];
        s.state_mut().players.p1.mana.current = 10;
        (s, enemies)
    }

    fn cast(seed: &str, radiant: bool, launch: bool) -> (Scenario, Vec<String>) {
        let (mut s, enemies) = board(seed, radiant, launch);
        s.play(ID, json!({}));
        (s, enemies)
    }

    #[test]
    fn r1859010_hits_of_1_equal_to_the_starships_attack_split_among_the_enemies() {
        let (s, enemies) = cast("r1859010-air", false, true);
        let hits = hits(&s);
        assert_eq!(hits.len(), 6);
        assert!(hits.iter().all(|target| enemies.contains(target)), "{hits:?}");
        let has_rush = s
            .stats(s.unit_at(P1, 3).id.as_str())
            .keywords
            .iter()
            .any(|keyword| keyword.kind() == KeywordKind::Rush);
        assert!(has_rush);
    }

    /// Its caster's Spell Damage raises each hit (§4.4 step 0), on either face.
    #[test]
    fn r1859010_spell_damage_raises_each_hit() {
        for (radiant, count) in [(false, 6), (true, 12)] {
            let (mut s, ship) = built_starship(
                "r1859010-air-spell-damage",
                json!([{ "def": AP_ROUNDS, "lane": 1 }, { "def": AP_ROUNDS, "lane": 2 }]),
                json!({ "hand": [{ "def": ID, "radiant": radiant }, VANILLA], "field": [{ "def": SOLARIUS, "lane": 3 }] }),
                json!({}),
            );
            launch_starship(&mut s, &ship);
            s.state_mut().players.p1.mana.current = 10;
            s.play(ID, json!({}));
            let raised = s
                .last_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Damage { target_id, amount: 3, .. } if target_id == "hero-p2"))
                .count();
            assert_eq!(raised, count, "radiant {radiant}: each hit of 1 is 3");
        }
    }

    #[test]
    fn r1859010_the_split_replays_from_the_seed() {
        assert_eq!(hits(&cast("r1859010-air", false, true).0), hits(&cast("r1859010-air", false, true).0));
    }

    #[test]
    fn r1859010_radiant_twice_its_attack() {
        let (s, _) = cast("r1859010-air-radiant", true, true);
        assert_eq!(hits(&s).len(), 12);
    }

    #[test]
    fn multiplier_reads_through_param() {
        let (mut s, _) = board("air-param", false, true);
        let multiplier = crate::upgrade_number(&mut s, ID, "multiplier");
        s.play(ID, json!({}));
        assert_eq!(hits(&s).len(), usize::try_from(multiplier * 6).expect("a count"));
    }

    #[test]
    fn r1859007_with_no_launched_starship_only_the_keyword() {
        let (mut s, _) = cast("r1859007-air-none", false, false);
        assert!(hits(&s).is_empty());
        s.play(VANILLA, json!({ "zone": 4 }));
        let vanilla = s.unit_at(P1, 4).id;
        let has_rush = s
            .stats(vanilla.as_str())
            .keywords
            .iter()
            .any(|keyword| keyword.kind() == KeywordKind::Rush);
        assert!(has_rush);
    }
}
