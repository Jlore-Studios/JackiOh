//! Replay: (seed, decks, log) rebuilds a match exactly; a state hash compares folds (SPEC §9.2, §9.3).
//! Handicaps (§9.9, R180, R187), dealt seats (R433), last boards (R417) and Glitch boards (R678) are setup,
//! passed to `create_recorded_game` as to the live `create_game` (R1705003).
//!
//! The hash's text is fixed (`docs/v0.3.0/SURFACE.md` §5.2; §4.4.1, §4.4.7; §6.1): practice saves store it,
//! the hotseat fixture pins `"fa708f6b"`, golden traces (§13) and the server's migration checksum share it.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalog::{ShippedCatalog, shipped_catalog, with_shipped};
use crate::config::{Handicap, REPLAY_CHECKPOINT_EVERY, REPLAY_PAGE_STEPS};
use crate::state::{CreateGameOptions, GameState, LastBoardInput, create_recorded_game};
use crate::subsystems::glitch::seat_played_by;
use crate::view_for::view_for;
use crate::wire::{
    Action, CardDefs, GameEvent, PerPlayerOpt, PlayerId, ReplayCheckpoints, ReplayOpen, ReplayPage,
    ReplayRecord, ReplayRefusal, ReplayStep,
};

/// Canonical JSON: `JSON.stringify`'s text, object keys sorted by UTF-16 code units; an absent `Option` is no
/// key.
pub fn canonical(value: &Value) -> String {
    let mut out = String::new();
    write_canonical(value, &mut out);
    out
}

fn write_canonical(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Value::Number(number) => out.push_str(&js_number(number)),
        Value::String(text) => out.push_str(&json_string(text)),
        Value::Array(items) => {
            out.push('[');
            for (at, item) in items.iter().enumerate() {
                if at > 0 {
                    out.push(',');
                }
                write_canonical(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            // A stable sort; keys are unique.
            entries.sort_by(|(a, _), (b, _)| a.encode_utf16().cmp(b.encode_utf16()));
            out.push('{');
            for (at, (key, item)) in entries.into_iter().enumerate() {
                if at > 0 {
                    out.push(',');
                }
                out.push_str(&json_string(key));
                out.push(':');
                write_canonical(item, out);
            }
            out.push('}');
        }
    }
}

/// `JSON.stringify(text)`: serde_json writes the same escapes.
fn json_string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| String::from("\"\""))
}

/// `JSON.stringify(n)`: a whole float as an integer, others as serde_json's shortest round-trip, as JS. State
/// holds integers only.
fn js_number(number: &serde_json::Number) -> String {
    if number.is_i64() || number.is_u64() {
        return number.to_string();
    }
    match number.as_f64() {
        Some(float) if float.is_finite() && float.fract() == 0.0 && float.abs() < 1e21 => {
            format!("{float:.0}")
        }
        Some(float) if !float.is_finite() => String::from("null"),
        _ => number.to_string(),
    }
}

/// FNV-1a 32 over `text`'s UTF-16 units as 8 hex digits; UTF-8 would differ on `× − ♾`.
pub fn fnv1a32_utf16(text: &str) -> String {
    format!("{:08x}", fnv1a32_utf16_u32(text))
}

/// `fnv1a32_utf16` as a number (the portrait deal's hash starts from it, `wire::emotes`).
pub fn fnv1a32_utf16_u32(text: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    let mut step = |unit: u16| {
        hash ^= u32::from(unit);
        hash = hash.wrapping_mul(0x0100_0193);
    };
    // An ASCII byte is its own UTF-16 unit.
    let mut rest = text;
    while !rest.is_empty() {
        let ascii = rest
            .bytes()
            .position(|byte| !byte.is_ascii())
            .unwrap_or(rest.len());
        for &byte in &rest.as_bytes()[..ascii] {
            step(u16::from(byte));
        }
        rest = &rest[ascii..];
        let Some(ch) = rest.chars().next() else {
            break;
        };
        for &unit in ch.encode_utf16(&mut [0u16; 2]).iter() {
            step(unit);
        }
        rest = &rest[ch.len_utf8()..];
    }
    hash
}

/// FNV-1a over the canonical state, minus the nonce log and late fields that moved no recorded hash
/// (R676's opening, R1956001, R4672001, R7053001's win cards and undispatched `wonBy`, R8817000's token faces,
/// R8974001's killer controllers).
/// Both writers agree.
pub fn hash_state(state: &GameState) -> String {
    if !dispatch_names_a_win(state)
        && !holds_a_token_face(state)
        && let Some(text) =
            direct::canonical_text(state, &["applied", "opening", "generators", "makers", "winCards"])
        && !text.contains(KILLER_CONTROLLER)
    {
        return fnv1a32_utf16(&text);
    }
    let mut value = match serde_json::to_value(state) {
        Ok(value) => value,
        Err(error) => panic!("hash_state: a GameState did not serialize: {error}"),
    };
    if let Value::Object(map) = &mut value {
        map.remove("applied");
        map.remove("opening");
        map.remove("generators");
        map.remove("makers");
        map.remove("winCards");
    }
    strip_dispatched_won_by(&mut value);
    strip_token_faces(&mut value);
    strip_killer_controllers(&mut value);
    fnv1a32_utf16(&canonical(&value))
}

