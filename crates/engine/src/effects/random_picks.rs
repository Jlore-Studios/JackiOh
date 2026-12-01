//! Random picks of existing cards (Classic #90 In Too Deep, SPEC §8.6 row 90; R60): a hook may not roll,
//! since `ctx.rng` advances `rngCursor`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::draw::add_to_hand as put_in_hand;
use crate::prelude::json_as;
use crate::script::{Effect, EffectContext};
use crate::state::CardInstance;
use crate::zones::active_units_of;

use super::buff::buff;
use super::targets::{BoardScope, PlayerSpec, ScopeSide, cards_in_scope, player_of};
use crate::wire::Row;

/// The "random enemy permanent" pool (#4763): the opponent's permanents via `cards_in_scope`, in R68 order:
/// pile tops (R13), carried and standing Units (R446, R1081000), the backrow. Passes Dormant cards
/// (R4322000), Spell-immune ones for a Spell (R4424000), those across a slash (R3554003). Draw distinct cards
/// (R60); empty draws nothing (R129).
pub fn enemy_permanent_pool(ctx: &EffectContext<'_>) -> Vec<CardInstance> {
    let scope = BoardScope {
        side: Some(ScopeSide::Enemy),
        rows: Some(vec![Row::Units, Row::Backrow]),
        ..BoardScope::default()
    };
    cards_in_scope(ctx, &scope)
}

/// `buffRandomUnit`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct BuffRandomUnitArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<i32>,
}

/// One Unit on that side (R13) gets a layer-4 buff (§10.4); none draws nothing (R129).
pub fn buff_random_unit(args: BuffRandomUnitArgs) -> Effect {
    Effect::new("buffRandomUnit", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let units: Vec<CardInstance> = active_units_of(ctx.state, player).into_iter().cloned().collect();
        if units.is_empty() {
            return;
        }
        let Some(unit) = ctx.rng.pick(&units).cloned() else {
            return;
        };
        // `buff`'s argument, only the halves given.
        let mut literal = Map::new();
        literal.insert(
            "target".into(),
            json!({ "of": "instance", "instanceId": unit.id }),
        );
        if let Some(attack) = args.attack {
            literal.insert("attack".into(), json!(attack));
        }
        if let Some(health) = args.health {
            literal.insert("health".into(), json!(health));
        }
        (buff(json_as(Value::Object(literal))).apply)(ctx);
    })
}

/// `returnRandomFromGraveyard`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ReturnRandomFromGraveyardArgs {
    pub count: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R60, drawn before any moves, so a card a full hand burns back (§2.4, R4) is not picked again.
pub fn return_random_from_graveyard(args: ReturnRandomFromGraveyardArgs) -> Effect {
    Effect::new("returnRandomFromGraveyard", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let graveyard: Vec<CardInstance> = ctx.state.players[player].graveyard.clone();
        let count = args.count.max(0) as usize;
        if count == 0 || graveyard.is_empty() {
            return;
        }
        let picked: Vec<CardInstance> = ctx.rng.shuffle(&graveyard).into_iter().take(count).collect();
        for mut card in picked {
            put_in_hand(ctx, &mut card);
        }
    })
}
