//! `POST /api/e2e/battlegrounds` (R9265000, end-to-end mode only): the clocks a browser spec asks for, and the
//! ladder bots its ranked game is filled with, which end-to-end mode has none of.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use serde_json::Value;

use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bad_request, lock, ok_of};
use crate::api::queue::new_seed;
use crate::app::{App, now_ms};
use crate::battlegrounds::registry::registry;
use crate::bots::pool::refresh_pool;
use crate::config::MS_PER_HOUR;

pub const E2E_BATTLEGROUNDS_PATH: &str = "/api/e2e/battlegrounds";

#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Clocks {
    /// How long every phase that starts from now on lasts, unless everyone is Ready first.
    pub phase_ms: Option<i64>,
    /// How long a ranked ticket waits before bots fill its lobby, `LADDER_BOTS` or not.
    pub fill_ms: Option<i64>,
}

/// Both none, the mode's own, but where the route below has set them.
#[derive(Default)]
pub struct E2eClocks(Mutex<Clocks>);

impl E2eClocks {
    pub fn get(&self) -> Clocks {
        *lock(&self.0)
    }
}

/// `{phaseMs?, fillMs?}` (`AuthLevel::None`): one left out is the mode's own again. Outside end-to-end mode it
/// answers as a path nobody serves.
pub async fn post_clocks(app: &Arc<App>, req: Req) -> ApiResult {
    if !app.env.e2e {
        return Err(ApiError::new(ApiErrorCode::NotFound, "no such endpoint"));
    }
    let read = |name: &str| match req.body.get(name) {
        None => Ok(None),
        Some(ms) => Value::as_i64(ms)
            .filter(|ms| (0..=MS_PER_HOUR).contains(ms))
            .map(Some)
            .ok_or_else(|| {
                bad_request(format!(
                    "\"{name}\" must be a whole number of milliseconds up to an hour"
                ))
            }),
    };
    let clocks = Clocks {
        phase_ms: read("phaseMs")?,
        fill_ms: read("fillMs")?,
    };
    if clocks.fill_ms.is_some() {
        refresh_pool(app, &new_seed(), now_ms()).await?;
    }
    *lock(&registry(app).e2e.0) = clocks;
    ok_of(&clocks)
}