fn dispatch_names_a_win(state: &GameState) -> bool {
    state
        .dispatch
        .iter()
        .any(|item| matches!(&item.event, GameEvent::GameOver { won_by: Some(_), .. }))
}

/// R7053001: `dispatch` without its events' `wonBy`.
pub fn strip_dispatched_won_by(state: &mut Value) {
    let Some(Value::Array(items)) = state.get_mut("dispatch") else {
        return;
    };
    for item in items {
        if let Some(Value::Object(event)) = item.get_mut("event") {
            event.remove("wonBy");
        }
    }
}

fn holds_a_token_face(state: &GameState) -> bool {
    let dispatched = state.dispatch.iter().any(|item| {
        matches!(
            &item.event,
            GameEvent::Destroyed {
                token_face: Some(_),
                ..
            }
        )
    });
    dispatched
        || [&state.players.p1, &state.players.p2]
            .iter()
            .filter_map(|player| player.recursion.as_ref())
            .any(|log| log.deaths.iter().any(|death| death.token_face.is_some()))
}

/// R8817000: `dispatch`'s deaths and both recursion logs without `tokenFace`; the copy that wears it is hashed.
pub fn strip_token_faces(state: &mut Value) {
    if let Some(Value::Array(items)) = state.get_mut("dispatch") {
        for item in items {
            if let Some(Value::Object(event)) = item.get_mut("event") {
                event.remove("tokenFace");
            }
        }
    }
    for player in ["p1", "p2"] {
        let deaths = state.pointer_mut(&format!("/players/{player}/recursion/deaths"));
        if let Some(Value::Array(deaths)) = deaths {
            for death in deaths.iter_mut().filter_map(Value::as_object_mut) {
                death.remove("tokenFace");
            }
        }
    }
}

const KILLER_CONTROLLER: &str = "killerController";

/// R8974001: at any depth, since a queued trigger, parked work and a paused prompt hold events too.
pub fn strip_killer_controllers(value: &mut Value) {
    match value {
        Value::Object(object) => {
            object.remove(KILLER_CONTROLLER);
            object.values_mut().for_each(strip_killer_controllers);
        }
        Value::Array(items) => items.iter_mut().for_each(strip_killer_controllers),
        _ => {}
    }
}

/// `canonical(&serde_json::to_value(value))` straight from `Serialize` (a later duplicate key wins). What it
/// cannot write (128-bit integers, bytes, a map key not a string, char, bool or integer) errs to the `Value`
/// path. A struct's key order is sorted once per set (`Out::orders`, keyed by its names' addresses and
/// lengths).
mod direct {
    use std::borrow::Cow;
    use std::cmp::Ordering;
    use std::fmt;

    use indexmap::IndexMap;
    use serde::ser::{self, Serialize};
    use serde_json::Value;

    /// A shape left to the `Value` path.
    #[derive(Debug)]
    pub struct Unsupported;

