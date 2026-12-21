//! IA #238 Critical Temperature (SPEC §8.13 row 238, R4577000, R4594013, R2476000, R8686001).
//! The count rides on the card's own memory as `{turn, seen}`, bumped once a turn (an extra
//! firing in the same turn, Meditative #9 Joint Filing, deals the same amount again); a card that
//! left and came back counts from its first start (R4594013).
//! R62: the damage grows per later start of its controller's turn, an extra turn counting once.

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-238";

const SEEN: &str = "seen";

/// R62: the starts its memory has counted before now, 0 for none.
fn seen_before(memory: Option<&Value>) -> i64 {
    memory.and_then(|done| done.get("seen")).and_then(Value::as_i64).unwrap_or(0).max(0)
}

/// The damage of the start that counts `seen` starts (1 for the first).
fn amount_at<C: ParamContext + ?Sized>(ctx: &C, seen: i64) -> i32 {
    param(ctx, "damage") + param(ctx, "growth") * (seen as i32 - 1)
}

/// R8686001, R2476000: on the field, what its next start deals, after "Deal {damage} damage": one start more
/// than its memory has counted (R78 forgets them off it). Each start was public.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let next = amount_at(&ctx, seen_before(ctx.self_.memory.get(SEEN)) + 1);
        vec![count_preview(&format!("Deal {} damage", param(&ctx, "damage")), next)]
    })
}

fn critical(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |ctx| {
            let turn = i64::from(ctx.state.turn);
            let seen = match recalled(&*ctx, SEEN) {
                Some(done) if done.get("turn").and_then(Value::as_i64) == Some(turn) => {
                    done.get("seen").and_then(Value::as_i64).unwrap_or(1).max(1)
                }
                done => seen_before(done.as_ref()) + 1,
            };
            let amount = amount_at(&*ctx, seen);
            let mut effects = vec![remember(json_as(json!({
                "key": SEEN,
                "value": { "turn": turn, "seen": seen },
            })))];
            if !radiant {
                effects.push(damage(json_as(json!({
                    "to": { "of": "selfHero" },
                    "amount": amount,
                }))));
            }
            effects.push(damage(json_as(json!({
                "to": { "of": "enemyHero" },
                "amount": amount,
            }))));
            effects
        })),
        preview: Some(preview()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: critical(false), radiant: critical(true) }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const FILING: &str = "meditative-009"; // Joint Filing: start/end effects trigger an extra time.
    const JAMMED: &str = "core-036"; // Magic Jammed: destroy the old copy.

    fn standing(seed: &str, p1_field: Value, p1_hand: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "active": "p1",
            "p1": { "field": p1_field, "hand": p1_hand, "library": crate::filler(6), "health": 30 },
            "p2": { "hand": [STOCKPILE], "library": crate::filler(6), "health": 30 },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn r4594013_minus_2_then_3_then_4() {
            let mut s = standing("critical-growth", json!([{ "def": ID }]), json!([STOCKPILE]));
            s.start_turn();
            assert_eq!(s.state().players[P1].hero.health, 30 - 2);
            assert_eq!(s.state().players[P2].hero.health, 30 - 2);
            s.end_turn();
            s.end_turn();
            assert_eq!(s.state().players[P1].hero.health, 30 - 2 - 3);
            s.end_turn();
            s.end_turn();
            assert_eq!(s.state().players[P1].hero.health, 30 - 2 - 3 - 4);
            assert_eq!(s.state().players[P2].hero.health, 30 - 2 - 3 - 4);
        }

        #[test]
        fn r4594013_joint_filing_does_not_grow_it() {
            let mut s = standing(
                "critical-filing",
                json!([{ "def": ID }, { "def": FILING }]),
                json!([STOCKPILE]),
            );
            s.start_turn();
            // Two firings at the first start's amount, no growth between them.
            assert_eq!(s.state().players[P1].hero.health, 30 - 2 - 2);
            assert_eq!(s.state().players[P2].hero.health, 30 - 2 - 2);
        }

        #[test]
        fn r4594013_a_replayed_copy_counts_from_its_first_start() {
            let mut s = standing(
                "critical-reset",
                json!([{ "def": ID }]),
                json!([{ "def": ID }, JAMMED, STOCKPILE]),
            );
            s.start_turn();
            s.end_turn();
            s.end_turn();
            assert_eq!(s.state().players[P1].hero.health, 30 - 2 - 3);
            // The old copy leaves; its replacement counts from its first start. Jammed locks
            // the old zone, so the new copy takes zone 2.
            let old = s.backrow(P1, 1).expect("the old copy").id.clone();
            s.play(JAMMED, json!({ "targets": pick::id(&old) }));
            s.play(ID, json!({ "zone": 2 }));
            s.end_turn();
            s.end_turn();
            assert_eq!(s.state().players[P1].hero.health, 30 - 2 - 3 - 2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4594013_only_the_enemy_hero_grows() {
            let mut s = standing("critical-radiant", json!([card_spec(ID, true)]), json!([STOCKPILE]));
            s.start_turn();
            assert_eq!(s.state().players[P1].hero.health, 30, "its own hero spared");
            assert_eq!(s.state().players[P2].hero.health, 30 - 2);
            s.end_turn();
            s.end_turn();
            assert_eq!(s.state().players[P2].hero.health, 30 - 2 - 3);
        }
    }

    /// R8686001 (R2476000): what the card remembers, shown in its text.
    mod r8686001_shows_what_it_remembers {
        use super::*;
        #[test]
        fn r8686001_it_shows_what_its_next_start_deals() {
            let mut s = standing("critical-preview", json!([{ "def": super::super::ID }]), json!([STOCKPILE]));
            let id = s.card(super::super::ID).id.clone();
            let shown = |amount: i32| vec![("Deal 2 damage".to_string(), amount, None)];
            assert_eq!(crate::preview_seen(&s, P1, &id), shown(2));
            s.start_turn();
            assert_eq!(s.state().players[P1].hero.health, 30 - 2);
            assert_eq!(crate::preview_seen(&s, P1, &id), shown(3));
            assert_eq!(crate::preview_seen(&s, P2, &id), shown(3));
        }
    }
}
