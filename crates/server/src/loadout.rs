//! The loadout each seat of a match wears (SPEC §14.2; R1834002, R1834003): what an opponent, a watcher
//! and a replay's viewer are shown of a player's cosmetics. Cosmetic only: nothing here enters
//! `PlayerView`, an action, the log, a replay hash or a game record, and the engine never reads it
//! (CLAUDE.md rule 7).
//!
//! Every decision is `jackioh-shared`'s (`loadout`): what a seat wears when its match starts
//! ([`SeatPicks::freeze`], R1834002), the stamps its cards wear (R3013002), and which of its cards' own
//! picks a receiver is sent, and when (R1834003). This file keeps the store: it reads a seat's picks off
//! the ledger, the settings row and the proficiency rows ([`read_seat_picks`]).

pub use jackioh_shared::deck::DeckSlots;
pub use jackioh_shared::loadout::{
    AUGMENTS_KEY, AccountPicks, AccountSettings, CARD_SLOT_KINDS, CARDS_GROUP, COSMETICS_GROUP, CardStamp,
    DECK_SLOT_KINDS, EMOTE_HAND_KEYS, EMOTES_GROUP, FACE_SLOT_KINDS, FAVORITE_KINDS, FULL_ART_SETTING,
    Loadout, STARSHIP_SLOT_KINDS, SeatCards, SeatLoadout, SeatPicks, account_pick_kinds, cards_due,
    freeze_loadout, freeze_stamps, setting_key, shown_defs, worn_stamps,
};

use std::collections::BTreeMap;

use std::collections::HashMap;

use crate::db::store::{BotRow, PlayerSettingValue, PlayerSettingsRow, SavedDeck, StoreResult, Tx};

pub trait DeckSlotsExt {
    fn of_deck(deck: &SavedDeck) -> Option<DeckSlots>;
}

impl DeckSlotsExt for DeckSlots {
    fn of_deck(deck: &SavedDeck) -> Option<DeckSlots> {
        let slots = DeckSlots {
            table: deck.table_cosmetic.clone(),
            field: deck.field_cosmetic.clone(),
            card_back: deck.card_back_cosmetic.clone(),
        };
        (slots != DeckSlots::default()).then_some(slots)
    }
}

pub trait AccountPicksExt {
    fn of_row(row: Option<&PlayerSettingsRow>) -> AccountPicks;
}

impl AccountPicksExt for AccountPicks {
    fn of_row(row: Option<&PlayerSettingsRow>) -> AccountPicks {
        AccountPicks::of_settings(row.map(settings_of).as_ref())
    }
}

