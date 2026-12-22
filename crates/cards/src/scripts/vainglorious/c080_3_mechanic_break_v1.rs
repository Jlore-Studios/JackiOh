//! SPEC §8.16 VG #80.3 Mechanic Break mk1 (R5865100, R5865304, R5865312, R81, R90, R50, R5865963, R5865964,
//! Also R8566010.
//! R5865970, R7759002).
//! A Spell token of #80 Yile printing four effects: (0) one of its controller's Units Ignores Taunt (remembers
//! `IGNORES_TAUNT_KEY` for §4.2's Taunt step; cleared leaving the field, R78); (1) `discover_from_exiles`, a
//! Radiant copy of the pick to hand, the pick left in exile (R5865970); (2) gain 3 unlowerable Armor; (3)
//! `add_from_anywhere`. Base: the effect stamped as it is made, else drawn as it resolves. Radiant: Choose one.

use jackioh_engine::combat::IGNORES_TAUNT_KEY;
use jackioh_engine::effects::{
    AddFromAnywhereArgs, StampRandom, UnlowerableHeroArmorArgs, add_from_anywhere, discover_from_exiles,
    gain_unlowerable_hero_armor,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-080-3";

/// R5865304: the key the fixed effect is printed under, on every Mechanic Break.
pub(crate) const EFFECT_KEY: &str = "effect";

/// The four effects' modes, in the order printed (the stamped index).
pub(crate) const MODES: [&str; 4] = [
    "A Unit Ignores Taunt",
    "Discover from either exile",
    "Armor that can't be lowered",
    "A card from anywhere",
];

const TAUNT_STEP: &str = "ignoresTaunt";
const EXILE_STEP: &str = "fromExile";

/// R5865304: what Yile's Cry stamps on the base face's card as it is made.
pub(crate) fn made_random(count: usize) -> StampRandom {
    StampRandom {
        key: EFFECT_KEY.to_string(),
        count: count as i32,
    }
}

/// R5865964: the printed effect, else one drawn now from the match rng.
pub(crate) fn fixed_effect(ctx: &mut EffectContext<'_>, count: usize) -> usize {
    let stamped = ctx
        .self_
        .as_ref()
        .and_then(|card| stamped_number(card, EFFECT_KEY));
    if let Some(index) = stamped.filter(|index| (0..count as i32).contains(index)) {
        return index as usize;
    }
    let options: Vec<usize> = (0..count).collect();
    ctx.rng.pick(&options).copied().unwrap_or(0)
}

pub(crate) fn chosen_effect(ctx: &EffectContext<'_>, modes: &[&str]) -> Option<usize> {
    let chosen = ctx.modes.first()?;
    modes.iter().position(|mode| *mode == chosen.as_str())
}

pub(crate) fn ignore_taunt(target: TargetSpec) -> Effect {
    remember_onto(RememberOntoArgs {
        target,
        key: IGNORES_TAUNT_KEY.to_string(),
        value: json!(true),
    })
}

fn effect(ctx: &EffectContext<'_>, index: usize, declared_unit: bool) -> Vec<Effect> {
    match index {
        0 if declared_unit => vec![ignore_taunt(TargetSpec::Chosen { index: None })],
        0 => vec![choose_target(json_as(json!({
            "step": TAUNT_STEP,
            "prompt": "Choose a Unit to ignore Taunt",
            "scope": { "side": "ally", "of": ["unit"] },
        })))],
        1 => vec![discover_from_exiles(json_as(json!({ "step": EXILE_STEP })))],
        2 => vec![gain_unlowerable_hero_armor(UnlowerableHeroArmorArgs {
            amount: param(ctx, "armor"),
            player: None,
        })],
        3 => vec![add_from_anywhere(AddFromAnywhereArgs::default())],
        _ => vec![],
    }
}

fn resumes() -> IndexMap<&'static str, Hook> {
    IndexMap::from([
        (
            TAUNT_STEP,
            hook(|_ctx| vec![ignore_taunt(TargetSpec::Chosen { index: None })]),
        ),
        (
            EXILE_STEP,
            hook(|ctx| {
                let Some(picked) = instance_of(ctx, &TargetSpec::Chosen { index: None }) else {
                    return vec![];
                };
                vec![add_to_hand(json_as(json!({ "copyOf": picked.id, "radiant": true })))]
            }),
        ),
    ])
}

