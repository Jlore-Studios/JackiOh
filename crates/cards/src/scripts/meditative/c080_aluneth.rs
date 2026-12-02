//! M #80 Aluneth (SPEC §8.8 row 80, §10.4, §2.4, R23, R386, R1220, R21, R384, R204, R640).
//! Indestructible, Untributable (R1220) and Immutable (R23) are catalog keywords; Untributable is not in
//! R21's pool and a Nerf never removes it. The draws are three `drawPriced` draws, C+ #65.2's: each burns
//! past the cap and takes fatigue past the deck (§2.4), and each prices only the card it put in the hand,
//! `costMod` −`discount`; a card cast on draw, burned, or a fatigue draw gets nothing. The Radiant face
//! drops Untributable and adds an Activate (R384) that exiles it with no Death. No `quickdraw` static
//! flag, which `setup.rs` reads (R640), so setup deals it as any other card. Voice: R204.

use jackioh_engine::effects::{draw, draw_priced, exile};
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-080";

const DRAWS: i32 = 3;

fn draws_discounted(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let discount = -param(ctx, "discount");
    (0..DRAWS)
        .map(|_| draw_priced(json_as(json!({ "costMod": discount }))))
        .collect()
}

/// R767000: v0.3.7b and before printed "Draw 3." with no discount.
fn draws_v0_3_7b(_ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    vec![draw(json_as(json!({ "count": DRAWS })))]
}

