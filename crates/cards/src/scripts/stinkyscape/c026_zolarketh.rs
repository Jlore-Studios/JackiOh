//! S #26 ZolarKeth (SPEC §8.10 row 26; §6.3, R1, R62, R64, R78, R81, R101, R366, R380, R384, R767000,
//! R1876000, R1876001, R1878000, R9994010, R2521003, R5700004, R275).
//! Tribute 2 (R101, R9994010; `script_before_9994` keeps Tribute 1), read off `staticFlags.tribute` (R366).
//! The Cry's two modes are declared at play (R81, R1): `university` summons an M #97.6 University (R64), Radiant on Radiant; `piece` has ZolarKeth remember
//! its new ability (`memory`), so its End of turn (R62) summons 2 random non-token Starship Piece Units
//! (`query::starship_pieces()`, R1878000, R380) while it stays on the field (R78 resets the memory).
//! Kept scripts replay: Tribute 2 (`script_before_9280`), #5700's one piece (`script_before_5700`), v0.6.5b
//! none/Tribute 1 (`script_v0_6_5b`, `script_v0_6_9n`); through v0.5.11r the memory gave an Activate once a
//! turn (R384); through v0.5.9f the Cry's University couldn't use its Activate (R1876000) and ZolarKeth's ran
//! its Universities as its own (`run_activation`, R1876001; `spendUse`, R2521003); through v0.5.11 a Radiant
//! University, runs spending no use.

use jackioh_engine::prelude::*;

use crate::live_counts::gained;

pub const ID: &str = "stinkyscape-026";

const UNIVERSITY: &str = "meditative-097-6";
const USES: i32 = 1;
const PIECE: &str = "piece";
const UNIVERSITIES: &str = "universities";
const CRY_UNIVERSITY: &str = "university";
const CRY_PIECE: &str = "piece";
const GAINED_KEY: &str = "gainedPieceActivate";
const TRIBUTE: i32 = 2;
const TRIBUTE_BEFORE_9994: i32 = 1;
const TRIBUTE_BEFORE_9280: i32 = 2;
const PIECES: i32 = 2;
const PIECES_BEFORE_5700: i32 = 1;

fn summoned_universities(ctx: &mut EffectContext<'_>) -> Vec<String> {
    let state: &GameState = &*ctx.state;
    summoned_so_far(ctx)
        .into_iter()
        .filter(|id| find_instance(state, id).is_some_and(|card| identity_of(&card.def_id) == UNIVERSITY))
        .collect()
}

/// R1876001: the Universities it has acting on the field: unit tops in lane order, then the backrow's (R1081000).
fn your_universities(ctx: &mut EffectContext<'_>) -> Vec<String> {
    let state: &GameState = &*ctx.state;
    let mut units: Vec<&CardInstance> = slots_of(ctx.controller, Row::Units)
        .into_iter()
        .filter_map(|slot| card_at(state, slot))
        .collect();
    units.extend(standing_units_of(state, ctx.controller));
    units
        .into_iter()
        .filter(|card| identity_of(&card.def_id) == UNIVERSITY)
        .map(|card| card.id.clone())
        .collect()
}

fn summon_piece(radiant: bool) -> Effect {
    let mut query = crate::query::starship_pieces();
    query.type_ = Some(OneOrMany::One(CardType::Unit));
    summon_random(SummonRandomArgs {
        query: Some(query),
        radiant: radiant.then_some(true),
        ..SummonRandomArgs::default()
    })
}

/// R1876001: each of your Universities runs its Activate; R2521003: with `spend`, only one not Activated
/// this turn, every use then spent.
fn activate_universities(spend: bool) -> Effect {
    for_each_card(ForEachCardArgs {
        cards: Arc::new(your_universities),
        each: Arc::new(move |instance_id: &str| {
            run_activation(ActivationOfArgs {
                instance_id: Some(instance_id.to_string()),
                spend_use: spend.then_some(true),
                ..ActivationOfArgs::default()
            })
        }),
    })
}