/// The row's `cosmetics` and `emotes` text values and `cards` Full-art switch as the plain record
/// `AccountPicks::of_settings` reads (R633).
fn settings_of(row: &PlayerSettingsRow) -> AccountSettings {
    let texts = |id: &str| -> BTreeMap<String, String> {
        row.groups
            .get(id)
            .map(|group| {
                group
                    .values
                    .iter()
                    .filter_map(|(key, value)| match value {
                        PlayerSettingValue::Text(id) => Some((key.clone(), id.clone())),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let full_art = match row
        .groups
        .get(CARDS_GROUP)
        .and_then(|group| group.values.get(FULL_ART_SETTING))
    {
        Some(PlayerSettingValue::Bool(on)) => Some(*on),
        _ => None,
    };
    AccountSettings {
        cosmetics: texts(COSMETICS_GROUP),
        full_art,
        // R10041001
        emotes: texts(EMOTES_GROUP),
        favorites: row.favorites.clone(),
    }
}

/// The picks of `profile_id`'s seat in the caller's transaction: `bot`'s own when the seat is a ladder
/// bot's (none before it drew any, R1834005), else the account's ledger, settings and card picks (R3013002:
/// and the stamps its proficiency rows wear). It freezes through [`SeatPicks::freeze`], a bot's as a
/// person's (R1834002).
pub async fn read_seat_picks(
    t: &mut Tx<'_>,
    profile_id: &str,
    bot: Option<&BotRow>,
) -> StoreResult<SeatPicks> {
    if let Some(bot) = bot {
        return Ok(bot_picks(bot));
    }
    let owned = t.economy_cosmetics_get(profile_id).await?;
    let settings = t.player_settings_get(profile_id).await?;
    let cards = t.economy_card_picks_get(profile_id).await?;
    let proficiency = t.economy_card_proficiency_get(profile_id).await?;
    Ok(SeatPicks {
        owned,
        account: AccountPicks::of_row(settings.as_ref()),
        cards,
        stamps: worn_stamps(&proficiency),
    })
}

/// R1834005: what a ladder bot owns and wears: none before it drew any.
fn bot_picks(bot: &BotRow) -> SeatPicks {
    bot.cosmetics
        .as_ref()
        .map(|cosmetics| SeatPicks {
            owned: cosmetics.wardrobe.clone(),
            account: cosmetics.account.clone(),
            cards: cosmetics.cards.clone(),
            stamps: Vec::new(),
        })
        .unwrap_or_default()
}

/// R9962000: what each of a lobby's `people` and ladder `bots` wears for the whole game, by profile, a bot as a
/// person. `cards` is every card a seat may come to hold, and `seed` the game's, which draws each one's
/// favorites (R10043000) by profile, not by seat: a lobby seats people as they come.
pub async fn freeze_lobby(
    t: &mut Tx<'_>,
    people: &[String],
    bots: &[String],
    cards: &[String],
    seed: &str,
) -> StoreResult<HashMap<String, Loadout>> {
    let mut picks: HashMap<String, SeatPicks> = HashMap::new();
    let wardrobes = t.economy_wardrobes_get(people, cards).await?;
    for (id, held) in people.iter().zip(wardrobes) {
        let account = AccountPicks::of_row(held.settings.as_ref());
        let seat = SeatPicks {
            owned: held.owned,
            account,
            cards: held.cards,
            stamps: Vec::new(),
        };
        picks.insert(id.clone(), seat);
    }
    for bot in t.bots_get_many(bots).await? {
        picks.insert(bot.profile_id.clone(), bot_picks(&bot));
    }
    Ok(picks
        .into_iter()
        .map(|(id, picks)| {
            let worn = picks.draw(seed, &id).freeze(None, cards);
            (id, worn)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cosmetics::CosmeticKind;

    #[test]
    fn r1834002_the_settings_row_reads_the_cosmetics_group_and_the_full_art_switch() {
        use crate::db::store::PlayerSettingsGroup;
        use indexmap::IndexMap;
        let group = |values: &[(&str, PlayerSettingValue)]| PlayerSettingsGroup {
            at: 1,
            values: values
                .iter()
                .map(|(key, value)| ((*key).to_owned(), value.clone()))
                .collect(),
        };
        let mut groups = IndexMap::new();
        groups.insert(
            COSMETICS_GROUP.to_owned(),
            group(&[
                ("foil", PlayerSettingValue::Text("foil-starter".to_owned())),
                (
                    "cardBack",
                    PlayerSettingValue::Text("card-back-starter".to_owned()),
                ),
                ("border", PlayerSettingValue::Bool(true)),
            ]),
        );
        groups.insert(
            CARDS_GROUP.to_owned(),
            group(&[(FULL_ART_SETTING, PlayerSettingValue::Bool(false))]),
        );
        let row = PlayerSettingsRow {
            profile_id: "p".to_owned(),
            groups,
            favorites: BTreeMap::new(),
        };
        let picks = AccountPicks::of_row(Some(&row));
        assert_eq!(picks.get(CosmeticKind::Foil), Some("foil-starter"));
        assert_eq!(picks.get(CosmeticKind::CardBack), Some("card-back-starter"));
        assert_eq!(picks.get(CosmeticKind::Border), None);
        assert_eq!(picks.get(CosmeticKind::Table), None);
        assert!(!picks.full_art);
        assert_eq!(AccountPicks::of_row(None), AccountPicks::default());
    }
}