    impl fmt::Display for Unsupported {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("left to the Value path")
        }
    }

    impl std::error::Error for Unsupported {}

    impl ser::Error for Unsupported {
        fn custom<T: fmt::Display>(_msg: T) -> Self {
            Unsupported
        }
    }

    type Result<T = ()> = std::result::Result<T, Unsupported>;

    /// A map key, borrowed for a field or variant name.
    type Key = Cow<'static, str>;

    /// `None` as written, else these indexes in key order, replaced duplicates left out.
    type Order = Option<Vec<u32>>;

    struct Out {
        bytes: Vec<u8>,
        orders: IndexMap<Vec<usize>, Order, crate::catalog::IdHash>,
        signature: Vec<usize>,
    }

    /// Canonical text without the top-level `skip` keys; `None` to take the `Value` path.
    pub fn canonical_text<T: Serialize + ?Sized>(value: &T, skip: &'static [&'static str]) -> Option<String> {
        let mut out = Out {
            bytes: Vec::with_capacity(1 << 16),
            orders: IndexMap::default(),
            signature: Vec::new(),
        };
        value.serialize(Writer { out: &mut out, skip }).ok()?;
        String::from_utf8(out.bytes).ok()
    }

    fn push_str(out: &mut Vec<u8>, text: &str) -> Result {
        serde_json::to_writer(&mut *out, text).map_err(|_| Unsupported)
    }

    fn push_u64(out: &mut Vec<u8>, mut value: u64) {
        let mut digits = [0u8; 20];
        let mut at = digits.len();
        loop {
            at -= 1;
            digits[at] = b'0' + (value % 10) as u8;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        out.extend_from_slice(&digits[at..]);
    }

    fn push_i64(out: &mut Vec<u8>, value: i64) {
        if value < 0 {
            out.push(b'-');
        }
        push_u64(out, value.unsigned_abs());
    }

    /// As `to_value` stores and `canonical` writes it.
    fn push_float(out: &mut Vec<u8>, value: Value) {
        let mut text = String::new();
        super::write_canonical(&value, &mut text);
        out.extend_from_slice(text.as_bytes());
    }

    struct Writer<'a> {
        out: &'a mut Out,
        skip: &'static [&'static str],
    }

    impl<'a> Writer<'a> {
        fn bytes(&mut self) -> &mut Vec<u8> {
            &mut self.out.bytes
        }

        fn object(self, close: &'static [u8]) -> Object<'a> {
            self.out.bytes.push(b'{');
            let start = self.out.bytes.len();
            Object {
                out: self.out,
                skip: self.skip,
                start,
                entries: Vec::new(),
                key: None,
                close,
            }
        }

        fn list(self, close: &'static [u8]) -> List<'a> {
            self.out.bytes.push(b'[');
            List {
                out: self.out,
                first: true,
                close,
            }
        }

        /// `{"variant":`; the content's close adds the `}`.
        fn open_variant(&mut self, variant: &str) -> Result {
            self.bytes().push(b'{');
            push_str(self.bytes(), variant)?;
            self.bytes().push(b':');
            Ok(())
        }
    }

    impl<'a> ser::Serializer for Writer<'a> {
        type Ok = ();
        type Error = Unsupported;
        type SerializeSeq = List<'a>;
        type SerializeTuple = List<'a>;
        type SerializeTupleStruct = List<'a>;
        type SerializeTupleVariant = List<'a>;
        type SerializeMap = Object<'a>;
        type SerializeStruct = Object<'a>;
        type SerializeStructVariant = Object<'a>;

        fn serialize_bool(mut self, value: bool) -> Result {
            self.bytes()
                .extend_from_slice(if value { b"true" } else { b"false" });
            Ok(())
        }
        fn serialize_i8(mut self, value: i8) -> Result {
            push_i64(self.bytes(), i64::from(value));
            Ok(())
        }
        fn serialize_i16(mut self, value: i16) -> Result {
            push_i64(self.bytes(), i64::from(value));
            Ok(())
        }
        fn serialize_i32(mut self, value: i32) -> Result {
            push_i64(self.bytes(), i64::from(value));
            Ok(())
        }
        fn serialize_i64(mut self, value: i64) -> Result {
            push_i64(self.bytes(), value);
            Ok(())
        }
        fn serialize_u8(mut self, value: u8) -> Result {
            push_u64(self.bytes(), u64::from(value));
            Ok(())
        }
        fn serialize_u16(mut self, value: u16) -> Result {
            push_u64(self.bytes(), u64::from(value));
            Ok(())
        }
        fn serialize_u32(mut self, value: u32) -> Result {
            push_u64(self.bytes(), u64::from(value));
            Ok(())
        }
        fn serialize_u64(mut self, value: u64) -> Result {
            push_u64(self.bytes(), value);
            Ok(())
        }
        fn serialize_i128(self, _value: i128) -> Result {
            Err(Unsupported)
        }
        fn serialize_u128(self, _value: u128) -> Result {
            Err(Unsupported)
        }
        fn serialize_f32(mut self, value: f32) -> Result {
            push_float(self.bytes(), Value::from(value));
            Ok(())
        }
        fn serialize_f64(mut self, value: f64) -> Result {
            push_float(self.bytes(), Value::from(value));
            Ok(())
        }
        fn serialize_char(mut self, value: char) -> Result {
            push_str(self.bytes(), value.encode_utf8(&mut [0u8; 4]))
        }
        fn serialize_str(mut self, value: &str) -> Result {
            push_str(self.bytes(), value)
        }
        fn serialize_bytes(self, _value: &[u8]) -> Result {
            Err(Unsupported)
        }
        fn serialize_none(mut self) -> Result {
            self.bytes().extend_from_slice(b"null");
            Ok(())
        }
        fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result {
            value.serialize(self)
        }
        fn serialize_unit(mut self) -> Result {
            self.bytes().extend_from_slice(b"null");
            Ok(())
        }
        fn serialize_unit_struct(mut self, _name: &'static str) -> Result {
            self.bytes().extend_from_slice(b"null");
            Ok(())
        }
        fn serialize_unit_variant(
            mut self,
            _name: &'static str,
            _index: u32,
            variant: &'static str,
        ) -> Result {
            push_str(self.bytes(), variant)
        }
        fn serialize_newtype_struct<T: Serialize + ?Sized>(self, _name: &'static str, value: &T) -> Result {
            value.serialize(self)
        }
        fn serialize_newtype_variant<T: Serialize + ?Sized>(
            mut self,
            _name: &'static str,
            _index: u32,
            variant: &'static str,
            value: &T,
        ) -> Result {
            self.open_variant(variant)?;
            value.serialize(Writer {
                out: &mut *self.out,
                skip: &[],
            })?;
            self.bytes().push(b'}');
            Ok(())
        }
        fn serialize_seq(self, _len: Option<usize>) -> Result<List<'a>> {
            Ok(self.list(b"]"))
        }
        fn serialize_tuple(self, _len: usize) -> Result<List<'a>> {
            Ok(self.list(b"]"))
        }
        fn serialize_tuple_struct(self, _name: &'static str, _len: usize) -> Result<List<'a>> {
            Ok(self.list(b"]"))
        }
        fn serialize_tuple_variant(
            mut self,
            _name: &'static str,
            _index: u32,
            variant: &'static str,
            _len: usize,
        ) -> Result<List<'a>> {
            self.open_variant(variant)?;
            Ok(self.list(b"]}"))
        }
        fn serialize_map(self, _len: Option<usize>) -> Result<Object<'a>> {
            Ok(self.object(b"}"))
        }
        fn serialize_struct(self, _name: &'static str, _len: usize) -> Result<Object<'a>> {
            Ok(self.object(b"}"))
        }
        fn serialize_struct_variant(
            mut self,
            _name: &'static str,
            _index: u32,
            variant: &'static str,
            _len: usize,
        ) -> Result<Object<'a>> {
            self.open_variant(variant)?;
            Ok(Writer { skip: &[], ..self }.object(b"}}"))
        }
    }

    struct List<'a> {
        out: &'a mut Out,
        first: bool,
        close: &'static [u8],
    }

    impl List<'_> {
        fn item<T: Serialize + ?Sized>(&mut self, value: &T) -> Result {
            if !self.first {
                self.out.bytes.push(b',');
            }
            self.first = false;
            value.serialize(Writer {
                out: &mut *self.out,
                skip: &[],
            })
        }
        fn close(self) -> Result {
            self.out.bytes.extend_from_slice(self.close);
            Ok(())
        }
    }

    impl ser::SerializeSeq for List<'_> {
        type Ok = ();
        type Error = Unsupported;
        fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result {
            self.item(value)
        }
        fn end(self) -> Result {
            self.close()
        }
    }

    impl ser::SerializeTuple for List<'_> {
        type Ok = ();
        type Error = Unsupported;
        fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result {
            self.item(value)
        }
        fn end(self) -> Result {
            self.close()
        }
    }

    impl ser::SerializeTupleStruct for List<'_> {
        type Ok = ();
        type Error = Unsupported;
        fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result {
            self.item(value)
        }
        fn end(self) -> Result {
            self.close()
        }
    }

    impl ser::SerializeTupleVariant for List<'_> {
        type Ok = ();
        type Error = Unsupported;
        fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result {
            self.item(value)
        }
        fn end(self) -> Result {
            self.close()
        }
    }

    /// An object entry: key and `"key":value` span.
    struct Entry {
        key: Key,
        /// No key byte is 0xEE or above (no char from U+E000 up): UTF-8 order is UTF-16 order.
        plain: bool,
        from: usize,
        to: usize,
    }

    impl Entry {
        /// UTF-16 order; UTF-8's differs only between U+E000..U+FFFF and past U+FFFF.
        fn cmp_key(&self, other: &Entry) -> Ordering {
            if self.plain && other.plain {
                self.key.as_bytes().cmp(other.key.as_bytes())
            } else {
                self.key.encode_utf16().cmp(other.key.encode_utf16())
            }
        }
    }

    /// Stable key sort: the last of equal keys is kept, as in a map.
    fn order_of(entries: &[Entry]) -> Order {
        if entries
            .windows(2)
            .all(|pair| pair[0].cmp_key(&pair[1]) == Ordering::Less)
        {
            return None;
        }
        let mut order: Vec<u32> = (0..entries.len() as u32).collect();
        order.sort_by(|&a, &b| entries[a as usize].cmp_key(&entries[b as usize]));
        let mut kept: Vec<u32> = Vec::with_capacity(order.len());
        for (at, &index) in order.iter().enumerate() {
            let replaced = order.get(at + 1).is_some_and(|&next| {
                entries[next as usize].cmp_key(&entries[index as usize]) == Ordering::Equal
            });
            if !replaced {
                kept.push(index);
            }
        }
        Some(kept)
    }

    /// `close` sorts its entries (dropping replaced duplicates) unless already in order.
    struct Object<'a> {
        out: &'a mut Out,
        skip: &'static [&'static str],
        start: usize,
        entries: Vec<Entry>,
        /// Set between `serialize_key` and `serialize_value`.
        key: Option<Key>,
        close: &'static [u8],
    }

    impl Object<'_> {
        fn entry<T: Serialize + ?Sized>(&mut self, key: Key, value: &T) -> Result {
            if self.skip.contains(&key.as_ref()) {
                return Ok(());
            }
            if !self.entries.is_empty() {
                self.out.bytes.push(b',');
            }
            let from = self.out.bytes.len();
            push_str(&mut self.out.bytes, &key)?;
            self.out.bytes.push(b':');
            value.serialize(Writer {
                out: &mut *self.out,
                skip: &[],
            })?;
            let to = self.out.bytes.len();
            let plain = key.bytes().all(|byte| byte < 0xEE);
            self.entries.push(Entry { key, plain, from, to });
            Ok(())
        }

        /// A struct key set's remembered order (`Out::orders`), else sorted now.
        fn order(&mut self) -> Order {
            let out = &mut *self.out;
            out.signature.clear();
            for entry in &self.entries {
                let Cow::Borrowed(name) = entry.key else {
                    return order_of(&self.entries);
                };
                out.signature.push(name.as_ptr() as usize);
                out.signature.push(name.len());
            }
            if let Some(order) = out.orders.get(out.signature.as_slice()) {
                return order.clone();
            }
            let order = order_of(&self.entries);
            out.orders.insert(out.signature.clone(), order.clone());
            order
        }

        fn close(mut self) -> Result {
            if let Some(order) = self.order() {
                let bytes = &mut self.out.bytes;
                let region = bytes[self.start..].to_vec();
                bytes.truncate(self.start);
                for (at, &index) in order.iter().enumerate() {
                    if at > 0 {
                        bytes.push(b',');
                    }
                    let entry = &self.entries[index as usize];
                    bytes.extend_from_slice(&region[entry.from - self.start..entry.to - self.start]);
                }
            }
            self.out.bytes.extend_from_slice(self.close);
            Ok(())
        }
    }

    impl ser::SerializeMap for Object<'_> {
        type Ok = ();
        type Error = Unsupported;
        fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result {
            self.key = Some(key.serialize(KeyWriter)?);
            Ok(())
        }
        fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result {
            let key = self.key.take().ok_or(Unsupported)?;
            self.entry(key, value)
        }
        fn end(self) -> Result {
            self.close()
        }
    }

    impl ser::SerializeStruct for Object<'_> {
        type Ok = ();
        type Error = Unsupported;
        fn serialize_field<T: Serialize + ?Sized>(&mut self, key: &'static str, value: &T) -> Result {
            self.entry(Cow::Borrowed(key), value)
        }
        fn end(self) -> Result {
            self.close()
        }
    }

    impl ser::SerializeStructVariant for Object<'_> {
        type Ok = ();
        type Error = Unsupported;
        fn serialize_field<T: Serialize + ?Sized>(&mut self, key: &'static str, value: &T) -> Result {
            self.entry(Cow::Borrowed(key), value)
        }
        fn end(self) -> Result {
            self.close()
        }
    }

    /// A map key as `to_value` takes it; owned (`Cow::Owned`), so never matched to a struct's order.
    struct KeyWriter;

    type NoKey = ser::Impossible<Key, Unsupported>;

    fn owned(text: String) -> Result<Key> {
        Ok(Cow::Owned(text))
    }

    impl ser::Serializer for KeyWriter {
        type Ok = Key;
        type Error = Unsupported;
        type SerializeSeq = NoKey;
        type SerializeTuple = NoKey;
        type SerializeTupleStruct = NoKey;
        type SerializeTupleVariant = NoKey;
        type SerializeMap = NoKey;
        type SerializeStruct = NoKey;
        type SerializeStructVariant = NoKey;

        fn serialize_bool(self, value: bool) -> Result<Key> {
            owned(value.to_string())
        }
        fn serialize_i8(self, value: i8) -> Result<Key> {
            owned(value.to_string())
        }
        fn serialize_i16(self, value: i16) -> Result<Key> {
            owned(value.to_string())
        }
        fn serialize_i32(self, value: i32) -> Result<Key> {
            owned(value.to_string())
        }
        fn serialize_i64(self, value: i64) -> Result<Key> {
            owned(value.to_string())
        }
        fn serialize_u8(self, value: u8) -> Result<Key> {
            owned(value.to_string())
        }
        fn serialize_u16(self, value: u16) -> Result<Key> {
            owned(value.to_string())
        }
        fn serialize_u32(self, value: u32) -> Result<Key> {
            owned(value.to_string())
        }
        fn serialize_u64(self, value: u64) -> Result<Key> {
            owned(value.to_string())
        }
        fn serialize_f32(self, _value: f32) -> Result<Key> {
            Err(Unsupported)
        }
        fn serialize_f64(self, _value: f64) -> Result<Key> {
            Err(Unsupported)
        }
        fn serialize_char(self, value: char) -> Result<Key> {
            owned(value.to_string())
        }
        fn serialize_str(self, value: &str) -> Result<Key> {
            owned(value.to_string())
        }
        fn serialize_bytes(self, _value: &[u8]) -> Result<Key> {
            Err(Unsupported)
        }
        fn serialize_none(self) -> Result<Key> {
            Err(Unsupported)
        }
        fn serialize_some<T: Serialize + ?Sized>(self, _value: &T) -> Result<Key> {
            Err(Unsupported)
        }
        fn serialize_unit(self) -> Result<Key> {
            Err(Unsupported)
        }
        fn serialize_unit_struct(self, _name: &'static str) -> Result<Key> {
            Err(Unsupported)
        }
        fn serialize_unit_variant(
            self,
            _name: &'static str,
            _index: u32,
            variant: &'static str,
        ) -> Result<Key> {
            owned(variant.to_string())
        }
        fn serialize_newtype_struct<T: Serialize + ?Sized>(
            self,
            _name: &'static str,
            value: &T,
        ) -> Result<Key> {
            value.serialize(self)
        }
        fn serialize_newtype_variant<T: Serialize + ?Sized>(
            self,
            _name: &'static str,
            _index: u32,
            _variant: &'static str,
            _value: &T,
        ) -> Result<Key> {
            Err(Unsupported)
        }
        fn serialize_seq(self, _len: Option<usize>) -> Result<NoKey> {
            Err(Unsupported)
        }
        fn serialize_tuple(self, _len: usize) -> Result<NoKey> {
            Err(Unsupported)
        }
        fn serialize_tuple_struct(self, _name: &'static str, _len: usize) -> Result<NoKey> {
            Err(Unsupported)
        }
        fn serialize_tuple_variant(
            self,
            _name: &'static str,
            _index: u32,
            _variant: &'static str,
            _len: usize,
        ) -> Result<NoKey> {
            Err(Unsupported)
        }
        fn serialize_map(self, _len: Option<usize>) -> Result<NoKey> {
            Err(Unsupported)
        }
        fn serialize_struct(self, _name: &'static str, _len: usize) -> Result<NoKey> {
            Err(Unsupported)
        }
        fn serialize_struct_variant(
            self,
            _name: &'static str,
            _index: u32,
            _variant: &'static str,
            _len: usize,
        ) -> Result<NoKey> {
            Err(Unsupported)
        }
    }
}

