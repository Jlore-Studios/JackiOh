//! SPEC §8.14 FvH #114 Kethspiracy (R5235000, R5558000, R5559000, R1846000, R5239009, R5261002, R767000, R766, R1878003, §6.1).
//! "Simple" is the Simple complexity level: at most `SIMPLE_LEVEL_CODE_LINES` code lines, never the catalog's
//! `loc`; a fused or crafted card has no level. The 10-line `is_simple` rule (R5239009) stays for older folds
//! in `history::kethspiracy_before_simple_level` (R767000), not in this file, so its code lines stay as they were.
//! Reaches the caster's simple Human/Felinor permanent cards (tags now, `tags_of`; Spells are passed by) on the
//! field, in hand and in deck (R5261002): `grant_keyword` Starship Piece, which a hand or deck card keeps onto
//! the field (R1878003); a Unit Immune to Spells is passed by (§6.1). Radiant: `set_cost_mod` of −`discount`,
//! which rides the card (R766).

use jackioh_engine::effects::{cards_in_card_scope, set_cost_mod};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-114";

const PIECE_TYPES: [CardType; 4] =
    [CardType::Unit, CardType::FieldSpell, CardType::Trap, CardType::FieldTrap];

const TRIBES: [Tag; 2] = [Tag::Human, Tag::Felinor];

fn simple_tribesmen(ctx: &EffectContext<'_>) -> Vec<String> {
    let scope = CardScope {
        side: Some(ScopeSide::SelfSide),
        zones: vec![CardZone::Field, CardZone::Hand, CardZone::Library],
        types: Some(PIECE_TYPES.to_vec()),
        ..CardScope::default()
    };
    cards_in_card_scope(ctx, &scope, None)
        .into_iter()
        .filter(|scoped| scoped.matches)
        .map(|scoped| scoped.card)
        .filter(|card| tags_of(ctx.state, card).iter().any(|tag| TRIBES.contains(tag)))
        .filter(|card| {
            complexity_of(&card.def_id) == Some(Complexity::Simple)
                && !is_starship_piece(ctx.state, card)
        })
        .map(|card| card.id)
        .collect()
}

fn kethspiracy(discounted: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let discount = if discounted { param(&*ctx, "discount") } else { 0 };
            let mut effects = Vec::new();
            for id in simple_tribesmen(ctx) {
                let target = TargetSpec::Instance { instance_id: id };
                effects.push(grant_keyword(GrantKeywordArgs {
                    target: target.clone(),
                    keyword: Keyword::StarshipPiece,
                }));
                if discounted {
                    effects.push(set_cost_mod(SetCostModArgs {
                        target: Some(target),
                        amount: -discount,
                        ..SetCostModArgs::default()
                    }));
                }
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: kethspiracy(false),
        radiant: kethspiracy(true),
    }
}

