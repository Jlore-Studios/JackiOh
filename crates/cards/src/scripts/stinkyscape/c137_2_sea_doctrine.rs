//! S #137.2 Sea Doctrine (SPEC §8.10 row 137.2; R49, R1852005, R1859007, R1859009).
//! `give_units_keyword { Deft }` is a player modifier for the rest of the game (R49, R1859007). Then `heal`
//! on the caster's hero by multiplier × the launched Starship's Health (`launched_starship_of`, R1852005)
//! as it stands, damage counted, no cap on a hero (§6.3 Heal, R1859009); no launched Starship, no heal.

use jackioh_engine::prelude::*;

use crate::live_counts::in_hand;

pub const ID: &str = "stinkyscape-137-2";

fn sea_doctrine() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let mut effects = vec![give_units_keyword(GiveUnitsKeywordArgs { keyword: Keyword::Deft })];
            let Some(ship) = launched_starship_of(&*ctx.state, ctx.controller) else {
                return effects;
            };
            let amount = param(&*ctx, "multiplier") * unit_view(&*ctx.state, ship).health;
            if amount > 0 {
                effects.push(heal(json_as(json!({
                    "target": { "of": "selfHero" },
                    "amount": amount,
                }))));
            }
            effects
        })),
        preview: Some(in_hand(|ctx| {
            let ship = launched_starship_of(ctx.state, ctx.controller);
            [count_preview("your Starship's Health", ship.map_or(0, |ship| unit_view(ctx.state, ship).health))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script: the Radiant face's five times is its declared multiplier, read by `param`.
    let base = sea_doctrine();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const CRYSTAL: &str = "stinkyscape-132";
    const VANILLA: &str = "core-008";

    fn has_deft(s: &Scenario, id: &str) -> bool {
        s.stats(id)
            .keywords
            .iter()
            .any(|keyword| keyword.kind() == KeywordKind::Deft)
    }

    /// p1's Starship (one Defensive Crystal, 3/6), launched if `launch`, with 2 damage; p1's hero at 20, a
    /// Mr. Vanilla in lane 3 and the Doctrine in hand, not yet cast.
    fn board(seed: &str, radiant: bool, launch: bool) -> Scenario {
        let (mut s, ship) = built_starship(
            seed,
            json!([{ "def": CRYSTAL, "lane": 1 }]),
            json!({
                "hand": [card_spec(ID, radiant)],
                "field": [{ "def": VANILLA, "lane": 3 }],
                "health": 20,
            }),
            json!({}),
        );
        if launch {
            launch_starship(&mut s, &ship);
            s.card_mut(ship.as_str()).damage = 2;
        }
        s.state_mut().players.p1.mana.current = 10;
        s
    }

    fn healed(seed: &str, radiant: bool, launch: bool) -> (Scenario, i32) {
        let mut s = board(seed, radiant, launch);
        s.play(ID, json!({}));
        let health = s.state().players.p1.hero.health;
        (s, health)
    }

    #[test]
    fn r1859009_it_heals_its_casters_hero_twice_the_starships_health_damage_counted() {
        let (s, health) = healed("r1859009-sea", false, true);
        assert_eq!(health, 20 + 2 * (6 - 2));
        assert!(has_deft(&s, s.unit_at(P1, 3).id.as_str()));
    }

    #[test]
    fn r1859009_radiant_five_times_past_the_starting_health() {
        let (_s, health) = healed("r1859009-sea-radiant", true, true);
        assert_eq!(health, 20 + 5 * (6 - 2));
    }

    #[test]
    fn multiplier_reads_through_param() {
        let mut s = board("sea-param", false, true);
        let multiplier = crate::upgrade_number(&mut s, ID, "multiplier");
        s.play(ID, json!({}));
        assert_eq!(s.state().players.p1.hero.health, 20 + multiplier * (6 - 2));
    }

    #[test]
    fn r1859007_with_no_launched_starship_only_the_keyword() {
        let (mut s, health) = healed("r1859007-sea-none", false, false);
        assert_eq!(health, 20);
        assert!(has_deft(&s, s.unit_at(P1, 3).id.as_str()));
        s.end_turn();
        s.end_turn();
        assert!(has_deft(&s, s.unit_at(P1, 3).id.as_str()), "for the rest of the game");
    }
}
