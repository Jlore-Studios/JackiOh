//! What the Battlegrounds cards that say "for good" share (SPEC §8.18, R9965000).

use jackioh_engine::effects::{LastingTo, keep_for_good};
use jackioh_engine::prelude::*;

use crate::battlegrounds_beasts::beasts_of;
use crate::live_counts::{of_goal, on_field};

/// A tribe that cards of the mode grow in a combat, named as `BgTribe` is.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Kin {
    Human,
    Felinor,
    Plagiarized,
    Beast,
}

/// `kin`'s Units that `player` has on the field, by lane.
fn units_of_kin(state: &GameState, player: PlayerId, kin: Kin) -> Vec<String> {
    let tagged = |tag: Tag| -> Vec<&CardInstance> {
        active_units_of(state, player)
            .into_iter()
            .filter(|unit| tags_of(state, unit).contains(&tag))
            .collect()
    };
    let units = match kin {
        Kin::Human => tagged(Tag::Human),
        Kin::Felinor => tagged(Tag::Felinor),
        Kin::Plagiarized => tagged(Tag::Plagiarized),
        Kin::Beast => beasts_of(state, player),
    };
    units.into_iter().map(|unit| unit.id.clone()).collect()
}

/// "Give your `kin` +attack/+health for good": to those that stand now, and after the combat to all of them.
pub(crate) fn for_good(ctx: &EffectContext<'_>, kin: Kin, attack: i32, health: i32) -> Vec<Effect> {
    let grown = units_of_kin(&*ctx.state, ctx.controller, kin)
        .into_iter()
        .map(|id| gains(&id, attack, health));
    let name = format!("{kin:?}");
    grown
        .chain([keep_for_good(
            LastingTo::Kin { name },
            AttackHealth { attack, health },
        )])
        .collect()
}

fn gains(id: &str, attack: i32, health: i32) -> Effect {
    let target = json!({ "of": "instance", "instanceId": id });
    buff(json_as(
        json!({ "target": target, "attack": attack, "health": health }),
    ))
}

/// "Gain +attack/+health for good", for the card itself.
pub(crate) fn gain_for_good(ctx: &EffectContext<'_>, attack: i32, health: i32) -> Vec<Effect> {
    let Some(me) = ctx.self_.as_ref() else {
        return Vec::new();
    };
    let to = LastingTo::Unit {
        instance_id: me.id.clone(),
    };
    vec![
        gains(&me.id, attack, health),
        keep_for_good(to, AttackHealth { attack, health }),
    ]
}

const TIMES: &str = "times";

/// `effects` for the first `limit` times of a stay, which is a combat unless it is Reborn.
pub(crate) fn first_times(ctx: &EffectContext<'_>, limit: i32, effects: Vec<Effect>) -> Vec<Effect> {
    let spent = recalled(ctx, TIMES).and_then(|n| n.as_i64()).unwrap_or(0);
    if spent >= i64::from(limit) {
        return Vec::new();
    }
    let mark = remember(RememberArgs {
        key: TIMES.to_string(),
        value: json!(spent + 1),
    });
    std::iter::once(mark).chain(effects).collect()
}

/// How many of them are spent, after the words that promise them (R8855000): `times` of its card, or `limit`.
pub(crate) fn first_times_preview(label: &'static str, limit: i32) -> PreviewHook {
    on_field(move |ctx| {
        let spent = ctx.self_.memory.get(TIMES).and_then(|n| n.as_i64()).unwrap_or(0);
        [of_goal(label, spent as i32, param_or(ctx, TIMES, limit))]
    })
}

/// Whether `event` is a death by this card's hand (R42).
pub(crate) fn is_my_kill(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {
    matches!((event, ctx.self_.as_ref()),
        (GameEvent::Destroyed { killer_id: Some(killer), .. }, Some(me)) if *killer == me.id)
}

/// Whether `event` is the death of a Starship Piece its controller had: a card that prints it, or one that was given
/// it, which waits off the board by then.
pub(crate) fn my_piece_died(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::Destroyed {
        def_id,
        radiant,
        controller,
        ..
    } = event
    else {
        return false;
    };
    let def = def_of(Some(&*ctx.state), def_id);
    let face = if *radiant == Some(true) {
        &def.radiant
    } else {
        &def.base
    };
    let waits = ctx.state.skirmish.as_ref().is_some_and(|skirmish| {
        let mut pieces = skirmish.starships[ctx.controller].pieces.iter();
        pieces.any(|piece| piece.def_id == *def_id)
    });
    *controller == ctx.controller && (waits || has_keyword(&face.keywords, KeywordKind::StarshipPiece))
}

#[cfg(test)]
pub(crate) mod stage {
    use crate::testing::*;
    use jackioh_engine::effects::{Lasting, LastingTo};
    use jackioh_engine::skirmish::{Skirmish, attack, refresh_attacks};

    pub(crate) const HUMAN: &str = "traininggrounds-001"; // Spikey Steven
    pub(crate) const FELINOR: &str = "core-t-felinor";
    pub(crate) const BEAST: &str = "traininggrounds-004"; // Boulder Fist Ogre

    /// A combat of these two boards, p1's turn.
    pub(crate) fn fight(ours: Value, theirs: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "field": ours, "library": crate::filler(4) },
            "p2": { "field": theirs, "library": crate::filler(4) },
        }));
        s.state_mut().skirmish = Some(Skirmish::default());
        s
    }

    /// `by`'s Unit in `from` attacks the other side's in `to`.
    pub(crate) fn strike(s: &mut Scenario, by: PlayerId, from: i32, to: i32) {
        let (attacker, target) = (s.unit_at(by, from).id, s.unit_at(by.opponent(), to).id);
        refresh_attacks(s.state_mut(), &attacker);
        attack(s.state_mut(), &attacker, &target).expect("an attack");
    }

    /// What each of p1's Units has gained, by lane.
    pub(crate) fn gained(s: &Scenario) -> Vec<(i32, i32)> {
        let units = units_of(s, P1).into_iter();
        units.map(|unit| (unit.buffs.attack, unit.buffs.health)).collect()
    }

    /// What p1 keeps of it for the tribe `name`, and nothing else for anybody.
    pub(crate) fn kept(s: &Scenario, name: &str) -> (i32, i32) {
        match lasting(s) {
            [] => (0, 0),
            [one] => {
                assert_eq!((one.player, &one.to), (P1, &LastingTo::Kin { name: name.into() }));
                (one.gained.attack, one.gained.health)
            }
            more => panic!("{more:?}"),
        }
    }

    pub(crate) fn lasting(s: &Scenario) -> &[Lasting] {
        &s.state().skirmish.as_ref().expect("a skirmish").lasting
    }
}
