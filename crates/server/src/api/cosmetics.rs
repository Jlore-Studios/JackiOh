//! The cosmetics an account owns (SPEC §14.2, SPEC §11 R1313000): read-only, only the caller's own, keyed on
//! the verified token's profile, never on a request field. The client reads it for what its own copies may
//! wear (R1655000). Another player's ownership never travels here: it reaches a client only as the loadout
//! the server froze for their seat (R1834002, R1834003; CLAUDE.md rule 7).

use std::sync::Arc;

use crate::api::collection::caller_profile;
use crate::api::http::{ApiResult, Req, ok_of};
use crate::app::App;

/// `GET /api/cosmetics` (`AuthLevel::Active`): `{ cards: [{ cardId, cosmeticId }], account: [id] }`. The
/// starter cosmetics, owned by every account, have no row and are not listed.
pub async fn get_owned_cosmetics(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let owned = tx.economy_cosmetics_get(&profile.id).await?;
    tx.commit().await?;
    ok_of(&owned)
}
