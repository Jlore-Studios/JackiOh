//! SPEC §5.1's one catalog query, the typed wrapper card scripts import; the filter lives in
//! `crates/engine/src/catalog.rs`. `tests/cross/query.rs` proves it: tokens out unless asked (R380,
//! R382), the generating card out when asked (R387, B2.2), printed costs read out of play (R65), §5
//! index order so a seeded draw replays (§9.3, R58, R60), registered cards only. `spec/CARDS.md` shows
//! [`POOLS`] (#3804).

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

/// R3869001: the War Doctrine tokens (R1857002) from the sets that ship.
pub fn war_doctrines() -> CardQuery {
    CardQuery {
        tags: Some(vec![Tag::WarDoctrine]),
        with_tokens: Some(true),
        ..CardQuery::default()
    }
}

/// R5680001: the non-token cards tagged Miner, from the sets that ship.
pub fn miners() -> CardQuery {
    CardQuery {
        tags: Some(vec![Tag::Miner]),
        ..CardQuery::default()
    }
}

/// R5680001: [`miners`]' ids, in §5 index order.
pub fn miner_ids() -> Vec<String> {
    pool_ids(&miners())
}

/// R1881000: "Common or Rare".
pub const COMMON_OR_RARE: [PrintedRarity; 2] = [PrintedRarity::Common, PrintedRarity::Rare];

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

/// R7768000 (VG E19): the words a face names Spell Damage with, lower-cased.
pub const SPELL_DAMAGE_WORDS: &str = "spell damage";

/// R7768000 (VG E19): whether a card benefits from Spell Damage: a Spell that deals damage (`dealsDamage`,
/// R1748001), which §4.4 step 0 raises, or a card either face of which names Spell Damage, in its text or
/// as its printed keyword.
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

/// R7768001 (VG E19): whether a card benefits from luck: a roll of it reads luck. Either face prints Lucky
/// or flips a coin (R1444), rolls a die (R5694001) or prints Crit (R5865003), or its script rolls with its
/// card's luck (`LUCK_ROLLERS`, `code_lines::rolls_with_luck`).
pub fn benefits_from_luck(def: &CardDef) -> bool {
    jackioh_engine::catalog::rolls_dice_or_coins(def)
        || [&def.base, &def.radiant].into_iter().any(|face| {
            face.keywords
                .iter()
                .any(|keyword| keyword.kind() == KeywordKind::Crit)
        })
        || crate::LUCK_ROLLERS.binary_search(&def.id.as_str()).is_ok()
}

/// R7768000, R7768001: the deckable cards (non-token, not rule-made, of an open set: R380, R1420) `keep`
/// passes, named card by card; none named matches nothing (an empty `defId` would match every card).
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

/// R7768000 (VG E19, #104, #201): "cards that benefit from Spell Damage", the non-token cards of the sets
/// that ship that `benefits_from_spell_damage` passes.
pub fn benefit_from_spell_damage() -> CardQuery {
    deckable_where(benefits_from_spell_damage)
}

/// R7768001 (VG E19, #105, #170, #202): "luck-based cards", the non-token cards of the sets that ship that
/// `benefits_from_luck` passes. Wider than R1444's [`luck_based`], which reads the text alone.
pub fn benefit_from_luck() -> CardQuery {
    deckable_where(benefits_from_luck)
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

/// R7781007: each Disciple and the Heroic card it is Disciple of (VG2's pairs), by catalog id. A Disciple's
/// script names its Heroic card too; `tests/cross/catalog.rs` holds this table to the Disciple tag.
pub const DISCIPLE_OF: &[(&str, &str)] = &[
    ("vainglorious-097", "vainglorious-069"),
    ("vainglorious-107", "vainglorious-106"),
    ("vainglorious-123", "vainglorious-044"),
    ("vainglorious-124", "vainglorious-054"),
    ("vainglorious-178", "vainglorious-177"),
    ("vainglorious-179", "vainglorious-038"),
    ("vainglorious-096-2", "vainglorious-096-1"),
];

/// R7781007: the Heroic card `disciple` is Disciple of.
pub fn heroic_of(disciple: &str) -> Option<&'static str> {
    DISCIPLE_OF
        .iter()
        .find(|(id, _)| *id == disciple)
        .map(|(_, heroic)| *heroic)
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
        name: "quests",
        rule: "The Quests (R7781006): every non-token Field Spell tagged Quest, from the sets that ship (R380, R1420).",
        call: "quests",
        parts: || whole(quests()),
    },
    NamedPool {
        name: "disciples",
        rule: "The Disciples (R7781007): every non-token Vainglorious card tagged Disciple of the rarity the text names, the pool naming its set (R1420).",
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
        rule: "The War Doctrines (R3869001): every token tagged War Doctrine (R1857002), from the sets that ship.",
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
];

/// Both trap types, for a pool or filter saying "Trap" (SPEC §8 #51, #85/R61, R35): the engine's list.
pub use jackioh_engine::catalog::TRAP_TYPES;
/// The backrow types (a Field Trap is a Trap too, §8 Conventions), read as a set; the order is the badge's
/// "Trap or Field Spell". Armed and Dangerous (R5865704), the Trickster and Gullible Treatler share it.
pub const BACKROW_TYPES: &[CardType] = &[CardType::Trap, CardType::FieldTrap, CardType::FieldSpell];

/// R65's out-of-play cost: 0 for X-cost, an embiggen card's base price, else its printed cost. `cost`
/// and `costRange` compare it, and a script sorting, bracketing or counting costs out of play uses it;
/// the in-play number is `mana::effective_cost`.
pub use jackioh_engine::catalog::query_cost;

// Never sort, filter or de-duplicate a pool after `query`: §5.1 forbids duplicating the filter.
