//! SPEC §8.16 VG #72 Ringo (R5865100, R3550001, R5865218, R5236000, R5865852). It attacks 6 (Radiant 8) times
//! a turn, and a Unit its crit damages is Frozen. Embiggened (R65): its Cry gives Durability 1 and an Activate
//! that Burns 5 (Radiant 10) an enemy with that much Health or less, spending it: once a stay, as R78's reset
//! takes the Durability. `script_before_8819` keeps it for good (R767000).

use jackioh_engine::effects::{AfflictArgs, GainKeywordForGoodArgs, burn, gain_keyword_for_good};
use jackioh_engine::layers::unit_view;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-072";

const ATTACKS: i32 = 6;
const RADIANT_ATTACKS: i32 = 8;
/// The Radiant attacks through #8853.
const RADIANT_ATTACKS_BEFORE_8853: i32 = 12;
const DURABILITY: i32 = 1;
/// The target check: an enemy at or below the Burn.
const LOW: &str = "low";

fn low_enough(args: TargetCheckArgs<'_>) -> bool {
    let burn = jackioh_engine::params::param_value(
        args.state,
        Some(args.self_),
        "burn",
        jackioh_engine::params::ParamValueOptions::default(),
    );
    let health = match (args.candidate, args.selection) {
        (Some(card), _) => unit_view(args.state, card).health,
        (None, Selection::Hero { player }) => hero_of(args.state, *player).health,
        _ => return false,
    };
    health <= burn
}

/// The Embiggened Cry's Durability, lost with R78's reset.
fn durability() -> Effect {
    grant_keyword(GrantKeywordArgs {
        target: TargetSpec::SelfCard,
        keyword: Keyword::Durability { n: DURABILITY },
    })
}

fn ringo(attacks: i32, durability: fn() -> Effect) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            attacks_per_turn: Some(attacks),
            crits_freeze: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            if !ctx.embiggened {
                return vec![];
            }
            vec![durability()]
        })),
        activations: vec![ActivationDecl {
            id: "burn".to_string(),
            label: "Activate: Burn an enemy with that much Health or less".to_string(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: vec![TargetDecl::target(
                1,
                1,
                json!({ "side": "enemy", "of": ["unit", "hero"], "check": LOW }),
            )],
            modes: vec![],
            can_activate: None,
            has: Some(read_hook(|args| args.self_.embiggened == Some(true))),
            run: hook(|ctx| {
                vec![burn(AfflictArgs {
                    to: TargetSpec::Chosen { index: None },
                    amount: param(&*ctx, "burn"),
                })]
            }),
        }],
        target_checks: IndexMap::from([(LOW, target_check(low_enough))]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: ringo(ATTACKS, durability),
        radiant: ringo(RADIANT_ATTACKS, durability),
    }
}

/// R767000: the Radiant attacks before the Radiant pass (#8853).
pub fn script_before_8853() -> CardScripts {
    CardScripts {
        base: ringo(ATTACKS, durability),
        radiant: ringo(RADIANT_ATTACKS_BEFORE_8853, durability),
    }
}

