//! The frames of `/ws/battlegrounds` (R9256004), whose types are `jackioh_shared::host::battlegrounds`'s.

use serde_json::Value;

use jackioh_shared::host::battlegrounds::{BgClientMessage, BgErrorCode, BgServerMessage};

use crate::actor::protocol::{MAX_FRAME_BYTES, MalformedMessage, client_nonce, malformed};

pub use crate::actor::protocol::encode;

pub fn error_message(code: BgErrorCode, message: &str, nonce: Option<&str>) -> BgServerMessage {
    BgServerMessage::Error {
        code,
        message: message.to_string(),
        nonce: nonce.map(str::to_string),
    }
}

/// Total, and never echoes what it was sent.
pub fn parse_message(text: &str) -> Result<BgClientMessage, MalformedMessage> {
    if text.encode_utf16().count() > MAX_FRAME_BYTES {
        return Err(malformed("that frame is too large"));
    }
    let Ok(frame) = serde_json::from_str::<Value>(text) else {
        return Err(malformed("every frame must be JSON"));
    };
    if frame.get("type").and_then(Value::as_str) == Some("action") {
        client_nonce(frame.get("nonce"))?;
    }
    serde_json::from_value(frame)
        .map_err(|_| malformed("that is no frame of a Battlegrounds game, or a field of it is wrong"))
}

#[cfg(test)]
mod tests {
    use jackioh_run::battlegrounds::{BgAction, BgPhase, BgWatchTurn};

    use super::*;

    #[test]
    fn a_hello_and_an_action_parse() {
        for (text, game_id) in [
            (r#"{"type":"hello"}"#, None),
            (r#"{"type":"hello","gameId":null}"#, None),
            (r#"{"type":"hello","gameId":"g-1"}"#, Some("g-1".to_string())),
        ] {
            assert_eq!(
                parse_message(text).expect("a hello"),
                BgClientMessage::Hello { game_id }
            );
        }
        let ready =
            r#"{"type":"action","nonce":"n1","seat":3,"action":{"type":"ready","round":2,"phase":"combat"}}"#;
        assert_eq!(
            parse_message(ready).expect("an action"),
            BgClientMessage::Action {
                nonce: "n1".to_string(),
                action: BgAction::Ready {
                    round: 2,
                    phase: BgPhase::Combat
                },
            }
        );
    }

    #[test]
    fn r9939000_a_watch_parses() {
        for (text, turn) in [
            (r#"{"type":"watch","turn":"next"}"#, BgWatchTurn::Next),
            (r#"{"type":"watch","turn":"previous"}"#, BgWatchTurn::Previous),
        ] {
            assert_eq!(
                parse_message(text).expect("a watch"),
                BgClientMessage::Watch { turn }
            );
        }
    }

    #[test]
    fn everything_else_is_malformed() {
        for text in [
            "",
            "[]",
            "7",
            r#"{"type":"endPhase"}"#,
            r#"{"type":"hello","gameId":7}"#,
            r#"{"type":"action","action":{"type":"concede"}}"#,
            r#"{"type":"action","nonce":"","action":{"type":"concede"}}"#,
            r#"{"type":"action","nonce":"srv-1","action":{"type":"concede"}}"#,
            r#"{"type":"action","nonce":"n1"}"#,
            r#"{"type":"watch"}"#,
            r#"{"type":"watch","turn":3}"#,
            r#"{"type":"action","nonce":"n1","action":{"type":"win"}}"#,
            r#"{"type":"action","nonce":"n1","action":{"type":"buy","uid":-1}}"#,
            r#"{"type":"action","nonce":"n1","action":{"type":"buy","uid":1,"seat":2}}"#,
        ] {
            assert!(parse_message(text).is_err(), "{text}");
        }
        assert!(parse_message(&" ".repeat(MAX_FRAME_BYTES + 1)).is_err());
    }
}
