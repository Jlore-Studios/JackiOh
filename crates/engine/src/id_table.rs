//! #9284: where a registry's ids sit among its entries, read on nearly every rules read (the catalog's
//! definitions, the script registry). An id is compared as four words, not hashed byte by byte and compared
//! through its heap string.

use std::num::NonZeroU32;

use crate::catalog::PAST_ID_MARK;

/// The lengths `IdKey` tells apart; a registry's few longer ids (dungeon tokens) stay in its own map.
const MIN_LEN: usize = 8;
const MAX_LEN: usize = 24;

/// An id of `MIN_LEN` to `MAX_LEN` bytes, whole: its length and its first, middle and last eight bytes,
/// which overlap and cover every byte up to `MAX_LEN`. Two such ids are equal exactly when their keys are.
#[derive(Clone, Copy, PartialEq, Eq)]
struct IdKey {
    words: [u64; 3],
    len: NonZeroU32,
}

fn word_at(bytes: &[u8], at: usize) -> Option<u64> {
    let eight: [u8; 8] = bytes.get(at..at + 8)?.try_into().ok()?;
    Some(u64::from_le_bytes(eight))
}

impl IdKey {
    fn of(id: &str) -> Option<IdKey> {
        let bytes = id.as_bytes();
        let len = bytes.len();
        if !(MIN_LEN..=MAX_LEN).contains(&len) {
            return None;
        }
        let last = len - MIN_LEN;
        Some(IdKey {
            words: [
                word_at(bytes, 0)?,
                word_at(bytes, last / 2)?,
                word_at(bytes, last)?,
            ],
            len: NonZeroU32::new(len as u32)?,
        })
    }

    /// Whether any of its bytes is `byte`: a zero byte once each word is XORed with it.
    fn holds(&self, byte: u8) -> bool {
        const ONES: u64 = 0x0101_0101_0101_0101;
        const HIGHS: u64 = 0x8080_8080_8080_8080;
        self.words.iter().any(|word| {
            let zeroed = word ^ (ONES * u64::from(byte));
            zeroed.wrapping_sub(ONES) & !zeroed & HIGHS != 0
        })
    }

    fn hash(&self) -> u64 {
        let [first, middle, last] = self.words;
        let mixed = (first ^ last.rotate_left(29)).wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ (middle ^ u64::from(self.len.get())).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed ^ (mixed >> 32)
    }
}

/// A probe's slot: some of the hash, which nearly always settles it, and the entry's place plus one (0 for
/// an empty slot), so eight share a cache line.
#[derive(Clone, Copy, Default)]
struct Slot {
    tag: u32,
    next_at: u32,
}

/// What a table says of an id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// Its place among the entries. It is no past id (R3538002).
    At(usize),
    /// No entry's, and no past id: a redacted card's placeholder, a short fused id.
    Nowhere,
    /// Not the table's to say: too short or long, or marked as a past id is.
    Unread,
}

/// Open addressing, at most half full, so a probe ends soon.
pub(crate) struct IdTable {
    slots: Vec<Slot>,
    /// Each entry's key by its place; `None` for an id the table leaves to the registry's map.
    keys: Vec<Option<IdKey>>,
}

impl IdTable {
    /// Each id's place in `ids`, those `IdKey` holds, never one with a past id's mark (R3538002).
    pub(crate) fn new<'a>(ids: impl ExactSizeIterator<Item = &'a str>) -> IdTable {
        let mut slots: Vec<Slot> = vec![Slot::default(); (ids.len().max(1) * 2).next_power_of_two()];
        let mask = slots.len() - 1;
        let keys: Vec<Option<IdKey>> = ids
            .map(|id| IdKey::of(id).filter(|_| !id.contains(PAST_ID_MARK)))
            .collect();
        for (at, key) in keys.iter().enumerate() {
            let Some(key) = key else {
                continue;
            };
            let hash = key.hash();
            let mut probe = hash as usize & mask;
            while slots[probe].next_at != 0 {
                probe = (probe + 1) & mask;
            }
            slots[probe] = Slot {
                tag: (hash >> 32) as u32,
                next_at: at as u32 + 1,
            };
        }
        IdTable { slots, keys }
    }

    pub(crate) fn place_of(&self, id: &str) -> Place {
        let Some(key) = IdKey::of(id) else {
            return Place::Unread;
        };
        let hash = key.hash();
        let mask = self.slots.len() - 1;
        let mut probe = hash as usize & mask;
        loop {
            let slot = self.slots[probe];
            if slot.next_at == 0 {
                break;
            }
            let at = slot.next_at as usize - 1;
            if slot.tag == (hash >> 32) as u32 && self.keys[at] == Some(key) {
                return Place::At(at);
            }
            probe = (probe + 1) & mask;
        }
        if key.holds(PAST_ID_MARK as u8) {
            Place::Unread
        } else {
            Place::Nowhere
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #9284: every length the table reads is told apart at every byte, and the rest are left to the map.
    #[test]
    fn an_id_is_found_at_its_place_and_no_other_id_is() {
        let ids: Vec<String> = (1..=30)
            .map(|len| (0..len).map(|at| char::from(b'a' + (at % 26) as u8)).collect())
            .collect();
        let table = IdTable::new(ids.iter().map(String::as_str));
        for (at, id) in ids.iter().enumerate() {
            let read = (MIN_LEN..=MAX_LEN).contains(&id.len());
            let (found, absent) = if read {
                (Place::At(at), Place::Nowhere)
            } else {
                (Place::Unread, Place::Unread)
            };
            assert_eq!(table.place_of(id), found, "{id}");
            for byte in 0..id.len() {
                let mut other = id.clone();
                other.replace_range(byte..=byte, "#");
                assert_eq!(table.place_of(&other), absent, "{other}");
                // R3538002: a past id is the caller's to split.
                other.replace_range(byte..=byte, "@");
                assert_eq!(table.place_of(&other), Place::Unread, "{other}");
            }
        }
        let marked = IdTable::new(["classic-001@v1"].into_iter());
        assert_eq!(marked.place_of("classic-001@v1"), Place::Unread);
        let empty = IdTable::new(std::iter::empty());
        assert_eq!(empty.place_of("classic-001"), Place::Nowhere);
    }
}
