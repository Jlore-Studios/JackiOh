//! SPEC §5.1's one catalog query, the typed wrapper card scripts import; the filter lives in
//! `crates/engine/src/catalog.rs`. `tests/cross/query.rs` proves it: tokens out unless asked (R380,
//! R382), the generating card out when asked (R387, B2.2), printed costs read out of play (R65), §5
//! index order so a seeded draw replays (§9.3, R58, R60), registered cards only. `spec/CARDS.md` shows
//! [`POOLS`] (#3804).

use jackioh_engine::config::MINION_ODDS;
use jackioh_engine::prelude::{Value, json};
use jackioh_engine::{
    CardDef, CardType, CatalogQueryArgs, KeywordKind, OneOrMany, PrintedRarity, Rarity, SetName, Tag,
};

/// §5.1's query arguments, plus the engine's `defId` and `token` for a pool named card by card. `tags`
/// means every listed tag, `notTags` none; `{}` is the whole non-token catalog.
pub type CardQuery = CatalogQueryArgs;

/// §5.1's single pool source, in §5 index order; random picks use `rng` (CLAUDE.md rule 4). A
/// generating card wants `pool()`, so its own definition cannot come back out.
pub fn query(args: &CardQuery) -> Vec<&'static CardDef> {
    jackioh_engine::catalog::query(args)
}

/// R6369000: `query` over every set, the format game's preference not yet applied, for a pool drawn through
/// `pick_unique` or `pick_generated_unique`, which prefer the format and top up past it.
pub fn query_whole(args: &CardQuery) -> Vec<&'static CardDef> {
    jackioh_engine::catalog::query_whole(args)
}

/// R6369000: `pool` over every set, as `query_whole`.
pub fn pool_whole(own_id: &str, args: &CardQuery) -> Vec<&'static CardDef> {
    pool_with(own_id, args, true)
}

fn pool_with(own_id: &str, args: &CardQuery, whole: bool) -> Vec<&'static CardDef> {
    let args = jackioh_engine::catalog::excluding_def_id(None, args, Some(own_id));
    if whole { query_whole(&args) } else { query(&args) }
}

/// `query` with `own_id` added to `excludeDefId`, not replacing what the caller passed (R387).
///
/// ```text
/// pool("core-057", { tags: ["KY"] })         // #57 Conjure KY  -> Core #31, #51, #82
/// pool("core-083", { rarity: "Legendary" })  // #83 Transmogulate (R35) -> Core #52, #85, #87, #92, #93, #95
/// pool("core-067", { type: TRAP_TYPES })     // #67 Zoomerbin Oomen -> Core #18, #41, #60, #71, #85, #96
/// ```
pub fn pool(own_id: &str, args: &CardQuery) -> Vec<&'static CardDef> {
    pool_with(own_id, args, false)
}

/// For a card that acts on every member of a pool, one of each (S #4.6, S #154).
pub fn pool_ids(args: &CardQuery) -> Vec<String> {
    query(args).into_iter().map(|def| def.id.clone()).collect()
}

/// R1444 (MD-G1): non-token cards printing Lucky on either face or flipping a coin, from the sets that
/// ship (R1420).
pub fn luck_based() -> CardQuery {
    CardQuery {
        luck_based: Some(true),
        ..CardQuery::default()
    }
}

/// R1178001: non-token cards printing two prices, from the sets that ship (R1420).
pub fn embiggen_cards() -> CardQuery {
    CardQuery {
        embiggen: Some(true),
        ..CardQuery::default()
    }
}

/// R1878000: non-token cards printing Starship Piece on the base face, so not the Dormant Starship
/// (R1857001). Naming the set reaches the pieces while it is held (R1420).
pub fn starship_pieces() -> CardQuery {
    CardQuery {
        set: Some(OneOrMany::One(SetName::Stinkyscape)),
        keywords: Some(vec![KeywordKind::StarshipPiece]),
        ..CardQuery::default()
    }
}

/// R278: non-token Jlockeed cards from the sets that ship (R380, R1420); the drawer leaves itself out
/// (R387).
pub fn jlockeed_cards() -> CardQuery {
    CardQuery {
        tags: Some(vec![Tag::Jlockeed]),
        ..CardQuery::default()
    }
}

/// R278: `jlockeed_cards` narrowed to Units (R380, R1420).
pub fn jlockeed_units() -> CardQuery {
    CardQuery {
        type_: Some(OneOrMany::One(CardType::Unit)),
        ..jlockeed_cards()
    }
}

/// R7783002 (VG #129, #130): "random Vainglorious Units", the set's non-token Units; naming the set reaches
/// them whether or not it ships (R1420).
pub fn vainglorious_units() -> CardQuery {
    CardQuery {
        set: Some(OneOrMany::One(SetName::Vainglorious)),
        type_: Some(OneOrMany::One(CardType::Unit)),
        ..CardQuery::default()
    }
}

