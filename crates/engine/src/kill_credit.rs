//! A kill credited to another unit (R42, R412): Classic+ #19.2 Jungle Loser's Radiant face credits its
//! attack's kill to Classic+ #19.5 Bot Loser, firing its "After this destroys a Unit".
//!
//! R42's killer is set as a hit dooms its victim (`damage::credit_killer`); a credit on the striker names the
//! paired unit instead, the source unchanged. It is JSON in the striker's `memory`, set around one effect by
//! `effects/kill_credit.rs`, cleared by R78's reset.

use serde::{Deserialize, Serialize};

use crate::state::CardInstance;

pub const KILL_CREDIT_KEY: &str = "@killCredit";

/// One credit: a lethal hit on `victimId` is credited to `toId`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct KillCredit {
    pub victim_id: String,
    pub to_id: String,
}

/// R42, R412: the killer a lethal hit by `source` on `victim` names. Read defensively (SURFACE §4.4.10): the
/// first matching `{ victimId, toId }` wins.
pub fn credited_killer_id(source: &CardInstance, victim: &CardInstance) -> String {
    let credit = source
        .memory
        .get(KILL_CREDIT_KEY)
        .and_then(|credits| credits.as_array())
        .and_then(|credits| {
            credits
                .iter()
                .find(|each| each.get("victimId").and_then(|id| id.as_str()) == Some(victim.id.as_str()))
        });
    match credit
        .and_then(|credit| credit.get("toId"))
        .and_then(|id| id.as_str())
    {
        Some(to_id) => to_id.to_string(),
        None => source.id.clone(),
    }
}
