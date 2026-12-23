//! SPEC §8.16 VG #56 Healing Flask (R5865659, R81, R384, R450, R453, R510, R703, R4353002, R5236000,
//! R5682001).
//! Activate once a turn (R384), spending a Durability (R5236000): cast a new Book of Heal, Classic #3 (R453;
//! Radiant: its Radiant face), at the target declared with the Activate (R81), one the Book can take.
//! R767000: `history.rs` keeps the script that asked as the cast began.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-056";

const BOOK_OF_HEAL: &str = "classic-003";
const USES: i32 = 1;
const BOOK_TAKES: &str = "bookTakes";

fn face(radiant: bool) -> Script {
    let pour = ActivationDecl {
        id: "pour".to_string(),
        label: if radiant { "Cast a Radiant Book of Heal" } else { "Cast Book of Heal" }.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Help),
            required: Some(true),
            ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "hero"], "check": BOOK_TAKES }))
        }],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let aim = ctx.targets.first().map(option_key);
            let book = json!({ "def": BOOK_OF_HEAL, "radiant": radiant, "aimAt": aim, "aimOnly": true });
            vec![cast_new(json_as(book))]
        }),
    };
    Script {
        activations: vec![pour],
        target_checks: IndexMap::from([(BOOK_TAKES, target_check(crate::cast_spell_takes))]),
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
    use crate::testing::*;

    const BOOK_OF_HEAL: &str = "classic-003";
    const AEGIS: &str = "vainglorious-008"; // Aegis: its side is Immune to Spells
    const GHOST: &str = "classic-089"; // Paul Allen's Ghost: 2 discards to target
    const BODY: &str = "stand-in (1) 4/30";
    const EVASIVE: &str = "stand-in (1) 4/30 Evasive";
    const HURT: i32 = 29;
    const GHOST_DISCARDS: usize = 2;

    /// p1's Flask and a hurt Unit, p2 a Unit, `mine` and `theirs` set beside them.
    fn board(radiant: bool, mine: &[&str], theirs: &[&str]) -> Scenario {
        let up = |def: &&str| json!({ "def": def, "faceUp": true });
        let mut backrow = vec![json!({ "def": super::ID, "radiant": radiant, "faceUp": true })];
        backrow.extend(mine.iter().map(up));
        let theirs: Vec<Value> = theirs.iter().map(up).collect();
        let mut s = scenario(json!({
            "p1": {
                "hand": [FILLER],
                "backrow": backrow,
                "field": [{ "def": BODY, "damage": HURT }],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "backrow": theirs, "field": [BODY], "library": filler(6) },
        }));
        s.state_mut().players.p1.hero.health = 1;
        s
    }

    fn book_heal(radiant: bool) -> i32 {
        let def = card_def(BOOK_OF_HEAL);
        let param = def.params.as_ref().and_then(|params| params.iter().find(|param| param.key == "heal")).expect("heal");
        if radiant { param.radiant } else { param.base }
    }

    fn at(card: &CardInstance) -> Selection {
        Selection::Instance { instance_id: card.id.clone() }
    }

    fn hero(player: PlayerId) -> Selection {
        Selection::Hero { player }
    }

    /// The target of each `pour` listed now.
    fn listed(s: &Scenario) -> Vec<Selection> {
        listed_on(s, super::ID)
    }

    fn listed_on(s: &Scenario, card: &str) -> Vec<Selection> {
        s.activations_of(card)
            .into_iter()
            .map(|action| match action {
                ActionBody::Activate { ability: Some(ability), targets: Some(targets), .. }
                    if ability == "pour" && targets.len() == 1 =>
                {
                    targets[0].clone()
                }
                other => panic!("not a pour at one target: {other:?}"),
            })
            .collect()
    }

    fn pour_at(target: &Selection) -> Value {
        json!({ "ability": "pour", "targets": [target] })
    }

    fn pour(s: &mut Scenario, target: &Selection) {
        s.activate(super::ID, pour_at(target));
        assert!(s.state().pending.is_none(), "the cast asks no one");
    }

    fn books_cast(s: &Scenario) -> usize {
        collect_events!(s.events(), GameEvent::CardPlayed { def_id, .. } if def_id == BOOK_OF_HEAL => ()).len()
    }

    #[test]
    fn r5865659_r5236000_two_uses_spend_its_durability() {
        for radiant in [false, true] {
            let mut s = board(radiant, &[], &[]);
            pour(&mut s, &hero(P1));
            s.end_turn();
            s.end_turn();
            pour(&mut s, &hero(P1));
            s.expect_in_zone(super::ID, "graveyard");
        }
    }

    #[test]
    fn r5865659_r81_r703_the_pour_declares_book_of_heals_target_less_what_the_book_cannot_take() {
        let mut book = js(&crate::scripts::classic::c003_book_of_heal::script().base.targets);
        book[0]["required"] = json!(true);
        book[0]["filter"]["check"] = json!(super::BOOK_TAKES);
        let flask = super::script();
        for face in [&flask.base, &flask.radiant] {
            assert_eq!(js(&face.activations[0].targets), book);
        }
    }

    #[test]
    fn r5865659_r510_the_pour_lists_one_activate_per_unit_and_hero_on_either_side() {
        for radiant in [false, true] {
            let mut s = board(radiant, &[], &[]);
            assert_eq!(
                listed(&s),
                [at(&s.unit_at(P1, 1)), hero(P1), at(&s.unit_at(P2, 1)), hero(P2)],
                "radiant {radiant}"
            );
            s.expect_refused(|s| s.activate(super::ID, json!({ "ability": "pour" })));
        }
    }

    #[test]
    fn r5865659_a_side_immune_to_spells_is_not_offered() {
        for radiant in [false, true] {
            let mut s = board(radiant, &[AEGIS], &[]);
            let immune = [at(&s.unit_at(P1, 1)), hero(P1)];
            assert_eq!(listed(&s), [at(&s.unit_at(P2, 1)), hero(P2)], "radiant {radiant}");
            for target in &immune {
                s.expect_refused(|s| s.activate(super::ID, pour_at(target)));
            }
            // Neither the use nor a Durability went.
            pour(&mut s, &hero(P2));
            assert_eq!(books_cast(&s), 1);
            s.expect_in_zone(super::ID, "field");

            let s = board(radiant, &[], &[AEGIS]);
            assert_eq!(listed(&s), [at(&s.unit_at(P1, 1)), hero(P1)], "radiant {radiant}");
        }
    }

    #[test]
    fn r5865659_r703_with_no_legal_target_no_activate_is_listed() {
        for radiant in [false, true] {
            let mut s = board(radiant, &[AEGIS], &[AEGIS]);
            assert!(s.activations_of(super::ID).is_empty(), "radiant {radiant}");
            s.expect_refused(|s| s.activate(super::ID, json!({ "ability": "pour" })));
        }
    }

    /// A Field Spell's own targeting passes over an Evasive Unit; a Unit's doesn't, so there only the Flask's
    /// check does.
    #[test]
    fn r5865659_r4353002_an_evasive_unit_is_not_offered_even_by_a_unit_the_flask_is_fused_into() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [FILLER],
                    "backrow": [{ "def": super::ID, "radiant": radiant, "faceUp": true }],
                    "field": [{ "def": VANILLA, "radiant": radiant }],
                    "library": filler(6),
                },
                "p2": { "hand": [FILLER], "field": [EVASIVE, BODY], "library": filler(6) },
            }));
            let host = s.unit_at(P1, 1);
            let takes = [at(&host), hero(P1), at(&s.unit_at(P2, 2)), hero(P2)];
            assert_eq!(listed(&s), takes, "radiant {radiant}: the Field Spell");

            let fuse = jackioh_engine::effects::fuse_cards(json_as(json!({
                "instanceIds": [host.id],
                "defIds": [super::ID],
                "targetInstanceId": host.id,
            })));
            crate::run_as(&mut s, fuse, P1);
            assert_eq!(listed_on(&s, &host.id), takes, "radiant {radiant}: the Unit");
        }
    }

    /// The Activate pays the Ghost's discards, and the Book must still find it payable (R1180005).
    #[test]
    fn r5865659_r450_a_ghost_is_offered_only_when_the_book_can_still_take_it() {
        for radiant in [false, true] {
            for held in [GHOST_DISCARDS * 2 - 1, GHOST_DISCARDS * 2] {
                let mut s = scenario(json!({
                    "p1": {
                        "hand": filler(held),
                        "backrow": [{ "def": super::ID, "radiant": radiant, "faceUp": true }],
                        "field": [{ "def": GHOST, "damage": 1 }],
                        "library": filler(6),
                    },
                    "p2": { "hand": [FILLER], "library": filler(6) },
                }));
                let ghost = s.unit_at(P1, 1);
                let payable = held == GHOST_DISCARDS * 2;
                assert_eq!(listed(&s).contains(&at(&ghost)), payable, "radiant {radiant}, {held} held");
                if payable {
                    pour(&mut s, &at(&ghost));
                    assert_eq!(s.hand(P1).len(), held - GHOST_DISCARDS);
                    assert_eq!(s.card(ghost.id.as_str()).damage, 0, "radiant {radiant}: healed");
                }
            }
        }
    }

    /// R5682001: a target the Book cannot take once the costs are paid gets no cast, and no one is asked.
    #[test]
    fn r5865659_r5682001_a_target_lost_before_the_cast_casts_nothing() {
        for radiant in [false, true] {
            let mut s = board(radiant, &[AEGIS], &[]);
            let immune = at(&s.unit_at(P1, 1));
            let pour = Effect::new("pour", move |ctx| {
                ctx.targets = vec![immune.clone()];
                let run = super::face(radiant).activations[0].run.clone();
                for effect in run(ctx) {
                    (effect.apply)(ctx);
                }
            });
            let events = crate::run_as(&mut s, pour, P1);
            assert!(events.is_empty(), "radiant {radiant}: {events:?}");
            assert!(s.state().pending.is_none());
        }
    }

    #[test]
    fn r5865659_r767000_the_kept_script_still_asks_as_the_cast_begins() {
        for radiant in [false, true] {
            crate::under_kept(super::ID, crate::history::healing_flask_before_8684(), || {
                let mut s = board(radiant, &[], &[]);
                s.activate(super::ID, json!({ "ability": "pour" }));
                assert!(s.state().pending.is_some(), "radiant {radiant}: the Book asks");
                s.answer(json!("hero:p1"));
                s.expect_health(P1, 1 + book_heal(radiant));
            });
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5865659_r453_casts_a_book_of_heal_at_the_target_its_controller_picks() {
            let mut s = board(false, &[], &[]);
            pour(&mut s, &hero(P1));
            s.expect_health(P1, 1 + book_heal(false));
            assert_eq!(books_cast(&s), 1);
            s.expect_refused(|s| s.activate(super::super::ID, pour_at(&hero(P1))));

            let mut s = board(false, &[], &[]);
            let unit = s.unit_at(P1, 1);
            pour(&mut s, &at(&unit));
            assert_eq!(s.card(unit.id.as_str()).damage, HURT - book_heal(false));
            s.expect_health(P1, 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865659_casts_a_radiant_book_of_heal() {
            let mut s = board(true, &[], &[]);
            pour(&mut s, &hero(P1));
            s.expect_health(P1, 1 + book_heal(true));

            let mut s = board(true, &[], &[]);
            let unit = s.unit_at(P1, 1);
            pour(&mut s, &at(&unit));
            assert_eq!(s.card(unit.id.as_str()).damage, HURT - book_heal(true));
        }
    }
}