/// What a fold starts from; optional fields are setup as the live `create_game` had (R923000's sandbox flag
/// too).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ReplayInput {
    pub seed: String,
    pub decks: (Vec<String>, Vec<String>),
    pub log: Vec<Action>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog: Option<CardDefs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handicaps: Option<PerPlayerOpt<Handicap>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dealt: Option<Vec<PlayerId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_boards: Option<LastBoardInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glitch_boards: Option<LastBoardInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<bool>,
    /// R2702000: the live game's deck marks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck_marks: Option<PerPlayerOpt<Vec<crate::wire::DeckMark>>>,
    /// R3049000: the live game's win-rate snapshot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub win_rates: Option<crate::win_rates::WinRateTable>,
    /// R4595000: the live game's deck sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck_sets: Option<PerPlayerOpt<Vec<crate::wire::SetName>>>,
    /// R6369000: the live game's format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<crate::wire::Format>,
    /// Jlore Jlards (§19): the live game's setup, its `decks` empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jlards: Option<crate::jlards::JlardsSetup>,
}

pub type FoldArgs = ReplayInput;

/// A rejected action: its nonce and the refusal, verbatim.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FoldError {
    pub nonce: String,
    pub error: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReplayResult {
    pub state: GameState,
    pub errors: Vec<FoldError>,
}

