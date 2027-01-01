//! R10742016 (Meditative #40): Feng Shui sets its player's hand in a good order.

use crate::script::Effect;

/// The running card's controller's hand (`subsystems::feng_shui::align_hand`).
pub fn align_elements() -> Effect {
    Effect::new("alignElements", |ctx| {
        let player = ctx.controller;
        crate::subsystems::feng_shui::align_hand(ctx.state, player);
    })
}