fn base() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let index = fixed_effect(ctx, MODES.len());
            effect(ctx, index, false)
        })),
        resume: resumes(),
        ..Script::default()
    }
}

fn radiant() -> Script {
    let mut unit = TargetDecl::target(1, 1, json!({ "side": "ally", "of": ["unit"] }));
    unit.aim = Some(TargetAim::Help);
    unit.for_modes = Some(vec![MODES[0].to_string()]);
    Script {
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: MODES.iter().map(|mode| (*mode).to_string()).collect(),
        }],
        targets: vec![unit],
        cry: Some(hook(|ctx| match chosen_effect(ctx, &MODES) {
            Some(index) => effect(ctx, index, true),
            None => vec![],
        })),
        resume: resumes(),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: base(),
        radiant: radiant(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::damage::hero_armor_of;
    use crate::testing::*;

    /// R7759002: named mk1 to mk3, so no name ends in a version label.
    #[test]
    fn r7759002_the_mechanic_breaks_are_named_mk1_to_mk3_and_no_name_reads_as_a_version() {
        for (id, name) in [
            (ID, "Mechanic Break mk1"),
            ("vainglorious-080-4", "Mechanic Break mk2"),
            ("vainglorious-080-5", "Mechanic Break mk3"),
        ] {
            assert_eq!(crate::card_def(id).name, name);
        }
        let mark = jackioh_engine::wire::ITERATION_MARK;
        for def in crate::CATALOG.values().filter(|def| def.set == SetName::Vainglorious) {
            let last = def.name.rsplit(' ').next().unwrap_or_default();
            let reads_as_version =
                last.strip_prefix(mark).is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
            assert!(!reads_as_version, "{}", def.name);
        }
    }

    const PAWN: &str = "stand-in (1) 3/3";
    const WALL: &str = "stand-in (1) 0/9 Taunt";

    fn board(card: Value, seed: &str, p2_exile: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [card, FILLER], "field": [PAWN], "mana": 10 },
            "p2": { "hand": [FILLER], "field": [WALL], "exile": p2_exile },
        }))
    }

    /// The base face's card, its effect printed as Yile's Cry would print it.
    fn stamped(index: i32, seed: &str, p2_exile: Value) -> Scenario {
        let mut s = board(json!(ID), seed, p2_exile);
        let id = s.card(ID).id.clone();
        s.card_mut(&id).stamped = Some(IndexMap::from([(EFFECT_KEY.to_string(), index)]));
        s
    }

    /// The Pawn hits the hero past the Taunt wall.
    fn attacks_past_the_wall(s: &mut Scenario) {
        let pawn = s.unit_at(P1, 1).id;
        assert_eq!(s.card(&pawn).memory.get(IGNORES_TAUNT_KEY), Some(&json!(true)));
        let before = s.state().players.p2.hero.health;
        s.attack(pawn.as_str(), "hero");
        assert_eq!(s.state().players.p2.hero.health, before - 3);
    }

    fn r5865312_armor_survives_a_hit(s: &mut Scenario) {
        assert_eq!(hero_armor_of(s.state(), P1), 3);
        let before = s.state().players.p1.hero.health;
        run_as(s, damage(json_as(json!({ "to": { "of": "selfHero" }, "amount": 5 }))), P1);
        assert_eq!(s.state().players.p1.hero.health, before - 2);
        assert_eq!(hero_armor_of(s.state(), P1), 3, "never lowered");
    }

    #[test]
    fn r5865312_its_card_from_anywhere_prefers_one_no_ordinary_pool_offers() {
        let ordinary: Vec<String> =
            query_whole(&CatalogQueryArgs::default()).into_iter().map(|def| def.id.clone()).collect();
        let every = query_whole(&CatalogQueryArgs {
            every_set: Some(true),
            with_tokens: Some(true),
            ..Default::default()
        });
        let rare_defs = every.iter().filter(|def| !ordinary.contains(&def.id)).count();
        let share = rare_defs as f64 / every.len() as f64;
        const SEEDS: usize = 40;
        for radiant in [false, true] {
            let rare = (0..SEEDS)
                .filter(|seed| {
                    let seed = format!("vg-080-3-rare-{seed}");
                    let mut s = if radiant {
                        board(json!({ "def": ID, "radiant": true }), &seed, json!([]))
                    } else {
                        stamped(3, &seed, json!([]))
                    };
                    s.play(ID, if radiant { json!({ "modes": [MODES[3]] }) } else { json!({}) });
                    let added = s.hand(P1).last().expect("the added card").def_id.clone();
                    !ordinary.contains(&added)
                })
                .count();
            let seen = rare as f64 / SEEDS as f64;
            assert!(seen > share, "radiant {radiant}: {rare} of {SEEDS}, against {share}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5865963_effect_0_gives_a_unit_ignores_taunt_so_it_attacks_past_the_wall() {
            let mut s = stamped(0, "vg-080-3-0", json!([]));
            s.play(ID, json!({}));
            let pawn = s.unit_at(P1, 1).id;
            s.answer(pick::id(&pawn));
            attacks_past_the_wall(&mut s);
        }

        #[test]
        fn r5865970_effect_1_discovers_from_the_enemy_exile_a_radiant_copy() {
            let mut s = stamped(1, "vg-080-3-1", json!([PAWN]));
            let exiled = s.state().players.p2.exile[0].id.clone();
            s.play(ID, json!({}));
            s.answer(pick::id(&exiled));
            let copy = s.hand(P1).into_iter().find(|card| card.def_id == PAWN).expect("a copy in its hand");
            assert!(copy.radiant);
            assert_eq!(s.state().players.p2.exile[0].id, exiled, "the pick stays in exile");
        }

        #[test]
        fn effect_2_gives_3_armor_that_stays() {
            let mut s = stamped(2, "vg-080-3-2", json!([]));
            s.play(ID, json!({}));
            r5865312_armor_survives_a_hit(&mut s);
        }

        #[test]
        fn effect_3_adds_a_card_from_anywhere() {
            let mut s = stamped(3, "vg-080-3-3", json!([]));
            let before = s.hand(P1).len();
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), before);
        }

        #[test]
        fn r5865964_an_unstamped_break_fixes_one_effect_as_it_resolves() {
            let mut s = board(json!(ID), "vg-080-3-none", json!([]));
            s.play(ID, json!({}));
            let opened = s.state().pending.is_some();
            let armored = hero_armor_of(s.state(), P1) == 3;
            let added = s.hand(P1).len() == 2;
            assert_eq!([opened, armored, added].iter().filter(|done| **done).count(), 1, "one effect ran");
        }
    }

    mod radiant {
        use super::*;

        fn radiant_board(seed: &str) -> Scenario {
            board(json!({ "def": ID, "radiant": true }), seed, json!([]))
        }

        #[test]
        fn r5865963_the_chosen_unit_ignores_taunt() {
            let mut s = radiant_board("vg-080-3-r0");
            let pawn = s.unit_at(P1, 1).id;
            s.play(ID, json!({ "modes": [MODES[0]], "targets": pick::id(&pawn) }));
            attacks_past_the_wall(&mut s);
        }

        #[test]
        fn r5865970_the_chosen_discover_adds_a_radiant_copy_from_either_exile() {
            let mut s = board(json!({ "def": ID, "radiant": true }), "vg-080-3-r1", json!([PAWN]));
            let exiled = s.state().players.p2.exile[0].id.clone();
            s.play(ID, json!({ "modes": [MODES[1]] }));
            s.answer(pick::id(&exiled));
            let copy = s.hand(P1).into_iter().find(|card| card.def_id == PAWN).expect("a copy in its hand");
            assert!(copy.radiant);
            assert_eq!(s.state().players.p2.exile[0].id, exiled, "the pick stays in exile");
        }

        #[test]
        fn the_chosen_armor_is_gained() {
            let mut s = radiant_board("vg-080-3-r2");
            s.play(ID, json!({ "modes": [MODES[2]] }));
            r5865312_armor_survives_a_hit(&mut s);
        }

        #[test]
        fn a_card_from_anywhere_is_added() {
            let mut s = radiant_board("vg-080-3-r3");
            s.play(ID, json!({ "modes": [MODES[3]] }));
            assert_eq!(s.hand(P1).len(), 2);
        }
    }
}
