//! Player settings persistence and merge (SPEC §9.1, R633, R634): `GET /api/settings` and `PUT
//! /api/settings` (`AuthLevel::Active`, §9.4). PUT merges groups by timestamp rather than replacing (R634)
//! and validates cosmetic slot picks against owned registry items (R1834001, R4403000, `PLAYER_SETTINGS_*`).

use std::sync::Arc;

use indexmap::IndexMap;
use jackioh_engine::wire::utf16_len;
use jackioh_engine::{EMOTE_HAND_SIZE, EMOTE_HAND_VOICE, picked_emote_hand};
use serde::Serialize;
use serde_json::{Value, json};

use crate::api::collection::caller_profile;
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, Req, bad_request, log_info, now_ms, ok_of, whole_number,
};
use crate::app::App;
use crate::config::{
    PLAYER_SETTINGS_BYTES_MAX, PLAYER_SETTINGS_GROUPS_MAX, PLAYER_SETTINGS_KEYS_MAX,
    PLAYER_SETTINGS_NAME_MAX_LENGTH, PLAYER_SETTINGS_TEXT_MAX_LENGTH,
};
use crate::cosmetics::{self, PickRefusal};
use crate::db::store::{
    PlayerSettingValue, PlayerSettingsGroup, PlayerSettingsLimits, PlayerSettingsMergeInput,
    PlayerSettingsMergeOutcome, PlayerSettingsRow,
};
use crate::economy::store::OwnedCosmetics;
use crate::loadout::{
    CARD_SLOT_KINDS, COSMETICS_GROUP, DECK_SLOT_KINDS, EMOTE_HAND_KEYS, EMOTES_GROUP, STARSHIP_SLOT_KINDS,
    setting_key,
};

fn is_group_id_shape(id: &str) -> bool {
    let mut words = id.split('-');
    let Some(head) = words.next() else {
        return false;
    };
    let mut head_chars = head.chars();
    if !head_chars.next().is_some_and(|ch| ch.is_ascii_lowercase()) {
        return false;
    }
    if !head_chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit()) {
        return false;
    }
    words.all(|word| {
        !word.is_empty()
            && word
                .chars()
                .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit())
    })
}

fn is_setting_name_shape(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|ch| ch.is_ascii_alphabetic()) && chars.all(|ch| ch.is_ascii_alphanumeric())
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSettingsView {
    pub groups: IndexMap<String, PlayerSettingsGroup>,
}

fn settings_view(row: Option<&PlayerSettingsRow>) -> PlayerSettingsView {
    match row {
        None => PlayerSettingsView {
            groups: IndexMap::new(),
        },
        Some(row) => PlayerSettingsView {
            groups: row
                .groups
                .iter()
                .map(|(id, group)| {
                    (
                        id.clone(),
                        PlayerSettingsGroup {
                            at: group.at,
                            values: group.values.clone(),
                        },
                    )
                })
                .collect(),
        },
    }
}

fn read_value(group: &str, name: &str, value: &Value) -> Result<PlayerSettingValue, ApiError> {
    let accepted = match value {
        Value::Bool(_) => true,
        Value::Number(number) => number.as_f64().is_some_and(f64::is_finite),
        Value::String(text) => utf16_len(text) <= PLAYER_SETTINGS_TEXT_MAX_LENGTH,
        _ => false,
    };
    if !accepted {
        return Err(bad_request(format!(
            "\"{group}.{name}\" must be a boolean, a number or a text of at most {PLAYER_SETTINGS_TEXT_MAX_LENGTH} characters"
        )));
    }
    Ok(serde_json::from_value(value.clone())?)
}