/// R767000: through #8819 its Durability was gained for good, so it stayed through a Bounce.
pub fn script_before_8819() -> CardScripts {
    let for_good: fn() -> Effect = || {
        gain_keyword_for_good(GainKeywordForGoodArgs {
            keyword: Keyword::Durability { n: DURABILITY },
            instance_id: None,
        })
    };
    CardScripts {
        base: ringo(ATTACKS, for_good),
        radiant: ringo(RADIANT_ATTACKS_BEFORE_8853, for_good),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, script_before_8853};

    const WALL: &str = "stand-in (1) 0/99";

    fn on_field(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "ringo",
            "p1": { "field": [{ "def": ID, "radiant": radiant, "position": "ATK" }],
                    "hand": [FILLER], "library": crate::filler(4) },
            "p2": { "field": [{ "def": WALL, "position": "ATK" }], "hand": [FILLER], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn count_attacks(radiant: bool) -> i32 {
        let mut s = on_field(radiant);
        let ringo = s.unit_at(P1, 1).id;
        assert_eq!(has_keyword(&s.stats(&ringo).keywords, KeywordKind::Rush), radiant);
        assert!(has_keyword(&s.stats(&ringo).keywords, KeywordKind::Ranged));
        let mut made = 0;
        let wall = s.unit_at(P2, 1).id;
        while !s.attacks_of(ringo.as_str()).is_empty() {
            s.attack(ringo.as_str(), wall.as_str());
            made += 1;
            assert!(made <= 20, "it stops");
        }
        made
    }

    #[test]
    fn base_it_attacks_six_times_a_turn() {
        assert_eq!(count_attacks(false), 6);
    }

    #[test]
    fn radiant_it_attacks_eight_times_a_turn() {
        assert_eq!(count_attacks(true), 8);
    }

    #[test]
    fn r767000_the_script_before_8853_attacks_twelve_times() {
        crate::under_kept(ID, script_before_8853(), || assert_eq!(count_attacks(true), 12));
    }

    fn crit_freezes(radiant: bool) {
        let mut s = on_field(radiant);
        let ringo = s.unit_at(P1, 1).id;
        let wall = s.unit_at(P2, 1).id;
        // A sure crit (Crit 100) on its strike.
        s.card_mut(ringo.as_str())
            .granted_keywords
            .push(Keyword::Crit { n: 75 });
        s.attack(ringo.as_str(), wall.as_str());
        assert!(s.card(wall.as_str()).frozen.is_some());
    }

    #[test]
    fn base_its_crit_freezes_its_target() {
        crit_freezes(false);
    }

    #[test]
    fn radiant_its_crit_freezes_its_target() {
        crit_freezes(true);
    }

    /// Whether the engine refuses `card`'s Activate aimed at `target`.
    fn refused(s: &Scenario, card: &str, target: &str) -> bool {
        let action = Action {
            body: ActionBody::Activate {
                instance_id: card.to_string(),
                ability: None,
                targets: Some(vec![Selection::Instance {
                    instance_id: target.to_string(),
                }]),
                modes: None,
                tributes: None,
            },
            player_id: P1,
            nonce: "probe".to_string(),
        };
        jackioh_engine::reduce::reduce(s.state(), &action).error.is_some()
    }

    fn played(radiant: bool, embiggen: bool, enemy: &str) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "ringo-embiggen",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": crate::filler(4), "mana": 10 },
            "p2": { "field": [{ "def": enemy, "position": "ATK" }], "hand": [FILLER], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let ringo = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == ID)
            .expect("in hand")
            .id;
        s.play(ringo.as_str(), json!({ "zone": 1, "embiggen": embiggen }));
        s
    }

    fn burns(radiant: bool, low: &str, high: &str, amount: i32) {
        let s = played(radiant, false, low);
        let ringo = s.unit_at(P1, 1).id;
        assert!(s.activations_of(ringo.as_str()).is_empty());

        let s = played(radiant, true, high);
        let ringo = s.unit_at(P1, 1).id;
        let enemy = s.unit_at(P2, 1).id;
        assert!(refused(&s, ringo.as_str(), enemy.as_str()));

        let mut s = played(radiant, true, low);
        let ringo = s.unit_at(P1, 1).id;
        let enemy = s.unit_at(P2, 1);
        s.activate(ringo.as_str(), json!({ "targets": pick::instance(&enemy) }));
        assert_eq!(
            jackioh_engine::afflictions::burn_on(s.card(enemy.id.as_str())),
            amount
        );
        // One for its stay: its Durability is spent.
        s.end_turn().end_turn();
        assert!(s.activations_of(ringo.as_str()).is_empty());
    }

    fn bounced_and_replayed(radiant: bool, embiggen: bool) {
        let mut s = played(radiant, true, "stand-in (1) 1/5");
        let ringo = s.unit_at(P1, 1);
        let state = s.state_mut();
        state.players[P1].mana.current = 10;
        let mut events = vec![];
        let mut rng = Rng::new(&state.seed.clone(), state.rng_cursor);
        {
            let mut sink = EngineSink::new(state, &mut events, &mut rng);
            jackioh_engine::effects::bounce_card(&mut sink, &ringo);
        }
        state.rng_cursor = rng.cursor();
        let ringo = ringo.id;
        let held = s.card(ringo.as_str());
        assert_eq!(held.zone.z(), ZoneName::Hand);
        assert!(!has_keyword(&s.stats(&ringo).keywords, KeywordKind::Durability));

        s.play(ringo.as_str(), json!({ "zone": 1, "embiggen": embiggen }));
        let left = jackioh_engine::subsystems::activate::durability_left(s.state(), s.card(ringo.as_str()));
        if !embiggen {
            assert_eq!(left, None);
            assert!(!has_keyword(&s.stats(&ringo).keywords, KeywordKind::Durability));
            assert!(s.activations_of(ringo.as_str()).is_empty());
            return;
        }
        assert_eq!(left, Some(1));
        let enemy = s.unit_at(P2, 1);
        s.activate(ringo.as_str(), json!({ "targets": pick::instance(&enemy) }));
        s.end_turn().end_turn();
        assert!(s.activations_of(ringo.as_str()).is_empty(), "one use a stay");
    }

    #[test]
    fn r5865852_bounced_it_loses_its_durability_and_replays_at_its_new_price() {
        for radiant in [false, true] {
            for embiggen in [false, true] {
                bounced_and_replayed(radiant, embiggen);
            }
        }
    }

    #[test]
    fn r5865852_base_embiggened_it_burns_an_enemy_with_five_or_less_health_once() {
        burns(false, "stand-in (1) 1/5", "stand-in (1) 1/6", 5);
    }

    #[test]
    fn r5865852_radiant_embiggened_it_burns_an_enemy_with_ten_or_less_health_once() {
        burns(true, "stand-in (1) 1/10", "stand-in (1) 1/11", 10);
    }
}
