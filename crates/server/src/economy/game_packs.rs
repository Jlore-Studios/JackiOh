//! VG #98 ICE's "You keep them if you win the game" (#7769; R7769025, R7769026): after a ranked game between
//! two people, the winner is granted the cards of the packs they opened in it, as a pack opening grants its
//! slots (`jackioh_shared::economy::open::credit_game_packs`), in the result's transaction
//! (`api/results.rs`). A game with a bot in it, a ladder bot's seat or one a bot token drove, grants neither
//! side any. The packs are what the engine recorded on the winner's seat (R7769024): nothing is
//! re-rolled, no pack is spent, and the account's pity counters are neither read nor moved (R7769026).

use jackioh_engine::card_pack::OpenedPack;
use jackioh_shared::economy::open::{GamePackCredit, GameSlot, PackRecords, credit_game_packs};

use crate::api::collection::owned_in;
use crate::db::store::{StoreError, StoreResult, Tx};
use crate::economy::grants::{Writing, counters_of, store_refusal, write_grants};
use crate::economy::quests::fresh_seed;

/// R7769025: the slots of `packs`, in pack and slot order, as the credit reads them.
pub fn game_slots(packs: &[OpenedPack]) -> Vec<GameSlot> {
    packs
        .iter()
        .flat_map(|pack| pack.slots.iter())
        .map(|slot| GameSlot {
            card_id: slot.def_id.clone(),
            rarity: slot.rarity,
        })
        .collect()
}

/// R7769025: grants `profile_id` the cards of `packs` from `match_id`, in the caller's transaction, under the
/// account lock it holds: their collection, cosmetics and bars read now, the credit's grants written with its
/// log as their `ref`. `None`, writing nothing, with no slot.
pub async fn grant_game_packs(
    tx: &mut Tx<'_>,
    profile_id: &str,
    match_id: &str,
    packs: &[OpenedPack],
    at: i64,
) -> StoreResult<Option<GamePackCredit>> {
    let known = game_slots(packs);
    if known.is_empty() {
        return Ok(None);
    }
    let records = PackRecords {
        held: 0,
        owned: owned_in(tx, profile_id).await?,
        cosmetics: tx.economy_cosmetics_get(profile_id).await?,
        counters: counters_of(&tx.economy_counters_get(profile_id).await?),
    };
    let registry =
        crate::cosmetics::shipped().map_err(|error| StoreError::Other(format!("cosmetics.json: {error}")))?;
    let Some(credit) = credit_game_packs(&records, &registry, match_id, &known, &fresh_seed()) else {
        return Ok(None);
    };
    let reference = serde_json::to_string(&credit.log).ok();
    let writing = Writing {
        profile_id,
        reference: &reference,
        dev: false,
        at,
    };
    write_grants(tx, &writing, &credit.grants, store_refusal).await?;
    Ok(Some(credit))
}
