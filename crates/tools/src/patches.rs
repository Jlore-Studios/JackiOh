//! `cargo jackioh patches`: the card patch history (B4.2, R388, R646, R1366000), with several patches
//! in flight at once: pending fragments, the check that proves them, and the promotion that ships
//! them, in ship order, each named by its tier: a major when a set ships or the owner names one
//! (R9280001), else a micro (R3944000). The
//! day's patch is `cut`, which rolls the micros since the newest major or patch into the next `v0.X.Y`.
//! The files live under `crates/cards/patches/` beside `crates/cards/catalog.json`. Surface contract:
//! docs/v0.3.0/SURFACE.md §12.
//!
//! ```text
//! cargo jackioh patches "<title>" \
//!   [--source "<issue, PR, commits>"] [--notes "<what changed>"] [--cards <id,...>] [--plays <id,...>] [--rule]
//!   [--restarts <id,...>]
//! cargo jackioh patches check
//! cargo jackioh patches ship
//! cargo jackioh patches cut [--production <ref>]       # the day's patch (R3944000)
//! cargo jackioh patches retcon [--dry-run] [--records <dir>...]   # the version retcon: retcon.rs (R1371000)
//! ```
//!
//! A branch that changes `catalog.json`, or a card's play some other way, adds one fragment,
//! `pending/<slug>.json`, with no version: `ship` names it from the patch's tier (R1366000). Its `plays`
//! and `rule` (R2455000) are never set from the diff, since only the classifier's second stage
//! (R1365000) tells a refactor from a change. R8341012: its `restarts`, cards the owner restarts with no
//! change, join the shipped `plays`. A fragment may carry the win rates of record
//! (`records`, which `cargo jackioh winrates --refresh` writes in, R3882000), and `ship` freezes them
//! as `records/<version>.json`. Branches never edit `patches.json`, the snapshots, the tables under
//! `win_rates/` and `records/`, `index.json` or `shipped.json`. `check` fails, naming the card, on an
//! entry that differs from the newest shipped snapshot without exactly one fragment's claim or is
//! claimed and does not, a `plays` id that is no shipped card, a bad `restarts` id (R8341012), a fragment that claims nothing (a kept
//! script keyed by it counts as a claim, R4844000), carries
//! win rates of record with no row, or leaves its title, sources or notes empty (R388), a player note
//! that breaks the note rules (R724001), a carried
//! version whose win-rate table is not its frozen file (R1329000), and a technical log out of shape
//! (R1369000); a changed script needs no claim, the pull request's `classify` check holds that. `ship`
//! needs full history (`fetch-depth: 0`); `patches-ship.yml` runs it after every merge that touches
//! `pending/`. No clock (CLAUDE.md rule 4): dates come from the git history. Each of `js`, `patch`,
//! `patches_io` and `versions` keeps its module (SURFACE §4.2); a function only tests call is
//! `#[cfg(test)]`, so anything else the binary stops calling shows as dead code (#2160).

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, anyhow, bail};
use indexmap::{IndexMap, IndexSet};

use self::patch::bump_sites;
use self::patches_io::{
    Catalog, CheckFragmentsArgs, NamedFragment, PatchEntry, PendingFragment, PlayerNote, RECORDS_DIR,
    ShippedEntry, check_fragments, differing_ids, fragment_name, fragment_stem, git_blob_hash,
    next_ship_name, player_note_problems, read_fragments, read_patches, read_shipped, read_snapshot,
    read_win_rates, rebuild_derived, records_path, remove_file, same_win_rates, snapshot_path, snapshot_text,
    snapshots, win_rates_path, write_json, write_records, write_snapshot, write_table,
};
use self::versions::name_by_tier;
use crate::card_lists;
use crate::classify::{self, Tier};
use jackioh_engine::wire::{HELD_SINGLE_PLAYER_SETS, SetName, set_ships};

/// The repository root, from this crate's own manifest directory (`crates/tools`), resolved at compile time.
pub(crate) fn repo_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.ancestors().nth(2).unwrap_or(manifest).to_path_buf()
}

/* js */

/// JSON and string helpers: an object that keeps its key order, a JSON parser and printer, number
/// formatting and the few regular-expression classes the tools match with (no regex crate, SURFACE §2).
pub(crate) mod js {
    use std::fmt;

    use indexmap::IndexMap;
    use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
    use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};

    /// Up to here a double is an exact integer and prints without a fraction.
    const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

    pub type Object = IndexMap<String, Json>;

    /// A JSON value whose objects keep insertion order: serde_json's `Value` sorts keys (no
    /// `preserve_order`, SURFACE §2), but the patch history compares catalog entries byte for byte, key
    /// order included. A repeated key keeps its first place and last value; numbers are doubles. `==`
    /// ignores key order; `stringify` equality does not.
    #[derive(Clone, Debug, PartialEq)]
    pub enum Json {
        Null,
        Bool(bool),
        Number(f64),
        String(String),
        Array(Vec<Json>),
        Object(Object),
    }

    impl Json {
        pub fn as_str(&self) -> Option<&str> {
            match self {
                Json::String(text) => Some(text),
                _ => None,
            }
        }

        pub fn as_f64(&self) -> Option<f64> {
            match self {
                Json::Number(n) => Some(*n),
                _ => None,
            }
        }

        pub fn as_array(&self) -> Option<&Vec<Json>> {
            match self {
                Json::Array(items) => Some(items),
                _ => None,
            }
        }

        pub fn as_object(&self) -> Option<&Object> {
            match self {
                Json::Object(object) => Some(object),
                _ => None,
            }
        }

        pub fn is_integer(&self) -> bool {
            matches!(self, Json::Number(n) if n.is_finite() && n.fract() == 0.0)
        }
    }

    impl From<&str> for Json {
        fn from(text: &str) -> Json {
            Json::String(text.to_string())
        }
    }

    impl From<String> for Json {
        fn from(text: String) -> Json {
            Json::String(text)
        }
    }

    impl From<i32> for Json {
        fn from(n: i32) -> Json {
            Json::Number(f64::from(n))
        }
    }

    impl From<bool> for Json {
        fn from(b: bool) -> Json {
            Json::Bool(b)
        }
    }

    impl From<Object> for Json {
        fn from(object: Object) -> Json {
            Json::Object(object)
        }
    }

    impl From<Vec<Json>> for Json {
        fn from(items: Vec<Json>) -> Json {
            Json::Array(items)
        }
    }

    struct JsonVisitor;

    impl<'de> Visitor<'de> for JsonVisitor {
        type Value = Json;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("any JSON value")
        }

        fn visit_bool<E: de::Error>(self, v: bool) -> Result<Json, E> {
            Ok(Json::Bool(v))
        }

        fn visit_i64<E: de::Error>(self, v: i64) -> Result<Json, E> {
            Ok(Json::Number(v as f64))
        }

        fn visit_u64<E: de::Error>(self, v: u64) -> Result<Json, E> {
            Ok(Json::Number(v as f64))
        }

        fn visit_f64<E: de::Error>(self, v: f64) -> Result<Json, E> {
            Ok(Json::Number(v))
        }

        fn visit_str<E: de::Error>(self, v: &str) -> Result<Json, E> {
            Ok(Json::String(v.to_string()))
        }

        fn visit_string<E: de::Error>(self, v: String) -> Result<Json, E> {
            Ok(Json::String(v))
        }

        fn visit_unit<E: de::Error>(self) -> Result<Json, E> {
            Ok(Json::Null)
        }

        fn visit_none<E: de::Error>(self) -> Result<Json, E> {
            Ok(Json::Null)
        }

        fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Json, D::Error> {
            Json::deserialize(deserializer)
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Json, A::Error> {
            let mut items = Vec::new();
            while let Some(item) = seq.next_element::<Json>()? {
                items.push(item);
            }
            Ok(Json::Array(items))
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Json, A::Error> {
            let mut object = Object::new();
            while let Some((key, value)) = map.next_entry::<String, Json>()? {
                object.insert(key, value);
            }
            Ok(Json::Object(object))
        }
    }

    impl<'de> Deserialize<'de> for Json {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Json, D::Error> {
            deserializer.deserialize_any(JsonVisitor)
        }
    }

    impl Serialize for Json {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            match self {
                Json::Null => serializer.serialize_unit(),
                Json::Bool(b) => serializer.serialize_bool(*b),
                // `JSON.stringify(NaN)` is `null`; an integral double prints with no fraction.
                Json::Number(n) if !n.is_finite() => serializer.serialize_unit(),
                Json::Number(n) if n.fract() == 0.0 && n.abs() <= MAX_SAFE_INTEGER => {
                    serializer.serialize_i64(*n as i64)
                }
                Json::Number(n) => serializer.serialize_f64(*n),
                Json::String(text) => serializer.serialize_str(text),
                Json::Array(items) => {
                    let mut seq = serializer.serialize_seq(Some(items.len()))?;
                    for item in items {
                        seq.serialize_element(item)?;
                    }
                    seq.end()
                }
                Json::Object(object) => {
                    let mut map = serializer.serialize_map(Some(object.len()))?;
                    for (key, value) in object {
                        map.serialize_entry(key, value)?;
                    }
                    map.end()
                }
            }
        }
    }

    pub fn parse(text: &str) -> serde_json::Result<Json> {
        serde_json::from_str(text)
    }

    pub fn stringify<T: serde::Serialize + ?Sized>(value: &T) -> String {
        serde_json::to_string(value).unwrap_or_else(|error| panic!("JSON.stringify: {error}"))
    }

    pub fn stringify_pretty<T: serde::Serialize + ?Sized>(value: &T) -> String {
        serde_json::to_string_pretty(value).unwrap_or_else(|error| panic!("JSON.stringify: {error}"))
    }

    /// R5289000: JSON laid out a record per line, its records `depth` levels down (`json_layout.rs`),
    /// with its final newline; `format_json.rs` names each file's depth.
    pub fn stringify_records<T: serde::Serialize + ?Sized>(value: &T, depth: usize) -> String {
        crate::json_layout::layout(&stringify(value), depth)
    }

    /// Integers print as integers; a fraction as Rust's shortest round-trip form, which equals JS's for
    /// every number the catalog holds.
    pub fn number_string(n: f64) -> String {
        if n.is_nan() {
            return "NaN".to_string();
        }
        if n.is_infinite() {
            return if n > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
        }
        if n.fract() == 0.0 && n.abs() <= MAX_SAFE_INTEGER {
            return (n as i64).to_string();
        }
        format!("{n}")
    }

    pub fn to_js_string(value: Option<&Json>) -> String {
        match value {
            None => "undefined".to_string(),
            Some(Json::Null) => "null".to_string(),
            Some(Json::Bool(b)) => b.to_string(),
            Some(Json::Number(n)) => number_string(*n),
            Some(Json::String(text)) => text.clone(),
            Some(Json::Array(items)) => join(items, ","),
            Some(Json::Object(_)) => "[object Object]".to_string(),
        }
    }

    pub fn join(items: &[Json], separator: &str) -> String {
        items
            .iter()
            .map(|item| match item {
                Json::Null => String::new(),
                other => to_js_string(Some(other)),
            })
            .collect::<Vec<_>>()
            .join(separator)
    }

    /// A JavaScript line terminator: what `.` never matches and what `^` and `$` stand next to under
    /// the `m` flag.
    pub fn is_line_terminator(c: char) -> bool {
        matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
    }

    pub fn is_digits(text: &str) -> bool {
        !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
    }

    /// One match of `@jackioh/shared`'s `PARAM_PLACEHOLDER`
    /// (`/\{([A-Za-z][A-Za-z0-9]*)(?:\|([^|{}]*)\|([^|{}]*))?\}/g`): its byte span, its key and, for
    /// the agreeing form `{key|singular|plural}` (R482), both wordings.
    pub struct Placeholder<'t> {
        pub start: usize,
        pub end: usize,
        pub key: &'t str,
        pub words: Option<(&'t str, &'t str)>,
    }

    /// `PARAM_PLACEHOLDER` anchored at `start` (which holds `{`); the key is maximal, so no backtracking.
    fn placeholder_at(text: &str, start: usize) -> Option<Placeholder<'_>> {
        let bytes = text.as_bytes();
        let mut at = start + 1;
        if !bytes.get(at).is_some_and(u8::is_ascii_alphabetic) {
            return None;
        }
        let key_start = at;
        at += 1;
        while bytes.get(at).is_some_and(u8::is_ascii_alphanumeric) {
            at += 1;
        }
        let key = &text[key_start..at];
        match bytes.get(at) {
            Some(b'}') => Some(Placeholder {
                start,
                end: at + 1,
                key,
                words: None,
            }),
            Some(b'|') => {
                let word_end = |from: usize| {
                    let mut to = from;
                    while bytes.get(to).is_some_and(|b| !matches!(b, b'|' | b'{' | b'}')) {
                        to += 1;
                    }
                    to
                };
                let one_start = at + 1;
                let one_end = word_end(one_start);
                if bytes.get(one_end) != Some(&b'|') {
                    return None;
                }
                let many_start = one_end + 1;
                let many_end = word_end(many_start);
                if bytes.get(many_end) != Some(&b'}') {
                    return None;
                }
                Some(Placeholder {
                    start,
                    end: many_end + 1,
                    key,
                    words: Some((&text[one_start..one_end], &text[many_start..many_end])),
                })
            }
            _ => None,
        }
    }

    /// Every non-overlapping match of `PARAM_PLACEHOLDER`, left to right.
    pub fn placeholder_spans(text: &str) -> Vec<Placeholder<'_>> {
        let mut out = Vec::new();
        let mut at = 0;
        while let Some(offset) = text[at..].find('{') {
            let start = at + offset;
            match placeholder_at(text, start) {
                Some(found) => {
                    at = found.end;
                    out.push(found);
                }
                None => at = start + 1,
            }
        }
        out
    }
}

/* patch */

/// Every file that carries the catalog version (B4.2, R388, R646): `patches ship` bumps them to the
/// newest shipped patch, and the patch tests hold them to it. Every binary compiles the version in from
/// `patches.json` (SURFACE §11.3); the string lives on only in the server's `.env.example` (which the
/// deploy rehearsal, `crates/server/tests/deploy/rehearse.sh`, reads as the version the image must serve)
/// and, when the web build names it, `apps/web/.env.production`'s `VITE_CATALOG_VERSION`.
pub mod patch {
    use std::fs;
    use std::path::Path;

    use anyhow::{Context as _, bail};

    use super::js::is_line_terminator;
    #[cfg(test)]
    use jackioh_engine::wire::is_js_space;

    #[derive(Clone, Copy, Debug)]
    pub enum SitePattern {
        /// The first line that starts with the key (`CATALOG_VERSION=`); the key is kept.
        Line(&'static str),
    }

    /// One file that carries the catalog version. An `optional` site is skipped when it does not carry
    /// it; every other site must.
    #[derive(Clone, Copy, Debug)]
    pub struct VersionSite {
        pub file: &'static str,
        pub pattern: SitePattern,
        pub optional: bool,
    }

    pub const VERSION_SITES: &[VersionSite] = &[
        VersionSite {
            file: "crates/server/.env.example",
            pattern: SitePattern::Line("CATALOG_VERSION="),
            optional: false,
        },
        VersionSite {
            file: "apps/web/.env.production",
            pattern: SitePattern::Line("VITE_CATALOG_VERSION="),
            optional: true,
        },
    ];

    struct SiteMatch {
        #[cfg_attr(
            not(test),
            expect(
                dead_code,
                reason = "read only by `versions_at_sites`, which only the tests call"
            )
        )]
        start: usize,
        value_start: usize,
        end: usize,
    }

    impl SitePattern {
        fn locate(self, text: &str) -> Option<SiteMatch> {
            match self {
                SitePattern::Line(key) => locate_line(text, key),
            }
        }
    }

    fn locate_line(text: &str, key: &str) -> Option<SiteMatch> {
        let mut starts = vec![0];
        for (at, c) in text.char_indices() {
            if is_line_terminator(c) {
                starts.push(at + c.len_utf8());
            }
        }
        starts
            .into_iter()
            .find(|start| text[*start..].starts_with(key))
            .map(|start| {
                let value_start = start + key.len();
                let end = text[value_start..]
                    .char_indices()
                    .find(|(_, c)| is_line_terminator(*c))
                    .map_or(text.len(), |(at, _)| value_start + at);
                SiteMatch {
                    start,
                    value_start,
                    end,
                }
            })
    }

    #[cfg(test)]
    fn non_space_length(text: &str) -> usize {
        text.char_indices()
            .find(|(_, c)| is_js_space(*c))
            .map_or(text.len(), |(at, _)| at)
    }

    #[cfg(test)]
    fn version_in(matched: &str) -> Option<String> {
        for (at, _) in matched.char_indices() {
            let rest = &matched[at..];
            if let Some(inner) = rest.strip_prefix('"')
                && let Some(length) = inner.find('"')
                && length > 0
            {
                return Some(inner[..length].to_string());
            }
            if let Some(inner) = rest.strip_prefix('=')
                && non_space_length(inner) > 0
            {
                return Some(inner[..non_space_length(inner)].to_string());
            }
        }
        None
    }

    #[cfg(test)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct SiteVersion {
        pub file: &'static str,
        pub version: Option<String>,
    }

    #[cfg(test)]
    pub fn versions_at_sites(repo_root: &Path) -> anyhow::Result<Vec<SiteVersion>> {
        let mut out = Vec::new();
        for site in VERSION_SITES {
            let path = repo_root.join(site.file);
            let text = match fs::read_to_string(&path) {
                Ok(text) => text,
                Err(_) if site.optional => continue,
                Err(error) => return Err(error).with_context(|| format!("{}: cannot be read", site.file)),
            };
            let found = site.pattern.locate(&text);
            if found.is_none() && site.optional {
                continue;
            }
            let version = found.and_then(|found| version_in(&text[found.start..found.end]));
            out.push(SiteVersion {
                file: site.file,
                version,
            });
        }
        Ok(out)
    }

    /// Rewrites `CATALOG_VERSION` everywhere the string lives (promotion bumps it, R646). Every site is
    /// read and matched before the first is written, so a missing site leaves all alone.
    pub fn bump_sites(version: &str, repo_root: &Path) -> anyhow::Result<()> {
        let mut rewritten = Vec::new();
        for site in VERSION_SITES {
            let path = repo_root.join(site.file);
            let text = match fs::read_to_string(&path) {
                Ok(text) => text,
                Err(_) if site.optional => continue,
                Err(error) => return Err(error).with_context(|| format!("{}: cannot be read", site.file)),
            };
            let Some(found) = site.pattern.locate(&text) else {
                if site.optional {
                    continue;
                }
                bail!("{}: no CATALOG_VERSION to rewrite", site.file);
            };
            let mut next = String::with_capacity(text.len() + version.len());
            next.push_str(&text[..found.value_start]);
            next.push_str(version);
            next.push_str(&text[found.end..]);
            rewritten.push((path, next));
        }
        for (path, text) in rewritten {
            fs::write(&path, text).with_context(|| format!("{} cannot be written", path.display()))?;
        }
        Ok(())
    }
}

/* patches_io */

/// The card patch history on disk (B4.2, R388, R646): `crates/cards/patches/`.
///
/// ```text
///   patches.json       every shipped patch in ship order: { version, date, title, source, notes,
///                      player, changes }; `player` is what players read (R724001)
///   deltas/<version>.json  what that patch changed from the one before it: { set, unset } (R5268000)
///   order.json         every card id ever shipped, in the order each snapshot lists its own
///   index.json         GENERATED: for each card id, the versions in which it was added or changed
///   shipped.json       every shipped patch's { version, commit, blob }: the commit that shipped it
///                      and the git blob hash of its snapshot's bytes, so the workflow writes data,
///                      not source
///   pending/           one fragment per patch being built: { version, title, sources, notes, player,
///                      cards }
/// ```
///
/// The order of patches is `patches.json`'s and nothing else: a version is an opaque string, compared
/// for equality only (R105, R388). `changes` and `index.json` are derived from the snapshots
/// (`rebuild_derived`); shipped snapshots are never amended. A snapshot, the whole catalog as its patch
/// left it, is the fold of its delta and every one before it (`read_snapshot`, `snapshots`; R5268000),
/// never a file of its own. I/O lives in the tools (CLAUDE.md rule 4).
pub mod patches_io {
    use std::fs;
    use std::path::{Path, PathBuf};

    use anyhow::{Context as _, anyhow, bail};
    use indexmap::{IndexMap, IndexSet};
    use jackioh_engine::WinRateTable;
    use serde::{Deserialize, Serialize};

    use super::js::{self, Json, Object};
    use crate::classify::Tier;

    #[cfg(test)]
    pub fn patches_dir() -> PathBuf {
        super::repo_root().join("crates/cards/patches")
    }

    #[cfg(test)]
    pub fn patches_json() -> PathBuf {
        patches_dir().join("patches.json")
    }

    #[cfg(test)]
    pub fn index_json() -> PathBuf {
        patches_dir().join("index.json")
    }

    #[cfg(test)]
    pub fn pending_dir() -> PathBuf {
        patches_dir().join("pending")
    }

    #[cfg(test)]
    pub fn shipped_json() -> PathBuf {
        patches_dir().join("shipped.json")
    }

    pub type Catalog = IndexMap<String, Object>;

    #[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    #[serde(rename_all = "camelCase")]
    pub enum ChangeKind {
        Added,
        Removed,
        Changed,
    }

    /// One card's line in a patch: added, changed (with the fields that moved) or removed. A struct, not
    /// a tagged enum, so it writes `{ id, name, kind, fields }` in `patches.json`'s order.
    #[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
    #[serde(rename_all = "camelCase")]
    pub struct PatchChange {
        pub id: String,
        pub name: String,
        pub kind: ChangeKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub fields: Option<Vec<String>>,
    }

    impl PatchChange {
        pub fn added(id: &str, name: &str) -> PatchChange {
            PatchChange {
                id: id.to_string(),
                name: name.to_string(),
                kind: ChangeKind::Added,
                fields: None,
            }
        }

        pub fn removed(id: &str, name: &str) -> PatchChange {
            PatchChange {
                id: id.to_string(),
                name: name.to_string(),
                kind: ChangeKind::Removed,
                fields: None,
            }
        }

        pub fn changed(id: &str, name: &str, fields: Vec<String>) -> PatchChange {
            PatchChange {
                id: id.to_string(),
                name: name.to_string(),
                kind: ChangeKind::Changed,
                fields: Some(fields),
            }
        }

        #[cfg(test)]
        pub fn fields(&self) -> &[String] {
            self.fields.as_deref().unwrap_or(&[])
        }
    }

    /// R724001: what players read of a patch, apart from its record: a short title and one fact per line.
    #[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
    #[serde(rename_all = "camelCase")]
    pub struct PlayerNote {
        pub title: String,
        /// Cards, tokens, keywords and tags the patch brings.
        #[serde(default)]
        pub new: Vec<String>,
        /// A cost, stat, number or rarity moved, written from and to.
        #[serde(default)]
        pub balance: Vec<String>,
        /// How a card or rule plays.
        #[serde(default)]
        pub changes: Vec<String>,
        /// Wording only.
        #[serde(default)]
        pub text: Vec<String>,
        #[serde(default)]
        pub fixes: Vec<String>,
    }

    /// R724001: the longest line a player note may hold, in characters.
    pub const PLAYER_LINE_MAX: usize = 200;

    impl PlayerNote {
        pub fn lines(&self) -> impl Iterator<Item = &String> {
            self.new
                .iter()
                .chain(&self.balance)
                .chain(&self.changes)
                .chain(&self.text)
                .chain(&self.fixes)
        }
    }

