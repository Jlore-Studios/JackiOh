//! `cli/seed_catalog.rs` (`seed-catalog`), in two halves.
//!
//! The first (every `cargo test`): `read_catalog` against the file it actually has to read. The catalog
//! (`crates/cards/catalog.json`) is a record keyed by card id, the `CardDefs` shape the API parses.
//!
//! The second (`test:db` only: it runs when `DATABASE_URL` is set): `seed_catalog` writes the real catalog
//! into `public.cards`, where every migration's constraints apply. `cards_tags_check` (0002) admits each
//! later tag from the migration that adds it, 'Jlockeed' (R278, #13 and #14) from 0010, Book, Pancake
//! and AI (B2.4) from 0015, #3038's Starship (R3038000) from 0083, #3535's nine Stinkyscape+ tags
//! (R3535002) from 0088, #4577's nine Infinite Assault tags (R4577001) from 0099 and #5235's three Felinors
//! vs Humans tags (R5235002) from 0102 among them. The seed
//! runs in one
//! transaction, so one such row fails the whole catalog. The first half compares the tags with the
//! migrations' text; the second checks that the database accepts them. Both count the catalog of the
//! sets that ship (`SHIPPED_SETS`), so they hold before and after the patches that ship the Meditative,
//! Meditative+ and Stinkyscape sets (R1420).

use std::path::{Path, PathBuf};

use indexmap::{IndexMap, IndexSet};
use serde_json::{Value, json};

use jackioh_engine::{SHIPPED_SETS, SetName, Tag, set_ships};
use jackioh_server::cli::seed_catalog::read_catalog;

const REAL_CATALOG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../cards/catalog.json");

/// R1178000, R1857000: a tag only a held set's cards carry (Meditative+'s Potion, #1187's 0043; the
/// Stinkyscape set's four, #1884's 0065) waits for that set's release migration: until the set ships the
/// latest check need not admit it and only that set's entries may carry it; once it ships the check must.
const AWAITING_RELEASE: &[(Tag, SetName)] = &[
    (Tag::Potion, SetName::MeditativePlus),
    (Tag::DroneCore, SetName::Stinkyscape),
    (Tag::Weapon, SetName::Stinkyscape),
    (Tag::WarDoctrine, SetName::Stinkyscape),
    (Tag::Swarm, SetName::Stinkyscape),
];

/// R1178000: the held set `tag` waits for (`AWAITING_RELEASE`), while that set has not shipped.
fn awaits_release(tag: &str) -> Option<SetName> {
    AWAITING_RELEASE
        .iter()
        .find(|(waiting, set)| waiting.as_str() == tag && !set_ships(*set))
        .map(|(_, set)| *set)
}
const MIGRATIONS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/migrations");

/// The ASCII whitespace JS's `\s` matches in the migrations' text, skipped from `at`; how many.
fn skip_space(bytes: &[u8], at: &mut usize) -> usize {
    let start = *at;
    while *at < bytes.len() && bytes[*at].is_ascii_whitespace() {
        *at += 1;
    }
    *at - start
}

/// One match of `/constraint\s+cards_tags_check\s+check\s*\(([\s\S]*?)\]::text\[\]/i` starting
/// at `start` in the lower-cased text: the captured body's range and the match's end.
fn tag_check_at(lower: &str, start: usize) -> Option<(usize, usize, usize)> {
    let bytes = lower.as_bytes();
    let mut at = start + "constraint".len();
    if skip_space(bytes, &mut at) == 0 || !lower[at..].starts_with("cards_tags_check") {
        return None;
    }
    at += "cards_tags_check".len();
    if skip_space(bytes, &mut at) == 0 || !lower[at..].starts_with("check") {
        return None;
    }
    at += "check".len();
    skip_space(bytes, &mut at);
    if !lower[at..].starts_with('(') {
        return None;
    }
    at += 1;
    let close = lower[at..].find("]::text[]")?;
    Some((at, at + close, at + close + "]::text[]".len()))
}

/// Every `cards_tags_check` body one migration holds, in order.
fn tag_check_bodies(sql: &str) -> Vec<String> {
    // ASCII lower-casing keeps every byte offset, so a range found in `lower` cuts `sql` too.
    let lower = sql.to_ascii_lowercase();
    let mut bodies = Vec::new();
    let mut from = 0;
    while let Some(offset) = lower[from..].find("constraint") {
        let start = from + offset;
        match tag_check_at(&lower, start) {
            Some((body_start, body_end, end)) => {
                bodies.push(sql[body_start..body_end].to_owned());
                from = end;
            }
            None => from = start + 1,
        }
    }
    bodies
}

/// `body` with every SQL line comment dropped.
fn without_line_comments(body: &str) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some(at) = rest.find("--") {
        out.push_str(&rest[..at]);
        let comment = &rest[at..];
        rest = match comment.find('\n') {
            Some(newline) => &comment[newline..],
            None => "",
        };
    }
    out.push_str(rest);
    out
}

/// Every single-quoted string in `body`.
fn quoted_strings(body: &str) -> Vec<String> {
    let mut strings = Vec::new();
    let mut rest = body;
    while let Some(open) = rest.find('\'') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('\'') else { break };
        strings.push(after[..close].to_owned());
        rest = &after[close + 1..];
    }
    strings
}

/// The tags `public.cards.cards_tags_check` admits once every migration has run: the array in the
/// last migration, in apply order, that adds the check.
fn admitted_tags() -> (String, Vec<String>) {
    let mut files: Vec<String> = std::fs::read_dir(MIGRATIONS)
        .expect("the migrations directory")
        .filter_map(|entry| entry.ok().and_then(|entry| entry.file_name().into_string().ok()))
        .filter(|name| name.ends_with(".sql"))
        .collect();
    files.sort();
    let mut found: Option<(String, Vec<String>)> = None;
    for file in files {
        let sql = std::fs::read_to_string(Path::new(MIGRATIONS).join(&file)).expect("a migration reads");
        for body in tag_check_bodies(&sql) {
            found = Some((file.clone(), quoted_strings(&without_line_comments(&body))));
        }
    }
    found.unwrap_or_else(|| panic!("no migration in {MIGRATIONS} adds cards_tags_check"))
}

/// A card that satisfies the M4-T1 subset `is_entry` checks.
fn card(id: &str) -> Value {
    let index: String = id
        .chars()
        .rev()
        .take(3)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    json!({
        "id": id,
        "index": index,
        "name": format!("Card {id}"),
        "set": "Core",
        "type": "Unit",
        "tags": ["Human"],
        "rarity": "Common",
        "token": false,
        "cost": 2
    })
}

