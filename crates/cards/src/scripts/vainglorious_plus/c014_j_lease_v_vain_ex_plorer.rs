//! SPEC §8.19 VG+ #14 J-lease V-Vain EX-plorer (R9663000, R9663070, R9663071, R9663072,
//! R9663073, R9663074, R9663075, R9663076, R10005000, R882).

use jackioh_engine::effects::{choose_field_cost, field_craft_steps};
use jackioh_engine::mana::play_cost;
use jackioh_engine::prelude::*;

use crate::live_counts::{in_hand, of_goal};

pub const ID: &str = "vaingloriousplus-014";

fn costs_played(state: &GameState, player: PlayerId) -> i32 {
    i32::try_from(different_costs_played(state, player).len()).unwrap_or(i32::MAX)
}

/// R9663070: the count playing this now would leave.
fn costs_with_this(ctx: &ConditionContext<'_>) -> i32 {
    let own = play_cost(ctx.state, ctx.self_);
    let new = !different_costs_played(ctx.state, ctx.controller).contains(&own);
    costs_played(ctx.state, ctx.controller) + i32::from(new)
}

fn face(secrets: bool) -> Script {
    Script {
        condition_met: Some(condition_hook(|ctx: ConditionContext<'_>| {
            ctx.zone == ConditionZone::Hand && costs_with_this(&ctx) >= param(&ctx, "cards")
        })),
        preview: Some(in_hand(|ctx| {
            [of_goal(
                "different Costs",
                costs_played(ctx.state, ctx.controller),
                param(ctx, "cards"),
            )]
        })),
        cry: Some(hook(|ctx| {
            if costs_played(ctx.state, ctx.controller) < param(ctx, "cards") {
                return vec![];
            }
            vec![choose_field_cost()]
        })),
        resume: field_craft_steps(secrets),
        static_flags: Some(StaticFlags {
            reads_played_costs: Some(true),
            ..StaticFlags::default()
        }),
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
    use jackioh_engine::subsystems::craft::compile_crafted_def;
    use jackioh_engine::subsystems::field_craft::{field_names, field_recipe};
    use jackioh_engine::wire::{CraftFieldOption as Field, FaceKind, PendingOption, PendingView, fill_params};

    /// Any Field Spell of a Backrow lane, made into a crafted one by `crafted`.
    const STAND: &str = "vainglorious-053";
    const COSTS: [i32; 3] = [1, 3, 5];
    const OTHER: &str = "stand-in (6) 7/7";
    const ACTIVATES: usize = 2;

    fn quiet(mut s: Scenario) -> Scenario {
        s.state_mut().players.p1.auto_end_turn = Some(false);
        s.state_mut().players.p2.auto_end_turn = Some(false);
        s
    }

    /// p1 with J-lease in hand and `costs` played this game.
    fn ready(seed: &str, radiant: bool, costs: &[i32]) -> Scenario {
        let mut s = quiet(scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant)], "library": filler(6), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(6) },
        })));
        let log = s.state_mut().players.p1.game_log.get_or_insert_with(Default::default);
        log.played_costs = Some(costs.to_vec());
        s
    }

    fn crafting(seed: &str, radiant: bool) -> Scenario {
        let mut s = ready(seed, radiant, &[0, 1, 3, 4]);
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    /// A crafted Field Spell of `option` (and another) standing in p1's backrow, its id second.
    fn crafted(cost: i32, option: Field, p1: Value, p2: Value) -> (Scenario, String) {
        let other = if option == Field::LavaStream { Field::BurstingGeyser } else { Field::LavaStream };
        let mut p1 = p1;
        p1["backrow"] = json!([STAND]);
        let mut s = quiet(scenario(json!({ "seed": "field-craft", "p1": p1, "p2": p2 })));
        let def = compile_crafted_def(&field_recipe(cost, [option, other]).expect("a known Cost"));
        let card = s.card(STAND).id.clone();
        s.card_mut(card.as_str()).def_id = def.id.clone();
        s.state_mut().transient_defs.insert(def.id.clone(), def);
        (s, card)
    }

    fn used(cost: i32, option: Field, p1: Value, p2: Value) -> Scenario {
        let (mut s, card) = crafted(cost, option, p1, p2);
        s.activate(card.as_str(), json!({ "ability": option.as_str() }));
        s
    }

    fn at_each_cost(check: impl Fn(usize, i32)) {
        for (tier, cost) in COSTS.into_iter().enumerate() {
            check(tier, cost);
        }
    }

    fn plain() -> Value {
        json!({ "hand": [FILLER], "library": filler(4) })
    }

    fn names(cards: &[CardInstance]) -> Vec<String> {
        cards.iter().map(|card| card.def_id.clone()).collect()
    }

    mod r9663070_the_costs_played {
        use super::*;

        #[test]
        fn r9663070_each_different_cost_paid_this_game_counts_once_its_own_among_them() {
            for radiant in [false, true] {
                let spells = ["stand-in (1) Spell", "stand-in (1) 4/4", "stand-in (3) Spell", "stand-in (4) Spell"];
                let mut hand = vec![card_spec(ID, radiant), json!("stand-in (5) Spell")];
                hand.extend(spells.iter().map(|spell| json!(spell)));
                let mut s = quiet(scenario(json!({
                    "seed": "different-costs",
                    "p1": { "hand": hand, "library": filler(4), "mana": 20 },
                    "p2": { "hand": [FILLER], "library": filler(4) },
                })));
                let own = s.hand(P1)[0].id.clone();
                for spell in spells {
                    s.play(spell, json!({}));
                }
                assert_eq!(different_costs_played(s.state(), P1), [1, 3, 4]);
                assert!(!hand_glows(&s, &own, P1), "four with its own");
                s.play("stand-in (5) Spell", json!({}));
                assert!(hand_glows(&s, &own, P1), "its own (2) makes five");
                s.play(own.as_str(), json!({ "zone": 2 }));
                assert_eq!(s.prompt_modes(), field_names());
            }
        }

        #[test]
        fn r9663070_four_costs_craft_nothing() {
            for radiant in [false, true] {
                let mut s = ready("four-costs", radiant, &[0, 1, 2, 3]);
                s.play(ID, json!({ "zone": 1 }));
                assert!(s.state().pending.is_none(), "its own (2) was there already");
                assert!(s.hand(P1).is_empty());
            }
        }

        /// The Cost is what the play paid, and the opponent's plays are theirs.
        #[test]
        fn r9663070_a_discount_counts_the_cost_paid_and_each_player_has_their_own() {
            let mut s = quiet(scenario(json!({
                "p1": { "hand": [ID, { "def": "stand-in (3) Spell", "costMod": -2 }], "library": filler(4), "mana": 9 },
                "p2": { "hand": ["stand-in (4) Spell", FILLER], "library": filler(4), "mana": 9 },
            })));
            s.play("stand-in (3) Spell", json!({}));
            s.end_turn();
            s.play("stand-in (4) Spell", json!({}));
            assert_eq!(different_costs_played(s.state(), P1), [1]);
            assert_eq!(different_costs_played(s.state(), P2), [4]);
        }

        /// R767000: no other game's state moves.
        #[test]
        fn r9663070_with_no_reader_anywhere_nothing_is_logged() {
            let mut s = scenario(json!({
                "p1": { "hand": ["stand-in (3) Spell", FILLER], "library": filler(4), "mana": 9 },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            s.play("stand-in (3) Spell", json!({}));
            let log = s.state().players.p1.game_log.as_ref();
            assert!(log.is_none_or(|log| log.played_costs.is_none()));
        }

        #[test]
        fn r9663070_it_shows_the_count_in_hand() {
            let s = ready("preview", false, &[0, 1, 3]);
            let own = s.hand(P1)[0].id.clone();
            let shown = ("different Costs".to_string(), 3, Some("3/5".to_string()));
            assert_eq!(preview_seen(&s, P1, &own), [shown]);
        }
    }

    mod r9663071_the_craft {
        use super::*;

        #[test]
        fn r9663071_a_cost_then_two_effects_make_a_field_spell_in_hand_on_its_base_face() {
            for radiant in [false, true] {
                for (at, name) in field_names().into_iter().enumerate() {
                    let mut s = crafting("a-field-spell", radiant);
                    assert_eq!(s.prompt_modes(), ["The River", "Base Walls", "The Fountain"]);
                    s.answer(pick::mode(&name));
                    let first = s.prompt_modes();
                    assert_eq!(first.len(), DISCOVER_OPTIONS as usize);
                    s.answer(pick::mode(&first[0]));
                    let second = s.prompt_modes();
                    assert_eq!(second.len(), DISCOVER_OPTIONS as usize);
                    assert!(!second.contains(&first[0]), "not the same effect twice");
                    s.answer(pick::mode(&second[2]));
                    let hand = s.hand(P1);
                    assert_eq!(hand.len(), 1);
                    assert!(!hand[0].radiant, "R9663071: on its base face, whatever face made it");
                    let def = def_of(Some(s.state()), &hand[0].def_id);
                    assert_eq!((&def.name, def.type_), (&name, CardType::FieldSpell));
                    assert_eq!(effective_cost(s.state(), &hand[0], Default::default()), COSTS[at]);
                    assert!(def.base.keywords.contains(&Keyword::Durability { n: 2 }));
                    let recipe = def.craft.as_ref().and_then(|recipe| recipe.field).expect("a recipe");
                    assert_eq!(recipe.iter().map(|option| option.as_str()).collect::<Vec<_>>(), [&first[0], &second[2]]);
                    assert_eq!(def.base.text.matches("Activate: ").count(), ACTIVATES, "{}", def.base.text);
                }
            }
        }

        #[test]
        fn r9663071_with_a_full_hand_the_field_spell_burns() {
            let mut s = crafting("a-full-hand", false);
            let full: Vec<CardInstance> = s.pile(P1, "library").into_iter().take(1).collect();
            assert_eq!(full.len(), 1);
            s.answer(pick::mode("The River"));
            let first = s.prompt_modes();
            s.answer(pick::mode(&first[0]));
            let second = s.prompt_modes();
            for n in 0..HAND_CAP {
                let mut held = full[0].clone();
                held.id = format!("held-{n}");
                held.zone = Zone::Hand { player: P1 };
                s.state_mut().players.p1.hand.push(held);
            }
            s.answer(pick::mode(&second[0]));
            assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
            assert_eq!(s.pile(P1, "graveyard").len(), 1, "burned (§2.4)");
        }

        /// R5236000: two Activates, one Durability: each once a turn, and the second use wears it out.
        #[test]
        fn r9663071_each_activate_is_once_a_turn_and_both_spend_the_durability() {
            let (mut s, card) = crafted(3, Field::LavaStream, plain(), plain());
            let lava = Field::LavaStream.as_str();
            s.activate(card.as_str(), json!({ "ability": lava }));
            assert_eq!(s.state().players.p1.hero.armor, 4);
            s.expect_refused(|s| s.activate(card.as_str(), json!({ "ability": lava })));
            s.expect_in_zone(&card, "field");
            s.activate(card.as_str(), json!({ "ability": Field::BurstingGeyser.as_str() }));
            assert!(s.backrow(P1, 1).is_none(), "its two uses are spent");
        }

        #[test]
        fn r9663071_made_radiant_its_durability_doubles_and_its_effects_stay() {
            let def = compile_crafted_def(&field_recipe(5, [Field::SnappingPlants, Field::LavaStream]).unwrap());
            assert_eq!(def.radiant.keywords, [Keyword::Durability { n: 4 }]);
            assert_eq!(
                def.radiant.text.split_once('\n').map(|(_, rest)| rest),
                def.base.text.split_once('\n').map(|(_, rest)| rest)
            );
            assert!(def.params.iter().flatten().all(|param| param.base == param.radiant));
        }

        #[test]
        fn r9663071_bursting_geyser_hits_every_enemy() {
            at_each_cost(|tier, cost| {
                let p2 = json!({ "hand": [FILLER], "library": filler(4), "field": [OTHER, OTHER] });
                let s = used(cost, Field::BurstingGeyser, plain(), p2);
                let damage = [2, 4, 6][tier];
                for lane in [1, 2] {
                    assert_eq!(s.unit_at(P2, lane).damage, damage);
                }
                assert_eq!(s.state().players.p2.hero.health, HERO_HEALTH - damage);
                assert_eq!(s.state().players.p1.hero.health, HERO_HEALTH);
            });
        }

        #[test]
        fn r9663071_lava_stream_gains_armor() {
            at_each_cost(|tier, cost| {
                let s = used(cost, Field::LavaStream, plain(), plain());
                assert_eq!(s.state().players.p1.hero.armor, [2, 4, 6][tier]);
            });
        }

        #[test]
        fn r9663071_nesting_grounds_summons_one_two_or_a_board() {
            at_each_cost(|tier, cost| {
                let p1 = json!({ "hand": [FILLER], "library": filler(4), "field": [OTHER] });
                let s = used(cost, Field::NestingGrounds, p1, plain());
                let tokens = standing(&s, P1, RUSH_TOKEN).len();
                assert_eq!(tokens, [1, 2, UNIT_ZONES as usize - 1][tier]);
            });
        }

        #[test]
        fn r9663071_runic_inscriptions_discovers_a_spell_for_less() {
            at_each_cost(|tier, cost| {
                let mut s = used(cost, Field::RunicInscriptions, plain(), plain());
                let offered = s.prompt_modes();
                assert_eq!(offered.len(), DISCOVER_OPTIONS as usize);
                // R9722000: drawn on the face they are given.
                let shown = &s.state().pending.as_ref().expect("the Discover").options;
                assert!(shown.iter().all(|option| option.radiant == (tier == 2).then_some(true)));
                s.answer(pick::mode(&offered[0]));
                let added = s.hand(P1).pop().expect("the Spell");
                assert_eq!(def_of(Some(s.state()), &added.def_id).type_, CardType::Spell);
                assert_eq!(added.cost_mod, [-1, -3, -3][tier]);
                assert_eq!(added.radiant, tier == 2);
            });
        }

        #[test]
        fn r9663071_shining_moonlight_summons_a_crystal_item_of_its_rarity() {
            at_each_cost(|tier, cost| {
                let s = used(cost, Field::ShiningMoonlight, plain(), plain());
                let summoned: Vec<CardInstance> = (2..=5).filter_map(|lane| s.backrow(P1, lane)).collect();
                assert_eq!(summoned.len(), 1);
                let def = def_of(Some(s.state()), &summoned[0].def_id);
                assert!(def.tags.contains(&Tag::CrystalItem), "{}", def.id);
                assert_eq!(def.rarity, [Rarity::Common, Rarity::Rare, Rarity::Epic][tier]);
            });
        }

        /// For good, as "Give your Units +X Attack" is anywhere it names no turn.
        #[test]
        fn r9663071_snapping_plants_gives_your_units_attack_for_good() {
            at_each_cost(|tier, cost| {
                let field = json!({ "hand": [FILLER], "library": filler(4), "field": [OTHER, OTHER] });
                let mut s = used(cost, Field::SnappingPlants, field.clone(), field);
                s.end_turn();
                let attack = 7 + [2, 4, 6][tier];
                for lane in [1, 2] {
                    s.expect_stats(s.unit_at(P1, lane), json!({ "attack": attack, "health": 7 }));
                    s.expect_stats(s.unit_at(P2, lane), json!({ "attack": 7, "health": 7 }));
                }
            });
        }

        #[test]
        fn r9663071_edge_of_the_world_adds_or_discovers_a_terminus_card() {
            at_each_cost(|tier, cost| {
                let mut s = used(cost, Field::EdgeOfTheWorld, plain(), plain());
                if tier > 0 {
                    let offered = s.prompt_modes();
                    assert_eq!(offered.len(), DISCOVER_OPTIONS as usize);
                    s.answer(pick::mode(&offered[1]));
                }
                let added = s.hand(P1).pop().expect("the Terminus card");
                assert!(def_of(Some(s.state()), &added.def_id).tags.contains(&Tag::Terminus));
                assert_eq!(added.cost_override, (tier == 2).then_some(0));
            });
        }

        #[test]
        fn r9663071_treasure_trove_gains_jade_and_credits() {
            at_each_cost(|tier, cost| {
                let s = used(cost, Field::TreasureTrove, plain(), plain());
                assert_eq!(s.state().players.p1.jade, Some([2, 3, 4][tier]));
                assert_eq!(market_credits_of(s.state(), P1), [50, 100, 150][tier]);
            });
        }
    }

    mod r10005000_the_discovers_words {
        use super::*;

        fn shown(s: &Scenario) -> Vec<PendingOption> {
            match s.view(P1).pending {
                Some(PendingView::ForYou(prompt)) => prompt.options,
                other => panic!("p1's own prompt: {other:?}"),
            }
        }

        /// The other seat is told only that a prompt is open, so no option's words reach it.
        fn assert_hidden_from_p2(s: &Scenario) {
            let view = serde_json::to_value(s.view(P2).pending).expect("a view serializes");
            assert!(view.get("options").is_none(), "{view}");
        }

        /// The `Activate:` line the crafted card prints for `option` at `cost`.
        fn printed(cost: i32, option: &str) -> String {
            let option: Field = option.parse().expect("an effect");
            let other = if option == Field::LavaStream { Field::BurstingGeyser } else { Field::LavaStream };
            let def = compile_crafted_def(&field_recipe(cost, [option, other]).expect("a known Cost"));
            let filled = fill_params(&def, FaceKind::Base, None);
            let line = filled.lines().find_map(|line| line.strip_prefix("Activate: "));
            line.expect("its Activate").to_string()
        }

        #[test]
        fn r10005000_both_discovers_show_only_the_chosen_costs_words() {
            for radiant in [false, true] {
                for (cost, name) in COSTS.into_iter().zip(field_names()) {
                    let mut s = crafting("the-words", radiant);
                    assert!(shown(&s).iter().all(|option| option.text.is_none()), "the Cost choice");
                    s.answer(pick::mode(&name));
                    let mut told: Vec<String> = Vec::new();
                    for _ in 0..ACTIVATES {
                        let options = shown(&s);
                        assert_eq!(options.len(), DISCOVER_OPTIONS as usize);
                        for option in &options {
                            let text = option.text.as_deref();
                            assert_eq!(text, Some(printed(cost, &option.label).as_str()), "{name}");
                        }
                        assert_hidden_from_p2(&s);
                        let pick = s.prompt_modes()[0].clone();
                        told.extend(options[0].text.clone());
                        s.answer(pick::mode(&pick));
                    }
                    let def = def_of(Some(s.state()), &s.hand(P1)[0].def_id).clone();
                    let filled = fill_params(&def, FaceKind::Base, None);
                    let lines: Vec<&str> =
                        filled.lines().filter_map(|line| line.strip_prefix("Activate: ")).collect();
                    assert_eq!(lines, told, "the card made says what was offered");
                }
            }
        }
    }

    mod r9663072_the_secret_effects {
        use super::*;

        fn is_secret(name: &str) -> bool {
            name.parse::<Field>().is_ok_and(Field::is_secret)
        }

        #[test]
        fn r9663072_every_radiant_offer_holds_a_secret_effect_and_no_base_one_does() {
            for n in 0..20 {
                for radiant in [false, true] {
                    let mut s = crafting(&format!("secrets-{n}"), radiant);
                    s.answer(pick::mode("Base Walls"));
                    for _ in 0..ACTIVATES {
                        let offers = s.prompt_modes();
                        assert_eq!(offers.iter().any(|name| is_secret(name)), radiant, "{offers:?}");
                        let secret = offers.iter().find(|name| is_secret(name));
                        s.answer(pick::mode(secret.unwrap_or(&offers[0])));
                    }
                    assert_eq!(s.hand(P1).len(), 1);
                }
            }
        }
    }

    #[test]
    fn r9663073_radiant_crystals_copies_a_unit_as_a_1_1_as_it_is_or_radiant() {
        at_each_cost(|tier, cost| {
            let p1 = json!({ "hand": [FILLER], "library": filler(4), "field": [VANILLA] });
            let (mut s, card) = crafted(cost, Field::RadiantCrystals, p1, plain());
            let unit = s.unit_at(P1, 1).id;
            s.card_mut(unit.as_str()).buffs = AttackHealth { attack: 1, health: 1 };
            let target = pick::unit_at(&s, P1, 1);
            s.activate(
                card.as_str(),
                json!({ "ability": Field::RadiantCrystals.as_str(), "targets": target }),
            );
            let copy = s.unit_at(P1, 2);
            assert_eq!(copy.radiant, tier == 2);
            let (attack, health) = [(1, 1), (5, 5), (13, 13)][tier];
            s.expect_stats(&copy, json!({ "attack": attack, "health": health }));
            s.expect_stats(s.unit_at(P1, 1), json!({ "attack": 5, "health": 5 }));
        });
    }

    #[test]
    fn r9663074_unending_stampede_recruits_the_top_unit_or_the_most_expensive() {
        at_each_cost(|tier, cost| {
            let deck = ["stand-in (2) 2/2", "stand-in (5) 5/5", FILLER, "stand-in (4) 4/4", "stand-in (6) 6/6"];
            let p1 = json!({ "hand": [FILLER], "library": deck });
            let s = used(cost, Field::UnendingStampede, p1, plain());
            let attacks: Vec<i32> = (1..=5)
                .filter_map(|lane| s.unit(P1, lane))
                .map(|unit| s.stats(&unit).attack)
                .collect();
            let expected: &[i32] = [&[2][..], &[6], &[6, 5, 4]][tier];
            assert_eq!(attacks, expected);
        });
        let empty = used(5, Field::UnendingStampede, json!({ "hand": [FILLER], "library": [FILLER] }), plain());
        assert!(empty.unit(P1, 1).is_none(), "no Unit, nothing");
    }

    #[test]
    fn r9663075_mysterious_portal_steals_from_each_pile_to_the_same_pile() {
        const THEIRS: &str = "stand-in (4) 4/4";
        at_each_cost(|tier, cost| {
            let cards = tier + 1;
            let four = vec![THEIRS; 4];
            let p2 = json!({ "hand": four, "library": four, "graveyard": four });
            let p1 = json!({ "hand": [FILLER], "library": filler(2) });
            let s = used(cost, Field::MysteriousPortal, p1, p2);
            for zone in ["hand", "library", "graveyard"] {
                assert_eq!(s.pile(P2, zone).len(), 4 - cards, "{zone}");
                let mine = s.pile(P1, zone);
                let stolen: Vec<&CardInstance> = mine.iter().filter(|card| card.owner == P1).collect();
                assert_eq!(stolen.len(), mine.len(), "theirs no more");
                assert_eq!(names(&mine).iter().filter(|id| *id != FILLER).count(), cards, "{zone}");
            }
        });
        // Fewer cards than asked for: what there is, from each pile.
        let p2 = json!({ "hand": [], "library": [THEIRS], "graveyard": [] });
        let s = used(5, Field::MysteriousPortal, plain(), p2);
        assert_eq!(s.pile(P1, "library").len(), 5);
        assert_eq!(s.hand(P1).len(), 1);
    }

    /// R9663076: the play's record holds the Cost and both effects, each counted apart by Extended stats.
    #[test]
    fn r9663076_the_play_records_its_cost_and_both_effects() {
        use jackioh_engine::game_summary::SummaryReader;
        use jackioh_engine::wire::{CardChoices, FaceTally, variant_rows};

        crate::register_all();
        let mut s = ready("recorded", true, &[0, 1, 3, 4]);
        let mut reader = SummaryReader::new(s.state());
        let mut step = |s: &mut Scenario, verb: &dyn Fn(&mut Scenario)| {
            let before = s.state().clone();
            let from = s.events().len();
            verb(s);
            reader.step(&before, s.last_action(), &s.events()[from..], s.state());
        };
        step(&mut s, &|s| {
            s.play(ID, json!({ "zone": 1 }));
        });
        let mut picked = vec!["The Fountain".to_string()];
        step(&mut s, &|s| {
            s.answer(pick::mode("The Fountain"));
        });
        for _ in 0..ACTIVATES {
            let choice = s.prompt_modes()[1].clone();
            step(&mut s, &|s| {
                s.answer(pick::mode(&choice));
            });
            picked.push(choice);
        }
        let played = reader.seat(P1, Vec::new()).played_variants.unwrap_or_default();
        let variant = played.into_iter().flatten().next().expect("a play with choices");
        assert_eq!(variant.modes, picked);
        let mut choices = CardChoices::default();
        choices.variants.insert(variant.label(), FaceTally::default());
        let mut rows: Vec<String> = variant_rows(&choices).into_iter().map(|row| row.key).collect();
        rows.sort();
        picked.sort();
        assert_eq!(rows, picked, "a row each");
    }
}
