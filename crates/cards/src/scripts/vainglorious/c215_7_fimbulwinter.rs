//! SPEC §8.16 VG #215.7 Fimbulwinter (R384, R64, R129, R7767008, R7781014, R9686010, R767000).
//! The second Activate's Coldsnap is `cast_new` with `CastHow.caster` the enemy. Its base face chooses
//! the Permafrost or the Coldsnap (R81), the Radiant one does both; before #9686 both faces did
//! (`script_before_9686`).

use jackioh_engine::prelude::*;
use jackioh_engine::query::zone_cards;
use jackioh_engine::zones::OffFieldZone;

pub const ID: &str = "vainglorious-215-7";

const FROSTBURN: &str = "vainglorious-059";
const HRIMTHURR: &str = "vainglorious-215-6";
const PERMAFROST: &str = "vainglorious-215-5";
const COLDSNAP: &str = "vainglorious-215-4";
const USES: i32 = 1;
const PERMAFROST_MODE: &str = "Permafrost";
const COLDSNAP_MODE: &str = "Coldsnap";

fn activation(id: &str, label: &str, modes: Vec<ModeDecl>, run: Hook) -> ActivationDecl {
    ActivationDecl {
        id: id.to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![],
        modes,
        can_activate: None,
        has: None,
        run,
    }
}

fn summon_winter(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    let mut effects = vec![summon(SummonArgs {
        def_id: Some(FROSTBURN.to_string()),
        radiant: Some(radiant),
        ..SummonArgs::default()
    })];
    effects.extend((0..param(&*ctx, "giants")).map(|_| {
        summon(SummonArgs {
            def_id: Some(HRIMTHURR.to_string()),
            ..SummonArgs::default()
        })
    }));
    effects
}

/// Transforms the hand's random cards.
fn permafrost(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let hand: Vec<String> = zone_cards(ctx.state, opponent_of(ctx.controller), OffFieldZone::Hand)
        .iter()
        .map(|card| card.id.clone())
        .collect();
    let count = usize::try_from(param(&*ctx, "cards")).unwrap_or_default();
    ctx
        .rng
        .shuffle(&hand)
        .into_iter()
        .take(count)
        .map(|id| {
            transform(TransformArgs {
                target: TransformTarget {
                    target: None,
                    instance_id: Some(id),
                },
                def_id: PERMAFROST.to_string(),
                radiant: None,
                cost_override: None,
                chinese: None,
            })
        })
        .collect()
}

fn coldsnap(radiant: bool) -> Effect {
    cast_new(CastNewArgs {
        def: CastNewDef::Def(CastDef {
            def_id: COLDSNAP.to_string(),
            radiant: Some(radiant),
        }),
        radiant: None,
        how: CastHow {
            caster: Some(PlayerSpec::Enemy),
            ..CastHow::default()
        },
    })
}

fn long_winter(ctx: &mut EffectContext<'_>, radiant: bool, chooses: bool) -> Vec<Effect> {
    let chosen = ctx.modes.first().cloned();
    let does = |mode: &str| !chooses || chosen.as_deref() == Some(mode);
    let mut effects = if does(PERMAFROST_MODE) { permafrost(ctx) } else { Vec::new() };
    if does(COLDSNAP_MODE) {
        effects.push(coldsnap(radiant));
    }
    effects
}

fn either() -> Vec<ModeDecl> {
    vec![ModeDecl {
        kind: PromptKind::Mode,
        options: vec![PERMAFROST_MODE.to_string(), COLDSNAP_MODE.to_string()],
    }]
}

fn face(radiant: bool, chooses: bool) -> Script {
    Script {
        activations: vec![
            activation(
                "summon",
                "Summon a Frostburn and Hrimthurrs",
                Vec::new(),
                hook(move |ctx| summon_winter(ctx, radiant)),
            ),
            activation(
                "long-winter",
                if chooses {
                    "Turn enemy hand cards into Permafrost, or cast Coldsnap for your opponent"
                } else {
                    "Turn enemy hand cards into Permafrost and cast Coldsnap for your opponent"
                },
                if chooses { either() } else { Vec::new() },
                hook(move |ctx| long_winter(ctx, radiant, chooses)),
            ),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, false),
    }
}