    /// Whether `text` names a ruling: an `R` with no letter or digit before it, then ASCII digits
    /// with no letter or digit after them ("R656", "(R1320)"; never "R2D2" or "Radiant").
    fn cites_a_ruling(text: &str) -> bool {
        let chars: Vec<char> = text.chars().collect();
        (0..chars.len()).any(|at| {
            if chars[at] != 'R' || (at > 0 && chars[at - 1].is_alphanumeric()) {
                return false;
            }
            let digits = chars[at + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
            digits > 0 && chars.get(at + 1 + digits).is_none_or(|c| !c.is_alphanumeric())
        })
    }

    /// R724001: every way a player note is not one players can read, or [] when it is.
    pub fn player_note_problems(note: &PlayerNote) -> Vec<String> {
        let mut problems = Vec::new();
        if note.title.trim().is_empty() {
            problems.push("has no title".to_string());
        }
        if note.lines().next().is_none() {
            problems.push("has no line".to_string());
        }
        if note.lines().any(|line| line.trim().is_empty()) {
            problems.push("has an empty line".to_string());
        }
        for text in std::iter::once(&note.title).chain(note.lines()) {
            if cites_a_ruling(text) {
                problems.push(format!("cites a ruling in \"{text}\""));
            }
            if text
                .char_indices()
                .any(|(at, c)| c == '#' && text[at + 1..].starts_with(|next: char| next.is_ascii_digit()))
            {
                problems.push(format!("cites an issue or card number in \"{text}\""));
            }
            if text.contains('§') {
                problems.push(format!("cites the spec in \"{text}\""));
            }
        }
        for line in note.lines() {
            if line.chars().count() > PLAYER_LINE_MAX {
                problems.push(format!(
                    "has a line over {PLAYER_LINE_MAX} characters: \"{line}\""
                ));
            }
        }
        problems
    }

    #[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
    #[serde(rename_all = "camelCase")]
    pub struct PatchEntry {
        /// The catalog version this patch set, e.g. "v0.2.0" (R388). Opaque (R105).
        pub version: String,
        pub date: String,
        pub title: String,
        pub source: String,
        pub notes: String,
        /// R724001: what players read of the patch on the Patch notes page, apart from this record.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub player: Option<PlayerNote>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub commits: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub reconstructed: Option<bool>,
        /// R1366000: the tier `patches ship` named this patch's version from; read instead of parsing
        /// the version (R105). Absent on patches shipped before it was recorded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub tier: Option<Tier>,
        /// R1366000: the sorted card families that play differently in this patch (R1365000), and
        /// (R8341012) the ones `restarts` names, so their statistics restart too.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub plays: Option<Vec<String>>,
        /// R8341012: the families in `plays` restarted with no change; none on a cut.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub restarts: Option<Vec<String>>,
        /// R2529000: a system the owner names (`classify::SYSTEM_RELEASES`) alone made this patch one.
        /// Never set since R3944000, which ships a system as a micro.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        pub system: bool,
        /// R3944000: the micros this major or daily patch rolls up, oldest first, which the Patch notes
        /// page nests under it. Absent before #3944 and on a micro.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub includes: Option<Vec<String>>,
        /// R4779000: the stem of the pending fragment this version shipped from, which a kept script's
        /// `"fragment:<stem>"` key names. Absent before #4779 and on a cut.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub fragment: Option<String>,
        /// GENERATED from the snapshots: every card the patch added, changed or removed.
        #[serde(default)]
        pub changes: Vec<PatchChange>,
    }

    /// `/^[A-Za-z0-9][A-Za-z0-9._-]*$/`: a name a snapshot file may carry.
    fn is_snapshot_name(version: &str) -> bool {
        let mut bytes = version.bytes();
        bytes.next().is_some_and(|b| b.is_ascii_alphanumeric())
            && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    }

    pub fn snapshot_path(version: &str, dir: &Path) -> anyhow::Result<PathBuf> {
        if !is_snapshot_name(version) {
            bail!("\"{version}\" is not a patch version (letters, digits, \".\", \"_\" and \"-\")");
        }
        Ok(dir.join(format!("{version}.json")))
    }

    pub fn read_patches(path: &Path) -> anyhow::Result<Vec<PatchEntry>> {
        let text = fs::read_to_string(path).with_context(|| format!("{} cannot be read", path.display()))?;
        serde_json::from_str(&text).with_context(|| format!("{} is not a patch list", path.display()))
    }

    pub const DELTAS_DIR: &str = "deltas";

    pub const ORDER_FILE: &str = "order.json";

    /// R5268000: what one shipped version changed from the one before it in `patches.json`'s order:
    /// the entries it added or changed, whole and in its own order (`set`), and the ids it removed
    /// (`unset`). The first version's delta sets every card it shipped.
    #[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
    pub struct Delta {
        #[serde(default)]
        pub set: Catalog,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub unset: Vec<String>,
    }

    pub fn delta_path(version: &str, dir: &Path) -> anyhow::Result<PathBuf> {
        snapshot_path(version, &dir.join(DELTAS_DIR))
    }

    pub fn read_delta(version: &str, dir: &Path) -> anyhow::Result<Delta> {
        let path = delta_path(version, dir)?;
        let text = fs::read_to_string(&path).with_context(|| format!("{} cannot be read", path.display()))?;
        serde_json::from_str(&text).with_context(|| format!("{} is not a delta", path.display()))
    }

    pub fn read_order(dir: &Path) -> anyhow::Result<IndexSet<String>> {
        let path = dir.join(ORDER_FILE);
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text)
                .with_context(|| format!("{} is not a list of ids", path.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(IndexSet::new()),
            Err(error) => Err(error).with_context(|| format!("{} cannot be read", path.display())),
        }
    }

    /// R5268000: the delta that turns `previous` (none before the first version) into `snapshot`:
    /// every entry whose bytes differ, key order included, and every id `snapshot` dropped.
    pub fn delta_between(previous: Option<&Catalog>, snapshot: &Catalog) -> Delta {
        let set = snapshot
            .iter()
            .filter(|(id, entry)| {
                previous
                    .and_then(|previous| previous.get(*id))
                    .is_none_or(|was| js::stringify(was) != js::stringify(*entry))
            })
            .map(|(id, entry)| (id.clone(), entry.clone()))
            .collect();
        let unset = previous.map_or_else(Vec::new, |previous| {
            previous
                .keys()
                .filter(|id| !snapshot.contains_key(*id))
                .cloned()
                .collect()
        });
        Delta { set, unset }
    }

    /// R5268000: applies `delta` to `catalog`, which then lists its ids in `order`'s order.
    pub fn apply_delta(catalog: &mut Catalog, delta: &Delta, order: &IndexSet<String>) -> anyhow::Result<()> {
        for id in &delta.unset {
            catalog.shift_remove(id);
        }
        let mut added = false;
        for (id, entry) in &delta.set {
            if !order.contains(id) {
                bail!("\"{id}\" has no place in {ORDER_FILE}");
            }
            added |= catalog.insert(id.clone(), entry.clone()).is_none();
        }
        if added {
            catalog.sort_by(|a, _, b, _| order.get_index_of(a).cmp(&order.get_index_of(b)));
        }
        Ok(())
    }

    /// R5268000: puts each id of `snapshot` that `order` lacks right after the id before it in
    /// `snapshot`, then fails unless `order` lists `snapshot`'s ids in `snapshot`'s order: a version
    /// may add and remove cards, never move a shipped one.
    pub fn merge_order(order: &mut IndexSet<String>, snapshot: &Catalog) -> anyhow::Result<()> {
        let mut after: Option<usize> = None;
        for id in snapshot.keys() {
            let at = match order.get_index_of(id) {
                Some(at) => at,
                None => {
                    let at = after.map_or(0, |after| after + 1);
                    order.shift_insert(at, id.clone());
                    at
                }
            };
            after = Some(at);
        }
        let listed: Vec<&String> = order.iter().filter(|id| snapshot.contains_key(*id)).collect();
        if !listed.iter().copied().eq(snapshot.keys()) {
            bail!(
                "the snapshot lists shipped cards in another order than {ORDER_FILE}: a version never moves a shipped card"
            );
        }
        Ok(())
    }

    /// R5268000: the bytes a snapshot rebuilds to, which `shipped.json`'s `blob` hashes (R646).
    pub fn snapshot_text(snapshot: &Catalog) -> String {
        format!("{}\n", js::stringify_pretty(snapshot))
    }

    /// R5268000: writes `version`'s delta from `previous` (the snapshot of the version before it, none
    /// for the first) to `snapshot`, placing its new ids in `order.json`. Returns the snapshot's text.
    pub fn write_snapshot(
        version: &str,
        dir: &Path,
        previous: Option<&Catalog>,
        snapshot: &Catalog,
    ) -> anyhow::Result<String> {
        let mut order = read_order(dir)?;
        merge_order(&mut order, snapshot).with_context(|| format!("{version} cannot be written"))?;
        fs::create_dir_all(dir.join(DELTAS_DIR))
            .with_context(|| format!("{} cannot be created", dir.join(DELTAS_DIR).display()))?;
        write_json(&dir.join(ORDER_FILE), &order)?;
        write_records(
            &delta_path(version, dir)?,
            &delta_between(previous, snapshot),
            crate::format_json::DELTA_DEPTH,
        )?;
        Ok(snapshot_text(snapshot))
    }

    pub fn snapshots(dir: &Path) -> anyhow::Result<Snapshots> {
        let versions: Vec<String> = read_patches(&dir.join("patches.json"))?
            .into_iter()
            .map(|patch| patch.version)
            .collect();
        Ok(Snapshots {
            dir: dir.to_path_buf(),
            order: read_order(dir)?,
            versions: versions.into_iter(),
            current: Catalog::new(),
        })
    }

    pub struct Snapshots {
        dir: PathBuf,
        order: IndexSet<String>,
        versions: std::vec::IntoIter<String>,
        current: Catalog,
    }

    /// R5268000: one version of the walk as what it did to the catalog before it, so a caller costs only
    /// the entries it changed.
    pub struct Step {
        pub version: String,
        pub delta: Delta,
        /// The entries `delta` names as they were before it, in that catalog's order; an id it sets or
        /// drops that was not there has none.
        pub was: Catalog,
    }

    impl Snapshots {
        /// The next version, its catalog left in `current` rather than cloned out of the walk.
        pub fn advance(&mut self) -> Option<anyhow::Result<Step>> {
            let version = self.versions.next()?;
            Some(
                self.step(&version)
                    .map(|(delta, was)| Step { version, delta, was }),
            )
        }

        /// The catalog as the last version `advance` gave left it.
        pub fn current(&self) -> &Catalog {
            &self.current
        }

        pub fn until(mut self, version: &str) -> anyhow::Result<Catalog> {
            loop {
                let Some(next) = self.versions.next() else {
                    bail!("{version} is no shipped version in patches.json");
                };
                self.step(&next)?;
                if next == version {
                    return Ok(self.current);
                }
            }
        }

        fn step(&mut self, version: &str) -> anyhow::Result<(Delta, Catalog)> {
            let delta = read_delta(version, &self.dir)?;
            let mut named: Vec<(usize, &String, &Object)> = delta
                .unset
                .iter()
                .chain(delta.set.keys())
                .filter_map(|id| self.current.get_full(id))
                .collect();
            named.sort_by_key(|(at, ..)| *at);
            let was: Catalog = named
                .into_iter()
                .map(|(_, id, entry)| (id.clone(), entry.clone()))
                .collect();
            apply_delta(&mut self.current, &delta, &self.order)
                .with_context(|| format!("{version}'s delta"))?;
            Ok((delta, was))
        }
    }

    impl Iterator for Snapshots {
        type Item = anyhow::Result<(String, Catalog)>;

        fn next(&mut self) -> Option<Self::Item> {
            Some(self.advance()?.map(|step| (step.version, self.current.clone())))
        }
    }

    pub fn read_snapshot(version: &str, dir: &Path) -> anyhow::Result<Catalog> {
        snapshots(dir)?.until(version)
    }

    /// R5268000: the shipped versions whose snapshot file was formatted by hand, so the `blob` in
    /// `shipped.json` hashes bytes the fold does not rebuild (git keeps the original under that blob).
    #[cfg(test)]
    pub const HAND_FORMATTED: &[&str] = &["v0.4.0b", "v0.4.0c", "v0.4.0d"];

    /// R5268000: `patches encode`. Every whole-catalog snapshot file still under `dir` (`<version>.json`)
    /// becomes that version's delta and its ids join `order.json`. Each is proved (the fold gives the
    /// snapshot back, the same entries in the same order) before any is deleted. A version with no such
    /// file keeps its delta. Returns the versions encoded; a second run encodes none.
    pub fn encode_history(dir: &Path) -> anyhow::Result<Vec<String>> {
        let versions: Vec<String> = read_patches(&dir.join("patches.json"))?
            .into_iter()
            .map(|patch| patch.version)
            .collect();
        let mut order = read_order(dir)?;
        let mut folded = Catalog::new();
        let mut encoded = Vec::new();
        for version in versions {
            let legacy = snapshot_path(&version, dir)?;
            let delta = if legacy.exists() {
                let text = fs::read_to_string(&legacy)
                    .with_context(|| format!("{} cannot be read", legacy.display()))?;
                let snapshot: Catalog = serde_json::from_str(&text)
                    .with_context(|| format!("{} is not a catalog", legacy.display()))?;
                merge_order(&mut order, &snapshot)
                    .with_context(|| format!("{} cannot be encoded", legacy.display()))?;
                let delta = delta_between(Some(&folded).filter(|folded| !folded.is_empty()), &snapshot);
                let mut check = folded.clone();
                apply_delta(&mut check, &delta, &order)?;
                if snapshot_text(&check) != snapshot_text(&snapshot) {
                    bail!("{}: its delta does not fold back to it", legacy.display());
                }
                fs::create_dir_all(dir.join(DELTAS_DIR))
                    .with_context(|| format!("{} cannot be created", dir.join(DELTAS_DIR).display()))?;
                write_records(
                    &delta_path(&version, dir)?,
                    &delta,
                    crate::format_json::DELTA_DEPTH,
                )?;
                encoded.push(legacy);
                delta
            } else {
                read_delta(&version, dir)?
            };
            apply_delta(&mut folded, &delta, &order).with_context(|| format!("{version}'s delta"))?;
        }
        if encoded.is_empty() {
            return Ok(Vec::new());
        }
        write_json(&dir.join(ORDER_FILE), &order)?;
        let mut names = Vec::with_capacity(encoded.len());
        for legacy in encoded {
            fs::remove_file(&legacy).with_context(|| format!("{} cannot be removed", legacy.display()))?;
            names.push(
                legacy
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or_default()
                    .to_string(),
            );
        }
        Ok(names)
    }

    /// R1329000: the file holding the win-rate table `version` shipped with, through
    /// `win_rates/versions.json` (R5268001); a version with no table names a file that is not there.
    pub fn win_rates_path(version: &str, dir: &Path) -> anyhow::Result<PathBuf> {
        table_path(version, &dir.join("win_rates"))
    }

    /// R5268001: the file in a folder of per-version tables (`win_rates/`, `card_metrics/`) that maps
    /// each version to the file holding its bytes, so an unchanged table is kept once.
    pub const TABLE_VERSIONS_FILE: &str = "versions.json";

    pub fn read_table_map(folder: &Path) -> anyhow::Result<IndexMap<String, String>> {
        let path = folder.join(TABLE_VERSIONS_FILE);
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text)
                .with_context(|| format!("{} is not a map of versions", path.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(IndexMap::new()),
            Err(error) => Err(error).with_context(|| format!("{} cannot be read", path.display())),
        }
    }

    pub fn table_path(version: &str, folder: &Path) -> anyhow::Result<PathBuf> {
        let map = read_table_map(folder)?;
        snapshot_path(map.get(version).map_or(version, String::as_str), folder)
    }

    pub fn write_table(
        version: &str,
        previous: Option<&str>,
        folder: &Path,
        text: &str,
    ) -> anyhow::Result<()> {
        fs::create_dir_all(folder).with_context(|| format!("{} cannot be created", folder.display()))?;
        let mut map = read_table_map(folder)?;
        let shared = match previous.and_then(|previous| map.get(previous)) {
            Some(stem) if fs::read_to_string(snapshot_path(stem, folder)?).ok().as_deref() == Some(text) => {
                Some(stem.clone())
            }
            _ => None,
        };
        let stem = match shared {
            Some(stem) => stem,
            None => {
                let path = snapshot_path(version, folder)?;
                fs::write(&path, text).with_context(|| format!("{} cannot be written", path.display()))?;
                version.to_string()
            }
        };
        map.insert(version.to_string(), stem);
        write_records(
            &folder.join(TABLE_VERSIONS_FILE),
            &map,
            crate::format_json::TABLE_VERSIONS_DEPTH,
        )
    }

    /// R5268001: `patches encode`'s pass over a table folder. In `versions`' order, every version with a
    /// file of its own joins `versions.json`, and one whose file has the same bytes as the one before it is
    /// mapped to that file and its own deleted. Returns how many files it deleted; a second run deletes none.
    pub fn encode_tables(folder: &Path, versions: &[String]) -> anyhow::Result<usize> {
        if !folder.is_dir() {
            return Ok(0);
        }
        let mut map = read_table_map(folder)?;
        let mut removed = Vec::new();
        let mut previous: Option<(String, String)> = None;
        for version in versions {
            let own = snapshot_path(version, folder)?;
            let text = if own.exists() && map.get(version).is_none_or(|stem| stem == version) {
                let text =
                    fs::read_to_string(&own).with_context(|| format!("{} cannot be read", own.display()))?;
                match &previous {
                    Some((stem, before)) if *before == text => {
                        map.insert(version.clone(), stem.clone());
                        removed.push(own);
                    }
                    _ => {
                        map.insert(version.clone(), version.clone());
                    }
                }
                Some(text)
            } else {
                match map.get(version) {
                    Some(stem) => {
                        let path = snapshot_path(stem, folder)?;
                        Some(
                            fs::read_to_string(&path)
                                .with_context(|| format!("{} cannot be read", path.display()))?,
                        )
                    }
                    None => None,
                }
            };
            previous = text.map(|text| (map.get(version).cloned().unwrap_or_default(), text));
        }
        write_records(
            &folder.join(TABLE_VERSIONS_FILE),
            &map,
            crate::format_json::TABLE_VERSIONS_DEPTH,
        )?;
        for path in &removed {
            fs::remove_file(path).with_context(|| format!("{} cannot be removed", path.display()))?;
        }
        Ok(removed.len())
    }

    pub const RECORDS_DIR: &str = "records";

    pub fn records_path(version: &str, dir: &Path) -> anyhow::Result<PathBuf> {
        snapshot_path(version, &dir.join(RECORDS_DIR))
    }

    pub fn empty_win_rates_text() -> String {
        format!("{}\n", js::stringify_pretty(&WinRateTable::default()))
    }

    pub fn read_win_rates(path: &Path) -> anyhow::Result<(String, WinRateTable)> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok((empty_win_rates_text(), WinRateTable::default()));
            }
            Err(error) => {
                return Err(error).with_context(|| format!("{} cannot be read", path.display()));
            }
        };
        let table = serde_json::from_str(&text)
            .with_context(|| format!("{} is not a win-rate table", path.display()))?;
        Ok((text, table))
    }

    /// R1329000: two tables a fold reads alike: the same rows (`patch` and `source` are labels).
    pub fn same_win_rates(a: &WinRateTable, b: &WinRateTable) -> bool {
        a.cards == b.cards
    }

    pub fn write_json<T: Serialize + ?Sized>(path: &Path, value: &T) -> anyhow::Result<()> {
        write_text(path, &format!("{}\n", js::stringify_pretty(value)))
    }

    /// R5289000: `write_json` for JSON laid out a record per line, `depth` levels down (`format_json.rs`).
    pub fn write_records<T: Serialize + ?Sized>(path: &Path, value: &T, depth: usize) -> anyhow::Result<()> {
        write_text(path, &js::stringify_records(value, depth))
    }

    fn write_text(path: &Path, text: &str) -> anyhow::Result<()> {
        let mut temp = path.as_os_str().to_owned();
        temp.push(format!(".{}.tmp", std::process::id()));
        let temp = PathBuf::from(temp);
        fs::write(&temp, text).with_context(|| format!("{} cannot be written", temp.display()))?;
        fs::rename(&temp, path).with_context(|| format!("{} cannot be written", path.display()))
    }

    fn same(a: Option<&Json>, b: Option<&Json>) -> bool {
        a.map(js::stringify) == b.map(js::stringify)
    }

    /// Fills a raw entry's face text from its printed values: `{key|singular|plural}` takes the singular
    /// at 1 and the plural otherwise; unknown keys stay. A private copy: the engine's `fill_params` takes
    /// a typed `CardDef`, which a partial entry need not deserialize into.
    fn fill_params(def: &Object, face: &str) -> String {
        let text = def
            .get(face)
            .and_then(Json::as_object)
            .and_then(|face| face.get("text"))
            .and_then(Json::as_str)
            .unwrap_or_default();
        let params = match def.get("params").and_then(Json::as_array) {
            Some(params) if !params.is_empty() => params,
            _ => return text.to_string(),
        };
        let mut out = String::with_capacity(text.len());
        let mut at = 0;
        for placeholder in js::placeholder_spans(text) {
            out.push_str(&text[at..placeholder.start]);
            let param = params.iter().find(|param| {
                param
                    .as_object()
                    .and_then(|param| param.get("key"))
                    .and_then(Json::as_str)
                    == Some(placeholder.key)
            });
            match param {
                None => out.push_str(&text[placeholder.start..placeholder.end]),
                Some(param) => {
                    let value = param.as_object().and_then(|param| param.get(face));
                    out.push_str(&js::to_js_string(value));
                    if let Some((one, many)) = placeholder.words {
                        out.push(' ');
                        out.push_str(if value == Some(&Json::Number(1.0)) {
                            one
                        } else {
                            many
                        });
                    }
                }
            }
            at = placeholder.end;
        }
        out.push_str(&text[at..]);
        out
    }

    /// R1437000: the catalog field a patch leaves out: a card's flavor, display only, so a change to it
    /// alone claims no card and ships no version.
    pub const FLAVOR_FIELD: &str = "flavor";

    /// The fields of one entry that differ, one level into its faces ("base.text", "cost"). A face's text
    /// is compared as it prints, its `{key}` numbers filled in: a patch that moves only a param's value
    /// still rewords the faces that print it. A `flavor` is left out (R1437000).
    pub fn changed_fields(before: &Object, after: &Object) -> Vec<String> {
        let mut fields = Vec::new();
        let keys: IndexSet<&String> = before.keys().chain(after.keys()).collect();
        for key in keys {
            if key.as_str() == FLAVOR_FIELD {
                continue;
            }
            let face = matches!(key.as_str(), "base" | "radiant");
            let face_a = before.get(key).and_then(Json::as_object);
            let face_b = after.get(key).and_then(Json::as_object);
            if let (true, Some(face_a), Some(face_b)) = (face, face_a, face_b) {
                let inner: IndexSet<&String> = face_a.keys().chain(face_b.keys()).collect();
                for field in inner {
                    let (was, now) = (face_a.get(field), face_b.get(field));
                    if field == "text"
                        && was.and_then(Json::as_str).is_some()
                        && now.and_then(Json::as_str).is_some()
                    {
                        if fill_params(before, key) != fill_params(after, key) {
                            fields.push(format!("{key}.{field}"));
                        }
                    } else if !same(was, now) {
                        fields.push(format!("{key}.{field}"));
                    }
                }
            } else if !same(before.get(key), after.get(key)) {
                fields.push(key.clone());
            }
        }
        fields
    }

    fn name_of(def: &Object, id: &str) -> String {
        def.get("name").and_then(Json::as_str).unwrap_or(id).to_string()
    }

    /// One card's line for the entry `now`, whose entry before was `was`; none when no field moved.
    fn entry_change(id: &str, was: Option<&Object>, now: &Object) -> Option<PatchChange> {
        let Some(was) = was else {
            return Some(PatchChange::added(id, &name_of(now, id)));
        };
        let fields = changed_fields(was, now);
        (!fields.is_empty()).then(|| PatchChange::changed(id, &name_of(now, id), fields))
    }

    pub fn diff_catalogs(before: Option<&Catalog>, after: &Catalog) -> Vec<PatchChange> {
        let mut out: Vec<PatchChange> = after
            .iter()
            .filter_map(|(id, def)| entry_change(id, before.and_then(|before| before.get(id)), def))
            .collect();
        if let Some(before) = before {
            for (id, def) in before {
                if !after.contains_key(id) {
                    out.push(PatchChange::removed(id, &name_of(def, id)));
                }
            }
        }
        out
    }

    /// `diff_catalogs` of the catalog before `step` and `current`, the one it left, read off the entries
    /// its delta names alone: applying a delta touches no other, so no other can differ.
    pub fn step_changes(step: &Step, current: &Catalog) -> Vec<PatchChange> {
        let mut set: Vec<(usize, &String, &Object)> = step
            .delta
            .set
            .keys()
            .filter_map(|id| current.get_full(id))
            .collect();
        set.sort_by_key(|(at, ..)| *at);
        let changed = set
            .into_iter()
            .filter_map(|(_, id, def)| entry_change(id, step.was.get(id), def));
        let removed = step
            .was
            .iter()
            .filter(|(id, _)| !current.contains_key(*id))
            .map(|(id, def)| PatchChange::removed(id, &name_of(def, id)));
        changed.chain(removed).collect()
    }

    pub fn build_index(patches: &[PatchEntry]) -> IndexMap<String, Vec<String>> {
        let mut index: IndexMap<String, Vec<String>> = IndexMap::new();
        for patch in patches {
            for change in &patch.changes {
                if change.kind == ChangeKind::Removed {
                    continue;
                }
                index
                    .entry(change.id.clone())
                    .or_default()
                    .push(patch.version.clone());
            }
        }
        index
    }

    pub fn rebuild_derived(dir: &Path) -> anyhow::Result<Vec<PatchEntry>> {
        let patches = read_patches(&dir.join("patches.json"))?;
        let mut walk = snapshots(dir)?;
        let mut next = Vec::with_capacity(patches.len());
        for patch in patches {
            let Some(step) = walk.advance() else {
                break;
            };
            let changes = step_changes(&step?, walk.current());
            next.push(PatchEntry { changes, ..patch });
        }
        write_records(
            &dir.join("patches.json"),
            &next,
            crate::format_json::PATCHES_DEPTH,
        )?;
        write_records(
            &dir.join("index.json"),
            &build_index(&next),
            crate::format_json::INDEX_DEPTH,
        )?;
        Ok(next)
    }

    /// A patch not yet shipped: what it does, and what it claims. No version: `patches ship` names it
    /// from the tier (R1366000).
    #[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
    #[serde(rename_all = "camelCase")]
    pub struct PendingFragment {
        /// A version a fragment written before R1366000 named: read, ignored, never written.
        #[serde(default, skip_serializing)]
        pub version: Option<String>,
        pub title: String,
        pub sources: String,
        pub notes: String,
        /// R724001: what players will read of the patch, by hand; it becomes the shipped `player`.
        #[serde(default)]
        pub player: PlayerNote,
        pub cards: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub plays: Vec<String>,
        /// R8341012: cards restarted with no change (`--restarts`), which claim no play.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub restarts: Vec<String>,
        /// R1366000: divergences no card explains, a rule every game meets, which makes a patch (R2455000).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        pub rule: bool,
        /// R2529000: the patch changes how cards look (`classify::CARD_VISUALS`), a micro.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        pub visual: bool,
        /// R2529000: the tracker issue of a system the owner names (`classify::SYSTEM_RELEASES`); a micro
        /// since R3944000.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub system: Option<u32>,
        /// R9280001: the tracker issue of a release the owner names a major (`classify::MAJOR_RELEASES`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub major: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub records: Option<WinRateTable>,
    }

    #[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
    #[serde(rename_all = "camelCase")]
    pub struct ShippedEntry {
        pub version: String,
        pub commit: String,
        pub blob: String,
        /// R1329000: the git blob of `win_rates/<version>.json`; none on a patch with no table file.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub win_rates_blob: Option<String>,
        /// R2173000: the git blob of `card_metrics/<version>.json`; none on a patch with no lists file.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub card_metrics_blob: Option<String>,
        /// R3882000: the git blob of `records/<version>.json`; none on a patch that shipped no win rates
        /// of record.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub records_blob: Option<String>,
    }

    pub const SLUG_MAX: usize = 60;

    /// R1366000: a fragment's file name, `<slug>.json`, the slug its title's words lower-cased and joined
    /// by dashes, without the `Patch …:` prefix: "Patch v0.3.X: Speciesist costs (3)" is
    /// `speciesist-costs-3.json`.
    pub fn fragment_name(title: &str) -> String {
        let after_prefix = match title.split_once(':') {
            Some((prefix, rest)) if prefix.trim_start().starts_with("Patch") && !rest.trim().is_empty() => {
                rest
            }
            _ => title,
        };
        let mut slug = String::new();
        for word in after_prefix
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|word| !word.is_empty())
        {
            if !slug.is_empty() {
                if slug.len() + 1 + word.len() > SLUG_MAX {
                    break;
                }
                slug.push('-');
            }
            slug.push_str(&word.to_ascii_lowercase());
        }
        slug.truncate(SLUG_MAX);
        if slug.is_empty() {
            slug.push_str("patch");
        }
        format!("{slug}.json")
    }

    pub fn fragment_stem(name: &str) -> &str {
        name.strip_suffix(".json").unwrap_or(name)
    }

    /// R4844000: whether one of `keys`, `KEPT_SCRIPTS` keys, is `"fragment:<stem>"` (R4779000). Such a
    /// fragment claims a change though it claims no card, play or rule: its script changes only what no
    /// game `classify` plays reaches, yet replays fold the kept script around the version it ships as.
    pub fn keyed_by_kept_scripts<'a>(stem: &str, mut keys: impl Iterator<Item = &'a str>) -> bool {
        keys.any(|key| key.strip_prefix(jackioh_cards::FRAGMENT_KEY) == Some(stem))
    }

    fn is_fragment(value: &Json) -> bool {
        let Json::Object(fragment) = value else {
            return false;
        };
        let string = |key: &str| matches!(fragment.get(key), Some(Json::String(_)));
        string("title")
            && string("sources")
            && string("notes")
            && matches!(fragment.get("cards"), Some(Json::Array(cards)) if cards.iter().all(|id| matches!(id, Json::String(_))))
    }

    #[derive(Clone, Debug, PartialEq)]
    pub struct NamedFragment {
        pub name: String,
        pub fragment: PendingFragment,
    }

    pub fn read_fragments(dir: &Path) -> anyhow::Result<Vec<NamedFragment>> {
        let Ok(listing) = fs::read_dir(dir) else {
            return Ok(Vec::new());
        };
        let mut names: Vec<String> = listing
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        let mut out = Vec::new();
        for name in names {
            if !name.ends_with(".json") || name.starts_with('.') {
                continue;
            }
            let path = dir.join(&name);
            let text = fs::read_to_string(&path).with_context(|| format!("pending/{name} cannot be read"))?;
            let value = js::parse(&text).with_context(|| format!("pending/{name} is not JSON"))?;
            if !is_fragment(&value) {
                bail!("pending/{name} is not a fragment ({{ title, sources, notes, cards }})");
            }
            let fragment: PendingFragment =
                serde_json::from_str(&text).with_context(|| format!("pending/{name} is not a fragment"))?;
            out.push(NamedFragment { name, fragment });
        }
        Ok(out)
    }

    fn is_shipped_entry(value: &Json) -> bool {
        let Json::Object(entry) = value else {
            return false;
        };
        let string = |key: &str| matches!(entry.get(key), Some(Json::String(_)));
        string("version") && string("commit") && string("blob")
    }

    pub fn read_shipped(path: &Path) -> anyhow::Result<Vec<ShippedEntry>> {
        let text = fs::read_to_string(path).with_context(|| format!("{} cannot be read", path.display()))?;
        let entries = js::parse(&text).with_context(|| format!("{} is not JSON", path.display()))?;
        let well_formed = matches!(&entries, Json::Array(entries) if entries.iter().all(is_shipped_entry));
        if !well_formed {
            bail!("shipped.json is not a list of {{ version, commit, blob }}");
        }
        serde_json::from_str(&text)
            .map_err(|_| anyhow!("shipped.json is not a list of {{ version, commit, blob }}"))
    }

    pub fn remove_file(path: &Path) {
        let _ = fs::remove_file(path);
    }

    /// SHA-1 (FIPS 180-4) in lower-case hex: the tools take no hash crate (SURFACE §2); git names a blob so.
    fn sha1_hex(data: &[u8]) -> String {
        let mut state: [u32; 5] = [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0];
        let bit_length = (data.len() as u64).wrapping_mul(8);
        let mut message = data.to_vec();
        message.push(0x80);
        while message.len() % 64 != 56 {
            message.push(0);
        }
        message.extend_from_slice(&bit_length.to_be_bytes());
        for block in message.chunks_exact(64) {
            let mut w = [0u32; 80];
            for (i, word) in block.chunks_exact(4).enumerate() {
                w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
            }
            for i in 16..80 {
                w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
            }
            let [mut a, mut b, mut c, mut d, mut e] = state;
            for (i, word) in w.iter().enumerate() {
                let (f, k) = match i {
                    0..=19 => ((b & c) | (!b & d), 0x5A82_7999_u32),
                    20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                    40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                    _ => (b ^ c ^ d, 0xCA62_C1D6),
                };
                let next = a
                    .rotate_left(5)
                    .wrapping_add(f)
                    .wrapping_add(e)
                    .wrapping_add(k)
                    .wrapping_add(*word);
                e = d;
                d = c;
                c = b.rotate_left(30);
                b = a;
                a = next;
            }
            for (slot, value) in state.iter_mut().zip([a, b, c, d, e]) {
                *slot = slot.wrapping_add(value);
            }
        }
        state.iter().map(|word| format!("{word:08x}")).collect()
    }

    pub fn git_blob_hash(text: &str) -> String {
        let mut data = format!("blob {}\0", text.len()).into_bytes();
        data.extend_from_slice(text.as_bytes());
        sha1_hex(&data)
    }

    /// R5289000: the blobs `shipped.json` may hold for a table file's text: its own bytes (from R5289000
    /// on) and its two-space form with the final newline, as every earlier table was written (R646: a
    /// shipped entry is never amended).
    #[cfg(test)]
    pub fn table_blobs(text: &str) -> [String; 2] {
        [
            git_blob_hash(text),
            git_blob_hash(&format!(
                "{}\n",
                js::stringify_pretty(&js::parse(text).expect("a table is JSON"))
            )),
        ]
    }

    /// The name a fragment ships under (R646): the name its tier gives (R1366000), unless that already
    /// shipped, in which case the next revision letters: "v0.2.0b", "v0.2.0c", after "v0.2.0z" "v0.2.0aa"
    /// (R3631000). A shipped version never reopens.
    pub fn next_ship_name(taken: &IndexSet<String>, version: &str) -> anyhow::Result<String> {
        let mut letters = String::new();
        let mut name = version.to_string();
        while taken.contains(&name) {
            letters = super::versions::next_letters(&letters);
            name = format!("{version}{letters}");
        }
        Ok(name)
    }

    /// The ids whose entry is not the same bytes in both catalogs (added, removed, or any field moved,
    /// key order and a reworded `{key}` included), in `after`'s order, removals last. This is what a
    /// fragment claims: every entry that would make the next snapshot differ must belong to a patch.
    pub fn differing_ids(before: &Catalog, after: &Catalog) -> Vec<String> {
        let mut out: Vec<String> = after
            .iter()
            .filter(|(id, def)| before.get(*id).map(js::stringify) != Some(js::stringify(*def)))
            .map(|(id, _)| id.clone())
            .collect();
        for id in before.keys() {
            if !after.contains_key(id) {
                out.push(id.clone());
            }
        }
        out
    }

    #[cfg(test)]
    pub fn same_catalog(a: &Catalog, b: &Catalog) -> bool {
        if a.len() != b.len() {
            return false;
        }
        a.iter().all(|(id, def)| {
            b.get(id)
                .is_some_and(|other| js::stringify(def) == js::stringify(other))
        })
    }

    #[cfg(test)]
    pub fn revert_pending(catalog: &Catalog, newest: &Catalog, claimed: &IndexSet<String>) -> Catalog {
        let mut out = Catalog::new();
        for (id, def) in catalog {
            if !claimed.contains(id) {
                out.insert(id.clone(), def.clone());
            }
        }
        for (id, def) in newest {
            if claimed.contains(id) {
                out.insert(id.clone(), def.clone());
            }
        }
        out
    }

    pub struct CheckFragmentsArgs<'a> {
        pub files: &'a [NamedFragment],
        pub catalog: &'a Catalog,
        pub newest: &'a Catalog,
    }

    /// Every way the pending fragments disagree with the newest shipped snapshot, each naming the card
    /// (and the fragment) at fault, or [] when the tree is shippable. Pure; the one other input is the
    /// compiled-in `jackioh_cards::KEPT_SCRIPTS` (R4844000).
    pub fn check_fragments(args: &CheckFragmentsArgs<'_>) -> Vec<String> {
        let mut problems = Vec::new();
        for NamedFragment { name, fragment } in args.files {
            for (field, value) in [
                ("title", &fragment.title),
                ("sources", &fragment.sources),
                ("notes", &fragment.notes),
            ] {
                if value.trim().is_empty() {
                    problems.push(format!(
                        "pending/{name} has an empty {field}, but a shipped patch needs one"
                    ));
                }
            }
            for problem in player_note_problems(&fragment.player) {
                problems.push(format!("pending/{name}'s player note {problem} (R724001)"));
            }
            // A patch changes a card, a card's play or look, a rule, a system or the win rates of record;
            // one that claims none would bump the version over nothing (R650, R1366000, R2529000, R3882000).
            // No patch ships a `win_rates/` table since #3049 (R3049000). R4844000: nor does a fragment a
            // kept script is keyed by, whose version is the boundary replays fold that script around.
            let kept_keys = jackioh_cards::KEPT_SCRIPTS.iter().map(|(_, key, _)| *key);
            if fragment.cards.is_empty()
                && fragment.plays.is_empty()
                && fragment.restarts.is_empty()
                && !fragment.rule
                && !fragment.visual
                && fragment.system.is_none()
                && fragment.records.is_none()
                && !keyed_by_kept_scripts(fragment_stem(name), kept_keys)
            {
                problems.push(format!(
                    "pending/{name} claims nothing (no card, no --plays, no --restarts, no --rule, no --visual, no --system, no kept script keyed by it), but a patch ships a change"
                ));
            }
            if fragment
                .records
                .as_ref()
                .is_some_and(|table| table.cards.is_empty())
            {
                problems.push(format!(
                    "pending/{name} ships win rates of record with no row (R3882000)"
                ));
            }
            if let Some(issue) = fragment.system
                && !crate::classify::system_named(issue)
            {
                problems.push(format!(
                    "pending/{name} claims the system of issue #{issue}, but the owner names no such system (classify::SYSTEM_RELEASES, R2529000)"
                ));
            }
            if let Some(issue) = fragment.major
                && !crate::classify::major_named(issue)
            {
                problems.push(format!(
                    "pending/{name} claims the major of issue #{issue}, but the owner names no such major (classify::MAJOR_RELEASES, R9280001)"
                ));
            }
            for id in &fragment.plays {
                if !args.catalog.contains_key(id) {
                    problems.push(format!(
                        "pending/{name} claims \"{id}\" plays differently, but it is no shipped card (R1366000)"
                    ));
                }
            }
            for id in &fragment.restarts {
                if !args.newest.contains_key(id) {
                    problems.push(format!(
                        "pending/{name} restarts \"{id}\"'s statistics, but it is no shipped card (R8341012)"
                    ));
                }
            }
        }
        for NamedFragment { name, fragment } in args.files {
            for id in &fragment.restarts {
                let family = crate::classify::family(id);
                let claimant = args.files.iter().find(|other| {
                    other
                        .fragment
                        .cards
                        .iter()
                        .chain(&other.fragment.plays)
                        .any(|claimed| crate::classify::family(claimed) == family)
                });
                if let Some(other) = claimant {
                    problems.push(format!(
                        "pending/{name} restarts \"{id}\"'s statistics, but pending/{} claims its change, which restarts them already (R8341012)",
                        other.name
                    ));
                }
            }
        }
        let differed: IndexSet<String> = differing_ids(args.newest, args.catalog).into_iter().collect();
        let mut claimants: IndexMap<String, Vec<String>> = IndexMap::new();
        for NamedFragment { name, fragment } in args.files {
            for id in &fragment.cards {
                let names = claimants.entry(id.clone()).or_default();
                if !names.contains(name) {
                    names.push(name.clone());
                }
            }
        }
        let mut sorted_differed: Vec<&String> = differed.iter().collect();
        sorted_differed.sort();
        for id in sorted_differed {
            let names = claimants.get(id).map_or(&[][..], Vec::as_slice);
            if names.is_empty() {
                problems.push(format!(
                    "\"{id}\" differs from the newest shipped snapshot but no pending fragment claims it"
                ));
            } else if names.len() > 1 {
                let named: Vec<String> = names.iter().map(|name| format!("pending/{name}")).collect();
                problems.push(format!(
                    "\"{id}\" is claimed by {}, but one card ships in one patch",
                    named.join(" and ")
                ));
            }
        }
        let mut sorted_claimants: Vec<(&String, &Vec<String>)> = claimants.iter().collect();
        sorted_claimants.sort_by(|a, b| a.0.cmp(b.0));
        for (id, names) in sorted_claimants {
            if !differed.contains(id) {
                problems.push(format!(
                    "\"{id}\" is claimed by pending/{} but identical to the newest shipped snapshot",
                    names[0]
                ));
            }
        }
        problems
    }
}

/* versions */

/// R1366000: a patch's version, named from its tier when it ships, after the newest version in
/// `patches.json` (R388's order):
///
/// - a **major** (a set reaches `SHIPPED_SETS`, unless the owner wraps it into the current line,
///   `classify::WRAPPED_SETS`, R2204000, when it earns its cards' tier) is `v0.(Z+1).0`: v0.3.17 to v0.4.0;
/// - a **patch** (`PATCH_MIN_REPRINTS` or more families reprinted, `PATCH_MIN_CARDS` or more that play
///   differently, or a rule every game meets, R2455000, R2499000) is `v0.Z.(X+1)`: v0.3.17c to v0.3.18;
/// - a **micro** (anything smaller) is the newest version with the next letters: v0.3.17 to v0.3.17b.
///   After `z` the letters go on as a spreadsheet's columns do (R3631000, superseding R3471000's
///   rollover): v0.3.17z to v0.3.17aa, v0.3.17zz to v0.3.17aaa; only a patch moves its X.
///
/// No title, flag or label names a tier (R1365000). This is the one place a version string is read; R105
/// holds elsewhere, and later readers read the recorded `tier`.
pub mod versions {
    use anyhow::{Context as _, bail};

    use super::js::is_digits;
    use crate::classify::Tier;
    /// R3631000: a micro's letters, which a play version's iteration counts too (R5035000).
    pub(crate) use jackioh_cards::versions::next_letters;

    pub(crate) fn split_version(text: &str) -> Option<(&str, &str, &str)> {
        let rest = text.strip_prefix('v')?;
        let (a, rest) = rest.split_once('.')?;
        let (b, tail) = rest.split_once('.')?;
        (is_digits(a) && is_digits(b)).then_some((a, b, tail))
    }

    /// `SHIPPED = /^v(\d+)\.(\d+)\.(\d+)([a-z]*)$/`: the newest version's A, B, C and letters.
    fn shipped_parts(text: &str) -> Option<(&str, &str, &str, &str)> {
        let (a, b, tail) = split_version(text)?;
        let cut = tail.trim_end_matches(|c: char| c.is_ascii_lowercase()).len();
        let (c, letters) = tail.split_at(cut);
        is_digits(c).then_some((a, b, c, letters))
    }

    fn bump(number: &str) -> anyhow::Result<u64> {
        let n: u64 = number.parse().with_context(|| format!("{number} is no number"))?;
        n.checked_add(1).context("the number has no next")
    }

    pub fn name_by_tier(tier: Tier, newest: &str) -> anyhow::Result<String> {
        let Some((a, b, c, letters)) = shipped_parts(newest) else {
            bail!("the newest version ({newest}) has no vA.B.C form to follow");
        };
        Ok(match tier {
            Tier::Major => format!("v{a}.{}.0", bump(b)?),
            Tier::Patch => format!("v{a}.{b}.{}", bump(c)?),
            // R3631000: past `z` the letters go on (`aa`, `ab`, …); R3471000's v0.5.13 keeps its own name.
            Tier::Micro => format!("v{a}.{b}.{c}{}", next_letters(letters)),
        })
    }
}

/* patches (the command) */

const CATALOG_REL: &str = "crates/cards/catalog.json";
const PATCHES_REL: &str = "crates/cards/patches";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatchPaths {
    pub dir: PathBuf,
    pub patches_json: PathBuf,
    pub shipped_json: PathBuf,
    pub pending_dir: PathBuf,
    pub catalog: PathBuf,
}

pub fn patch_paths(repo_root: &Path) -> PatchPaths {
    let dir = repo_root.join(PATCHES_REL);
    PatchPaths {
        patches_json: dir.join("patches.json"),
        shipped_json: dir.join("shipped.json"),
        pending_dir: dir.join("pending"),
        catalog: repo_root.join(CATALOG_REL),
        dir,
    }
}

pub(crate) fn read_catalog(path: &Path) -> anyhow::Result<Catalog> {
    let text = fs::read_to_string(path).with_context(|| format!("{} cannot be read", path.display()))?;
    let catalog: Catalog =
        serde_json::from_str(&text).with_context(|| format!("{} is not a catalog", path.display()))?;
    Ok(shipped_view(catalog))
}

/// R1420: whether a catalog entry's set ships (`SHIPPED_SETS`); one whose `set` is unknown is kept.
fn entry_ships(entry: &js::Object) -> bool {
    let Some(set) = entry.get("set").and_then(js::Json::as_str) else {
        return true;
    };
    match SetName::ALL.iter().find(|known| known.as_str() == set) {
        Some(known) => set_ships(*known),
        None => true,
    }
}

/// R1420: the catalog a patch ships, every entry of a set that ships, in the file's order, without its
/// `flavor` (R1437000). A set held before it ships is in no snapshot; the patch that adds it to
/// `SHIPPED_SETS` claims every one of its cards at once.
pub fn shipped_view(catalog: Catalog) -> Catalog {
    catalog
        .into_iter()
        .filter(|(_, entry)| entry_ships(entry))
        .map(|(id, mut entry)| {
            entry.shift_remove(patches_io::FLAVOR_FIELD);
            (id, entry)
        })
        .collect()
}

