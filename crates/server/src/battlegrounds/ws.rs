//! A `/ws/battlegrounds` socket until its actor has it, as `duos::ws` holds a co-op one (R9256004).

use std::sync::Arc;

use jackioh_shared::host::battlegrounds::{BgClientMessage, BgErrorCode};

use crate::actor::guard::HelloGate;
use crate::actor::ws_server::{Socket, UpgradeFailure, WS_BATTLEGROUNDS_PATH, WS_CLOSE, authenticate_player};
use crate::api::http::SOCKET_METHOD;
use crate::app::App;
use crate::battlegrounds::live_game_of;
use crate::battlegrounds::protocol::{encode, error_message, parse_message};
use crate::battlegrounds::registry::{BgAttachError, registry};

const HELLO_FIRST: &str = "send hello first";

/// Call before the transport delivers any frame.
pub fn install(socket: &Socket) -> HelloGate<Option<String>> {
    HelloGate::install(socket, |text| match parse_message(text) {
        Ok(BgClientMessage::Hello { game_id }) => Ok(game_id),
        Ok(BgClientMessage::Action { .. } | BgClientMessage::Watch { .. }) => Err(HELLO_FIRST.to_string()),
        Err(malformed) => Err(malformed.reason),
    })
}

async fn attach(
    app: &Arc<App>,
    socket: &Socket,
    gate: &HelloGate<Option<String>>,
    device_key: Option<String>,
    token: Option<String>,
) -> Result<(), UpgradeFailure> {
    let profile = authenticate_player(app, socket, device_key, token, WS_BATTLEGROUNDS_PATH).await?;
    let Some(asked) = gate.wait().await else {
        return Err(UpgradeFailure::refused(WS_CLOSE.forbidden, HELLO_FIRST));
    };
    let game_id = match asked {
        Some(game_id) => game_id.to_ascii_lowercase(),
        None => live_game_of(app, &profile.id).await?.ok_or_else(|| {
            UpgradeFailure::refused(WS_CLOSE.not_found, "you are not in a Battlegrounds game")
        })?,
    };
    registry(app)
        .attach(app, &game_id, &profile.id, socket.clone())
        .await
        .map_err(|error| match error {
            BgAttachError::NotFound => UpgradeFailure::refused(WS_CLOSE.not_found, "no such game"),
            BgAttachError::Internal(message) => UpgradeFailure::Threw(message),
        })
}

pub async fn serve(
    app: &Arc<App>,
    socket: &Socket,
    gate: HelloGate<Option<String>>,
    device_key: Option<String>,
    token: Option<String>,
) {
    let refuse = |code: u16, message: &str| {
        socket.send(encode(&error_message(BgErrorCode::Forbidden, message, None)));
        socket.close(Some(code), Some(message));
    };
    match attach(app, socket, &gate, device_key, token).await {
        Ok(()) => app.route_health.answered(SOCKET_METHOD, WS_BATTLEGROUNDS_PATH),
        Err(UpgradeFailure::Refused { code, message }) => {
            app.route_health.answered(SOCKET_METHOD, WS_BATTLEGROUNDS_PATH);
            refuse(code, &message);
        }
        Err(UpgradeFailure::Threw(message)) => {
            tracing::error!(event = "battlegrounds.ws.upgrade.threw", message = %message);
            app.route_health
                .threw(SOCKET_METHOD, WS_BATTLEGROUNDS_PATH, &message);
            refuse(WS_CLOSE.internal, "something went wrong");
        }
    }
}
