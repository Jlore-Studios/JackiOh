//! The picks an account makes for one card of its own (SPEC §14.2, SPEC §11 R1834000, R1834001): a foil, a
//! finish, a border and which of its full arts prints (R1655000, R2655000), held on the account so the
//! server, which shows them to an opponent (R1834002), has them. Only the caller's own, keyed on the
//! verified token's profile, never on a request field.
//!
//! R8880000: every card of the catalog that is no token takes picks, the Dormant Starship among them.
//!
//! `GET /api/card-picks` answers `{ cards }` by card id. `PUT` changes one card's picks (`{ cardId, foil?,
//! finish?, border?, fullArt?, augments? }`): a key left out keeps its pick, `null` clears it. R1834001: an
//! id must be one the account owns on that card. R3015005: a card wears one level of one variant, named in
//! `fullArt` (`false`, `true`, or a `version-…` id: [`check_full_art`]), else 400 and nothing is written.
//! A retired full art's id (`full-art-…`, `animated-…`) is a 400, and so is a non-empty `augments`: they
//! are retired, and `null` or `[]` only clears what a pick held before. Every write of `fullArt` clears
//! the augments held, so a pick never names a level and an augment both.
//!
//! `POST /api/card-picks/upload` is a device's one-time upload of the picks it held before they moved to
//! the account. A card the account already holds a row for is never touched, so a newer device's pick
//! stands; an unknown id is kept (R1655000), and one that could never be worn is left out.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::api::collection::caller_profile;
use crate::api::http::{ApiError, ApiResult, Req, bad_request, now_ms, ok_of, str};
use crate::app::App;
use crate::config::PLAYER_SETTINGS_TEXT_MAX_LENGTH;
use crate::cosmetics::{
    self, ANIMATED_ART_ID_PREFIX, AUGMENT_ID_PREFIX, CosmeticKind, FULL_ART_ID_PREFIX, PickRefusal,
    VERSION_FULL_ART_ID, VERSION_ID_PREFIX, full_art_of, is_slug, level_of_pick, worn_level,
};
use crate::economy::store::{CardPicks, FullArtPick, OwnedCosmetics};
use crate::loadout::{AUGMENTS_KEY, CARD_SLOT_KINDS, FULL_ART_SETTING, setting_key};

pub(crate) fn is_playable(app: &App, card_id: &str) -> bool {
    app.catalog.card_ids.iter().any(|id| id == card_id)
        && !app.catalog.is_token(card_id)
        && !app.catalog.is_rule_made(card_id)
}

/// R8880000: whether an account may pick looks for `card_id`: a card of the catalog that is no token. Wider
/// than [`is_playable`] by the Dormant Starship, which no deck holds but whose owner's own Starship wears its
/// picks; the other rule-made cards are tokens.
fn takes_picks(app: &App, card_id: &str) -> bool {
    app.catalog.card_ids.iter().any(|id| id == card_id) && !app.catalog.is_token(card_id)
}

/// R3015005: a write of `card_id`'s level pick against the account's ledger: `false` always passes, `true`
/// when the card is a full-art card (R2655000) offered and owning Full art's first level, an id when it is
/// a level the card is offered and owns (R2725001). A retired id is no level.
fn check_full_art(card_id: &str, pick: &FullArtPick, owned: &OwnedCosmetics) -> Result<(), PickRefusal> {
    let registry = cosmetics::registry();
    let level = match pick {
        FullArtPick::On(false) => return Ok(()),
        FullArtPick::On(true) if full_art_of(registry, card_id).is_none() => {
            return Err(PickRefusal::WrongKind);
        }
        FullArtPick::On(true) => VERSION_FULL_ART_ID,
        FullArtPick::Id(id) => id,
    };
    cosmetics::check_pick(registry, owned, CosmeticKind::Version, level, Some(card_id))
}

const RETIRED_REFUSAL: &str = "that cosmetic is retired: \"fullArt\" names a level";

const AUGMENTS_REFUSAL: &str = "\"augments\" are retired: a card wears one level, named in \"fullArt\"";

fn is_augment_id(id: &str) -> bool {
    is_id_shape(id) && id.starts_with(AUGMENT_ID_PREFIX)
}

fn augments_pick_of(value: &Value) -> Option<Vec<String>> {
    let mut ids: Vec<String> = Vec::new();
    for item in value.as_array()? {
        let id = item.as_str().filter(|id| is_augment_id(id))?;
        if ids.iter().any(|held| held == id) {
            return None;
        }
        ids.push(id.to_string());
    }
    Some(ids)
}

