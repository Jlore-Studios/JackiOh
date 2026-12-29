//! What a seat's view tells its screen of the rules.

use super::testing::{Lobby, entry};
use super::{BgAction, BgStep, bg_step, bg_view};

#[test]
fn r9950001_a_card_says_whether_the_tavern_takes_it_and_a_sale_agrees() {
    let mut lobby = Lobby::new("sells", 2);
    let unit = lobby.give(0, "bg-spikey-steven");
    lobby.give(0, "bg-the-coin");
    lobby.give(0, "bg-mana-well");
    lobby.field(0, "bg-spikey-steven", 1);
    let own = bg_view(&lobby.state, &lobby.content, 0).own;
    let mine: Vec<_> = own.hand.iter().chain(own.board.iter().flatten()).collect();
    assert_eq!(mine.len(), 4);
    for card in mine {
        let sale = BgStep::Act {
            seat: 0,
            action: BgAction::Sell { uid: card.uid },
        };
        let taken = bg_step(
            &lobby.state,
            &lobby.content,
            &entry(lobby.state.steps as usize, sale),
        );
        assert_eq!(card.sells, taken.is_ok(), "{:?}: {taken:?}", card.id);
    }
    assert!(own.hand.iter().any(|card| card.uid == unit && card.sells));
    assert!(
        own.shop.units.iter().all(|card| !card.sells),
        "for sale to its viewer, not by them"
    );
}