fn ability(radiant: bool, current: bool) -> ActivationDecl {
    ActivationDecl {
        id: "command".to_string(),
        label: if radiant {
            "Summon a random Radiant Starship Piece, then Activate your Universities".to_string()
        } else {
            "Summon a random Starship Piece, or Activate your Universities".to_string()
        },
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![],
        modes: if radiant {
            vec![]
        } else {
            vec![ModeDecl {
                kind: PromptKind::Mode,
                options: vec![PIECE.to_string(), UNIVERSITIES.to_string()],
            }]
        },
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            if radiant {
                return vec![summon_piece(true), activate_universities(current)];
            }
            match ctx.modes.first().map(String::as_str) {
                Some(PIECE) => vec![summon_piece(false)],
                Some(UNIVERSITIES) => vec![activate_universities(current)],
                _ => vec![],
            }
        }),
    }
}

fn zolarketh(radiant: bool, current: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            // R2521003: the University is summoned base from either face; through v0.5.11 Radiant.
            let university = if current {
                json!({ "defId": UNIVERSITY })
            } else {
                json!({ "defId": UNIVERSITY, "radiant": true })
            };
            vec![
                summon(json_as(university)),
                for_each_card(ForEachCardArgs {
                    cards: Arc::new(summoned_universities),
                    each: Arc::new(|instance_id: &str| {
                        refuse_own_activate(ActivationOfArgs {
                            instance_id: Some(instance_id.to_string()),
                            ..ActivationOfArgs::default()
                        })
                    }),
                }),
            ]
        })),
        activations: vec![ability(radiant, current)],
        ..Script::default()
    }
}

fn gained_end_of_turn(ctx: &mut EffectContext<'_>, radiant: bool, pieces: i32) -> Vec<Effect> {
    let chose_it = ctx
        .live_self()
        .is_some_and(|me| me.memory.get(GAINED_KEY).and_then(Value::as_bool) == Some(true));
    if chose_it { (0..param_or(&*ctx, "pieces", pieces)).map(|_| summon_piece(radiant)).collect() } else { vec![] }
}

fn gained_ability(radiant: bool) -> ActivationDecl {
    ActivationDecl {
        id: "piece".to_string(),
        label: if radiant {
            "Summon a random Radiant Starship Piece".to_string()
        } else {
            "Summon a random Starship Piece".to_string()
        },
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: Some(read_hook(|args| {
            args.self_.memory.get(GAINED_KEY).and_then(Value::as_bool) == Some(true)
        })),
        run: hook(move |_ctx| vec![summon_piece(radiant)]),
    }
}

fn chooses(radiant: bool, pieces: Option<i32>, tribute: Option<i32>) -> Script {
    Script {
        static_flags: tribute.map(|tribute| StaticFlags {
            tribute: Some(tribute),
            ..StaticFlags::default()
        }),
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: vec![CRY_UNIVERSITY.to_string(), CRY_PIECE.to_string()],
        }],
        cry: Some(hook(move |ctx| match ctx.modes.first().map(String::as_str) {
            Some(CRY_UNIVERSITY) => {
                vec![summon(json_as(json!({ "defId": UNIVERSITY, "radiant": radiant })))]
            }
            Some(CRY_PIECE) => vec![remember(RememberArgs {
                key: GAINED_KEY.to_string(),
                value: json!(true),
            })],
            _ => vec![],
        })),
        activations: if pieces.is_some() { vec![] } else { vec![gained_ability(radiant)] },
        end_of_turn: pieces.map(|pieces| hook(move |ctx| gained_end_of_turn(ctx, radiant, pieces))),
        preview: pieces.map(|_| gained("End of turn", GAINED_KEY)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: chooses(false, Some(PIECES), Some(TRIBUTE)),
        radiant: chooses(true, Some(PIECES), Some(TRIBUTE)),
    }
}