/// A `fullArt` value as a `PUT` or an upload sends it: a boolean, or a well-shaped id, `full-art-…`
/// (R2655000), `animated-…` (R2715000) or `version-…` (R2725000).
fn full_art_pick_of(value: &Value) -> Option<FullArtPick> {
    match value {
        Value::Bool(on) => Some(FullArtPick::On(*on)),
        Value::String(id)
            if is_id_shape(id)
                && [FULL_ART_ID_PREFIX, ANIMATED_ART_ID_PREFIX, VERSION_ID_PREFIX]
                    .iter()
                    .any(|prefix| id.starts_with(prefix)) =>
        {
            Some(FullArtPick::Id(id.clone()))
        }
        _ => None,
    }
}

fn cards_answer(cards: &[CardPicks]) -> ApiResult {
    ok_of(&json!({ "cards": cards }))
}

pub async fn get_card_picks(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let cards = tx.economy_card_picks_get(&profile.id).await?;
    tx.commit().await?;
    cards_answer(&cards)
}

fn change_of<T>(
    body: &Value,
    key: &str,
    read: impl Fn(&Value) -> Option<T>,
    what: &str,
) -> Result<Option<Option<T>>, ApiError> {
    match body.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(value) => read(value)
            .map(|value| Some(Some(value)))
            .ok_or_else(|| bad_request(format!("\"{key}\" must be {what} or null"))),
    }
}

/// `PUT /api/card-picks` (`AuthLevel::Active`), in the account's economy turn (R2378000).
pub async fn put_card_pick(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let card_id = str(&req.body, "cardId")?;
    if !takes_picks(app, &card_id) {
        return Err(bad_request("\"cardId\" is not a card of the catalog"));
    }
    let mut changes = Vec::with_capacity(CARD_SLOT_KINDS.len());
    for kind in CARD_SLOT_KINDS {
        let change = change_of(
            &req.body,
            setting_key(kind),
            |value| value.as_str().map(str::to_string),
            "a cosmetic id",
        )?;
        changes.push((kind, change));
    }
    let full_art = change_of(
        &req.body,
        FULL_ART_SETTING,
        full_art_pick_of,
        "a boolean or a full-art id",
    )?;
    let augments = change_of(
        &req.body,
        AUGMENTS_KEY,
        augments_pick_of,
        "an array of augment ids",
    )?;
    if matches!(&augments, Some(Some(ids)) if !ids.is_empty()) {
        return Err(bad_request(AUGMENTS_REFUSAL));
    }
    if matches!(&full_art, Some(Some(FullArtPick::Id(id))) if !id.starts_with(VERSION_ID_PREFIX)) {
        return Err(bad_request(RETIRED_REFUSAL));
    }

    // R2378000: the account's turn first, so a burst waits here holding no connection.
    let _turn = app.spends.claim(&profile.id).await?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    // Read, changed, written back: two devices' writes take turns, so neither's change is lost.
    tx.economy_lock_account(&profile.id).await?;
    let owned = tx.economy_cosmetics_get(&profile.id).await?;
    for (kind, change) in &changes {
        if let Some(Some(id)) = change {
            cosmetics::check_pick(cosmetics::registry(), &owned, *kind, id, Some(&card_id))
                .map_err(|refusal| bad_request(refusal.message(setting_key(*kind))))?;
        }
    }
    if let Some(Some(pick)) = &full_art {
        check_full_art(&card_id, pick, &owned)
            .map_err(|refusal| bad_request(refusal.message(FULL_ART_SETTING)))?;
    }
    let held = tx.economy_card_picks_get(&profile.id).await?;
    let mut picks = held
        .into_iter()
        .find(|picks| picks.card_id == card_id)
        .unwrap_or_else(|| CardPicks {
            card_id: card_id.clone(),
            ..CardPicks::default()
        });
    for (kind, change) in changes {
        if let Some(pick) = change {
            picks.set(kind, pick);
        }
    }
    // R3015005: a level written, or the augments cleared, leaves no augment held from before.
    if let Some(pick) = full_art {
        picks.full_art = pick;
        picks.augments.clear();
    }
    if augments.is_some() {
        picks.augments.clear();
    }
    tx.economy_card_picks_put(&profile.id, &picks, now_ms()).await?;
    let cards = tx.economy_card_picks_get(&profile.id).await?;
    tx.commit().await?;
    cards_answer(&cards)
}

fn is_id_shape(id: &str) -> bool {
    is_slug(id) && id.len() <= PLAYER_SETTINGS_TEXT_MAX_LENGTH
}