/// R633, R634: reads the groups map (`PLAYER_SETTINGS_GROUPS_MAX`, `PLAYER_SETTINGS_KEYS_MAX`), clamping
/// future timestamps to server now (R320).
pub fn read_groups(body: &Value, now: i64) -> Result<IndexMap<String, PlayerSettingsGroup>, ApiError> {
    let Some(raw) = body
        .get("groups")
        .filter(|raw| (raw).is_object())
        .and_then(Value::as_object)
    else {
        return Err(bad_request("\"groups\" must be an object of setting groups"));
    };
    if raw.len() > PLAYER_SETTINGS_GROUPS_MAX {
        return Err(bad_request(format!(
            "at most {PLAYER_SETTINGS_GROUPS_MAX} setting groups can be saved"
        )));
    }
    let mut groups: IndexMap<String, PlayerSettingsGroup> = IndexMap::new();
    for (id, group) in raw {
        if utf16_len(id) > PLAYER_SETTINGS_NAME_MAX_LENGTH || !is_group_id_shape(id) {
            return Err(bad_request(format!(
                "every group id must be a lower-case slug of at most {PLAYER_SETTINGS_NAME_MAX_LENGTH} characters"
            )));
        }
        let values_raw = group
            .get("values")
            .filter(|values| (values).is_object())
            .and_then(Value::as_object);
        let Some(values_raw) = values_raw.filter(|_| (group).is_object()) else {
            return Err(bad_request(format!(
                "\"{id}\" must be {{ at: epoch milliseconds, values: an object }}"
            )));
        };
        let Some(at) = group
            .get("at")
            .and_then(whole_number)
            .and_then(|at| i64::try_from(at).ok())
        else {
            return Err(bad_request(format!(
                "\"{id}.at\" must be a whole number of epoch milliseconds"
            )));
        };
        if values_raw.len() > PLAYER_SETTINGS_KEYS_MAX {
            return Err(bad_request(format!(
                "\"{id}\" can hold at most {PLAYER_SETTINGS_KEYS_MAX} settings"
            )));
        }
        let mut values: IndexMap<String, PlayerSettingValue> = IndexMap::new();
        for (name, value) in values_raw {
            if utf16_len(name) > PLAYER_SETTINGS_NAME_MAX_LENGTH || !is_setting_name_shape(name) {
                return Err(bad_request(format!(
                    "every setting name must be letters and digits, at most {PLAYER_SETTINGS_NAME_MAX_LENGTH} characters"
                )));
            }
            values.insert(name.clone(), read_value(id, name, value)?);
        }
        groups.insert(
            id.clone(),
            PlayerSettingsGroup {
                at: at.min(now),
                values,
            },
        );
    }
    Ok(groups)
}

/// R4403000 (amending R1834001): a pick the account does not own is left out of the write, keeping the
/// stored pick when the held `cosmetics` group has one; any other refusal is still 400. R3335000: the four
/// Starship picks too.
fn filter_cosmetics_group(
    group: &mut PlayerSettingsGroup,
    held: Option<&PlayerSettingsGroup>,
    owned: &OwnedCosmetics,
) -> Result<Vec<String>, ApiError> {
    let mut refused = Vec::new();
    for kind in CARD_SLOT_KINDS
        .into_iter()
        .chain(DECK_SLOT_KINDS)
        .chain(STARSHIP_SLOT_KINDS)
    {
        let key = setting_key(kind);
        let field = format!("{COSMETICS_GROUP}.{key}");
        match group.values.get(key).cloned() {
            None => {}
            Some(PlayerSettingValue::Text(id)) => {
                match cosmetics::check_pick(cosmetics::registry(), owned, kind, &id, None) {
                    Ok(()) => {}
                    Err(PickRefusal::NotOwned) => {
                        match held.and_then(|held| held.values.get(key)).cloned() {
                            Some(value) => {
                                group.values.insert(key.to_string(), value);
                            }
                            None => {
                                group.values.shift_remove(key);
                            }
                        }
                        refused.push(key.to_string());
                    }
                    Err(refusal) => return Err(bad_request(refusal.message(&field))),
                }
            }
            Some(_) => return Err(bad_request(PickRefusal::WrongKind.message(&field))),
        }
    }
    Ok(refused)
}

