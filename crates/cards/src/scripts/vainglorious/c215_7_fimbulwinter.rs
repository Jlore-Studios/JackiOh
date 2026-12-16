//! SPEC §8.16 VG #215.7 Fimbulwinter (R384, R64, R129, R7767008, R7781014).
//! Two Activates, each once a turn (R384). The first summons VG #59 Frostburn into its controller's backrow
//! and {giants} VG #215.6 Hrimthurrs into their unit row, each into R64's zone, none with no zone (R129); the
//! Radiant face's Frostburn is Radiant. The second transforms {cards} cards drawn at random from the
//! opponent's hand into VG #215.5 Permafrost, then casts VG #215.4 Coldsnap for the opponent, theirs with its
//! choices (E10, R7767008), Radiant on the Radiant face (R7781014).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-215-7";

const FROSTBURN: &str = "vainglorious-059";
const HRIMTHURR: &str = "vainglorious-215-6";
const PERMAFROST: &str = "vainglorious-215-5";
const COLDSNAP: &str = "vainglorious-215-4";
const USES: i32 = 1;

fn activation(id: &str, label: &str, run: Hook) -> ActivationDecl {
    ActivationDecl {
        id: id.to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![],
        modes: vec![],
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

/// R7781014: the cards drawn first, then the Coldsnap cast for the opponent.
fn long_winter(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    let hand: Vec<String> = ctx.state.players[opponent_of(ctx.controller)]
        .hand
        .iter()
        .map(|card| card.id.clone())
        .collect();
    let count = usize::try_from(param(&*ctx, "cards")).unwrap_or_default();
    let mut effects: Vec<Effect> = ctx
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
        .collect();
    effects.push(cast_new(CastNewArgs {
        def: CastNewDef::Def(CastDef {
            def_id: COLDSNAP.to_string(),
            radiant: Some(radiant),
        }),
        radiant: None,
        how: CastHow {
            caster: Some(PlayerSpec::Enemy),
            ..CastHow::default()
        },
    }));
    effects
}

fn face(radiant: bool) -> Script {
    Script {
        activations: vec![
            activation(
                "summon",
                "Summon a Frostburn and Hrimthurrs",
                hook(move |ctx| summon_winter(ctx, radiant)),
            ),
            activation(
                "long-winter",
                "Turn enemy hand cards into Permafrost and cast Coldsnap for your opponent",
                hook(move |ctx| long_winter(ctx, radiant)),
            ),
        ],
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
        s.activate(ID, json!({ "ability": "long-winter" }));
        s.expect_refused(|s| s.activate(ID, json!({ "ability": "long-winter" })));
    }

    #[test]
    fn r7781014_base_one_enemy_card_becomes_permafrost_and_the_enemy_casts_coldsnap() {
        let mut s = winter(false, json!([FILLER, FILLER, FILLER]));
        s.activate(ID, json!({ "ability": "long-winter" }));
        let frost = s.hand(P2).iter().filter(|card| card.def_id == PERMAFROST).count();
        assert_eq!(frost, 1);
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