/// R1420: `catalog.json`'s text as a snapshot holds it: the text itself when every entry ships and none
/// carries a `flavor` (R1437000), else the shipped view written as the catalog is.
pub fn shipped_text(raw: &str) -> anyhow::Result<String> {
    let catalog: Catalog = serde_json::from_str(raw).context("the catalog is not a catalog")?;
    if catalog
        .values()
        .all(|entry| entry_ships(entry) && !entry.contains_key(patches_io::FLAVOR_FIELD))
    {
        return Ok(raw.to_string());
    }
    let mut text = js::stringify_pretty(&shipped_view(catalog));
    if raw.ends_with('\n') {
        text.push('\n');
    }
    Ok(text)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FragmentArgs {
    /// The old form's version (`patches <version> [date] "<title>"`): ignored, since `patches ship`
    /// names the version from the patch's tier (R1366000).
    pub version: Option<String>,
    pub title: String,
    pub date: Option<String>,
    pub sources: Option<String>,
    pub notes: Option<String>,
    pub cards: Option<Vec<String>>,
    /// `--plays`: the shipped cards whose play changed with no catalog change (R1366000). Left out,
    /// a fragment written again keeps the ones it holds.
    pub plays: Option<Vec<String>>,
    /// `--rule`: a divergence no card explains (R1366000). Left out, a fragment written again keeps it.
    pub rule: Option<bool>,
    /// `--restarts` (R8341012). Left out, a fragment written again keeps it.
    pub restarts: Option<Vec<String>>,
    /// `--visual`: a change to how cards look (R2529000). Left out, a fragment written again keeps it.
    pub visual: Option<bool>,
    /// `--system <issue>`: a system the owner names (R2529000). Left out, a fragment written again
    /// keeps it.
    pub system: Option<u32>,
    /// `--major <issue>`: a release the owner names a major (R9280001). Left out, a fragment written
    /// again keeps it.
    pub major: Option<u32>,
    /// R724001: the player note. No flag sets it: it is written by hand in the fragment, and a
    /// fragment written again keeps the one it holds.
    pub player: Option<PlayerNote>,
}

/// Writes (or updates) the fragment `pending/<slug>.json` after its title (R1366000). `cards` defaults
/// to every catalog id that differs from the newest shipped snapshot; `player`, `plays`, `restarts` and `rule` to
/// what the fragment holds, or an empty note for `patches check` to name (R724001). It claims no
/// win-rate table: none ships since #3049 (R3049000).
pub fn write_fragment(repo_root: &Path, args: &FragmentArgs) -> anyhow::Result<NamedFragment> {
    let paths = patch_paths(repo_root);
    let patches = read_patches(&paths.patches_json)?;
    let Some(newest) = patches.last() else {
        bail!("patches.json holds no shipped patch");
    };
    if args.title.trim().is_empty() {
        bail!("a fragment needs a title");
    }
    let catalog = read_catalog(&paths.catalog)?;
    let newest_snapshot = read_snapshot(&newest.version, &paths.dir)?;
    let cards = match &args.cards {
        Some(cards) => cards.clone(),
        None => differing_ids(&newest_snapshot, &catalog),
    };
    let name = fragment_name(&args.title);
    let path = paths.pending_dir.join(&name);
    // A fragment written again keeps what was written into it by hand (R724001) and unrestated claims.
    let held: PendingFragment = fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let fragment = PendingFragment {
        version: None,
        title: args.title.clone(),
        sources: args.sources.clone().unwrap_or_default(),
        notes: args.notes.clone().unwrap_or_default(),
        player: args.player.clone().unwrap_or(held.player),
        cards,
        plays: args.plays.clone().unwrap_or(held.plays),
        restarts: args.restarts.clone().unwrap_or(held.restarts),
        rule: args.rule.unwrap_or(held.rule),
        visual: args.visual.unwrap_or(held.visual),
        system: args.system.or(held.system),
        major: args.major.or(held.major),
        records: held.records,
    };
    fs::create_dir_all(&paths.pending_dir)
        .with_context(|| format!("{} cannot be created", paths.pending_dir.display()))?;
    write_json(&path, &fragment)?;
    Ok(NamedFragment { name, fragment })
}

pub fn check_patches(repo_root: &Path) -> anyhow::Result<Vec<String>> {
    let paths = patch_paths(repo_root);
    let patches = read_patches(&paths.patches_json)?;
    let Some(newest) = patches.last() else {
        bail!("patches.json holds no shipped patch");
    };
    let files = read_fragments(&paths.pending_dir)?;
    let catalog = read_catalog(&paths.catalog)?;
    let newest_snapshot = read_snapshot(&newest.version, &paths.dir)?;
    let mut problems = check_fragments(&CheckFragmentsArgs {
        files: &files,
        catalog: &catalog,
        newest: &newest_snapshot,
    });
    if !files.is_empty()
        && let Err(error) = name_by_tier(Tier::Patch, &newest.version)
    {
        problems.push(format!("the pending fragments cannot ship: {error}"));
    }
    problems.extend(history_problems(&paths.dir, &patches, &catalog)?);
    problems.extend(includes_problems(&patches));
    problems.extend(reused_fragment_problems(&patches, &files));
    for patch in &patches {
        match &patch.player {
            None => problems.push(format!(
                "patches.json's {} has no player note (R724001)",
                patch.version
            )),
            Some(note) => {
                for problem in player_note_problems(note) {
                    problems.push(format!(
                        "patches.json's {}'s player note {problem} (R724001)",
                        patch.version
                    ));
                }
            }
        }
    }
    let versions: Vec<String> = patches.iter().map(|patch| patch.version.clone()).collect();
    problems.extend(crate::technical::technical_problems(repo_root, &versions)?);
    Ok(problems)
}

/// R5268000: no shipped version keeps a whole-catalog snapshot file (the form `patches encode` turns
/// into its delta), and the catalog lists its shipped cards in `order.json`'s order.
fn history_problems(dir: &Path, patches: &[PatchEntry], catalog: &Catalog) -> anyhow::Result<Vec<String>> {
    let mut problems = Vec::new();
    for patch in patches {
        if snapshot_path(&patch.version, dir)?.exists() {
            problems.push(format!(
                "{}.json is a whole-catalog snapshot: the history keeps deltas, so run `cargo jackioh patches encode` (R5268000)",
                patch.version
            ));
        }
    }
    let mut order = patches_io::read_order(dir)?;
    if let Err(error) = patches_io::merge_order(&mut order, catalog) {
        problems.push(format!("catalog.json: {error} (R5268000)"));
    }
    let versions: Vec<String> = patches.iter().map(|patch| patch.version.clone()).collect();
    for folder in ["win_rates", card_lists::LISTS_DIR] {
        problems.extend(table_problems(&dir.join(folder), folder, &versions)?);
    }
    Ok(problems)
}

/// R5268001: each table folder keeps a table once while it does not change: every file a version holds
/// of its own is in `versions.json`, every file it names is there, and none repeats its predecessor's.
fn table_problems(folder: &Path, name: &str, versions: &[String]) -> anyhow::Result<Vec<String>> {
    let mut problems = Vec::new();
    if !folder.is_dir() {
        return Ok(problems);
    }
    let map = patches_io::read_table_map(folder)?;
    let mut previous: Option<String> = None;
    for version in versions {
        let mapped = map.get(version);
        if mapped.is_none() && snapshot_path(version, folder)?.exists() {
            problems.push(format!(
                "{name}/{version}.json is in no {name}/{}: run `cargo jackioh patches encode` (R5268001)",
                patches_io::TABLE_VERSIONS_FILE
            ));
        }
        let text = fs::read_to_string(patches_io::table_path(version, folder)?).ok();
        match mapped {
            Some(stem) if text.is_none() => problems.push(format!(
                "{name}/{} maps {version} to {stem}.json, which is not there (R5268001)",
                patches_io::TABLE_VERSIONS_FILE
            )),
            Some(stem) if stem == version && text.is_some() && text == previous => problems.push(format!(
                "{name}/{version}.json repeats the table of the version before it: run `cargo jackioh patches encode` (R5268001)"
            )),
            _ => {}
        }
        previous = text;
    }
    Ok(problems)
}

/// R767000: every shipped version but the newest is carried by the cards compiled into this binary, each
/// with its snapshot's definitions in order, a script for every card and its win-rate table (the empty
/// one with no file, R1329000), so a replay folds under its own cards. Only `patches check` calls it.
pub fn check_carried(paths: &PatchPaths) -> anyhow::Result<Vec<String>> {
    let versions: Vec<String> = read_patches(&paths.patches_json)?
        .into_iter()
        .map(|patch| patch.version)
        .collect();
    let older = &versions[..versions.len().saturating_sub(1)];
    let carried = jackioh_cards::carried_versions();
    let mut problems = Vec::new();
    if carried != older {
        problems.push(format!(
            "the build carries {} shipped version(s), patches.json lists {} before its newest: rebuild jackioh (R767000)",
            carried.len(),
            older.len()
        ));
    }
    let simple_from = versions
        .iter()
        .position(|version| version == card_lists::SIMPLE_LISTS_FROM);
    let registered: IndexSet<&str> = jackioh_cards::REGISTRY.iter().map(|(id, _)| *id).collect();
    let mut walk = snapshots(&paths.dir)?;
    let mut snapshot = KeptDefs::default();
    for at in 0..older.len() {
        let Some(step) = walk.advance() else {
            break;
        };
        let step = step?;
        let version = step.version.as_str();
        snapshot
            .apply(&step.delta, walk.current())
            .or_else(|error| {
                // A failure reads as the whole text's does, its line and column included.
                serde_json::from_str::<jackioh_engine::CardDefs>(&snapshot_text(walk.current()))?;
                Err(error)
            })
            .with_context(|| format!("{version}'s snapshot is not a catalog"))?;
        let beside = carried_beside(&snapshot.defs);
        let shipped = jackioh_cards::shipped_catalog(version);
        problems.extend(carried_problems(
            version,
            &snapshot,
            &beside,
            shipped.map(jackioh_engine::ShippedCatalog::defs),
            |id| registered.contains(id) || jackioh_cards::has_script_at(version, id),
        ));
        if let Some(shipped) = shipped {
            let (_, table) = read_win_rates(&win_rates_path(version, &paths.dir)?)?;
            problems.extend(carried_table_problem(version, &table, shipped.win_rates()));
            let lists = card_lists::read_lists(&card_lists::lists_path(version, &paths.dir)?)?;
            problems.extend(carried_lists_problem(
                version,
                lists.as_ref(),
                shipped.card_lists(),
            ));
            problems.extend(simple_list_problem(
                version,
                lists.as_ref(),
                simple_from.is_some_and(|from| at >= from),
            ));
        }
    }
    Ok(problems)
}

/// R5575000: the entries a carried version holds beside `snapshot`: every entry one of its cards' `refs`
/// names that it lacks, and those their own `refs` name in turn, and R8363004: every card of a held
/// single-player set, each at the build's definition. Read off the snapshot itself, so `check_carried`
/// holds the build to it.
fn carried_beside(snapshot: &jackioh_engine::CardDefs) -> jackioh_engine::CardDefs {
    let mut todo: Vec<String> = snapshot
        .values()
        .flat_map(|def| def.refs.iter().flatten().cloned())
        .chain(
            jackioh_cards::CATALOG
                .values()
                .filter(|def| HELD_SINGLE_PLAYER_SETS.contains(&def.set))
                .map(|def| def.id.clone()),
        )
        .collect();
    let mut beside = jackioh_engine::CardDefs::new();
    while let Some(id) = todo.pop() {
        if snapshot.contains_key(&id) || beside.contains_key(&id) {
            continue;
        }
        let Some(def) = jackioh_cards::CATALOG.get(&id) else {
            continue;
        };
        todo.extend(def.refs.iter().flatten().cloned());
        beside.insert(id, def.clone());
    }
    beside
}

/// R5558000: a version from `SIMPLE_LISTS_FROM` on (`from_reached`) whose kept lists lack the simple list
/// its folds read (R5239009): `patches backfill-simple` gives it one. A version with no lists has none.
fn simple_list_problem(
    version: &str,
    lists: Option<&card_lists::CardLists>,
    from_reached: bool,
) -> Option<String> {
    (from_reached && lists.is_some_and(|lists| lists.simple.is_none())).then(|| {
        format!(
            "{version}: its patches/card_metrics file keeps no simple list, which its folds read from {} on: run `cargo jackioh patches backfill-simple` (R5558000)",
            card_lists::SIMPLE_LISTS_FROM
        )
    })
}

/// R4779000: every `KEPT_SCRIPTS` key of `rows`, `(ID, key)`, that names no shipped version of `versions`
/// and no fragment: a `"fragment:<stem>"` key's stem must be in `pending` or `shipped`, else a typo would
/// read as pending forever and cover every version shipped since.
fn kept_key_problems(
    rows: &[(&str, &str)],
    versions: &[String],
    pending: &[String],
    shipped: &[String],
) -> Vec<String> {
    rows.iter()
        .filter(|(_, key)| match key.strip_prefix(jackioh_cards::FRAGMENT_KEY) {
            Some(stem) => !pending.iter().chain(shipped).any(|known| known == stem),
            None => !versions.iter().any(|version| version == key),
        })
        .map(|(id, key)| {
            format!(
                "jackioh_cards::KEPT_SCRIPTS keeps \"{id}\" under \"{key}\", which names no shipped version nor a pending or shipped fragment (R4779000)"
            )
        })
        .collect()
}

/// R4779000: `kept_key_problems` over `jackioh_cards::KEPT_SCRIPTS`, the versions and the shipped and pending
/// fragments.
pub fn check_kept_keys(paths: &PatchPaths) -> anyhow::Result<Vec<String>> {
    let patches = read_patches(&paths.patches_json)?;
    let versions: Vec<String> = patches.iter().map(|patch| patch.version.clone()).collect();
    let shipped: Vec<String> = patches.into_iter().filter_map(|patch| patch.fragment).collect();
    let pending: Vec<String> = read_fragments(&paths.pending_dir)?
        .iter()
        .map(|file| fragment_stem(&file.name).to_string())
        .collect();
    let rows: Vec<(&str, &str)> = jackioh_cards::KEPT_SCRIPTS
        .iter()
        .map(|(id, key, _)| (*id, *key))
        .collect();
    Ok(kept_key_problems(&rows, &versions, &pending, &shipped))
}

/// R1329000: how `carried`, the win-rate table a build folds `version`'s games against, is not `shipped`
/// (the empty table when it has no file).
fn carried_table_problem(
    version: &str,
    shipped: &jackioh_engine::WinRateTable,
    carried: &jackioh_engine::WinRateTable,
) -> Option<String> {
    (!same_win_rates(shipped, carried)).then(|| {
        format!(
            "{version}: its win-rate table is carried unlike patches/win_rates/{version}.json (no rows when there is no file) (R1329000)"
        )
    })
}

/// R2173000: how `carried`, the lists a build folds `version`'s games against, are not `shipped`, the
/// ones its `card_metrics/<version>.json` holds (none with no file).
fn carried_lists_problem(
    version: &str,
    shipped: Option<&card_lists::CardLists>,
    carried: Option<&jackioh_engine::CardLists>,
) -> Option<String> {
    let owned = |list: &[&str]| -> Vec<String> { list.iter().map(|id| (*id).to_string()).collect() };
    let carried = carried.map(|lists| card_lists::CardLists {
        busted: owned(&lists.busted),
        complicated: owned(&lists.complicated),
        involved: lists.involved.as_deref().map(owned),
        standard: lists.standard.as_deref().map(owned),
        simple: lists.simple.as_deref().map(owned),
    });
    (shipped != carried.as_ref()).then(|| {
        format!(
            "{version}: its card lists (BUSTED, complicated and, where kept, its levels' and simple cards', R5558000) are carried unlike patches/card_metrics/{version}.json (none when there is no file): rebuild jackioh (R2173000)"
        )
    })
}

/// R767000: a snapshot's definitions in its order, each parsed and written once and kept along the walk,
/// so a version reads only what its delta sets.
#[derive(Default)]
struct KeptDefs {
    defs: jackioh_engine::CardDefs,
    /// Each definition as `serde_json` writes it, which a carried one's bytes must equal.
    written: IndexMap<String, String>,
}

impl KeptDefs {
    fn insert(&mut self, id: &str, def: jackioh_engine::CardDef) -> bool {
        self.written.insert(id.to_string(), js::stringify(&def));
        self.defs.insert(id.to_string(), def).is_none()
    }

    /// Takes the version whose delta is `delta`, which left the catalog `current`.
    fn apply(&mut self, delta: &patches_io::Delta, current: &Catalog) -> serde_json::Result<()> {
        for id in &delta.unset {
            self.defs.shift_remove(id);
            self.written.shift_remove(id);
        }
        let mut added = false;
        for (id, entry) in &delta.set {
            added |= self.insert(id, serde_json::from_str(&js::stringify(entry))?);
        }
        if added {
            self.defs
                .sort_by(|a, _, b, _| current.get_index_of(a).cmp(&current.get_index_of(b)));
        }
        Ok(())
    }
}

/// R767000: how `carried`, the definitions a build folds `version`'s games under, falls short of
/// `snapshot` and `beside` (R5575000): not carried, a card missing or out of order, a definition that
/// differs, or a card with no script on that version.
fn carried_problems(
    version: &str,
    snapshot: &KeptDefs,
    beside: &jackioh_engine::CardDefs,
    carried: Option<&jackioh_engine::CardDefs>,
    has_script: impl Fn(&str) -> bool,
) -> Vec<String> {
    let Some(carried) = carried else {
        return vec![format!(
            "{version} is shipped but not carried: its replays are refused (R767000)"
        )];
    };
    let KeptDefs {
        defs: snapshot,
        written,
    } = snapshot;
    let mut problems = Vec::new();
    for id in snapshot.keys().filter(|id| !carried.contains_key(*id)) {
        problems.push(format!(
            "{version}: \"{id}\" is in its snapshot but not carried (R767000)"
        ));
    }
    for id in carried
        .keys()
        .filter(|id| !snapshot.contains_key(*id) && !beside.contains_key(*id))
    {
        problems.push(format!(
            "{version}: \"{id}\" is carried but not in its snapshot (R767000)"
        ));
    }
    for (id, def) in beside {
        match carried.get(id) {
            None => problems.push(format!(
                "{version}: \"{id}\", which its cards' refs name, is not carried (R5575000)"
            )),
            Some(held) if serde_json::to_string(def).ok() != serde_json::to_string(held).ok() => {
                problems.push(format!(
                    "{version}: \"{id}\" is carried beside its snapshot unlike the build's definition (R5575000)"
                ));
            }
            Some(_) => {}
        }
    }
    let shared: Vec<&String> = snapshot.keys().filter(|id| carried.contains_key(*id)).collect();
    let carried_order: Vec<&String> = carried.keys().filter(|id| snapshot.contains_key(*id)).collect();
    if shared != carried_order {
        problems.push(format!(
            "{version}: its cards are carried in another order than its snapshot's (R767000)"
        ));
    }
    for id in snapshot.keys() {
        let Some(held) = carried.get(id) else {
            continue;
        };
        if serde_json::to_string(held).ok().as_ref() != written.get(id) {
            problems.push(format!(
                "{version}: \"{id}\" is carried unlike its snapshot (R767000)"
            ));
        }
        if !has_script(id) {
            problems.push(format!(
                "{version}: \"{id}\" has no script on it: keep the one it ran in jackioh_cards::KEPT_SCRIPTS (R767000)"
            ));
        }
    }
    problems
}

pub(crate) fn git(repo_root: &Path, args: &[&str], extra_env: &[(&str, &str)]) -> anyhow::Result<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(repo_root)
        .envs(extra_env.iter().copied())
        .output()
        .with_context(|| format!("git {} could not run", args.join(" ")))?;
    if !output.status.success() {
        bail!(
            "git {} failed ({}): {}",
            args.join(" "),
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    String::from_utf8(output.stdout)
        .with_context(|| format!("git {} printed text that is not UTF-8", args.join(" ")))
}

pub fn adding_commit(repo_root: &Path, rel_path: &str) -> anyhow::Result<String> {
    let log = git(
        repo_root,
        &[
            "log",
            "--first-parent",
            "--format=%H",
            "--diff-filter=A",
            "--",
            rel_path,
        ],
        &[],
    )?;
    Ok(log
        .split('\n')
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .to_string())
}

/// A unix timestamp as a UTC YYYY-MM-DD, by arithmetic over days (Howard Hinnant's civil_from_days),
/// never the clock.
pub fn utc_date_of(unix_seconds: i64) -> String {
    let days = unix_seconds.div_euclid(86400) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    let full_year = if month <= 2 { year + 1 } else { year };
    format!("{full_year}-{month:02}-{day:02}")
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShipResult {
    pub shipped: Vec<String>,
}

struct Queued {
    name: String,
    fragment: PendingFragment,
    commit: String,
    at: usize,
}

struct Proved {
    name: String,
    fragment: PendingFragment,
    commit: String,
    version: String,
    tier: Tier,
    plays: Vec<String>,
    includes: Option<Vec<String>>,
    snapshot: Catalog,
    /// R2173000: the version's BUSTED and complicated lists, once it holds a card that reads them.
    lists: Option<String>,
}

pub(crate) fn sets_of(catalog: &Catalog) -> Vec<SetName> {
    let mut sets = Vec::new();
    for entry in catalog.values() {
        let named = entry.get("set").and_then(js::Json::as_str);
        if let Some(set) = named.and_then(|set| SetName::ALL.iter().find(|known| known.as_str() == set))
            && !sets.contains(set)
        {
            sets.push(*set);
        }
    }
    sets
}

/// R1366000: the classifier's reading of a fragment, its tier and the families that play differently in
/// it (`classify::read_diff`, `classify::classify`, R1365000); the fragment's `plays` and `rule` count as
/// stage 2's, which the pull request's `classify` check confirmed, and so do its `restarts` (R8341012). A
/// patch that changes no card (R2529000) reads as a micro. R3944000: `ship_patches` names the version from `classify::shipped_tier` of this
/// tier, a major or a micro, since only the day's cut (`cut_patch`) makes a patch.
fn tier_of(previous: &Catalog, snapshot: &Catalog, fragment: &PendingFragment) -> (Tier, Vec<String>) {
    let before = classify::Side::of_catalog(previous.clone(), sets_of(previous));
    let after = classify::Side::of_catalog(snapshot.clone(), sets_of(snapshot));
    let mut diff = classify::read_diff(&before, &after, &[]);
    diff.named_major = fragment.major.is_some_and(classify::major_named);
    let checked = classify::Checked {
        scripts: fragment
            .plays
            .iter()
            .chain(&fragment.restarts)
            .map(|id| classify::family(id))
            .collect(),
        rule: fragment.rule,
        ..classify::Checked::default()
    };
    let classification = classify::classify(&diff, Some(&checked));
    (classification.tier.unwrap_or(Tier::Micro), classification.cards)
}

/// R646: `previous` with each of `claims` as `current` holds it (dropped where `current` has none) and
/// every other card as `previous` holds it, in `current`'s order, a card only `previous` holds kept after
/// the card it followed there.
fn with_claims(previous: &Catalog, current: &Catalog, claims: &[String]) -> Catalog {
    let claimed: IndexSet<&str> = claims.iter().map(String::as_str).collect();
    let mut snapshot = Catalog::new();
    let mut put = |id: &String| {
        let entry = if claimed.contains(id.as_str()) {
            current.get(id)
        } else {
            previous.get(id)
        };
        if let Some(entry) = entry {
            snapshot.insert(id.clone(), entry.clone());
        }
    };
    let mut before = previous.keys().peekable();
    for id in current.keys() {
        if previous.contains_key(id) {
            for earlier in before.by_ref() {
                if earlier == id {
                    break;
                }
                if !current.contains_key(earlier) {
                    put(earlier);
                }
            }
        }
        put(id);
    }
    for left in before {
        if !current.contains_key(left) {
            put(left);
        }
    }
    snapshot
}

/// Promotes every pending fragment to a shipped patch in the order of the first-parent commit that added
/// it (ship order, R646), dated by that commit. Its snapshot is the patch before it with the cards it
/// claims as `catalog.json` holds them now (`with_claims`), and its version is named from its tier
/// (`tier_of`, `versions::name_by_tier`, R1366000). Idempotent.
pub fn ship_patches(repo_root: &Path) -> anyhow::Result<ShipResult> {
    let paths = patch_paths(repo_root);
    let files = read_fragments(&paths.pending_dir)?;
    if files.is_empty() {
        return Ok(ShipResult { shipped: Vec::new() });
    }

    let problems = check_patches(repo_root)?;
    if !problems.is_empty() {
        bail!("cannot ship pending fragments:\n{}", problems.join("\n"));
    }

    let order: IndexMap<String, usize> = git(repo_root, &["log", "--first-parent", "--format=%H"], &[])?
        .split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .enumerate()
        .map(|(index, sha)| (sha.to_string(), index))
        .collect();
    let mut queued = Vec::with_capacity(files.len());
    for NamedFragment { name, fragment } in files {
        let rel = format!("{PATCHES_REL}/pending/{name}");
        let commit = adding_commit(repo_root, &rel)?;
        if commit.is_empty() {
            bail!(
                "pending/{name} was not added on this history's first-parent line (ship needs full history)"
            );
        }
        let Some(&at) = order.get(&commit) else {
            bail!("pending/{name} was added by {commit}, which is not on this history's first-parent line");
        };
        queued.push(Queued {
            name,
            fragment,
            commit,
            at,
        });
    }
    queued.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.name.cmp(&b.name)));

    let mut patches = read_patches(&paths.patches_json)?;
    let mut taken: IndexSet<String> = patches.iter().map(|patch| patch.version.clone()).collect();
    let mut shipped = read_shipped(&paths.shipped_json)?;
    let Some(newest) = patches.last() else {
        bail!("patches.json holds no shipped patch");
    };
    let mut newest_name = newest.version.clone();
    let mut since_host = micros_since_host(&patches);
    // R646, R1280000: the claims, which `check` proves cover every change once, build the history; the
    // last snapshot is `catalog.json` itself.
    let file = fs::read_to_string(&paths.catalog)
        .with_context(|| format!("{} cannot be read", paths.catalog.display()))?;
    let current_text =
        shipped_text(&file).with_context(|| format!("{} is not a catalog", paths.catalog.display()))?;
    let current: Catalog = serde_json::from_str(&current_text)
        .with_context(|| format!("{} is not a catalog", paths.catalog.display()))?;
    let mut previous = read_snapshot(&newest.version, &paths.dir)?;
    let mut prior = previous.clone();
    let mut prior_version = Some(newest.version.clone());
    // R3049000: no version ships a win-rate table since #3049; the frozen `win_rates/` files stay (R1329000).
    // R2173000: a version that holds a card reading the BUSTED or complicated lists ships the lists the
    // scripts make as they stand; one that holds none keeps none.
    let full: Catalog = serde_json::from_str(&file)
        .with_context(|| format!("{} is not a catalog", paths.catalog.display()))?;
    let scripts = card_lists::working(repo_root, &full)?;
    let lists_text = js::stringify_records(&scripts.lists(), crate::format_json::CARD_LISTS_DEPTH);
    // Every snapshot, tier and name is computed before anything is written (R1366000), so an unnameable
    // fragment fails before the first write.
    let mut proved = Vec::with_capacity(queued.len());
    let count = queued.len();
    for (
        at,
        Queued {
            name,
            fragment,
            commit,
            ..
        },
    ) in queued.into_iter().enumerate()
    {
        let snapshot = with_claims(&previous, &current, &fragment.cards);
        let changed: IndexSet<String> = differing_ids(&previous, &snapshot).into_iter().collect();
        let claimed: IndexSet<String> = fragment.cards.iter().cloned().collect();
        if changed != claimed {
            bail!(
                "pending/{name}: its claims {} change {} from the patch before it; nothing was shipped",
                js::stringify(&fragment.cards),
                js::stringify(&changed.iter().collect::<Vec<_>>())
            );
        }
        if at + 1 == count && snapshot != current {
            bail!(
                "the pending fragments' claims do not make catalog.json, so the newest snapshot would not be it; nothing was shipped"
            );
        }
        let lists = scripts
            .readers
            .iter()
            .any(|id| snapshot.contains_key(id))
            .then(|| lists_text.clone());
        let (read, plays) = tier_of(&previous, &snapshot, &fragment);
        let tier = classify::shipped_tier(read);
        let version = next_ship_name(
            &taken,
            &name_by_tier(tier, &newest_name).with_context(|| format!("pending/{name} cannot be named"))?,
        )?;
        taken.insert(version.clone());
        newest_name = version.clone();
        let shipping = if at + 1 == count {
            current.clone()
        } else {
            snapshot.clone()
        };
        previous = snapshot;
        let includes = if tier == Tier::Major {
            Some(std::mem::take(&mut since_host)).filter(|micros| !micros.is_empty())
        } else {
            since_host.push(version.clone());
            None
        };
        proved.push(Proved {
            name,
            fragment,
            commit,
            version,
            tier,
            plays,
            includes,
            snapshot: shipping,
            lists,
        });
    }
    let Some(last) = proved.last() else {
        bail!("no pending fragment to ship");
    };

    bump_sites(&last.version, repo_root)?;
    let mut names = Vec::with_capacity(proved.len());
    for Proved {
        name,
        fragment,
        commit,
        version,
        tier,
        plays,
        includes,
        snapshot,
        lists,
    } in proved
    {
        let written = write_snapshot(&version, &paths.dir, Some(&prior), &snapshot)?;
        prior = snapshot;
        let shipped_before = prior_version.replace(version.clone());
        let fragment_records = fragment.records;
        let restarts: std::collections::BTreeSet<String> =
            fragment.restarts.iter().map(|id| classify::family(id)).collect();
        let timestamp = git(repo_root, &["log", "-1", "--format=%ct", &commit], &[])?;
        let seconds: i64 = timestamp
            .trim()
            .parse()
            .with_context(|| format!("git printed {timestamp:?} as the time of {commit}"))?;
        patches.push(PatchEntry {
            version: version.clone(),
            date: utc_date_of(seconds),
            title: fragment.title,
            source: fragment.sources,
            notes: fragment.notes,
            player: Some(fragment.player),
            commits: Some(vec![commit.clone()]),
            reconstructed: Some(false),
            tier: Some(tier),
            plays: Some(plays),
            restarts: (!restarts.is_empty()).then(|| restarts.into_iter().collect()),
            system: false,
            includes,
            fragment: Some(fragment_stem(&name).to_string()),
            changes: Vec::new(),
        });
        let card_metrics_blob = match lists {
            Some(lists) => {
                write_table(
                    &version,
                    shipped_before.as_deref(),
                    &paths.dir.join(card_lists::LISTS_DIR),
                    &lists,
                )?;
                Some(git_blob_hash(&lists))
            }
            None => None,
        };
        let records_blob = match &fragment_records {
            Some(table) => {
                let records = records_path(&version, &paths.dir)?;
                fs::create_dir_all(paths.dir.join(RECORDS_DIR))
                    .with_context(|| format!("{} cannot be created", records.display()))?;
                write_records(&records, table, crate::format_json::TABLE_DEPTH)?;
                let text = fs::read_to_string(&records)
                    .with_context(|| format!("{} cannot be read", records.display()))?;
                Some(git_blob_hash(&text))
            }
            None => None,
        };
        shipped.push(ShippedEntry {
            version: version.clone(),
            commit,
            blob: git_blob_hash(&written),
            win_rates_blob: None,
            card_metrics_blob,
            records_blob,
        });
        remove_file(&paths.pending_dir.join(&name));
        names.push(version);
    }
    write_records(&paths.patches_json, &patches, crate::format_json::PATCHES_DEPTH)?;
    write_json(&paths.shipped_json, &shipped)?;
    rebuild_derived(&paths.dir)?;
    Ok(ShipResult { shipped: names })
}

/// R3944000: whether a shipped entry hosts micros on the Patch notes page and closes a day's span: a
/// major or a patch (an entry shipped before tiers were recorded counts as one).
fn hosts(patch: &PatchEntry) -> bool {
    patch.tier != Some(Tier::Micro)
}

/// R3944000: the versions of the micros after the newest major or patch, oldest first.
fn micros_since_host(patches: &[PatchEntry]) -> Vec<String> {
    let start = patches.iter().rposition(hosts).map_or(0, |at| at + 1);
    patches[start..]
        .iter()
        .map(|patch| patch.version.clone())
        .collect()
}

/// R3944000: every `includes` out of place: on a micro, or on a major or patch naming anything but the
/// micros between it and the one before it, oldest first. One with none (shipped before #3944) is whole.
fn includes_problems(patches: &[PatchEntry]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut since: Vec<String> = Vec::new();
    for patch in patches {
        if !hosts(patch) {
            if patch.includes.is_some() {
                problems.push(format!(
                    "patches.json's {} is a micro but lists the micros it includes; only a major or a patch rolls micros up (R3944000)",
                    patch.version
                ));
            }
            since.push(patch.version.clone());
            continue;
        }
        if let Some(includes) = &patch.includes
            && *includes != since
        {
            problems.push(format!(
                "patches.json's {} includes {} but the micros since the major or patch before it are {} (R3944000)",
                patch.version,
                js::stringify(includes),
                js::stringify(&since)
            ));
        }
        since.clear();
    }
    problems
}

/// R4779000: every pending fragment whose stem a shipped version already records as its `fragment`: a
/// kept script keyed by it would resolve to the version before the old one.
pub(crate) fn reused_fragment_problems(patches: &[PatchEntry], files: &[NamedFragment]) -> Vec<String> {
    let mut problems = Vec::new();
    for NamedFragment { name, .. } in files {
        let stem = fragment_stem(name);
        if let Some(patch) = patches
            .iter()
            .find(|patch| patch.fragment.as_deref() == Some(stem))
        {
            problems.push(format!(
                "pending/{name}: {} already shipped from a fragment of that name, so a kept script keyed \"fragment:{stem}\" would resolve to the version before it: give the fragment another title (R4779000)",
                patch.version
            ));
        }
    }
    problems
}

/// R3944000: the daily patch's player note (R724001), merged from its micros' notes: the title of the
/// micro whose plays hold the most families (the oldest of a tie) and how many more changes it rolls up,
/// then under each heading the micros' lines in order, a shared line once.
fn merged_note(micros: &[PatchEntry]) -> PlayerNote {
    let lead = micros
        .iter()
        .enumerate()
        .max_by_key(|(at, patch)| (patch.plays.as_ref().map_or(0, Vec::len), std::cmp::Reverse(*at)))
        .map(|(_, patch)| patch);
    let lead_title = lead.map_or_else(String::new, |patch| {
        patch
            .player
            .as_ref()
            .map_or_else(|| patch.title.clone(), |note| note.title.clone())
    });
    let more = micros.len().saturating_sub(1);
    let title = match more {
        0 => lead_title,
        1 => format!("{lead_title}, and 1 more change"),
        n => format!("{lead_title}, and {n} more changes"),
    };
    let section = |pick: fn(&PlayerNote) -> &[String]| -> Vec<String> {
        let lines: IndexSet<String> = micros
            .iter()
            .filter_map(|patch| patch.player.as_ref())
            .flat_map(|note| pick(note).iter().cloned())
            .collect();
        lines.into_iter().collect()
    };
    PlayerNote {
        title,
        new: section(|note| note.new.as_slice()),
        balance: section(|note| note.balance.as_slice()),
        changes: section(|note| note.changes.as_slice()),
        text: section(|note| note.text.as_slice()),
        fixes: section(|note| note.fixes.as_slice()),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CutResult {
    Cut { version: String, includes: Vec<String> },
    Nothing(String),
}

/// R3944000: the day's patch. Rolls every micro shipped since the newest major or patch into the next
/// `v0.X.Y`: `tier: patch`, `includes` (those micros, oldest first), `plays` (united), a merged player
/// note (`merged_note`) and the newest micro's snapshot (and card lists) byte for byte, so its `changes`
/// are none. Dated, and recorded in `shipped.json` at, the commit it was cut from (HEAD); no `commits`;
/// bumps the catalog version everywhere. Writes nothing when no micro followed the newest major or
/// patch, or, with `production` (a git ref, as `origin/_production`), while that ref's `patches.json`
/// does not hold the newest major or patch yet, so each daily patch is one production release. Refuses
/// while fragments are pending: `patches ship` runs first. No clock (CLAUDE.md rule 4).
pub fn cut_patch(repo_root: &Path, production: Option<&str>) -> anyhow::Result<CutResult> {
    let paths = patch_paths(repo_root);
    if !read_fragments(&paths.pending_dir)?.is_empty() {
        bail!("fragments are pending; run `patches ship` first, so the cut rolls up what it ships");
    }
    let mut patches = read_patches(&paths.patches_json)?;
    let Some(host_at) = patches.iter().rposition(hosts) else {
        bail!("patches.json holds no major or patch for a cut to follow");
    };
    let host = patches[host_at].version.clone();
    let micros: Vec<PatchEntry> = patches[host_at + 1..].to_vec();
    let Some(newest) = micros.last() else {
        return Ok(CutResult::Nothing(format!("no micro has shipped since {host}")));
    };
    if let Some(reference) = production {
        let text = git(
            repo_root,
            &["show", &format!("{reference}:{PATCHES_REL}/patches.json")],
            &[],
        )?;
        let live: Vec<PatchEntry> = serde_json::from_str(&text)
            .with_context(|| format!("{reference}'s patches.json is not a patch list"))?;
        if !live.iter().any(|patch| patch.version == host) {
            return Ok(CutResult::Nothing(format!(
                "{reference} does not hold {host} yet, so the cut waits for production"
            )));
        }
    }
    let taken: IndexSet<String> = patches.iter().map(|patch| patch.version.clone()).collect();
    let version = next_ship_name(
        &taken,
        &name_by_tier(Tier::Patch, &newest.version).context("the daily patch cannot be named")?,
    )?;
    let includes: Vec<String> = micros.iter().map(|patch| patch.version.clone()).collect();
    let plays: Vec<String> = micros
        .iter()
        .flat_map(|patch| patch.plays.iter().flatten().cloned())
        .collect::<std::collections::BTreeSet<String>>()
        .into_iter()
        .collect();
    let head = git(repo_root, &["rev-parse", "HEAD"], &[])?.trim().to_string();
    let timestamp = git(repo_root, &["log", "-1", "--format=%ct", &head], &[])?;
    let seconds: i64 = timestamp
        .trim()
        .parse()
        .with_context(|| format!("git printed {timestamp:?} as the time of {head}"))?;

    let snapshot = read_snapshot(&newest.version, &paths.dir)?;
    let lists_from = card_lists::lists_path(&newest.version, &paths.dir)?;
    let lists = match fs::read_to_string(&lists_from) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            return Err(error).with_context(|| format!("{} cannot be read", lists_from.display()));
        }
    };

    bump_sites(&version, repo_root)?;
    let raw = write_snapshot(&version, &paths.dir, Some(&snapshot), &snapshot)?;
    let card_metrics_blob = match lists {
        Some(lists) => {
            write_table(
                &version,
                Some(&newest.version),
                &paths.dir.join(card_lists::LISTS_DIR),
                &lists,
            )?;
            Some(git_blob_hash(&lists))
        }
        None => None,
    };
    let span = match (includes.first(), includes.last()) {
        (Some(first), Some(last)) if first != last => format!("{first} to {last}"),
        _ => newest.version.clone(),
    };
    let listed: Vec<String> = micros
        .iter()
        .map(|patch| format!("{} ({})", patch.version, patch.title))
        .collect();
    patches.push(PatchEntry {
        version: version.clone(),
        date: utc_date_of(seconds),
        title: format!("Patch: the daily patch, rolling up {span}"),
        source: format!("patches cut at {head}: {}", includes.join(", ")),
        notes: format!(
            "The day's patch (R3944000): it rolls up the micros shipped since {host}, each a snapshot of its own: {}.",
            listed.join("; ")
        ),
        player: Some(merged_note(&micros)),
        commits: None,
        reconstructed: Some(false),
        tier: Some(Tier::Patch),
        plays: Some(plays),
        restarts: None,
        system: false,
        includes: Some(includes.clone()),
        fragment: None,
        changes: Vec::new(),
    });
    let mut shipped = read_shipped(&paths.shipped_json)?;
    shipped.push(ShippedEntry {
        version: version.clone(),
        commit: head,
        blob: git_blob_hash(&raw),
        win_rates_blob: None,
        card_metrics_blob,
        // R3882000: the cut ships no win rates of record; the micros it rolls up shipped theirs.
        records_blob: None,
    });
    write_records(&paths.patches_json, &patches, crate::format_json::PATCHES_DEPTH)?;
    write_json(&paths.shipped_json, &shipped)?;
    rebuild_derived(&paths.dir)?;
    Ok(CutResult::Cut { version, includes })
}

/// R5558000: `patches backfill-simple`: gives every version from `from` on whose kept lists lack the
/// simple list (R5239009) the one its own scripts made, counted with the build's counter and
/// `SIMPLE_CODE_LINES` (the working tree's where that commit states none) at the commit its ship read
/// (`read_commit`). A commit whose scripts do not make the version's kept BUSTED and complicated lists is
/// no proof, so it stops before writing anything. Every version's lists are read before any is written,
/// each version from `from` on is written again (R5268001: kept once while it does not change), and the
/// versions given a list are returned, oldest first; a second run gives none and writes nothing.
pub(crate) fn backfill_simple(repo_root: &Path, from: &str) -> anyhow::Result<Vec<String>> {
    let paths = patch_paths(repo_root);
    let versions: Vec<String> = read_patches(&paths.patches_json)?
        .into_iter()
        .map(|patch| patch.version)
        .collect();
    let first = versions
        .iter()
        .position(|version| version == from)
        .with_context(|| format!("{from} is not in patches.json"))?;
    let mut kept = Vec::with_capacity(versions.len());
    for version in &versions {
        kept.push(card_lists::read_lists(&card_lists::lists_path(
            version, &paths.dir,
        )?)?);
    }
    let mut given = Vec::new();
    for (version, lists) in versions.iter().zip(kept.iter_mut()).skip(first) {
        let Some(lists) = lists else {
            continue;
        };
        if lists.simple.is_some() {
            continue;
        }
        let delta = format!("{PATCHES_REL}/{}/{version}.json", patches_io::DELTAS_DIR);
        let log = git(
            repo_root,
            &["log", "--format=%H", "--diff-filter=A", "--", &delta],
            &[],
        )?;
        let Some(added) = log.lines().map(str::trim).rfind(|line| !line.is_empty()) else {
            bail!("{version}: no commit added {delta}, so nothing shows the scripts it shipped with");
        };
        let message = git(repo_root, &["log", "-1", "--format=%B", added], &[])?;
        let commit = read_commit(&message).unwrap_or(added);
        let catalog = classify::show(repo_root, commit, classify::CATALOG_PATH)
            .with_context(|| format!("{version}: {commit} has no {}", classify::CATALOG_PATH))?;
        let catalog: Catalog =
            serde_json::from_str(&catalog).with_context(|| format!("{version}: {commit}'s catalog"))?;
        let scripts = card_lists::at_rev(repo_root, commit, &catalog)
            .with_context(|| format!("{version}: {commit}'s card scripts"))?;
        let made = scripts.lists();
        if made.busted != lists.busted || made.complicated != lists.complicated {
            bail!(
                "{version}: the scripts at {commit}, the commit its ship read, do not make its kept BUSTED and complicated lists, so they cannot show its simple cards; nothing was written"
            );
        }
        let at_most = match scripts.simple_at_most {
            Some(at_most) => at_most,
            None => card_lists::working_simple_at_most(repo_root)?,
        };
        lists.simple = Some(scripts.at_most(at_most));
        given.push(version.clone());
    }
    if given.is_empty() {
        return Ok(given);
    }
    let folder = paths.dir.join(card_lists::LISTS_DIR);
    for (at, version) in versions.iter().enumerate().skip(first) {
        let Some(lists) = &kept[at] else {
            continue;
        };
        let previous = at.checked_sub(1).map(|before| versions[before].as_str());
        let text = js::stringify_records(lists, crate::format_json::CARD_LISTS_DEPTH);
        write_table(version, previous, &folder, &text)?;
    }
    patches_io::encode_tables(&folder, &versions)?;
    Ok(given)
}

/// R5558000: the commit a ship's or a cut's commit read its scripts at, as `patches-ship.yml` names it in
/// the commit's message ("… on main at <sha> …"); `None` when it names none.
fn read_commit(message: &str) -> Option<&str> {
    const MARK: &str = "on main at ";
    let at = message.find(MARK)? + MARK.len();
    let sha = message.get(at..at + 40)?;
    sha.chars().all(|c| c.is_ascii_hexdigit()).then_some(sha)
}

fn is_iso_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

const FRAGMENT_USAGE: &str = "usage: patches \"<title>\" [--source …] [--notes …] [--cards <id,...>] [--plays <id,...>] [--rule] [--restarts <id,...>] [--visual] [--system <issue>] [--major <issue>]";

fn is_old_version_argument(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next() == Some('v') && chars.next().is_some_and(|c| c.is_ascii_digit()) && !text.contains(' ')
}

fn id_list(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .collect()
}

/// `patches "<title>" [flags]`, or the old form `patches <version> [date] "<title>" [flags]`, whose version
/// is only said to be ignored (R1366000).
fn parse_fragment_args(argv: &[String]) -> anyhow::Result<FragmentArgs> {
    let mut positional: Vec<&str> = Vec::new();
    let mut flags: IndexMap<&str, &str> = IndexMap::new();
    let (mut rule, mut visual) = (None, None);
    let mut i = 0;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "--rule" {
            rule = Some(true);
            i += 1;
        } else if arg == "--visual" {
            visual = Some(true);
            i += 1;
        } else if let Some(flag) = arg.strip_prefix("--") {
            let Some(value) = argv.get(i + 1) else {
                bail!("{arg} needs a value");
            };
            flags.insert(flag, value.as_str());
            i += 2;
        } else {
            positional.push(arg);
            i += 1;
        }
    }
    let (version, rest) = match positional.split_first() {
        Some((first, rest)) if !rest.is_empty() && is_old_version_argument(first) => (Some(*first), rest),
        _ => (None, &positional[..]),
    };
    let (title, date) = match rest {
        [title] => (*title, flags.get("date").copied()),
        [date, title] if version.is_some() => (*title, Some(*date)),
        _ => bail!(FRAGMENT_USAGE),
    };
    if let Some(date) = date
        && !is_iso_date(date)
    {
        bail!("\"{date}\" is not a YYYY-MM-DD date");
    }
    let issue_of = |flag: &str| {
        flags
            .get(flag)
            .map(|issue| {
                issue
                    .trim_start_matches('#')
                    .parse::<u32>()
                    .with_context(|| format!("--{flag} takes an issue number, not \"{issue}\""))
            })
            .transpose()
    };
    let (system, major) = (issue_of("system")?, issue_of("major")?);
    Ok(FragmentArgs {
        version: version.map(str::to_string),
        title: title.to_string(),
        date: date.map(str::to_string),
        sources: flags.get("source").map(|source| (*source).to_string()),
        notes: flags.get("notes").map(|notes| (*notes).to_string()),
        cards: flags.get("cards").map(|cards| id_list(cards)),
        plays: flags.get("plays").map(|plays| id_list(plays)),
        rule,
        restarts: flags.get("restarts").map(|restarts| id_list(restarts)),
        visual,
        system,
        major,
        player: None,
    })
}