/// R1862002: Stinkyscape's Weapon-tagged cards of `rarity`; naming the set reaches them whether or not
/// it ships (R1420).
pub fn weapons_of(rarity: Rarity) -> CardQuery {
    CardQuery {
        set: Some(OneOrMany::One(SetName::Stinkyscape)),
        tags: Some(vec![Tag::Weapon]),
        rarity: Some(OneOrMany::One(rarity)),
        ..CardQuery::default()
    }
}

/// R1421: every Prime card, each a token, which a pool naming the tag reaches.
pub fn prime_cards() -> CardQuery {
    CardQuery {
        tags: Some(vec![Tag::Prime]),
        ..CardQuery::default()
    }
}

/// R7782000 (VG2's Disciple pairs): each Heroic card and the Disciple that prints "Disciple of" it, by catalog
/// id, in the list's order.
pub const DISCIPLE_OF: &[(&str, &str)] = &[
    ("vainglorious-038", "vainglorious-179"),
    ("vainglorious-044", "vainglorious-123"),
    ("vainglorious-054", "vainglorious-124"),
    ("vainglorious-069", "vainglorious-097"),
    ("vainglorious-106", "vainglorious-107"),
    ("vainglorious-177", "vainglorious-178"),
    ("vaingloriousplus-011", "vaingloriousplus-012"),
    ("vainglorious-096-1", "vainglorious-096-2"),
];

/// R7782000: the Disciple of `heroic` (its catalog id), if it has one.
pub fn disciple_of(heroic: &str) -> Option<&'static str> {
    DISCIPLE_OF
        .iter()
        .find(|(of, _)| *of == heroic)
        .map(|(_, disciple)| *disciple)
}

/// R7782000 (VG2): the non-token Heroic cards, from the sets that ship (R380, R1420).
pub fn heroic_cards() -> CardQuery {
    CardQuery {
        tags: Some(vec![Tag::Heroic]),
        ..CardQuery::default()
    }
}

/// R7782000 (VG2): the non-token Disciples, from the sets that ship (R380, R1420).
pub fn disciples() -> CardQuery {
    CardQuery {
        tags: Some(vec![Tag::Disciple]),
        ..CardQuery::default()
    }
}

/// R7782007 (VG #107 Professor's Pet): the Books that never harm their caster: the non-token Book Spells, from
/// the sets that ship (R380, R1420), that deal no damage (R1748001), less Classic #29 Book of Vital Kill (it
/// ends its caster's turn) and Classic+ #72 Book of Nerf (its Nerf may land on its caster's own).
pub fn helpful_books() -> CardQuery {
    CardQuery {
        type_: Some(OneOrMany::One(CardType::Spell)),
        tags: Some(vec![Tag::Book]),
        deals_damage: Some(false),
        exclude_def_id: Some(OneOrMany::Many(vec![
            "classic-029".to_string(),
            "classicplus-072".to_string(),
        ])),
        ..CardQuery::default()
    }
}

/// R3869000: Terminus cards and tokens from the sets that ship (R380, R1420). Terminus is no
/// `POOL_TOKEN_TAGS` tag (R382), so the pool asks for its tokens.
pub fn terminus_cards() -> CardQuery {
    CardQuery {
        tags: Some(vec![Tag::Terminus]),
        with_tokens: Some(true),
        ..CardQuery::default()
    }
}

/// R3869001: the Call to Chaos editions from the sets that ship (R380, R1420); cards, as the ruling
/// reads, and no token carries the tag.
pub fn call_to_chaos_editions() -> CardQuery {
    CardQuery {
        tags: Some(vec![Tag::CallToChaos]),
        ..CardQuery::default()
    }
}

/// S #137.1 to #137.4: the Land, Sea, Air and Space Doctrines, in §5 index order (R8851000).
pub const WAR_DOCTRINES: [&str; 4] = [
    "stinkyscape-137-1",
    "stinkyscape-137-2",
    "stinkyscape-137-3",
    "stinkyscape-137-4",
];

/// R8851000: exactly the cards `ids` names; naming them reaches a held set (R1420) and a token.
fn named(ids: &[&str]) -> CardQuery {
    CardQuery {
        def_id: Some(OneOrMany::Many(ids.iter().map(|id| (*id).to_string()).collect())),
        ..CardQuery::default()
    }
}

/// R3869001, R8851000: the War Doctrine tokens (R1857002), named card by card.
pub fn war_doctrines() -> CardQuery {
    named(&WAR_DOCTRINES)
}