pub fn script_before_9994() -> CardScripts {
    CardScripts {
        base: chooses(false, Some(PIECES), Some(TRIBUTE_BEFORE_9994)),
        radiant: chooses(true, Some(PIECES), Some(TRIBUTE_BEFORE_9994)),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: chooses(false, Some(PIECES), Some(TRIBUTE_BEFORE_9280)),
        radiant: chooses(true, Some(PIECES), Some(TRIBUTE_BEFORE_9280)),
    }
}

pub fn script_before_5700() -> CardScripts {
    CardScripts {
        base: chooses(false, Some(PIECES_BEFORE_5700), Some(TRIBUTE_BEFORE_9280)),
        radiant: chooses(true, Some(PIECES_BEFORE_5700), Some(TRIBUTE_BEFORE_9280)),
    }
}

/// R767000: after v0.6.5b through v0.6.9n it was Tribute 1.
pub fn script_v0_6_9n() -> CardScripts {
    CardScripts {
        base: chooses(false, Some(PIECES_BEFORE_5700), Some(TRIBUTE_BEFORE_9994)),
        radiant: chooses(true, Some(PIECES_BEFORE_5700), Some(TRIBUTE_BEFORE_9994)),
    }
}

/// R767000: through v0.6.5b no Tribute.
pub fn script_v0_6_5b() -> CardScripts {
    CardScripts {
        base: chooses(false, Some(PIECES_BEFORE_5700), None),
        radiant: chooses(true, Some(PIECES_BEFORE_5700), None),
    }
}

/// R767000: through v0.5.11r `piece` gave an Activate.
pub fn script_v0_5_11o() -> CardScripts {
    CardScripts {
        base: chooses(false, None, None),
        radiant: chooses(true, None, None),
    }
}

/// R767000: through v0.5.9f, R2521003's University and Activate.
pub fn script_v0_5_9f() -> CardScripts {
    CardScripts {
        base: zolarketh(false, true),
        radiant: zolarketh(true, true),
    }
}

/// R767000: through v0.5.11, R1876001's runs.
pub fn script_v0_5_11() -> CardScripts {
    CardScripts {
        base: zolarketh(false, false),
        radiant: zolarketh(true, false),
    }
}

