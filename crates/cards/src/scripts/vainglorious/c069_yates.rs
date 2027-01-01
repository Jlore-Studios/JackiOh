//! SPEC §8.16 VG #69 Yates (R5865100, R5865020, R5865209, R5865401, R5865403, R5865990, R5865991,
//! R5865992, R5865993, R5865938, R5865939, R5865941, R5865943, R7759000, R8513000, R10742002, R10742003; §6.3).
//! Heroic, in printed order when Mighty, at the normal price but open once its holder plays 5 cards (R10742002) whose
//! name and text hold M, O, U, S and E (R7759000, R10343021) with Yates in hand (Radiant: either player's, R5865401).
//! Options (R5865403): Devastation Flail, 3 attacks a turn at Units (R5865209), an attack on a hero spending
//! every one left (R8389002); Wolf's Maw moves an enemy Unit to face him (R5865990), in Defense with Attack 0
//! this turn (R5865993), and hits it with Pierce (R10742003); Overwhelm Freezes every enemy Unit, then damages each, the one facing him the most;
//! Iron Mandate gives him one use of the verb Two-Man (R10343022), its Radiant making the other Unit Radiant.
//! `script_before_10742` opens Mighty at one such play and has a Maw that hits nothing. `script_before_10343` keeps the Flail's rising damage and the pile Iron Mandate turned (R5865991, R5865992,
//! R8389001), and the older ones #8389's two rules as they were, for replays (R767000).

use jackioh_engine::effects::{TwoManWithArgs, two_man_with};
use jackioh_engine::heroic::spelled_plays;
use jackioh_engine::items::{ramp_attacks, ramp_attacks_units};
use jackioh_engine::prelude::*;
use jackioh_engine::zones::PairSide;

pub const ID: &str = "vainglorious-069";

const FLAIL: &str = "devastationFlail";
const MAW: &str = "wolfsMaw";
const OVERWHELM: &str = "overwhelm";
const MANDATE: &str = "ironMandate";
const OPTIONS: [&str; 4] = [FLAIL, MAW, OVERWHELM, MANDATE];

/// The letters a play's name and text must hold between them (R7759000).
const LETTERS: &str = "MOUSE";
/// Devastation Flail: attacks a turn, and each one's rise in percent of his Attack, none since #10343.
const FLAIL_ATTACKS: i32 = 3;
const FLAIL_PERCENT: i32 = 0;
const EARLIER_FLAIL_PERCENT: i32 = 15;
/// Overwhelm's damage to each enemy Unit, and to the one facing him, before #10343.
const EARLIER_OVERWHELM: i32 = 2;
const EARLIER_OVERWHELM_FACING: i32 = 5;
/// Iron Mandate's one use is spent.
const MANDATE_USED: &str = "ironMandateUsed";
/// The side of the other Unit he stands at.
const LEFT: &str = "left";
const RIGHT: &str = "right";
/// R10742002: the plays Mighty takes, shown in hand after this label.
const PLAYS: i32 = 5;
const PLAYS_LABEL: &str = "whose name and text hold the letters M, O, U, S and E";
/// Wolf's Maw's Attack for the pulled Unit this turn.
const MAW_ATTACK: i32 = 0;

fn instance(id: &str) -> Value {
    json!({ "of": "instance", "instanceId": id })
}

fn overwhelm(ctx: &EffectContext<'_>) -> Vec<Effect> {
    let Some(this) = ctx.live_self() else {
        return vec![];
    };
    let enemies: Vec<CardInstance> =
        active_units_of(ctx.state, opponent_of(ctx.controller)).into_iter().cloned().collect();
    let mut effects: Vec<Effect> = enemies
        .iter()
        .map(|unit| freeze(json_as(json!({ "target": instance(&unit.id) }))))
        .collect();
    for unit in &enemies {
        let amount = if stands_across(ctx.state, this, unit) {
            param_or(ctx, "laneDamage", EARLIER_OVERWHELM_FACING)
        } else {
            param_or(ctx, "damage", EARLIER_OVERWHELM)
        };
        effects.push(damage(json_as(json!({ "to": instance(&unit.id), "amount": amount }))));
    }
    effects
}