/// R5680001: the non-token cards tagged Miner, from the sets that ship.
pub fn miners() -> CardQuery {
    CardQuery {
        tags: Some(vec![Tag::Miner]),
        ..CardQuery::default()
    }
}

/// R7778003: the Traces, VG #155 to #159: the Trace-tagged cards of the Vainglorious set; naming the set
/// reaches them whether or not it ships (R1420).
pub fn traces() -> CardQuery {
    CardQuery {
        set: Some(OneOrMany::One(SetName::Vainglorious)),
        tags: Some(vec![Tag::Trace]),
        ..CardQuery::default()
    }
}

/// R5680001: [`miners`]' ids, in §5 index order.
pub fn miner_ids() -> Vec<String> {
    pool_ids(&miners())
}

/// R1420: the held set's Mineral-tagged cards (not Miner units).
pub fn minerals() -> CardQuery {
    CardQuery {
        set: Some(OneOrMany::One(SetName::StinkyscapePlus)),
        tags: Some(vec![Tag::Mineral]),
        ..CardQuery::default()
    }
}

/// R1420: the held set's Mindustrial-tagged cards.
pub fn mindustrial_cards() -> CardQuery {
    CardQuery {
        set: Some(OneOrMany::One(SetName::StinkyscapePlus)),
        tags: Some(vec![Tag::Mindustrial]),
        ..CardQuery::default()
    }
}

/// R7779000 (VG #163 to #167): a Roll Lock: its Spell, its lane's word, the two Losers it summons and the six
/// Units it adds, in its text's order.
pub struct RollLock {
    pub id: &'static str,
    pub lane: &'static str,
    pub loser: &'static str,
    pub mobile_loser: &'static str,
    pub units: [&'static str; 6],
}

/// R7779000: the five Roll Locks, Top to Bot, lanes 1 to 5 (#168's "perfect team").
pub const ROLL_LOCKS: [RollLock; 5] = [
    RollLock {
        id: "vainglorious-163", // Roll Lock: Top
        lane: "Top",
        loser: "classicplus-019-1",         // Top Loser
        mobile_loser: "vainglorious-004-1", // Top Mobile Loser
        units: [
            "vainglorious-038", // Miho
            "vainglorious-035", // Grumpjaw
            "vainglorious-125", // Blackfeather
            "vainglorious-153", // Rona
            "vainglorious-033", // Glaive
            "vainglorious-162", // Joule
        ],
    },
    RollLock {
        id: "vainglorious-164", // Roll Lock: Jungle
        lane: "Jungle",
        loser: "classicplus-019-2",         // Jungle Loser
        mobile_loser: "vainglorious-004-2", // Jungle Mobile Loser
        units: [
            "vainglorious-017", // Krul
            "vainglorious-034", // Taka
            "vainglorious-040", // Alpha
            "vainglorious-052", // Koshka
            "vainglorious-044", // Catherine
            "vainglorious-177", // Malene
        ],
    },
    RollLock {
        id: "vainglorious-165", // Roll Lock: Mid
        lane: "Mid",
        loser: "classicplus-019-3",         // Mid Loser
        mobile_loser: "vainglorious-004-3", // Mid Mobile Loser
        units: [
            "vainglorious-013", // Ishtar
            "vainglorious-154", // Petal
            "vainglorious-018", // Celeste
            "vainglorious-066", // Baron
            "vainglorious-151", // Skaarf
            "vainglorious-106", // Lyra
        ],
    },
    RollLock {
        id: "vainglorious-166", // Roll Lock: Support
        lane: "Support",
        loser: "classicplus-019-4",         // Support Loser
        mobile_loser: "vainglorious-004-4", // Support Mobile Loser
        units: [
            "vainglorious-016", // Lance
            "vainglorious-037", // Ardan
            "vainglorious-061", // Churnwalker
            "vainglorious-069", // Yates
            "vainglorious-094", // Phinn
            "vainglorious-152", // Lorelai
        ],
    },
    RollLock {
        id: "vainglorious-167", // Roll Lock: Bot
        lane: "Bot",
        loser: "classicplus-019-5",         // Bot Loser
        mobile_loser: "vainglorious-004-5", // Bot Mobile Loser
        units: [
            "vainglorious-063", // Kestrel
            "vainglorious-072", // Ringo
            "vainglorious-073", // Baptiste
            "vainglorious-084", // SAW
            "vainglorious-054", // Viola
            "vainglorious-067", // Vox
        ],
    },
];

/// R9663013 (VG+ #4): Roll Lock: River, the sixth, of no lane: its six are Roll Lock cards, and it joins no
/// perfect team (#168).
pub const RIVER: RollLock = RollLock {
    id: "vaingloriousplus-004", // Roll Lock: River
    lane: "River",
    loser: "vaingloriousplus-004-1",        // River Loser
    mobile_loser: "vaingloriousplus-004-2", // River Mobile Loser
    units: [
        "vaingloriousplus-003", // Skye
        "vaingloriousplus-005", // Mr. Vamos
        "vaingloriousplus-007", // Clove
        "vaingloriousplus-011", // Jafka
        "vaingloriousplus-001", // Ozo
        "vaingloriousplus-008", // Brim Stoner
    ],
};

/// R9663013: every Roll Lock, the five lanes' then River.
pub fn every_roll_lock() -> impl Iterator<Item = &'static RollLock> {
    ROLL_LOCKS.iter().chain(std::iter::once(&RIVER))
}

