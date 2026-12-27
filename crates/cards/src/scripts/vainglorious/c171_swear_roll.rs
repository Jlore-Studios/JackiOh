//! SPEC §8.16 VG #171 Swear Roll (R5865100, R7779003; §2.4, §5.2, §6.3, R81, R135, R2521004, R9455000).
//! S #163 Swear Loyalities' shape over the Roll Locks (`query::ROLL_LOCKS`): five modes, one per Roll
//! Lock, all offered (R81). The Cry adds the sworn Roll Lock (a full hand burning it, §2.4), then exiles
//! each card in its caster's library, then hand (R135), that is another Roll Lock or one of another Roll
//! Lock's six Units. Its Losers are tokens of no Roll Lock; the field, graveyard and opponent are not read.

use jackioh_engine::prelude::*;

use crate::query::{ROLL_LOCKS, RollLock};

pub const ID: &str = "vainglorious-171";

const ZONES: [OffFieldZone; 2] = [OffFieldZone::Library, OffFieldZone::Hand];

/// R7779003: whether `identity` is `lock`'s Spell or one of its six.
fn of_lock(lock: &RollLock, identity: &str) -> bool {
    lock.id == identity || lock.units.contains(&identity)
}

fn swear_roll(radiant: bool) -> Script {
    Script {
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: ROLL_LOCKS.iter().map(|lock| lock.lane.to_string()).collect(),
        }],
        cry: Some(hook(move |ctx| {
            let chosen = chosen_options(ctx);
            let Some(sworn) = ROLL_LOCKS
                .iter()
                .find(|lock| chosen.first().is_some_and(|option| option == lock.lane))
            else {
                return vec![];
            };
            let mut effects = vec![add_to_hand(json_as(json!({ "defId": sworn.id, "radiant": radiant })))];
            for zone in ZONES {
                for card in zone_cards(&*ctx.state, ctx.controller, zone) {
                    let identity = identity_of(&card.def_id);
                    let another = ROLL_LOCKS
                        .iter()
                        .any(|lock| lock.id != sworn.id && of_lock(lock, identity));
                    if another {
                        let target = json!({ "of": "instance", "instanceId": card.id });
                        effects.push(exile(json_as(json!({ "target": target }))));
                    }
                }
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: swear_roll(false),
        radiant: swear_roll(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const LANES: [&str; 5] = ["Top", "Jungle", "Mid", "Support", "Bot"];
    const TOP: &str = "vainglorious-163"; // Roll Lock: Top
    const MID: &str = "vainglorious-165"; // Roll Lock: Mid
    const BOT: &str = "vainglorious-167"; // Roll Lock: Bot
    const BLACKFEATHER: &str = "vainglorious-125"; // Blackfeather: Top's
    const PETAL: &str = "vainglorious-154"; // Petal: Mid's
    const VOX: &str = "vainglorious-067"; // Vox: Bot's
    const TOP_LOSER: &str = "classicplus-019-1"; // Top Loser: a token of no Roll Lock

    fn board(radiant: bool, hand: Value, library: Value) -> Scenario {
        let mut held = vec![card_spec(ID, radiant)];
        held.extend(hand.as_array().cloned().unwrap_or_default());
        scenario(json!({ "p1": { "hand": held, "library": library }, "p2": idle() }))
    }

    fn swears_to_top(radiant: bool) {
        let mut s = board(
            radiant,
            json!([FILLER, PETAL, BLACKFEATHER, MID]),
            json!([VOX, TOP, FILLER, BOT, BLACKFEATHER, TOP_LOSER]),
        );

        s.play(ID, json!({ "modes": ["Top"] }));

        let hand = s.hand(P1);
        assert_eq!(def_ids(&hand), [FILLER, BLACKFEATHER, TOP]);
        assert_eq!(hand.last().map(|card| card.radiant), Some(radiant));
        assert_eq!(def_ids(&s.pile(P1, "library")), [TOP, FILLER, BLACKFEATHER, TOP_LOSER]);
        assert_eq!(def_ids(&s.pile(P1, "exile")), [VOX, BOT, PETAL, MID]);
    }

    fn reads_only_its_casters_hand_and_library(radiant: bool) {
        let others = json!([PETAL, VOX, MID]);
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": [PETAL], "graveyard": [VOX] },
            "p2": { "hand": others, "library": others, "graveyard": others },
        }));

        s.play(ID, json!({ "modes": ["Bot"] }));

        assert_eq!(def_ids(&s.hand(P1)), [FILLER, BOT]);
        assert_eq!(s.unit_at(P1, 1).def_id, PETAL);
        assert!(s.pile(P1, "exile").is_empty());
        for zone in ["hand", "library", "graveyard"] {
            assert_eq!(def_ids(&s.pile(P2, zone)), [PETAL, VOX, MID], "{zone}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r7779003_offers_the_five_roll_locks() {
            let s = board(false, json!([FILLER]), filler(3));
            let offered: Vec<Vec<String>> = s
                .plays_of(ID)
                .iter()
                .filter_map(|action| match action {
                    ActionBody::Play { modes, .. } => modes.clone(),
                    _ => None,
                })
                .collect();
            let words: Vec<Vec<String>> = LANES.iter().map(|lane| vec![lane.to_string()]).collect();
            assert_eq!(offered, words);
        }

        #[test]
        fn r7779003_sworn_to_top_the_other_roll_locks_and_their_units_are_exiled() {
            swears_to_top(false);
        }

        #[test]
        fn r7779003_only_its_casters_hand_and_library_are_read() {
            reads_only_its_casters_hand_and_library(false);
        }

        #[test]
        fn r7779003_a_full_hand_burns_the_roll_lock_and_the_library_is_still_exiled() {
            let mut s = board(false, filler(HAND_CAP as usize), json!([PETAL, BLACKFEATHER]));

            s.play(ID, json!({ "modes": ["Top"] }));

            assert!(!def_ids(&s.hand(P1)).contains(&TOP.to_string()));
            assert!(def_ids(&s.pile(P1, "graveyard")).contains(&TOP.to_string()));
            assert_eq!(def_ids(&s.pile(P1, "library")), [BLACKFEATHER]);
            assert_eq!(def_ids(&s.pile(P1, "exile")), [PETAL]);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7779003_sworn_to_top_a_radiant_roll_lock_is_added() {
            swears_to_top(true);
        }

        #[test]
        fn r7779003_only_its_casters_hand_and_library_are_read() {
            reads_only_its_casters_hand_and_library(true);
        }
    }

    #[test]
    fn r9455000_a_fused_rival_roll_lock_is_exiled() {
        const SUPPORT: &str = "vainglorious-166"; // Roll Lock: Support
        for fused in [false, true] {
            let mut s = board(false, json!([FILLER, SUPPORT, PETAL]), json!([VOX, BLACKFEATHER]));
            let rivals = [SUPPORT, PETAL, VOX].map(|rival| s.card(rival).id.clone());
            for rival in &rivals {
                if fused {
                    s.fuse_in(rival.as_str(), MENACE);
                }
            }
            s.play(ID, json!({ "modes": ["Top"] }));
            for rival in &rivals {
                s.expect_in_zone(rival.as_str(), "exile");
            }
            assert_eq!(def_ids(&s.hand(P1)), [FILLER, TOP], "fused: {fused}");
        }
    }
}