/// Which of his scripts runs.
#[derive(Clone, Copy, PartialEq)]
enum Version {
    Now,
    /// Before #10742.
    OnePlay,
    /// Before #10343.
    Piles,
    /// Before #8389 too.
    First,
}

fn cry(ctx: &mut EffectContext<'_>, version: Version) -> Vec<Effect> {
    heroic_option_effects(ctx, &OPTIONS, |option| match option {
        FLAIL => {
            let of = json_as(json!({ "of": "self" }));
            let attacks = param_or(&*ctx, "attacks", FLAIL_ATTACKS);
            let percent = param_or(&*ctx, "percent", EARLIER_FLAIL_PERCENT);
            vec![match version {
                Version::Now | Version::OnePlay => ramp_attacks_units(of, attacks, FLAIL_PERCENT),
                Version::Piles => ramp_attacks_units(of, attacks, percent),
                Version::First => ramp_attacks(of, attacks, percent),
            }]
        }
        OVERWHELM => overwhelm(ctx),
        MANDATE if matches!(version, Version::Piles | Version::First) => vec![stack_onto(StackOntoArgs {
            target: json_as(json!({ "of": "chosen" })),
            bars_hero: (version == Version::Piles).then_some(true),
        })],
        _ => vec![],
    })
}

/// R5865990, R5865993: the declared enemy Unit to the zone facing him, then Defense and Attack 0 this turn.
fn wolfs_maw(ctx: &mut EffectContext<'_>, hits: bool) -> Vec<Effect> {
    let Some(lane) = ctx.live_self().and_then(|this| slot_of(ctx.state, this)).map(|slot| slot.lane) else {
        return vec![];
    };
    let chosen = || json_as(json!({ "of": "chosen" }));
    let mut effects = vec![
        move_to_lane(MoveToLaneArgs { target: chosen(), lane }),
        switch_position_of(SwitchPositionOfArgs { to: Some(Position::Def), target: chosen() }),
        set_attack_this_turn(SetAttackThisTurnArgs { target: chosen(), attack: MAW_ATTACK }),
    ];
    // R10742003: last, so a Unit it kills has been moved and turned first.
    if hits {
        let amount = param(&*ctx, "mawDamage");
        effects.push(damage(json_as(json!({ "to": { "of": "chosen" }, "amount": amount, "ignoreArmor": true }))));
    }
    effects
}

fn maw_activate(hits: bool) -> ActivationDecl {
    ActivationDecl {
        id: MAW.to_string(),
        label: if hits {
            "Pull an enemy Unit into Defense Position in front of this and damage it. Its Attack is 0 this turn"
                .to_string()
        } else {
            "Pull an enemy Unit into Defense Position in front of this. Its Attack is 0 this turn".to_string()
        },
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))],
        modes: vec![],
        can_activate: None,
        has: Some(granted_by(MAW)),
        run: hook(move |ctx| wolfs_maw(ctx, hits)),
    }
}

/// R10343022: once in all, he moves to the chosen side of a friendly Unit; Radiant, that Unit turns Radiant.
fn mandate_activate(radiant: bool) -> ActivationDecl {
    ActivationDecl {
        id: MANDATE.to_string(),
        label: if radiant {
            "Two-Man with a friendly Unit. It becomes Radiant".to_string()
        } else {
            "Two-Man with a friendly Unit".to_string()
        },
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "ally", "of": ["unit"], "excludeSelf": true }))],
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: vec![LEFT.to_string(), RIGHT.to_string()],
        }],
        can_activate: None,
        has: Some(Arc::new(|args: HookArgs<'_>| {
            has_option(args.self_, MANDATE) && !args.self_.memory.contains_key(MANDATE_USED)
        })),
        run: hook(move |ctx| {
            let chosen = || json_as(json!({ "of": "chosen" }));
            let side = match ctx.modes.first().map(String::as_str) {
                Some(RIGHT) => PairSide::Right,
                _ => PairSide::Left,
            };
            let mut effects = vec![
                remember(RememberArgs { key: MANDATE_USED.to_string(), value: json!(true) }),
                two_man_with(TwoManWithArgs { target: chosen(), side }),
            ];
            if radiant {
                effects.push(set_radiant(json_as(json!({ "target": { "of": "chosen" } }))));
            }
            effects
        }),
    }
}