/// R7779000: the Roll Lock whose Spell is `id`.
pub fn roll_lock(id: &str) -> &'static RollLock {
    every_roll_lock()
        .find(|lock| lock.id == id)
        .unwrap_or_else(|| panic!("{id} is no Roll Lock (R7779000)"))
}

/// R7779000: "a Unit of Roll Lock: <lane>", its six named card by card; naming them reaches the held set
/// (R1420).
pub fn roll_lock_units(lock: &RollLock) -> CardQuery {
    CardQuery {
        def_id: Some(OneOrMany::Many(
            lock.units.iter().map(|id| id.to_string()).collect(),
        )),
        ..CardQuery::default()
    }
}

/// R7779000 (#173, #174): "a Roll Lock Unit", any Roll Lock's (R9663013), one draw over them all.
pub fn every_roll_lock_unit() -> CardQuery {
    CardQuery {
        def_id: Some(OneOrMany::Many(
            every_roll_lock()
                .flat_map(|lock| lock.units.iter().map(|id| id.to_string()))
                .collect(),
        )),
        ..CardQuery::default()
    }
}

/// R7779005 (#176): the non-token Units printing Frenzy, from the sets that ship (R380, R1420).
pub fn frenzy_units() -> CardQuery {
    CardQuery {
        type_: Some(OneOrMany::One(CardType::Unit)),
        keywords: Some(vec![KeywordKind::Frenzy]),
        ..CardQuery::default()
    }
}

/// R7774002 (VG #136 Shoe Seller): the Boots, every non-token Item whose name holds "Boots", from the sets
/// that ship (R380, R1420).
pub fn boots() -> CardQuery {
    CardQuery {
        tags: Some(vec![Tag::Item]),
        name_contains: Some(BOOTS_NAME.to_string()),
        ..CardQuery::default()
    }
}

/// R7774002: the word a Boots card's name holds.
pub const BOOTS_NAME: &str = "Boots";

/// R1881000: "Common or Rare".
pub const COMMON_OR_RARE: [PrintedRarity; 2] = [PrintedRarity::Common, PrintedRarity::Rare];

/// R3565001, R8851000: the Automa Units, S+ #110 Dagger to #127 Corvus, in §5 index order; no token among them.
pub const AUTOMA: [&str; 18] = [
    "stinkyscapeplus-110",
    "stinkyscapeplus-111",
    "stinkyscapeplus-112",
    "stinkyscapeplus-113",
    "stinkyscapeplus-114",
    "stinkyscapeplus-115",
    "stinkyscapeplus-116",
    "stinkyscapeplus-117",
    "stinkyscapeplus-118",
    "stinkyscapeplus-119",
    "stinkyscapeplus-120",
    "stinkyscapeplus-121",
    "stinkyscapeplus-122",
    "stinkyscapeplus-123",
    "stinkyscapeplus-124",
    "stinkyscapeplus-125",
    "stinkyscapeplus-126",
    "stinkyscapeplus-127",
];

/// R3565001, R8851000: Scepter, Antumbra, Quad, Sei and Vela, once the Automa-δ cards.
pub const AUTOMA_DELTA: [&str; 5] = [
    "stinkyscapeplus-113",
    "stinkyscapeplus-118",
    "stinkyscapeplus-122",
    "stinkyscapeplus-124",
    "stinkyscapeplus-126",
];

/// R3565001, R8851000: Reign, Eclipse, Oct, Omura and Corvus, once the Automa-Ω cards.
pub const AUTOMA_OMEGA: [&str; 5] = [
    "stinkyscapeplus-114",
    "stinkyscapeplus-119",
    "stinkyscapeplus-123",
    "stinkyscapeplus-125",
    "stinkyscapeplus-127",
];