// A Buff is counted by the `upgraded` events naming each card. A University never Buffs itself, so one no
// other University beside it keeps its printed `times` (2) and one use (R386); the boards keep each count
// exact by that. Every scenario keeps a card in each hand and library spares, so R82 does not end the turn.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    use jackioh_engine::play_choices::tribute_cost_of;

    use super::{
        CRY_PIECE, CRY_UNIVERSITY, ID, PIECE, TRIBUTE, UNIVERSITIES, UNIVERSITY, script_before_5700, script_before_9994,
        script_v0_5_11, script_v0_5_11o, script_v0_5_9f, script_v0_6_5b, script_v0_6_9n,
    };

    const VANILLA: &str = "core-008";
    const BASE_TIMES: usize = 2;
    const RADIANT_TIMES: usize = 4;

    fn board(radiant: bool, field: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "field": field,
                "library": filler(6),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "field": [VANILLA], "library": filler(6) },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        s.state_mut().players.p2.auto_end_turn = Some(false);
        s
    }

    fn university(s: &Scenario) -> CardInstance {
        (1..=5)
            .filter_map(|lane| s.unit(P1, lane))
            .find(|unit| unit.def_id == UNIVERSITY)
            .expect("a University")
    }

    fn buffs(s: &Scenario, card: &CardInstance) -> usize {
        s.last_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Upgraded { instance_id, .. } if *instance_id == card.id))
            .count()
    }

    fn pieces(s: &Scenario) -> Vec<CardInstance> {
        (1..=5)
            .filter_map(|lane| s.unit(P1, lane))
            .filter(|unit| is_starship_piece(s.state(), unit))
            .collect()
    }

    const TRIBUTE_LANES: [i32; 2] = [3, 4];

    fn paying(radiant: bool, field: Value) -> Scenario {
        let mut field = field.as_array().cloned().unwrap_or_default();
        for lane in TRIBUTE_LANES {
            field.push(json!({ "def": VANILLA, "lane": lane }));
        }
        board(radiant, json!(field))
    }

    /// Pays the Tribute the script in force asks: 2, or a kept script's 1.
    fn cry(s: &mut Scenario, mode: &str) {
        let paid = tribute_cost_of(s.state(), s.card(ID)) as usize;
        let tributes: Vec<String> = TRIBUTE_LANES[..paid].iter().map(|lane| s.unit_at(P1, *lane).id).collect();
        s.play(ID, json!({ "zone": 1, "modes": [mode], "tributes": tributes }));
        for tribute in &tributes {
            s.expect_in_zone(tribute.as_str(), "graveyard");
        }
    }

    #[test]
    fn r9994010_r101_it_needs_tribute_2_on_both_faces() {
        for radiant in [false, true] {
            let mut s = paying(radiant, json!([]));
            assert_eq!((tribute_cost_of(s.state(), s.card(ID)), TRIBUTE), (2, 2));
            let first = s.unit_at(P1, TRIBUTE_LANES[0]).id;
            s.expect_refused(|s| s.play(ID, json!({ "zone": 1, "modes": [CRY_UNIVERSITY] })));
            s.expect_refused(|s| s.play(ID, json!({ "zone": 1, "modes": [CRY_UNIVERSITY], "tributes": [first] })));
            cry(&mut s, CRY_UNIVERSITY);
            s.expect_in_zone(ID, "field");
        }
    }

    #[test]
    fn r9994010_r767000_the_script_kept_before_9994_takes_tribute_1() {
        crate::under_kept(ID, script_before_9994(), || {
            let mut s = paying(false, json!([]));
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), 1);
            cry(&mut s, CRY_UNIVERSITY);
            s.expect_in_zone(ID, "field");
            assert!(s.unit(P1, TRIBUTE_LANES[1]).is_some(), "the second Unit stays");
        });
    }

    /// R767000: after v0.6.5b through v0.6.9n one Unit paid.
    #[test]
    fn r767000_the_script_kept_for_v0_6_9n_takes_tribute_1() {
        crate::under_kept(ID, script_v0_6_9n(), || {
            let mut s = paying(false, json!([]));
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), 1);
            let first = s.unit_at(P1, TRIBUTE_LANES[0]).id;
            s.play(ID, json!({ "zone": 1, "modes": [CRY_UNIVERSITY], "tributes": [first.as_str()] }));
            s.expect_in_zone(first.as_str(), "graveyard");
            s.expect_in_zone(ID, "field");
            assert!(s.unit(P1, TRIBUTE_LANES[1]).is_some(), "the second Unit stays");
        });
    }

    #[test]
    fn r767000_the_script_kept_for_v0_6_5b_takes_no_tribute() {
        crate::under_kept_as(ID, script_v0_6_5b(), crate::undeclared(&["pieces"]), || {
            let mut s = board(false, json!([]));
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), 0);
            s.play(ID, json!({ "zone": 1, "modes": [CRY_PIECE] }));
            s.end_turn();
            assert_eq!(pieces(&s).len(), 1);
        });
    }

    #[test]
    fn its_cry_summons_a_university_its_own_activate_its_own() {
        let mut s = paying(false, json!([{ "def": VANILLA, "lane": 5 }]));
        cry(&mut s, CRY_UNIVERSITY);
        let uni = university(&s);
        assert!(!uni.radiant, "a base University");
        s.activate(&uni, json!({}));
        assert_eq!(buffs(&s, &s.unit_at(P1, 5)), BASE_TIMES);
        s.expect_refused(|s| s.activate(ID, json!({})));
    }

    #[test]
    fn r62_r5700004_its_cry_may_give_it_an_end_of_turn_that_summons_2_random_starship_pieces_at_its_controllers_end_of_turn() {
        // The two Tributed Units alone, so the row has room for four pieces.
        let mut s = paying(false, json!([]));
        cry(&mut s, CRY_PIECE);
        assert!((1..=5).filter_map(|lane| s.unit(P1, lane)).all(|unit| unit.def_id != UNIVERSITY));
        assert!(pieces(&s).is_empty(), "nothing as it is played");
        s.expect_refused(|s| s.activate(ID, json!({})));
        s.end_turn();
        let first = pieces(&s);
        assert_eq!(first.len(), 2, "two at the end of its controller's turn");
        assert!(first.iter().all(|piece| !piece.radiant));
        s.end_turn();
        assert_eq!(pieces(&s).len(), 2, "none at the opponent's end of turn");
        s.end_turn();
        assert_eq!(pieces(&s).len(), 4, "two more at its controller's next");
    }

    #[test]
    fn r5700004_r767000_the_script_kept_before_issue_5700_summons_one() {
        crate::under_kept_as(ID, script_before_5700(), crate::undeclared(&["pieces"]), || {
            for radiant in [false, true] {
                let mut s = paying(radiant, json!([]));
                cry(&mut s, CRY_PIECE);
                s.end_turn();
                let pieces = pieces(&s);
                assert_eq!(pieces.len(), 1);
                assert_eq!(pieces[0].radiant, radiant);
            }
        });
    }

    #[test]
    fn r62_without_the_cry_it_summons_no_piece_and_has_no_activate() {
        let mut s = board(false, json!([{ "def": ID, "lane": 1 }]));
        let zolar = s.unit_at(P1, 1);
        s.expect_refused(|s| s.activate(&zolar, json!({})));
        s.end_turn();
        assert!(pieces(&s).is_empty());
    }

    #[test]
    fn r62_the_university_mode_gives_no_end_of_turn() {
        let mut s = paying(false, json!([]));
        cry(&mut s, CRY_UNIVERSITY);
        s.end_turn();
        assert!(pieces(&s).is_empty());
    }

    #[test]
    fn r275_r5700004_radiant_4_10_a_radiant_university_or_2_radiant_pieces_at_the_end_of_turn() {
        let mut s = paying(true, json!([]));
        cry(&mut s, CRY_UNIVERSITY);
        s.expect_stats(ID, json!({ "attack": 4, "health": 10 }));
        assert!(university(&s).radiant, "a Radiant University");

        let mut s = paying(true, json!([]));
        cry(&mut s, CRY_PIECE);
        s.end_turn();
        let pieces = pieces(&s);
        assert_eq!(pieces.len(), 2);
        assert!(pieces.iter().all(|piece| piece.radiant));
    }

    /// R767000: through v0.5.11r an Activate, not an End of turn.
    #[test]
    fn r384_r767000_the_kept_script_gives_an_activate_that_summons_a_random_starship_piece_once_a_turn() {
        crate::under_kept(ID, script_v0_5_11o(), || {
            for radiant in [false, true] {
                let mut s = board(radiant, json!([]));
                s.play(ID, json!({ "zone": 1, "modes": [CRY_PIECE] }));
                s.activate(ID, json!({}));
                let pieces = pieces(&s);
                assert_eq!(pieces.len(), 1);
                assert_eq!(pieces[0].radiant, radiant);
                s.expect_refused(|s| s.activate(ID, json!({})));
            }
        });
    }

    #[test]
    fn r62_r767000_the_kept_script_summons_no_piece_at_the_end_of_turn() {
        crate::under_kept(ID, script_v0_5_11o(), || {
            let mut s = board(false, json!([]));
            s.play(ID, json!({ "zone": 1, "modes": [CRY_PIECE] }));
            s.end_turn();
            assert!(pieces(&s).is_empty());
        });
    }

    #[test]
    fn r2521003_r1876000_its_cry_summons_a_base_university_that_cannot_use_its_own_activate() {
        crate::under_kept(ID, script_v0_5_9f(), || {
            let mut s = board(false, json!([]));
            s.play(ID, json!({ "zone": 1 }));
            let uni = university(&s);
            assert!(!uni.radiant, "a base University");
            s.expect_stats(&uni, json!({ "attack": 0, "health": 12 }));
            s.expect_refused_with(|s| s.activate(&uni, json!({})), "its own Activate");
            s.expect_stats(ID, json!({ "attack": 2, "health": 5 }));
        });
    }

    #[test]
    fn r1876001_activate_your_universities_runs_their_buffs_as_this_cards_effect() {
        crate::under_kept(ID, script_v0_5_9f(), || {
            let mut s = board(false, json!([{ "def": VANILLA, "lane": 5 }]));
            s.play(ID, json!({ "zone": 1 }));
            let uni = university(&s);
            s.activate(ID, json!({ "modes": [UNIVERSITIES] }));
            let vanilla = s.unit_at(P1, 5);
            let zolar = s.unit_at(P1, 1);
            assert_eq!(buffs(&s, &vanilla), BASE_TIMES);
            assert_eq!(buffs(&s, &zolar), BASE_TIMES);
            assert_eq!(buffs(&s, &uni), 0, "never itself");
            assert_eq!(buffs(&s, &s.unit_at(P2, 1)), 0, "never an enemy's");
        });
    }

    #[test]
    fn r384_its_activate_is_once_a_turn() {
        crate::under_kept(ID, script_v0_5_9f(), || {
            let mut s = board(false, json!([]));
            s.play(ID, json!({ "zone": 1 }));
            s.activate(ID, json!({ "modes": [PIECE] }));
            s.expect_refused(|s| s.activate(ID, json!({ "modes": [PIECE] })));
        });
    }

    #[test]
    fn r2521003_a_university_it_ran_has_spent_its_own_use_this_turn() {
        crate::under_kept(ID, script_v0_5_9f(), || {
            // ZolarKeth already on the field (no Cry), its one University free.
            let field = json!([
                { "def": ID, "lane": 1 },
                { "def": UNIVERSITY, "lane": 4 },
                { "def": VANILLA, "lane": 5 },
            ]);
            let mut s = board(false, field);
            let zolar = s.unit_at(P1, 1);
            let free = s.unit_at(P1, 4);
            let vanilla = s.unit_at(P1, 5);
            s.activate(&zolar, json!({ "modes": [UNIVERSITIES] }));
            assert_eq!(buffs(&s, &vanilla), BASE_TIMES);
            s.expect_refused_with(|s| s.activate(&free, json!({})), "already been used this turn");
        });
    }

    #[test]
    fn r2521003_a_university_that_activated_itself_is_skipped() {
        crate::under_kept(ID, script_v0_5_9f(), || {
            // The free University (lane 2) runs before the Cry's (lane 3): none of the Cry's Buffs reach it first.
            let mut s = board(false, json!([{ "def": UNIVERSITY, "lane": 2 }, { "def": VANILLA, "lane": 5 }]));
            let free = s.unit_at(P1, 2);
            let vanilla = s.unit_at(P1, 5);
            s.activate(&free, json!({}));
            assert_eq!(buffs(&s, &vanilla), BASE_TIMES);
            s.play(ID, json!({ "zone": 1 }));
            let cry = s.unit_at(P1, 3);
            assert_eq!(cry.def_id, UNIVERSITY, "the Cry's University");
            s.activate(ID, json!({ "modes": [UNIVERSITIES] }));
            // Only the Cry's University ran: none of the spent one's Buffs.
            assert_eq!(buffs(&s, &vanilla), BASE_TIMES);
            assert_eq!(buffs(&s, &free), BASE_TIMES);
            assert_eq!(buffs(&s, &cry), 0, "the spent University ran nothing");
        });
    }

    #[test]
    fn r2521003_two_zolarketh_the_same_turn_buff_once_per_university() {
        crate::under_kept(ID, script_v0_5_9f(), || {
            let mut s = board(false, json!([{ "def": ID, "lane": 3 }, { "def": VANILLA, "lane": 5 }]));
            s.play(ID, json!({ "zone": 1 }));
            let first = s.unit_at(P1, 1);
            let second = s.unit_at(P1, 3);
            let vanilla = s.unit_at(P1, 5);
            assert_eq!(university(&s).id, s.unit_at(P1, 2).id, "the Cry's University");
            s.activate(&first, json!({ "modes": [UNIVERSITIES] }));
            assert_eq!(buffs(&s, &vanilla), BASE_TIMES);
            s.activate(&second, json!({ "modes": [UNIVERSITIES] }));
            assert_eq!(buffs(&s, &vanilla), 0, "the University spent its one use on the first");
            assert_eq!(buffs(&s, &first), 0);
        });
    }

    #[test]
    fn r2521003_next_turn_it_runs_its_universities_again() {
        crate::under_kept(ID, script_v0_5_9f(), || {
            let mut s = board(false, json!([{ "def": VANILLA, "lane": 5 }]));
            s.play(ID, json!({ "zone": 1 }));
            let vanilla = s.unit_at(P1, 5);
            s.activate(ID, json!({ "modes": [UNIVERSITIES] }));
            assert_eq!(buffs(&s, &vanilla), BASE_TIMES);
            s.end_turn();
            s.end_turn();
            assert_eq!(s.state().active, P1);
            s.activate(ID, json!({ "modes": [UNIVERSITIES] }));
            assert_eq!(buffs(&s, &vanilla), BASE_TIMES);
        });
    }

    #[test]
    fn r1878000_the_other_mode_summons_a_random_starship_piece() {
        crate::under_kept(ID, script_v0_5_9f(), || {
            let mut s = board(false, json!([]));
            s.play(ID, json!({ "zone": 1 }));
            s.activate(ID, json!({ "modes": [PIECE] }));
            let pieces = pieces(&s);
            assert_eq!(pieces.len(), 1);
            assert!(!pieces[0].radiant);
            assert!(s.last_events().iter().all(|event| !matches!(event, GameEvent::Upgraded { .. })));
        });
    }

    #[test]
    fn r275_r2521003_radiant_4_10_a_base_university_then_a_radiant_piece_and_your_universities() {
        crate::under_kept(ID, script_v0_5_9f(), || {
            let mut s = board(true, json!([]));
            s.play(ID, json!({ "zone": 1 }));
            s.expect_stats(ID, json!({ "attack": 4, "health": 10 }));
            let uni = university(&s);
            assert!(!uni.radiant, "a base University from the Radiant face too");
            s.expect_refused_with(|s| s.activate(&uni, json!({})), "its own Activate");
            s.activate(ID, json!({}));
            let pieces = pieces(&s);
            assert_eq!(pieces.len(), 1);
            assert!(pieces[0].radiant);
            assert_eq!(buffs(&s, &pieces[0]), BASE_TIMES);
        });
    }

    /// R767000: v0.5.11 and before: a Radiant University, runs that spend no use.
    #[test]
    fn r767000_a_game_on_v0_5_11_summons_a_radiant_university_and_spends_no_use() {
        crate::under_kept(ID, script_v0_5_11(), || {
            let mut s = board(false, json!([{ "def": VANILLA, "lane": 5 }]));
            s.play(ID, json!({ "zone": 1 }));
            assert!(university(&s).radiant);
            s.activate(ID, json!({ "modes": [UNIVERSITIES] }));
            assert_eq!(buffs(&s, &s.unit_at(P1, 5)), RADIANT_TIMES);

            let field = json!([
                { "def": ID, "lane": 1 },
                { "def": UNIVERSITY, "lane": 4 },
                { "def": VANILLA, "lane": 5 },
            ]);
            let mut s = board(false, field);
            let zolar = s.unit_at(P1, 1);
            let free = s.unit_at(P1, 4);
            s.activate(&zolar, json!({ "modes": [UNIVERSITIES] }));
            s.activate(&free, json!({}));
            assert_eq!(buffs(&s, &s.unit_at(P1, 5)), BASE_TIMES);
        });
    }
}