/// R10041001: judges the hand of emotes the `emotes` group brings; one with no slot filled clears the pick.
/// One that is not a hand is 400. One holding an emote the account does not own is left out whole for the
/// stored one, as R4403000 leaves out a pick, so a shared device's copy strands no other setting. Answers
/// whether it was.
fn filter_emotes_group(
    group: &mut PlayerSettingsGroup,
    held: Option<&PlayerSettingsGroup>,
    owned: &OwnedCosmetics,
) -> Result<bool, ApiError> {
    let slots: Vec<&PlayerSettingValue> = EMOTE_HAND_KEYS
        .iter()
        .filter_map(|key| group.values.get(*key))
        .collect();
    if slots.is_empty() {
        return Ok(false);
    }
    let ids: Option<Vec<String>> = slots
        .into_iter()
        .map(|value| match value {
            PlayerSettingValue::Text(id) => Some(id.clone()),
            _ => None,
        })
        .collect();
    let Some(ids) = ids.filter(|ids| picked_emote_hand(ids.iter().map(String::as_str)).is_some()) else {
        return Err(bad_request(format!(
            "\"{EMOTES_GROUP}\" must name {EMOTE_HAND_SIZE} different emotes, {EMOTE_HAND_VOICE} of them voice lines"
        )));
    };
    if cosmetics::owned_emote_hand(&ids, &owned.account).is_some() {
        return Ok(false);
    }
    group.values = held.map(|held| held.values.clone()).unwrap_or_default();
    Ok(true)
}

pub async fn get_settings(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let row = tx.player_settings_get(&profile.id).await?;
    tx.commit().await?;
    ok_of(&settings_answer(settings_view(row.as_ref())))
}

/// `PUT /api/settings`: the groups sent, merged into the account's (R634). An `allowSpectators` a client
/// from before R2615000 may still send is read as any other key past `groups`: not at all.
pub async fn put_settings(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let now = now_ms();
    let mut groups = read_groups(&req.body, now)?;
    let sent = groups.len();

    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let mut refused = Vec::new();
    if groups.contains_key(COSMETICS_GROUP) || groups.contains_key(EMOTES_GROUP) {
        let owned = tx.economy_cosmetics_get(&profile.id).await?;
        // R4403000 (#4418): the held picks are read under the row lock the merge takes, so a concurrent
        // device's committed write is seen, never reverted by the filter below.
        let held = tx.player_settings_get_for_update(&profile.id).await?;
        let held_group = |id: &str| held.as_ref().and_then(|row| row.groups.get(id));
        if let Some(picks) = groups.get_mut(COSMETICS_GROUP) {
            refused = filter_cosmetics_group(picks, held_group(COSMETICS_GROUP), &owned)?;
        }
        if let Some(hand) = groups.get_mut(EMOTES_GROUP)
            && filter_emotes_group(hand, held_group(EMOTES_GROUP), &owned)?
        {
            refused.push(EMOTES_GROUP.to_string());
        }
    }
    let outcome = tx
        .player_settings_merge(
            &PlayerSettingsMergeInput {
                profile_id: profile.id.clone(),
                groups,
                at: now,
            },
            &PlayerSettingsLimits {
                max_groups: PLAYER_SETTINGS_GROUPS_MAX as i64,
                max_bytes: PLAYER_SETTINGS_BYTES_MAX as i64,
            },
        )
        .await?;
    tx.commit().await?;
    let settings = match outcome {
        PlayerSettingsMergeOutcome::Limit => {
            return Err(ApiError::with_details(
                ApiErrorCode::Conflict,
                format!(
                    "This account already holds the most settings it can ({PLAYER_SETTINGS_GROUPS_MAX} groups, {PLAYER_SETTINGS_BYTES_MAX} bytes)."
                ),
                json!({ "groups": PLAYER_SETTINGS_GROUPS_MAX, "bytes": PLAYER_SETTINGS_BYTES_MAX }),
            ));
        }
        PlayerSettingsMergeOutcome::Merged { settings } => settings,
    };
    log_info(
        "settings.merged",
        json!({ "profileId": profile.id.clone(), "sent": sent, "held": settings.groups.len() }),
    );
    if !refused.is_empty() {
        log_info(
            "settings.pick_refused",
            json!({ "profileId": profile.id, "keys": refused }),
        );
    }
    ok_of(&settings_answer(settings_view(Some(&settings))))
}

/// Both routes answer `{ settings: { groups } }`; `allowSpectators` is gone (R2615000): friends may always
/// watch.
fn settings_answer(view: PlayerSettingsView) -> Value {
    json!({ "settings": view })
}