/// R1881000, R3869001: the sorted ids of `set`'s Resources that roll as one of `rarities`; one a later
/// printing adds joins it.
pub fn resources_of(set: SetName, rarities: &[PrintedRarity]) -> Vec<String> {
    let catalog = jackioh_engine::catalog::registered_catalog();
    jackioh_engine::resources::resource_def_ids()
        .into_iter()
        .filter(|id| {
            catalog.get(id).is_some_and(|def| {
                def.set == set
                    && def
                        .resource
                        .is_some_and(|resource| rarities.contains(&resource.rarity))
            })
        })
        .collect()
}

/// R7768000: lower-cased.
pub const SPELL_DAMAGE_WORDS: &str = "spell damage";

/// R7768000: a damaging Spell (R1748001), or a card either face of which names Spell Damage.
pub fn benefits_from_spell_damage(def: &CardDef) -> bool {
    (def.type_ == CardType::Spell && def.deals_damage == Some(true))
        || [&def.base, &def.radiant].into_iter().any(|face| {
            face.text.to_lowercase().contains(SPELL_DAMAGE_WORDS)
                || face
                    .keywords
                    .iter()
                    .any(|keyword| keyword.kind() == KeywordKind::SpellDamage)
        })
}

/// R7768001: prints Lucky or Crit, flips a coin, rolls a die, or its script rolls with luck (`LUCK_ROLLERS`).
pub fn benefits_from_luck(def: &CardDef) -> bool {
    jackioh_engine::catalog::rolls_dice_or_coins(def)
        || [&def.base, &def.radiant].into_iter().any(|face| {
            face.keywords
                .iter()
                .any(|keyword| keyword.kind() == KeywordKind::Crit)
        })
        || crate::LUCK_ROLLERS.binary_search(&def.id.as_str()).is_ok()
}

/// R7768000: the deckable cards `keep` passes, by `defId`; none matches nothing, as an empty `defId` would not.
fn deckable_where(keep: fn(&CardDef) -> bool) -> CardQuery {
    let ids: Vec<String> = jackioh_engine::catalog::registered_catalog()
        .values()
        .filter(|def| jackioh_engine::catalog::deckable(def) && keep(def))
        .map(|def| def.id.clone())
        .collect();
    if ids.is_empty() {
        return CardQuery {
            any_of: Some(Vec::new()),
            ..CardQuery::default()
        };
    }
    CardQuery {
        def_id: Some(OneOrMany::Many(ids)),
        ..CardQuery::default()
    }
}

/// R7768000 (VG #104, #201): "cards that benefit from Spell Damage".
pub fn benefit_from_spell_damage() -> CardQuery {
    deckable_where(benefits_from_spell_damage)
}

/// R7768001 (VG #105, #170, #202): "luck-based cards", wider than R1444's [`luck_based`].
pub fn benefit_from_luck() -> CardQuery {
    deckable_where(benefits_from_luck)
}

/// R9180000: M #81, C #24, S #158 and S #46, which read luck from #9180 on.
const JOINED_BY_9180: [&str; 4] = [
    "meditative-081",
    "classic-024",
    "stinkyscape-158",
    "stinkyscape-046",
];

/// R9180000, R767000: the luck-based pool of before #9180, for the kept scripts of VG #105, #170 and #202.
pub fn benefit_from_luck_before_9180() -> CardQuery {
    deckable_where(|def| !JOINED_BY_9180.contains(&def.id.as_str()) && benefits_from_luck(def))
}

/// R8905000, R767000: the pool of before #8905, the same three's: less #8905's two and #9180's four.
pub fn benefit_from_luck_before_8905() -> CardQuery {
    deckable_where(|def| {
        !matches!(def.id.as_str(), "meditative-021" | "core-042")
            && !JOINED_BY_9180.contains(&def.id.as_str())
            && benefits_from_luck(def)
    })
}

/// R7768003 (VG #217): changed in `FREQUENTLY_CHANGED_MIN` versions or more, with a past version to offer.
pub fn changed_frequently(def: &CardDef) -> bool {
    crate::patch_history::text_or_number_changes(&def.id) >= jackioh_engine::config::FREQUENTLY_CHANGED_MIN
        && !jackioh_engine::catalog::past_ids_of(&def.id).is_empty()
}

/// R7768003: the cards that changed frequently.
pub fn frequently_changed() -> CardQuery {
    deckable_where(changed_frequently)
}

/// R7768003: `card`'s past versions alone (R3538002).
pub fn past_versions_of(card: &str) -> CardQuery {
    CardQuery {
        def_id: Some(OneOrMany::One(card.to_string())),
        past: Some(jackioh_engine::catalog::PastPool::Only),
        ..CardQuery::default()
    }
}

/// R7775000 (VG #141 to #144): the Treants, named card by card (no tag names them); naming the set reaches them
/// while it is held (R1420).
pub const TREANTS: [&str; 4] = [
    "vainglorious-141",
    "vainglorious-142",
    "vainglorious-143",
    "vainglorious-144",
];