pub type FoldResult = ReplayResult;

/// Fold a recorded log from scratch, collecting rejects. A refused setup throws, so a game folded without its
/// handicaps fails loudly (R180).
pub fn fold(input: &ReplayInput) -> ReplayResult {
    let mut state = opening(input);
    let mut errors: Vec<FoldError> = Vec::new();

    for action in &input.log {
        let result = crate::reduce::reduce(&state, action);
        if let Some(error) = result.error {
            errors.push(FoldError {
                nonce: action.nonce.clone(),
                error,
            });
            continue;
        }
        state = result.state;
    }

    ReplayResult { state, errors }
}

/// `fold`'s start, a replay's step 0 (R768).
fn opening(input: &ReplayInput) -> GameState {
    let start = create_recorded_game(&CreateGameOptions {
        seed: input.seed.clone(),
        decks: input.decks.clone(),
        catalog: input.catalog.clone(),
        handicaps: input.handicaps.clone(),
        dealt: input.dealt.clone(),
        last_boards: input.last_boards.clone(),
        glitch_boards: input.glitch_boards.clone(),
        sandbox: input.sandbox,
        deck_marks: input.deck_marks.clone(),
        win_rates: input.win_rates.clone(),
        deck_sets: input.deck_sets.clone(),
        format: input.format,
        jlards: input.jlards,
    });
    crate::reduce::begin_game(&start).state
}