// FvH #114 — SPEC §8.14 row 114 (R5261002, R5239009, R5559000).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const KEEPER: &str = "stand-in (0) 1/1"; // a play always open, so no turn ends by itself
    const VANILLA: &str = "core-008"; // Mr. Vanilla: a Human
    const POINTMASTER: &str = "core-020"; // Pointmaster: a Human
    const FANATIC: &str = "core-050"; // K-Pop Fanatic: a Human
    const PLAIN: &str = "stand-in (1) 2/2"; // no tribe

    /// R1846000's counts as read here: the tribesmen but K-Pop Fanatic are Simple, and so are plain cards.
    fn code_lines() {
        register_code_lines(vec![
            (VANILLA, 7),
            (POINTMASTER, SIMPLE_LEVEL_CODE_LINES),
            (FANATIC, SIMPLE_LEVEL_CODE_LINES + 1),
            (FELINORS, 5),
            (STOCKPILE, 5),
            (PLAIN, 3),
        ]);
    }

    /// A Human on the field (simple and not); a Felinor, a Human and plain cards in hand and deck.
    fn board(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, POINTMASTER, FELINORS, FANATIC, PLAIN, KEEPER],
                "field": [{ "def": VANILLA, "lane": 1 }, { "def": FANATIC, "lane": 2 }],
                "library": [VANILLA, PLAIN, STOCKPILE, POINTMASTER],
            },
            "p2": { "hand": [KEEPER], "field": [VANILLA], "library": crate::filler(4) },
        }));
        code_lines();
        s.play(ID, json!({}));
        s
    }

    fn is_piece(s: &Scenario, card: &CardInstance) -> bool {
        let live = s.card(card);
        live.granted_keywords.contains(&Keyword::StarshipPiece) || is_starship_piece(s.state(), live)
    }

    fn p1_cards(s: &Scenario, zone: &str, def_id: &str) -> Vec<CardInstance> {
        let cards: Vec<CardInstance> = if zone == "field" {
            (1..=UNIT_ZONES).filter_map(|lane| s.unit(P1, lane)).collect()
        } else {
            s.pile(P1, zone)
        };
        cards.into_iter().filter(|card| card.def_id == def_id).collect()
    }

    fn gives_starship_piece(radiant: bool) {
        let s = board(radiant);
        let reached = [
            ("field", VANILLA),
            ("hand", POINTMASTER),
            ("hand", FELINORS),
            ("library", VANILLA),
            ("library", POINTMASTER),
        ];
        for (zone, def_id) in reached {
            for card in nonempty(p1_cards(&s, zone, def_id), def_id) {
                assert!(is_piece(&s, &card), "{def_id} in the {zone} is a Starship Piece");
            }
        }
        let passed = [
            ("field", FANATIC),
            ("hand", FANATIC),
            ("hand", PLAIN),
            ("library", PLAIN),
            ("library", STOCKPILE),
        ];
        for (zone, def_id) in passed {
            for card in nonempty(p1_cards(&s, zone, def_id), def_id) {
                assert!(!is_piece(&s, &card), "{def_id} in the {zone} is passed by");
            }
        }
        let theirs = s.unit_at(P2, 1);
        assert!(!is_piece(&s, &theirs), "the opponent's Human is not the caster's");
    }

    /// A fused card has no level, so it is never simple: it gains no Starship Piece (nor, Radiant, a discount).
    fn a_fused_card_never_gains_it(radiant: bool) {
        let mut s = scenario(json!({
            "seed": "kethspiracy-fused",
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, KEEPER],
                "field": [
                    { "def": VANILLA, "lane": 1 },
                    { "def": VANILLA, "lane": 2 },
                    { "def": VANILLA, "lane": 3 },
                ],
                "library": crate::filler(4),
            },
            "p2": { "hand": [KEEPER], "library": crate::filler(4) },
        }));
        let into = s.unit(P1, 1).expect("a Vanilla to fuse onto");
        let ingredient = s.unit(P1, 2).expect("a Vanilla to fuse in");
        let mut rng = Rng::new(&s.state().seed.clone(), s.state().rng_cursor);
        let mut events: Vec<GameEvent> = Vec::new();
        let fused = {
            let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
            let args = json!({ "ingredients": [ingredient], "target": into });
            subsystems::fuse::fuse(&mut sink, json_as(args))
        }
        .expect("the two Vanillas fuse");
        code_lines();
        assert_eq!(complexity_of(&fused.def_id), None, "a fused card has no level");
        assert!(
            tags_of(s.state(), &fused).contains(&Tag::Human),
            "the fused card keeps the Human tag union: only the missing level keeps it out"
        );
        s.play(ID, json!({}));
        assert!(!is_piece(&s, &fused), "the fused Human gains no Starship Piece");
        assert_eq!(s.card(&fused).cost_mod, 0, "and no discount");
        let plain = s.unit(P1, 3).expect("the unfused Vanilla");
        assert!(is_piece(&s, &plain), "a plain Vanilla still does");
        let discount = if radiant {
            must(param_decl_of(s.state(), ID, "discount"), "the discount").radiant
        } else {
            0
        };
        assert_eq!(s.card(&plain).cost_mod, -discount);
    }

    /// A Human-tagged simple Spell is no permanent card, and a card already a Starship Piece is not reached:
    /// neither gains a piece (nor, Radiant, a discount).
    fn passes_by_a_spell_and_a_piece(radiant: bool) {
        let mut s = scenario(json!({
            "seed": "kethspiracy-passed",
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, STOCKPILE, POINTMASTER, KEEPER],
                "field": [{ "def": VANILLA, "lane": 1 }],
                "library": crate::filler(4),
            },
            "p2": { "hand": [KEEPER], "library": crate::filler(4) },
        }));
        let spell = must(p1_cards(&s, "hand", STOCKPILE).pop(), "Stockpile in hand");
        s.card_mut(&spell).granted_tags = Some(vec![Tag::Human]);
        let piece = s.unit_at(P1, 1);
        s.card_mut(&piece).granted_keywords.push(Keyword::StarshipPiece);
        code_lines();
        assert!(
            tags_of(s.state(), s.card(&spell)).contains(&Tag::Human),
            "a Human Spell"
        );
        assert_eq!(
            complexity_of(STOCKPILE),
            Some(Complexity::Simple),
            "and a simple one"
        );
        s.play(ID, json!({}));
        assert!(!is_piece(&s, &spell), "the Spell is passed by");
        assert_eq!(s.card(&spell).cost_mod, 0);
        let grants = s
            .card(&piece)
            .granted_keywords
            .iter()
            .filter(|keyword| **keyword == Keyword::StarshipPiece)
            .count();
        assert_eq!(grants, 1, "the piece is not given it again");
        assert_eq!(s.card(&piece).cost_mod, 0, "nor discounted");
        for card in nonempty(p1_cards(&s, "hand", POINTMASTER), "Pointmaster in hand") {
            assert!(is_piece(&s, &card), "a simple Human Unit beside them is reached");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5261002_every_simple_human_and_felinor_card_of_yours_gains_starship_piece() {
            gives_starship_piece(false);
        }

        #[test]
        fn r5261002_their_costs_stay_as_they_were() {
            let s = board(false);
            let pointmaster = must(p1_cards(&s, "hand", POINTMASTER).pop(), "Pointmaster in hand");
            let printed = query_cost(def_of(Some(s.state()), POINTMASTER));
            assert_eq!(effective_cost(s.state(), &pointmaster, Default::default()), printed);
        }

        #[test]
        fn r5559000_a_card_past_20_code_lines_is_not_simple() {
            let s = board(false);
            for card in nonempty(p1_cards(&s, "hand", FANATIC), "K-Pop Fanatic in hand") {
                assert_eq!(complexity_of(&card.def_id), Some(Complexity::Standard));
                assert!(!is_piece(&s, &card));
            }
        }

        #[test]
        fn r5559000_a_fused_card_never_gains_it() {
            a_fused_card_never_gains_it(false);
        }

        #[test]
        fn a_tagged_simple_spell_and_a_card_already_a_piece_are_passed_by() {
            passes_by_a_spell_and_a_piece(false);
        }

        #[test]
        fn r5559000_the_script_kept_for_v0_7_x_reads_the_10_line_simple_list() {
            crate::under_kept(ID, crate::history::kethspiracy_before_simple_level(), || {
                let mut s = scenario(json!({
                    "seed": "kethspiracy-kept",
                    "p1": {
                        "hand": [{ "def": ID }, POINTMASTER, FANATIC, KEEPER],
                        "field": [{ "def": VANILLA, "lane": 1 }],
                        "library": crate::filler(4),
                    },
                    "p2": { "hand": [KEEPER], "library": crate::filler(4) },
                }));
                register_code_lines(vec![
                    (VANILLA, 7),
                    (POINTMASTER, SIMPLE_CODE_LINES),
                    (FANATIC, SIMPLE_CODE_LINES + 1),
                ]);
                s.play(ID, json!({}));
                for card in nonempty(p1_cards(&s, "hand", POINTMASTER), "Pointmaster in hand") {
                    assert!(is_piece(&s, &card), "10 lines is still simple under the kept script");
                }
                for card in nonempty(p1_cards(&s, "hand", FANATIC), "K-Pop Fanatic in hand") {
                    assert!(!is_piece(&s, &card), "11 lines is not");
                }
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5261002_every_simple_human_and_felinor_card_of_yours_gains_starship_piece() {
            gives_starship_piece(true);
        }

        #[test]
        fn r5559000_a_fused_card_never_gains_it() {
            a_fused_card_never_gains_it(true);
        }

        #[test]
        fn a_tagged_simple_spell_and_a_card_already_a_piece_are_passed_by() {
            passes_by_a_spell_and_a_piece(true);
        }

        #[test]
        fn r766_a_field_card_s_discount_rides_it_back_to_the_hand() {
            let mut s = scenario(json!({
                "seed": "kethspiracy-rides",
                "p1": {
                    "hand": [{ "def": ID, "radiant": true }, KEEPER],
                    "field": [{ "def": POINTMASTER, "lane": 1 }],
                    "library": crate::filler(4),
                },
                "p2": { "hand": [KEEPER], "library": crate::filler(4) },
            }));
            code_lines();
            s.play(ID, json!({}));
            let discount = must(param_decl_of(s.state(), ID, "discount"), "the declared discount").radiant;
            let pointmaster = s.unit_at(P1, 1);
            assert_eq!(
                pointmaster.cost_mod, -discount,
                "the discount rides the field card"
            );
            let back = BounceArgs {
                target: TargetSpec::Instance {
                    instance_id: pointmaster.id.clone(),
                },
                cost_mod: None,
                cost_mod_up_to: None,
                radiant: None,
            };
            run_as(&mut s, jackioh_engine::effects::bounce(back), P1);
            s.expect_in_zone(&pointmaster, "hand");
            let printed = query_cost(def_of(Some(s.state()), POINTMASTER));
            let held = s.card(&pointmaster);
            assert_eq!(
                effective_cost(s.state(), held, Default::default()),
                (printed - discount).max(0),
                "it shows in hand"
            );
        }

        #[test]
        fn r5261002_they_cost_2_less_and_the_rest_cost_as_they_did() {
            let s = board(true);
            let discount = must(param_decl_of(s.state(), ID, "discount"), "the declared discount").radiant;
            for (def_id, discounted) in [(POINTMASTER, true), (FELINORS, true), (FANATIC, false)] {
                for card in nonempty(p1_cards(&s, "hand", def_id), def_id) {
                    let printed = query_cost(def_of(Some(s.state()), def_id));
                    let expected = if discounted { (printed - discount).max(0) } else { printed };
                    assert_eq!(effective_cost(s.state(), &card, Default::default()), expected, "{def_id}");
                }
            }
        }
    }
}