/// R7775000 (VG #145 to #147, #192): the Treants, in §5 index order.
pub fn treants() -> CardQuery {
    CardQuery {
        set: Some(OneOrMany::One(SetName::Vainglorious)),
        def_id: Some(OneOrMany::Many(
            TREANTS.iter().map(|id| (*id).to_string()).collect(),
        )),
        ..CardQuery::default()
    }
}

/// R7775000: [`treants`]' ids, in §5 index order, for "each Treant".
pub fn treant_ids() -> Vec<String> {
    pool_ids(&treants())
}

/// R7781006 (VG #122 Questing Adventurer): the Quests, every non-token Field Spell tagged Quest of the sets
/// that ship (R380, R1420).
pub fn quests() -> CardQuery {
    CardQuery {
        type_: Some(OneOrMany::One(CardType::FieldSpell)),
        tags: Some(vec![Tag::Quest]),
        ..CardQuery::default()
    }
}

/// R7781007 (VG #96 Hero's Journey): the non-token Disciples of `rarity`; naming the set reaches them whether
/// or not it ships (R1420), as the Disciples are all Vainglorious.
pub fn disciples_of(rarity: Rarity) -> CardQuery {
    CardQuery {
        set: Some(OneOrMany::One(SetName::Vainglorious)),
        tags: Some(vec![Tag::Disciple]),
        rarity: Some(OneOrMany::One(rarity)),
        ..CardQuery::default()
    }
}

/// Each a part of the Disciples' pool: Hero's Journey's two draws.
const DISCIPLE_RARITIES: [Rarity; 2] = [Rarity::Epic, Rarity::Legendary];

/// R7781007: the Heroic card `disciple` is Disciple of.
pub fn heroic_of(disciple: &str) -> Option<&'static str> {
    DISCIPLE_OF
        .iter()
        .find(|(_, id)| *id == disciple)
        .map(|(heroic, _)| *heroic)
}

/// R7781012 (VG #96.1 The Last Hero's Static Lullaby): the "Elusive Terminus cards", every token tagged
/// Terminus, from the sets that ship (R1420).
pub fn terminus_tokens() -> CardQuery {
    CardQuery {
        tags: Some(vec![Tag::Terminus, Tag::Token]),
        with_tokens: Some(true),
        ..CardQuery::default()
    }
}

/// A random pool `spec/CARDS.md` lists (#3804), which `cargo jackioh spec index` writes from this
/// table so that no spec row lists its members or its cards by hand.
pub struct NamedPool {
    /// Its heading in `spec/CARDS.md`, linked as `[[CARDS#<name>]]`.
    pub name: &'static str,
    /// What decides its members, in the spec's words, rulings as plain text (`R1444`): `spec/CARDS.md`
    /// holds no `[[…]]` link for `spec check` to resolve.
    pub rule: &'static str,
    /// What a script calls to draw from it; every script calling it is a card of the pool.
    pub call: &'static str,
    /// Its members by part, each with its label (`""` for a one-part pool).
    pub parts: fn() -> PoolParts,
}

pub type PoolParts = Vec<(&'static str, Vec<&'static CardDef>)>;

/// One part, the whole pool.
fn whole(args: CardQuery) -> PoolParts {
    vec![("", query(&args))]
}

/// Each a part of the Weapons' pool.
const WEAPON_RARITIES: [Rarity; 3] = [Rarity::Rare, Rarity::Epic, Rarity::Legendary];