fn aluneth(radiant: bool, quickdraw: bool, draws: fn(&mut EffectContext<'_>) -> Vec<Effect>) -> Script {
    let mut script = Script {
        static_flags: quickdraw.then(|| StaticFlags {
            quickdraw: Some(true),
            ..StaticFlags::default()
        }),
        end_of_turn: Some(hook(draws)),
        ..Script::default()
    };
    if radiant {
        script.activations = vec![ActivationDecl {
            id: "exile".to_string(),
            label: "Exile this".to_string(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: vec![],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(|_ctx| vec![exile(json_as(json!({ "target": { "of": "self" } })))]),
        }];
    }
    script
}

pub fn script() -> CardScripts {
    CardScripts {
        base: aluneth(false, false, draws_discounted),
        radiant: aluneth(true, false, draws_discounted),
    }
}

/// R767000: v0.3.7b and before drew 3 with no discount and were Quickdraw; `KEPT_SCRIPTS` folds those
/// replays under them.
pub fn script_v0_3_7b() -> CardScripts {
    CardScripts {
        base: aluneth(false, true, draws_v0_3_7b),
        radiant: aluneth(true, true, draws_v0_3_7b),
    }
}

/// R767000: v0.5.11 back to v0.3.7b's drew discounted and were Quickdraw (R640); `KEPT_SCRIPTS` folds
/// those replays under them.
pub fn script_v0_5_11() -> CardScripts {
    CardScripts {
        base: aluneth(false, true, draws_discounted),
        radiant: aluneth(true, true, draws_discounted),
    }
}

#[cfg(test)]
mod tests {
    use super::{DRAWS, ID, script, script_v0_3_7b, script_v0_5_11};
    use jackioh_engine::effects::{TuneDirection, applicable_changes, transform};
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const VANILLA: &str = "core-008";
    const MENACE: &str = "core-019"; // Midrange Menace
    const FILLER: &str = "core-016";
    const JAMMED: &str = "core-036"; // Magic Jammed: destroy target backrow card, Lock its zone
    const NETHER: &str = "core-088"; // Twisting Nether: destroy all permanents

    fn fielded(seed: &str, radiant: bool) -> Scenario {
        crate::scenario(json!({
            "seed": seed,
            "p1": { "backrow": [{ "def": ID, "radiant": radiant }], "hand": [FILLER], "library": [VANILLA, VANILLA, VANILLA, VANILLA] },
            "p2": { "hand": [FILLER], "library": [VANILLA, VANILLA, VANILLA, VANILLA] },
        }))
    }

    fn menace_costs(s: &Scenario) -> Vec<i32> {
        let mut costs: Vec<i32> = s
            .hand(P1)
            .iter()
            .filter(|card| card.def_id == MENACE)
            .map(|card| effective_cost(s.state(), card, Default::default()))
            .collect();
        costs.sort();
        costs
    }

    /// Three Menaces drawn at end of turn each cost (1) less; p1's next turn's own draw does not.
    fn discounted_draws(radiant: bool) {
        let mut s = crate::scenario(json!({
            "seed": "aluneth-discount",
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant }],
                "hand": [FILLER],
                "library": [MENACE, MENACE, MENACE, MENACE, MENACE],
            },
            "p2": { "hand": [FILLER], "library": [VANILLA, VANILLA, VANILLA, VANILLA] },
        }));
        s.end_turn();
        assert_eq!(menace_costs(&s), vec![2, 2, 2]);
        s.end_turn();
        assert_eq!(menace_costs(&s), vec![2, 2, 2, 3]);
    }

    mod m80_aluneth {
        use super::*;

        mod base {
            use super::*;

            fn in_opening_hand(seed: &str) -> bool {
                // Plain Core Units, then Aluneth: one copy of each (§2.6 L3).
                let others = [
                    "core-002", "core-005", "core-006", "core-008", "core-011", "core-012", "core-013", "core-015",
                    "core-016", "core-019", "core-020", "core-025", "core-026", "core-032", "core-036", "core-043",
                    "core-044", "core-053", "core-055", "core-001", "core-003", "core-004", "core-009", "core-010",
                ];
                let mut deck: Vec<String> = others.iter().map(|id| id.to_string()).collect();
                deck.push(ID.to_string());
                let created = create_game(&CreateGameOptions {
                    seed: seed.to_string(),
                    decks: (deck.clone(), deck),
                    ..CreateGameOptions::default()
                });
                let state = begin_game(&created).state;
                state.players.p1.hand.iter().any(|card| card.def_id == ID)
            }

            #[test]
            fn no_quickdraw_so_setup_deals_it_as_any_other_card() {
                crate::register_all();
                assert!(!crate::card_def(ID).tags.contains(&Tag::Quickdraw));
                let scripts = script();
                assert_ne!(scripts.base.flags().quickdraw, Some(true));
                assert_ne!(scripts.radiant.flags().quickdraw, Some(true));
                assert_eq!(script_v0_3_7b().base.flags().quickdraw, Some(true));
                let seed = seed_where("aluneth-no-quickdraw", |seed| !in_opening_hand(seed));
                assert!(!in_opening_hand(&seed));
            }

            #[test]
            fn draws_three_at_its_controllers_end_of_turn_only() {
                let mut s = fielded("aluneth-draws", false);
                assert_eq!(s.hand(P1).len(), 1);
                s.end_turn(); // p1's end of turn: three draws.
                assert_eq!(s.hand(P1).len(), 1 + DRAWS as usize);
                s.end_turn(); // p2's end of turn: none for p1, only its own turn's draw (§2.2).
                assert_eq!(s.hand(P1).len(), 1 + DRAWS as usize + 1);
            }

            #[test]
            fn each_card_it_draws_costs_1_less_and_no_other_draw_does() {
                discounted_draws(false);
            }

            #[test]
            fn r767000_the_script_kept_for_v0_5_11_is_quickdraw_and_discounts_its_draws() {
                let kept = script_v0_5_11();
                assert_eq!(kept.base.flags().quickdraw, Some(true));
                assert_eq!(kept.radiant.flags().quickdraw, Some(true));
                crate::under_kept(ID, kept, || discounted_draws(false));
            }

            #[test]
            fn burns_past_the_hand_cap_and_takes_fatigue_past_the_deck() {
                let mut s = crate::scenario(json!({
                    "seed": "aluneth-burn",
                    "p1": {
                        "backrow": [ID],
                        "hand": [FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER],
                        "library": [VANILLA],
                    },
                    "p2": { "hand": [FILLER], "library": [VANILLA, VANILLA] },
                }));
                let health = s.state().players.p1.hero.health;
                s.end_turn();
                // Ten in hand: the library card burns the three draws away, the two past the empty deck are fatigue.
                assert_eq!(s.hand(P1).len(), 10);
                assert!(s.state().players.p1.hero.health < health);
            }

            #[test]
            fn r4353001_a_spell_may_target_it_and_its_destroy_and_a_destroy_of_every_permanent_leave_it() {
                let mut s = crate::scenario(json!({
                    "seed": "aluneth-stays",
                    "active": "p2",
                    "p1": { "backrow": [ID], "hand": [FILLER], "library": [VANILLA, VANILLA] },
                    "p2": { "hand": [JAMMED, NETHER, FILLER], "library": [VANILLA, VANILLA], "mana": 10 },
                }));
                let aluneth = s.card(ID).id.clone();
                // Immutable bars no aim (R4353001): Magic Jammed may target it, Indestructible survives…
                s.play(
                    JAMMED,
                    json!({ "targets": [{ "pick": "instance", "instanceId": aluneth }] }),
                );
                s.expect_in_zone(ID, "field");
                s.play(NETHER, json!({}));
                s.expect_in_zone(ID, "field");
            }

            #[test]
            fn a_degrade_and_a_transform_leave_it_unchanged() {
                let s = fielded("aluneth-tune", false);
                let card = s.card(ID).clone();
                assert!(
                    applicable_changes(s.state(), &card, TuneDirection::Degrade).is_empty(),
                    "Immutable: no Degrade reaches it",
                );
                // A Transform is refused the same way: nothing about the card moves (R23).
                let mut state = s.state().clone();
                let mut events: Vec<GameEvent> = Vec::new();
                let mut rng = Rng::new(&state.seed, state.rng_cursor);
                {
                    let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
                    let mut ctx = make_context(
                        &mut sink,
                        None,
                        HookOptions {
                            controller: Some(P2),
                            ..HookOptions::default()
                        },
                    );
                    apply_effects(
                        &[transform(json_as(json!({
                            "instanceId": card.id,
                            "defId": VANILLA,
                        })))],
                        &mut ctx,
                    );
                }
                let card = find_instance(&state, &card.id).expect("still there");
                assert_eq!(card.def_id, ID);
            }

            #[test]
            fn r1220_a_sacrifice_of_it_does_nothing() {
                let s = fielded("aluneth-sacrifice", false);
                let mut state = s.state().clone();
                let mut events: Vec<GameEvent> = Vec::new();
                let mut rng = Rng::new(&state.seed, state.rng_cursor);
                {
                    let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
                    let card = find_instance(sink.state, &s.card(ID).id).cloned().expect("there");
                    sacrifice_now(&mut sink, &card);
                }
                assert!(find_instance(&state, &s.card(ID).id).is_some());
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn each_card_it_draws_costs_1_less_too() {
                discounted_draws(true);
            }

            #[test]
            fn radiant_activate_exiles_it() {
                let mut s = fielded("aluneth-exile", true);
                s.activate(ID, json!({ "ability": "exile" }));
                s.expect_in_zone(ID, "exile");
            }

            #[test]
            fn the_face_has_no_untributable() {
                let def = crate::card_def(ID);
                let kinds = |keywords: &[Keyword]| keywords.iter().map(Keyword::kind).collect::<Vec<_>>();
                assert!(kinds(&def.base.keywords).contains(&KeywordKind::Untributable));
                assert!(!kinds(&def.radiant.keywords).contains(&KeywordKind::Untributable));
                assert!(kinds(&def.radiant.keywords).contains(&KeywordKind::Indestructible));
                assert!(kinds(&def.radiant.keywords).contains(&KeywordKind::Immutable));
            }
        }
    }
}
