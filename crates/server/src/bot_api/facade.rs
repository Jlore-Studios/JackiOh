//! `/api/bot/v1`: a token's routes (§9.14). Each is `AuthLevel::Bot(scope)`, runs the person's routes'
//! own validators and writes, and answers its own `jackioh_shared::bot_api` type. A spend needs an
//! `Idempotency-Key` (R2124000), kept under the facade's own route.

use std::sync::Arc;

use jackioh_shared::bot_api::{
    BotApiCardCount, BotApiCollection, BotApiDeck, BotApiDecks, BotApiMe, BotApiOpenedPack, BotApiPackCount,
    BotApiQuests, BotApiTrio, BotApiTrios, BotApiWallet,
};

use crate::api::collection::caller_profile;
use crate::api::crypto::SystemIds;
use crate::api::decks::{DeckView, TrioView, deck_view, path_id_of, save_deck, save_trio, trio_view};
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bad_request, json, ok_of};
use crate::app::App;
use crate::economy::idempotency::{RequestKey, Spent};
use crate::economy::packs::{OpenedPack, open_pack_once, pack_of, unopened_counts};

const PACKS_OPEN_ROUTE: &str = "/api/bot/v1/packs/open";
const QUEST_REPLACE_ROUTE: &str = "/api/bot/v1/quests/:questId/replace";

fn required(request: Option<RequestKey>) -> Result<RequestKey, ApiError> {
    request.ok_or_else(|| bad_request("this route needs an Idempotency-Key header"))
}

fn bot_deck(deck: DeckView) -> BotApiDeck {
    BotApiDeck {
        id: deck.id,
        name: deck.name,
        cards: deck.cards,
        portrait: deck.portrait,
        table_cosmetic: deck.table_cosmetic,
        field_cosmetic: deck.field_cosmetic,
        card_back_cosmetic: deck.card_back_cosmetic,
        catalog_version: deck.catalog_version,
        created_at: deck.created_at,
        updated_at: deck.updated_at,
    }
}

fn bot_trio(trio: TrioView) -> BotApiTrio {
    BotApiTrio {
        id: trio.id,
        name: trio.name,
        deck_ids: trio.deck_ids,
        created_at: trio.created_at,
        updated_at: trio.updated_at,
    }
}

/// `GET /api/bot/v1/me` (`account:read`): the account, the token's scopes and its standing, an ended
/// suspension lapsed first as `/standing` reads it (R7860012, R7860020).
pub async fn get_me(app: &Arc<App>, req: Req) -> ApiResult {
    let (caller, token_id) = super::route_caller(&req)?;
    super::conduct::admission(app, token_id, crate::app::now_ms()).await?;
    let mut tx = app.db.begin(Some(&caller.profile.id)).await?;
    let token = tx
        .bot_tokens_list(&caller.profile.id)
        .await?
        .into_iter()
        .find(|token| token.id == token_id);
    tx.commit().await?;
    let token = token.ok_or_else(super::token_refused)?;
    ok_of(&BotApiMe {
        profile_id: caller.profile.id.clone(),
        username: caller.profile.username(),
        token_id: token.id,
        token_name: token.name,
        scopes: token.scopes,
        standing: token.standing,
        expires_at: token.expires_at,
    })
}

/// `GET /api/bot/v1/collection` (`account:read`).
pub async fn get_collection(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let mut entries = tx.collection_get(&profile.id).await?;
    tx.commit().await?;
    entries.retain(|entry| entry.quantity > 0);
    entries.sort_by(|a, b| a.card_id.cmp(&b.card_id));
    ok_of(&BotApiCollection {
        catalog_version: app.catalog.version.clone(),
        cards: entries
            .into_iter()
            .map(|entry| BotApiCardCount {
                card_id: entry.card_id,
                quantity: entry.quantity,
            })
            .collect(),
    })
}

/// `GET /api/bot/v1/wallet` (`account:read`).
pub async fn get_wallet(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let jlore = tx.economy_jlore_get(&profile.id).await?;
    let inventory = tx.economy_inventory_get(&profile.id).await?;
    tx.commit().await?;
    ok_of(&BotApiWallet {
        jlore,
        unopened: unopened_counts(&inventory)
            .into_iter()
            .map(|(pack, count)| BotApiPackCount {
                pack: pack.to_string(),
                count,
            })
            .collect(),
    })
}

/// `GET /api/bot/v1/quests` (`account:read`): `GET /api/quests`' answer, held to its type.
pub async fn get_quests(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let answer = crate::api::quests::quests_now(app, &profile.id).await?;
    ok_of(&serde_json::from_value::<BotApiQuests>(answer)?)
}

/// `GET /api/bot/v1/decks` (`account:read`).
pub async fn get_decks(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let decks = tx.decks_list(&profile.id).await?;
    tx.commit().await?;
    ok_of(&BotApiDecks {
        catalog_version: app.catalog.version.clone(),
        decks: decks.iter().map(|deck| bot_deck(deck_view(deck))).collect(),
    })
}

/// `PUT /api/bot/v1/decks/:id` (`decks:write`): `PUT /api/decks/:id`'s save and validator.
pub async fn put_deck(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let id = path_id_of(req.params.get("id"), "deck")?;
    let deck = save_deck(app, &profile.id, &id, &req.body).await?;
    ok_of(&bot_deck(deck))
}

/// `GET /api/bot/v1/trios` (`account:read`).
pub async fn get_trios(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let trios = tx.trios_list(&profile.id).await?;
    tx.commit().await?;
    ok_of(&BotApiTrios {
        trios: trios.iter().map(|trio| bot_trio(trio_view(trio))).collect(),
    })
}

/// `PUT /api/bot/v1/trios/:id` (`decks:write`): `PUT /api/trios/:id`'s save and validator.
pub async fn put_trio(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let id = path_id_of(req.params.get("id"), "trio")?;
    let trio = save_trio(app, &profile.id, &id, &req.body).await?;
    ok_of(&bot_trio(trio))
}

/// `POST /api/bot/v1/packs/open` (`economy:write`): `{ pack }`, as `POST /api/packs/open`.
pub async fn post_open_pack(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let pack = pack_of(&req.body)?;
    let request = required(RequestKey::of(app, &req, PACKS_OPEN_ROUTE)?)?;
    let registry = crate::cosmetics::shipped()
        .map_err(|error| ApiError::internal(format!("cosmetics.json: {error}")))?;
    let _turn = app.spends.claim(&profile.id).await?;
    let spent = open_pack_once(
        app,
        &profile.id,
        pack,
        &registry,
        &SystemIds.seed(),
        Some(&request),
    )
    .await?;
    match spent {
        Spent::Now(OpenedPack {
            pack,
            slots,
            pity,
            unopened,
            bars,
        }) => ok_of(&BotApiOpenedPack {
            pack,
            slots,
            pity,
            unopened,
            bars,
        }),
        Spent::Before { status, body } => Ok(json(status, body)),
    }
}

/// `POST /api/bot/v1/quests/:questId/replace` (`economy:write`): as `POST /api/quests/:questId/replace`.
pub async fn post_replace_quest(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    if !app.economy_live {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "Quests can't be replaced yet.",
        ));
    }
    let quest_id = req.params.get("questId").cloned().unwrap_or_default();
    let request = required(RequestKey::of_target(app, &req, QUEST_REPLACE_ROUTE, &quest_id)?)?;
    crate::api::quests::replace_keyed(app, &profile.id, &quest_id, Some(&request)).await
}