/// R10742002: in hand, the plays so far.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Hand {
            return vec![];
        }
        let cards = match param_or(&ctx, "plays", PLAYS) {
            1 => "1 card".to_string(),
            needed => format!("{needed} cards"),
        };
        vec![count_preview(&format!("{cards} {PLAYS_LABEL}"), spelled_plays(ctx.self_))]
    })
}

fn face(radiant: bool, version: Version) -> Script {
    let latest = version == Version::Now;
    let now = latest || version == Version::OnePlay;
    let mut mandate_target = TargetDecl::target(1, 1, json!({ "side": "ally", "of": ["unit"] }));
    mandate_target.for_modes = Some(vec![MANDATE.to_string(), MIGHTY.to_string()]);
    let mut terms = json!({ "letters": LETTERS });
    if radiant {
        terms["eitherPlayer"] = json!(true);
    }
    if latest {
        terms["plays"] = json!(PLAYS);
    }
    Script {
        modes: vec![heroic_modes(&OPTIONS)],
        targets: if now { vec![] } else { vec![mandate_target] },
        static_flags: Some(json_as(json!({ "mighty": terms }))),
        activations: if now { vec![maw_activate(latest), mandate_activate(radiant)] } else { vec![maw_activate(false)] },
        cry: Some(hook(move |ctx| cry(ctx, version))),
        preview: latest.then(preview),
        ..Script::default()
    }
}

fn faces(version: Version) -> CardScripts {
    CardScripts {
        base: face(false, version),
        radiant: face(true, version),
    }
}

pub fn script() -> CardScripts {
    faces(Version::Now)
}

/// R767000: before #10742.
pub fn script_before_10742() -> CardScripts {
    faces(Version::OnePlay)
}

/// R767000: before #10343.
pub fn script_before_10343() -> CardScripts {
    faces(Version::Piles)
}

/// R767000, R8513000.
pub fn script_before_balance_vg_i() -> CardScripts {
    optional_mighty(faces(Version::First))
}

/// R767000, R8513000.
pub fn script_before_8513() -> CardScripts {
    optional_mighty(faces(Version::Piles))
}

#[cfg(test)]
mod tests {
    use crate::testing::*;
    use jackioh_engine::heroic::HeroicMemory;

    use super::*;
    use crate::under_kept;

    const WALL: &str = "stand-in (1) 1/10 R1/10";

    /// Every play Mighty takes, counted.
    fn opened() -> HeroicMemory {
        HeroicMemory { spelled_plays: Some(PLAYS), ..HeroicMemory::default() }
    }

    /// I4's shadow a turn before `s`'s, having seen `wall` enter, and `s`'s turn start: a step across a turn
    /// start (a fresh monitor holds no entry, which I4 skips).
    fn saw_enter_last_turn(s: &Scenario, wall: &str) -> (InvariantMonitor, GameEvent) {
        let mut earlier = s.state().clone();
        earlier.turn -= 1;
        let mut monitor = create_invariant_monitor(&earlier);
        monitor.enter(wall);
        let started = GameEvent::TurnStarted { player: s.state().active, turn: s.state().turn, extra: None };
        (monitor, started)
    }