pub fn script_before_9686() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 3/3";

    fn winter(radiant: bool, enemy_hand: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "hand": [FILLER],
                "library": filler(6),
            },
            "p2": { "hand": enemy_hand, "field": [BODY], "library": filler(6) },
        }))
    }

    fn mine(s: &Scenario, def_id: &str) -> Vec<CardInstance> {
        (1..=UNIT_ZONES)
            .flat_map(|lane| [s.unit(P1, lane), s.backrow(P1, lane)])
            .flatten()
            .filter(|card| card.def_id == def_id)
            .collect()
    }

    #[test]
    fn r64_base_it_summons_a_frostburn_and_one_hrimthurr() {
        let mut s = winter(false, json!([FILLER]));
        s.activate(ID, json!({ "ability": "summon" }));
        let burns = mine(&s, FROSTBURN);
        assert_eq!(burns.len(), 1);
        assert!(!burns[0].radiant);
        assert_eq!(mine(&s, HRIMTHURR).len(), 1);
    }

    #[test]
    fn r64_radiant_a_radiant_frostburn_and_two_hrimthurrs() {
        let mut s = winter(true, json!([FILLER]));
        s.activate(ID, json!({ "ability": "summon" }));
        assert!(mine(&s, FROSTBURN).iter().all(|card| card.radiant));
        assert_eq!(mine(&s, HRIMTHURR).len(), 2);
    }

    #[test]
    fn r384_each_activate_once_a_turn() {
        let mut s = winter(false, json!([FILLER, FILLER]));
        s.activate(ID, json!({ "ability": "summon" }));
        s.expect_refused(|s| s.activate(ID, json!({ "ability": "summon" })));
        s.activate(ID, json!({ "ability": "long-winter", "modes": [COLDSNAP_MODE] }));
        s.expect_refused(|s| s.activate(ID, json!({ "ability": "long-winter", "modes": [PERMAFROST_MODE] })));
    }

    fn frost_in(s: &Scenario) -> usize {
        s.hand(P2).iter().filter(|card| card.def_id == PERMAFROST).count()
    }

    #[test]
    fn r9686010_base_permafrost_turns_two_cards_and_casts_no_coldsnap() {
        let mut s = winter(false, json!([FILLER, FILLER, FILLER]));
        s.activate(ID, json!({ "ability": "long-winter", "modes": [PERMAFROST_MODE] }));
        assert_eq!(frost_in(&s), 2);
        assert!(s.unit(P2, 1).expect("p2's unit").frozen.is_none());
    }

    #[test]
    fn r9686010_base_needs_a_choice_and_the_radiant_face_takes_none() {
        let mut s = winter(false, json!([FILLER, FILLER, FILLER]));
        s.expect_refused(|s| s.activate(ID, json!({ "ability": "long-winter" })));
        let mut s = winter(true, json!([FILLER, FILLER, FILLER]));
        s.expect_refused(|s| s.activate(ID, json!({ "ability": "long-winter", "modes": [COLDSNAP_MODE] })));
    }

    /// R767000: before #9686 the base face did both.
    #[test]
    fn r7781014_an_older_games_base_face_does_both() {
        crate::under_kept(ID, script_before_9686(), || {
            let mut s = winter(false, json!([FILLER, FILLER, FILLER]));
            s.activate(ID, json!({ "ability": "long-winter" }));
            assert!(frost_in(&s) > 0);
            assert!(s.unit(P2, 1).expect("p2's unit").frozen.is_some());
        });
    }

    #[test]
    fn r7781014_r9686010_base_coldsnap_is_the_enemys_and_turns_no_card() {
        let mut s = winter(false, json!([FILLER, FILLER, FILLER]));
        s.activate(ID, json!({ "ability": "long-winter", "modes": [COLDSNAP_MODE] }));
        assert_eq!(frost_in(&s), 0);
        let body = s.unit(P2, 1).expect("p2's unit");
        assert!(
            body.frozen.is_some(),
            "the opponent's Coldsnap freezes the opponent's Units"
        );
        assert_eq!(body.brittle.map(|b| b.count), Some(2));
    }

    #[test]
    fn r7767008_radiant_two_cards_and_a_radiant_coldsnap() {
        let mut s = winter(true, json!([FILLER, FILLER, FILLER]));
        s.activate(ID, json!({ "ability": "long-winter" }));
        assert_eq!(
            s.hand(P2).iter().filter(|card| card.def_id == PERMAFROST).count(),
            2
        );
        assert_eq!(
            s.unit(P2, 1).expect("p2's unit").brittle.map(|b| b.count),
            Some(1),
            "a Radiant Coldsnap"
        );
    }
}
