//! #42 Selective Breeding (SPEC §8.2; R55, R59, R60, R61, R65, R74, R135, R831014, R1431, R1438, R1748003, R3536002, R3551000, R311, R767000, R7619000, R8905000).
//! `exile_matching` over the library with `maxCost` 2, each card's cost read per R65 (R831014). Exile moves
//! straight to the exile zone (§2.1, §4.5, §6.3; no death trigger, R61) and bumps the exile counter (R55).
//! Survivors turn Radiant via seeded RNG (CLAUDE.md rule 4, R60, R1438); the Radiant face marks 100% directly
//! (§5.2, R74). Issue #7619 took off S01's "Evolve all cards in your deck"; `script_before_7619` keeps it.

use jackioh_engine::effects::{evolve_deck, exile_matching, radiant_chance};
use jackioh_engine::prelude::*;

pub const ID: &str = "core-042";

/// Both faces: each card's cost read per R65 as the clause resolves (X card out of play 0, embiggen its
/// base price, R831014).
const SELECTIVE_BREEDING_MAX_COST: i32 = 2;

/// The base face's printed "30% chance" (R1748003), before it was the declared `chance`.
const BASE_CHANCE: f64 = 0.3;
const RADIANT_CHANCE: f64 = 1.0;

const PERCENT: i32 = 100;

