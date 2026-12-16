//! SPEC §8.16 VG #206 Crackle (R5865100, R1438, R987, R5236020).
//! One character of either side declared with the play, Unit or hero (§8's Conventions), one `damage` of an
//! amount rolled as the Spell resolves, uniform from the declared `low` to `high`, ends included (S #145's
//! roll): Lucky is the card's net luck (`lucky_on`) plus its caster's Luck, rolling that many more and keeping
//! the highest, below 0 the lowest (R1438, R987, R5236020). The Radiant face prints Lucky 1.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-206";

pub fn script() -> CardScripts {
    let base = Script {
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Harm),
            ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "hero"] }))
        }],
        cry: Some(hook(|ctx| {
            let (low, high) = (param(&*ctx, "low"), param(&*ctx, "high"));
            let (lo, hi) = if low <= high { (low, high) } else { (high, low) };
            let roll = |rng: &mut Rng| lo + rng.int(hi - lo + 1);
            let lucky =
                ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me)) + luck_of(&*ctx.state, ctx.controller);
            let amount = ctx.rng.lucky(lucky, roll, Ord::max);
            vec![damage(json_as(json!({ "to": { "of": "chosen" }, "amount": amount })))]
        })),
        ..Script::default()
    };
    // The same script: the Radiant face's 4 to 8 are its declared `low` and `high`, its Lucky 1 catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const TOUGH: &str = "stand-in (1) 0/40";

    /// The damage one cast deals the enemy Unit, the draws it took, and the first two plain rolls of 4 to 8
    /// from the cursor it began at.
    fn dealt(seed: &str, radiant: bool) -> (i32, u32, [i32; 2]) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), FILLER] },
            "p2": { "hand": [FILLER], "field": [TOUGH] },
        }));
        let unit = s.unit_at(P2, 1);
        let before = s.state().rng_cursor;
        let mut rng = Rng::new(&s.state().seed, before);
        let plain = [4 + rng.int(5), 4 + rng.int(5)];
        s.play(ID, pick::targets(pick::instance(&unit)));
        (s.card(&unit.id).damage, s.state().rng_cursor - before, plain)
    }

    /// Over the seeds every amount from `low` to `high` is dealt, and no other, each from `draws` draws.
    fn rolls_the_range(radiant: bool, low: i32, high: i32, draws: u32) {
        let mut seen: IndexSet<i32> = IndexSet::new();
        for seed in 0..120 {
            let (amount, taken, _) = dealt(&format!("crackle-{radiant}-{seed}"), radiant);
            assert!((low..=high).contains(&amount), "{amount} in {low} to {high}");
            assert_eq!(taken, draws);
            seen.insert(amount);
        }
        let mut seen: Vec<i32> = seen.into_iter().collect();
        seen.sort_unstable();
        assert_eq!(seen, (low..=high).collect::<Vec<i32>>());
    }

    mod base {
        use super::*;

        #[test]
        fn deals_2_to_6_damage_each_seen_over_the_seeds_from_one_roll() {
            rolls_the_range(false, 2, 6, 1);
        }

        #[test]
        fn hits_a_hero_too() {
            let mut s = scenario(json!({ "p1": { "hand": [ID, FILLER] }, "p2": { "hand": [FILLER] } }));
            let before = s.state().players.p2.hero.health;
            s.play(ID, pick::targets(pick::hero("p2")));
            let lost = before - s.state().players.p2.hero.health;
            assert!((2..=6).contains(&lost), "{lost}");
        }
    }

    mod radiant {
        use super::*;

        /// R1438: Lucky 1 rolls twice and keeps the higher.
        #[test]
        fn r1438_deals_4_to_8_damage_from_two_rolls_keeping_the_higher() {
            rolls_the_range(true, 4, 8, 2);
            for seed in 0..40 {
                let seed = format!("crackle-higher-{seed}");
                let (amount, _, [first, second]) = dealt(&seed, true);
                assert_eq!(amount, first.max(second), "{seed}");
            }
        }
    }
}