/// R767000: the catalog a game of `played_on` folds under in `build_version`: `None` (its own), a carried
/// one, or `earlier_patch`.
pub fn catalog_for(
    played_on: &str,
    build_version: &str,
) -> Result<Option<&'static ShippedCatalog>, ReplayRefusal> {
    if played_on == build_version {
        return Ok(None);
    }
    match shipped_catalog(played_on) {
        Some(shipped) => Ok(Some(shipped)),
        None => Err(ReplayRefusal::EarlierPatch),
    }
}

/// R768, R767000: fold a finished game and check it before any step shows: an unknown version is
/// `earlier_patch`, a hash other than `record.final_hash` `rules_changed`. Step k follows the k-th accepted
/// action. A refused setup panics, as in `fold`; the WASM binding checks first.
pub fn replay_open(input: &ReplayInput, record: &ReplayRecord, build_version: &str) -> ReplayOpen {
    let shipped = match catalog_for(&record.catalog_version, build_version) {
        Ok(shipped) => shipped,
        Err(reason) => return ReplayOpen::Refused { reason },
    };
    with_shipped(shipped, || {
        let mut state = opening(input);
        let mut checkpoints = ReplayCheckpoints {
            accepted: Vec::new(),
            states: vec![state.clone()],
            catalog_version: shipped.map(|shipped| shipped.version().to_string()),
            trails: IndexMap::new(),
        };
        for action in &input.log {
            // R10440000: a page reads a checkpoint's own step off its state, so its trail is kept here.
            let checkpoint = (checkpoints.accepted.len() + 1).is_multiple_of(REPLAY_CHECKPOINT_EVERY);
            let watched = if checkpoint {
                &crate::wire::PLAYER_IDS[..]
            } else {
                &[]
            };
            let result = crate::reduce::reduce_watched(&state, action, watched);
            if result.error.is_some() {
                continue;
            }
            state = result.state;
            checkpoints.accepted.push(action.clone());
            if checkpoints.accepted.len().is_multiple_of(REPLAY_CHECKPOINT_EVERY) {
                if let Some(kept) = state.trail.kept() {
                    checkpoints.trails.insert(checkpoints.states.len(), kept);
                }
                checkpoints.states.push(state.clone());
            }
        }
        if hash_state(&state) != record.final_hash {
            return ReplayOpen::Refused {
                reason: ReplayRefusal::RulesChanged,
            };
        }
        ReplayOpen::Ready {
            steps: checkpoints.accepted.len() + 1,
            checkpoints,
        }
    })
}