    fn board(radiant: bool, mine: Value, theirs: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": "yates",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "field": mine, "mana": 10, "library": filler(6) },
            "p2": { "hand": filler(1), "field": theirs, "mana": 10, "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn yates(s: &Scenario) -> CardInstance {
        s.card(ID).clone()
    }

    fn pile(s: &Scenario, player: PlayerId, lane: usize) -> Vec<String> {
        s.state().players[player].units.get(lane - 1).cloned().flatten().unwrap_or_default().into_iter().map(|card| card.id).collect()
    }

    fn hero_hits(s: &mut Scenario, times: usize) -> Vec<i32> {
        let me = yates(s);
        let mut hits = Vec::new();
        for _ in 0..times {
            let before = s.state().players[P2].hero.health;
            s.attack(&me, "hero");
            hits.push(before - s.state().players[P2].hero.health);
        }
        hits
    }

    /// R5865401: Mighty is closed until a "MOUSE" play is counted with Yates in hand.
    #[test]
    fn mighty_opens_after_a_mouse_play_in_hand() {
        let mut s = board(false, json!([]), json!([]));
        let id = yates(&s).id;
        let offers = |s: &Scenario| {
            plays_in(s.state(), P1, &id)
                .into_iter()
                .any(|action| matches!(action, ActionBody::Play { embiggen: Some(true), .. }))
        };
        assert!(!offers(&s));
        s.card_mut(ID).heroic = Some(opened());
        assert!(offers(&s));
    }

    #[test]
    fn r8513000_spelled_letters_play_only_mighty() {
        for radiant in [false, true] {
            let mut s = board(radiant, json!([WALL]), json!([]));
            let id = yates(&s).id;
            assert_eq!(embiggens_in(s.state(), P1, &id), vec![false], "radiant {radiant}: shut");
            s.card_mut(ID).heroic = Some(opened());
            assert_eq!(embiggens_in(s.state(), P1, &id), vec![true], "radiant {radiant}: only Mighty");
            s.expect_refused_with(|s| s.play(id.as_str(), json!({ "modes": [OVERWHELM] })), "is played Mighty now");
            s.play(id.as_str(), json!({ "embiggen": true, "modes": [MIGHTY], "zone": 2 }));
            let options = yates(&s).heroic.and_then(|memory| memory.options).unwrap_or_default();
            assert_eq!(options.len(), OPTIONS.len(), "radiant {radiant}: every option");
        }
    }

    #[test]
    fn r8513000_the_script_kept_for_before_8513_offers_the_choice() {
        for kept in [script_before_8513(), script_before_balance_vg_i()] {
            under_kept(ID, kept, || {
                let mut s = board(false, json!([]), json!([]));
                let id = yates(&s).id;
                s.card_mut(ID).heroic = Some(HeroicMemory { spelled: Some(true), ..HeroicMemory::default() });
                assert_eq!(embiggens_in(s.state(), P1, &id), vec![false, true]);
                s.play(id.as_str(), json!({ "modes": [OVERWHELM] }));
            });
        }
    }

    /// R7759000: Small Grab Bag's text spells the letters; a textless stand-in's name does not.
    #[test]
    fn r7759000_a_play_whose_text_spells_mouse_opens_mighty() {
        const NAMED: &str = "stand-in (0) Spell";
        const WORDED: &str = "vainglorious-088"; // Small Grab Bag: its text spells, its name does not
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "seed": "yates-text",
                "p1": { "hand": [{ "def": ID, "radiant": radiant }, NAMED, WORDED], "mana": 10, "library": filler(6) },
                "p2": { "mana": 10, "library": filler(6) },
            }));
            s.state_mut().players[P1].auto_end_turn = Some(false);
            let id = yates(&s).id;
            let offers = |s: &Scenario| {
                plays_in(s.state(), P1, &id)
                    .into_iter()
                    .any(|action| matches!(action, ActionBody::Play { embiggen: Some(true), .. }))
            };
            s.play(NAMED, json!({}));
            assert!(s.card(ID).heroic.is_none(), "radiant {radiant}: not counted");
            s.card_mut(ID).heroic = Some(HeroicMemory { spelled_plays: Some(PLAYS - 1), ..HeroicMemory::default() });
            assert!(!offers(&s), "radiant {radiant}");
            s.play(WORDED, json!({}));
            assert!(offers(&s), "radiant {radiant}");
        }
    }

    #[test]
    fn r5865401_a_mouse_play_counts_and_the_radiant_face_counts_the_opponents() {
        const MOUSE: &str = "core-031";
        for (radiant, player, counts) in [(false, P1, true), (false, P2, false), (true, P2, true)] {
            let mut s = scenario(json!({
                "seed": "yates-mouse",
                "active": if player == P1 { "p1" } else { "p2" },
                "p1": { "hand": [{ "def": ID, "radiant": radiant }, MOUSE, FILLER], "mana": 10, "library": filler(6) },
                "p2": { "hand": [MOUSE, FILLER], "mana": 10, "library": filler(6) },
            }));
            let mouse = s.hand(player).into_iter().find(|card| card.def_id == MOUSE).expect("in hand").id;
            s.play(mouse.as_str(), pick::targets(pick::hero(opponent_of(player))));
            assert_eq!(spelled_plays(s.card(ID)), i32::from(counts), "radiant {radiant}, played by {player:?}");
        }
    }

    #[test]
    fn r10742002_mighty_takes_five_plays_shown_in_hand() {
        const MOUSE: &str = "core-031";
        let run = |opens_at: i32| {
            let mut s = scenario(json!({
                "seed": "yates-five",
                "p1": { "hand": [ID, MOUSE, MOUSE, MOUSE, MOUSE, MOUSE, FILLER], "mana": 10, "library": filler(6) },
                "p2": { "mana": 10, "library": filler(6) },
            }));
            s.state_mut().players[P1].auto_end_turn = Some(false);
            let id = yates(&s).id;
            for plays in 1..=PLAYS {
                let mouse = s.hand(P1).into_iter().find(|card| card.def_id == MOUSE).expect("in hand").id;
                s.state_mut().players[P1].mana.current = 10;
                s.play(mouse.as_str(), pick::targets(pick::hero(P2)));
                s.state_mut().players[P1].mana.current = 10;
                assert_eq!(embiggens_in(s.state(), P1, &id), vec![plays >= opens_at], "after {plays}");
            }
            s
        };
        let s = run(PLAYS);
        assert_eq!(braced(&s, P1, ID), format!("5 cards {PLAYS_LABEL} {{5}}"));
        under_kept(ID, script_before_10742(), || {
            run(1);
        });
    }

    #[test]
    fn r10742003_wolfs_maw_pierces_the_unit_it_pulled() {
        const ARMORED: &str = "stand-in (1) 1/10 Armor 5";
        let pulled = |radiant: bool| {
            let mut s = board(radiant, json!([]), json!([{ "def": ARMORED, "lane": 3 }]));
            s.play(ID, json!({ "modes": [MAW], "zone": 1 }));
            let (me, unit) = (yates(&s), s.unit_at(P2, 3));
            s.activate(&me, json!({ "ability": MAW, "targets": pick::instance(&unit) }));
            assert_eq!(pile(&s, P2, 1), vec![unit.id.clone()]);
            s.card(&unit).damage
        };
        assert_eq!([false, true].map(pulled), [3, 6]);
        under_kept(ID, script_before_10742(), || assert_eq!([false, true].map(pulled), [0, 0]));
    }

    const BAG: &str = "stand-in (1) 0/99";

    #[test]
    fn r8389002_devastation_flail_attacks_units_three_times_alike() {
        for (radiant, hits) in [(false, vec![7; 3]), (true, vec![14; 3])] {
            let mut s = board(radiant, json!([]), json!([{ "def": BAG, "lane": 1, "position": "ATK" }]));
            s.play(ID, json!({ "modes": [FLAIL] }));
            s.end_turn();
            s.end_turn();
            let (me, bag) = (yates(&s), s.unit_at(P2, 1));
            let mut dealt = Vec::new();
            for _ in 0..3 {
                let before = s.card(&bag).damage;
                s.attack(&me, &bag);
                dealt.push(s.card(&bag).damage - before);
            }
            assert_eq!(dealt, hits, "radiant {radiant}");
            assert!(s.attacks_of(me.id.as_str()).is_empty(), "radiant {radiant}: three and no more");
        }
    }

    #[test]
    fn r8389002_attacking_a_hero_ends_the_flails_attacks() {
        let mut s = board(false, json!([]), json!([{ "def": BAG, "lane": 1, "position": "ATK" }]));
        s.play(ID, json!({ "modes": [FLAIL] }));
        s.end_turn();
        s.end_turn();
        let me = yates(&s);
        assert_eq!(hero_hits(&mut s, 1), vec![7]);
        assert!(s.attacks_of(me.id.as_str()).is_empty(), "no attack after the hero");
        s.end_turn();
        s.end_turn();
        let bag = s.unit_at(P2, 1);
        s.attack(&me, &bag);
        s.attack(&me, &bag);
        assert_eq!(hero_hits(&mut s, 1), vec![7], "the hero as its third attack");
        assert!(s.attacks_of(me.id.as_str()).is_empty());
    }

    /// R5865990, R5865993: Wolf's Maw pulls the enemy Unit into the empty zone facing Yates, in Defense, Attack 0.
    #[test]
    fn r5865990_wolfs_maw_pulls_an_enemy_unit_in_front_of_him() {
        let mut s = board(false, json!([]), json!([{ "def": WALL, "lane": 3 }]));
        s.play(ID, json!({ "modes": [MAW], "zone": 1 }));
        let (me, wall) = (yates(&s), s.unit_at(P2, 3));
        s.activate(&me, json!({ "ability": MAW, "targets": pick::instance(&wall) }));
        assert_eq!(pile(&s, P2, 1), vec![wall.id.clone()]);
        assert!(pile(&s, P2, 3).is_empty());
        assert!(s.last_events().iter().any(|event| matches!(
            event,
            GameEvent::UnitMoved { instance_id, from_lane: 3, to_lane: 1, .. } if *instance_id == wall.id
        )));
        assert_eq!(s.card(&wall).position, Some(Position::Def));
        assert_eq!(s.stats(&wall).attack, MAW_ATTACK);
        s.end_turn();
        assert_eq!(s.stats(&wall).attack, 1, "its Attack is back after the turn");
    }

    /// R5865993: a taken zone keeps the Unit where it is; Defense and Attack 0 still land.
    #[test]
    fn r5865993_a_taken_facing_zone_keeps_the_unit_but_not_its_attack() {
        let mut s = board(false, json!([]), json!([{ "def": WALL, "lane": 1 }, { "def": WALL, "lane": 3 }]));
        s.play(ID, json!({ "modes": [MAW], "zone": 1 }));
        let (me, far) = (yates(&s), s.unit_at(P2, 3));
        s.activate(&me, json!({ "ability": MAW, "targets": pick::instance(&far) }));
        assert_eq!(pile(&s, P2, 3), vec![far.id.clone()]);
        assert_eq!(s.card(&far).position, Some(Position::Def));
        assert_eq!(s.stats(&far).attack, MAW_ATTACK);
    }

    /// Overwhelm: every enemy Unit Frozen and hit, the one facing him hardest.
    #[test]
    fn overwhelm_freezes_and_hits_hardest_in_his_lane() {
        for (radiant, facing_hit, beside_hit) in [(false, 8, 4), (true, 16, 8)] {
            let mut s = board(radiant, json!([]), json!([{ "def": BAG, "lane": 1 }, { "def": BAG, "lane": 2 }]));
            let (facing, beside) = (s.unit_at(P2, 1), s.unit_at(P2, 2));
            s.play(ID, json!({ "modes": [OVERWHELM], "zone": 1 }));
            assert_eq!((s.card(&facing).damage, s.card(&beside).damage), (facing_hit, beside_hit));
            assert!(s.card(&facing).frozen.is_some() && s.card(&beside).frozen.is_some());
        }
    }

    /// p1's Yates, Iron Mandate chosen, beside a Wall of theirs in lane 2.
    fn mandated(radiant: bool, enemies: Value) -> (Scenario, CardInstance, CardInstance) {
        let mut s = board(radiant, json!([{ "def": WALL, "lane": 2 }]), enemies);
        let wall = s.unit_at(P1, 2);
        s.play(ID, json!({ "modes": [MANDATE], "zone": 1 }));
        let me = yates(&s);
        (s, me, wall)
    }

    fn pair(s: &mut Scenario, me: &CardInstance, wall: &CardInstance, side: &str) {
        s.activate(me, json!({ "ability": MANDATE, "modes": [side], "targets": pick::instance(wall) }));
    }

    #[test]
    fn r10343022_iron_mandate_pairs_him_once_at_the_side_he_picks() {
        for (side, first) in [(LEFT, true), (RIGHT, false)] {
            for radiant in [false, true] {
                let (mut s, me, wall) = mandated(radiant, json!([]));
                assert_eq!(pile(&s, P1, 1), [me.id.as_str()], "the play itself moves nothing");
                pair(&mut s, &me, &wall, side);
                let (left, right) = if first { (&me, &wall) } else { (&wall, &me) };
                assert_eq!(pile(&s, P1, 2), [left.id.clone(), right.id.clone()]);
                assert!(pile(&s, P1, 1).is_empty());
                assert_eq!(s.card(&wall).radiant, radiant, "Radiant, the other Unit turns Radiant");
                s.end_turn();
                s.end_turn();
                let offered = s.activations_of(&me);
                assert!(
                    offered.iter().all(|action| !matches!(action, ActionBody::Activate { ability: Some(id), .. } if id == MANDATE)),
                    "its one use is spent"
                );
            }
        }
    }

    #[test]
    fn r10343021_both_attack_and_the_left_one_takes_what_strikes_back() {
        let (mut s, me, wall) = mandated(false, json!([{ "def": WALL, "lane": 1, "position": "ATK" }]));
        pair(&mut s, &me, &wall, RIGHT);
        s.end_turn();
        s.end_turn();
        let enemy = s.unit_at(P2, 1);
        s.attack(&me, &enemy);
        assert_eq!((s.card(&me).damage, s.card(&wall).damage), (0, 1));
        assert!(!s.attacks_of(wall.id.as_str()).is_empty(), "the Unit in front has its own attack");
    }

    /// R5865991, R5865992: Iron Mandate stacks him on the declared Unit; the pile then rotates, each top once.
    #[test]
    fn r5865991_iron_mandate_stacks_him_and_r5865992_the_pile_rotates_with_charge() {
        under_kept(ID, script_before_10343(), || {
            let mut s = board(false, json!([{ "def": WALL, "lane": 2 }]), json!([]));
            let wall = s.unit_at(P1, 2);
            s.play(ID, json!({ "modes": [MANDATE], "zone": 1, "targets": pick::instance(&wall) }));
            let me = yates(&s);
            assert!(pile(&s, P1, 1).is_empty(), "his own zone is left");
            assert_eq!(pile(&s, P1, 2), vec![me.id.clone(), wall.id.clone()]);
            s.activate(&me, json!({ "ability": ROTATE_PILE_ABILITY }));
            assert_eq!(pile(&s, P1, 2), vec![wall.id.clone(), me.id.clone()]);
            assert!(s.stats(&wall).keywords.contains(&Keyword::Charge));
            let wall_now = s.card(&wall).clone();
            s.activate(&wall_now, json!({ "ability": ROTATE_PILE_ABILITY }));
            assert_eq!(pile(&s, P1, 2), vec![me.id.clone(), wall.id.clone()]);
        });
    }

    #[test]
    fn mighty_runs_every_option() {
        let mut s = board(true, json!([{ "def": WALL, "lane": 2 }]), json!([{ "def": BAG, "lane": 1 }]));
        let (wall, enemy) = (s.unit_at(P1, 2), s.unit_at(P2, 1));
        s.card_mut(ID).heroic = Some(opened());
        s.play(ID, json!({ "embiggen": true, "modes": [MIGHTY], "zone": 1 }));
        assert_eq!(s.card(&enemy).damage, 16);
        let me = yates(&s);
        assert!(me.attack_ramp.is_some());
        s.activate(&me, json!({ "ability": MAW, "targets": pick::instance(&enemy) }));
        pair(&mut s, &me, &wall, LEFT);
        assert_eq!(pile(&s, P1, 2)[0], me.id, "Wolf's Maw spends nothing of Iron Mandate's");
    }

    #[test]
    fn r8389001_the_rotated_in_top_may_attack_a_unit_but_not_a_hero_that_turn() {
        under_kept(ID, script_before_10343(), || {
            let mut s = board(false, json!([{ "def": WALL, "lane": 2 }]), json!([{ "def": BAG, "lane": 1, "position": "ATK" }]));
            let wall = s.unit_at(P1, 2);
            s.play(ID, json!({ "modes": [MANDATE], "zone": 1, "targets": pick::instance(&wall) }));
            s.end_turn();
            s.end_turn();
            let me = yates(&s);
            s.activate(&me, json!({ "ability": ROTATE_PILE_ABILITY }));
            let wall = s.card(&wall).clone();
            assert!(s.stats(&wall.id).keywords.contains(&Keyword::Charge));
            s.expect_refused(|s| s.attack(&wall, "hero"));
            let bag = s.unit_at(P2, 1);
            s.attack(&wall, &bag);
            s.end_turn();
            s.end_turn();
            let wall = s.card(&wall.id).clone();
            s.attack(&wall, "hero");
        });
    }

    #[test]
    fn r5865938_the_card_a_rotation_uncovers_is_sick_as_if_it_entered_this_turn() {
        under_kept(ID, script_before_10343(), || {
            let mut s = board(false, json!([{ "def": WALL, "lane": 2 }]), json!([]));
            let wall = s.unit_at(P1, 2);
            s.play(ID, json!({ "modes": [MANDATE], "zone": 1, "targets": pick::instance(&wall) }));
            s.end_turn();
            s.end_turn();
            let me = yates(&s);
            s.activate(&me, json!({ "ability": ROTATE_PILE_ABILITY }));
            assert_eq!(s.card(&wall).summoned_turn, Some(s.state().turn));
            assert!(s.stats(&wall).keywords.contains(&Keyword::Charge), "its Charge lets it attack all the same");
        });
    }

    #[test]
    fn r5865939_mighty_progress_held_in_hand_is_no_field_state() {
        let mut s = board(true, json!([]), json!([]));
        s.card_mut(ID).heroic = Some(opened());
        let found = branch_state_findings(&[], s.state());
        assert!(!found.iter().any(|finding| finding.contains("heroic")), "{found:?}");
    }

    #[test]
    fn r5865941_a_unit_moved_onto_a_zone_may_uncover_what_stands_there_within_the_step() {
        let mut s = board(false, json!([{ "def": WALL, "lane": 1 }]), json!([]));
        let wall = s.unit_at(P1, 1);
        let turn = s.state().turn;
        s.card_mut(&wall).summoned_turn = Some(turn - 1);
        let (mut monitor, started) = saw_enter_last_turn(&s, &wall.id);
        let mut after = s.state().clone();
        find_instance_mut(&mut after, &wall.id).expect("the wall").summoned_turn = Some(turn);
        let moved = GameEvent::UnitMoved {
            instance_id: "yates".to_string(),
            player: P1,
            row: Row::Units,
            from_lane: 2,
            to_lane: 1,
        };
        let found = monitor.after(&[started, moved], &after);
        assert!(!found.iter().any(|finding| finding.starts_with("I4")), "{found:?}");
    }

    #[test]
    fn r5865943_a_rotation_covers_its_piles_top_which_the_same_step_may_uncover() {
        let mut s = board(false, json!([{ "def": WALL, "lane": 1 }]), json!([]));
        let wall = s.unit_at(P1, 1);
        let turn = s.state().turn;
        s.card_mut(&wall).summoned_turn = Some(turn - 1);
        let (mut monitor, started) = saw_enter_last_turn(&s, &wall.id);
        let mut after = s.state().clone();
        find_instance_mut(&mut after, &wall.id).expect("the wall").summoned_turn = Some(turn);
        let rotated = GameEvent::Activated {
            player: P1,
            instance_id: wall.id.clone(),
            def_id: WALL.to_string(),
            ability: ROTATE_PILE_ABILITY.to_string(),
        };
        let found = monitor.after(&[started, rotated], &after);
        assert!(!found.iter().any(|finding| finding.starts_with("I4")), "{found:?}");
    }

    /// R5865943 (D-5): only a rotation covers; after another ability, or none, it is an I4 finding.
    #[test]
    fn r5865943_without_a_rotation_the_same_fresh_entry_turn_is_still_an_i4_finding() {
        let mut s = board(false, json!([{ "def": WALL, "lane": 1 }]), json!([]));
        let wall = s.unit_at(P1, 1);
        let turn = s.state().turn;
        s.card_mut(&wall).summoned_turn = Some(turn - 1);
        let mut after = s.state().clone();
        find_instance_mut(&mut after, &wall.id).expect("the wall").summoned_turn = Some(turn);
        let other = GameEvent::Activated {
            player: P1,
            instance_id: wall.id.clone(),
            def_id: WALL.to_string(),
            ability: format!("not-{ROTATE_PILE_ABILITY}"),
        };
        for later in [vec![other], Vec::new()] {
            let (mut monitor, started) = saw_enter_last_turn(&s, &wall.id);
            let events: Vec<GameEvent> = std::iter::once(started).chain(later).collect();
            let found = monitor.after(&events, &after);
            let entry: Vec<&String> = found.iter().filter(|finding| finding.starts_with("I4 entry mismatch")).collect();
            assert_eq!(entry.len(), 1, "{events:?}: {found:?}");
            assert!(entry[0].contains(&format!("has summonedTurn {turn} on turn {turn}")), "{}", entry[0]);
        }
    }
}