/// The faces differ only in the chance (§6.1): base the declared `chance` (or 30% when `declared` is
/// off), Radiant certain. Each card rolls at the net luck (R8905000), with `net` off only the Lucky given
/// (R1438). The exile runs first, the chance rolls over what is left, and `evolves` (replays before issue
/// #7619) marks survivors that print an Evolve (R3536002, S01).
pub(crate) fn selective_breeding(radiant: bool, declared: bool, evolves: bool, net: bool) -> Script {
    Script {
        // A Spell's script hangs off `cry`: that is its on-resolve hook (§10.9).
        cry: Some(hook(move |ctx| {
            let chance = if radiant {
                RADIANT_CHANCE
            } else if declared {
                f64::from(param(&*ctx, "chance")) / f64::from(PERCENT)
            } else {
                BASE_CHANCE
            };
            let lucky = ctx.live_self().map_or(0, |me| {
                if net { lucky_on(&*ctx.state, me) } else { given_lucky_on(me) }
            });
            let mut chance_args = json!({ "zone": "library", "chance": chance });
            if lucky != 0 {
                chance_args["lucky"] = json!(lucky);
            }
            let mut effects = vec![
                exile_matching(json_as(json!({ "zones": ["library"], "maxCost": SELECTIVE_BREEDING_MAX_COST }))),
                radiant_chance(json_as(chance_args)),
            ];
            if evolves {
                effects.push(evolve_deck(json_as(json!({}))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: selective_breeding(false, true, false, true),
        radiant: selective_breeding(true, true, false, true),
    }
}

/// R767000: kept for replays before issue #7619, when the Breeding evolved the deck (R3536002).
pub fn script_before_7619() -> CardScripts {
    CardScripts {
        base: selective_breeding(false, true, true, false),
        radiant: selective_breeding(true, true, true, false),
    }
}

/// R767000: kept for replays through v0.5.13g, when the Breeding marked no deck.
pub fn script_v0_5_13g() -> CardScripts {
    CardScripts {
        base: selective_breeding(false, true, false, false),
        radiant: selective_breeding(true, true, false, false),
    }
}

/// R767000: kept for replays through v0.4.4b, when the base face's chance was printed.
pub fn script_v0_4_4b() -> CardScripts {
    CardScripts {
        base: selective_breeding(false, false, false, false),
        radiant: selective_breeding(true, false, false, false),
    }
}

// #42 Selective Breeding (SPEC §8.2, §5.2, §6.1 Lucky, §10.7; R60, R65, R80, R831014).
#[cfg(test)]
mod tests {
    use super::{ID, script, script_before_7619, script_v0_4_4b, script_v0_5_13g};
    use crate::testing::*;

    const PLAIN: &str = "core-025";
    const VANILLA: &str = "core-008";

    fn copies(n: usize, card: &'static str) -> Vec<Value> {
        vec![json!(card); n]
    }

    fn mixed() -> Vec<Value> {
        let mut library = copies(50, PLAIN);
        library.extend(copies(4, VANILLA));
        library.extend(copies(3, STOCKPILE));
        library
    }

    /// p1 casts Selective Breeding (Radiant on `radiant`) over `library`; #21 Hinder keeps the turn alive (R82).
    fn cast_face(radiant: bool, library: Vec<Value>, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": "core-042", "radiant": radiant }, "core-021"], "library": library },
        }));
        s.play("core-042", json!({}));
        s
    }

    fn cast(library: Vec<Value>, seed: &str) -> Scenario {
        cast_face(false, library, seed)
    }

    /// The effects a face returns, by `kind`; a hook reads only its card's declared `chance` (R1748003).
    fn effect_kinds(hook: Option<&Hook>) -> Vec<&'static str> {
        let Some(hook) = hook else {
            return vec![];
        };
        let mut state = scenario(json!({})).state().clone();
        let mut events = Vec::new();
        let mut rng = Rng::new(&state.seed, state.rng_cursor);
        let mut ctx = EffectContext::new(EngineSink::new(&mut state, &mut events, &mut rng), PlayerId::P1);
        ctx.def_id = Some(ID.to_string());
        hook(&mut ctx).iter().map(|effect| effect.kind).collect()
    }

    /// p1 casts the base face over `library` after `buffs` Buffs (one Nerf for `None`) of its `chance`.
    fn converted_tuned(buffs: Option<usize>, seed: &str) -> usize {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": ["core-042", "core-021"], "library": mixed() },
        }));
        match buffs {
            Some(buffs) => {
                for _ in 0..buffs {
                    crate::upgrade_number(&mut s, "core-042", "chance");
                }
            }
            None => {
                crate::degrade_number(&mut s, "core-042", "chance");
            }
        }
        s.play("core-042", json!({}));
        s.pile(PlayerId::P1, "library").iter().filter(|card| card.radiant).count()
    }

    #[test]
    fn r1748003_chance_moves_with_a_buff_or_a_nerf() {
        crate::register_all();
        let plain = cast(mixed(), "selective-breeding-tuned")
            .pile(PlayerId::P1, "library")
            .iter()
            .filter(|card| card.radiant)
            .count();
        assert!(converted_tuned(None, "selective-breeding-tuned") <= plain);
        assert_eq!(converted_tuned(Some(5), "selective-breeding-tuned"), 50);
    }

    #[test]
    fn r1748003_r767000_the_v0_4_4b_kept_script_keeps_its_printed_chance() {
        crate::under_kept(ID, script_v0_4_4b(), || {
            assert!(converted_tuned(Some(5), "selective-breeding-tuned") < 50);
        });
    }

    /// R1748003: the base face's declared `chance` is 50, the Radiant face's 100.
    #[test]
    fn issue_3136_the_declared_chance_is_50_on_the_base_face_and_100_on_the_radiant() {
        crate::register_all();
        let params = crate::js(&crate::card_def(ID).params);
        assert_eq!(params[0]["key"], "chance");
        assert_eq!(params[0]["base"], 50);
        assert_eq!(params[0]["radiant"], 100);
    }

    fn radiant_flags(s: &Scenario) -> Vec<bool> {
        s.pile(PlayerId::P1, "library")
            .iter()
            .map(|card| card.radiant)
            .collect()
    }

    fn sorted_def_ids(s: &Scenario, pile: &str) -> Vec<String> {
        let mut ids = def_ids(&s.pile(PlayerId::P1, pile));
        ids.sort();
        ids
    }

    mod base {
        use super::*;

        #[test]
        fn r831014_exiles_every_card_in_your_deck_that_costs_2_or_less_and_keeps_the_rest() {
            let mut library = copies(4, PLAIN);
            library.extend(copies(2, MENACE));
            library.extend(copies(3, VANILLA));
            library.extend(copies(2, STOCKPILE));
            let s = cast(library, "selective-breeding");

            assert_eq!(sorted_def_ids(&s, "exile"), vec![STOCKPILE, STOCKPILE, VANILLA, VANILLA, VANILLA]);
            assert_eq!(sorted_def_ids(&s, "library"), vec![MENACE, MENACE, PLAIN, PLAIN, PLAIN, PLAIN]);
        }

        #[test]
        fn r831014_r65_an_x_card_counts_as_0_an_embiggen_card_at_its_base_price_and_a_cost_change_counts() {
            let library = vec![
                json!("core-024"),                           // Efficiency Dividend, X: 0 out of play.
                json!("core-056"),                           // Jilliax: embiggen, base price.
                json!("core-046"),                           // Suppressive Aura: embiggen, base price.
                json!({ "def": MENACE, "costMod": -1 }),     // (3) made (2): exiled.
                json!({ "def": VANILLA, "costMod": 2 }),     // (1) made (3): kept.
                json!(MENACE),                               // (3): kept.
            ];
            let s = cast(library, "selective-breeding-r65");

            assert_eq!(sorted_def_ids(&s, "exile"), vec!["core-019", "core-024", "core-046", "core-056"]);
            assert_eq!(sorted_def_ids(&s, "library"), vec![VANILLA, MENACE]);
        }

        #[test]
        fn an_empty_library_exiles_nothing_and_the_spell_still_counts_as_played() {
            let mut s = cast(vec![], "selective-breeding");

            assert_eq!(s.pile(PlayerId::P1, "exile").len(), 0);
            s.expect_events(json!(["cardPlayed"]));
            s.expect_in_zone("core-042", "graveyard");
        }

        #[test]
        fn rolls_each_remaining_library_card_independently_at_50_percent_so_neither_0_nor_all_50_come_up() {
            let s = cast(mixed(), "selective-breeding");
            let remaining = s.pile(PlayerId::P1, "library");

            assert_eq!(remaining.len(), 50);
            let converted = remaining.iter().filter(|card| card.radiant).count();
            assert!(converted > 0);
            assert!(converted < 50);
        }

        #[test]
        fn r60_r831014_the_exiled_cards_are_never_rolled_the_exile_happens_first_the_chance_rolls_over_what_is_left() {
            let s = cast(mixed(), "selective-breeding");

            assert_eq!(s.pile(PlayerId::P1, "exile").len(), 7);
            assert!(s.pile(PlayerId::P1, "exile").iter().all(|card| !card.radiant));
        }

        #[test]
        fn s9_3_is_deterministic_the_same_seed_and_steps_give_the_same_flags() {
            assert_eq!(
                radiant_flags(&cast(mixed(), "selective-breeding-determinism")),
                radiant_flags(&cast(mixed(), "selective-breeding-determinism")),
            );
        }

        #[test]
        fn s10_9_the_base_face_is_one_exile_effect_followed_by_one_chance_effect_in_that_order() {
            assert_eq!(
                effect_kinds(script().base.cry.as_ref()),
                vec!["exileMatching", "radiantChance"],
            );
        }
    }

    /// R1438: given Lucky 1, the base face rolls each card twice at 50%: more cards come up Radiant.
    #[test]
    fn r1438_given_lucky_1_the_base_face_rolls_twice_and_keeps_the_better() {
        let plain = cast(mixed(), "selective-breeding-lucky");
        let mut lucky = scenario(json!({
            "seed": "selective-breeding-lucky",
            "p1": { "hand": ["core-042", "core-021"], "library": mixed() },
        }));
        crate::give_lucky(&mut lucky, "core-042", 1);
        lucky.play("core-042", json!({}));

        assert_eq!(lucky.state().rng_cursor - plain.state().rng_cursor, 50);
        let converted = |s: &Scenario| {
            s.pile(PlayerId::P1, "library")
                .iter()
                .filter(|card| card.radiant)
                .count()
        };
        assert!(converted(&lucky) > converted(&plain));
        assert!(converted(&lucky) < 50);
    }

    /// The base face over `mixed()`: the cast's draws and the cards it made Radiant.
    fn breed(lucky: bool, unlucky: bool) -> (u32, usize) {
        let mut s = scenario(json!({
            "seed": "selective-breeding-net-luck",
            "p1": { "hand": ["core-042", "core-021", "vainglorious-105"], "library": mixed(), "mana": 20 },
        }));
        if lucky {
            s.play("vainglorious-105", json!({}));
        }
        if unlucky {
            s.card_mut("core-042").granted_keywords.push(Keyword::Unlucky { n: 1 });
        }
        let before = s.state().rng_cursor;
        s.play("core-042", json!({}));
        let radiants = s.pile(PlayerId::P1, "library").iter().filter(|card| card.radiant).count();
        (s.state().rng_cursor - before, radiants)
    }

    #[test]
    fn r8905000_player_wide_lucky_2_rolls_each_card_twice_more() {
        crate::register_all();
        let (plain_draws, plain) = breed(false, false);
        let (lucky_draws, lucky) = breed(true, false);
        assert_eq!((plain_draws, lucky_draws), (50, 150));
        assert!(lucky > plain, "{lucky} > {plain}");
    }

    #[test]
    fn r8905000_unlucky_1_rolls_each_card_twice_and_keeps_a_miss() {
        crate::register_all();
        let (_, plain) = breed(false, false);
        let (draws, unlucky) = breed(false, true);
        assert_eq!(draws, 100);
        assert!(unlucky < plain, "{unlucky} < {plain}");
    }

    #[test]
    fn r8905000_r767000_the_kept_script_ignores_player_wide_lucky() {
        crate::under_kept(ID, crate::history::selective_breeding_before_8905(), || {
            let (draws, radiants) = breed(true, false);
            assert_eq!(draws, 50);
            assert_eq!(radiants, breed(false, false).1);
        });
    }

    mod radiant {
        use super::*;

        #[test]
        fn r831014_the_radiant_face_exiles_the_same_cards_and_every_card_left_becomes_radiant() {
            let s = cast_face(true, mixed(), "selective-breeding");

            assert_eq!(s.pile(PlayerId::P1, "exile").len(), 7);
            assert!(s.pile(PlayerId::P1, "exile").iter().all(|card| !card.radiant));
            assert_eq!(radiant_flags(&s), vec![true; 50]);
        }

        #[test]
        fn r831014_it_prints_no_lucky_since_patch_v0_3_10() {
            crate::register_all();
            let def = crate::card_def(ID);
            assert!(def.radiant.keywords.is_empty());
            assert!(def.base.keywords.is_empty());
        }

        #[test]
        fn s10_9_the_radiant_face_is_the_same_pair_of_effects_so_only_the_chance_changed() {
            assert_eq!(
                effect_kinds(script().radiant.cry.as_ref()),
                vec!["exileMatching", "radiantChance"],
            );
        }

        #[test]
        fn r3536002_the_kept_script_before_7619_still_evolves_the_deck() {
            assert_eq!(
                effect_kinds(script_before_7619().base.cry.as_ref()),
                vec!["exileMatching", "radiantChance", "evolveDeck"],
            );
            assert_eq!(
                effect_kinds(script().base.cry.as_ref()),
                vec!["exileMatching", "radiantChance"],
                "R7619000: today's evolves nothing"
            );
        }

        #[test]
        fn the_kept_script_marks_nothing() {
            crate::under_kept("core-042", script_v0_5_13g(), || {
                let mut s = scenario(json!({
                    "seed": "selective-breeding-kept",
                    "p1": {
                        "hand": ["core-042", "core-021"],
                        "library": [{ "def": "classicplus-049", "costMod": 2 }, "core-019"],
                    },
                }));
                s.play("core-042", json!({}));
                assert_eq!(s.pile(PlayerId::P1, "library").len(), 2);
                assert!(s
                    .pile(PlayerId::P1, "library")
                    .iter()
                    .all(|card| card.enters_evolved.is_none()));
            });
        }
    }

    mod r311_the_owners_library_list {
        use super::*;

        #[test]
        fn r311_a_card_rolled_radiant_inside_the_library_is_still_listed_with_the_face_it_went_in_with() {
            let s = cast(copies(57, PLAIN), "selective-breeding");
            let remaining = s.pile(PlayerId::P1, "library");
            assert!(remaining.iter().any(|card| card.radiant));

            // The rolls happened where nobody reads them (R177), so the list shows none of them.
            assert_eq!(
                serde_json::to_value(&s.view(PlayerId::P1).you.own_library).unwrap(),
                json!({
                    "cards": [{ "defId": PLAIN, "radiant": false, "count": remaining.len() }],
                    "unknown": 0,
                }),
            );
        }
    }
}