/// R767000: `run` under the checkpoints' catalog, so a `reduce` reads the fold's cards; an uncarried version
/// runs under the build's own.
pub fn under_checkpoints<T>(checkpoints: &ReplayCheckpoints, run: impl FnOnce() -> T) -> T {
    let shipped = checkpoints.catalog_version.as_deref().and_then(shipped_catalog);
    with_shipped(shipped, run)
}

/// R768: steps `[from, from + count)` as `seat` saw them (`view_for`), capped at REPLAY_PAGE_STEPS, the last
/// step and REPLAY_CHECKPOINT_EVERY `reduce` calls; the next page starts at `from + steps.len()`. `reduces`
/// counts them (a pure crate keeps no counter). R767000: under the checkpoints' catalog.
pub fn replay_page(checkpoints: &ReplayCheckpoints, seat: PlayerId, from: usize, count: usize) -> ReplayPage {
    page_as(checkpoints, |_| seat, from, count)
}

/// R768, R677: `replay_page` as the account that began in `home` saw it: from the seat it plays at `from`,
/// ending before the first step it plays the other, where the next page starts.
pub fn replay_page_from_home(
    checkpoints: &ReplayCheckpoints,
    home: PlayerId,
    from: usize,
    count: usize,
) -> ReplayPage {
    page_as(checkpoints, |state| seat_played_by(state, home), from, count)
}

/// A page under the checkpoints' catalog, seen from the seat `seat_at` reads off each state.
fn page_as(
    checkpoints: &ReplayCheckpoints,
    seat_at: impl Fn(&GameState) -> PlayerId,
    from: usize,
    count: usize,
) -> ReplayPage {
    if let Some(version) = &checkpoints.catalog_version
        && shipped_catalog(version).is_none()
    {
        return ReplayPage {
            from,
            steps: Vec::new(),
            reduces: 0,
        };
    }
    under_checkpoints(checkpoints, || page_of(checkpoints, seat_at, from, count))
}