/// One entry of an upload, read whole or refused: a card id and well-shaped picks (R2655000, R2725000).
fn upload_entry(entry: &Value) -> Result<CardPicks, ApiError> {
    let refused = || {
        bad_request(
            "every entry of \"cards\" must be { cardId, foil?, finish?, border?, fullArt?, augments? }",
        )
    };
    let fields: &Map<String, Value> = entry.as_object().ok_or_else(refused)?;
    let card_id = fields
        .get("cardId")
        .and_then(Value::as_str)
        .filter(|id| is_id_shape(id))
        .ok_or_else(refused)?;
    let mut picks = CardPicks {
        card_id: card_id.to_string(),
        ..CardPicks::default()
    };
    for kind in CARD_SLOT_KINDS {
        match fields.get(setting_key(kind)) {
            None | Some(Value::Null) => {}
            Some(Value::String(id)) if is_id_shape(id) => picks.set(kind, Some(id.clone())),
            Some(_) => return Err(refused()),
        }
    }
    match fields.get(FULL_ART_SETTING) {
        None | Some(Value::Null) => {}
        Some(value) => picks.full_art = Some(full_art_pick_of(value).ok_or_else(refused)?),
    }
    match fields.get(AUGMENTS_KEY) {
        None | Some(Value::Null) => {}
        Some(value) => picks.augments = augments_pick_of(value).ok_or_else(refused)?,
    }
    Ok(picks)
}

/// R1834000: what of an uploaded entry can be kept: an unknown id stays, as the device kept it; a known
/// one only where the account owns it on the card, under its kind. R3015005: a look's pick is kept as the
/// level it names ([`level_of_pick`]) or the highest below it that the card is offered and owns
/// ([`worn_level`]); a known id naming no level is dropped; no augment stays.
fn keepable(mut picks: CardPicks, owned: &OwnedCosmetics) -> CardPicks {
    let registry = cosmetics::registry();
    for kind in CARD_SLOT_KINDS {
        let Some(id) = picks.get(kind).map(str::to_string) else {
            continue;
        };
        let known = registry.iter().any(|cosmetic| cosmetic.id == id);
        if known && cosmetics::check_pick(registry, owned, kind, &id, Some(&picks.card_id)).is_err() {
            picks.set(kind, None);
        }
    }
    let card = picks.card_id.clone();
    let named = level_of_pick(registry, &card, picks.full_art.as_ref(), &picks.augments);
    picks.full_art = match named {
        Some(_) => worn_level(registry, named, |level| {
            cosmetics::check_pick(registry, owned, CosmeticKind::Version, &level.id, Some(&card)).is_ok()
        })
        .map(|level| FullArtPick::Id(level.id.clone())),
        None => picks.full_art.filter(
            |pick| !matches!(pick, FullArtPick::Id(id) if registry.iter().any(|cosmetic| cosmetic.id == *id)),
        ),
    };
    picks.augments.clear();
    picks
}

