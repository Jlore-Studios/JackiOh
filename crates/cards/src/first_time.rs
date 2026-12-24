//! "The first time …, …" (issue #7619, R7619000): a trigger's text that runs once a stay on the field, as
//! FvH #54 Intrepid Initiate's base face. The mark is the card's own memory, which R78's reset clears when
//! it leaves the field, so a card back afterwards answers its first time again.

use jackioh_engine::prelude::*;

/// The memory key the first answer writes.
pub const MARK: &str = "firstTime";

/// Whether this stay has answered already.
pub fn answered(ctx: &EffectContext<'_>) -> bool {
    recalled(ctx, MARK) == Some(Value::Bool(true))
}

/// `effects` behind the mark: nothing once answered, else the mark first, then `effects`.
pub fn first_time(ctx: &EffectContext<'_>, effects: Vec<Effect>) -> Vec<Effect> {
    if answered(ctx) {
        return vec![];
    }
    let mut out = vec![remember(RememberArgs {
        key: MARK.to_string(),
        value: Value::Bool(true),
    })];
    out.extend(effects);
    out
}

/// R8855000: whether this stay's first time is spent, after the words that promise it.
pub fn first_time_preview(label: &'static str) -> PreviewHook {
    crate::live_counts::on_field(move |ctx| {
        [crate::live_counts::once(
            label,
            crate::live_counts::remembers_true(ctx.self_, MARK),
        )]
    })
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const CHITON: &str = "stinkyscapeplus-092";

    /// R7619000: the first answer marks the stay, a second meets the mark, and R78's reset on leaving the
    /// field takes the mark off, so the next stay answers again.
    #[test]
    fn r7619000_the_first_time_is_once_a_stay() {
        let mut s = scenario(json!({
            "p1": { "hand": [VANILLA], "field": [CHITON], "library": crate::filler(6) },
            "p2": { "hand": [VANILLA], "field": ["stand-in (4) 1/30"], "library": crate::filler(6) },
        }));
        let chiton = s.unit_at(P1, 1);
        s.attack(&chiton, s.unit_at(P2, 1));
        assert_eq!(s.state().players.p1.jade, Some(2));
        s.end_turn();
        s.end_turn();
        s.attack(&chiton, s.unit_at(P2, 1));
        assert_eq!(
            s.state().players.p1.jade,
            Some(2),
            "the mark holds for the rest of the stay"
        );
        jackioh_engine::zones::reset_instance(s.card_mut(&chiton));
        s.end_turn();
        s.end_turn();
        s.attack(&chiton, s.unit_at(P2, 1));
        assert_eq!(s.state().players.p1.jade, Some(4), "a new stay answers again");
    }
}