/// `patches check`'s failure: each problem on its own line, outside the `patches:` prefix every other error carries.
#[derive(Debug)]
struct CheckFailed(Vec<String>);

impl fmt::Display for CheckFailed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lines: Vec<String> = self
            .0
            .iter()
            .map(|problem| format!("patches check: {problem}"))
            .collect();
        f.write_str(&lines.join("\n"))
    }
}

impl std::error::Error for CheckFailed {}

/// Every form `main` below dispatches: the fragment form first, then one `patches <command>`
/// per arm, in the order the top-level help names them. The bare-call error and `Args`' help
/// both print this, so the three lists cannot disagree.
pub const USAGE: &str = "usage: patches \"<title>\" [--source …] [--notes …] [--cards <id,...>] [--plays <id,...>] [--rule] [--restarts <id,...>] [--visual] [--system <issue>] [--major <issue>] | patches check | patches ship | patches cut [--production <ref>] | patches retcon | patches encode | patches backfill-simple | patches log <base>..<head> [--bodies <path>]";

fn main(repo_root: &Path, argv: &[String]) -> anyhow::Result<()> {
    let command = argv.first().map(String::as_str);
    if command == Some("check") {
        let mut problems = check_patches(repo_root)?;
        problems.extend(check_carried(&patch_paths(repo_root))?);
        problems.extend(check_kept_keys(&patch_paths(repo_root))?);
        if !problems.is_empty() {
            return Err(anyhow::Error::new(CheckFailed(problems)));
        }
        println!(
            "patches check: every catalog change is claimed by exactly one pending fragment, and every older shipped version is carried for replays (R767000)"
        );
        return Ok(());
    }
    if command == Some("retcon") {
        return crate::retcon::run(repo_root, &argv[1..]);
    }
    if command == Some("encode") {
        let dir = patch_paths(repo_root).dir;
        let encoded = patches_io::encode_history(&dir)?;
        match (encoded.first(), encoded.last()) {
            (Some(first), Some(last)) => println!(
                "patches encode: {} snapshot file(s), {first} to {last}, are deltas now (R5268000)",
                encoded.len()
            ),
            _ => println!("patches encode: no snapshot file left"),
        }
        let versions: Vec<String> = read_patches(&dir.join("patches.json"))?
            .into_iter()
            .map(|patch| patch.version)
            .collect();
        for folder in ["win_rates", card_lists::LISTS_DIR] {
            let removed = patches_io::encode_tables(&dir.join(folder), &versions)?;
            println!("patches encode: {folder}/ kept {removed} repeated table(s) once (R5268001)");
        }
        return Ok(());
    }
    if command == Some("log") {
        return crate::technical::main(repo_root, &argv[1..]);
    }
    if command == Some("ship") {
        let result = ship_patches(repo_root)?;
        if result.shipped.is_empty() {
            println!("patches ship: no pending fragments, nothing changed");
        } else {
            for version in &result.shipped {
                println!("patches ship: shipped {version}");
            }
        }
        return Ok(());
    }
    if command == Some("backfill-simple") {
        let given = backfill_simple(repo_root, card_lists::SIMPLE_LISTS_FROM)?;
        if given.is_empty() {
            println!(
                "patches backfill-simple: every version from {} keeps its simple list, nothing changed",
                card_lists::SIMPLE_LISTS_FROM
            );
        }
        for version in &given {
            println!("patches backfill-simple: {version} keeps its simple list (R5558000)");
        }
        return Ok(());
    }
    if command == Some("cut") {
        let production = match &argv[1..] {
            [] => None,
            [flag, reference] if flag == "--production" => Some(reference.as_str()),
            _ => bail!("usage: patches cut [--production <ref>]"),
        };
        match cut_patch(repo_root, production)? {
            CutResult::Cut { version, includes } => {
                println!("patches cut: cut {version}, rolling up {}", includes.join(", "));
            }
            CutResult::Nothing(why) => println!("patches cut: nothing to cut: {why}"),
        }
        return Ok(());
    }
    if command.is_none() {
        bail!(USAGE);
    }
    let args = parse_fragment_args(argv)?;
    if let Some(version) = &args.version {
        eprintln!(
            "patches: {version} is ignored: patches ship names the version from the patch's tier (R1366000)"
        );
    }
    let NamedFragment { name, fragment } = write_fragment(repo_root, &args)?;
    let listed = if fragment.cards.is_empty() {
        " (the catalog matches the newest snapshot)".to_string()
    } else {
        format!(" ({})", fragment.cards.join(", "))
    };
    let plays = if fragment.plays.is_empty() {
        String::new()
    } else {
        format!(", plays {}", fragment.plays.join(", "))
    };
    let rule = if fragment.rule { ", and a rule" } else { "" };
    println!(
        "fragment pending/{name}: claims {} card(s){listed}{plays}{rule}",
        fragment.cards.len()
    );
    Ok(())
}

/// `cargo jackioh patches …` (SURFACE §12). The arguments go to the hand-written parser below,
/// so the fragment form and every subcommand share one positional list.
#[derive(clap::Args)]
pub struct Args {
    #[arg(trailing_var_arg = true, allow_hyphen_values = true, value_name = "ARGS", help = USAGE)]
    pub argv: Vec<String>,
}

pub fn run(args: Args) -> anyhow::Result<()> {
    main(&repo_root(), &args.argv).map_err(|error| {
        if error.is::<CheckFailed>() {
            error
        } else {
            anyhow!("patches: {error:#}")
        }
    })
}

/* tests */

#[cfg(test)]
mod tests {
    use super::js::{Json, Object};

    pub(super) fn object(pairs: Vec<(&str, Json)>) -> Object {
        pairs
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect()
    }

