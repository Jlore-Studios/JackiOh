//! ME-JADE (docs/meditative-set.md M5): a public Jade Counter that only rises, so `JADE_BEAUTY_AT` (a Jade
//! Beauty, R64, no Cry) then `JADE_ASCEND_AT` (Beauties made Radiant, or a Radiant one) each fire once a game
//! (MD-C3, R962), even into a full row. `PlayerState.jade` starts absent (D14).

use serde::{Deserialize, Serialize};

use crate::config::{JADE_ASCEND_AT, JADE_BEAUTY_AT, JADE_BEAUTY_DEF_ID, JADE_BECOME_AT};
use crate::effects::delay::allure_arriving;
use crate::effects::radiant::{RadiantTarget, set_radiant};
use crate::effects::summon::{FillBoardArgs, SummonArgs, fill_board, summon};
use crate::effects::targets::{PlayerSpec, player_of};
use crate::resolve::{HookOptions, make_context};
use crate::script::{Effect, EngineSink};
use crate::state::find_instance;
use crate::wire::{GameEvent, Row, opponent_of};
use crate::zones::{card_at, slots_of, standing_units_of};

/// `addJade`'s argument (whose: default the controller, MD-C2).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddJadeArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R961, R962, MD-C2, MD-C3: raise a Jade Counter (public `jadeChanged`); 0 or less is a no-op.
pub fn add_jade(args: AddJadeArgs) -> Effect {
    Effect::new("addJade", move |ctx| {
        if args.amount <= 0 {
            return;
        }
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let before = ctx.sink.state.players[player].jade.unwrap_or(0);
        let after = before + args.amount;
        ctx.sink.state.players[player].jade = Some(after);
        ctx.sink
            .events
            .push(GameEvent::JadeChanged { player, value: after });
        // R7769005: Jade is a resource other than mana.
        crate::market_auras::report_gain(
            &mut ctx.sink,
            player,
            crate::wire::GainedResource::Jade,
            args.amount,
        );
        // MD-C3: 5, then 10, in one add.
        if before < JADE_BEAUTY_AT && JADE_BEAUTY_AT <= after {
            let beauty = summon(SummonArgs {
                player: args.player,
                def_id: Some(JADE_BEAUTY_DEF_ID.to_string()),
                ..SummonArgs::default()
            });
            (beauty.apply)(ctx);
        }
        if before < JADE_ASCEND_AT && JADE_ASCEND_AT <= after {
            // R1081000: a backrow Beauty too, after the unit row's.
            let beauties: Vec<String> = slots_of(player, Row::Units)
                .into_iter()
                .filter_map(|slot| card_at(ctx.sink.state, slot).cloned())
                .chain(standing_units_of(ctx.sink.state, player).into_iter().cloned())
                .filter(|card| card.def_id == JADE_BEAUTY_DEF_ID)
                .map(|card| card.id)
                .collect();
            if beauties.is_empty() {
                let beauty = summon(SummonArgs {
                    player: args.player,
                    def_id: Some(JADE_BEAUTY_DEF_ID.to_string()),
                    radiant: Some(true),
                    ..SummonArgs::default()
                });
                (beauty.apply)(ctx);
            } else {
                for instance_id in beauties {
                    let ascend = set_radiant(RadiantTarget {
                        instance_id: Some(instance_id),
                        target: None,
                    });
                    (ascend.apply)(ctx);
                }
            }
        }
        // R8190007: at 100 the player becomes a Jade Beauty (their portrait, public), then fills their unit
        // row with Radiant Jade Beauties; once a game, after 5 and 10.
        if before < JADE_BECOME_AT && JADE_BECOME_AT <= after {
            ctx.sink.state.players[player].jade_beauty = Some(true);
            let fill = fill_board(FillBoardArgs {
                def_id: JADE_BEAUTY_DEF_ID.to_string(),
                player: args.player,
                radiant: Some(true),
                stats_override: None,
                armor_override: None,
                row: None,
                side: None,
                radiant_for: None,
                chinese: None,
                brittle: None,
            });
            (fill.apply)(ctx);
        }
    })
}

/// R8190007: whether `player` has become a Jade Beauty.
pub fn is_jade_beauty(state: &crate::state::GameState, player: crate::wire::PlayerId) -> bool {
    state.players[player].jade_beauty == Some(true)
}

/// R8190007: a Unit arriving on the field under a Jade Beauty's opponent is Allured by the Jade Beauty, as
/// Jade Beauty's own Allure marks it (R963, MD-C4): stolen at the start of her next turn.
pub fn allure_on_arrival(sink: &mut EngineSink<'_>, id: &str) {
    let Some(card) = find_instance(sink.state, id) else {
        return;
    };
    let allurer = opponent_of(card.controller);
    if !is_jade_beauty(sink.state, allurer) {
        return;
    }
    let unit = card.id.clone();
    let mut ctx = make_context(
        sink,
        None,
        HookOptions {
            controller: Some(allurer),
            ..HookOptions::default()
        },
    );
    ctx.def_id = Some(JADE_BEAUTY_DEF_ID.to_string());
    allure_arriving(&mut ctx, allurer, &unit);
}
