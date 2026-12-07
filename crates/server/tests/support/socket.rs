//! In-memory `Socket`s over mpsc channels (SURFACE §11.2): they feed the actor through the same
//! `Socket` struct as the `/ws/match` upgrade.

use std::sync::{Mutex, MutexGuard, PoisonError};

use jackioh_server::actor::ws_server::{Socket, SocketFrame};
use serde_json::Value;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::mpsc;

/// Yields in `settle`: enough for a frame to cross the inbox, reducer and outgoing channel on
/// `#[tokio::test]`'s current-thread runtime.
const SETTLE_YIELDS: usize = 64;

/// Frames a fake socket's outgoing queue holds: far past `WS_OUTBOX_MAX_FRAMES`, so actor tests never
/// meet the cap; R1441's is proved on `Socket::channel()` (`actor/heartbeat.rs`).
const FAKE_OUTBOX_FRAMES: usize = 1 << 16;

const ABNORMAL_CLOSE: u16 = 1006;

/// The next frame on a hand-rolled RFC 6455 client's stream (server frames are unmasked), or `None`
/// at its end: the TCP clients of `actor/ws_server.rs` and the piped ones of `actor/heartbeat.rs`.
pub async fn read_frame_now<S: AsyncRead + Unpin>(stream: &mut S) -> Option<(u8, Vec<u8>)> {
    let mut head = [0u8; 2];
    stream.read_exact(&mut head).await.ok()?;
    let opcode = head[0] & 0x0F;
    let mut length = u64::from(head[1] & 0x7F);
    if length == 126 {
        let mut extended = [0u8; 2];
        stream.read_exact(&mut extended).await.ok()?;
        length = u64::from(u16::from_be_bytes(extended));
    } else if length == 127 {
        let mut extended = [0u8; 8];
        stream.read_exact(&mut extended).await.ok()?;
        length = u64::from_be_bytes(extended);
    }
    let mut payload = vec![0u8; usize::try_from(length).ok()?];
    stream.read_exact(&mut payload).await.ok()?;
    Some((opcode, payload))
}

pub async fn settle() {
    for _ in 0..SETTLE_YIELDS {
        tokio::task::yield_now().await;
    }
}

pub struct FakeSocket {
    socket: Mutex<Option<Socket>>,
    outgoing: tokio::sync::Mutex<mpsc::Receiver<SocketFrame>>,
    state: Mutex<State>,
}

struct State {
    incoming: Option<mpsc::UnboundedSender<String>>,
    sent: Vec<String>,
    close_code: Option<u16>,
    close_reason: Option<String>,
}

impl State {
    fn record(&mut self, frame: SocketFrame) {
        if self.close_code.is_some() {
            return;
        }
        match frame {
            SocketFrame::Text(text) => self.sent.push(text),
            SocketFrame::Close { code, reason } => {
                self.close_code = Some(code);
                self.close_reason = Some(reason);
                self.incoming = None;
            }
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl FakeSocket {
    pub fn socket(&self) -> Socket {
        lock(&self.socket)
            .take()
            .expect("this fake socket's server half was already attached")
    }

    /// Moves every frame the server has sent into `sent`, noting its close. A frame sent after the
    /// close is dropped.
    fn drain(&self) -> MutexGuard<'_, State> {
        let mut state = lock(&self.state);
        if let Ok(mut outgoing) = self.outgoing.try_lock() {
            while let Ok(frame) = outgoing.try_recv() {
                state.record(frame);
            }
        }
        state
    }

    pub fn is_open(&self) -> bool {
        self.drain().close_code.is_none()
    }

    pub fn close_code(&self) -> Option<u16> {
        self.drain().close_code
    }

    pub fn close_reason(&self) -> Option<String> {
        self.drain().close_reason.clone()
    }

    pub fn sent(&self) -> Vec<String> {
        self.drain().sent.clone()
    }

    pub fn messages(&self) -> Vec<Value> {
        self.drain().sent.iter().map(|text| parse(text)).collect()
    }

    pub fn of_type(&self, frame_type: &str) -> Vec<Value> {
        self.messages()
            .into_iter()
            .filter(|message| message["type"] == frame_type)
            .collect()
    }

    pub fn receive(&self, text: &str) {
        let state = self.drain();
        let Some(incoming) = &state.incoming else {
            panic!("receive on a closed socket");
        };
        let _ = incoming.send(text.to_string());
    }

    pub fn receive_json(&self, value: Value) {
        self.receive(&value.to_string());
    }

    /// Simulate the transport dropping: no close frame, code 1006; the actor sees the stream end.
    pub fn drop(&self) {
        let mut state = self.drain();
        if state.close_code.is_some() {
            return;
        }
        state.close_code = Some(ABNORMAL_CLOSE);
        state.incoming = None;
    }

    pub fn clear(&self) {
        self.drain().sent.clear();
    }
}

fn parse(text: &str) -> Value {
    serde_json::from_str(text)
        .unwrap_or_else(|error| panic!("the server sent a frame that is not JSON ({error}): {text}"))
}

pub fn create_fake_socket() -> FakeSocket {
    let (outgoing_tx, outgoing_rx) = mpsc::channel::<SocketFrame>(FAKE_OUTBOX_FRAMES);
    let (incoming_tx, incoming_rx) = mpsc::unbounded_channel::<String>();
    FakeSocket {
        socket: Mutex::new(Some(Socket::new(outgoing_tx, incoming_rx))),
        outgoing: tokio::sync::Mutex::new(outgoing_rx),
        state: Mutex::new(State {
            incoming: Some(incoming_tx),
            sent: Vec::new(),
            close_code: None,
            close_reason: None,
        }),
    }
}