    pub(super) fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_string()).collect()
    }

    mod versions_test {
        mod name_by_tier {
            use crate::classify::Tier;
            use crate::patches::versions::name_by_tier;

            fn refused(tier: Tier, newest: &str) -> String {
                format!("{:#}", name_by_tier(tier, newest).expect_err("refused"))
            }

            #[test]
            fn r650_r1366000_names_a_micro_the_newest_version_with_the_next_letter() {
                assert_eq!(name_by_tier(Tier::Micro, "v0.3.17").unwrap(), "v0.3.17b");
                assert_eq!(name_by_tier(Tier::Micro, "v0.3.17b").unwrap(), "v0.3.17c");
                assert_eq!(name_by_tier(Tier::Micro, "v0.4.0").unwrap(), "v0.4.0b");
            }

            #[test]
            fn r1366000_names_a_patch_the_next_x_and_a_major_the_next_z() {
                assert_eq!(name_by_tier(Tier::Patch, "v0.3.17").unwrap(), "v0.3.18");
                assert_eq!(name_by_tier(Tier::Patch, "v0.3.17c").unwrap(), "v0.3.18");
                assert_eq!(name_by_tier(Tier::Patch, "v0.3.9").unwrap(), "v0.3.10");
                assert_eq!(name_by_tier(Tier::Major, "v0.3.17").unwrap(), "v0.4.0");
                assert_eq!(name_by_tier(Tier::Major, "v0.3.17c").unwrap(), "v0.4.0");
                assert_eq!(name_by_tier(Tier::Major, "v0.9.2").unwrap(), "v0.10.0");
            }

            #[test]
            fn r2204000_a_wrapped_set_is_named_within_the_line_and_an_unwrapped_one_opens_the_next() {
                use crate::patches::patches_io::{Catalog, PendingFragment};
                let entry = |id: &str, set: &str| {
                    let json = serde_json::json!({ "id": id, "name": id, "set": set, "cost": 1 });
                    (id.to_string(), serde_json::from_value(json).expect("an entry"))
                };
                let previous: Catalog = [entry("core-001", "Core")].into_iter().collect();
                let with = |set: &str, prefix: &str| -> Catalog {
                    let mut catalog = previous.clone();
                    catalog.extend(
                        (1..=crate::classify::PATCH_MIN_CARDS)
                            .map(|k| entry(&format!("{prefix}-{k:03}"), set)),
                    );
                    catalog
                };
                let fragment = PendingFragment::default();
                let (tier, plays) = crate::patches::tier_of(
                    &previous,
                    &with("Training Grounds", "traininggrounds"),
                    &fragment,
                );
                assert_eq!(tier, Tier::Patch);
                assert_eq!(plays.len(), crate::classify::PATCH_MIN_CARDS);
                assert_eq!(name_by_tier(tier, "v0.5.0").unwrap(), "v0.5.1");
                assert_eq!(name_by_tier(tier, "v0.5.0d").unwrap(), "v0.5.1");
                let (tier, _) = crate::patches::tier_of(&previous, &with("Classic", "classic"), &fragment);
                assert_eq!(tier, Tier::Major);
                assert_eq!(name_by_tier(tier, "v0.5.0").unwrap(), "v0.6.0");
            }

            // R3944000: a named system ships as a micro like any change; one no one named is refused.
            #[test]
            fn r2529000_r3944000_card_looks_and_a_named_system_ship_as_micros() {
                use crate::patches::patches_io::{
                    Catalog, CheckFragmentsArgs, NamedFragment, PendingFragment,
                };
                let entry = |id: String, cost: i64| {
                    let json = serde_json::json!({ "id": id, "name": id, "set": "Core", "cost": cost });
                    (id, serde_json::from_value(json).expect("an entry"))
                };
                let bar = crate::classify::PATCH_MIN_REPRINTS;
                let costing = |changed: usize| -> Catalog {
                    (1..=bar)
                        .map(|k| entry(format!("core-{k:03}"), if k <= changed { 2 } else { 1 }))
                        .collect()
                };
                let looks = PendingFragment {
                    visual: true,
                    ..PendingFragment::default()
                };
                let tier = |fragment: &PendingFragment, changed: usize| {
                    let (read, _) = crate::patches::tier_of(&costing(0), &costing(changed), fragment);
                    crate::classify::shipped_tier(read)
                };
                assert_eq!(tier(&looks, 0), Tier::Micro);
                let packs = PendingFragment {
                    system: Some(7),
                    ..PendingFragment::default()
                };
                assert_eq!(tier(&packs, 0), Tier::Micro);
                assert_eq!(tier(&packs, bar), Tier::Micro);

                let named = |name: &str, fragment: PendingFragment| NamedFragment {
                    name: name.to_string(),
                    fragment: PendingFragment {
                        title: name.to_string(),
                        sources: "#1".to_string(),
                        notes: "n".to_string(),
                        player: super::super::patches_ship_test::test_note(),
                        ..fragment
                    },
                };
                let catalog = costing(0);
                let check = |fragment: NamedFragment| {
                    crate::patches::patches_io::check_fragments(&CheckFragmentsArgs {
                        files: &[fragment],
                        catalog: &catalog,
                        newest: &catalog,
                    })
                };
                assert_eq!(check(named("looks.json", looks)), Vec::<String>::new());
                let refused = check(named("packs.json", packs));
                assert_eq!(refused.len(), 1, "{refused:?}");
                assert!(refused[0].contains("names no such system"), "{refused:?}");
                let args = crate::patches::parse_fragment_args(&super::super::strings(&[
                    "Patch: t", "--visual", "--system", "#7",
                ]))
                .unwrap();
                assert_eq!((args.visual, args.system), (Some(true), Some(7)));
            }

            // R9280001: a release the owner names is a major with no set shipped; one no one named is refused.
            #[test]
            fn r9280001_a_release_the_owner_names_is_a_major_and_no_other_is() {
                use crate::patches::patches_io::{
                    Catalog, CheckFragmentsArgs, NamedFragment, PendingFragment,
                };
                let entry = |cost: i64| -> Catalog {
                    let json =
                        serde_json::json!({ "id": "core-001", "name": "c", "set": "Core", "cost": cost });
                    [(
                        "core-001".to_string(),
                        serde_json::from_value(json).expect("an entry"),
                    )]
                    .into_iter()
                    .collect()
                };
                let claiming = |major: u32| PendingFragment {
                    title: "t".to_string(),
                    sources: "#1".to_string(),
                    notes: "n".to_string(),
                    player: super::super::patches_ship_test::test_note(),
                    cards: super::super::strings(&["core-001"]),
                    major: Some(major),
                    ..PendingFragment::default()
                };
                let named = crate::classify::MAJOR_RELEASES[0].0;
                let version = |fragment: &PendingFragment| {
                    let (read, _) = crate::patches::tier_of(&entry(1), &entry(2), fragment);
                    name_by_tier(crate::classify::shipped_tier(read), "v0.9.5c").unwrap()
                };
                assert_eq!(version(&claiming(named)), "v0.10.0");
                assert_eq!(version(&claiming(7)), "v0.9.5d");
                assert_eq!(version(&PendingFragment::default()), "v0.9.5d");
                assert_eq!(name_by_tier(Tier::Patch, "v0.10.0b").unwrap(), "v0.10.1");

                let check = |major: u32| {
                    crate::patches::patches_io::check_fragments(&CheckFragmentsArgs {
                        files: &[NamedFragment {
                            name: "t.json".to_string(),
                            fragment: claiming(major),
                        }],
                        catalog: &entry(2),
                        newest: &entry(1),
                    })
                };
                assert_eq!(check(named), Vec::<String>::new());
                let refused = check(7);
                assert_eq!(refused.len(), 1, "{refused:?}");
                assert!(refused[0].contains("names no such major"), "{refused:?}");
                let args = crate::patches::parse_fragment_args(&super::super::strings(&[
                    "Patch: t", "--major", "#7",
                ]))
                .unwrap();
                assert_eq!(args.major, Some(7));
            }

            // R2499000: `PATCH_MIN_REPRINTS` reprints read as the classifier's patch, one fewer as a micro;
            // R3944000: either ships as a micro.
            #[test]
            fn r2499000_r3944000_a_balance_pass_of_the_reprint_bar_reads_as_a_patch_and_ships_as_a_micro() {
                use crate::patches::patches_io::{Catalog, PendingFragment};
                let entry = |id: String, cost: i64| {
                    let json = serde_json::json!({ "id": id, "name": id, "set": "Core", "cost": cost });
                    (id, serde_json::from_value(json).expect("an entry"))
                };
                let bar = crate::classify::PATCH_MIN_REPRINTS;
                let costing = |changed: usize| -> Catalog {
                    (1..=bar)
                        .map(|k| entry(format!("core-{k:03}"), if k <= changed { 2 } else { 1 }))
                        .collect()
                };
                let fragment = PendingFragment::default();
                let (tier, plays) = crate::patches::tier_of(&costing(0), &costing(bar), &fragment);
                assert_eq!((tier, plays.len()), (Tier::Patch, bar));
                assert_eq!(crate::classify::shipped_tier(tier), Tier::Micro);
                let (tier, _) = crate::patches::tier_of(&costing(0), &costing(bar - 1), &fragment);
                assert_eq!(tier, Tier::Micro);
            }

            #[test]
            fn r1366000_refuses_a_newest_version_it_cannot_follow() {
                assert!(refused(Tier::Patch, "core-1").contains("no vA.B.C form"));
                assert!(refused(Tier::Micro, "v0.2.X").contains("no vA.B.C form"));
                assert_eq!(name_by_tier(Tier::Patch, "v0.2.5z").unwrap(), "v0.2.6");
            }

            // R3631000: past `z` a micro's letters go on as a spreadsheet's columns do.
            #[test]
            fn r3631000_a_micro_after_z_takes_two_letters() {
                assert_eq!(name_by_tier(Tier::Micro, "v0.5.13y").unwrap(), "v0.5.13z");
                assert_eq!(name_by_tier(Tier::Micro, "v0.5.13z").unwrap(), "v0.5.13aa");
                assert_eq!(name_by_tier(Tier::Micro, "v0.5.13aa").unwrap(), "v0.5.13ab");
                assert_eq!(name_by_tier(Tier::Micro, "v0.5.13ay").unwrap(), "v0.5.13az");
                assert_eq!(name_by_tier(Tier::Micro, "v0.5.13az").unwrap(), "v0.5.13ba");
                assert_eq!(name_by_tier(Tier::Micro, "v0.5.13zz").unwrap(), "v0.5.13aaa");
                assert_eq!(name_by_tier(Tier::Patch, "v0.5.13az").unwrap(), "v0.5.14");
                assert_eq!(name_by_tier(Tier::Major, "v0.5.13az").unwrap(), "v0.6.0");
                assert!(refused(Tier::Micro, "v0.5.zz").contains("no vA.B.C form"));
                let mut names = indexmap::IndexSet::new();
                let mut newest = "v0.5.13".to_string();
                for _ in 0..25 + 26 * 26 {
                    newest = name_by_tier(Tier::Micro, &newest).unwrap();
                    assert!(names.insert(newest.clone()), "{newest} came twice");
                }
                assert_eq!(newest, "v0.5.13zz");
                assert_eq!(name_by_tier(Tier::Micro, &newest).unwrap(), "v0.5.13aaa");
            }
        }
    }

    // R646: the pure rules are proved here on fixtures, the promotion below on a throwaway git repo.
    mod patches_ship_test {
        use indexmap::IndexSet;

        use super::{object, strings};
        use crate::patches::js::{Json, Object};
        use crate::patches::patches_io::*;

        #[track_caller]
        fn assert_clean(root: &std::path::Path) {
            assert_eq!(crate::patches::check_patches(root).unwrap(), Vec::<String>::new());
        }

        pub(super) fn card(id: &str, cost: i32) -> Object {
            object(vec![
                ("id", Json::from(id)),
                ("name", Json::from(format!("Card {id}"))),
                ("cost", Json::from(cost)),
            ])
        }

        pub(super) fn catalog_of(cards: Vec<Object>) -> Catalog {
            cards
                .into_iter()
                .map(|card| (card["id"].as_str().expect("an id").to_string(), card))
                .collect()
        }

        pub(super) fn test_note() -> PlayerNote {
            PlayerNote {
                title: "t".to_string(),
                changes: vec!["A card changed.".to_string()],
                ..PlayerNote::default()
            }
        }

        fn named(name: &str, title: &str, sources: &str, notes: &str, cards: &[&str]) -> NamedFragment {
            NamedFragment {
                name: name.to_string(),
                fragment: PendingFragment {
                    title: title.to_string(),
                    sources: sources.to_string(),
                    notes: notes.to_string(),
                    player: test_note(),
                    cards: strings(cards),
                    ..PendingFragment::default()
                },
            }
        }

        fn set(ids: &[&str]) -> IndexSet<String> {
            ids.iter().map(|id| (*id).to_string()).collect()
        }

        fn check(files: &[NamedFragment], catalog: &Catalog, newest: &Catalog) -> Vec<String> {
            check_fragments(&CheckFragmentsArgs {
                files,
                catalog,
                newest,
            })
        }

        mod r646_pending_fragments_and_the_check_that_proves_them {
            use super::*;
            use crate::patches::utc_date_of;

            #[test]
            fn r646_claims_every_catalog_change_exactly_once_and_only_changes() {
                let newest = catalog_of(vec![card("aaa", 1), card("bbb", 1)]);
                let files = vec![named("first.json", "t", "s", "n", &["aaa"])];
                assert_eq!(
                    check(&files, &catalog_of(vec![card("aaa", 2), card("bbb", 1)]), &newest),
                    Vec::<String>::new()
                );
                assert_eq!(
                    check(&[], &catalog_of(vec![card("aaa", 2), card("bbb", 1)]), &newest),
                    strings(&[
                        "\"aaa\" differs from the newest shipped snapshot but no pending fragment claims it"
                    ])
                );
                assert_eq!(
                    check(&[], &catalog_of(vec![card("aaa", 1)]), &newest),
                    strings(&[
                        "\"bbb\" differs from the newest shipped snapshot but no pending fragment claims it"
                    ])
                );
                let mut twice = files.clone();
                twice.push(named("second.json", "t", "s", "n", &["aaa"]));
                assert_eq!(
                    check(&twice, &catalog_of(vec![card("aaa", 2), card("bbb", 1)]), &newest),
                    strings(&[
                        "\"aaa\" is claimed by pending/first.json and pending/second.json, but one card ships in one patch"
                    ])
                );
                assert_eq!(
                    check(&files, &catalog_of(vec![card("aaa", 1), card("bbb", 1)]), &newest),
                    strings(&[
                        "\"aaa\" is claimed by pending/first.json but identical to the newest shipped snapshot"
                    ])
                );
            }

            #[test]
            fn r1366000_check_asks_no_version_of_a_fragment() {
                let newest = catalog_of(vec![card("aaa", 1)]);
                let catalog = catalog_of(vec![card("aaa", 2)]);
                let mut legacy = vec![named("v0.2.X.json", "t", "s", "n", &["aaa"])];
                legacy[0].fragment.version = Some("v0.2.X".to_string());
                assert_eq!(check(&legacy, &catalog, &newest), Vec::<String>::new());
                assert_eq!(
                    check(
                        &[named("speciesist-costs-3.json", "t", "s", "n", &["aaa"])],
                        &catalog,
                        &newest
                    ),
                    Vec::<String>::new()
                );
            }

            #[test]
            fn r646_holds_a_fragment_to_what_a_shipped_patch_carries_a_title_a_source_and_notes() {
                let newest = catalog_of(vec![card("aaa", 1)]);
                let empty = vec![named("t.json", "", " ", "", &["aaa"])];
                assert_eq!(
                    check(&empty, &catalog_of(vec![card("aaa", 2)]), &newest),
                    strings(&[
                        "pending/t.json has an empty title, but a shipped patch needs one",
                        "pending/t.json has an empty sources, but a shipped patch needs one",
                        "pending/t.json has an empty notes, but a shipped patch needs one",
                    ])
                );
            }

            #[test]
            fn r646_r1366000_refuses_a_fragment_that_claims_nothing() {
                let newest = catalog_of(vec![card("aaa", 1)]);
                let none = vec![named("t.json", "t", "s", "n", &[])];
                assert_eq!(
                    check(&none, &newest, &newest),
                    strings(&[
                        "pending/t.json claims nothing (no card, no --plays, no --restarts, no --rule, no --visual, no --system, no kept script keyed by it), but a patch ships a change"
                    ])
                );
                let mut plays = none.clone();
                plays[0].fragment.plays = strings(&["aaa"]);
                assert_eq!(check(&plays, &newest, &newest), Vec::<String>::new());
                let mut rule = none;
                rule[0].fragment.rule = true;
                assert_eq!(check(&rule, &newest, &newest), Vec::<String>::new());
            }

            /// R4844000: a fragment a `KEPT_SCRIPTS` row is keyed by claims the change of its script; a key
            /// naming another stem, a stem it only starts with, or a version does not count.
            #[test]
            fn r4844000_a_fragment_a_kept_script_is_keyed_by_claims_that_change() {
                assert!(keyed_by_kept_scripts(
                    "mine",
                    ["v0.6.1", "fragment:mine"].into_iter()
                ));
                assert!(!keyed_by_kept_scripts(
                    "mine",
                    ["mine", "fragment:other", "fragment:mine-too"].into_iter()
                ));
                let stem = jackioh_cards::KEPT_SCRIPTS
                    .iter()
                    .find_map(|(_, key, _)| key.strip_prefix(jackioh_cards::FRAGMENT_KEY))
                    .expect("a kept script keyed by a fragment (R4779000)");
                let newest = catalog_of(vec![card("aaa", 1)]);
                let kept = vec![named(&format!("{stem}.json"), "t", "s", "n", &[])];
                assert_eq!(check(&kept, &newest, &newest), Vec::<String>::new());
            }

            #[test]
            fn r1366000_check_refuses_a_plays_id_that_is_no_shipped_card() {
                let newest = catalog_of(vec![card("aaa", 1), card("bbb", 1)]);
                let mut files = vec![named("t.json", "t", "s", "n", &[])];
                files[0].fragment.plays = strings(&["aaa", "zzz"]);
                assert_eq!(
                    check(&files, &newest, &newest),
                    strings(&[
                        "pending/t.json claims \"zzz\" plays differently, but it is no shipped card (R1366000)"
                    ])
                );
            }

            /// R8341012: a restart alone is a claim, of a shipped card whose change no fragment claims.
            #[test]
            fn r8341012_check_holds_a_restart_to_a_shipped_card_no_fragment_claims_a_change_of() {
                let newest = catalog_of(vec![card("aaa", 1), card("bbb", 1), card("ccc", 1)]);
                let mut restart = named("restart.json", "t", "s", "n", &[]);
                restart.fragment.restarts = strings(&["aaa", "bbb"]);
                assert_eq!(
                    check(std::slice::from_ref(&restart), &newest, &newest),
                    Vec::<String>::new()
                );
                let mut unknown = restart.clone();
                unknown.fragment.restarts = strings(&["aaa", "zzz"]);
                let catalog = catalog_of(vec![
                    card("aaa", 1),
                    card("bbb", 1),
                    card("ccc", 1),
                    card("zzz", 1),
                ]);
                assert_eq!(
                    check(&[unknown], &catalog, &newest),
                    strings(&[
                        "pending/restart.json restarts \"zzz\"'s statistics, but it is no shipped card (R8341012)",
                        "\"zzz\" differs from the newest shipped snapshot but no pending fragment claims it",
                    ])
                );
                let mut plays = named("plays.json", "t", "s", "n", &[]);
                plays.fragment.plays = strings(&["aaa"]);
                let changed = named("changed.json", "t", "s", "n", &["bbb"]);
                let catalog = catalog_of(vec![card("aaa", 1), card("bbb", 2), card("ccc", 1)]);
                assert_eq!(
                    check(&[restart, plays, changed], &catalog, &newest),
                    strings(&[
                        "pending/restart.json restarts \"aaa\"'s statistics, but pending/plays.json claims its change, which restarts them already (R8341012)",
                        "pending/restart.json restarts \"bbb\"'s statistics, but pending/changed.json claims its change, which restarts them already (R8341012)",
                    ])
                );
            }

            #[test]
            fn r1366000_names_a_fragment_after_its_titles_slug() {
                assert_eq!(
                    fragment_name("Patch v0.3.X: Speciesist costs (3)"),
                    "speciesist-costs-3.json"
                );
                assert_eq!(
                    fragment_name("Patch: Speciesist's text, again"),
                    "speciesist-s-text-again.json"
                );
                assert_eq!(fragment_name("Patch v0.3.12"), "patch-v0-3-12.json");
                assert_eq!(fragment_name("A balance pass"), "a-balance-pass.json");
                assert_eq!(fragment_name("Patch: ???"), "patch.json");
                let long = fragment_name(&"word ".repeat(40));
                assert!(long.len() <= SLUG_MAX + ".json".len(), "{long}");
                assert!(long.ends_with("word.json"), "{long}");
            }

            #[test]
            fn r646_counts_an_entry_whose_bytes_moved_as_changed_key_order_included_so_every_catalog_has_a_legal_state()
             {
                let newest = catalog_of(vec![object(vec![
                    ("id", Json::from("aaa")),
                    ("name", Json::from("Card aaa")),
                    ("cost", Json::from(1)),
                ])]);
                let reordered = catalog_of(vec![object(vec![
                    ("cost", Json::from(1)),
                    ("id", Json::from("aaa")),
                    ("name", Json::from("Card aaa")),
                ])]);
                let files = vec![named("t.json", "t", "s", "n", &["aaa"])];
                assert_eq!(differing_ids(&newest, &reordered), strings(&["aaa"]));
                assert_eq!(
                    check(&[], &reordered, &newest),
                    strings(&[
                        "\"aaa\" differs from the newest shipped snapshot but no pending fragment claims it"
                    ])
                );
                assert_eq!(check(&files, &reordered, &newest), Vec::<String>::new());
                assert!(same_catalog(
                    &revert_pending(&reordered, &newest, &set(&["aaa"])),
                    &newest
                ));
            }

            #[test]
            fn r646_reverts_the_catalog_to_the_newest_snapshot_on_exactly_the_claimed_cards() {
                let newest = catalog_of(vec![card("aaa", 1), card("bbb", 1)]);
                let catalog = catalog_of(vec![card("aaa", 2), card("ccc", 1)]);
                let reverted = revert_pending(&catalog, &newest, &set(&["aaa", "bbb", "ccc"]));
                assert!(same_catalog(&reverted, &newest));
                assert!(!same_catalog(&catalog, &newest));
                assert!(!same_catalog(
                    &revert_pending(&catalog, &newest, &set(&[])),
                    &newest
                ));
                assert!(same_catalog(&newest, &newest));
            }

            #[test]
            fn r646_ships_a_taken_version_as_the_next_revision_letter_never_by_reopening_it() {
                assert_eq!(next_ship_name(&set(&[]), "v0.2.0").unwrap(), "v0.2.0");
                assert_eq!(next_ship_name(&set(&["v0.2.0"]), "v0.2.0").unwrap(), "v0.2.0b");
                assert_eq!(
                    next_ship_name(&set(&["v0.2.0", "v0.2.0b"]), "v0.2.0").unwrap(),
                    "v0.2.0c"
                );
                assert_eq!(next_ship_name(&set(&["v0.2.5"]), "v0.2.0").unwrap(), "v0.2.0");
            }

            #[test]
            fn r3631000_r646_a_taken_name_with_b_through_z_shipped_takes_aa() {
                let taken: IndexSet<String> = std::iter::once("v0.2.0".to_string())
                    .chain(('b'..='z').map(|letter| format!("v0.2.0{letter}")))
                    .collect();
                assert_eq!(next_ship_name(&taken, "v0.2.0").unwrap(), "v0.2.0aa");
            }

            #[test]
            fn r646_dates_a_patch_by_its_commits_utc_day_never_the_local_one() {
                assert_eq!(utc_date_of(0), "1970-01-01");
                assert_eq!(utc_date_of(1_790_856_000), "2026-10-01");
                // 00:30+02:00 is still 2026-09-30 in UTC.
                assert_eq!(utc_date_of(1_790_807_400), "2026-09-30");
            }

            #[test]
            fn r646_hashes_a_snapshots_bytes_the_way_git_does() {
                assert_eq!(
                    git_blob_hash("test\n"),
                    "9daeafb9864cf43055ae93beb0afd6c7d144bfa4"
                );
                assert_eq!(git_blob_hash(""), "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391");
            }
        }

        // R724001: `patches check` holds a fragment's player note to one players can read.
        mod r724001_player_notes {
            use super::*;

            fn with_note(note: PlayerNote) -> Vec<NamedFragment> {
                let mut files = vec![named("t.json", "t", "s", "n", &["aaa"])];
                files[0].fragment.player = note;
                files
            }

            fn line(text: &str) -> PlayerNote {
                PlayerNote {
                    balance: vec![text.to_string()],
                    ..test_note()
                }
            }

            #[test]
            fn r724001_a_fragment_needs_a_player_note_players_can_read() {
                let newest = catalog_of(vec![card("aaa", 1)]);
                let catalog = catalog_of(vec![card("aaa", 2)]);
                let problems = |note: PlayerNote| check(&with_note(note), &catalog, &newest);
                assert_eq!(problems(test_note()), Vec::<String>::new());
                assert_eq!(
                    problems(PlayerNote::default()),
                    strings(&[
                        "pending/t.json's player note has no title (R724001)",
                        "pending/t.json's player note has no line (R724001)",
                    ])
                );
                assert_eq!(
                    problems(line("Hit Job costs (3) (R656).")),
                    strings(&[
                        "pending/t.json's player note cites a ruling in \"Hit Job costs (3) (R656).\" (R724001)"
                    ])
                );
                assert_eq!(
                    problems(line("Fixed in #88.")),
                    strings(&[
                        "pending/t.json's player note cites an issue or card number in \"Fixed in #88.\" (R724001)"
                    ])
                );
                assert_eq!(
                    problems(line("As §5 says.")),
                    strings(&["pending/t.json's player note cites the spec in \"As §5 says.\" (R724001)"])
                );
                assert_eq!(
                    problems(line("   ")),
                    strings(&["pending/t.json's player note has an empty line (R724001)"])
                );
                let long = "a".repeat(PLAYER_LINE_MAX + 1);
                assert_eq!(
                    problems(line(&long)),
                    vec![format!(
                        "pending/t.json's player note has a line over {PLAYER_LINE_MAX} characters: \"{long}\" (R724001)"
                    )]
                );
                assert_eq!(problems(line(&"é".repeat(PLAYER_LINE_MAX))), Vec::<String>::new());
                let titled = PlayerNote {
                    title: "Follow-up to #724".to_string(),
                    ..test_note()
                };
                assert_eq!(
                    problems(titled),
                    strings(&[
                        "pending/t.json's player note cites an issue or card number in \"Follow-up to #724\" (R724001)"
                    ])
                );
            }

            #[test]
            fn r724001_reads_a_ruling_only_as_r_and_digits_alone() {
                let flagged = |text: &str| {
                    player_note_problems(&line(text))
                        .iter()
                        .any(|problem| problem.starts_with("cites a ruling"))
                };
                assert!(flagged("R656 aims harmful picks at enemies."));
                assert!(flagged("Bounce means a permanent (R1320)."));
                assert!(!flagged("R2D2 joins the pool."));
                assert!(!flagged("Radiant Joro is a 2/2."));
                assert!(!flagged("Jlockeed Shredder-10 gains the tag."));
                assert!(!flagged("FR656 is no ruling."));
            }
        }

        mod r646_promotion_in_ship_order {
            use std::fs;
            use std::path::Path;
            use std::process::Command;

            use indexmap::IndexMap;
            use serde::Serialize;

            use super::*;
            use crate::classify::Tier;
            use crate::patches::js;
            use crate::patches::{
                FragmentArgs, ShipResult, backfill_simple, check_patches, read_commit, ship_patches,
                simple_list_problem, write_fragment,
            };
            use crate::scratch::ScratchDir;

            const IDENT: &[(&str, &str)] = &[
                ("GIT_AUTHOR_NAME", "night bot"),
                ("GIT_AUTHOR_EMAIL", "bot@example.invalid"),
                ("GIT_COMMITTER_NAME", "night bot"),
                ("GIT_COMMITTER_EMAIL", "bot@example.invalid"),
                ("GIT_CONFIG_COUNT", "1"),
                ("GIT_CONFIG_KEY_0", "commit.gpgsign"),
                ("GIT_CONFIG_VALUE_0", "false"),
            ];

            fn git(root: &Path, args: &[&str], date: Option<&str>) -> String {
                let mut command = Command::new("git");
                command.args(args).current_dir(root).envs(IDENT.iter().copied());
                if let Some(date) = date {
                    command
                        .env("GIT_AUTHOR_DATE", date)
                        .env("GIT_COMMITTER_DATE", date);
                }
                let output = command.output().expect("git runs");
                assert!(
                    output.status.success(),
                    "git {args:?} failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                );
                String::from_utf8(output.stdout).expect("git prints text")
            }

            fn write_files(root: &Path, files: &[(&str, String)]) {
                for (rel, text) in files {
                    let path = root.join(rel);
                    fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
                    fs::write(&path, text).expect("a fixture file");
                }
            }

            fn json<T: Serialize + ?Sized>(value: &T) -> String {
                format!("{}\n", js::stringify_pretty(value))
            }

            fn cost_of(snapshot: &Catalog, id: &str) -> Option<f64> {
                snapshot
                    .get(id)
                    .and_then(|def| def.get("cost"))
                    .and_then(Json::as_f64)
            }

            fn read(path: &Path) -> String {
                fs::read_to_string(path).expect("a file")
            }

            fn base_delta(base: &Catalog) -> String {
                json(&delta_between(None, base))
            }

            fn base_order(base: &Catalog) -> String {
                json(&base.keys().collect::<Vec<_>>())
            }

            fn text_at(dir: &Path, version: &str) -> String {
                snapshot_text(&read_snapshot(version, dir).expect("a shipped snapshot"))
            }

            fn fragment_args(
                title: &str,
                sources: &str,
                notes: &str,
                cards: Option<&[&str]>,
            ) -> FragmentArgs {
                FragmentArgs {
                    title: title.to_string(),
                    sources: Some(sources.to_string()),
                    notes: Some(notes.to_string()),
                    cards: cards.map(strings),
                    player: Some(super::test_note()),
                    ..FragmentArgs::default()
                }
            }

            fn base_patch(notes: &str, changes: Vec<PatchChange>) -> PatchEntry {
                PatchEntry {
                    version: "v0.1.1".to_string(),
                    date: "2026-09-27".to_string(),
                    title: "base".to_string(),
                    source: "test".to_string(),
                    notes: notes.to_string(),
                    player: Some(super::test_note()),
                    commits: None,
                    reconstructed: None,
                    tier: None,
                    plays: None,
                    restarts: None,
                    system: false,
                    includes: None,
                    fragment: None,
                    changes,
                }
            }

            fn unshipped(version: &str) -> Vec<ShippedEntry> {
                vec![ShippedEntry {
                    version: version.to_string(),
                    commit: "0".repeat(40),
                    blob: "0".repeat(40),
                    win_rates_blob: None,
                    card_metrics_blob: None,
                    records_blob: None,
                }]
            }

            fn win_rates_text(patch: &str, rows: &[(&str, i32, i32)]) -> String {
                json(&jackioh_engine::WinRateTable {
                    patch: patch.to_string(),
                    cards: rows
                        .iter()
                        .map(|(id, wins, games)| jackioh_engine::WinRateRow {
                            id: (*id).to_string(),
                            wins: *wins,
                            games: *games,
                        })
                        .collect(),
                    ..jackioh_engine::WinRateTable::default()
                })
            }

            fn index_of(pairs: Vec<(&str, Vec<&str>)>) -> IndexMap<String, Vec<String>> {
                pairs
                    .into_iter()
                    .map(|(id, versions)| (id.to_string(), strings(&versions)))
                    .collect()
            }

            fn version_sites(version: &str) -> Vec<(&'static str, String)> {
                vec![(
                    "crates/server/.env.example",
                    format!("CATALOG_VERSION={version}\n"),
                )]
            }

            fn shipped_of(names: &[&str]) -> ShipResult {
                ShipResult {
                    shipped: strings(names),
                }
            }

            fn in_set(mut card: Object, set: &str) -> Object {
                card.insert("set".to_string(), Json::from(set));
                card
            }

            // The reserved Boss set, which `SHIPPED_SETS` does not list, stands in for a held set.
            #[test]
            fn r1420_ships_the_catalog_without_the_cards_of_a_set_that_has_not_shipped() {
                let temp = ScratchDir::new("jackioh-ship-unshipped-");
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let base = catalog_of(vec![
                    in_set(card("aaa", 1), "Core"),
                    in_set(card("bbb", 1), "Core"),
                ]);
                git(root, &["init", "-q", "-b", "main"], None);
                let mut files = vec![
                    ("crates/cards/catalog.json", json(&base)),
                    (
                        "crates/cards/patches/patches.json",
                        json(&[base_patch(
                            "base notes",
                            vec![
                                PatchChange::added("aaa", "Card aaa"),
                                PatchChange::added("bbb", "Card bbb"),
                            ],
                        )]),
                    ),
                    ("crates/cards/patches/deltas/v0.1.1.json", base_delta(&base)),
                    ("crates/cards/patches/order.json", base_order(&base)),
                    (
                        "crates/cards/patches/index.json",
                        json(&index_of(vec![("aaa", vec!["v0.1.1"]), ("bbb", vec!["v0.1.1"])])),
                    ),
                    ("crates/cards/patches/shipped.json", json(&unshipped("v0.1.1"))),
                ];
                files.extend(version_sites("v0.1.1"));
                write_files(root, &files);
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "base"],
                    Some("2026-10-08T12:00:00+00:00"),
                );

                // A batch adds a card of an unshipped set: nothing to claim.
                let mut with_card = base.clone();
                with_card.insert("boss".to_string(), in_set(card("boss", 2), "Boss"));
                write_files(root, &[("crates/cards/catalog.json", json(&with_card))]);
                assert_clean(root);
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "a card of a set being built"],
                    Some("2026-10-08T13:00:00+00:00"),
                );

                let mut changed = with_card.clone();
                changed.insert("aaa".to_string(), in_set(card("aaa", 3), "Core"));
                write_files(root, &[("crates/cards/catalog.json", json(&changed))]);
                let written =
                    write_fragment(root, &fragment_args("Patch v0.2.0", "issue #496", "aaa", None)).unwrap();
                assert_eq!(written.fragment.cards, strings(&["aaa"]));
                assert_clean(root);
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "fragment"],
                    Some("2026-10-08T14:00:00+00:00"),
                );

                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b"]));
                let snapshot: Catalog = serde_json::from_str(&text_at(&dir, "v0.1.1b")).unwrap();
                assert_eq!(snapshot.keys().collect::<Vec<_>>(), vec!["aaa", "bbb"]);
                assert_eq!(cost_of(&snapshot, "aaa"), Some(3.0));
                let catalog: Catalog =
                    serde_json::from_str(&read(&root.join("crates/cards/catalog.json"))).unwrap();
                assert!(
                    catalog.contains_key("boss"),
                    "catalog.json keeps the card being built"
                );
            }

            #[test]
            fn r1437000_a_patch_reads_the_catalog_without_its_flavors() {
                let base = cards(2);
                let temp = shipped_repo("jackioh-ship-flavor-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let mut flavored = base.clone();
                for entry in flavored.values_mut() {
                    entry.insert("flavor".to_string(), Json::from("Fire"));
                }
                write_files(root, &[("crates/cards/catalog.json", json(&flavored))]);
                assert_clean(root);
                commit_at(root, "flavors", "2026-10-01T12:00:00+00:00");
                let mut changed = flavored.clone();
                changed
                    .get_mut("c00")
                    .expect("c00")
                    .insert("cost".to_string(), Json::from(2));
                write_files(root, &[("crates/cards/catalog.json", json(&changed))]);
                let written = write_fragment(root, &fragment_args("t", "s", "n", None)).unwrap();
                assert_eq!(written.fragment.cards, ids(0, 1));
                assert_clean(root);
                commit_at(root, "fragment", "2026-10-02T12:00:00+00:00");
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b"]));
                let changes: Vec<String> = shipped_patch(&dir, "v0.1.1b")
                    .changes
                    .into_iter()
                    .map(|change| change.id)
                    .collect();
                assert_eq!(changes, ids(0, 1));
                assert_eq!(
                    read_snapshot("v0.1.1b", &dir).unwrap(),
                    costing(&base, &ids(0, 1), 2)
                );
                assert!(!text_at(&dir, "v0.1.1b").contains("flavor"));
                let catalog: Catalog =
                    serde_json::from_str(&read(&root.join("crates/cards/catalog.json"))).unwrap();
                assert_eq!(catalog["c01"].get("flavor"), Some(&Json::from("Fire")));
            }

            #[test]
            fn r1420_the_shipped_text_is_the_file_itself_when_every_entry_ships() {
                let shipped = json(&catalog_of(vec![
                    in_set(card("aaa", 1), "Core"),
                    in_set(card("med", 1), "Meditative"),
                    card("bbb", 2),
                ]));
                assert_eq!(crate::patches::shipped_text(&shipped).unwrap(), shipped);
                let mixed = json(&catalog_of(vec![
                    in_set(card("aaa", 1), "Core"),
                    in_set(card("boss", 1), "Boss"),
                    card("bbb", 2),
                ]));
                let view = crate::patches::shipped_text(&mixed).unwrap();
                assert_eq!(
                    view,
                    json(&catalog_of(vec![in_set(card("aaa", 1), "Core"), card("bbb", 2)]))
                );
            }

            // R1178000: until its release (#1187) lists the set in `SHIPPED_SETS`.
            #[test]
            fn r1178000_a_patch_reads_the_catalog_without_the_meditative_plus_set_until_it_ships() {
                use jackioh_engine::wire::{SetName, set_ships};
                let held = json(&catalog_of(vec![
                    in_set(card("aaa", 1), "Core"),
                    in_set(card("meditativeplus-011", 1), "Meditative+"),
                    card("bbb", 2),
                ]));
                let view = crate::patches::shipped_text(&held).unwrap();
                if set_ships(SetName::MeditativePlus) {
                    assert_eq!(view, held);
                } else {
                    assert_eq!(
                        view,
                        json(&catalog_of(vec![in_set(card("aaa", 1), "Core"), card("bbb", 2)]))
                    );
                }
            }

            // R1857000: until its release (#1884) lists the set in `SHIPPED_SETS`.
            #[test]
            fn r1857000_a_patch_reads_the_catalog_without_the_stinkyscape_set_until_it_ships() {
                use jackioh_engine::wire::{SetName, set_ships};
                let held = json(&catalog_of(vec![
                    in_set(card("aaa", 1), "Core"),
                    in_set(card("stinkyscape-001", 1), "Stinkyscape"),
                    in_set(card("stinkyscape-t-dormant-starship", 3), "Stinkyscape"),
                    card("bbb", 2),
                ]));
                let view = crate::patches::shipped_text(&held).unwrap();
                if set_ships(SetName::Stinkyscape) {
                    assert_eq!(view, held);
                } else {
                    assert_eq!(
                        view,
                        json(&catalog_of(vec![in_set(card("aaa", 1), "Core"), card("bbb", 2)]))
                    );
                }
            }

            // The issue's acceptance scenario: A's and B's fragments merge with no conflict, ship in order.
            #[test]
            fn r646_r1366000_ships_pending_fragments_oldest_merge_first_snapshotting_each_merges_catalog() {
                let temp = ScratchDir::new("jackioh-ship-");
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let base = catalog_of(vec![card("aaa", 1), card("bbb", 1), card("ccc", 1)]);
                git(root, &["init", "-q", "-b", "main"], None);
                let mut files = vec![
                    ("crates/cards/catalog.json", json(&base)),
                    (
                        "crates/cards/patches/patches.json",
                        json(&[base_patch(
                            "base notes",
                            vec![
                                PatchChange::added("aaa", "Card aaa"),
                                PatchChange::added("bbb", "Card bbb"),
                                PatchChange::added("ccc", "Card ccc"),
                            ],
                        )]),
                    ),
                    ("crates/cards/patches/deltas/v0.1.1.json", base_delta(&base)),
                    ("crates/cards/patches/order.json", base_order(&base)),
                    (
                        "crates/cards/patches/index.json",
                        json(&index_of(vec![
                            ("aaa", vec!["v0.1.1"]),
                            ("bbb", vec!["v0.1.1"]),
                            ("ccc", vec!["v0.1.1"]),
                        ])),
                    ),
                    ("crates/cards/patches/shipped.json", json(&unshipped("v0.1.1"))),
                    (
                        "apps/web/.env.production",
                        "VITE_SERVER_HTTP_URL=x\nVITE_CATALOG_VERSION=v0.1.1\n".to_string(),
                    ),
                ];
                files.extend(version_sites("v0.1.1"));
                write_files(root, &files);
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "base"],
                    Some("2026-09-27T12:00:00+00:00"),
                );
                let c0 = git(root, &["rev-parse", "HEAD"], None).trim().to_string();
                write_files(
                    root,
                    &[(
                        "crates/cards/patches/shipped.json",
                        json(&[ShippedEntry {
                            version: "v0.1.1".to_string(),
                            commit: c0,
                            blob: git_blob_hash(&text_at(&dir, "v0.1.1")),
                            win_rates_blob: None,
                            card_metrics_blob: None,
                            records_blob: None,
                        }]),
                    )],
                );

                let mut after_a = base.clone();
                after_a.insert("aaa".to_string(), card("aaa", 2));
                write_files(root, &[("crates/cards/catalog.json", json(&after_a))]);
                let written =
                    write_fragment(root, &fragment_args("Patch v0.2.5", "issue #48", "X", None)).unwrap();
                assert_eq!(written.fragment.cards, strings(&["aaa"]));
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "fragment A"],
                    Some("2026-10-01T12:00:00+00:00"),
                );
                let c1 = git(root, &["rev-parse", "HEAD"], None).trim().to_string();

                let mut after_b = after_a.clone();
                after_b.insert("bbb".to_string(), card("bbb", 3));
                write_files(root, &[("crates/cards/catalog.json", json(&after_b))]);
                write_fragment(
                    root,
                    &fragment_args("Patch v0.2.0", "issue #40", "Y", Some(&["bbb"][..])),
                )
                .unwrap();
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "fragment B"],
                    Some("2026-10-02T12:00:00+00:00"),
                );
                let c2 = git(root, &["rev-parse", "HEAD"], None).trim().to_string();

                assert_clean(root);
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b", "v0.1.1c"]));

                let patches = read_patches(&dir.join("patches.json")).unwrap();
                let versions: Vec<&str> = patches.iter().map(|patch| patch.version.as_str()).collect();
                assert_eq!(versions, ["v0.1.1", "v0.1.1b", "v0.1.1c"]);
                let v25 = patches
                    .iter()
                    .find(|patch| patch.version == "v0.1.1b")
                    .expect("v0.1.1b");
                let v20 = patches
                    .iter()
                    .find(|patch| patch.version == "v0.1.1c")
                    .expect("v0.1.1c");
                assert_eq!(
                    (
                        v25.date.as_str(),
                        v25.title.as_str(),
                        v25.source.as_str(),
                        v25.notes.as_str()
                    ),
                    ("2026-10-01", "Patch v0.2.5", "issue #48", "X")
                );
                assert_eq!(
                    (v25.commits.clone(), v25.reconstructed),
                    (Some(vec![c1.clone()]), Some(false))
                );
                assert_eq!(v20.date, "2026-10-02");
                assert_eq!(
                    (v25.tier, v25.plays.clone(), v20.tier, v20.plays.clone()),
                    (
                        Some(Tier::Micro),
                        Some(strings(&["aaa"])),
                        Some(Tier::Micro),
                        Some(strings(&["bbb"]))
                    )
                );
                // Each snapshot is the patch before it with its own claims.
                assert_eq!(
                    cost_of(&read_snapshot("v0.1.1b", &dir).unwrap(), "aaa"),
                    Some(2.0)
                );
                assert_eq!(
                    cost_of(&read_snapshot("v0.1.1b", &dir).unwrap(), "bbb"),
                    Some(1.0)
                );
                assert_eq!(
                    cost_of(&read_snapshot("v0.1.1c", &dir).unwrap(), "aaa"),
                    Some(2.0)
                );
                assert_eq!(
                    cost_of(&read_snapshot("v0.1.1c", &dir).unwrap(), "bbb"),
                    Some(3.0)
                );
                assert_eq!(
                    v20.changes,
                    vec![PatchChange::changed("bbb", "Card bbb", strings(&["cost"]))]
                );
                let index: IndexMap<String, Vec<String>> =
                    serde_json::from_str(&read(&dir.join("index.json"))).unwrap();
                assert_eq!(
                    index,
                    index_of(vec![
                        ("aaa", vec!["v0.1.1", "v0.1.1b"]),
                        ("bbb", vec!["v0.1.1", "v0.1.1c"]),
                        ("ccc", vec!["v0.1.1"]),
                    ])
                );
                assert_eq!(
                    read_fragments(&dir.join("pending")).unwrap(),
                    Vec::<NamedFragment>::new()
                );
                let shipped = read_shipped(&dir.join("shipped.json")).unwrap();
                let shipped_versions: Vec<&str> =
                    shipped.iter().map(|entry| entry.version.as_str()).collect();
                assert_eq!(shipped_versions, ["v0.1.1", "v0.1.1b", "v0.1.1c"]);
                assert_eq!(
                    shipped[1],
                    ShippedEntry {
                        version: "v0.1.1b".to_string(),
                        commit: c1.clone(),
                        blob: git_blob_hash(&text_at(&dir, "v0.1.1b")),
                        win_rates_blob: None,
                        card_metrics_blob: None,
                        records_blob: None,
                    }
                );
                assert_eq!(shipped[2].commit, c2);
                assert!(read(&root.join("crates/server/.env.example")).contains("CATALOG_VERSION=v0.1.1c"));
                assert!(
                    read(&root.join("apps/web/.env.production")).contains("VITE_CATALOG_VERSION=v0.1.1c")
                );
                let working: Catalog =
                    serde_json::from_str(&read(&root.join("crates/cards/catalog.json"))).unwrap();
                assert_eq!(working, after_b);
                assert_clean(root);

                let patches_bytes = read(&dir.join("patches.json"));
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&[]));
                assert_eq!(read(&dir.join("patches.json")), patches_bytes);

                // The promotion is committed, so the next fragment under a shipped name is added again.
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "ship v0.1.1b and v0.1.1c"],
                    Some("2026-10-02T12:00:00+00:00"),
                );

                let mut after_c = after_b.clone();
                after_c.insert("ccc".to_string(), card("ccc", 5));
                write_files(root, &[("crates/cards/catalog.json", json(&after_c))]);
                write_fragment(root, &fragment_args("follow-up", "issue", "Z", None)).unwrap();
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "a follow-up fragment"],
                    Some("2026-10-03T12:00:00+00:00"),
                );
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1d"]));
                let patches = read_patches(&dir.join("patches.json")).unwrap();
                let versions: Vec<&str> = patches.iter().map(|patch| patch.version.as_str()).collect();
                assert_eq!(versions, ["v0.1.1", "v0.1.1b", "v0.1.1c", "v0.1.1d"]);
                let v20b = patches
                    .iter()
                    .find(|patch| patch.version == "v0.1.1d")
                    .expect("v0.1.1d");
                assert_eq!(v20b.date, "2026-10-03");
                assert_eq!(
                    cost_of(&read_snapshot("v0.1.1d", &dir).unwrap(), "ccc"),
                    Some(5.0)
                );
                assert_eq!(
                    v20b.changes,
                    vec![PatchChange::changed("ccc", "Card ccc", strings(&["cost"]))]
                );
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "ship v0.1.1d"],
                    Some("2026-10-03T12:00:00+00:00"),
                );

                let mut after_d = after_c.clone();
                after_d.insert("ccc".to_string(), card("ccc", 6));
                write_files(root, &[("crates/cards/catalog.json", json(&after_d))]);
                write_fragment(root, &fragment_args("another follow-up", "issue", "Z2", None)).unwrap();
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "another follow-up fragment"],
                    Some("2026-10-04T12:00:00+00:00"),
                );
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1e"]));
                let versions: Vec<String> = read_patches(&dir.join("patches.json"))
                    .unwrap()
                    .into_iter()
                    .map(|patch| patch.version)
                    .collect();
                assert_eq!(
                    versions,
                    strings(&["v0.1.1", "v0.1.1b", "v0.1.1c", "v0.1.1d", "v0.1.1e"])
                );
            }

            #[test]
            fn r1366000_names_a_micro_after_the_then_newest_patch_when_it_ships() {
                let temp = ScratchDir::new("jackioh-ship-micro-");
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let base = catalog_of(vec![card("aaa", 1), card("bbb", 1)]);
                git(root, &["init", "-q", "-b", "main"], None);
                let mut files = vec![
                    ("crates/cards/catalog.json", json(&base)),
                    (
                        "crates/cards/patches/patches.json",
                        json(&[base_patch(
                            "base notes",
                            vec![
                                PatchChange::added("aaa", "Card aaa"),
                                PatchChange::added("bbb", "Card bbb"),
                            ],
                        )]),
                    ),
                    ("crates/cards/patches/deltas/v0.1.1.json", base_delta(&base)),
                    ("crates/cards/patches/order.json", base_order(&base)),
                    (
                        "crates/cards/patches/index.json",
                        json(&index_of(vec![("aaa", vec!["v0.1.1"]), ("bbb", vec!["v0.1.1"])])),
                    ),
                    ("crates/cards/patches/shipped.json", json(&unshipped("v0.1.1"))),
                ];
                files.extend(version_sites("v0.1.1"));
                write_files(root, &files);
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "base"],
                    Some("2026-09-27T12:00:00+00:00"),
                );

                let mut micro = base.clone();
                micro.insert("aaa".to_string(), card("aaa", 2));
                write_files(root, &[("crates/cards/catalog.json", json(&micro))]);
                assert_eq!(
                    write_fragment(root, &fragment_args("micro", "issue", "m", None))
                        .unwrap()
                        .fragment
                        .cards,
                    strings(&["aaa"])
                );
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "a micro fragment"],
                    Some("2026-10-05T12:00:00+00:00"),
                );
                assert_clean(root);
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b"]));
                let patches = read_patches(&dir.join("patches.json")).unwrap();
                let first = patches
                    .iter()
                    .find(|patch| patch.version == "v0.1.1b")
                    .expect("v0.1.1b");
                assert_eq!(
                    first.changes,
                    vec![PatchChange::changed("aaa", "Card aaa", strings(&["cost"]))]
                );
                assert_eq!(
                    (first.tier, first.plays.clone()),
                    (Some(Tier::Micro), Some(strings(&["aaa"])))
                );
                assert_eq!(
                    cost_of(&read_snapshot("v0.1.1b", &dir).unwrap(), "aaa"),
                    Some(2.0)
                );
                assert_eq!(
                    cost_of(&read_snapshot("v0.1.1b", &dir).unwrap(), "bbb"),
                    Some(1.0)
                );
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "ship v0.1.1b"],
                    Some("2026-10-05T12:00:00+00:00"),
                );

                let mut again = micro.clone();
                again.insert("bbb".to_string(), card("bbb", 4));
                write_files(root, &[("crates/cards/catalog.json", json(&again))]);
                write_fragment(root, &fragment_args("micro again", "issue", "m2", None)).unwrap();
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "another micro fragment"],
                    Some("2026-10-06T12:00:00+00:00"),
                );
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1c"]));
                let versions: Vec<String> = read_patches(&dir.join("patches.json"))
                    .unwrap()
                    .into_iter()
                    .map(|patch| patch.version)
                    .collect();
                assert_eq!(versions, strings(&["v0.1.1", "v0.1.1b", "v0.1.1c"]));
            }

            // R3631000: the line has one letter left for two micros (R3471000): `z`, then `aa`.
            #[test]
            fn r3631000_ships_two_micros_past_z_as_z_then_aa() {
                let temp = ScratchDir::new("jackioh-ship-micro-rollover-");
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let base = catalog_of(vec![card("aaa", 1), card("bbb", 1)]);
                git(root, &["init", "-q", "-b", "main"], None);
                let mut newest = base_patch(
                    "base notes",
                    vec![
                        PatchChange::added("aaa", "Card aaa"),
                        PatchChange::added("bbb", "Card bbb"),
                    ],
                );
                newest.version = "v0.1.1y".to_string();
                let mut files = vec![
                    ("crates/cards/catalog.json", json(&base)),
                    ("crates/cards/patches/patches.json", json(&[newest])),
                    ("crates/cards/patches/deltas/v0.1.1y.json", base_delta(&base)),
                    ("crates/cards/patches/order.json", base_order(&base)),
                    (
                        "crates/cards/patches/index.json",
                        json(&index_of(vec![
                            ("aaa", vec!["v0.1.1y"]),
                            ("bbb", vec!["v0.1.1y"]),
                        ])),
                    ),
                    ("crates/cards/patches/shipped.json", json(&unshipped("v0.1.1y"))),
                ];
                files.extend(version_sites("v0.1.1y"));
                write_files(root, &files);
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "base"],
                    Some("2026-09-27T12:00:00+00:00"),
                );
                let visual = |title: &str| FragmentArgs {
                    cards: Some(Vec::new()),
                    visual: Some(true),
                    ..fragment_args(title, "s", "n", None)
                };
                write_fragment(root, &visual("Patch: looks one")).unwrap();
                commit_at(root, "looks one", "2026-10-01T12:00:00+00:00");
                write_fragment(root, &visual("Patch: looks two")).unwrap();
                commit_at(root, "looks two", "2026-10-02T12:00:00+00:00");
                assert_clean(root);
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1z", "v0.1.1aa"]));
                let patches = read_patches(&dir.join("patches.json")).unwrap();
                let versions: Vec<&str> = patches.iter().map(|patch| patch.version.as_str()).collect();
                assert_eq!(versions, ["v0.1.1y", "v0.1.1z", "v0.1.1aa"]);
                for version in ["v0.1.1z", "v0.1.1aa"] {
                    let patch = patches
                        .iter()
                        .find(|patch| patch.version == version)
                        .expect(version);
                    assert_eq!(
                        (patch.tier, patch.plays.clone()),
                        (Some(Tier::Micro), Some(Vec::new()))
                    );
                }
                assert_eq!(read_snapshot("v0.1.1aa", &dir).unwrap(), base);
                assert!(read(&root.join("crates/server/.env.example")).contains("CATALOG_VERSION=v0.1.1aa"));
            }

            #[test]
            fn r1366000_fails_check_when_the_newest_version_has_no_form_to_follow() {
                let temp = ScratchDir::new("jackioh-check-unnamed-");
                let root = temp.path();
                let base = catalog_of(vec![card("aaa", 1)]);
                let mut patch = base_patch("n", Vec::new());
                patch.version = "core-1".to_string();
                write_files(
                    root,
                    &[
                        (
                            "crates/cards/catalog.json",
                            json(&catalog_of(vec![card("aaa", 2)])),
                        ),
                        ("crates/cards/patches/patches.json", json(&[patch])),
                        ("crates/cards/patches/deltas/core-1.json", base_delta(&base)),
                        ("crates/cards/patches/order.json", base_order(&base)),
                        ("crates/cards/patches/index.json", json(&index_of(Vec::new()))),
                        (
                            "crates/cards/patches/shipped.json",
                            json(&Vec::<ShippedEntry>::new()),
                        ),
                    ],
                );
                write_fragment(root, &fragment_args("t", "s", "n", None)).unwrap();
                assert!(check_patches(root).unwrap().join("\n").contains("cannot ship"));
            }

            fn shipped_repo(prefix: &str, base: &Catalog) -> ScratchDir {
                let temp = ScratchDir::new(prefix);
                let root = temp.path();
                git(root, &["init", "-q", "-b", "main"], None);
                let mut files = vec![
                    ("crates/cards/catalog.json", json(base)),
                    (
                        "crates/cards/patches/patches.json",
                        json(&[base_patch("n", Vec::new())]),
                    ),
                    ("crates/cards/patches/deltas/v0.1.1.json", base_delta(base)),
                    ("crates/cards/patches/order.json", base_order(base)),
                    ("crates/cards/patches/index.json", json(&index_of(Vec::new()))),
                    ("crates/cards/patches/shipped.json", json(&unshipped("v0.1.1"))),
                ];
                files.extend(version_sites("v0.1.1"));
                write_files(root, &files);
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "base"],
                    Some("2026-09-27T12:00:00+00:00"),
                );
                temp
            }

            #[test]
            fn r646_ships_a_fragment_a_merge_commit_brought_in_snapshotting_the_catalog_that_merge_left() {
                let base = catalog_of(vec![card("aaa", 1), card("bbb", 1)]);
                let temp = shipped_repo("jackioh-ship-merge-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                git(root, &["checkout", "-q", "-b", "patch"], None);
                let mut changed = base.clone();
                changed.insert("aaa".to_string(), card("aaa", 2));
                write_files(root, &[("crates/cards/catalog.json", json(&changed))]);
                write_fragment(root, &fragment_args("t", "s", "n", None)).unwrap();
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "fragment v0.2.5"],
                    Some("2026-10-01T12:00:00+00:00"),
                );
                git(root, &["checkout", "-q", "main"], None);
                write_files(root, &[("README.md", "unrelated\n".to_string())]);
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "meanwhile on main"],
                    Some("2026-10-01T13:00:00+00:00"),
                );
                git(
                    root,
                    &["merge", "-q", "--no-ff", "patch", "-m", "Merge pull request"],
                    Some("2026-10-02T12:00:00+00:00"),
                );
                let merge = git(root, &["rev-parse", "HEAD"], None).trim().to_string();
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b"]));
                let patches = read_patches(&dir.join("patches.json")).unwrap();
                let v25 = patches
                    .iter()
                    .find(|patch| patch.version == "v0.1.1b")
                    .expect("v0.1.1b");
                assert_eq!(
                    (v25.date.as_str(), v25.commits.clone()),
                    ("2026-10-02", Some(vec![merge]))
                );
                assert_eq!(
                    cost_of(&read_snapshot("v0.1.1b", &dir).unwrap(), "aaa"),
                    Some(2.0)
                );
            }

            fn cards(count: usize) -> Catalog {
                catalog_of((0..count).map(|n| card(&format!("c{n:02}"), 1)).collect())
            }

            fn ids(from: usize, to: usize) -> Vec<String> {
                (from..to).map(|n| format!("c{n:02}")).collect()
            }

            fn costing(catalog: &Catalog, ids: &[String], cost: i32) -> Catalog {
                base_with(catalog, ids.iter().map(|id| card(id, cost)).collect())
            }

            fn shipped_patch(dir: &Path, version: &str) -> PatchEntry {
                read_patches(&dir.join("patches.json"))
                    .unwrap()
                    .into_iter()
                    .find(|patch| patch.version == version)
                    .unwrap_or_else(|| panic!("{version} shipped"))
            }

            // R3944000: three cards are a micro, as is the bar that made a patch before #3944.
            #[test]
            fn r1366000_r3944000_ships_each_pending_fragment_as_a_micro_in_merge_order_whatever_its_size() {
                let bar = crate::classify::PATCH_MIN_CARDS;
                let base = cards(3 + bar);
                let temp = shipped_repo("jackioh-ship-tiers-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let three = costing(&base, &ids(0, 3), 2);
                write_files(root, &[("crates/cards/catalog.json", json(&three))]);
                let written =
                    write_fragment(root, &fragment_args("Patch v0.3.X: three cards", "s", "n", None))
                        .unwrap();
                assert_eq!(
                    (written.name.as_str(), written.fragment.cards.clone()),
                    ("three-cards.json", ids(0, 3))
                );
                commit_at(root, "three cards", "2026-10-01T12:00:00+00:00");
                let many = costing(&three, &ids(3, 3 + bar), 2);
                write_files(root, &[("crates/cards/catalog.json", json(&many))]);
                let args = FragmentArgs {
                    cards: Some(ids(3, 3 + bar)),
                    ..fragment_args("Patch v0.3.Y: many cards", "s", "n", None)
                };
                write_fragment(root, &args).unwrap();
                commit_at(root, "many cards", "2026-10-02T12:00:00+00:00");
                assert_clean(root);

                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b", "v0.1.1c"]));
                let micro = shipped_patch(&dir, "v0.1.1b");
                assert_eq!(
                    (micro.tier, micro.plays, micro.includes),
                    (Some(Tier::Micro), Some(ids(0, 3)), None)
                );
                let broad = shipped_patch(&dir, "v0.1.1c");
                assert_eq!(
                    (broad.tier, broad.plays, broad.includes),
                    (Some(Tier::Micro), Some(ids(3, 3 + bar)), None)
                );
                assert_eq!(read_snapshot("v0.1.1c", &dir).unwrap(), many);
                assert!(read(&root.join("crates/server/.env.example")).contains("CATALOG_VERSION=v0.1.1c"));
                commit_at(root, "ship", "2026-10-02T13:00:00+00:00");

                let again = costing(&many, &ids(0, 1), 5);
                write_files(root, &[("crates/cards/catalog.json", json(&again))]);
                write_fragment(root, &fragment_args("one more", "s", "n", None)).unwrap();
                commit_at(root, "one more", "2026-10-03T12:00:00+00:00");
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1d"]));
            }

            // R4779000: one ship of two fragments records each one's stem on its version, so a kept script
            // keyed by either covers the right versions, and one keyed by a pending fragment covers all.
            #[test]
            fn r4779000_one_ship_of_two_fragments_records_each_and_keys_the_second_at_the_first_version() {
                let base = cards(2);
                let temp = shipped_repo("jackioh-ship-fragments-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let first = costing(&base, &ids(0, 1), 2);
                write_files(root, &[("crates/cards/catalog.json", json(&first))]);
                write_fragment(root, &fragment_args("first", "s", "n", None)).unwrap();
                commit_at(root, "first", "2026-10-01T12:00:00+00:00");
                let second = costing(&first, &ids(1, 2), 2);
                write_files(root, &[("crates/cards/catalog.json", json(&second))]);
                write_fragment(root, &fragment_args("second", "s", "n", Some(&["c01"]))).unwrap();
                commit_at(root, "second", "2026-10-02T12:00:00+00:00");

                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b", "v0.1.1c"]));
                let patches = read_patches(&dir.join("patches.json")).unwrap();
                let recorded: Vec<Option<&str>> =
                    patches.iter().map(|patch| patch.fragment.as_deref()).collect();
                assert_eq!(recorded, [None, Some("first"), Some("second")]);
                let order: Vec<String> = patches.iter().map(|patch| patch.version.clone()).collect();
                let fragments: IndexMap<String, String> = patches
                    .iter()
                    .filter_map(|patch| Some((patch.version.clone(), patch.fragment.clone()?)))
                    .collect();
                let resolved = |key: &str| jackioh_cards::resolve_kept_key(key, &order, &fragments);
                assert_eq!(
                    resolved("fragment:second"),
                    Some(1),
                    "v0.1.1b ran what `second` replaced"
                );
                assert_eq!(
                    resolved("fragment:first"),
                    Some(0),
                    "v0.1.1 ran what `first` replaced"
                );
                assert_eq!(
                    resolved("fragment:waiting"),
                    Some(2),
                    "a pending one: every version shipped"
                );
                commit_at(root, "ship", "2026-10-02T13:00:00+00:00");

                // A fragment titled as one already shipped would key its scripts to the old version.
                let again = costing(&second, &ids(0, 1), 5);
                write_files(root, &[("crates/cards/catalog.json", json(&again))]);
                write_fragment(root, &fragment_args("first", "s", "n", None)).unwrap();
                let problems = check_patches(root).unwrap().join("\n");
                assert!(
                    problems.contains("pending/first.json") && problems.contains("R4779000"),
                    "{problems}"
                );
            }

            #[test]
            fn r1366000_ships_wording_on_twelve_cards_as_a_micro() {
                let base = cards(12);
                let temp = shipped_repo("jackioh-ship-wording-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let mut renamed = base.clone();
                for def in renamed.values_mut() {
                    def.insert("name".to_string(), Json::from("Renamed"));
                }
                write_files(root, &[("crates/cards/catalog.json", json(&renamed))]);
                write_fragment(root, &fragment_args("names", "s", "n", None)).unwrap();
                commit_at(root, "names", "2026-10-01T12:00:00+00:00");
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b"]));
                let micro = shipped_patch(&dir, "v0.1.1b");
                assert_eq!((micro.tier, micro.plays), (Some(Tier::Micro), Some(Vec::new())));
            }

            // A set this change ships: one its patch's snapshot holds and the one before it does not (R1420).
            #[test]
            fn r1366000_ships_the_cards_of_a_set_that_now_ships_as_the_next_z() {
                let base = catalog_of(vec![
                    in_set(card("aaa", 1), "Core"),
                    in_set(card("bbb", 1), "Core"),
                ]);
                let temp = shipped_repo("jackioh-ship-major-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let mut with_set = base.clone();
                for id in ["med1", "med2"] {
                    with_set.insert(id.to_string(), in_set(card(id, 2), "Meditative"));
                }
                write_files(root, &[("crates/cards/catalog.json", json(&with_set))]);
                let written = write_fragment(root, &fragment_args("Meditative", "s", "n", None)).unwrap();
                assert_eq!(written.fragment.cards, strings(&["med1", "med2"]));
                commit_at(root, "the set ships", "2026-10-01T12:00:00+00:00");
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.2.0"]));
                let major = shipped_patch(&dir, "v0.2.0");
                assert_eq!(
                    (major.tier, major.plays),
                    (Some(Tier::Major), Some(strings(&["med1", "med2"])))
                );
                commit_at(root, "ship", "2026-10-01T13:00:00+00:00");

                let more = base_with(&with_set, vec![in_set(card("med3", 1), "Meditative")]);
                write_files(root, &[("crates/cards/catalog.json", json(&more))]);
                write_fragment(root, &fragment_args("one more Meditative card", "s", "n", None)).unwrap();
                commit_at(root, "one more", "2026-10-02T12:00:00+00:00");
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.2.0b"]));
            }

            // `PATCH_MIN_CARDS` cards whose scripts changed with no catalog change, a rule every game
            // meets and a single card's play each ship as a micro (R3944000: size makes no patch).
            #[test]
            fn r1366000_r3944000_ships_the_bar_of_cards_claimed_through_their_play_as_a_micro() {
                let bar = crate::classify::PATCH_MIN_CARDS;
                let base = cards(bar + 2);
                let temp = shipped_repo("jackioh-ship-plays-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let args = FragmentArgs {
                    plays: Some(ids(0, bar)),
                    ..fragment_args("many scripts", "s", "n", None)
                };
                let written = write_fragment(root, &args).unwrap();
                assert_eq!(
                    (written.fragment.cards.clone(), written.fragment.plays.clone()),
                    (Vec::new(), ids(0, bar))
                );
                assert_clean(root);
                commit_at(root, "many scripts", "2026-10-01T12:00:00+00:00");
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b"]));
                let micro = shipped_patch(&dir, "v0.1.1b");
                assert_eq!(
                    (micro.tier, micro.plays, micro.changes),
                    (Some(Tier::Micro), Some(ids(0, bar)), Vec::new())
                );
                assert_eq!(read_snapshot("v0.1.1b", &dir).unwrap(), base);
                commit_at(root, "ship", "2026-10-01T13:00:00+00:00");

                let rule = FragmentArgs {
                    rule: Some(true),
                    ..fragment_args("a rule", "s", "n", None)
                };
                write_fragment(root, &rule).unwrap();
                let one = FragmentArgs {
                    plays: Some(ids(bar + 1, bar + 2)),
                    ..fragment_args("one script", "s", "n", None)
                };
                write_fragment(root, &one).unwrap();
                commit_at(root, "a rule and one script", "2026-10-02T12:00:00+00:00");
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1c", "v0.1.1d"]));
                assert_eq!(shipped_patch(&dir, "v0.1.1c").tier, Some(Tier::Micro));
                assert_eq!(shipped_patch(&dir, "v0.1.1d").plays, Some(ids(bar + 1, bar + 2)));
            }

            /// R8341012: restarts ship as a micro changing no card, in `plays` and `restarts` (R4675000).
            #[test]
            fn r8341012_ships_a_restart_as_a_micro_whose_plays_start_the_cards_over_and_change_nothing() {
                let base = cards(4);
                let temp = shipped_repo("jackioh-ship-restarts-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let parsed = crate::patches::parse_fragment_args(&strings(&[
                    "Two cards start over",
                    "--source",
                    "s",
                    "--notes",
                    "n",
                    "--restarts",
                    "c02, c01",
                ]))
                .unwrap();
                assert_eq!(parsed.restarts, Some(strings(&["c02", "c01"])));
                let written = write_fragment(
                    root,
                    &FragmentArgs {
                        player: Some(super::test_note()),
                        ..parsed
                    },
                )
                .unwrap();
                assert_eq!(
                    (written.fragment.cards.clone(), written.fragment.plays.clone()),
                    (Vec::new(), Vec::new())
                );
                let again =
                    write_fragment(root, &fragment_args("Two cards start over", "s", "n", None)).unwrap();
                assert_eq!(again.fragment.restarts, strings(&["c02", "c01"]));
                assert_clean(root);
                commit_at(root, "two restarts", "2026-10-01T12:00:00+00:00");
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b"]));
                let micro = shipped_patch(&dir, "v0.1.1b");
                assert_eq!(
                    (micro.tier, micro.plays, micro.restarts, micro.changes),
                    (Some(Tier::Micro), Some(ids(1, 3)), Some(ids(1, 3)), Vec::new())
                );
                assert_eq!(read_snapshot("v0.1.1b", &dir).unwrap(), base);
                assert!(read(&root.join("crates/server/.env.example")).contains("CATALOG_VERSION=v0.1.1b"));
                let versions = jackioh_cards::play_versions_of(&read(&dir.join("patches.json"))).unwrap();
                let starts = |id: &str| -> Vec<String> {
                    versions[id]
                        .iter()
                        .map(|version| version.versions[0].clone())
                        .collect()
                };
                assert_eq!(starts("c01"), strings(&["v0.1.1", "v0.1.1b"]));
                assert_eq!(starts("c02"), strings(&["v0.1.1", "v0.1.1b"]));
                assert_eq!(starts("c00"), strings(&["v0.1.1"]));
                assert_eq!(versions["c01"][1].iteration_letters, "b");
                assert_clean(root);
            }

            /// R3944000: a fragment titled `title` whose player note says `lines`, claiming `cards` (or,
            /// with none, every card changed since the newest snapshot).
            fn noted(title: &str, lines: &[&str], cards: Option<&[&str]>) -> FragmentArgs {
                FragmentArgs {
                    player: Some(PlayerNote {
                        title: title.to_string(),
                        changes: strings(lines),
                        ..PlayerNote::default()
                    }),
                    ..fragment_args(title, "s", "n", cards)
                }
            }

            // The day's micros become the next patch: versions in `includes`, plays united, notes merged,
            // the newest snapshot byte for byte, the version bumped; a second cut finds nothing.
            #[test]
            fn r3944000_cut_rolls_the_micros_since_the_newest_patch_into_the_next_patch() {
                use crate::patches::{CutResult, cut_patch};
                let base = cards(4);
                let temp = shipped_repo("jackioh-cut-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let one = costing(&base, &ids(0, 1), 2);
                write_files(root, &[("crates/cards/catalog.json", json(&one))]);
                write_fragment(root, &noted("c00 buffed", &["c00 costs (2)."], None)).unwrap();
                commit_at(root, "one card", "2026-10-01T12:00:00+00:00");
                let two = costing(&one, &ids(1, 3), 3);
                write_files(root, &[("crates/cards/catalog.json", json(&two))]);
                write_fragment(
                    root,
                    &noted(
                        "Two cards cost more",
                        &["c01 costs (3).", "c00 costs (2)."],
                        Some(&["c01", "c02"][..]),
                    ),
                )
                .unwrap();
                commit_at(root, "two cards", "2026-10-02T12:00:00+00:00");
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b", "v0.1.1c"]));
                let head = commit_at(root, "ship", "2026-10-02T13:00:00+00:00");

                assert_eq!(
                    cut_patch(root, None).unwrap(),
                    CutResult::Cut {
                        version: "v0.1.2".to_string(),
                        includes: strings(&["v0.1.1b", "v0.1.1c"]),
                    }
                );
                let patch = shipped_patch(&dir, "v0.1.2");
                assert_eq!(
                    (patch.tier, patch.includes.clone(), patch.plays.clone()),
                    (
                        Some(Tier::Patch),
                        Some(strings(&["v0.1.1b", "v0.1.1c"])),
                        Some(ids(0, 3))
                    )
                );
                assert_eq!(
                    (patch.commits.clone(), patch.changes.clone(), patch.date.as_str()),
                    (None, Vec::new(), "2026-10-02")
                );
                assert_eq!(
                    patch.player,
                    Some(PlayerNote {
                        title: "Two cards cost more, and 1 more change".to_string(),
                        changes: strings(&["c00 costs (2).", "c01 costs (3)."]),
                        ..PlayerNote::default()
                    })
                );
                assert_eq!(text_at(&dir, "v0.1.2"), text_at(&dir, "v0.1.1c"));
                assert!(read(&root.join("crates/server/.env.example")).contains("CATALOG_VERSION=v0.1.2"));
                let shipped = read_shipped(&dir.join("shipped.json")).unwrap();
                let last = shipped.last().expect("the cut's provenance");
                assert_eq!(
                    (last.version.as_str(), last.commit.as_str()),
                    ("v0.1.2", head.as_str())
                );
                assert_clean(root);
                commit_at(root, "cut", "2026-10-03T03:41:00+00:00");

                assert_eq!(
                    cut_patch(root, None).unwrap(),
                    CutResult::Nothing("no micro has shipped since v0.1.2".to_string())
                );
                let again = costing(&two, &ids(3, 4), 5);
                write_files(root, &[("crates/cards/catalog.json", json(&again))]);
                write_fragment(root, &noted("c03 costs more", &["c03 costs (5)."], None)).unwrap();
                commit_at(root, "one more", "2026-10-03T12:00:00+00:00");
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.2b"]));
            }

            // With a production ref the cut waits until that ref holds the newest major or patch; with
            // none it cuts at once. It refuses while fragments are pending.
            #[test]
            fn r3944000_cut_waits_for_production_to_hold_the_newest_patch_and_refuses_pending_fragments() {
                use crate::patches::{CutResult, cut_patch};
                let base = cards(3);
                let temp = shipped_repo("jackioh-cut-production-", &base);
                let root = temp.path();
                git(root, &["branch", "_production"], None);
                let one = costing(&base, &ids(0, 1), 2);
                write_files(root, &[("crates/cards/catalog.json", json(&one))]);
                write_fragment(root, &noted("c00 buffed", &["c00 costs (2)."], None)).unwrap();
                commit_at(root, "one card", "2026-10-01T12:00:00+00:00");
                let refused = cut_patch(root, Some("_production")).expect_err("pending");
                assert!(
                    format!("{refused:#}").contains("fragments are pending"),
                    "{refused:#}"
                );
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b"]));
                commit_at(root, "ship", "2026-10-01T13:00:00+00:00");
                assert!(matches!(
                    cut_patch(root, Some("_production")).unwrap(),
                    CutResult::Cut { ref version, .. } if version == "v0.1.2"
                ));
                commit_at(root, "cut", "2026-10-02T03:41:00+00:00");

                let two = costing(&one, &ids(1, 2), 2);
                write_files(root, &[("crates/cards/catalog.json", json(&two))]);
                write_fragment(root, &noted("c01 buffed", &["c01 costs (2)."], None)).unwrap();
                commit_at(root, "another card", "2026-10-02T12:00:00+00:00");
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.2b"]));
                commit_at(root, "ship", "2026-10-02T13:00:00+00:00");
                assert_eq!(
                    cut_patch(root, Some("_production")).unwrap(),
                    CutResult::Nothing(
                        "_production does not hold v0.1.2 yet, so the cut waits for production".to_string()
                    )
                );
                git(root, &["branch", "-f", "_production", "HEAD"], None);
                assert_eq!(
                    cut_patch(root, Some("_production")).unwrap(),
                    CutResult::Cut {
                        version: "v0.1.3".to_string(),
                        includes: strings(&["v0.1.2b"]),
                    }
                );
            }

            // A set that ships rolls up the micros before it, as the day's cut would, and the micros
            // after it wait for the next cut.
            #[test]
            fn r3944000_a_major_rolls_up_the_micros_shipped_before_it() {
                use crate::patches::{CutResult, cut_patch};
                let base = catalog_of(vec![
                    in_set(card("aaa", 1), "Core"),
                    in_set(card("bbb", 1), "Core"),
                ]);
                let temp = shipped_repo("jackioh-cut-major-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let micro = base_with(&base, vec![in_set(card("aaa", 2), "Core")]);
                write_files(root, &[("crates/cards/catalog.json", json(&micro))]);
                write_fragment(root, &noted("aaa buffed", &["aaa costs (2)."], None)).unwrap();
                commit_at(root, "a micro", "2026-10-01T12:00:00+00:00");
                let with_set = base_with(
                    &micro,
                    vec![
                        in_set(card("med1", 2), "Meditative"),
                        in_set(card("med2", 2), "Meditative"),
                    ],
                );
                write_files(root, &[("crates/cards/catalog.json", json(&with_set))]);
                write_fragment(
                    root,
                    &noted(
                        "Meditative",
                        &["Meditative arrives."],
                        Some(&["med1", "med2"][..]),
                    ),
                )
                .unwrap();
                commit_at(root, "the set ships", "2026-10-02T12:00:00+00:00");
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b", "v0.2.0"]));
                let major = shipped_patch(&dir, "v0.2.0");
                assert_eq!(
                    (major.tier, major.includes),
                    (Some(Tier::Major), Some(strings(&["v0.1.1b"])))
                );
                assert_eq!(shipped_patch(&dir, "v0.1.1b").includes, None);
                assert_clean(root);
                commit_at(root, "ship", "2026-10-02T13:00:00+00:00");
                assert_eq!(
                    cut_patch(root, None).unwrap(),
                    CutResult::Nothing("no micro has shipped since v0.2.0".to_string())
                );
            }

            // `patches check` holds `includes` to the micros between an entry and the major or patch before
            // it, oldest first, and keeps it off a micro.
            #[test]
            fn r3944000_check_holds_includes_to_the_micros_since_the_last_major_or_patch() {
                use crate::patches::includes_problems;
                let entry = |version: &str, tier: Tier, includes: Option<&[&str]>| PatchEntry {
                    version: version.to_string(),
                    tier: Some(tier),
                    includes: includes.map(strings),
                    ..base_patch("n", Vec::new())
                };
                let legacy = |version: &str, tier: Tier| entry(version, tier, None);
                let whole = vec![
                    legacy("v0.1.1", Tier::Patch),
                    legacy("v0.1.1b", Tier::Micro),
                    legacy("v0.1.2", Tier::Patch),
                    legacy("v0.1.2b", Tier::Micro),
                    legacy("v0.1.2c", Tier::Micro),
                    entry("v0.1.3", Tier::Patch, Some(&["v0.1.2b", "v0.1.2c"])),
                    legacy("v0.1.3b", Tier::Micro),
                    entry("v0.2.0", Tier::Major, Some(&["v0.1.3b"])),
                ];
                assert_eq!(includes_problems(&whole), Vec::<String>::new());
                let short = vec![
                    legacy("v0.1.1", Tier::Patch),
                    legacy("v0.1.1b", Tier::Micro),
                    legacy("v0.1.1c", Tier::Micro),
                    entry("v0.1.2", Tier::Patch, Some(&["v0.1.1c"])),
                ];
                assert_eq!(
                    includes_problems(&short),
                    strings(&[
                        "patches.json's v0.1.2 includes [\"v0.1.1c\"] but the micros since the major or patch before it are [\"v0.1.1b\",\"v0.1.1c\"] (R3944000)"
                    ])
                );
                let on_a_micro = vec![
                    legacy("v0.1.1", Tier::Patch),
                    entry("v0.1.1b", Tier::Micro, Some(&[])),
                ];
                assert_eq!(includes_problems(&on_a_micro).len(), 1);
            }

            // Its version and date are ignored: an older build's fragment still checks and ships by tier.
            #[test]
            fn r1366000_the_old_command_form_still_writes_a_valid_fragment() {
                let base = cards(3);
                let temp = shipped_repo("jackioh-fragment-old-form-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let old = crate::patches::parse_fragment_args(&strings(&[
                    "v0.3.X",
                    "2026-10-20",
                    "Patch v0.3.X: c00 costs (2)",
                    "--source",
                    "#1",
                    "--notes",
                    "n",
                ]))
                .unwrap();
                assert_eq!(
                    (old.version.as_deref(), old.title.as_str(), old.date.as_deref()),
                    (Some("v0.3.X"), "Patch v0.3.X: c00 costs (2)", Some("2026-10-20"))
                );
                let two =
                    crate::patches::parse_fragment_args(&strings(&["v0.3.Y", "Patch v0.3.Y: t"])).unwrap();
                assert_eq!(
                    (two.version.as_deref(), two.title.as_str()),
                    (Some("v0.3.Y"), "Patch v0.3.Y: t")
                );
                let new = crate::patches::parse_fragment_args(&strings(&[
                    "Patch: t", "--plays", "c00, c01", "--rule",
                ]))
                .unwrap();
                assert_eq!(
                    (new.version, new.plays, new.rule),
                    (None, Some(strings(&["c00", "c01"])), Some(true))
                );
                assert!(crate::patches::parse_fragment_args(&strings(&["a", "b"])).is_err());

                write_files(
                    root,
                    &[("crates/cards/catalog.json", json(&costing(&base, &ids(0, 1), 2)))],
                );
                let written = write_fragment(
                    root,
                    &FragmentArgs {
                        player: Some(super::test_note()),
                        ..old
                    },
                )
                .unwrap();
                assert_eq!(written.name, "c00-costs-2.json");
                let text = read(&dir.join("pending/c00-costs-2.json"));
                assert!(!text.contains("\"version\""), "{text}");
                assert_clean(root);
                fs::remove_file(dir.join("pending/c00-costs-2.json")).unwrap();

                let mut legacy: IndexMap<String, Json> = serde_json::from_str(&text).unwrap();
                legacy.insert("version".to_string(), Json::from("v0.3.X"));
                legacy.move_index(legacy.len() - 1, 0);
                write_files(
                    root,
                    &[("crates/cards/patches/pending/v0.3.X.json", json(&legacy))],
                );
                assert_clean(root);
                commit_at(root, "an older build's fragment", "2026-10-01T12:00:00+00:00");
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b"]));
            }

            fn base_with(base: &Catalog, cards: Vec<Object>) -> Catalog {
                let mut catalog = base.clone();
                for card in cards {
                    catalog.insert(card["id"].as_str().expect("an id").to_string(), card);
                }
                catalog
            }

            fn commit_at(root: &Path, message: &str, when: &str) -> String {
                git(root, &["add", "-A"], None);
                git(root, &["commit", "-q", "-m", message], Some(when));
                git(root, &["rev-parse", "HEAD"], None).trim().to_string()
            }

            // The queue that froze patch v0.3.8 to v0.3.15 (#1173): a later merge changes a card an earlier
            // fragment claims, and a claimed card is removed. Each patch ships its cards as the catalog holds them now.
            #[test]
            fn r646_r1280000_ships_each_fragment_s_claims_as_the_catalog_holds_them_now() {
                let base = catalog_of(vec![card("aaa", 1), card("bbb", 1), card("ccc", 1)]);
                let temp = shipped_repo("jackioh-ship-claims-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let mut first = base_with(&base, vec![card("aaa", 2)]);
                first.shift_remove("ccc");
                write_files(root, &[("crates/cards/catalog.json", json(&first))]);
                write_fragment(root, &fragment_args("t", "s", "n", None)).unwrap();
                let c1 = commit_at(root, "fragment v0.2.5", "2026-10-01T12:00:00+00:00");
                let mut second = base_with(&first, vec![card("bbb", 2)]);
                second.insert("ddd".to_string(), card("ddd", 1));
                write_files(root, &[("crates/cards/catalog.json", json(&second))]);
                write_fragment(root, &fragment_args("t2", "s2", "n2", Some(&["bbb", "ddd"][..]))).unwrap();
                let c2 = commit_at(root, "fragment v0.2.6", "2026-10-02T12:00:00+00:00");
                let third = base_with(&second, vec![card("aaa", 3)]);
                write_files(root, &[("crates/cards/catalog.json", json(&third))]);
                commit_at(root, "aaa again", "2026-10-03T12:00:00+00:00");
                assert_clean(root);

                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b", "v0.1.1c"]));
                let v25 = read_snapshot("v0.1.1b", &dir).unwrap();
                assert_eq!(
                    cost_of(&v25, "aaa"),
                    Some(3.0),
                    "the claim as the catalog holds it now"
                );
                assert_eq!(
                    cost_of(&v25, "bbb"),
                    Some(1.0),
                    "the second's change is not the first's"
                );
                assert!(!v25.contains_key("ccc") && !v25.contains_key("ddd"));
                let v26 = read_snapshot("v0.1.1c", &dir).unwrap();
                assert_eq!(v26, third, "the newest snapshot is catalog.json");
                assert_eq!(
                    text_at(&dir, "v0.1.1c"),
                    read(&root.join("crates/cards/catalog.json"))
                );
                let patches = read_patches(&dir.join("patches.json")).unwrap();
                let dated: Vec<(&str, &str, Option<Vec<String>>)> = patches
                    .iter()
                    .skip(1)
                    .map(|patch| (patch.version.as_str(), patch.date.as_str(), patch.commits.clone()))
                    .collect();
                assert_eq!(
                    dated,
                    [
                        ("v0.1.1b", "2026-10-01", Some(vec![c1])),
                        ("v0.1.1c", "2026-10-02", Some(vec![c2])),
                    ]
                );
                let shipped = read_shipped(&dir.join("shipped.json")).unwrap();
                assert_eq!(shipped[1].blob, git_blob_hash(&text_at(&dir, "v0.1.1b")));
                assert!(read(&root.join("crates/server/.env.example")).contains("CATALOG_VERSION=v0.1.1c"));
                assert_clean(root);
            }

            // Each ships what it claims, the two one commit added in the order of their files.
            #[test]
            fn r646_r1280000_ships_a_fragment_that_grew_and_two_fragments_one_commit_added() {
                let base = catalog_of(vec![card("aaa", 1), card("bbb", 1), card("ccc", 1)]);
                let temp = shipped_repo("jackioh-ship-grew-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                write_files(
                    root,
                    &[(
                        "crates/cards/catalog.json",
                        json(&base_with(&base, vec![card("aaa", 2)])),
                    )],
                );
                write_fragment(root, &fragment_args("t", "s", "n", None)).unwrap();
                commit_at(root, "fragment t", "2026-10-01T12:00:00+00:00");
                let grown = base_with(&base, vec![card("aaa", 2), card("bbb", 2)]);
                write_files(root, &[("crates/cards/catalog.json", json(&grown))]);
                assert_eq!(
                    write_fragment(root, &fragment_args("t", "s", "n", None))
                        .unwrap()
                        .name,
                    "t.json"
                );
                commit_at(root, "fragment t claims bbb too", "2026-10-02T12:00:00+00:00");
                let with_ccc = base_with(&grown, vec![card("ccc", 2)]);
                let mut both = with_ccc.clone();
                both.insert("ddd".to_string(), card("ddd", 1));
                write_files(root, &[("crates/cards/catalog.json", json(&both))]);
                write_fragment(root, &fragment_args("b second", "s", "n", Some(&["ddd"][..]))).unwrap();
                write_fragment(root, &fragment_args("a first", "s", "n", Some(&["ccc"][..]))).unwrap();
                commit_at(root, "two fragments", "2026-10-03T12:00:00+00:00");
                assert_clean(root);
                assert_eq!(
                    ship_patches(root).unwrap(),
                    shipped_of(&["v0.1.1b", "v0.1.1c", "v0.1.1d"])
                );
                assert_eq!(read_snapshot("v0.1.1b", &dir).unwrap(), grown);
                assert_eq!(read_snapshot("v0.1.1c", &dir).unwrap(), with_ccc);
                assert_eq!(read_snapshot("v0.1.1d", &dir).unwrap(), both);
            }

            // R5289000: a ship writes patches.json, index.json and its delta a record per line.
            #[test]
            fn r5289000_patches_ship_writes_its_history_a_record_per_line() {
                let base = catalog_of(vec![card("aaa", 1), card("bbb", 1)]);
                let temp = shipped_repo("jackioh-ship-records-per-line-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                write_files(
                    root,
                    &[(
                        "crates/cards/catalog.json",
                        json(&base_with(&base, vec![card("aaa", 2)])),
                    )],
                );
                write_fragment(root, &fragment_args("t", "s", "n", None)).unwrap();
                commit_at(root, "fragment t", "2026-10-01T12:00:00+00:00");
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b"]));
                for (path, depth) in [
                    (dir.join("patches.json"), crate::format_json::PATCHES_DEPTH),
                    (dir.join("index.json"), crate::format_json::INDEX_DEPTH),
                    (
                        delta_path("v0.1.1b", &dir).unwrap(),
                        crate::format_json::DELTA_DEPTH,
                    ),
                ] {
                    let text = read(&path);
                    assert_eq!(
                        crate::json_layout::layout(&text, depth),
                        text,
                        "{}",
                        path.display()
                    );
                    assert_ne!(
                        text,
                        format!("{}\n", js::stringify_pretty(&js::parse(&text).unwrap())),
                        "{}",
                        path.display()
                    );
                }
            }

            // R1329000, R3049000: no patch ships a win-rate table since #3049: no claim, no `win_rates/`
            // file, no blob in shipped.json, and an earlier version's frozen table stays.
            #[test]
            fn r1329000_r3049000_a_shipped_fragment_writes_no_win_rate_table() {
                let base = catalog_of(vec![card("aaa", 1), card("bbb", 1)]);
                let temp = shipped_repo("jackioh-ship-no-table-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let frozen = win_rates_text("v0.1.1", &[("aaa", 30, 40)]);
                write_files(
                    root,
                    &[
                        ("crates/cards/patches/win_rates/v0.1.1.json", frozen.clone()),
                        (
                            "crates/cards/patches/win_rates/versions.json",
                            json(&IndexMap::from([("v0.1.1", "v0.1.1")])),
                        ),
                        (
                            "crates/cards/catalog.json",
                            json(&base_with(&base, vec![card("aaa", 2)])),
                        ),
                    ],
                );
                write_fragment(root, &fragment_args("t", "s", "n", None)).unwrap();
                assert!(
                    !read(&dir.join("pending/t.json")).contains("winRates"),
                    "the fragment claims no table"
                );
                commit_at(root, "fragment t", "2026-10-01T12:00:00+00:00");
                assert_clean(root);
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b"]));
                assert!(!dir.join("win_rates/v0.1.1b.json").exists(), "no table shipped");
                assert_eq!(
                    read(&dir.join("win_rates/v0.1.1.json")),
                    frozen,
                    "the frozen table stays"
                );
                let shipped = read_shipped(&dir.join("shipped.json")).unwrap();
                assert_eq!(
                    shipped.last().map(|entry| entry.version.as_str()),
                    Some("v0.1.1b")
                );
                assert_eq!(
                    shipped.last().and_then(|entry| entry.win_rates_blob.clone()),
                    None
                );
                assert_clean(root);
            }

            // R3882000: a fragment that carries win rates of record and claims no card ships as a micro, its
            // table frozen as `records/<version>.json`; one whose table holds no row is refused.
            #[test]
            fn r3882000_a_fragment_of_records_ships_them_under_its_version() {
                let base = catalog_of(vec![card("aaa", 1), card("bbb", 1)]);
                let temp = shipped_repo("jackioh-ship-records-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let table: jackioh_engine::WinRateTable =
                    serde_json::from_str(&win_rates_text("v0.1.1", &[("aaa", 30, 40), ("bbb", 12, 40)]))
                        .unwrap();
                let fragment = |records: jackioh_engine::WinRateTable| PendingFragment {
                    title: "Patch: the win rates of record".to_string(),
                    sources: "s".to_string(),
                    notes: "n".to_string(),
                    player: super::test_note(),
                    records: Some(records),
                    ..PendingFragment::default()
                };
                write_files(
                    root,
                    &[(
                        "crates/cards/patches/pending/t.json",
                        json(&fragment(table.clone())),
                    )],
                );
                commit_at(root, "fragment t", "2026-10-01T12:00:00+00:00");
                assert_clean(root);
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b"]));
                assert!(!dir.join("pending/t.json").exists(), "the fragment shipped");
                let text = read(&records_path("v0.1.1b", &dir).unwrap());
                assert_eq!(
                    serde_json::from_str::<jackioh_engine::WinRateTable>(&text).unwrap(),
                    table
                );
                assert_eq!(
                    crate::json_layout::layout(&text, crate::format_json::TABLE_DEPTH),
                    text
                );
                assert!(
                    !dir.join("win_rates/v0.1.1b.json").exists(),
                    "no win_rates/ table"
                );
                let shipped = read_shipped(&dir.join("shipped.json")).unwrap();
                assert_eq!(
                    shipped.last().and_then(|entry| entry.records_blob.clone()),
                    Some(git_blob_hash(&text))
                );
                assert_clean(root);

                write_files(
                    root,
                    &[(
                        "crates/cards/patches/pending/t.json",
                        json(&fragment(jackioh_engine::WinRateTable::default())),
                    )],
                );
                assert!(check_patches(root).unwrap().contains(
                    &"pending/t.json ships win rates of record with no row (R3882000)".to_string()
                ));
            }

            // R2173000: v0.1.1b keeps no lists file while no card reads the lists; v0.1.1c adds `rrr`, whose
            // script reads them, so it ships the lists the working scripts make, with its blob.
            #[test]
            fn r2173000_ships_a_versions_lists_once_it_holds_a_card_that_reads_them() {
                use crate::card_lists::tests::script;
                let base = catalog_of(vec![card("aaa", 1), card("bbb", 1)]);
                let temp = shipped_repo("jackioh-ship-lists-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                write_files(
                    root,
                    &[
                        (
                            "crates/engine/src/config.rs",
                            "pub const BUSTED_CODE_LINES: usize = 100;\npub const COMPLICATED_CODE_LINES: usize = 60;\n"
                                .to_string(),
                        ),
                        ("crates/cards/src/scripts/core/aaa.rs", script("aaa", 120, false)),
                        ("crates/cards/src/scripts/core/bbb.rs", script("bbb", 70, false)),
                        ("crates/cards/src/scripts/core/rrr.rs", script("rrr", 20, true)),
                        (
                            "crates/cards/catalog.json",
                            json(&base_with(&base, vec![card("aaa", 2)])),
                        ),
                    ],
                );
                write_fragment(root, &fragment_args("t", "s", "n", None)).unwrap();
                commit_at(root, "fragment t", "2026-10-01T12:00:00+00:00");
                write_files(
                    root,
                    &[(
                        "crates/cards/catalog.json",
                        json(&base_with(&base, vec![card("aaa", 2), card("rrr", 3)])),
                    )],
                );
                write_fragment(root, &fragment_args("t2", "s", "n", Some(&["rrr"][..]))).unwrap();
                commit_at(root, "fragment t2", "2026-10-02T12:00:00+00:00");
                assert_clean(root);

                let shipped_names = ship_patches(root).unwrap().shipped;
                assert_eq!(shipped_names.len(), 2, "{shipped_names:?}");
                let (first, second) = (&shipped_names[0], &shipped_names[1]);
                let lists_of = |version: &str| {
                    crate::card_lists::read_lists(&crate::card_lists::lists_path(version, &dir).unwrap())
                        .unwrap()
                };
                assert_eq!(lists_of(first), None, "no card of {first} reads the lists");
                let kept = lists_of(second).expect("rrr reads the lists, so its version keeps them");
                assert_eq!(
                    kept,
                    crate::card_lists::CardLists {
                        busted: strings(&["aaa"]),
                        complicated: strings(&["aaa", "bbb"]),
                        ..crate::card_lists::CardLists::default()
                    }
                );
                let shipped = read_shipped(&dir.join("shipped.json")).unwrap();
                assert_eq!(shipped[1].card_metrics_blob, None);
                let text = read(&crate::card_lists::lists_path(second, &dir).unwrap());
                assert_eq!(shipped[2].card_metrics_blob, Some(git_blob_hash(&text)));
                assert_eq!(
                    crate::json_layout::layout(&text, crate::format_json::CARD_LISTS_DEPTH),
                    text
                );
                assert_clean(root);
            }

            // R5558000: a tree that states the level and simple bounds ships them all.
            #[test]
            fn r5558000_ships_each_level_and_the_simple_list_where_the_tree_states_their_bounds() {
                use crate::card_lists::tests::script;
                let base = catalog_of(vec![card("aaa", 1), card("bbb", 1)]);
                let temp = shipped_repo("jackioh-ship-levels-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                write_files(
                    root,
                    &[
                        ("crates/engine/src/config.rs", LEVELS_CONFIG.to_string()),
                        ("crates/cards/src/scripts/core/aaa.rs", script("aaa", 45, true)),
                        ("crates/cards/src/scripts/core/bbb.rs", script("bbb", 8, false)),
                        (
                            "crates/cards/catalog.json",
                            json(&base_with(&base, vec![card("aaa", 2)])),
                        ),
                    ],
                );
                write_fragment(root, &fragment_args("t", "s", "n", None)).unwrap();
                commit_at(root, "fragment t", "2026-10-01T12:00:00+00:00");
                let shipped_names = ship_patches(root).unwrap().shipped;
                let kept = crate::card_lists::read_lists(
                    &crate::card_lists::lists_path(&shipped_names[0], &dir).unwrap(),
                )
                .unwrap()
                .expect("aaa reads the lists");
                assert_eq!(
                    kept,
                    crate::card_lists::CardLists {
                        busted: Vec::new(),
                        complicated: Vec::new(),
                        involved: Some(strings(&["aaa"])),
                        standard: Some(Vec::new()),
                        simple: Some(strings(&["bbb"])),
                    }
                );
                assert_clean(root);
            }

            const LEVELS_CONFIG: &str = "pub const BUSTED_CODE_LINES: usize = 100;\npub const COMPLICATED_CODE_LINES: usize = 60;\npub const SIMPLE_CODE_LINES: usize = 10;\npub const SIMPLE_LEVEL_CODE_LINES: usize = 20;\npub const STANDARD_LEVEL_CODE_LINES: usize = 40;\n";

            // R5558000: `patches backfill-simple` counts a version's simple cards at the commit its ship
            // read; a second run writes nothing, and a commit missing the kept lists stops it.
            #[test]
            fn r5558000_backfill_simple_counts_each_version_from_its_ship_commit() {
                use crate::card_lists::tests::script;
                let base = catalog_of(vec![card("aaa", 1), card("bbb", 1)]);
                let temp = shipped_repo("jackioh-backfill-simple-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let two = "pub const BUSTED_CODE_LINES: usize = 100;\npub const COMPLICATED_CODE_LINES: usize = 60;\n";
                write_files(
                    root,
                    &[
                        ("crates/engine/src/config.rs", two.to_string()),
                        ("crates/cards/src/scripts/core/aaa.rs", script("aaa", 120, false)),
                        ("crates/cards/src/scripts/core/bbb.rs", script("bbb", 70, false)),
                        ("crates/cards/src/scripts/core/rrr.rs", script("rrr", 8, true)),
                        (
                            "crates/cards/catalog.json",
                            json(&base_with(&base, vec![card("aaa", 2), card("rrr", 3)])),
                        ),
                    ],
                );
                write_fragment(root, &fragment_args("t", "s", "n", None)).unwrap();
                let read_at = commit_at(root, "fragment t", "2026-10-01T12:00:00+00:00");
                let shipped_names = ship_patches(root).unwrap().shipped;
                let version = shipped_names[0].clone();
                let lists_path = crate::card_lists::lists_path(&version, &dir).unwrap();
                let lists_of = || crate::card_lists::read_lists(&lists_path).unwrap().expect("kept");
                assert_eq!(
                    lists_of().simple,
                    None,
                    "the ship's tree states no SIMPLE_CODE_LINES"
                );
                write_files(
                    root,
                    &[("crates/cards/src/scripts/core/rrr.rs", script("rrr", 12, true))],
                );
                commit_at(
                    root,
                    &format!(
                        "patches ship: {version}\n\nPromotes the pending fragments on main at {read_at} (R646)."
                    ),
                    "2026-10-02T12:00:00+00:00",
                );
                write_files(
                    root,
                    &[
                        (
                            "crates/engine/src/config.rs",
                            format!("{two}pub const SIMPLE_CODE_LINES: usize = 10;\n"),
                        ),
                        ("crates/cards/src/scripts/core/bbb.rs", script("bbb", 9, false)),
                    ],
                );
                commit_at(root, "a refactor", "2026-10-03T12:00:00+00:00");

                assert_eq!(backfill_simple(root, &version).unwrap(), vec![version.clone()]);
                let kept = lists_of();
                assert_eq!(
                    kept.simple,
                    Some(strings(&["rrr"])),
                    "the ship's read tree, the working bound"
                );
                assert_eq!(
                    (kept.busted, kept.complicated),
                    (strings(&["aaa"]), strings(&["aaa", "bbb"]))
                );
                let text = read(&lists_path);
                assert_eq!(
                    crate::json_layout::layout(&text, crate::format_json::CARD_LISTS_DEPTH),
                    text
                );
                assert_eq!(backfill_simple(root, &version).unwrap(), Vec::<String>::new());
                assert_eq!(read(&lists_path), text, "a second run writes nothing");
                assert_clean(root);
                let shipped = read_shipped(&dir.join("shipped.json")).unwrap();
                let blob = shipped
                    .iter()
                    .find(|entry| entry.version == version)
                    .and_then(|entry| entry.card_metrics_blob.clone())
                    .expect("a blob");
                assert_eq!(
                    git_blob_hash(&crate::card_lists::shipped_form(&text).unwrap()),
                    blob
                );

                let forged = js::stringify_records(
                    &crate::card_lists::CardLists {
                        busted: strings(&["bbb"]),
                        complicated: strings(&["aaa", "bbb"]),
                        ..crate::card_lists::CardLists::default()
                    },
                    crate::format_json::CARD_LISTS_DEPTH,
                );
                fs::write(&lists_path, &forged).unwrap();
                let error = backfill_simple(root, &version).unwrap_err().to_string();
                assert!(
                    error.contains("do not make its kept BUSTED and complicated lists"),
                    "{error}"
                );
                assert_eq!(read(&lists_path), forged);
                assert!(
                    backfill_simple(root, "v9.9.9").is_err(),
                    "a version patches.json lacks"
                );
            }

            // R5558000: a version from v0.7.0 on whose lists keep no simple list fails `patches check`.
            #[test]
            fn r5558000_a_version_from_v0_7_0_without_simple_fails_check() {
                let two = crate::card_lists::CardLists {
                    busted: strings(&["aaa"]),
                    complicated: strings(&["aaa"]),
                    ..crate::card_lists::CardLists::default()
                };
                let problem = simple_list_problem("v0.7.0b", Some(&two), true).expect("a problem");
                assert!(
                    problem.contains("cargo jackioh patches backfill-simple"),
                    "{problem}"
                );
                assert!(problem.contains("R5558000"), "{problem}");
                assert_eq!(simple_list_problem("v0.6.9", Some(&two), false), None);
                assert_eq!(simple_list_problem("v0.7.0b", None, true), None);
                let with = crate::card_lists::CardLists {
                    simple: Some(Vec::new()),
                    ..two
                };
                assert_eq!(simple_list_problem("v0.7.0b", Some(&with), true), None);
                assert_eq!(crate::card_lists::SIMPLE_LISTS_FROM, "v0.7.0");
                assert_eq!(
                    read_commit(
                        "x\n\nPromotes the pending fragments on main at 7698e81401347e7c8705adc6e69e0b5c46fdfd94 (R646)"
                    ),
                    Some("7698e81401347e7c8705adc6e69e0b5c46fdfd94")
                );
                assert_eq!(read_commit("patches ship: v1"), None);
                assert_eq!(read_commit("on main at 7698e81"), None, "a short sha is none");
            }

            #[test]
            fn r646_writes_nothing_when_a_version_site_is_missing() {
                let base = catalog_of(vec![card("aaa", 1)]);
                let temp = shipped_repo("jackioh-ship-site-", &base);
                let root = temp.path();
                write_files(
                    root,
                    &[
                        (
                            "crates/cards/catalog.json",
                            json(&catalog_of(vec![card("aaa", 2)])),
                        ),
                        ("crates/server/.env.example", "PORT=8787\n".to_string()),
                    ],
                );
                write_fragment(root, &fragment_args("t", "s", "n", None)).unwrap();
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "fragment v0.2.5"],
                    Some("2026-10-01T12:00:00+00:00"),
                );
                let refused = format!("{:#}", ship_patches(root).expect_err("refused"));
                assert!(
                    refused.contains("crates/server/.env.example: no CATALOG_VERSION"),
                    "{refused}"
                );
                assert_eq!(git(root, &["status", "--porcelain"], None), "");
            }

            #[test]
            fn r646_fails_check_on_the_wiring_not_only_on_fixtures_an_unclaimed_change_in_a_real_tree() {
                let temp = ScratchDir::new("jackioh-check-");
                let root = temp.path();
                let base = catalog_of(vec![card("aaa", 1)]);
                write_files(
                    root,
                    &[
                        (
                            "crates/cards/catalog.json",
                            json(&catalog_of(vec![card("aaa", 2)])),
                        ),
                        (
                            "crates/cards/patches/patches.json",
                            json(&[base_patch("n", Vec::new())]),
                        ),
                        ("crates/cards/patches/deltas/v0.1.1.json", base_delta(&base)),
                        ("crates/cards/patches/order.json", base_order(&base)),
                        ("crates/cards/patches/index.json", json(&index_of(Vec::new()))),
                        (
                            "crates/cards/patches/shipped.json",
                            json(&Vec::<ShippedEntry>::new()),
                        ),
                    ],
                );
                assert_eq!(
                    check_patches(root).unwrap(),
                    strings(&[
                        "\"aaa\" differs from the newest shipped snapshot but no pending fragment claims it"
                    ])
                );
                write_fragment(root, &fragment_args("t", "s", "n", None)).unwrap();
                assert_clean(root);
            }

            fn note() -> PlayerNote {
                PlayerNote {
                    title: "Hit Job tuned".to_string(),
                    balance: vec!["Hit Job costs (3), up from (2).".to_string()],
                    fixes: vec!["Hit Job's text names its cost.".to_string()],
                    ..PlayerNote::default()
                }
            }

            #[test]
            fn r724001_ships_the_fragments_player_note_with_its_patch() {
                let base = catalog_of(vec![card("aaa", 1), card("bbb", 1)]);
                let temp = shipped_repo("jackioh-ship-note-", &base);
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                let mut changed = base.clone();
                changed.insert("aaa".to_string(), card("aaa", 2));
                write_files(root, &[("crates/cards/catalog.json", json(&changed))]);
                let args = FragmentArgs {
                    player: Some(note()),
                    ..fragment_args("t", "s", "n", None)
                };
                write_fragment(root, &args).unwrap();
                let fragment = read(&dir.join("pending/t.json"));
                let keys: Vec<String> = serde_json::from_str::<IndexMap<String, Json>>(&fragment)
                    .unwrap()
                    .into_keys()
                    .collect();
                assert_eq!(keys, strings(&["title", "sources", "notes", "player", "cards"]));
                git(root, &["add", "-A"], None);
                git(
                    root,
                    &["commit", "-q", "-m", "fragment t"],
                    Some("2026-10-01T12:00:00+00:00"),
                );
                assert_eq!(ship_patches(root).unwrap(), shipped_of(&["v0.1.1b"]));
                let patches = read_patches(&dir.join("patches.json")).unwrap();
                let v25 = patches
                    .iter()
                    .find(|patch| patch.version == "v0.1.1b")
                    .expect("v0.1.1b");
                assert_eq!(v25.player, Some(note()));
                assert_eq!(
                    (v25.title.as_str(), v25.source.as_str(), v25.notes.as_str()),
                    ("t", "s", "n")
                );
                let written: Vec<IndexMap<String, Json>> =
                    serde_json::from_str(&read(&dir.join("patches.json"))).unwrap();
                let keys: Vec<&String> = written[1].keys().collect();
                assert_eq!(
                    keys,
                    [
                        "version",
                        "date",
                        "title",
                        "source",
                        "notes",
                        "player",
                        "commits",
                        "reconstructed",
                        "tier",
                        "plays",
                        "fragment",
                        "changes"
                    ]
                );
                assert_clean(root);
            }

            #[test]
            fn r724001_writing_a_fragment_again_keeps_its_player_note() {
                let base = catalog_of(vec![card("aaa", 1), card("bbb", 1)]);
                let temp = shipped_repo("jackioh-fragment-note-", &base);
                let root = temp.path();
                let mut changed = base.clone();
                changed.insert("aaa".to_string(), card("aaa", 2));
                write_files(root, &[("crates/cards/catalog.json", json(&changed))]);
                // A new fragment from the command line, which has no flag for the note: an empty one.
                let blank = FragmentArgs {
                    player: None,
                    ..fragment_args("t", "s", "n", None)
                };
                assert_eq!(
                    write_fragment(root, &blank).unwrap().fragment.player,
                    PlayerNote::default()
                );
                assert_eq!(
                    check_patches(root).unwrap(),
                    strings(&[
                        "pending/t.json's player note has no title (R724001)",
                        "pending/t.json's player note has no line (R724001)",
                    ])
                );
                let path = root.join("crates/cards/patches/pending/t.json");
                let mut fragment: PendingFragment = serde_json::from_str(&read(&path)).unwrap();
                fragment.player = note();
                write_files(root, &[("crates/cards/patches/pending/t.json", json(&fragment))]);
                assert_clean(root);
                changed.insert("bbb".to_string(), card("bbb", 2));
                write_files(root, &[("crates/cards/catalog.json", json(&changed))]);
                let again = write_fragment(root, &blank).unwrap().fragment;
                assert_eq!((again.player, again.cards), (note(), strings(&["aaa", "bbb"])));
                assert_clean(root);
            }

            #[test]
            fn r724001_check_names_a_shipped_patch_with_no_player_note() {
                let base = catalog_of(vec![card("aaa", 1)]);
                let temp = shipped_repo("jackioh-check-note-", &base);
                let root = temp.path();
                assert_clean(root);
                let mut patch = base_patch("n", Vec::new());
                patch.player = None;
                write_files(
                    root,
                    &[("crates/cards/patches/patches.json", json(&[patch.clone()]))],
                );
                assert_eq!(
                    check_patches(root).unwrap(),
                    strings(&["patches.json's v0.1.1 has no player note (R724001)"])
                );
                patch.player = Some(PlayerNote {
                    title: "Patch v0.1.1".to_string(),
                    changes: vec!["See R646.".to_string()],
                    ..PlayerNote::default()
                });
                write_files(root, &[("crates/cards/patches/patches.json", json(&[patch]))]);
                assert_eq!(
                    check_patches(root).unwrap(),
                    strings(&[
                        "patches.json's v0.1.1's player note cites a ruling in \"See R646.\" (R724001)"
                    ])
                );
            }

            #[test]
            fn r1369000_check_holds_the_technical_log_to_its_shape() {
                let base = catalog_of(vec![card("aaa", 1)]);
                let temp = shipped_repo("jackioh-check-technical-", &base);
                let root = temp.path();
                assert_clean(root);
                let log = |entries: serde_json::Value| {
                    write_files(
                        root,
                        &[("crates/cards/patches/technical.json", format!("{entries}\n"))],
                    )
                };
                let entry = serde_json::json!({
                    "version": "v0.1.1", "commit": "c1", "pr": 1, "title": "t", "kind": "app",
                    "player": "Duos games load faster."
                });
                log(serde_json::json!([entry.clone()]));
                assert_clean(root);
                let mut moved = entry.clone();
                moved["version"] = serde_json::json!("v9");
                log(serde_json::json!([entry.clone(), moved]));
                assert_eq!(
                    check_patches(root).unwrap(),
                    strings(&[
                        "technical.json logs c1 twice, but a commit is logged once (R1369000)",
                        "technical.json logs c1 on v9, a version patches.json does not hold (R1369000)"
                    ])
                );
                let mut unknown = entry.clone();
                unknown["kind"] = serde_json::json!("foo");
                log(serde_json::json!([unknown]));
                let refused = format!("{:#}", check_patches(root).expect_err("refused"));
                assert!(refused.contains("is not a technical log"), "{refused}");
            }
        }
    }

    // R388 (B4.2): card patches are data in `patches.json`'s order; a version is opaque (R105); several
    // patches are built at once as pending fragments (R646).
    mod patches_test {
        use indexmap::{IndexMap, IndexSet};

        use super::{object, strings};
        use crate::patches::js::{self, Json, Object};
        use crate::patches::patches_io::*;

        /// R5268000: a catalog's snapshot text kept entry by entry, so a version rewrites only what its
        /// delta sets.
        #[derive(Default)]
        struct KeptText {
            entries: IndexMap<String, String>,
        }

        impl KeptText {
            fn apply(&mut self, delta: &Delta) {
                for id in &delta.unset {
                    self.entries.swap_remove(id);
                }
                for (id, entry) in &delta.set {
                    // The entry as the whole map's text holds it: what a map of it alone has in its braces.
                    let one = js::stringify_pretty(&IndexMap::from([(id, entry)]));
                    let inner = one.strip_prefix("{\n").and_then(|one| one.strip_suffix("\n}"));
                    let inner = inner.expect("a map of one entry");
                    self.entries.insert(id.clone(), inner.to_string());
                }
            }

            /// `snapshot_text` of `current`, the catalog the last delta taken left.
            fn text(&self, current: &Catalog) -> String {
                if current.is_empty() {
                    return "{}\n".to_string();
                }
                let entries: Vec<&str> = current.keys().map(|id| self.entries[id].as_str()).collect();
                format!("{{\n{}\n}}\n", entries.join(",\n"))
            }
        }

        /// R646 along the walk: the kept text, and its blob with and without the final newline, each
        /// hashed when first asked for and dropped when a delta changes the bytes. Never a shipped blob:
        /// an unchecked version's hashes other bytes.
        #[derive(Default)]
        struct SnapshotBlobs {
            text: KeptText,
            whole: Option<String>,
            bare: Option<String>,
        }

        impl SnapshotBlobs {
            /// Takes every version's delta, in order.
            fn step(&mut self, delta: &Delta) {
                if delta.set.is_empty() && delta.unset.is_empty() {
                    return;
                }
                self.text.apply(delta);
                self.whole = None;
                self.bare = None;
            }

            /// Whether `blob` is git's hash of `current`'s snapshot text, its final newline kept or not.
            fn holds(&mut self, blob: &str, current: &Catalog) -> bool {
                let whole = self
                    .whole
                    .get_or_insert_with(|| git_blob_hash(&self.text.text(current)));
                if blob == whole.as_str() {
                    return true;
                }
                let bare = self.bare.get_or_insert_with(|| {
                    let text = self.text.text(current);
                    git_blob_hash(text.strip_suffix('\n').unwrap_or(&text))
                });
                blob == bare.as_str()
            }
        }

        /// R5268000: what keeps `step`'s delta from the least one that folds to `current`, the catalog it
        /// left: an entry it sets without changing a byte, an id it drops that was not there, twice or
        /// while setting it, and either list out of its catalog's order. Nothing for the least.
        fn not_least(step: &Step, current: &Catalog) -> Vec<String> {
            let Step { delta, was, .. } = step;
            let mut problems = Vec::new();
            for (id, entry) in &delta.set {
                if was
                    .get(id)
                    .is_some_and(|was| js::stringify(was) == js::stringify(entry))
                {
                    problems.push(format!("sets \"{id}\" unchanged"));
                }
            }
            let mut dropped: IndexSet<&String> = IndexSet::new();
            for id in &delta.unset {
                if !was.contains_key(id) {
                    problems.push(format!("unsets \"{id}\", which was not there"));
                }
                if !dropped.insert(id) {
                    problems.push(format!("unsets \"{id}\" twice"));
                }
                if delta.set.contains_key(id) {
                    problems.push(format!("both sets and unsets \"{id}\""));
                }
            }
            if !delta.set.keys().map(|id| current.get_index_of(id)).is_sorted() {
                problems.push("sets out of catalog order".to_string());
            }
            if !delta
                .unset
                .iter()
                .filter_map(|id| was.get_index_of(id))
                .is_sorted()
            {
                problems.push("unsets out of the catalog's order before it".to_string());
            }
            problems
        }

        fn patches() -> Vec<PatchEntry> {
            read_patches(&patches_json()).expect("crates/cards/patches/patches.json")
        }

        fn versions(patches: &[PatchEntry]) -> Vec<String> {
            patches.iter().map(|patch| patch.version.clone()).collect()
        }

        fn changes_of(patches: &[PatchEntry], version: &str) -> Vec<PatchChange> {
            patches
                .iter()
                .find(|patch| patch.version == version)
                .map(|patch| patch.changes.clone())
                .unwrap_or_default()
        }

        fn ids_of(patches: &[PatchEntry], version: &str, kind: ChangeKind) -> Vec<String> {
            changes_of(patches, version)
                .into_iter()
                .filter(|change| change.kind == kind)
                .map(|change| change.id)
                .collect()
        }

        /// The catalog the cards crate compiles in, as a patch sees it: its shipped view (R1420).
        fn catalog() -> Catalog {
            super::super::shipped_view(
                serde_json::from_str(jackioh_cards::catalog_json()).expect("crates/cards/catalog.json"),
            )
        }

        fn snapshot(version: &str) -> Catalog {
            read_snapshot(version, &patches_dir()).unwrap_or_else(|error| panic!("{version}: {error:#}"))
        }

        fn fragments() -> Vec<NamedFragment> {
            read_fragments(&pending_dir()).expect("crates/cards/patches/pending")
        }

        /// All a held fragment may lack is the owner's name for its system, which the opening brings.
        #[test]
        fn r9265001_a_held_fragment_ships_once_it_moves_and_its_system_is_named() {
            let held = read_fragments(&patches_dir().join("held")).expect("crates/cards/patches/held");
            let newest = snapshot(&read_patches(&patches_json()).unwrap().last().unwrap().version);
            for file in &held {
                assert!(
                    file.fragment.cards.is_empty(),
                    "{}: a card's change is live, so its note is too",
                    file.name
                );
                let mut files = fragments();
                files.push(file.clone());
                let mut problems = check_fragments(&CheckFragmentsArgs {
                    files: &files,
                    catalog: &catalog(),
                    newest: &newest,
                });
                problems.retain(|problem| !problem.contains("the owner names no such system"));
                assert!(problems.is_empty(), "{problems:#?}");
            }
        }

        fn sorted(mut items: Vec<String>) -> Vec<String> {
            items.sort();
            items
        }

        fn fields_of(changes: &[PatchChange], id: &str) -> Vec<String> {
            changes
                .iter()
                .find(|change| change.id == id)
                .filter(|change| change.kind == ChangeKind::Changed)
                .map_or_else(Vec::new, |change| sorted(change.fields().to_vec()))
        }

        fn is_hex40(text: &str) -> bool {
            text.len() == 40
                && text
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        }

        // R5268000: the history keeps each version as its delta; a snapshot is their fold.
        mod r5268000_the_patch_history_as_deltas {
            use std::fs;
            use std::path::Path;

            use super::*;
            use crate::patches::history_problems;
            use crate::scratch::ScratchDir;

            fn card(id: &str, cost: i32) -> (String, Object) {
                (
                    id.to_string(),
                    object(vec![("id", Json::from(id)), ("cost", Json::from(cost))]),
                )
            }

            fn list(versions: &[&str]) -> String {
                let entries: Vec<String> = versions
                    .iter()
                    .map(|version| {
                        format!(
                            "{{\"version\":\"{version}\",\"date\":\"2026-11-28\",\"title\":\"t\",\"source\":\"s\",\"notes\":\"n\"}}"
                        )
                    })
                    .collect();
                format!("[{}]", entries.join(","))
            }

            fn ids(catalog: &Catalog) -> Vec<&str> {
                catalog.keys().map(String::as_str).collect()
            }

            /// Three versions: the base, one that changes bbb and adds new, and one that removes aaa.
            fn three() -> [(&'static str, Catalog); 3] {
                let v1: Catalog = [card("aaa", 1), card("bbb", 1), card("ccc", 1)]
                    .into_iter()
                    .collect();
                let v2: Catalog = [card("aaa", 1), card("new", 4), card("bbb", 2), card("ccc", 1)]
                    .into_iter()
                    .collect();
                let v3: Catalog = [card("new", 4), card("bbb", 2), card("ccc", 1)]
                    .into_iter()
                    .collect();
                [("v1", v1), ("v2", v2), ("v3", v3)]
            }

            fn shipped_in(dir: &Path) {
                fs::write(dir.join("patches.json"), list(&["v1", "v2", "v3"])).unwrap();
                let mut previous: Option<Catalog> = None;
                for (version, snapshot) in three() {
                    write_snapshot(version, dir, previous.as_ref(), &snapshot).unwrap();
                    previous = Some(snapshot);
                }
            }

            #[test]
            fn r5268000_a_snapshot_is_the_fold_of_its_delta_and_every_one_before_it_its_new_cards_in_place() {
                let temp = ScratchDir::new("jackioh-deltas-");
                let dir = temp.path();
                shipped_in(dir);
                for (version, snapshot) in three() {
                    let folded = read_snapshot(version, dir).unwrap();
                    assert_eq!(snapshot_text(&folded), snapshot_text(&snapshot), "{version}");
                }
                assert_eq!(
                    ids(&read_snapshot("v2", dir).unwrap()),
                    ["aaa", "new", "bbb", "ccc"]
                );
                assert_eq!(ids(&read_delta("v1", dir).unwrap().set), ["aaa", "bbb", "ccc"]);
                let v2 = read_delta("v2", dir).unwrap();
                assert_eq!(ids(&v2.set), ["new", "bbb"]);
                assert!(v2.unset.is_empty());
                let v3 = read_delta("v3", dir).unwrap();
                assert!(v3.set.is_empty());
                assert_eq!(v3.unset, strings(&["aaa"]));
                assert_eq!(
                    read_order(dir).unwrap().into_iter().collect::<Vec<_>>(),
                    strings(&["aaa", "new", "bbb", "ccc"])
                );
                let walked: Vec<String> = snapshots(dir).unwrap().map(|each| each.unwrap().0).collect();
                assert_eq!(walked, strings(&["v1", "v2", "v3"]));
                assert!(read_snapshot("v4", dir).is_err());
            }

            #[test]
            fn r5268000_a_version_never_moves_a_shipped_card() {
                let [(_, v1), ..] = three();
                let mut order: IndexSet<String> = v1.keys().cloned().collect();
                let moved: Catalog = [card("ccc", 1), card("aaa", 1), card("bbb", 1)]
                    .into_iter()
                    .collect();
                let error = merge_order(&mut order, &moved).unwrap_err().to_string();
                assert!(error.contains("never moves a shipped card"), "{error}");
                let temp = ScratchDir::new("jackioh-deltas-moved-");
                fs::write(temp.path().join("patches.json"), list(&["v1", "v2"])).unwrap();
                write_snapshot("v1", temp.path(), None, &v1).unwrap();
                assert!(write_snapshot("v2", temp.path(), Some(&v1), &moved).is_err());
            }

            #[test]
            fn r5268000_patches_encode_turns_each_snapshot_file_into_its_delta_once() {
                let temp = ScratchDir::new("jackioh-deltas-encode-");
                let dir = temp.path();
                fs::write(dir.join("patches.json"), list(&["v1", "v2", "v3"])).unwrap();
                for (version, snapshot) in three() {
                    write_json(&snapshot_path(version, dir).unwrap(), &snapshot).unwrap();
                }
                assert_eq!(encode_history(dir).unwrap(), strings(&["v1", "v2", "v3"]));
                for (version, snapshot) in three() {
                    assert!(
                        !snapshot_path(version, dir).unwrap().exists(),
                        "{version}.json is gone"
                    );
                    assert_eq!(
                        snapshot_text(&read_snapshot(version, dir).unwrap()),
                        snapshot_text(&snapshot)
                    );
                }
                assert_eq!(
                    encode_history(dir).unwrap(),
                    Vec::<String>::new(),
                    "a second run encodes none"
                );
            }

            #[test]
            fn r5268000_the_real_history_keeps_each_version_as_the_least_delta_that_folds_to_it() {
                let dir = patches_dir();
                let mut walk = snapshots(&dir).unwrap();
                let mut listed: IndexSet<String> = IndexSet::new();
                while let Some(step) = walk.advance() {
                    let step = step.unwrap();
                    let version = &step.version;
                    assert!(!snapshot_path(version, &dir).unwrap().exists(), "{version}.json");
                    assert_eq!(
                        not_least(&step, walk.current()),
                        Vec::<String>::new(),
                        "{version}'s delta holds only what it changed"
                    );
                    listed.extend(step.delta.set.keys().cloned());
                }
                let order = read_order(&dir).unwrap();
                assert_eq!(
                    order.len(),
                    listed.len(),
                    "order.json places exactly the ids a version shipped"
                );
                assert!(listed.iter().all(|id| order.contains(id)));
            }

            /// Four versions: the base; one that puts new between aaa and bbb, changes bbb, removes ccc
            /// and adds eee; one that only reorders aaa's keys; and an empty one.
            fn four() -> [(&'static str, Catalog); 4] {
                let v1: Catalog = [card("aaa", 1), card("bbb", 1), card("ccc", 1), card("ddd", 1)]
                    .into_iter()
                    .collect();
                let v2: Catalog = [
                    card("aaa", 1),
                    card("new", 4),
                    card("bbb", 2),
                    card("ddd", 1),
                    card("eee", 5),
                ]
                .into_iter()
                .collect();
                let mut v3 = v2.clone();
                v3["aaa"] = object(vec![("cost", Json::from(1)), ("id", Json::from("aaa"))]);
                let v4 = v3.clone();
                [("v1", v1), ("v2", v2), ("v3", v3), ("v4", v4)]
            }

            #[test]
            fn r5268000_the_kept_text_and_the_delta_compare_equal_the_full_ones_on_every_version() {
                let temp = ScratchDir::new("jackioh-deltas-kept-");
                let dir = temp.path();
                fs::write(dir.join("patches.json"), list(&["v1", "v2", "v3", "v4"])).unwrap();
                let mut previous: Option<Catalog> = None;
                for (version, snapshot) in four() {
                    write_snapshot(version, dir, previous.as_ref(), &snapshot).unwrap();
                    previous = Some(snapshot);
                }
                let mut walk = snapshots(dir).unwrap();
                let mut kept = KeptText::default();
                let mut previous: Option<Catalog> = None;
                for (version, snapshot) in four() {
                    let step = walk.advance().unwrap().unwrap();
                    assert_eq!(step.version, version);
                    kept.apply(&step.delta);
                    assert_eq!(kept.text(walk.current()), snapshot_text(&snapshot), "{version}");
                    assert_eq!(
                        step_changes(&step, walk.current()),
                        diff_catalogs(previous.as_ref(), &snapshot),
                        "{version}"
                    );
                    assert_eq!(
                        not_least(&step, walk.current()),
                        Vec::<String>::new(),
                        "{version}"
                    );
                    previous = Some(snapshot);
                }
                assert!(walk.advance().is_none());
            }

            #[test]
            fn r5268000_the_delta_compare_equals_the_full_one_on_a_delta_that_is_not_least() {
                let temp = ScratchDir::new("jackioh-deltas-not-least-");
                let dir = temp.path();
                fs::write(dir.join("patches.json"), list(&["v1", "v2"])).unwrap();
                let v1: Catalog = [
                    card("aaa", 1),
                    card("bbb", 1),
                    card("ccc", 1),
                    card("ddd", 1),
                    card("eee", 1),
                ]
                .into_iter()
                .collect();
                write_snapshot("v1", dir, None, &v1).unwrap();
                let delta = Delta {
                    set: [card("ccc", 2), card("aaa", 1), card("bbb", 2)]
                        .into_iter()
                        .collect(),
                    unset: strings(&["eee", "ddd", "zzz", "bbb", "ddd"]),
                };
                write_json(&delta_path("v2", dir).unwrap(), &delta).unwrap();

                let mut walk = snapshots(dir).unwrap();
                walk.advance().unwrap().unwrap();
                let step = walk.advance().unwrap().unwrap();
                let full = diff_catalogs(Some(&v1), walk.current());
                assert_eq!(step_changes(&step, walk.current()), full);
                let lines: Vec<(&str, ChangeKind)> = full
                    .iter()
                    .map(|change| (change.id.as_str(), change.kind))
                    .collect();
                assert_eq!(
                    lines,
                    [
                        ("bbb", ChangeKind::Changed),
                        ("ccc", ChangeKind::Changed),
                        ("ddd", ChangeKind::Removed),
                        ("eee", ChangeKind::Removed),
                    ]
                );
                assert_eq!(
                    not_least(&step, walk.current()),
                    strings(&[
                        "sets \"aaa\" unchanged",
                        "unsets \"zzz\", which was not there",
                        "both sets and unsets \"bbb\"",
                        "unsets \"ddd\" twice",
                        "sets out of catalog order",
                        "unsets out of the catalog's order before it",
                    ])
                );
            }

            #[test]
            fn r646_a_version_with_an_empty_delta_reuses_its_own_hash_and_a_wrong_blob_fails() {
                let temp = ScratchDir::new("jackioh-deltas-blobs-");
                let dir = temp.path();
                fs::write(dir.join("patches.json"), list(&["v1", "v2", "v3", "v4"])).unwrap();
                let [(_, first), ..] = three();
                let changed: Catalog = [card("aaa", 1), card("bbb", 9), card("ccc", 1)]
                    .into_iter()
                    .collect();
                write_snapshot("v1", dir, None, &first).unwrap();
                write_snapshot("v2", dir, Some(&first), &first).unwrap();
                write_snapshot("v3", dir, Some(&first), &changed).unwrap();
                write_snapshot("v4", dir, Some(&changed), &changed).unwrap();
                // What a snapshot file formatted by hand would have hashed to.
                let by_hand = git_blob_hash(&js::stringify(&first));
                let blob = |snapshot: &Catalog| git_blob_hash(&snapshot_text(snapshot));
                let bare = |snapshot: &Catalog| git_blob_hash(&js::stringify_pretty(snapshot));

                let mut walk = snapshots(dir).unwrap();
                let mut blobs = SnapshotBlobs::default();
                let mut next = |blobs: &mut SnapshotBlobs| {
                    let step = walk.advance().unwrap().unwrap();
                    blobs.step(&step.delta);
                    walk.current().clone()
                };
                // v1 goes unchecked, as a hand-formatted version does; v2 changed nothing on it.
                next(&mut blobs);
                let current = next(&mut blobs);
                assert!(!blobs.holds(&by_hand, &current));
                assert!(blobs.holds(&blob(&first), &current));
                assert!(blobs.holds(&bare(&first), &current));

                let current = next(&mut blobs);
                assert_eq!((&blobs.whole, &blobs.bare), (&None, &None), "v3 changed bbb");
                assert!(!blobs.holds(&blob(&first), &current));
                assert!(blobs.holds(&blob(&changed), &current));

                let current = next(&mut blobs);
                assert_eq!(blobs.whole, Some(blob(&changed)), "v4 reuses v3's");
                assert!(!blobs.holds(&blob(&first), &current));
                assert!(blobs.holds(&blob(&changed), &current));
            }

            #[test]
            fn r5268000_patches_check_names_a_snapshot_file_and_a_catalog_that_moves_a_shipped_card() {
                let temp = ScratchDir::new("jackioh-deltas-check-");
                let root = temp.path();
                let dir = root.join("crates/cards/patches");
                fs::create_dir_all(&dir).unwrap();
                let [(_, v1), ..] = three();
                fs::write(dir.join("patches.json"), list(&["v1"])).unwrap();
                write_snapshot("v1", &dir, None, &v1).unwrap();
                write_json(&snapshot_path("v1", &dir).unwrap(), &v1).unwrap();
                let moved: Catalog = [card("ccc", 1), card("aaa", 1), card("bbb", 1)]
                    .into_iter()
                    .collect();
                let patches = read_patches(&dir.join("patches.json")).unwrap();
                let problems = history_problems(&dir, &patches, &moved).unwrap();
                assert_eq!(problems.len(), 2, "{problems:?}");
                assert!(
                    problems[0].contains("v1.json is a whole-catalog snapshot"),
                    "{problems:?}"
                );
                assert!(problems[1].contains("never moves a shipped card"), "{problems:?}");
                assert_eq!(
                    history_problems(&dir, &patches, &v1).unwrap().len(),
                    1,
                    "the file alone"
                );
            }
        }

        mod r5268001_each_table_kept_once {
            use std::fs;

            use super::*;
            use crate::patches::table_problems;
            use crate::scratch::ScratchDir;

            #[test]
            fn r5268001_a_table_that_did_not_change_is_kept_once_and_each_version_reads_its_own() {
                let temp = ScratchDir::new("jackioh-tables-");
                let folder = temp.path().join("card_metrics");
                write_table("v1", None, &folder, "A\n").unwrap();
                write_table("v2", Some("v1"), &folder, "A\n").unwrap();
                write_table("v3", Some("v2"), &folder, "B\n").unwrap();
                write_table("v4", Some("v3"), &folder, "B\n").unwrap();
                let mut files: Vec<String> = fs::read_dir(&folder)
                    .unwrap()
                    .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                    .collect();
                files.sort();
                assert_eq!(files, strings(&["v1.json", "v3.json", "versions.json"]));
                for (version, text) in [("v1", "A\n"), ("v2", "A\n"), ("v3", "B\n"), ("v4", "B\n")] {
                    assert_eq!(
                        fs::read_to_string(table_path(version, &folder).unwrap()).unwrap(),
                        text,
                        "{version}"
                    );
                }
                assert!(!table_path("v0", &folder).unwrap().exists());
            }

            #[test]
            fn r5268001_patches_encode_keeps_a_run_of_one_table_once_and_a_second_run_changes_nothing() {
                let temp = ScratchDir::new("jackioh-tables-encode-");
                let folder = temp.path().join("win_rates");
                fs::create_dir_all(&folder).unwrap();
                for (version, text) in [("v2", "A\n"), ("v3", "A\n"), ("v5", "A\n"), ("v6", "B\n")] {
                    fs::write(folder.join(format!("{version}.json")), text).unwrap();
                }
                let versions = strings(&["v1", "v2", "v3", "v4", "v5", "v6"]);
                assert_eq!(
                    encode_tables(&folder, &versions).unwrap(),
                    1,
                    "v3 repeats v2; v5 follows v4, which has none"
                );
                assert!(!folder.join("v3.json").exists());
                assert_eq!(
                    fs::read_to_string(table_path("v3", &folder).unwrap()).unwrap(),
                    "A\n"
                );
                assert!(!table_path("v1", &folder).unwrap().exists());
                assert!(!table_path("v4", &folder).unwrap().exists());
                assert_eq!(encode_tables(&folder, &versions).unwrap(), 0);
                assert_eq!(
                    table_problems(&folder, "win_rates", &versions).unwrap(),
                    Vec::<String>::new()
                );
            }

            #[test]
            fn r5268001_patches_check_names_an_unmapped_a_missing_and_a_repeated_table() {
                let temp = ScratchDir::new("jackioh-tables-check-");
                let folder = temp.path().join("card_metrics");
                fs::create_dir_all(&folder).unwrap();
                fs::write(folder.join("v1.json"), "A\n").unwrap();
                fs::write(folder.join("v2.json"), "A\n").unwrap();
                fs::write(folder.join("v4.json"), "C\n").unwrap();
                write_json(
                    &folder.join(TABLE_VERSIONS_FILE),
                    &IndexMap::from([("v1", "v1"), ("v2", "v2"), ("v3", "gone")]),
                )
                .unwrap();
                let problems =
                    table_problems(&folder, "card_metrics", &strings(&["v1", "v2", "v3", "v4"])).unwrap();
                assert_eq!(problems.len(), 3, "{problems:?}");
                assert!(problems[0].contains("v2.json repeats the table"), "{problems:?}");
                assert!(problems[1].contains("maps v3 to gone.json"), "{problems:?}");
                assert!(
                    problems[2].contains("v4.json is in no card_metrics/versions.json"),
                    "{problems:?}"
                );
            }

            #[test]
            fn r5268001_the_real_history_keeps_each_table_once() {
                let versions: Vec<String> = patches().into_iter().map(|patch| patch.version).collect();
                for folder in ["win_rates", "card_metrics"] {
                    assert_eq!(
                        table_problems(&patches_dir().join(folder), folder, &versions).unwrap(),
                        Vec::<String>::new()
                    );
                }
            }
        }

        mod r388_card_patch_history_b4_2 {
            use std::fs;

            use super::*;
            use crate::patches::patch::versions_at_sites;
            use crate::patches::{is_iso_date, repo_root};
            use crate::scratch::ScratchDir;

            #[test]
            fn r388_lists_every_patch_once_in_the_order_they_were_made_each_with_its_snapshot() {
                let patches = patches();
                let versions = versions(&patches);
                // Promotions only ever append (R646): assert the prefix, plus the newest patch main shipped.
                assert_eq!(
                    versions[..8],
                    strings(&[
                        "v0.1.0", "v0.1.0b", "v0.1.0c", "v0.1.0d", "v0.1.1", "v0.2.0", "v0.2.0b", "v0.2.1"
                    ])
                );
                assert!(versions.iter().any(|version| version == "v0.2.2"));
                assert_eq!(versions.iter().collect::<IndexSet<_>>().len(), versions.len());
                for patch in &patches {
                    let path = delta_path(&patch.version, &patches_dir()).unwrap();
                    assert!(path.exists(), "deltas/{}.json", patch.version);
                    assert!(is_iso_date(&patch.date), "{}", patch.version);
                    assert!(!patch.title.is_empty(), "{}", patch.version);
                    assert!(!patch.source.is_empty(), "{}", patch.version);
                    assert!(!patch.notes.is_empty(), "{}", patch.version);
                }
            }

            #[test]
            fn r388_makes_the_catalog_version_the_newest_patch_and_catalog_json_its_snapshot_apart_from_pending_fragments_r646()
             {
                let versions = versions(&patches());
                // Never a literal: `patches ship` moves the newest patch, and its pull request cannot
                // edit tests.
                assert_eq!(Some(&jackioh_cards::CATALOG_VERSION.to_string()), versions.last());
                let snapshot = snapshot(jackioh_cards::CATALOG_VERSION);
                // Pending fragments hold the catalog ahead of the snapshot on exactly their claimed
                // cards (R646).
                let claimed: IndexSet<String> = fragments()
                    .into_iter()
                    .flat_map(|named| named.fragment.cards)
                    .collect();
                let catalog = catalog();
                let reverted = revert_pending(&catalog, &snapshot, &claimed);
                assert!(
                    same_catalog(&reverted, &snapshot),
                    "catalog.json with every pending-claimed entry reverted is the newest snapshot: claim the difference with `cargo jackioh patches <version> \"<title>\"`"
                );
                if claimed.is_empty() {
                    let snapshot_ids: Vec<&String> = snapshot.keys().collect();
                    let catalog_ids: Vec<&String> = catalog.keys().collect();
                    assert_eq!(snapshot_ids, catalog_ids);
                }
            }

            #[test]
            fn r646_lists_every_shipped_patch_once_in_shipped_json_with_the_commit_that_shipped_it_and_its_snapshots_blob()
             {
                let shipped = read_shipped(&shipped_json()).unwrap();
                let shipped_versions: Vec<String> =
                    shipped.iter().map(|entry| entry.version.clone()).collect();
                assert_eq!(shipped_versions, versions(&patches()));
                assert_eq!(
                    shipped_versions.iter().collect::<IndexSet<_>>().len(),
                    shipped.len()
                );
                let mut walk = snapshots(&patches_dir()).unwrap();
                let mut blobs = SnapshotBlobs::default();
                for entry in &shipped {
                    assert!(is_hex40(&entry.commit), "{} commit", entry.version);
                    assert!(is_hex40(&entry.blob), "{} blob", entry.version);
                    // The blob is the snapshot's bytes, as its deltas rebuild them (R5268000) and git hashes
                    // them; the three snapshots formatted by hand keep their original file's blob.
                    let step = walk
                        .advance()
                        .unwrap_or_else(|| panic!("{} has no snapshot", entry.version))
                        .unwrap_or_else(|error| panic!("{}: {error:#}", entry.version));
                    let version = step.version.as_str();
                    assert_eq!(version, entry.version);
                    blobs.step(&step.delta);
                    if !HAND_FORMATTED.contains(&version) {
                        assert!(
                            blobs.holds(&entry.blob, walk.current()),
                            "{version}: its blob is not its snapshot's bytes"
                        );
                    }
                    // R1329000: and its win-rate table's, if it has one. R5289000: a table shipped
                    // before the record-per-line layout keeps the blob of its two-space form.
                    let table = win_rates_path(&entry.version, &patches_dir()).unwrap();
                    match &entry.win_rates_blob {
                        Some(blob) => assert!(
                            crate::patches::patches_io::table_blobs(&fs::read_to_string(&table).unwrap())
                                .contains(blob),
                            "win_rates/{}.json",
                            entry.version
                        ),
                        None => assert!(!table.exists(), "win_rates/{}.json", entry.version),
                    }
                    // R2173000: and its lists', on a version that kept them. R5558000: a file given its
                    // simple list keeps the blob of the two lists alone.
                    let lists = crate::card_lists::lists_path(&entry.version, &patches_dir()).unwrap();
                    match &entry.card_metrics_blob {
                        Some(blob) => {
                            let text = fs::read_to_string(&lists).unwrap();
                            let shipped = crate::card_lists::shipped_form(&text).unwrap();
                            assert!(
                                crate::patches::patches_io::table_blobs(&text).contains(blob)
                                    || crate::patches::patches_io::table_blobs(&shipped).contains(blob),
                                "card_metrics/{}.json",
                                entry.version
                            );
                        }
                        None => assert!(!lists.exists(), "card_metrics/{}.json", entry.version),
                    }
                    let records =
                        crate::patches::patches_io::records_path(&entry.version, &patches_dir()).unwrap();
                    match &entry.records_blob {
                        Some(blob) => assert!(
                            crate::patches::patches_io::table_blobs(&fs::read_to_string(&records).unwrap())
                                .contains(blob),
                            "records/{}.json",
                            entry.version
                        ),
                        None => assert!(!records.exists(), "records/{}.json", entry.version),
                    }
                }
                // The blobs hashed the kept text, which a fault in the fold would set apart from the fold.
                assert_eq!(blobs.text.text(walk.current()), snapshot_text(walk.current()));
            }

            // R5289000: a table shipped in the two-space form keeps that form's blob once laid out a row
            // per line.
            #[test]
            fn r5289000_a_table_shipped_two_space_keeps_its_blob_laid_out() {
                use crate::patches::js;
                use crate::patches::patches_io::table_blobs;
                let table = |wins: i32| jackioh_engine::WinRateTable {
                    patch: "v1".to_string(),
                    cards: vec![
                        jackioh_engine::WinRateRow {
                            id: "aaa".to_string(),
                            wins,
                            games: 40,
                        },
                        jackioh_engine::WinRateRow {
                            id: "bbb".to_string(),
                            wins: 12,
                            games: 40,
                        },
                    ],
                    ..jackioh_engine::WinRateTable::default()
                };
                let shipped = git_blob_hash(&format!("{}\n", js::stringify_pretty(&table(30))));
                let laid = js::stringify_records(&table(30), crate::format_json::TABLE_DEPTH);
                assert_eq!(laid.lines().count(), 8, "{laid}");
                assert!(table_blobs(&laid).contains(&shipped));
                assert!(table_blobs(&laid).contains(&git_blob_hash(&laid)));
                let changed = js::stringify_records(&table(31), crate::format_json::TABLE_DEPTH);
                assert!(!table_blobs(&changed).contains(&shipped));
            }

            // The Rust binaries compile the version in from patches.json (SURFACE §11.3).
            #[test]
            fn r388_bumps_the_version_everywhere_the_string_lives_the_servers_env_example() {
                let sites = versions_at_sites(&repo_root()).unwrap();
                assert!(sites.iter().any(|site| site.file == "crates/server/.env.example"));
                for site in sites {
                    assert_eq!(
                        site.version.as_deref(),
                        Some(jackioh_cards::CATALOG_VERSION),
                        "{}",
                        site.file
                    );
                }
            }

            // The Docker image needs no start command: the server compiles the version in (SURFACE §11.3),
            // and `cargo jackioh catalog-version` prints the newest patch for the workflows that read it.
            #[test]
            fn r388_serves_the_catalog_version_from_the_patch_list_so_a_stale_dashboard_value_is_never_served()
             {
                assert_eq!(
                    crate::catalog::newest_version(&patches_json()).unwrap(),
                    jackioh_cards::CATALOG_VERSION
                );

                let temp = ScratchDir::new("catalog-version-");
                let empty = temp.path().join("patches.json");
                fs::write(&empty, "[]").unwrap();
                let refused = format!(
                    "{:#}",
                    crate::catalog::newest_version(&empty).expect_err("refused")
                );
                assert!(refused.contains("names no newest version"), "{refused}");
            }

            #[test]
            fn r388_derives_each_patchs_card_by_card_changes_and_the_per_card_index_from_the_snapshots_alone()
            {
                let patches = patches();
                // One fold of the history (#8958): `snapshot(version)` refolds it from v0.1.0 each time.
                let mut walk = snapshots(&patches_dir()).expect("crates/cards/patches");
                for patch in &patches {
                    let step = walk
                        .advance()
                        .unwrap_or_else(|| panic!("{} has no snapshot", patch.version))
                        .unwrap_or_else(|error| panic!("{}: {error:#}", patch.version));
                    assert_eq!(step.version, patch.version);
                    assert_eq!(
                        patch.changes,
                        step_changes(&step, walk.current()),
                        "{} changes",
                        patch.version
                    );
                }
                assert!(
                    walk.advance().is_none(),
                    "the fold holds a version past the last patch"
                );
                let index: IndexMap<String, Vec<String>> =
                    serde_json::from_str(&fs::read_to_string(index_json()).unwrap()).unwrap();
                assert_eq!(index, build_index(&patches));
            }

            #[test]
            fn r388_rebuilds_the_history_the_brief_checked_v0_1_0_to_v0_1_1_from_git() {
                let patches = patches();
                assert_eq!(ids_of(&patches, "v0.1.0", ChangeKind::Added).len(), 109);
                assert_eq!(changes_of(&patches, "v0.1.0").len(), 109);
                // v0.1.0b: #3, #68's name, #81 (twice), the Rush, Sheep, Felinor and Bread Tokens' Radiant
                // faces.
                assert_eq!(
                    ids_of(&patches, "v0.1.0b", ChangeKind::Changed),
                    strings(&[
                        "core-003",
                        "core-068",
                        "core-081",
                        "core-t-rush",
                        "core-t-sheep",
                        "core-t-felinor",
                        "core-t-bread"
                    ])
                );
                // v0.1.0c: #95's text; The Coin added.
                assert_eq!(
                    ids_of(&patches, "v0.1.0c", ChangeKind::Changed),
                    strings(&["core-095"])
                );
                assert_eq!(
                    ids_of(&patches, "v0.1.0c", ChangeKind::Added),
                    strings(&["core-t-coin"])
                );
                // v0.1.0d: the Radiant pass, 99 entries.
                assert_eq!(ids_of(&patches, "v0.1.0d", ChangeKind::Changed).len(), 99);
                // v0.1.1: the Ghoul Token added and 105 entries changed.
                assert_eq!(
                    ids_of(&patches, "v0.1.1", ChangeKind::Added),
                    strings(&["core-t-ghoul"])
                );
                assert_eq!(ids_of(&patches, "v0.1.1", ChangeKind::Changed).len(), 105);
                // Nothing has ever been removed.
                let removed: Vec<&PatchChange> = patches
                    .iter()
                    .flat_map(|patch| &patch.changes)
                    .filter(|change| change.kind == ChangeKind::Removed)
                    .collect();
                assert!(removed.is_empty(), "{removed:?}");
            }

            #[test]
            fn r388_records_patch_v0_2_0_the_two_new_sets_added_and_the_core_patches_of_issue_40() {
                let patches = patches();
                assert_eq!(ids_of(&patches, "v0.2.0", ChangeKind::Added).len(), 206);
                let before = snapshot("v0.1.1");
                let after = snapshot("v0.2.0");
                let cost =
                    |snapshot: &Catalog, id: &str| snapshot.get(id).and_then(|def| def.get("cost")).cloned();
                let ids: Vec<String> = [16, 17, 34, 43, 49, 65, 88]
                    .iter()
                    .map(|n| format!("core-0{n:02}"))
                    .collect();
                let costs = |snapshot: &Catalog| -> Vec<Option<Json>> {
                    ids.iter().map(|id| cost(snapshot, id)).collect()
                };
                let numbers = |list: &[i32]| -> Vec<Option<Json>> {
                    list.iter().map(|n| Some(Json::from(*n))).collect()
                };
                assert_eq!(costs(&before), numbers(&[2, 3, 3, 3, 3, 2, 3]));
                assert_eq!(costs(&after), numbers(&[3, 4, 4, 4, 4, 1, 4]));
                let changes = changes_of(&patches, "v0.2.0");
                let changed = changes
                    .iter()
                    .find(|change| change.id == "core-016")
                    .expect("core-016 changed");
                assert!(changed.fields().iter().any(|field| field == "cost"));
            }

            #[test]
            fn r388_records_patch_v0_2_3_eighteen_field_spells_animated_and_ivory_towers_text_issue_113() {
                let patches = patches();
                assert_eq!(
                    ids_of(&patches, "v0.2.2", ChangeKind::Added),
                    Vec::<String>::new()
                );
                assert_eq!(
                    ids_of(&patches, "v0.2.2", ChangeKind::Changed),
                    strings(&[
                        "core-014",
                        "core-033",
                        "core-038",
                        "core-065",
                        "core-073",
                        "classic-004",
                        "classic-007",
                        "classic-052",
                        "classic-062",
                        "classic-064",
                        "classic-087",
                        "classicplus-007",
                        "classicplus-012-5",
                        "classicplus-012-7",
                        "classicplus-031",
                        "classicplus-033",
                        "classicplus-061",
                        "classicplus-063",
                        "classicplus-070",
                        "classicplus-078",
                    ])
                );
                let after = snapshot("v0.2.2");
                let base_of = |id: &str| {
                    after
                        .get(id)
                        .and_then(|def| def.get("base"))
                        .and_then(Json::as_object)
                };
                let keyword = base_of("core-073")
                    .and_then(|face| face.get("keywords"))
                    .and_then(Json::as_array)
                    .and_then(|keywords| keywords.first())
                    .and_then(Json::as_object)
                    .and_then(|keyword| keyword.get("kind"))
                    .and_then(Json::as_str);
                assert_eq!(keyword, Some("Animated"));
                assert_eq!(
                    base_of("classicplus-033")
                        .and_then(|face| face.get("text"))
                        .and_then(Json::as_str),
                    Some("The first Unit you stack onto this is fused into it.")
                );
                // Final Gambit's follow-up gained its R216 guard: only the script's lines move.
                let changes = changes_of(&patches, "v0.2.2");
                let gambit = changes
                    .iter()
                    .find(|change| change.id == "classic-052")
                    .expect("classic-052");
                assert_eq!(
                    (gambit.kind, gambit.fields()),
                    (ChangeKind::Changed, &strings(&["loc"])[..])
                );
            }

            #[test]
            fn r388_records_patch_v0_2_4_aimed_random_casts_and_the_deft_keyword_issue_181_pending_or_shipped_r646()
             {
                // Pending until `patches ship` promotes it, then shipped: these five cards against v0.2.3's
                // snapshot.
                let five = strings(&[
                    "core-045",
                    "classic-003",
                    "classicplus-010",
                    "classicplus-038-1",
                    "classicplus-040",
                ]);
                let patches = patches();
                let shipped = versions(&patches).iter().any(|version| version == "v0.2.2b");
                let pending = fragments()
                    .into_iter()
                    .find(|named| named.fragment.version.as_deref() == Some("v0.2.2b"))
                    .map(|named| named.fragment);
                assert!(shipped || pending.is_some(), "v0.2.2b is pending or shipped");
                if !shipped {
                    assert_eq!(
                        pending.as_ref().map(|fragment| fragment.cards.clone()),
                        Some(five.clone())
                    );
                }
                let changes: Vec<PatchChange> = if shipped {
                    changes_of(&patches, "v0.2.2b")
                } else {
                    diff_catalogs(Some(&snapshot("v0.2.2")), &catalog())
                        .into_iter()
                        .filter(|change| five.contains(&change.id))
                        .collect()
                };
                assert!(changes.iter().all(|change| change.kind == ChangeKind::Changed));
                assert_eq!(
                    changes.iter().map(|change| change.id.clone()).collect::<Vec<_>>(),
                    five
                );
                assert_eq!(
                    fields_of(&changes, "core-045"),
                    strings(&[
                        "base.keywords",
                        "base.text",
                        "loc",
                        "radiant.keywords",
                        "radiant.text"
                    ])
                );
                assert_eq!(fields_of(&changes, "classic-003"), strings(&["loc"]));
                assert_eq!(fields_of(&changes, "classicplus-010"), strings(&["loc"]));
                assert_eq!(
                    fields_of(&changes, "classicplus-038-1"),
                    strings(&["base.text", "radiant.text"])
                );
                assert_eq!(
                    fields_of(&changes, "classicplus-040"),
                    strings(&["base.text", "radiant.text"])
                );
            }

            #[test]
            fn r388_records_patch_v0_2_6_book_of_wildfire_becomes_a_different_book_issue_271() {
                let patches = patches();
                assert_eq!(
                    ids_of(&patches, "v0.2.3b", ChangeKind::Added),
                    Vec::<String>::new()
                );
                assert_eq!(
                    ids_of(&patches, "v0.2.3b", ChangeKind::Removed),
                    Vec::<String>::new()
                );
                assert_eq!(
                    ids_of(&patches, "v0.2.3b", ChangeKind::Changed),
                    strings(&["classic-055"])
                );
                assert_eq!(
                    fields_of(&changes_of(&patches, "v0.2.3b"), "classic-055"),
                    strings(&["base.text", "loc", "radiant.text"])
                );
            }

            #[test]
            fn r388_records_patch_v0_2_10_classic_and_classic_balance_patch_1_issue_88() {
                // Numbered v0.2.10 (R743). Pending, the fragment claims the balance cards; shipped, `patches
                // ship` recorded the same cards. The test holds on both sides of the promotion.
                let patches = patches();
                let versions = versions(&patches);
                let fragment = fragments()
                    .into_iter()
                    .find(|named| {
                        named.fragment.version.as_deref() == Some("v0.2.5") && named.fragment.sources == "#88"
                    })
                    .map(|named| named.fragment);
                let at = versions.iter().position(|version| version == "v0.2.5");
                let before = snapshot(match at {
                    None => versions.last().expect("a newest patch"),
                    Some(at) => &versions[at - 1],
                });
                let after = if fragment.is_some() {
                    catalog()
                } else {
                    snapshot("v0.2.5")
                };
                let claimed = match &fragment {
                    Some(fragment) => fragment.cards.clone(),
                    None => ids_of(&patches, "v0.2.5", ChangeKind::Changed),
                };
                if fragment.is_none() {
                    assert_eq!(
                        ids_of(&patches, "v0.2.5", ChangeKind::Added),
                        Vec::<String>::new()
                    );
                    assert_eq!(
                        ids_of(&patches, "v0.2.5", ChangeKind::Removed),
                        Vec::<String>::new()
                    );
                }
                let changes: Vec<PatchChange> = diff_catalogs(Some(&before), &after)
                    .into_iter()
                    .filter(|change| claimed.contains(&change.id))
                    .collect();
                assert!(changes.iter().all(|change| change.kind == ChangeKind::Changed));
                assert_eq!(
                    changes.iter().map(|change| change.id.clone()).collect::<Vec<_>>(),
                    claimed
                );
                assert_eq!(claimed.len(), 62);
            }

            #[test]
            fn r388_records_patch_v0_2_5_animated_removed_from_eighteen_field_spells_issue_218() {
                // The eighteen, in catalog order.
                let unanimated = strings(&[
                    "core-014",
                    "core-033",
                    "core-038",
                    "core-065",
                    "core-073",
                    "classic-004",
                    "classic-007",
                    "classic-062",
                    "classic-064",
                    "classic-087",
                    "classicplus-007",
                    "classicplus-012-5",
                    "classicplus-012-7",
                    "classicplus-031",
                    "classicplus-061",
                    "classicplus-063",
                    "classicplus-070",
                    "classicplus-078",
                ]);
                let catalog = catalog();
                let face = catalog
                    .get("core-073")
                    .and_then(|def| def.get("base"))
                    .and_then(Json::as_object)
                    .expect("core-073");
                assert_eq!(face.get("attack"), None);
                assert_eq!(face.get("keywords"), Some(&Json::Array(Vec::new())));
                // Pending, the fragment is the patch's whole record (R646); shipped, it was promoted.
                let patches = patches();
                match fragments()
                    .into_iter()
                    .find(|named| named.fragment.version.as_deref() == Some("v0.2.3"))
                {
                    Some(named) => assert_eq!(named.fragment.cards, unanimated),
                    None => {
                        assert_eq!(
                            ids_of(&patches, "v0.2.3", ChangeKind::Added),
                            Vec::<String>::new()
                        );
                        assert_eq!(
                            ids_of(&patches, "v0.2.3", ChangeKind::Removed),
                            Vec::<String>::new()
                        );
                        assert_eq!(ids_of(&patches, "v0.2.3", ChangeKind::Changed), unanimated);
                    }
                }
            }

            #[test]
            fn r388_records_patch_v0_2_1_card_text_pass_issue_45() {
                let patches = patches();
                assert_eq!(ids_of(&patches, "v0.2.0b", ChangeKind::Added).len(), 0);
                assert_eq!(ids_of(&patches, "v0.2.0b", ChangeKind::Removed).len(), 0);
                assert_eq!(ids_of(&patches, "v0.2.0b", ChangeKind::Changed).len(), 22);
                assert!(changes_of(&patches, "v0.2.0b").iter().all(|change| {
                    change.kind == ChangeKind::Changed
                        && change
                            .fields()
                            .iter()
                            .all(|field| field == "base.text" || field == "radiant.text")
                }));
            }

            #[test]
            fn r388_records_patch_v0_2_2_small_set_of_mechanics_changes_issue_149() {
                let patches = patches();
                assert_eq!(ids_of(&patches, "v0.2.1", ChangeKind::Added).len(), 0);
                assert_eq!(ids_of(&patches, "v0.2.1", ChangeKind::Removed).len(), 0);
                assert_eq!(ids_of(&patches, "v0.2.1", ChangeKind::Changed).len(), 22);
                let changes = changes_of(&patches, "v0.2.1");
                let plague: Vec<String> = ids_of(&patches, "v0.2.1", ChangeKind::Changed)
                    .into_iter()
                    .filter(|id| fields_of(&changes, id).iter().any(|field| field == "tags"))
                    .collect();
                assert_eq!(plague.len(), 17);
                assert!(
                    plague
                        .iter()
                        .all(|id| fields_of(&changes, id) == strings(&["tags"]))
                );
                // A face counts as changed when its printed words move, even when only a param's value did.
                assert_eq!(
                    fields_of(&changes, "classic-010"),
                    strings(&["base.text", "params"])
                );
                assert_eq!(
                    fields_of(&changes, "classic-033"),
                    strings(&["base.text", "radiant.text"])
                );
                assert_eq!(
                    fields_of(&changes, "classicplus-032-3"),
                    strings(&["base.text", "refs"])
                );
                assert_eq!(
                    fields_of(&changes, "classicplus-050"),
                    strings(&["base.text", "loc", "params", "radiant.text"])
                );
                assert_eq!(
                    fields_of(&changes, "classicplus-070"),
                    strings(&["base.text", "loc", "radiant.text"])
                );
                let before = snapshot("v0.2.0b");
                let after = snapshot("v0.2.1");
                let param = |snapshot: &Catalog, id: &str, key: &str| -> Option<(Option<f64>, Option<f64>)> {
                    snapshot
                        .get(id)
                        .and_then(|def| def.get("params"))
                        .and_then(Json::as_array)?
                        .iter()
                        .filter_map(Json::as_object)
                        .find(|param| param.get("key").and_then(Json::as_str) == Some(key))
                        .map(|param| {
                            (
                                param.get("base").and_then(Json::as_f64),
                                param.get("radiant").and_then(Json::as_f64),
                            )
                        })
                };
                assert_eq!(
                    param(&before, "classic-010", "threshold"),
                    Some((Some(1.0), Some(3.0)))
                );
                assert_eq!(
                    param(&after, "classic-010", "threshold"),
                    Some((Some(2.0), Some(3.0)))
                );
                assert_eq!(
                    param(&before, "classicplus-050", "debuff"),
                    Some((Some(4.0), Some(4.0)))
                );
                assert_eq!(
                    param(&after, "classicplus-050", "debuff"),
                    Some((Some(2.0), Some(3.0)))
                );
            }

            #[test]
            fn r388_changed_fields_compares_a_faces_text_as_it_prints_its_params_filled_in() {
                let face = |threshold: i32, tail: &str| -> Object {
                    object(vec![
                        (
                            "params",
                            Json::Array(vec![Json::Object(object(vec![
                                ("key", Json::from("threshold")),
                                ("base", Json::from(threshold)),
                                ("radiant", Json::from(3)),
                            ]))]),
                        ),
                        (
                            "base",
                            Json::Object(object(vec![
                                ("keywords", Json::Array(Vec::new())),
                                (
                                    "text",
                                    Json::from(format!(
                                        "Counter a ({{threshold}}) Cost or less card. {tail}"
                                    )),
                                ),
                            ])),
                        ),
                        (
                            "radiant",
                            Json::Object(object(vec![
                                ("keywords", Json::Array(Vec::new())),
                                ("text", Json::from("No placeholder here.")),
                            ])),
                        ),
                    ])
                };
                assert_eq!(
                    changed_fields(&face(1, ""), &face(2, "")),
                    strings(&["params", "base.text"])
                );
                assert_eq!(
                    changed_fields(&face(1, "Draw 1."), &face(1, "Draw 2.")),
                    strings(&["base.text"])
                );
                assert_eq!(changed_fields(&face(1, ""), &face(1, "")), Vec::<String>::new());
            }

            #[test]
            fn r1437000_changed_fields_leaves_out_a_flavor() {
                let card = |flavor: Option<&str>, cost: i32| -> Object {
                    let mut pairs = vec![("id", Json::from("c")), ("cost", Json::from(cost))];
                    if let Some(flavor) = flavor {
                        pairs.push(("flavor", Json::from(flavor)));
                    }
                    object(pairs)
                };
                assert_eq!(
                    changed_fields(&card(None, 1), &card(Some("Fire"), 1)),
                    Vec::<String>::new()
                );
                assert_eq!(
                    changed_fields(&card(Some("Fire"), 1), &card(Some("Dark"), 1)),
                    Vec::<String>::new()
                );
                assert_eq!(
                    changed_fields(&card(Some("Fire"), 1), &card(None, 2)),
                    strings(&["cost"])
                );
            }

            #[test]
            fn r388_indexes_each_card_by_the_versions_that_added_or_changed_it() {
                let index = build_index(&patches());
                let first = |id: &str| {
                    index
                        .get(id)
                        .and_then(|versions| versions.first())
                        .map(String::as_str)
                };
                assert_eq!(first("core-t-coin"), Some("v0.1.0c"));
                assert_eq!(first("core-t-ghoul"), Some("v0.1.1"));
                assert_eq!(first("classic-001"), Some("v0.2.0"));
                assert!(
                    index
                        .get("core-016")
                        .is_some_and(|versions| versions.iter().any(|v| v == "v0.2.0"))
                );
                // Every catalog entry was added by some patch or is claimed by a pending fragment (R646).
                let claimed: IndexSet<String> = fragments()
                    .into_iter()
                    .flat_map(|named| named.fragment.cards)
                    .collect();
                let catalog = catalog();
                let unindexed: Vec<&String> = catalog
                    .keys()
                    .filter(|id| !index.contains_key(*id) && !claimed.contains(*id))
                    .collect();
                assert!(unindexed.is_empty(), "{unindexed:?}");
            }
        }

        // R743: the card patches are numbered in order, a normal patch taking the next number and a micro
        // the next letter. Commit messages keep the names they were written with.
        mod r743_the_card_patches_numbered_in_order_issue_290 {
            use super::*;

            const RENAMED: &[(&str, &str, &str, &str)] = &[
                (
                    "v0.2.0b",
                    "v0.2.4",
                    "9dcb65e481717a49bfc750b58ea67a11a1852f39",
                    "#45",
                ),
                (
                    "v0.2.1",
                    "v0.2.5",
                    "9e030abd6e3f846fde1f3e5003518d76ad512043",
                    "#149",
                ),
                (
                    "v0.2.2",
                    "v0.2.10",
                    "d26ab17eb8515eb35b9c3ca214c3343cb4fb1a8d",
                    "Issue #113",
                ),
                (
                    "v0.2.2b",
                    "v0.2.11",
                    "7f3458e41b6c54bf5d35e52f45c4b5c124c3844d",
                    "#181, #206",
                ),
                (
                    "v0.2.3",
                    "v0.2.12",
                    "1be5a28e08c3b6ef94b95b3845c908adaa86d14e",
                    "Issue #218",
                ),
                (
                    "v0.2.3b",
                    "v0.2.13",
                    "b26b1b9dde3f723528e60739caf5aee359a16c20",
                    "#271",
                ),
                (
                    "v0.2.3c",
                    "v0.2.14",
                    "533b4e2db58eaae47b0edd0eee6da6d7e12439f3",
                    "#126",
                ),
                (
                    "v0.2.3d",
                    "v0.2.14b",
                    "80e7960ccaef1a8c0bb5c463eadacd8fd402d858",
                    "#260",
                ),
                (
                    "v0.2.3e",
                    "v0.2.16",
                    "509e9a302ab71542a4e141fe7231c9743722bdba",
                    "#170",
                ),
                (
                    "v0.2.3f",
                    "v0.2.16b",
                    "16724d26939a1a03779523f11461b41c57871ccb",
                    "#323",
                ),
                (
                    "v0.2.4",
                    "v0.2.17",
                    "97a00bd613bd3adfaafdc4d1580f5d895d2b5e22",
                    "#44",
                ),
            ];

            fn names_a_retired_number(text: &str) -> bool {
                const TAILS: &[&str] = &[
                    "10b", "10", "11b", "11", "12b", "12", "13b", "13", "14b", "14", "16b", "16", "17",
                ];
                let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
                text.match_indices("v0.2.").any(|(at, prefix)| {
                    let rest = &text[at + prefix.len()..];
                    !word(text[..at].chars().next_back())
                        && TAILS
                            .iter()
                            .any(|tail| rest.starts_with(tail) && !word(rest[tail.len()..].chars().next()))
                })
            }

            fn patch<'a>(patches: &'a [PatchEntry], version: &str) -> Option<&'a PatchEntry> {
                patches.iter().find(|patch| patch.version == version)
            }

            #[test]
            fn r743_lists_every_card_patch_after_v0_2_0_under_the_next_number_or_the_next_letter_for_a_micro_patch()
             {
                let versions = versions(&patches());
                assert_eq!(
                    versions[..17],
                    strings(&[
                        "v0.1.0", "v0.1.0b", "v0.1.0c", "v0.1.0d", "v0.1.1", "v0.2.0", "v0.2.0b", "v0.2.1",
                        "v0.2.2", "v0.2.2b", "v0.2.3", "v0.2.3b", "v0.2.3c", "v0.2.3d", "v0.2.3e", "v0.2.3f",
                        "v0.2.4",
                    ])
                );
                let renamed: Vec<String> = RENAMED
                    .iter()
                    .map(|(version, ..)| (*version).to_string())
                    .collect();
                assert_eq!(versions[6..17], renamed[..]);
            }

            #[test]
            fn r743_keeps_each_renamed_patchs_shipping_commit_source_and_snapshot_and_no_old_name_anywhere_in_the_history()
             {
                let patches = patches();
                let versions = versions(&patches);
                let shipped = read_shipped(&shipped_json()).unwrap();
                for (version, was, commit, source) in RENAMED {
                    assert_eq!(
                        shipped
                            .iter()
                            .find(|entry| entry.version == *version)
                            .map(|entry| entry.commit.as_str()),
                        Some(*commit),
                        "{version}"
                    );
                    assert_eq!(
                        patch(&patches, version).map(|patch| patch.source.as_str()),
                        Some(*source),
                        "{version}"
                    );
                    if let Some(commits) = patch(&patches, version).and_then(|patch| patch.commits.clone()) {
                        assert_eq!(commits, strings(&[*commit]), "{version}");
                    }
                    // The old name has no snapshot, unless a later patch has taken it (v0.2.4, v0.2.5).
                    if !versions.iter().any(|each| each == was) {
                        assert!(
                            !delta_path(was, &patches_dir()).unwrap().exists(),
                            "deltas/{was}.json"
                        );
                    }
                }
                for (version, ..) in RENAMED {
                    let patch = patch(&patches, version);
                    let text = format!(
                        "{} {}",
                        patch.map_or("", |patch| patch.title.as_str()),
                        patch.map_or("", |patch| patch.notes.as_str())
                    );
                    assert!(!names_a_retired_number(&text), "{version}: {text}");
                }
            }

            #[test]
            fn r743_titles_each_renamed_normal_patch_with_its_new_number() {
                let patches = patches();
                let title_of = |version: &str| patch(&patches, version).map(|patch| patch.title.clone());
                let title = |text: &str| Some(text.to_string());
                assert_eq!(title_of("v0.2.0b"), title("Patch v0.2.1: card text pass"));
                assert_eq!(
                    title_of("v0.2.2"),
                    title("Patch v0.2.3: Animated pass on Field Spells, Ivory Tower fuses")
                );
                assert_eq!(
                    title_of("v0.2.2b"),
                    title("Patch v0.2.4: aimed random casts and the Deft keyword")
                );
                assert_eq!(
                    title_of("v0.2.3"),
                    title("Patch v0.2.5: undo the v0.2.3 animated additions")
                );
                assert_eq!(title_of("v0.2.3c"), title("Patch v0.2.7: More card patches"));
                assert_eq!(title_of("v0.2.3e"), title("Patch v0.2.8: Easter egg, Glitch"));
                assert_eq!(title_of("v0.2.4"), title("Patch v0.2.9: rarity pass"));
                // The two whose titles named no number keep them, and the micro patches keep their Y (R650).
                assert_eq!(title_of("v0.2.1"), title("Small set of mechanics changes"));
                assert_eq!(
                    title_of("v0.2.3b"),
                    title("Book of Wildfire becomes a different Book at the end of your turn")
                );
                assert_eq!(
                    title_of("v0.2.3d"),
                    title("Patch v0.2.Y: the yellow condition glow for ten Core cards")
                );
                assert_eq!(title_of("v0.2.3f"), title("Patch v0.2.Y: Buff Gary the Gambler"));
            }

            #[test]
            fn r743_has_issue_170s_glitch_shipped_as_v0_2_16_as_v0_2_8_the_patch_that_added_the_token() {
                let patches = patches();
                assert_eq!(
                    ids_of(&patches, "v0.2.3e", ChangeKind::Added),
                    strings(&["classic-t-glitch"])
                );
                assert_eq!(
                    build_index(&patches)
                        .get("classic-t-glitch")
                        .and_then(|versions| versions.first())
                        .map(String::as_str),
                    Some("v0.2.3e")
                );
            }
        }

        // R3471000, superseded by R3631000: the micro it named past `z`, v0.5.13, and the seven after it took
        // R3631000's letters in the v0.5.13 retcon (R3631001): v0.5.12z is followed by v0.5.12aa … v0.5.12ah.
        mod r3471000_r3631001_the_shipped_history {
            use super::*;
            use crate::classify::Tier;

            #[test]
            fn r3471000_r3631001_the_micros_after_v0_5_12z_take_two_letters() {
                let patches = patches();
                let at = patches
                    .iter()
                    .position(|patch| patch.version == "v0.5.12z")
                    .expect("v0.5.12z shipped");
                let next: Vec<(&str, Option<Tier>)> = patches[at + 1..at + 9]
                    .iter()
                    .map(|patch| (patch.version.as_str(), patch.tier))
                    .collect();
                let micro = Some(Tier::Micro);
                assert_eq!(
                    next,
                    [
                        ("v0.5.12aa", micro),
                        ("v0.5.12ab", micro),
                        ("v0.5.12ac", micro),
                        ("v0.5.12ad", micro),
                        ("v0.5.12ae", micro),
                        ("v0.5.12af", micro),
                        ("v0.5.12ag", micro),
                        ("v0.5.12ah", micro),
                    ]
                );
            }
        }

        // R375: the versions before v0.2.0, their order and the cards they hold.
        mod r375_issue_39s_versions_of_the_patch_history {
            use super::*;

            #[test]
            fn r375_keeps_v0_1_0_v0_1_0b_v0_1_0c_v0_1_0d_and_v0_1_1_in_that_order_before_v0_2_0() {
                let versions = versions(&patches());
                let cut = versions
                    .iter()
                    .position(|version| version == "v0.2.0")
                    .expect("v0.2.0");
                assert_eq!(
                    versions[..cut],
                    strings(&["v0.1.0", "v0.1.0b", "v0.1.0c", "v0.1.0d", "v0.1.1"])
                );
            }

            #[test]
            fn r375_has_v0_1_0_as_100_cards_and_9_tokens_and_the_coin_first_in_v0_1_0c() {
                let first = snapshot("v0.1.0");
                let is_token = |def: &Object| {
                    def.get("token") == Some(&Json::Bool(true))
                        || def
                            .get("tags")
                            .and_then(Json::as_array)
                            .is_some_and(|tags| tags.iter().any(|tag| tag.as_str() == Some("Token")))
                };
                let tokens = first.values().filter(|def| is_token(def)).count();
                assert_eq!(first.len() - tokens, 100);
                assert_eq!(tokens, 9);
                assert!(!snapshot("v0.1.0").contains_key("core-t-coin"));
                assert!(snapshot("v0.1.0c").contains_key("core-t-coin"));
            }
        }

        // R724001: every shipped patch carries the note the Patch notes page shows.
        mod r724001_the_shipped_history_s_player_notes {
            use super::*;

            #[test]
            fn r724001_every_shipped_patch_carries_a_player_note_players_can_read() {
                let text = std::fs::read_to_string(patches_json()).expect("patches.json");
                assert_eq!(
                    crate::patches::js::stringify_records(&patches(), crate::format_json::PATCHES_DEPTH),
                    text
                );
                for patch in patches() {
                    let Some(note) = &patch.player else {
                        panic!("{} has no player note", patch.version);
                    };
                    assert_eq!(
                        player_note_problems(note),
                        Vec::<String>::new(),
                        "{}",
                        patch.version
                    );
                    assert!(
                        !note.title.contains(&patch.version),
                        "{}: {}",
                        patch.version,
                        note.title
                    );
                }
            }
        }
    }

    /// R767000: every older shipped version is carried, whole, for the replays of games played on it.
    mod r767000_carried {
        use super::super::js::{self, Object};
        use super::super::patches_io::{Catalog, snapshot_text, snapshots, write_snapshot};
        use super::super::{
            KeptDefs, carried_beside, carried_problems, carried_table_problem, check_carried,
            check_kept_keys, kept_key_problems, patch_paths, repo_root,
        };

        fn pick(ids: &[&str]) -> jackioh_engine::CardDefs {
            ids.iter()
                .map(|id| ((*id).to_string(), jackioh_cards::CATALOG[*id].clone()))
                .collect()
        }

        /// `defs` as the walk keeps them.
        fn kept(defs: &jackioh_engine::CardDefs) -> KeptDefs {
            let mut kept = KeptDefs::default();
            for (id, def) in defs {
                kept.insert(id, def.clone());
            }
            kept
        }

        #[test]
        fn r767000_the_kept_definitions_equal_the_whole_snapshot_parsed() {
            let entry = |id: &str| -> (String, Object) {
                let text = js::stringify(&jackioh_cards::CATALOG[id]);
                (id.to_string(), serde_json::from_str(&text).unwrap())
            };
            let first: Catalog = ["core-001", "core-003", "core-004"]
                .map(entry)
                .into_iter()
                .collect();
            // core-002 goes between, core-003 moves, core-004 goes and core-005 comes.
            let mut second: Catalog = ["core-001", "core-002", "core-003", "core-005"]
                .map(entry)
                .into_iter()
                .collect();
            second["core-003"].insert("name".to_string(), "Old name".into());
            // core-001's keys in another order, which the typed definition does not keep.
            let mut third = second.clone();
            third["core-001"].reverse();
            let history = [first, second, third.clone(), third];

            let temp = crate::scratch::ScratchDir::new("jackioh-carried-kept-");
            let dir = temp.path();
            let entries: Vec<String> = (1..=history.len())
                .map(|n| {
                    format!(
                        "{{\"version\":\"v{n}\",\"date\":\"2026-12-24\",\"title\":\"t\",\"source\":\"s\",\"notes\":\"n\"}}"
                    )
                })
                .collect();
            std::fs::write(dir.join("patches.json"), format!("[{}]", entries.join(","))).unwrap();
            for (at, snapshot) in history.iter().enumerate() {
                let previous = at.checked_sub(1).map(|before| &history[before]);
                write_snapshot(&format!("v{}", at + 1), dir, previous, snapshot).unwrap();
            }

            let mut walk = snapshots(dir).unwrap();
            let mut snapshot = KeptDefs::default();
            for expected in &history {
                let step = walk.advance().unwrap().unwrap();
                snapshot.apply(&step.delta, walk.current()).unwrap();
                let whole: jackioh_engine::CardDefs = serde_json::from_str(&snapshot_text(expected)).unwrap();
                assert_eq!(
                    snapshot.defs.iter().collect::<Vec<_>>(),
                    whole.iter().collect::<Vec<_>>(),
                    "{}",
                    step.version
                );
                assert_eq!(snapshot.written.len(), whole.len(), "{}", step.version);
                for (id, def) in &whole {
                    assert_eq!(snapshot.written[id], js::stringify(def), "{} {id}", step.version);
                }
            }
        }

        #[test]
        fn r767000_every_shipped_version_but_the_newest_is_carried_with_every_script() {
            let problems = check_carried(&patch_paths(&repo_root())).expect("the patch history reads");
            assert!(problems.is_empty(), "{problems:#?}");
        }

        #[test]
        fn r4779000_every_kept_key_names_a_shipped_version_or_a_fragment() {
            let problems = check_kept_keys(&patch_paths(&repo_root())).expect("the patch history reads");
            assert!(problems.is_empty(), "{problems:#?}");
        }

        #[test]
        fn r4779000_names_a_kept_key_that_names_no_shipped_version_nor_fragment() {
            let rows = [
                ("a", "v1"),
                ("b", "fragment:waiting"),
                ("c", "fragment:gone"),
                ("d", "fragment:typo"),
                ("e", "v9"),
            ];
            use super::strings;
            let problems = kept_key_problems(
                &rows,
                &strings(&["v1", "v2"]),
                &strings(&["waiting"]),
                &strings(&["gone"]),
            );
            assert_eq!(problems.len(), 2, "{problems:#?}");
            assert!(
                problems[0].contains("\"d\"") && problems[0].contains("fragment:typo"),
                "{problems:#?}"
            );
            assert!(
                problems[1].contains("\"e\"") && problems[1].contains("\"v9\""),
                "{problems:#?}"
            );
        }

        #[test]
        fn r767000_names_an_uncarried_version_a_card_carried_otherwise_out_of_order_or_without_a_script() {
            let snapshot = pick(&["core-001", "core-002", "core-003"]);
            let named = |carried: Option<&jackioh_engine::CardDefs>, has_script: fn(&str) -> bool| {
                carried_problems(
                    "v-old",
                    &kept(&snapshot),
                    &jackioh_engine::CardDefs::new(),
                    carried,
                    has_script,
                )
            };
            assert!(named(Some(&snapshot), |_| true).is_empty());

            let none = named(None, |_| true);
            assert_eq!(none.len(), 1);
            assert!(none[0].contains("v-old is shipped but not carried"), "{none:?}");

            let fewer = named(Some(&pick(&["core-001", "core-002"])), |_| true);
            assert!(
                fewer
                    .iter()
                    .any(|problem| problem.contains("\"core-003\" is in its snapshot but not carried")),
                "{fewer:?}"
            );

            let more = named(
                Some(&pick(&["core-001", "core-002", "core-003", "core-004"])),
                |_| true,
            );
            assert!(
                more.iter()
                    .any(|problem| problem.contains("\"core-004\" is carried but not in its snapshot")),
                "{more:?}"
            );

            let swapped = named(Some(&pick(&["core-002", "core-001", "core-003"])), |_| true);
            assert!(
                swapped.iter().any(|problem| problem.contains("another order")),
                "{swapped:?}"
            );

            let mut changed = snapshot.clone();
            if let Some(def) = changed.get_mut("core-002") {
                def.name.push_str(" (old)");
            }
            let differs = named(Some(&changed), |_| true);
            assert_eq!(differs.len(), 1, "{differs:?}");
            assert!(
                differs[0].contains("\"core-002\" is carried unlike its snapshot"),
                "{differs:?}"
            );

            let scriptless = named(Some(&snapshot), |id| id != "core-003");
            assert_eq!(scriptless.len(), 1, "{scriptless:?}");
            assert!(
                scriptless[0].contains("\"core-003\" has no script on it"),
                "{scriptless:?}"
            );

            // `grants` in another order is equal by `==` and unlike by its bytes.
            let mut granting = snapshot.clone();
            granting["core-002"].base.grants = Some(
                [("a", "one"), ("b", "two")]
                    .map(|(key, text)| (key.to_string(), text.to_string()))
                    .into_iter()
                    .collect(),
            );
            let mut reordered = granting.clone();
            if let Some(grants) = &mut reordered["core-002"].base.grants {
                grants.reverse();
            }
            assert_eq!(granting, reordered);
            let differs = carried_problems(
                "v-old",
                &kept(&granting),
                &jackioh_engine::CardDefs::new(),
                Some(&reordered),
                |_| true,
            );
            assert_eq!(differs.len(), 1, "{differs:?}");
            assert!(
                differs[0].contains("\"core-002\" is carried unlike its snapshot"),
                "{differs:?}"
            );
        }

        #[test]
        fn r5575000_a_card_carried_beside_its_snapshot_passes_only_when_its_cards_refs_name_it() {
            // FvH #178 makes a token of Infinite Assault, a single-player set no snapshot holds (R1420).
            let snapshot = pick(&["felinorsvshumans-178"]);
            let mut beside = carried_beside(&snapshot);
            // R8363004: a held single-player set's cards, and those they name, are carried whatever the snapshot's name.
            let held = carried_beside(&jackioh_engine::CardDefs::new());
            assert!(!held.is_empty() && held.keys().all(|id| beside.contains_key(id)));
            beside.retain(|id, _| !held.contains_key(id));
            assert_eq!(
                beside.keys().collect::<Vec<_>>(),
                ["infiniteassault-041-1"],
                "{beside:?}"
            );
            let whole = pick(&["felinorsvshumans-178", "infiniteassault-041-1"]);
            let problems = carried_problems("v-old", &kept(&snapshot), &beside, Some(&whole), |_| true);
            assert!(problems.is_empty(), "{problems:?}");

            let lacking = carried_problems("v-old", &kept(&snapshot), &beside, Some(&snapshot), |_| true);
            assert_eq!(lacking.len(), 1, "{lacking:?}");
            assert!(
                lacking[0].contains("\"infiniteassault-041-1\", which its cards' refs name, is not carried")
                    && lacking[0].contains("R5575000"),
                "{lacking:?}"
            );

            let mut changed = whole.clone();
            if let Some(def) = changed.get_mut("infiniteassault-041-1") {
                def.name.push_str(" (old)");
            }
            let differs = carried_problems("v-old", &kept(&snapshot), &beside, Some(&changed), |_| true);
            assert_eq!(differs.len(), 1, "{differs:?}");
            assert!(
                differs[0]
                    .contains("\"infiniteassault-041-1\" is carried beside its snapshot unlike the build's"),
                "{differs:?}"
            );

            let unnamed = carried_problems(
                "v-old",
                &kept(&snapshot),
                &jackioh_engine::CardDefs::new(),
                Some(&whole),
                |_| true,
            );
            assert_eq!(unnamed.len(), 1, "{unnamed:?}");
            assert!(
                unnamed[0].contains("\"infiniteassault-041-1\" is carried but not in its snapshot"),
                "{unnamed:?}"
            );
        }

        #[test]
        fn r1329000_names_a_carried_version_whose_table_is_not_the_one_it_shipped_with() {
            use jackioh_engine::{WinRateRow, WinRateSource, WinRateTable};
            let empty = WinRateTable::default();
            let rows = |patch: &str, source: WinRateSource| WinRateTable {
                patch: patch.to_string(),
                source,
                cards: vec![WinRateRow {
                    id: "core-001".to_string(),
                    wins: 30,
                    games: 40,
                }],
            };
            assert_eq!(carried_table_problem("v-old", &empty, &empty), None);
            // Rows compare alone: `patch` and `source` are labels.
            assert_eq!(
                carried_table_problem(
                    "v-old",
                    &rows("v-old", WinRateSource::Provisional),
                    &rows("v-new", WinRateSource::Live)
                ),
                None
            );
            let unlike = Some(
                "v-old: its win-rate table is carried unlike patches/win_rates/v-old.json (no rows when there is no file) (R1329000)"
                    .to_string(),
            );
            let filled = rows("v-old", WinRateSource::Provisional);
            assert_eq!(carried_table_problem("v-old", &empty, &filled), unlike);
            assert_eq!(carried_table_problem("v-old", &filled, &empty), unlike);
        }
    }

    mod usage_lists_every_command {
        use std::path::Path;

        use crate::patches::{USAGE, main};

        /// A `patches <word>` form of `USAGE`: the word after `patches `, when it is a command.
        fn is_command_word(token: &str) -> bool {
            !token.is_empty()
                && token
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        }

        /// The command words of `USAGE`'s `patches <word>` forms, leaving out the title form.
        fn usage_commands() -> Vec<String> {
            let mut commands = Vec::new();
            for segment in USAGE.split('|') {
                let text = segment.trim().strip_prefix("usage: ").unwrap_or(segment.trim());
                let Some(forms) = text.strip_prefix("patches ") else {
                    continue;
                };
                let word = forms.split_whitespace().next().unwrap_or_default();
                if is_command_word(word) {
                    commands.push(word.to_string());
                }
            }
            commands.sort();
            commands.dedup();
            commands
        }

        /// The words of the dispatcher's `command == Some("…")` arms, read off this file (#8494).
        fn dispatched_commands() -> Vec<String> {
            let source = include_str!("patches.rs");
            let start = source.find("fn main(repo_root").expect("the dispatcher moved");
            let end = source.find("pub struct Args").expect("Args moved");
            let needle = "command == Some(\"";
            let mut commands = Vec::new();
            let mut rest = &source[start..end];
            while let Some(at) = rest.find(needle) {
                let after = &rest[at + needle.len()..];
                let word: String = after.chars().take_while(|c| *c != '"').collect();
                commands.push(word.clone());
                rest = &after[word.len()..];
            }
            commands.sort();
            commands.dedup();
            commands
        }

        #[test]
        fn usage_names_every_dispatched_command() {
            let dispatched = dispatched_commands();
            assert!(
                !dispatched.is_empty(),
                "no dispatched commands read off patches.rs; the slice moved"
            );
            let usage = usage_commands();
            for command in &dispatched {
                assert!(
                    usage.contains(command),
                    "USAGE names no `patches {command}` for a form `main` dispatches"
                );
            }
            for command in &usage {
                assert!(
                    dispatched.contains(command),
                    "USAGE lists `patches {command}`, which `main` does not dispatch"
                );
            }
        }

        #[test]
        fn bare_call_prints_usage() {
            let error = main(Path::new("."), &[]).expect_err("bare `patches` wrote a fragment");
            assert_eq!(error.to_string(), USAGE);
        }
    }
}