/// A fresh `catalog.json` in its own temporary directory, holding `contents`.
fn file_holding(contents: &Value) -> String {
    let dir: PathBuf = std::env::temp_dir().join(format!("jackioh-catalog-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("a temporary directory");
    let path = dir.join("catalog.json");
    std::fs::write(&path, serde_json::to_string(contents).expect("JSON")).expect("the file is written");
    path.to_string_lossy().into_owned()
}

async fn refusal(path: &str) -> String {
    read_catalog(path)
        .await
        .expect_err("the file is refused")
        .to_string()
}

mod read_catalog_ {
    use super::*;

    #[tokio::test]
    async fn reads_the_real_catalog_json_every_entry_cards_and_tokens_of_every_set_that_ships() {
        let mut raw: IndexMap<String, Value> =
            serde_json::from_str(&std::fs::read_to_string(REAL_CATALOG).expect("the real catalog reads"))
                .expect("the real catalog is a record");
        // R1420: a set that has not shipped is not seeded.
        raw.retain(|_, entry| {
            serde_json::from_value::<jackioh_engine::SetName>(entry["set"].clone())
                .map_or(true, jackioh_engine::set_ships)
        });
        let entries = read_catalog(REAL_CATALOG)
            .await
            .expect("the real catalog is read");
        assert_eq!(entries.len(), raw.len());
        assert_eq!(
            entries.iter().filter(|entry| entry.token).count(),
            raw.values().filter(|entry| entry["token"] == json!(true)).count()
        );
        assert!(entries.iter().any(|entry| entry.id == "core-001"));
        let sets: Vec<String> = entries
            .iter()
            .map(|entry| entry.set.clone())
            .collect::<IndexSet<_>>()
            .into_iter()
            .collect();
        // R1420: the sets that ship, in catalog order, each held set from the patch that ships it
        // (Meditative+ R1178000, Stinkyscape #1884, R1857000).
        assert_eq!(
            sets,
            SHIPPED_SETS
                .iter()
                .map(|set| set.as_str().to_owned())
                .collect::<Vec<_>>()
        );
    }

    #[tokio::test]
    async fn accepts_a_bare_array_and_a_cards_wrapper_too() {
        let bare = read_catalog(&file_holding(&json!([card("core-001")])))
            .await
            .expect("a bare array is read");
        assert_eq!(bare.len(), 1);
        let wrapped = read_catalog(&file_holding(&json!({ "cards": [card("core-001")] })))
            .await
            .expect("a { cards } wrapper is read");
        assert_eq!(wrapped.len(), 1);
    }

    #[tokio::test]
    async fn accepts_a_record_keyed_by_card_id() {
        let entries = read_catalog(&file_holding(&json!({ "core-001": card("core-001") })))
            .await
            .expect("a record keyed by id is read");
        assert_eq!(
            entries.iter().map(|entry| entry.id.clone()).collect::<Vec<_>>(),
            vec!["core-001"]
        );
    }

    /// `seed_catalog` inserts `card.id`, so a key that disagrees would seed the wrong row.
    #[tokio::test]
    async fn refuses_a_record_whose_key_disagrees_with_the_entry_s_own_id() {
        let path = file_holding(&json!({ "core-002": card("core-001") }));
        assert!(
            refusal(&path)
                .await
                .contains("keyed \"core-002\" carries id \"core-001\"")
        );
    }

    #[tokio::test]
    async fn still_refuses_a_shape_that_is_none_of_the_three() {
        assert!(
            refusal(&file_holding(&json!({})))
                .await
                .contains("expected an array of cards")
        );
        assert!(
            refusal(&file_holding(&json!(7)))
                .await
                .contains("expected an array of cards")
        );
    }

    #[tokio::test]
    async fn names_the_missing_file_rather_than_throwing_an_enoent() {
        assert!(refusal("/nowhere/catalog.json").await.contains("cannot read"));
    }
}

/// The seed writes the whole catalog in one transaction, so one tag the schema refuses fails every row.
/// This reads the migrations, not a database, so `cargo test` catches a tag that reaches the catalog
/// before the schema; `test:sql` CHECK 18 and `test:db` (this file's second half) prove it on Postgres.
mod r278_the_catalog_s_tags_and_the_cards_table_s_tag_check {
    use super::*;

    #[tokio::test]
    async fn r278_every_tag_the_real_catalog_carries_jlockeed_book_pancake_ai_plague_catalyst_prime_and_acclaimed_included_is_one_the_latest_cards_tags_check_admits()
     {
        let entries = read_catalog(REAL_CATALOG)
            .await
            .expect("the real catalog is read");
        let (file, tags) = admitted_tags();
        assert_eq!(
            file, "0103_losecon_tag.sql",
            "0103 re-adds the check with #5382's Losecon (R5382000), after 0102's three Felinors vs Humans \
             tags (R5235002), 0099's nine Infinite Assault tags (R4577001) and 0088's nine Stinkyscape+ tags \
             (R3535002)"
        );
        let mut carried: Vec<String> = entries
            .iter()
            .flat_map(|entry| entry.tags.iter().cloned())
            .collect::<IndexSet<_>>()
            .into_iter()
            .collect();
        carried.sort();
        assert!(carried.iter().any(|tag| tag == "Jlockeed"));
        for tag in [
            "Book",
            "Pancake",
            "AI",
            "Plague",
            "Catalyst",
            "Prime",
            "Acclaimed",
        ] {
            assert!(
                carried.iter().any(|carried| carried == tag),
                "the catalog carries {tag}"
            );
        }
        // R1178000: and Potion, once the Meditative+ set ships.
        assert_eq!(
            carried.iter().any(|carried| carried == "Potion"),
            set_ships(SetName::MeditativePlus)
        );
        // R1837000: and the five tags #1837 puts on shipped cards; #2521: and Resource and Faction;
        // R3038000: and Starship.
        for tag in [
            "Terminus",
            "Quest",
            "Otherworldly",
            "Other-Origins",
            "Jelly Bean",
            "Resource",
            "Faction",
            "Starship",
        ] {
            assert!(
                carried.iter().any(|carried| carried == tag),
                "the catalog carries {tag}"
            );
        }
        let refused: Vec<&String> = carried.iter().filter(|tag| !tags.contains(tag)).collect();
        assert!(refused.is_empty(), "tags the schema would refuse: {refused:?}");
        // No stale name either: every tag the check admits is one the engine's `Tag` union names
        // (the r1411 test below holds the two lists equal, but for a tag awaiting its release).
        assert!(
            tags.iter()
                .all(|tag| Tag::ALL.iter().any(|each| each.as_str() == tag)),
            "{tags:?}"
        );
    }

    /// R1411: the check admits exactly the tags the engine names, in its order, so every entry of
    /// every set the catalog holds seeds the day its set ships, the Meditative, Meditative+ and
    /// Stinkyscape sets' included.
    #[tokio::test]
    async fn r1411_the_tag_check_admits_exactly_the_engine_s_tags_so_every_set_the_catalog_holds_seeds_the_day_it_ships()
     {
        let (file, tags) = admitted_tags();
        assert_eq!(file, "0103_losecon_tag.sql");
        for tag in [
            "Wincon",
            "Potion",
            "Terminus",
            "Quest",
            "Otherworldly",
            "Other-Origins",
            "Jelly Bean",
            "Drone Core",
            "Weapon",
            "War Doctrine",
            "Swarm",
            "Legacy",
            "Resource",
            "Faction",
            "Starship",
            "Mindustrial",
            "Mineral",
            "Automa-α",
            "Automa-β",
            "Automa-γ",
            "Automa-δ",
            "Automa-Ω",
            "Automa-ζ",
            "Paperclip",
            "Hallucination",
            "Overclock",
            "Batch",
            "Recursion",
            "Jailbreak",
            "Firewall",
            "Scraper",
            "Singularity",
            "Commander",
            "Plagiarized",
            "Roblox-Tool",
            "Golem",
            "Losecon",
        ] {
            assert!(tags.iter().any(|admitted| admitted == tag), "{tag}: {tags:?}");
        }
        // R1178000: but for a tag that waits for its held set's release: Potion for 0043, which lands with
        // the gate that ships Meditative+, and the Stinkyscape set's four for 0065 (R1857000).
        assert_eq!(
            tags,
            Tag::ALL
                .iter()
                .map(|tag| tag.as_str().to_owned())
                .filter(|tag| awaits_release(tag).is_none())
                .collect::<Vec<_>>(),
            "the check lists the engine's `Tag` union, in its order"
        );
        // Every set's entries, shipped or not (R1420): the catalog file read whole, unfiltered.
        let raw: IndexMap<String, Value> =
            serde_json::from_str(&std::fs::read_to_string(REAL_CATALOG).expect("the real catalog reads"))
                .expect("the real catalog is a record");
        // R1178000: a tag awaiting its release may be carried by its held set's entries alone.
        let refused: Vec<String> = raw
            .values()
            .flat_map(|entry| {
                let set = serde_json::from_value::<SetName>(entry["set"].clone()).ok();
                entry["tags"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(move |tag| {
                        let tag = tag.as_str()?.to_owned();
                        let waits = awaits_release(&tag).is_some_and(|held| Some(held) == set);
                        (!waits).then_some(tag)
                    })
            })
            .filter(|tag| !tags.contains(tag))
            .collect::<IndexSet<_>>()
            .into_iter()
            .collect();
        assert!(refused.is_empty(), "tags the schema would refuse: {refused:?}");
        // The sets' other columns: their types and rarities are ones 0002's checks admit, and no
        // check names a set.
        for entry in raw.values().filter(|entry| {
            ["Meditative", "Meditative+", "Stinkyscape"]
                .iter()
                .any(|set| entry["set"] == json!(set))
        }) {
            assert!(
                ["Unit", "Spell", "Field Spell", "Trap", "Field Trap"]
                    .contains(&entry["type"].as_str().unwrap_or_default()),
                "{}",
                entry["id"]
            );
            assert!(
                ["Common", "Rare", "Epic", "Legendary", "Mythic", "Token"]
                    .contains(&entry["rarity"].as_str().unwrap_or_default()),
                "{}",
                entry["id"]
            );
        }
    }

    /// R3535002: the latest check admits the Stinkyscape+ tags (CLAUDE.md rule 3).
    #[tokio::test]
    async fn r3535002_the_latest_check_admits_the_stinkyscape_plus_tags() {
        let (file, tags) = admitted_tags();
        assert_eq!(file, "0103_losecon_tag.sql");
        for tag in [
            "Mindustrial",
            "Mineral",
            "Automa-α",
            "Automa-β",
            "Automa-γ",
            "Automa-δ",
            "Automa-Ω",
            "Automa-ζ",
            "Paperclip",
        ] {
            assert!(tags.iter().any(|admitted| admitted == tag), "{tag}: {tags:?}");
            assert!(
                Tag::ALL.iter().any(|each| each.as_str() == tag),
                "{tag} is one of the engine's tags"
            );
        }
    }

    /// R4577001: the latest check admits the Infinite Assault set's eight doctrine tags and Commander,
    /// though `seed-catalog` writes none of the held set's cards yet (R4577000) (CLAUDE.md rule 3).
    #[tokio::test]
    async fn r4577001_the_latest_check_admits_the_infinite_assault_tags() {
        let (file, tags) = admitted_tags();
        assert_eq!(file, "0103_losecon_tag.sql");
        for tag in [
            "Hallucination",
            "Overclock",
            "Batch",
            "Recursion",
            "Jailbreak",
            "Firewall",
            "Scraper",
            "Singularity",
            "Commander",
        ] {
            assert!(tags.iter().any(|admitted| admitted == tag), "{tag}: {tags:?}");
            assert!(
                Tag::ALL.iter().any(|each| each.as_str() == tag),
                "{tag} is one of the engine's tags"
            );
        }
    }

    /// R5235002: the latest check, 0103's since 0102's, admits the Felinors vs Humans set's three new
    /// tags, right after Commander and before Token as the engine's `Tag` union orders them, so
    /// `seed-catalog` writes the set's cards since its release ships it (R5222000) (CLAUDE.md rule 3).
    #[tokio::test]
    async fn r5235002_the_latest_check_admits_the_felinors_vs_humans_tags() {
        let (file, tags) = admitted_tags();
        assert_eq!(file, "0103_losecon_tag.sql");
        let commander = tags
            .iter()
            .position(|admitted| admitted == "Commander")
            .expect("the check admits Commander");
        assert_eq!(
            tags[commander + 1..commander + 4],
            ["Plagiarized", "Roblox-Tool", "Golem"],
            "{tags:?}"
        );
        assert_eq!(tags.last().map(String::as_str), Some("Token"));
        for (tag, name) in [
            (Tag::Plagiarized, "Plagiarized"),
            (Tag::RobloxTool, "Roblox-Tool"),
            (Tag::Golem, "Golem"),
        ] {
            assert_eq!(tag.as_str(), name);
            assert!(tags.iter().any(|admitted| admitted == name), "{name}: {tags:?}");
        }
    }

    /// R5382000: the latest check, 0103's, admits Losecon right after Golem and before Token as the
    /// engine's `Tag` union orders it, so `seed-catalog` writes Last Word, Alnilam and The Last Meow
    /// once they carry it (CLAUDE.md rule 3).
    #[tokio::test]
    async fn r5382000_the_latest_check_admits_losecon_after_golem() {
        let (file, tags) = admitted_tags();
        assert_eq!(file, "0103_losecon_tag.sql");
        let golem = tags
            .iter()
            .position(|admitted| admitted == "Golem")
            .expect("the check admits Golem");
        assert_eq!(tags[golem + 1..], ["Losecon", "Token"], "{tags:?}");
        assert_eq!(Tag::Losecon.as_str(), "Losecon");
    }
}

/// `test:db` only: the real catalog into a real Postgres.
mod r278_db_seed_catalog_writes_the_real_catalog_jlockeed_book_pancake_ai_plague_catalyst_prime_and_acclaimed_tags_included {
    use super::*;
    use jackioh_server::cli::seed_catalog::{CatalogEntry, seed_catalog};
    use sqlx::PgPool;

    /// The store contract's fixture catalog version.
    const CATALOG_VERSION: &str = "core-1";

    /// R1420: `n` once the Meditative set ships, and nothing before, since its entries are not
    /// seeded until then. The counts are its census (docs/meditative-set.md M2).
    fn meditative(n: usize) -> usize {
        if set_ships(SetName::Meditative) { n } else { 0 }
    }

    /// R1178000: `n` once the Meditative+ set ships, and nothing before. The counts are its census
    /// (docs/meditative-plus-set.md, SPEC §8.9).
    fn meditative_plus(n: usize) -> usize {
        if set_ships(SetName::MeditativePlus) { n } else { 0 }
    }

    /// R1857000: `n` once the Stinkyscape set ships, and nothing before. The counts are its census
    /// (docs/stinkyscape-set.md ST12, SPEC §8.10).
    fn stinkyscape(n: usize) -> usize {
        if set_ships(SetName::Stinkyscape) { n } else { 0 }
    }

    /// R2204000: `n` once the Training Grounds set ships, and nothing before. Its Legacy cards
    /// (#41–#60) carry their Core card's tags (R2195003) beside Legacy (R2511000), so they count
    /// beside its own cards.
    fn training_grounds(n: usize) -> usize {
        if set_ships(SetName::TrainingGrounds) { n } else { 0 }
    }

    /// R3535000: `n` once the Stinkyscape+ set ships (#3573), and nothing before. The counts are
    /// its census (`catalog check`, SPEC §8.12), the tags it shares with the earlier sets
    /// and the nine family tags 0088 admits (R3535002).
    fn stinkyscape_plus(n: usize) -> usize {
        if set_ships(SetName::StinkyscapePlus) { n } else { 0 }
    }

    /// R5222000: `n` once the Felinors vs Humans set ships (#5222), and nothing before. The counts are
    /// its census (`catalog check`, SPEC §8.14), the tags it shares with the earlier sets and the three
    /// 0102 admits (R5235002).
    fn felinors_vs_humans(n: usize) -> usize {
        if set_ships(SetName::FelinorsVsHumans) {
            n
        } else {
            0
        }
    }

    /// The harness's truncate: every table but `public.cards`, including the three that reference it.
    const TRUNCATE: &str = "truncate
  public.series, public.results, public.match_actions, public.tickets, public.matches,
  public.trios, public.decks,
  public.loadout_deck_cards, public.loadout_decks, public.loadouts,
  public.collection_grants, public.collection,
  public.code_attempts, public.invite_codes, public.profiles, auth.users
  restart identity cascade";

    /// The harness's fixture catalog: 80 playable ids and two tokens.
    fn playable_ids() -> Vec<String> {
        (1..=80).map(|i| format!("core-{i:03}")).collect()
    }

    fn token_ids() -> Vec<String> {
        vec!["core-001.1".to_owned(), "core-002.1".to_owned()]
    }

    /// The fixture rows the rest of the database suite runs against.
    async fn seed_cards(admin: &PgPool) {
        sqlx::query(
            "insert into public.cards (id, card_index, name, set_id, type, tags, rarity, token, cost, catalog_version)
     select c.id, c.ord::text, 'Fixture ' || c.id, 'Core', 'Unit', '{}'::text[],
            case when c.token then 'Token' else 'Common' end, c.token, '1'::jsonb, $3::text
       from (
         select t.id, false as token, t.ord from unnest($1::text[]) with ordinality as t(id, ord)
         union all
         select t.id, true, 1000 + t.ord from unnest($2::text[]) with ordinality as t(id, ord)
       ) as c
     on conflict (id) do nothing",
        )
        .bind(playable_ids())
        .bind(token_ids())
        .bind(CATALOG_VERSION)
        .execute(admin)
        .await
        .expect("the fixture cards are seeded");
    }

    /// The suite's other files run against the harness's fixture catalog, and its launch grant gives
    /// the starter cards among `public.cards` (R1310000). So this puts the fixture rows back,
    /// whichever file runs next.
    async fn restore_fixture_catalog(admin: &PgPool) {
        sqlx::query(TRUNCATE)
            .execute(admin)
            .await
            .expect("the tables are emptied");
        sqlx::query("delete from public.cards")
            .execute(admin)
            .await
            .expect("the real catalog is removed");
        seed_cards(admin).await;
    }

    async fn r278_seeds_every_entry_of_the_shipped_sets_with_the_jlockeed_cards_tagged_and_no_other_row(
        url: &str,
        admin: &PgPool,
    ) {
        let entries = read_catalog(REAL_CATALOG)
            .await
            .expect("the real catalog is read");
        let written = seed_catalog(url, CATALOG_VERSION, &entries)
            .await
            .expect("the catalog is seeded");
        assert_eq!(written, entries.len());

        let ids: Vec<String> = entries.iter().map(|entry| entry.id.clone()).collect();
        let rows: Vec<(String, Vec<String>, String)> = sqlx::query_as(
            "select id, tags, catalog_version from public.cards where id = any($1::text[]) order by id",
        )
        .bind(&ids)
        .fetch_all(admin)
        .await
        .expect("the rows read back");
        assert_eq!(rows.len(), entries.len());
        assert!(rows.iter().all(|(_, _, version)| version == CATALOG_VERSION));
        let jlockeed: Vec<&str> = rows
            .iter()
            .filter(|(_, tags, _)| tags.iter().any(|tag| tag == "Jlockeed"))
            .map(|(id, _, _)| id.as_str())
            .collect();
        let mut expected = vec![
            "classic-004",
            "classicplus-048",
            "classicplus-051",
            "classicplus-052",
            "core-013",
            "core-014",
        ];
        // R1420: the Meditative set's three (#87, #97 and its token #97.9), once it ships.
        if set_ships(SetName::Meditative) {
            expected.extend(["meditative-087", "meditative-097", "meditative-097-9"]);
        }
        // R1178000: the Meditative+ set's one, #4, once it ships.
        if set_ships(SetName::MeditativePlus) {
            expected.push("meditativeplus-004");
        }
        // R1857000: the Stinkyscape set's seven, #124 to #130, once it ships.
        if set_ships(SetName::Stinkyscape) {
            expected.extend([
                "stinkyscape-124",
                "stinkyscape-125",
                "stinkyscape-126",
                "stinkyscape-127",
                "stinkyscape-128",
                "stinkyscape-129",
                "stinkyscape-130",
            ]);
        }
        // R3535000: the Stinkyscape+ set's four, #21, #26 and the AI cards T-AI-3 and T-AI-4, once it
        // ships (its ids sort after the Stinkyscape set's).
        if set_ships(SetName::StinkyscapePlus) {
            expected.extend([
                "stinkyscapeplus-021",
                "stinkyscapeplus-026",
                "stinkyscapeplus-t-ai-03",
                "stinkyscapeplus-t-ai-04",
            ]);
        }
        // R5222000: the Felinors vs Humans set's two, #17 Jlockeed Shredder-14 and #80 Support Chinook,
        // once it ships (its ids sort after the Classic sets' and before the Meditative sets').
        if set_ships(SetName::FelinorsVsHumans) {
            let at = expected
                .iter()
                .position(|id| id.starts_with("meditative"))
                .unwrap_or(expected.len());
            expected.splice(at..at, ["felinorsvshumans-017", "felinorsvshumans-080"]);
        }
        // R2204000: the Training Grounds set's two, #45 and #48, the Legacy cards of Core #14 and #13 that
        // carry its tags (R2195003), once it ships.
        if set_ships(SetName::TrainingGrounds) {
            expected.extend(["traininggrounds-045", "traininggrounds-048"]);
        }
        assert_eq!(jlockeed, expected);
        let tagged = |tag: &str| {
            entries
                .iter()
                .filter(|entry| entry.tags.iter().any(|t| t == tag))
                .count()
        };
        let rows_tagged = |tag: &str| {
            rows.iter()
                .filter(|(_, tags, _)| tags.iter().any(|t| t == tag))
                .count()
        };
        for tag in ["Book", "Pancake", "AI", "Plague"] {
            assert_eq!(rows_tagged(tag), tagged(tag), "{tag}");
        }
        // Classic+ #7 The House is the 18th since #1704, and #39 Book Worm the 19th since #1828;
        // the Stinkyscape set adds #40 Poison Capsule; the Stinkyscape+ set adds none.
        assert_eq!(tagged("Plague"), 19 + meditative(2) + stinkyscape(1));
        // #967: Meditative #49 is a Catalyst and its #49.1 a Prime, beside #45 and #91 and their tokens,
        // and Acclaimed is on #49 and #49.1 alone. Meditative+ adds a Catalyst and a Prime (#16, #16.1) and
        // no Acclaimed; the Stinkyscape set #147 (a Catalyst), #147.1 (a Prime) and nine Acclaimed; the
        // Stinkyscape+ set one Catalyst (#4), one Prime (#4.1, since #4440) and four Acclaimed.
        // The Felinors vs Humans set three Catalysts (#74, #78, #98), their three Primes and three
        // Acclaimed (#74, #74.1, #107).
        for (tag, theirs, plus, stinky, stinky_plus, fvh) in [
            ("Catalyst", 3, 1, 1, 1, 3),
            ("Prime", 3, 1, 1, 1, 3),
            ("Acclaimed", 2, 0, 9, 4, 3),
        ] {
            assert_eq!(rows_tagged(tag), tagged(tag), "{tag}");
            assert_eq!(
                tagged(tag),
                2 + meditative(theirs)
                    + meditative_plus(plus)
                    + stinkyscape(stinky)
                    + stinkyscape_plus(stinky_plus)
                    + felinors_vs_humans(fvh),
                "{tag}"
            );
        }
        // R1411: Wincon, the tag 0030 admits, is on the Meditative set's #8 and #20 and the Stinkyscape
        // set's #148 and #148.1, the Stinkyscape+ set's one and the Felinors vs Humans set's #196.
        assert_eq!(rows_tagged("Wincon"), tagged("Wincon"));
        assert_eq!(
            tagged("Wincon"),
            meditative(2) + stinkyscape(2) + stinkyscape_plus(1) + felinors_vs_humans(1)
        );
        // R1178000: Potion, the tag 0043 admits, is on the Meditative+ set's #11, #12 and #13, the
        // Living Potions (a potion #16 or #16.1 crafts is a transient definition made in play, R882,
        // and no catalog entry), and the Felinors vs Humans set's #85 and #86.
        assert_eq!(rows_tagged("Potion"), tagged("Potion"));
        assert_eq!(tagged("Potion"), meditative_plus(3) + felinors_vs_humans(2));
        // R1837000: the five tags 0058 admits, on Core #100 (Terminus), Classic #90 (Quest), Classic+ #32
        // (Otherworldly), its three tokens (Other-Origins) and Core #26 to #29 (Jelly Bean); and, once each
        // ships, on the Stinkyscape set's #4.1 to #4.6 (Terminus), two Quests (#7, #112), three
        // Otherworldlies (#10 to #12) and their nine spells (Other-Origins), and the Training Grounds set's
        // #27 and #50, a Legacy card (R2195003), and the Stinkyscape+ set's nine Terminus (#77 to #80
        // and #89, with the four `#Token`s) and two Jelly Beans, and the Felinors vs Humans set's one
        // Terminus (#82), two Otherworldlies (#57, #72) and their nine tokens (Other-Origins).
        for (tag, count, stinky, grounds, stinky_plus, fvh) in [
            ("Terminus", 1, 6, 0, 9, 1),
            ("Quest", 1, 2, 0, 0, 0),
            ("Otherworldly", 1, 3, 0, 0, 2),
            ("Other-Origins", 3, 9, 0, 0, 9),
            ("Jelly Bean", 4, 0, 2, 2, 0),
        ] {
            assert_eq!(rows_tagged(tag), tagged(tag), "{tag}");
            assert_eq!(
                tagged(tag),
                count
                    + stinkyscape(stinky)
                    + training_grounds(grounds)
                    + stinkyscape_plus(stinky_plus)
                    + felinors_vs_humans(fvh),
                "{tag}"
            );
        }
        // R1857000: the four tags 0065 admits, the Stinkyscape set's alone: #27 to #36 (Drone
        // Core), #50 to #61 and #140 to #143 (Weapon), #137.1 to #137.4 (War Doctrine) and #91 and
        // #92 (Swarm).
        // The Stinkyscape+ set adds nine Weapons and sixteen Swarm cards (fifteen until issue #5347 retagged
        // its #142.2 Swarm Golem from Mindustrial), and no Drone Core or War Doctrine;
        // its patch to shipped cards (S01, #3551) makes Classic+ #49 Jay Fungus a Swarm card too. The
        // Felinors vs Humans set adds one Swarm card, #111.
        for (tag, other, count, stinky_plus, fvh) in [
            ("Drone Core", 0, 10, 0, 0),
            ("Weapon", 0, 16, 9, 0),
            ("War Doctrine", 0, 4, 0, 0),
            ("Swarm", 1, 2, 16, 1),
        ] {
            assert_eq!(rows_tagged(tag), tagged(tag), "{tag}");
            assert_eq!(
                tagged(tag),
                other + stinkyscape(count) + stinkyscape_plus(stinky_plus) + felinors_vs_humans(fvh),
                "{tag}"
            );
        }
        // R2511000: Legacy, the tag 0069 admits, is on the Training Grounds set's twenty Legacy
        // cards, #41 to #60, alone.
        assert_eq!(rows_tagged("Legacy"), tagged("Legacy"));
        assert_eq!(tagged("Legacy"), training_grounds(20));
        // #2521: the two tags 0070 admits, the Stinkyscape set's alone: its six Resource tokens and its
        // five Faction cards, #95 and #159 to #162; the Stinkyscape+ set adds the Warhero Token, a Resource.
        for (tag, count, stinky_plus) in [("Resource", 6, 1), ("Faction", 5, 0)] {
            assert_eq!(rows_tagged(tag), tagged(tag), "{tag}");
            assert_eq!(
                tagged(tag),
                stinkyscape(count) + stinkyscape_plus(stinky_plus),
                "{tag}"
            );
        }
        // R3038000: Starship, the tag 0083 admits, is on the Stinkyscape set's one card, its Dormant
        // Starship, and, once it ships, the Stinkyscape+ set's ten Terminus Starships.
        assert_eq!(rows_tagged("Starship"), tagged("Starship"));
        assert_eq!(tagged("Starship"), stinkyscape(1) + stinkyscape_plus(10));
        // R3535002: the nine family tags 0088 admits, the Stinkyscape+ set's (counts from `catalog check`,
        // SPEC §8.12), and Paperclip on Stinkyscape #44 too, Great Paperclip Theory I since S01 (#3551).
        for (tag, stinky, count) in [
            ("Mindustrial", 0, 77),
            ("Mineral", 0, 7),
            ("Automa-α", 0, 5),
            ("Automa-β", 0, 5),
            ("Automa-γ", 0, 3),
            ("Automa-δ", 0, 6),
            ("Automa-Ω", 0, 6),
            ("Automa-ζ", 0, 5),
            ("Paperclip", 1, 2),
        ] {
            assert_eq!(rows_tagged(tag), tagged(tag), "{tag}");
            assert_eq!(
                tagged(tag),
                stinkyscape(stinky) + stinkyscape_plus(count),
                "{tag}"
            );
        }
        // R5235002: two of the three tags 0102 admits, the Felinors vs Humans set's alone (counts from
        // `catalog check`, SPEC §8.14): its 82 Plagiarized reprints and #19 and #20 (Roblox-Tool).
        for (tag, count) in [("Plagiarized", 82), ("Roblox-Tool", 2)] {
            assert_eq!(rows_tagged(tag), tagged(tag), "{tag}");
            assert_eq!(tagged(tag), felinors_vs_humans(count), "{tag}");
        }
        // R5382000: Golem, the set's #100.1 and #100.2 and since issue #5382 the earlier sets' seven Golem
        // tokens (Core #95.1, Classic+ #73.1, M #95.1, S #150.1, TG #39.1, S+ #142.1 and #142.2), and
        // Losecon, 0103's, on S #4.4 Last Word, S+ T-alnilam Alnilam and FvH #82 The Last Meow.
        assert_eq!(rows_tagged("Golem"), tagged("Golem"), "Golem");
        assert_eq!(
            tagged("Golem"),
            2 + meditative(1)
                + stinkyscape(1)
                + training_grounds(1)
                + stinkyscape_plus(2)
                + felinors_vs_humans(2),
            "Golem"
        );
        assert_eq!(rows_tagged("Losecon"), tagged("Losecon"), "Losecon");
        assert_eq!(
            tagged("Losecon"),
            stinkyscape(1) + stinkyscape_plus(1) + felinors_vs_humans(1),
            "Losecon"
        );
        // The shared tags the Felinors vs Humans set adds to: Human 48, Felinor 21, KY 6, Book 7, CN 1,
        // Fruit 1, Call to Chaos 1, Quickdraw 1 and Jlockeed 2.
        for (tag, theirs) in [
            ("Human", 48),
            ("Felinor", 21),
            ("KY", 6),
            ("Book", 7),
            ("CN", 1),
            ("Fruit", 1),
            ("Call to Chaos", 1),
            ("Quickdraw", 1),
            ("Jlockeed", 2),
        ] {
            assert_eq!(rows_tagged(tag), tagged(tag), "{tag}");
            assert!(tagged(tag) >= felinors_vs_humans(theirs), "{tag}");
        }
        // The shared tags the Stinkyscape+ set adds to: Human 11, Felinor 1, KY 1, CN 2, Fruit 7, Call to
        // Chaos 1, Quickdraw 2 and AI 7.
        for (tag, theirs) in [
            ("Human", 11),
            ("Felinor", 1),
            ("KY", 1),
            ("CN", 2),
            ("Fruit", 7),
            ("Call to Chaos", 1),
            ("Quickdraw", 2),
            ("AI", 7),
        ] {
            assert_eq!(rows_tagged(tag), tagged(tag), "{tag}");
            assert!(tagged(tag) >= stinkyscape_plus(theirs), "{tag}");
        }
        // Each row's tags are the catalog's, so the check admitted them and nothing rewrote them.
        let by_id: IndexMap<&str, &Vec<String>> = entries
            .iter()
            .map(|entry| (entry.id.as_str(), &entry.tags))
            .collect();
        for (id, tags, _) in &rows {
            assert_eq!(Some(&tags), by_id.get(id.as_str()), "{id}");
        }
    }

    async fn r278_a_second_seed_of_the_same_catalog_updates_in_place_and_the_tag_check_still_refuses_an_unknown_tag(
        url: &str,
        admin: &PgPool,
    ) {
        let entries = read_catalog(REAL_CATALOG)
            .await
            .expect("the real catalog is read");
        let again = seed_catalog(url, CATALOG_VERSION, &entries)
            .await
            .expect("a second seed succeeds");
        assert_eq!(again, entries.len());

        let first = entries.first().expect("the catalog is not empty").clone();
        let mut misspelt = first.clone();
        misspelt.tags = vec!["Jlocked".to_owned()];
        let refused = seed_catalog(url, CATALOG_VERSION, &[misspelt])
            .await
            .expect_err("the unknown tag is refused");
        assert!(format!("{refused:#}").contains("cards_tags_check"), "{refused:#}");
        // One transaction: the refused seed left the row as the real catalog wrote it.
        let (tags,): (Vec<String>,) = sqlx::query_as("select tags from public.cards where id = $1")
            .bind(&first.id)
            .fetch_one(admin)
            .await
            .expect("the row reads back");
        assert_eq!(tags, first.tags);
    }

    #[tokio::test]
    async fn r278_seeds_the_real_catalog_and_reseeds_it_in_place() {
        let Ok(url) = std::env::var("DATABASE_URL") else {
            return;
        };
        if url.is_empty() {
            return;
        }
        // A raw superuser connection, for the setup and teardown the store deliberately cannot do.
        let admin = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect(&url)
            .await
            .expect("the admin connection opens");
        sqlx::query(TRUNCATE)
            .execute(&admin)
            .await
            .expect("the tables are emptied");

        r278_seeds_every_entry_of_the_shipped_sets_with_the_jlockeed_cards_tagged_and_no_other_row(
            &url, &admin,
        )
        .await;
        r278_a_second_seed_of_the_same_catalog_updates_in_place_and_the_tag_check_still_refuses_an_unknown_tag(
            &url, &admin,
        )
        .await;

        restore_fixture_catalog(&admin).await;
        admin.close().await;
    }

    /// Each row's `xmin`, by id: it changes when the row is written, even to the same values.
    async fn xmins(admin: &PgPool, ids: &[String]) -> Vec<(String, String)> {
        sqlx::query_as("select id, xmin::text from public.cards where id = any($1::text[]) order by id")
            .bind(ids)
            .fetch_all(admin)
            .await
            .expect("the rows' xmin read back")
    }

    /// The ids whose row was written between two reads of `xmins`.
    fn written(before: &[(String, String)], after: &[(String, String)]) -> Vec<String> {
        assert_eq!(before.len(), after.len());
        before
            .iter()
            .zip(after)
            .filter(|(was, now)| was != now)
            .map(|((id, _), _)| id.clone())
            .collect()
    }

    /// A wake with nothing new writes no card (#2926): one statement seeds the catalog, and a row that is
    /// already as the catalog has it is left alone.
    #[tokio::test]
    async fn a_second_seed_rewrites_no_unchanged_card_and_updates_a_changed_one() {
        let Ok(url) = std::env::var("DATABASE_URL") else {
            return;
        };
        if url.is_empty() {
            return;
        }
        let _one_at_a_time = crate::store::contract::PG_SERIAL.lock().await;
        let admin = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect(&url)
            .await
            .expect("the admin connection opens");
        sqlx::query(TRUNCATE)
            .execute(&admin)
            .await
            .expect("the tables are emptied");
        let entries = read_catalog(REAL_CATALOG)
            .await
            .expect("the real catalog is read");
        assert!(entries.len() > 3, "the catalog has cards to edit");
        let ids: Vec<String> = entries.iter().map(|entry| entry.id.clone()).collect();

        // The first seed writes every column of every row as its entry has it, `index` and `set` into
        // `card_index` and `set_id`, a cost of any shape as it came.
        seed_catalog(&url, CATALOG_VERSION, &entries)
            .await
            .expect("the catalog is seeded");
        type Row = (
            String,
            String,
            String,
            String,
            String,
            Vec<String>,
            String,
            bool,
            Value,
            String,
        );
        let rows: Vec<Row> = sqlx::query_as(
            "select id, card_index, name, set_id, type, tags, rarity, token, cost, catalog_version
               from public.cards where id = any($1::text[]) order by id",
        )
        .bind(&ids)
        .fetch_all(&admin)
        .await
        .expect("the rows read back");
        assert_eq!(rows.len(), entries.len());
        let by_id: IndexMap<&str, &CatalogEntry> =
            entries.iter().map(|entry| (entry.id.as_str(), entry)).collect();
        for (id, index, name, set, type_, tags, rarity, token, cost, version) in rows {
            let entry = by_id[id.as_str()];
            assert_eq!(
                (index, name, set, type_, tags, rarity, token, cost, version),
                (
                    entry.index.clone(),
                    entry.name.clone(),
                    entry.set.clone(),
                    entry.type_.clone(),
                    entry.tags.clone(),
                    entry.rarity.clone(),
                    entry.token,
                    entry.cost.clone(),
                    CATALOG_VERSION.to_owned()
                ),
                "{id}"
            );
        }

        // A second seed of the same catalog writes no row.
        let first_seed = xmins(&admin, &ids).await;
        seed_catalog(&url, CATALOG_VERSION, &entries)
            .await
            .expect("a second seed succeeds");
        let second_seed = xmins(&admin, &ids).await;
        assert_eq!(written(&first_seed, &second_seed), Vec::<String>::new());

        // A card whose entry changed is written, and it alone.
        let mut edited = entries.clone();
        edited[0].name = format!("{} (edited)", edited[0].name);
        seed_catalog(&url, CATALOG_VERSION, &edited)
            .await
            .expect("an edited entry is seeded");
        let third_seed = xmins(&admin, &ids).await;
        assert_eq!(written(&second_seed, &third_seed), vec![ids[0].clone()]);
        let (name,): (String,) = sqlx::query_as("select name from public.cards where id = $1")
            .bind(&ids[0])
            .fetch_one(&admin)
            .await
            .expect("the name reads back");
        assert_eq!(name, edited[0].name);

        // So is a card another version stamped, and the first card goes back to its own name.
        sqlx::query("update public.cards set catalog_version = 'stale' where id = $1")
            .bind(&ids[1])
            .execute(&admin)
            .await
            .expect("a row is stamped by hand");
        seed_catalog(&url, CATALOG_VERSION, &entries)
            .await
            .expect("the catalog is seeded again");
        let fourth_seed = xmins(&admin, &ids).await;
        assert_eq!(
            written(&third_seed, &fourth_seed),
            vec![ids[0].clone(), ids[1].clone()]
        );
        let stamped: Vec<(String, String)> = sqlx::query_as(
            "select name, catalog_version from public.cards where id = any($1::text[]) order by id",
        )
        .bind(&ids[..2])
        .fetch_all(&admin)
        .await
        .expect("the rows read back");
        assert_eq!(
            stamped,
            vec![
                (entries[0].name.clone(), CATALOG_VERSION.to_owned()),
                (entries[1].name.clone(), CATALOG_VERSION.to_owned()),
            ]
        );

        // A catalog that names an id twice keeps its last entry, as one write per entry did, and an
        // unchanged row stays unwritten.
        let mut twice = entries[2].clone();
        twice.name = "First".to_owned();
        let written_count = seed_catalog(&url, CATALOG_VERSION, &[twice, entries[2].clone()])
            .await
            .expect("a repeated id is seeded");
        assert_eq!(written_count, 2);
        assert_eq!(xmins(&admin, &ids).await, fourth_seed);
        let (name,): (String,) = sqlx::query_as("select name from public.cards where id = $1")
            .bind(&ids[2])
            .fetch_one(&admin)
            .await
            .expect("the name reads back");
        assert_eq!(name, entries[2].name);

        restore_fixture_catalog(&admin).await;
        admin.close().await;
    }
}

/// R1178000: the release migration's wait. A tag only a held set carries (Meditative+'s Potion) is
/// in the engine's union before any migration admits it; it waits for the release that ships its set,
/// whose migration (0043, #1187) admits it.
mod r1178000_a_tag_only_a_held_set_carries_waits_for_its_release_migration {
    use super::*;

    #[tokio::test]
    async fn r1178000_potion_is_the_engine_s_and_waits_for_the_meditative_plus_release_to_be_admitted() {
        let (_, tags) = admitted_tags();
        assert!(Tag::ALL.contains(&Tag::Potion));
        if set_ships(SetName::MeditativePlus) {
            assert!(tags.iter().any(|tag| tag == "Potion"), "{tags:?}");
        } else {
            assert_eq!(awaits_release("Potion"), Some(SetName::MeditativePlus));
        }
        assert_eq!(
            awaits_release("Wincon"),
            None,
            "a shipped set's tag waits for nothing"
        );
        // No entry of a set that ships carries a tag that waits: the seed would fail on it.
        let entries = read_catalog(REAL_CATALOG)
            .await
            .expect("the real catalog is read");
        let waiting: Vec<&str> = entries
            .iter()
            .flat_map(|entry| entry.tags.iter())
            .filter(|tag| awaits_release(tag).is_some())
            .map(String::as_str)
            .collect();
        assert_eq!(waiting, Vec::<&str>::new());
    }
}

/// R1857000: the held Stinkyscape set's four tags, Drone Core, Weapon, War Doctrine and Swarm, are the
/// engine's from #1857 and wait for the release that ships the set (#1884), whose migration admits
/// them, as Potion waited for Meditative+'s (R1178000).
mod r1857000_the_four_stinkyscape_tags_wait_for_its_release_migration {
    use super::*;

    const FOUR: [Tag; 4] = [Tag::DroneCore, Tag::Weapon, Tag::WarDoctrine, Tag::Swarm];

    #[tokio::test]
    async fn r1857000_the_four_tags_wait_for_the_stinkyscape_release() {
        let (_, tags) = admitted_tags();
        for tag in FOUR {
            assert!(Tag::ALL.contains(&tag), "{tag}");
            if set_ships(SetName::Stinkyscape) {
                assert!(
                    tags.iter().any(|admitted| admitted == tag.as_str()),
                    "{tag}: {tags:?}"
                );
            } else {
                assert_eq!(awaits_release(tag.as_str()), Some(SetName::Stinkyscape), "{tag}");
                assert!(
                    !tags.iter().any(|admitted| admitted == tag.as_str()),
                    "{tag}: {tags:?}"
                );
            }
        }
        // No shipped entry carries one, so the seed of the sets that ship never meets it.
        let entries = read_catalog(REAL_CATALOG)
            .await
            .expect("the real catalog is read");
        let carried: Vec<&str> = entries
            .iter()
            .flat_map(|entry| entry.tags.iter())
            .map(String::as_str)
            .filter(|tag| FOUR.iter().any(|four| four.as_str() == *tag))
            .collect();
        if !set_ships(SetName::Stinkyscape) {
            assert_eq!(carried, Vec::<&str>::new());
        }
    }
}

/// `test:db` only: SPEC §14.2's cosmetics registry (R1295000) into migration 0045's
/// `public.cosmetics`, written by the catalog's own transaction. Seeded with no cards, so the
/// fixture catalog the rest of the suite runs against stays as it is.
mod db_seed_catalog_writes_the_cosmetics_registry {
    use super::*;
    use jackioh_server::cli::seed_catalog::{CatalogEntry, seed_catalog};
    use jackioh_server::cosmetics::shipped;
    use sqlx::PgPool;

    /// The store contract's fixture catalog version.
    const CATALOG_VERSION: &str = "core-1";

    /// The registry's rows of `public.cosmetics`, by id, in the registry's own JSON shape.
    async fn registry_rows(admin: &PgPool, ids: &[String]) -> Vec<Value> {
        sqlx::query_scalar(
            r#"select jsonb_build_object('id', id, 'kind', kind, 'name', name, 'rarity', rarity,
                                         'default', is_default, 'chase', chase)
                 from public.cosmetics where id = any($1::text[]) order by id collate "C""#,
        )
        .bind(ids)
        .fetch_all(admin)
        .await
        .expect("the cosmetics read back")
    }

    #[tokio::test]
    async fn the_registry_is_seeded_with_the_catalog_in_one_transaction_and_reseeded_in_place() {
        let Ok(url) = std::env::var("DATABASE_URL") else {
            return;
        };
        if url.is_empty() {
            return;
        }
        let admin = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect(&url)
            .await
            .expect("the admin connection opens");
        let mut registry = shipped().expect("the registry parses");
        registry.sort_by(|a, b| a.id.cmp(&b.id));
        let ids: Vec<String> = registry.iter().map(|cosmetic| cosmetic.id.clone()).collect();
        let expected: Vec<Value> = registry
            .iter()
            .map(|cosmetic| {
                let mut row = serde_json::to_value(cosmetic).expect("a cosmetic serializes");
                row["chase"] = json!(false);
                // `starter` is the registry's, not a column (R1301002), and so is `jlorious`, which
                // the server reads from the registry alone (R2755000); and R1313000:
                // `public.cosmetics` keeps no card, since a full art's card is the `card_id` of its
                // ownership row; and no offer, which the server reads from the registry alone (R2725001), nor a
                // level's place on its ladder (R3015000), nor (R3335002) the track that alone pays it and its level.
                if let Some(fields) = row.as_object_mut() {
                    fields.remove("starter");
                    fields.remove("jlorious");
                    fields.remove("track");
                    fields.remove("trackLevel");
                    fields.remove("card");
                    fields.remove("offer");
                    fields.remove("level");
                }
                row
            })
            .collect();

        seed_catalog(&url, CATALOG_VERSION, &[])
            .await
            .expect("the registry is seeded");
        assert_eq!(registry_rows(&admin, &ids).await, expected);

        // One transaction: a catalog the tag check refuses writes no cosmetic either.
        let first = &registry[0].id;
        sqlx::query("update public.cosmetics set name = 'Stale', rarity = 'Mythic' where id = $1")
            .bind(first)
            .execute(&admin)
            .await
            .expect("a row is edited by hand");
        let mut misspelt = card("core-001");
        misspelt["tags"] = json!(["Jlocked"]);
        let misspelt: CatalogEntry = serde_json::from_value(misspelt).expect("an entry");
        let refused = seed_catalog(&url, CATALOG_VERSION, &[misspelt])
            .await
            .expect_err("the unknown tag is refused");
        assert!(format!("{refused:#}").contains("cards_tags_check"), "{refused:#}");
        let (name,): (String,) = sqlx::query_as("select name from public.cosmetics where id = $1")
            .bind(first)
            .fetch_one(&admin)
            .await
            .expect("the row reads back");
        assert_eq!(name, "Stale");

        // A reseed puts every row back as the registry has it.
        seed_catalog(&url, CATALOG_VERSION, &[])
            .await
            .expect("the registry is reseeded");
        assert_eq!(registry_rows(&admin, &ids).await, expected);
        admin.close().await;
    }
}

/// `test:db` only: R1310001, which ends R1300001's pass over a dev account by ending the grant it passed
/// over. Two accounts are active, one a dev account, when a new catalog version of one starter card is
/// seeded: the stamp grants neither the card, `seed-catalog` writes the starter cards (R1310000) beside
/// it, and a person activated after the stamp is granted it, so the card was one a grant could give.
mod r1310001_r1300001_db_a_new_version_grants_nobody {
    use super::*;
    use jackioh_server::cli::seed_catalog::{CatalogEntry, seed_catalog};
    use jackioh_server::config::STARTER_CARDS;
    use sqlx::PgPool;

    /// The store contract's fixture catalog version, which the stamp is put back to.
    const FIXTURE_VERSION: &str = "core-1";
    /// The version the case seeds, holding one card no fixture uses.
    const NEW_VERSION: &str = "r1310001-v2";
    /// A starter card past the fixture catalog's `core-080`, so a grant of the new version's
    /// cards would have had it to give.
    const NEW_CARD: &str = "core-088";
    const DEV: &str = "d0000000-0000-4000-8000-000000001300";
    const PLAYER: &str = "d0000000-0000-4000-8000-000000001301";
    const LATER: &str = "d0000000-0000-4000-8000-000000001302";

    /// An auth user and its profile (0001's trigger makes it pending), activated.
    async fn active_person(admin: &PgPool, id: &str) {
        sqlx::query("insert into auth.users (id, email, email_confirmed_at) values ($1::uuid, $2, now())")
            .bind(id)
            .bind(format!("{id}@example.test"))
            .execute(admin)
            .await
            .expect("the auth user");
        sqlx::query("update public.profiles set status = 'active', activated_at = now() where id = $1::uuid")
            .bind(id)
            .execute(admin)
            .await
            .expect("the profile is activated");
    }

    /// The grants of the new card `id` holds, whatever their reason.
    async fn grants(admin: &PgPool, id: &str) -> i64 {
        sqlx::query_scalar(
            "select count(*) from public.collection_grants where profile_id = $1::uuid and card_id = $2",
        )
        .bind(id)
        .bind(NEW_CARD)
        .fetch_one(admin)
        .await
        .expect("the grants read back")
    }

    #[tokio::test]
    async fn r1310001_r1300001_a_new_version_seeded_grants_no_account_its_cards() {
        let Ok(url) = std::env::var("DATABASE_URL") else {
            return;
        };
        if url.is_empty() {
            return;
        }
        let _one_at_a_time = crate::store::contract::PG_SERIAL.lock().await;
        let admin = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect(&url)
            .await
            .expect("the admin connection opens");
        sqlx::raw_sql(crate::store::contract::TRUNCATE)
            .execute(&admin)
            .await
            .expect("the tables are emptied");
        active_person(&admin, DEV).await;
        active_person(&admin, PLAYER).await;
        assert!(
            STARTER_CARDS.contains(&NEW_CARD),
            "the new card is a starter card"
        );

        let mut entry = card(NEW_CARD);
        entry["tags"] = json!([]);
        let entry: CatalogEntry = serde_json::from_value(entry).expect("an entry");
        seed_catalog(&url, NEW_VERSION, &[entry])
            .await
            .expect("the new version is seeded");
        let stamped = (grants(&admin, PLAYER).await, grants(&admin, DEV).await);
        let starters: Value =
            sqlx::query_scalar("select value from app.settings where key = 'starter_cards'")
                .fetch_one(&admin)
                .await
                .expect("the starter cards read back");
        active_person(&admin, LATER).await;
        let later = grants(&admin, LATER).await;

        // Put back what the case changed before asserting, so a failure leaves the next case its
        // tables, its fixture catalog and its stamp.
        sqlx::raw_sql(crate::store::contract::TRUNCATE)
            .execute(&admin)
            .await
            .expect("the tables are emptied again");
        sqlx::query("delete from public.cards where id = $1")
            .bind(NEW_CARD)
            .execute(&admin)
            .await
            .expect("the new card is removed");
        sqlx::query("update app.settings set value = to_jsonb($1::text) where key = 'catalog_version'")
            .bind(FIXTURE_VERSION)
            .execute(&admin)
            .await
            .expect("the stamp is put back");
        admin.close().await;

        assert_eq!(
            stamped,
            (0, 0),
            "(the player's, the dev account's) grants of the new card"
        );
        assert_eq!(
            starters,
            json!(STARTER_CARDS),
            "seed-catalog writes the starter cards"
        );
        assert_eq!(
            later, 1,
            "an account activated after the stamp is granted the starter card"
        );
    }
}
