//! What a card that ignores size is worth to a bot (R9966001): a share of the best Unit an enemy has by this round,
//! and in one fight most to the seat that is behind.

use jackioh_engine::wire::Keyword;

use super::super::view::BgCardView;
use super::Bot;
use super::worth::{keyword_worth, percent};
use crate::config::{
    BG_BOT_BEHIND, BG_BOT_CLOSE, BG_BOT_GIANT, BG_BOT_LEADS_SMALL_FROM, BG_BOT_POISON, BG_BOT_STAT,
    BG_BOT_STAY,
};

impl Bot<'_> {
    /// The best Unit an enemy is expected to field this round.
    fn giant(&self) -> i32 {
        let at = (self.view.round.max(1) as usize - 1).min(BG_BOT_GIANT.len() - 1);
        BG_BOT_GIANT[at] * BG_BOT_STAT
    }

    /// What a Unit with this `trick` takes with it.
    pub(super) fn trick(&self, trick: i32) -> i32 {
        percent(self.giant(), trick)
    }

    /// The same of a Trap or a spell for the next combat, which has one fight to do it in: at least the `flat` worth
    /// of one that is no trick.
    pub(super) fn trick_once(&self, trick: i32, flat: i32) -> i32 {
        let worth = flat.max(self.trick(trick) / BG_BOT_STAY);
        match self.ahead() {
            ahead if ahead > BG_BOT_CLOSE => worth / 3,
            ahead if ahead < -BG_BOT_CLOSE => percent(worth, BG_BOT_BEHIND),
            _ => worth,
        }
    }

    /// A keyword on a Unit of so much Attack: a Poisonous one, what it destroys beyond what that Attack would have.
    pub(super) fn keyword(&self, keyword: &Keyword, attack: i32) -> i32 {
        let flat = keyword_worth(keyword, attack);
        match keyword {
            Keyword::Poisonous => flat.max(self.trick(BG_BOT_POISON) - attack * BG_BOT_STAT),
            _ => flat,
        }
    }

    /// The Unit a seat that is ahead sends first, for a Trap or a small Poisonous one to be spent on: its smallest.
    pub(super) fn bait(&self, units: &[&BgCardView]) -> Option<usize> {
        if self.strength < BG_BOT_LEADS_SMALL_FROM || self.ahead() <= 0 {
            return None;
        }
        (0..units.len()).min_by_key(|at| units[*at].attack + units[*at].health)
    }
}