/// Every pool `spec/CARDS.md` lists, in its order (#3804); a spec row states a pool's rule and links
/// its heading rather than list its cards.
pub const POOLS: &[NamedPool] = &[
    NamedPool {
        name: "luck-based",
        rule: "The Luck-based cards (R1444): every non-token card that prints Lucky on either face or whose text says \"Flip a coin\", read off the definition, from the sets that ship (R380, R1420).",
        call: "luck_based",
        parts: || whole(luck_based()),
    },
    NamedPool {
        name: "benefit-from-spell-damage",
        rule: "The cards that benefit from Spell Damage (R7768000): every non-token Spell that deals damage (R1748001) and every non-token card either face of which names Spell Damage, in its text or as its keyword, from the sets that ship (R380, R1420).",
        call: "benefit_from_spell_damage",
        parts: || whole(benefit_from_spell_damage()),
    },
    NamedPool {
        name: "benefit-from-luck",
        rule: "The cards that benefit from luck (R7768001): every non-token card either face of which prints Lucky or Crit, flips a coin or rolls a die, or whose script rolls with its card's luck, from the sets that ship (R380, R1420).",
        call: "benefit_from_luck",
        parts: || whole(benefit_from_luck()),
    },
    NamedPool {
        name: "vainglorious-units",
        rule: "The Vainglorious Units (R7783002): every non-token Unit of the Vainglorious set, whether or not it ships (R1420).",
        call: "vainglorious_units",
        parts: || whole(vainglorious_units()),
    },
    NamedPool {
        name: "frequently-changed",
        rule: "The cards that changed frequently (R7768003): every non-token card from the sets that ship whose shipped history changed its text or numbers in 3 versions or more and that has a past version that plays differently (R3538002).",
        call: "frequently_changed",
        parts: || whole(frequently_changed()),
    },
    NamedPool {
        name: "quests",
        rule: "The Quests (R7781006): every non-token Field Spell tagged Quest, from the sets that ship (R380, R1420).",
        call: "quests",
        parts: || whole(quests()),
    },
    NamedPool {
        name: "disciples-by-rarity",
        rule: "The Disciples by rarity (R7781007): every non-token Vainglorious card tagged Disciple of the rarity the text names, the pool naming its set (R1420).",
        call: "disciples_of",
        parts: || {
            DISCIPLE_RARITIES
                .iter()
                .map(|rarity| (rarity.as_str(), query(&disciples_of(*rarity))))
                .collect()
        },
    },
    NamedPool {
        name: "embiggen",
        rule: "The embiggen cards (R1178001): every non-token card that prints two prices, from the sets that ship.",
        call: "embiggen_cards",
        parts: || whole(embiggen_cards()),
    },
    NamedPool {
        name: "starship-pieces",
        rule: "The Starship Pieces (R1878000): every non-token Stinkyscape card that prints Starship Piece on its base face, which leaves out the Dormant Starship (R1857001).",
        call: "starship_pieces",
        parts: || whole(starship_pieces()),
    },
    NamedPool {
        name: "jlockeed",
        rule: "The Jlockeed cards (R278): every non-token card tagged Jlockeed, from the sets that ship (R380, R1420); the card drawing it leaves itself out (R387).",
        call: "jlockeed_cards",
        parts: || whole(jlockeed_cards()),
    },
    NamedPool {
        name: "jlockeed-units",
        rule: "The Jlockeed Units (R278): every non-token Unit tagged Jlockeed, from the sets that ship (R380, R1420).",
        call: "jlockeed_units",
        parts: || whole(jlockeed_units()),
    },
    NamedPool {
        name: "weapons",
        rule: "The Weapons (R1862002): the Weapon-tagged Stinkyscape cards of the rarity the text names, the pool naming its set (R1420).",
        call: "weapons_of",
        parts: || {
            WEAPON_RARITIES
                .iter()
                .map(|rarity| (rarity.as_str(), query(&weapons_of(*rarity))))
                .collect()
        },
    },
    NamedPool {
        name: "prime",
        rule: "The Prime cards (R1421): every card tagged Prime, each a token, which a pool that names the tag reaches.",
        call: "prime_cards",
        parts: || whole(prime_cards()),
    },
    NamedPool {
        name: "terminus",
        rule: "The Terminus cards (R3869000): every card and token tagged Terminus, from the sets that ship (R380, R1420).",
        call: "terminus_cards",
        parts: || whole(terminus_cards()),
    },
    NamedPool {
        name: "terminus-tokens",
        rule: "The Terminus tokens (R7781012): every token tagged Terminus, from the sets that ship (R1420).",
        call: "terminus_tokens",
        parts: || whole(terminus_tokens()),
    },
    NamedPool {
        name: "call-to-chaos",
        rule: "The Call to Chaos editions (R3869001): every card tagged Call to Chaos, from the sets that ship (R380, R1420).",
        call: "call_to_chaos_editions",
        parts: || whole(call_to_chaos_editions()),
    },
    NamedPool {
        name: "war-doctrines",
        rule: "The War Doctrines (R3869001): Stinkyscape #137.1 Land Doctrine to #137.4 Space Doctrine (R1857002), named card by card (R8851000).",
        call: "war_doctrines",
        parts: || whole(war_doctrines()),
    },
    NamedPool {
        name: "miners",
        rule: "The Miners (R5680001): every non-token card tagged Miner, from the sets that ship (R380, R1420).",
        call: "miners",
        parts: || whole(miners()),
    },
    NamedPool {
        name: "roll-lock-units",
        rule: "Each Roll Lock's Units (R7779000): the six Units its text lists, named card by card, Top to Bot, then River (R9663013); \"a Roll Lock Unit\" is any of the thirty-six.",
        call: "roll_lock_units",
        parts: || {
            every_roll_lock()
                .map(|lock| (lock.lane, query(&roll_lock_units(lock))))
                .collect()
        },
    },
    NamedPool {
        name: "frenzy-units",
        rule: "The Frenzy Units (R7779005): every non-token Unit printing Frenzy, from the sets that ship (R380, R1420).",
        call: "frenzy_units",
        parts: || whole(frenzy_units()),
    },
    NamedPool {
        name: "traces",
        rule: "The Traces (R7778003): the Trace-tagged cards of the Vainglorious set, VG #155 to #159, the pool naming its set (R1420).",
        call: "traces",
        parts: || whole(traces()),
    },
    NamedPool {
        name: "boots",
        rule: "The Boots (R7774002): every non-token Item whose name holds \"Boots\", from the sets that ship (R380, R1420).",
        call: "boots",
        parts: || whole(boots()),
    },
    NamedPool {
        name: "heroic-cards",
        rule: "The Heroic cards (R7782000): every non-token card tagged Heroic, from the sets that ship (R380, R1420).",
        call: "heroic_cards",
        parts: || whole(heroic_cards()),
    },
    NamedPool {
        name: "disciples",
        rule: "The Disciples (R7782000): every non-token card tagged Disciple, from the sets that ship (R380, R1420).",
        call: "disciples",
        parts: || whole(disciples()),
    },
    NamedPool {
        name: "helpful-books",
        rule: "The helpful Books (R7782007): every non-token Book Spell that deals no damage (R1748001), from the sets that ship (R380, R1420), less Classic #29 Book of Vital Kill and Classic+ #72 Book of Nerf.",
        call: "helpful_books",
        parts: || whole(helpful_books()),
    },
    NamedPool {
        name: "common-or-rare-stinkyscape-resources",
        rule: "The Common and Rare Stinkyscape Resources (R1881000, R3869001): every Stinkyscape Resource that rolls as Common or Rare.",
        call: "resources_of",
        parts: || {
            let catalog = jackioh_engine::catalog::registered_catalog();
            vec![(
                "",
                resources_of(SetName::Stinkyscape, &COMMON_OR_RARE)
                    .iter()
                    .filter_map(|id| catalog.get(id))
                    .collect(),
            )]
        },
    },
    NamedPool {
        name: "resources",
        rule: "The Resources (R1840002): every Resource the catalog holds that rolls (R5680002), shipped or not, rolled over the rarities they hold; a gain that names its own pool rolls over that one.",
        call: "gain_resources",
        parts: || {
            let ids = jackioh_engine::resources::resource_def_ids();
            vec![(
                "",
                jackioh_engine::catalog::registered_catalog()
                    .values()
                    .filter(|def| ids.contains(&def.id))
                    .collect(),
            )]
        },
    },
    NamedPool {
        name: "treants",
        rule: "The Treants (R7775000): Vainglorious #141 Gold Treant, #142 Healing Treant, #143 Crystal Treant and #144 Weapon Treant, named card by card.",
        call: "treants",
        parts: || whole(treants()),
    },
    NamedPool {
        name: "minions",
        rule: "The Minions (R7776000): Vainglorious #180.1 to #180.4, each \"random Minion\" one weighted roll of `MINION_ODDS`, 40%, 40%, 15% and 5% from Stabby to Captain, net luck keeping the rarer.",
        call: "roll_random_minion_ids",
        parts: || {
            let catalog = jackioh_engine::catalog::registered_catalog();
            vec![(
                "",
                MINION_ODDS
                    .iter()
                    .filter_map(|odds| catalog.get(odds.def_id))
                    .collect(),
            )]
        },
    },
];

/// The backrow types, read as a set (SPEC §8 #51, #85/R61, R35): the engine's list.
pub use jackioh_engine::catalog::BACKROW_TYPES;
/// Both trap types, for a pool or filter saying "Trap" (SPEC §8 #51, #85/R61, R35): the engine's list.
pub use jackioh_engine::catalog::TRAP_TYPES;

/// R65's out-of-play cost: 0 for X-cost, an embiggen card's base price, else its printed cost. `cost`
/// and `costRange` compare it, and a script sorting, bracketing or counting costs out of play uses it;
/// the in-play number is `mana::effective_cost`.
pub use jackioh_engine::catalog::query_cost;

// Never sort, filter or de-duplicate a pool after `query`: §5.1 forbids duplicating the filter.

/// `args` with the Temporary N it gives each card it adds. 1 stays the plain keyword, no count, as the cards
/// that print "Temporary 1" gave it before the number was declared (R8854001, R767000).
pub fn with_temporary(mut args: Value, n: i32) -> Value {
    if n == 1 {
        args["temporary"] = json!(true);
    } else {
        args["temporaryCount"] = json!(n);
    }
    args
}