pub async fn upload_card_picks(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let Some(entries) = req.body.get("cards").and_then(Value::as_array) else {
        return Err(bad_request("\"cards\" must be a list of card picks"));
    };
    let most = app.catalog.card_ids.len();
    if entries.len() > most {
        return Err(bad_request(format!(
            "at most {most} cards' picks can be uploaded"
        )));
    }
    let uploaded = entries
        .iter()
        .map(upload_entry)
        .collect::<Result<Vec<CardPicks>, ApiError>>()?;

    // R2378000: the account's turn first, so a burst waits here holding no connection.
    let _turn = app.spends.claim(&profile.id).await?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    // Read and written under the lock `put_card_pick` takes, so a `PUT` from another device takes its turn.
    tx.economy_lock_account(&profile.id).await?;
    let owned = tx.economy_cosmetics_get(&profile.id).await?;
    let kept: Vec<CardPicks> = uploaded
        .into_iter()
        .filter(|picks| takes_picks(app, &picks.card_id))
        .map(|picks| keepable(picks, &owned))
        .collect();
    tx.economy_card_picks_upload(&profile.id, &kept, now_ms()).await?;
    let cards = tx.economy_card_picks_get(&profile.id).await?;
    tx.commit().await?;
    cards_answer(&cards)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cosmetics::CosmeticKind;
    use crate::economy::store::CardCosmetic;

    #[test]
    fn r1834000_an_upload_keeps_an_unknown_id_and_drops_one_it_cannot_wear() {
        let none = OwnedCosmetics::default();
        let picks = CardPicks {
            card_id: "core-001".to_string(),
            foil: Some("foil-from-a-newer-client".to_string()),
            finish: Some("border-standard".to_string()),
            border: Some("border-standard".to_string()),
            full_art: Some(FullArtPick::On(false)),
            augments: Vec::new(),
        };
        let kept = keepable(picks.clone(), &none);
        assert_eq!(kept.foil.as_deref(), Some("foil-from-a-newer-client"));
        assert_eq!(kept.finish, None);
        assert_eq!(kept.border.as_deref(), Some("border-standard"));
        assert_eq!(kept.full_art, Some(FullArtPick::On(false)));
        // R3015005: a full art switched on stays only where owned, or unknown here, as Full art's first
        // level.
        let full_art = cosmetics::registry()
            .iter()
            .find(|cosmetic| cosmetic.kind == CosmeticKind::FullArt)
            .expect("the registry ships a full art");
        assert_eq!(full_art.rarity, crate::cosmetics::CosmeticRarity::Epic);
        let card = full_art.card.clone().expect("a full art names its card");
        let on = CardPicks {
            card_id: card.clone(),
            full_art: Some(FullArtPick::On(true)),
            ..CardPicks::default()
        };
        assert_eq!(keepable(on.clone(), &none).full_art, None);
        let owned = OwnedCosmetics {
            cards: vec![CardCosmetic {
                card_id: card,
                cosmetic_id: full_art.id.clone(),
            }],
            account: Vec::new(),
        };
        assert_eq!(
            keepable(on, &owned).full_art,
            Some(FullArtPick::Id(crate::cosmetics::VERSION_FULL_ART_ID.to_string()))
        );
        let unknown_here = CardPicks {
            card_id: "core-999".to_string(),
            full_art: Some(FullArtPick::On(true)),
            ..CardPicks::default()
        };
        assert_eq!(
            keepable(unknown_here, &none).full_art,
            Some(FullArtPick::On(true))
        );
    }

    #[test]
    fn r2655000_an_upload_keeps_an_owned_or_unknown_full_art_id_and_drops_another_card_s_or_an_unowned_one() {
        let vanilla = |id: &str| CardPicks {
            card_id: "core-008".to_string(),
            full_art: Some(FullArtPick::Id(id.to_string())),
            ..CardPicks::default()
        };
        let owned = OwnedCosmetics {
            cards: vec![CardCosmetic {
                card_id: "core-008".to_string(),
                cosmetic_id: "full-art-mr-vanilla-signed".to_string(),
            }],
            account: Vec::new(),
        };
        let kept = |id: &str, owned: &OwnedCosmetics| keepable(vanilla(id), owned).full_art;
        let level = |id: &str| Some(FullArtPick::Id(id.to_string()));
        // R3015005: an owned one is kept as the highest level it maps to: the signed one is Full art's signed
        // level, the Legendary (its row owns it too, R3015006) Full art's animated level.
        assert_eq!(
            kept("full-art-mr-vanilla-signed", &owned),
            level(crate::cosmetics::VERSION_FULL_ART_SIGNED_ID)
        );
        assert_eq!(
            kept("full-art-mr-vanilla-animated", &owned),
            level(crate::cosmetics::VERSION_FULL_ART_ANIMATED_ID)
        );
        assert_eq!(
            kept("full-art-mr-vanilla-signed", &OwnedCosmetics::default()),
            None
        );
        assert_eq!(kept("full-art-gary-the-gambler-signed", &owned), None);
        assert_eq!(
            kept("full-art-from-a-newer-client", &OwnedCosmetics::default()),
            Some(FullArtPick::Id("full-art-from-a-newer-client".to_string()))
        );
        assert_eq!(full_art_pick_of(&json!(true)), Some(FullArtPick::On(true)));
        assert_eq!(
            full_art_pick_of(&json!("full-art-mr-vanilla-signed")),
            Some(FullArtPick::Id("full-art-mr-vanilla-signed".to_string()))
        );
        assert_eq!(full_art_pick_of(&json!("Full Art")), None);
        assert_eq!(full_art_pick_of(&json!("foil-rainbow")), None);
        assert_eq!(full_art_pick_of(&json!(1)), None);
    }

    #[test]
    fn r2715000_an_animated_art_id_is_a_full_art_pick() {
        let animated = || Some(FullArtPick::Id("animated-mr-vanilla".to_string()));
        assert_eq!(full_art_pick_of(&json!("animated-mr-vanilla")), animated());
        assert_eq!(full_art_pick_of(&json!("animated-Mr")), None);
        assert_eq!(
            full_art_pick_of(&json!(format!(
                "animated-{}",
                "a".repeat(PLAYER_SETTINGS_TEXT_MAX_LENGTH)
            ))),
            None
        );
        assert_eq!(full_art_pick_of(&json!("animated")), None);
        // R3015005: a retired id is no level, so no pick of it passes; `true` needs Full art's first level.
        let owned = OwnedCosmetics {
            cards: vec![CardCosmetic {
                card_id: "core-008".to_string(),
                cosmetic_id: "animated-mr-vanilla".to_string(),
            }],
            account: Vec::new(),
        };
        let id = FullArtPick::Id("animated-mr-vanilla".to_string());
        assert_eq!(
            check_full_art("core-008", &id, &owned),
            Err(PickRefusal::WrongKind)
        );
        assert_eq!(
            check_full_art("core-008", &FullArtPick::On(true), &owned),
            Err(PickRefusal::NotOwned)
        );
        assert_eq!(
            check_full_art("core-008", &id, &OwnedCosmetics::default()),
            Err(PickRefusal::WrongKind)
        );
        assert_eq!(
            check_full_art("core-004", &id, &owned),
            Err(PickRefusal::WrongKind)
        );
        // An upload keeps it owned, as the Default variant's animated level (R3015005), else drops it.
        let upload = |card: &str, owned: &OwnedCosmetics| {
            keepable(
                CardPicks {
                    card_id: card.to_string(),
                    full_art: animated(),
                    ..CardPicks::default()
                },
                owned,
            )
            .full_art
        };
        assert_eq!(
            upload("core-008", &owned),
            Some(FullArtPick::Id(crate::cosmetics::VERSION_ANIMATED_ID.to_string()))
        );
        assert_eq!(upload("core-008", &OwnedCosmetics::default()), None);
        assert_eq!(upload("core-004", &owned), None);
    }

    #[test]
    fn r2949000_r3015005_an_upload_wears_the_level_its_old_augments_drew_and_keeps_no_augment() {
        use crate::cosmetics::{
            AUGMENT_ANIMATED_ID, AUGMENT_SIGNATURE_ID, VERSION_ANIMATED_ID, VERSION_FULL_ART_ANIMATED_ID,
            VERSION_FULL_ART_ID, VERSION_FULL_ART_SIGNED_ID,
        };
        // Carnivorous Cube: offered Full art's ladder, owning the version, both augments and the levels
        // migration 0084 wrote.
        let cube = "core-022";
        let row = |id: &str| CardCosmetic {
            card_id: cube.to_string(),
            cosmetic_id: id.to_string(),
        };
        let rows = |ids: &[&str]| OwnedCosmetics {
            cards: ids.iter().map(|id| row(id)).collect(),
            account: Vec::new(),
        };
        let all = rows(&[
            VERSION_FULL_ART_ID,
            AUGMENT_ANIMATED_ID,
            AUGMENT_SIGNATURE_ID,
            VERSION_FULL_ART_ANIMATED_ID,
            VERSION_FULL_ART_SIGNED_ID,
            VERSION_ANIMATED_ID,
        ]);
        let kept = |full_art: FullArtPick, augments: &[&str], owned: &OwnedCosmetics| {
            let kept = keepable(
                CardPicks {
                    card_id: cube.to_string(),
                    full_art: Some(full_art),
                    augments: augments.iter().map(|id| (*id).to_string()).collect(),
                    ..CardPicks::default()
                },
                owned,
            );
            assert!(kept.augments.is_empty(), "{kept:?}");
            kept.full_art
        };
        let level = |id: &str| Some(FullArtPick::Id(id.to_string()));
        let version = || FullArtPick::Id(VERSION_FULL_ART_ID.to_string());
        let both = [AUGMENT_ANIMATED_ID, AUGMENT_SIGNATURE_ID];
        // R2949000's Signature look is Full art's signed level; Signature without Animated steps nowhere.
        assert_eq!(kept(version(), &both, &all), level(VERSION_FULL_ART_SIGNED_ID));
        assert_eq!(
            kept(version(), &[AUGMENT_ANIMATED_ID], &all),
            level(VERSION_FULL_ART_ANIMATED_ID)
        );
        assert_eq!(
            kept(version(), &[AUGMENT_SIGNATURE_ID], &all),
            level(VERSION_FULL_ART_ID)
        );
        assert_eq!(
            kept(FullArtPick::On(false), &both, &all),
            level(VERSION_ANIMATED_ID)
        );
        let unsigned = rows(&[VERSION_FULL_ART_ID, VERSION_FULL_ART_ANIMATED_ID]);
        assert_eq!(
            kept(version(), &both, &unsigned),
            level(VERSION_FULL_ART_ANIMATED_ID)
        );
        let no_version = rows(&[AUGMENT_ANIMATED_ID, AUGMENT_SIGNATURE_ID, VERSION_ANIMATED_ID]);
        assert_eq!(kept(version(), &both, &no_version), None);
    }
}