/// `page_as`'s walk; it ends at the first shown step whose seat is not the first one's.
fn page_of(
    checkpoints: &ReplayCheckpoints,
    seat_at: impl Fn(&GameState) -> PlayerId,
    from: usize,
    count: usize,
) -> ReplayPage {
    let total = checkpoints.accepted.len() + 1;
    let wanted = count.min(REPLAY_PAGE_STEPS).min(total.saturating_sub(from));
    let mut page = ReplayPage {
        from,
        steps: Vec::new(),
        reduces: 0,
    };
    let mut at = from - from % REPLAY_CHECKPOINT_EVERY;
    let Some(mut state) = checkpoints.states.get(at / REPLAY_CHECKPOINT_EVERY).cloned() else {
        return page;
    };
    let mut page_seat = None;
    while page.steps.len() < wanted {
        if at >= from {
            let seat = seat_at(&state);
            if *page_seat.get_or_insert(seat) != seat {
                break;
            }
            page.steps.push(ReplayStep {
                step: at,
                turn: state.turn,
                view: view_for(&state, seat),
            });
            if page.steps.len() == wanted {
                break;
            }
        }
        let next = at + 1;
        let saved = if next.is_multiple_of(REPLAY_CHECKPOINT_EVERY) {
            checkpoints.states.get(next / REPLAY_CHECKPOINT_EVERY)
        } else {
            None
        };
        if let Some(saved) = saved {
            state = saved.clone();
            if let Some(kept) = checkpoints.trails.get(&(next / REPLAY_CHECKPOINT_EVERY)) {
                state.trail = crate::trail::Trail::of(kept.clone());
            }
        } else {
            let Some(action) = checkpoints.accepted.get(at) else {
                break;
            };
            if page.reduces == REPLAY_CHECKPOINT_EVERY {
                break;
            }
            // R10440000: a shown step moves its board along with its events.
            let seat = [seat_at(&state)];
            let watched = if next >= from { &seat[..] } else { &[] };
            let result = crate::reduce::reduce_watched(&state, action, watched);
            page.reduces += 1;
            if result.error.is_some() {
                break;
            }
            state = result.state;
        }
        at = next;
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn canonical_sorts_keys_and_writes_json_stringify_text() {
        let value = json!({ "b": [1, "x\n", null, true], "a": { "z": 0, "y": "×" } });
        assert_eq!(
            canonical(&value),
            r#"{"a":{"y":"×","z":0},"b":[1,"x\n",null,true]}"#
        );
        assert_eq!(canonical(&json!(2.0)), "2");
        assert_eq!(canonical(&json!("\u{1}")), r#""\u0001""#);
    }

    /// The direct writer matches `canonical(&to_value(..))` for every serde-derived shape.
    #[test]
    fn the_direct_writer_writes_what_canonical_writes() {
        use indexmap::IndexMap;

        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Inner {
            zeta: i32,
            alpha: Option<String>,
            #[serde(skip_serializing_if = "Option::is_none")]
            gone: Option<i32>,
            mid: Vec<Shape>,
        }

        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        enum Shape {
            Unit,
            Newtype(i64),
            Tuple(u8, String),
            Struct { b: bool, a: f64 },
        }

        #[derive(Serialize)]
        #[serde(tag = "type", rename_all = "camelCase")]
        enum Tagged {
            First { x: i32, a: String },
            Second(Inner),
        }

        #[derive(Serialize)]
        struct Flat {
            zed: i32,
            #[serde(flatten)]
            rest: IndexMap<String, Value>,
            #[serde(rename = "dup")]
            later: i32,
        }

        #[derive(Serialize)]
        struct Top {
            seed: String,
            applied: Vec<i32>,
            inner: Inner,
            tagged: Vec<Tagged>,
            flat: Flat,
            map: IndexMap<String, Value>,
            floats: Vec<f64>,
            ints: (i8, u64, i64),
            unit: (),
            ch: char,
            // A field present, absent, present again: each key set's order.
            more: Vec<Inner>,
        }

        let mut rest = IndexMap::new();
        rest.insert("dup".to_string(), json!("first"));
        rest.insert("b".to_string(), json!([1, 2.5, null]));
        let mut map = IndexMap::new();
        for key in ["z", "\u{ff61}", "\u{1f600}", "A", "é", "a\"b", "10", "9"] {
            map.insert(key.to_string(), json!({ "y": key, "x": [key] }));
        }
        let inner = || Inner {
            zeta: -3,
            alpha: None,
            gone: None,
            mid: vec![
                Shape::Unit,
                Shape::Newtype(-7),
                Shape::Tuple(255, "t\u{1}\n".to_string()),
                Shape::Struct { b: true, a: 2.0 },
            ],
        };
        let top = Top {
            seed: "s × − ♾ ³".to_string(),
            applied: vec![1, 2, 3],
            inner: inner(),
            tagged: vec![
                Tagged::First {
                    x: 1,
                    a: "q".to_string(),
                },
                Tagged::Second(inner()),
            ],
            flat: Flat {
                zed: 0,
                rest,
                later: 9,
            },
            map,
            floats: vec![
                0.0,
                -0.0,
                1.5,
                2.0,
                1e21,
                1e-7,
                f64::NAN,
                f64::INFINITY,
                123456789.0,
            ],
            ints: (i8::MIN, u64::MAX, i64::MIN),
            unit: (),
            ch: '\u{1f600}',
            more: vec![
                Inner {
                    gone: Some(1),
                    ..inner()
                },
                inner(),
                Inner {
                    gone: Some(2),
                    alpha: Some("a".to_string()),
                    ..inner()
                },
            ],
        };
        let value = serde_json::to_value(&top).expect("serializes");
        assert_eq!(
            direct::canonical_text(&top, &[]).as_deref(),
            Some(canonical(&value).as_str())
        );
        let mut without = value.clone();
        if let Value::Object(fields) = &mut without {
            fields.remove("applied");
            fields.remove("seed");
        }
        assert_eq!(
            direct::canonical_text(&top, &["applied", "seed"]).as_deref(),
            Some(canonical(&without).as_str())
        );
        // A `Value` itself, and a shape left to the `Value` path.
        assert_eq!(
            direct::canonical_text(&value, &[]).as_deref(),
            Some(canonical(&value).as_str())
        );
        assert_eq!(direct::canonical_text(&(1u128 << 70), &[]), None);
    }

    #[test]
    fn fnv_runs_over_utf16_code_units() {
        // FNV-1a 32 of the empty string is its offset basis.
        assert_eq!(fnv1a32_utf16(""), "811c9dc5");
        // "a" = 0x61: (0x811c9dc5 ^ 0x61) * 0x01000193 mod 2^32.
        assert_eq!(fnv1a32_utf16("a"), "e40c292c");
        // One UTF-16 unit for "×" (U+00D7), not two UTF-8 bytes.
        let by_unit = {
            let mut hash: u32 = 0x811c_9dc5;
            hash ^= 0xd7;
            hash = hash.wrapping_mul(0x0100_0193);
            format!("{hash:08x}")
        };
        assert_eq!(fnv1a32_utf16("×"), by_unit);
        // ASCII runs, two-unit characters and a surrogate pair, against the plain loop.
        let mixed = "ab × − ♾ ³ 😀 \u{ff61} z\u{10ffff}";
        let mut hash: u32 = 0x811c_9dc5;
        for unit in mixed.encode_utf16() {
            hash ^= u32::from(unit);
            hash = hash.wrapping_mul(0x0100_0193);
        }
        assert_eq!(fnv1a32_utf16(mixed), format!("{hash:08x}"));
    }
}
