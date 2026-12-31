//! Every number of the dungeon run and the Assault (CLAUDE.md rule 9), each named by the plan section that
//! sets it and listed in spec §15's or §16's constants table. A strawman is to be tuned (§15.13).

use jackioh_engine::config::{
    AI_DIFFICULTY, DECK_SIZE, DRAW_EVERY_TURN, HERO_HEALTH, HUMAN_HANDICAP, Handicap, LIBRARY_CAP,
    SKIRMISH_BACKROW_UNITS,
};
use jackioh_engine::wire::{KeywordKind, PrintedRarity, SetName, Tag};

use crate::assault::AssaultUpgradeKind;
use crate::battlegrounds::{BgAugmentTier, BgTrigger};
use crate::{RunByFight, RunNodeKind, RunTier};

/// DR2: the letters of a seed.
pub const RUN_SEED_LENGTH: usize = 6;

/// DR4: the map's acts, each ending at a boss's row (a mini-boss, the final boss last).
pub const RUN_ACTS: usize = 3;
/// DR4, a strawman: rows per act before its boss's.
pub const RUN_ACT_ROWS: usize = 7;
/// R6027000: the map's rows.
pub const RUN_MAP_ROWS: usize = RUN_ACTS * (RUN_ACT_ROWS + 1);
/// DR4, a strawman: columns of the grid the rows lie on.
pub const RUN_MAP_COLUMNS: usize = 7;
/// DR4, a strawman: seeded walks up each act, each from its own first-row column.
pub const RUN_MAP_PATHS: usize = 6;
/// DR4: fewest fights on any route to the final boss, bosses counted.
pub const RUN_ROUTE_FIGHTS_MIN: i32 = 12;
/// DR4: most fights on any route to the final boss, bosses counted.
pub const RUN_ROUTE_FIGHTS_MAX: i32 = 16;
/// DR4: fewest tiles on any route to the final boss.
pub const RUN_ROUTE_TILES_MIN: i32 = 8;
/// DR4: percent chance a fight node is an elite.
pub const RUN_ELITE_PERCENT: i32 = 30;
/// DR5: percent chance a non-elite fight node is a ghost.
pub const RUN_GHOST_PERCENT: i32 = 10;
/// DR4, DR7: the weights of a tile node's kind.
pub const RUN_TILE_WEIGHTS: [(RunNodeKind, i32); 5] = [
    (RunNodeKind::Shop, 2),
    (RunNodeKind::Campfire, 2),
    (RunNodeKind::Event, 3),
    (RunNodeKind::Chest, 2),
    (RunNodeKind::Shrine, 1),
];

/// DR3: cards in a starting deck, at every level.
pub const RUN_STARTER_SIZE: usize = 10;
/// DR3: the starting deck's kinds of slot: Common, Rare, Epic, Legendary, Mythic and Anything.
pub const RUN_SLOT_COUNT: usize = 6;
/// DR3, a strawman: starting-deck slots per level from level 1, as Common, Rare, Epic, Legendary, Mythic and
/// Anything counts; each row sums to `RUN_STARTER_SIZE`.
pub const RUN_SLOT_LADDER: [[usize; RUN_SLOT_COUNT]; 6] = [
    [5, 4, 0, 0, 0, 1],
    [4, 4, 1, 0, 0, 1],
    [3, 4, 2, 0, 0, 1],
    [2, 3, 3, 1, 0, 1],
    [1, 2, 3, 2, 1, 1],
    [0, 2, 3, 2, 1, 2],
];
/// DR3: cards any starting deck may hold before extraction. Placeholders: the 20 Training Grounds Commons
/// and Rares with the fewest script lines (catalog `loc`), 14 Commons then 6 Rares in catalog order; the
/// first `RUN_STARTER_SIZE` fit level 1's slots.
pub const RUN_STARTER_CARDS: [&str; 20] = [
    "traininggrounds-001",
    "traininggrounds-002",
    "traininggrounds-004",
    "traininggrounds-006",
    "traininggrounds-007",
    "traininggrounds-008",
    "traininggrounds-011",
    "traininggrounds-017",
    "traininggrounds-020",
    "traininggrounds-023",
    "traininggrounds-042",
    "traininggrounds-043",
    "traininggrounds-044",
    "traininggrounds-047",
    "traininggrounds-048",
    "traininggrounds-050",
    "traininggrounds-051",
    "traininggrounds-054",
    "traininggrounds-058",
    "traininggrounds-059",
];
/// DR3: the start screen's named starting decks, `(id, name, theme, cards)`. Placeholders: each holds
/// `RUN_STARTER_SIZE` distinct `RUN_STARTER_CARDS` fitting level 1's slots, so any player may pick one.
pub const RUN_PRESET_DECKS: [(&str, &str, &str, [&str; RUN_STARTER_SIZE]); 3] = [
    (
        "first-charge",
        "First Charge",
        "Cheap Units that hit fast and hit hard.",
        [
            "traininggrounds-001",
            "traininggrounds-002",
            "traininggrounds-004",
            "traininggrounds-006",
            "traininggrounds-007",
            "traininggrounds-008",
            "traininggrounds-043",
            "traininggrounds-017",
            "traininggrounds-023",
            "traininggrounds-044",
        ],
    ),
    (
        "spell-tricks",
        "Spell tricks",
        "Spells and helpers that out-trick the enemy.",
        [
            "traininggrounds-011",
            "traininggrounds-042",
            "traininggrounds-058",
            "traininggrounds-059",
            "traininggrounds-002",
            "traininggrounds-006",
            "traininggrounds-020",
            "traininggrounds-050",
            "traininggrounds-017",
            "traininggrounds-023",
        ],
    ),
    (
        "hold-the-line",
        "Hold the line",
        "Tough bodies that hold the line, then win late.",
        [
            "traininggrounds-002",
            "traininggrounds-004",
            "traininggrounds-008",
            "traininggrounds-043",
            "traininggrounds-047",
            "traininggrounds-048",
            "traininggrounds-054",
            "traininggrounds-023",
            "traininggrounds-044",
            "traininggrounds-051",
        ],
    ),
];
/// DR3, DR9, a strawman: Embers each level costs over the one before (`RUN_LEVEL_EMBERS[0]` buys level 2);
/// one per `RUN_SLOT_LADDER` step.
pub const RUN_LEVEL_EMBERS: [i64; RUN_SLOT_LADDER.len() - 1] = [10, 25, 45, 70, 100];
/// DR3: most artifacts a run starts with.
pub const RUN_STARTER_ARTIFACTS_MAX: usize = 3;
/// DR3: most artifact points a run starts with.
pub const RUN_STARTER_ARTIFACT_POINTS: i32 = 8;
/// DR3: an artifact's points by tier.
pub const RUN_TIER_POINTS: [(RunTier, i32); 5] = [
    (RunTier::Bronze, 1),
    (RunTier::Silver, 2),
    (RunTier::Gold, 3),
    (RunTier::Platinum, 4),
    (RunTier::Diamond, 5),
];

/// DR5: the health a run starts with, before wins, campfires, events and passives.
pub const RUN_MAX_HP: i32 = HERO_HEALTH;
/// DR5, R3586000: the enemy tiers each act's `RUN_ACT_ROWS` rows spread over, first row lowest, last before
/// the boss highest; its boss stands one higher.
pub const RUN_ACT_TIERS: usize = 4;
// R3586000: an act's last row before its boss reaches its highest tier.
const _: () = assert!(RUN_ACT_ROWS >= RUN_ACT_TIERS);

/// R3586001: `HUMAN_HANDICAP` at this mana cap and bonus (R181), `opening` more opening cards (R182) or, if
/// below 0, fewer (R3582000), draws every `draw_every`th turn (R3582000), hero at `hero_health` (R290).
const fn tier_row(
    mana_cap: i32,
    mana_bonus: i32,
    opening: i32,
    draw_every: i32,
    hero_health: i32,
) -> Handicap {
    Handicap {
        mana_cap,
        mana_bonus,
        extra_opening_cards: if opening > 0 { opening } else { 0 },
        fewer_opening_cards: if opening < 0 { Some(-opening) } else { None },
        draw_every: if draw_every > DRAW_EVERY_TURN {
            Some(draw_every)
        } else {
            None
        },
        hero_health: Some(hero_health),
        ..HUMAN_HANDICAP
    }
}

/// R3586001: a boss's row: a practice tier's resources (`AI_DIFFICULTY`, R180), hero at `hero_health`.
const fn with_health(base: Handicap, hero_health: i32) -> Handicap {
    Handicap {
        hero_health: Some(hero_health),
        ..base
    }
}

/// DR5, R3586001, a strawman: each tier's enemy from tier 1, handicap and hero health; every fight but an
/// elite reads it (ghosts, bosses too); tiers 5, 10 and 15 are Easy's, Medium's and Hard's resources with
/// their own health; `deck_size` is not read.
pub const RUN_TIERS: [Handicap; RUN_ACTS * (RUN_ACT_TIERS + 1)] = [
    tier_row(3, 0, -2, 2, 10),               // 1
    tier_row(3, 0, -1, 2, 12),               // 2
    tier_row(4, 0, -1, 2, 14),               // 3
    tier_row(4, 0, -1, DRAW_EVERY_TURN, 16), // 4
    with_health(AI_DIFFICULTY.easy, 25),     // 5, the first mini-boss
    tier_row(4, 0, 0, DRAW_EVERY_TURN, 18),  // 6
    tier_row(5, 0, 0, DRAW_EVERY_TURN, 20),  // 7
    tier_row(5, 0, 0, DRAW_EVERY_TURN, 22),  // 8
    tier_row(5, 1, 0, DRAW_EVERY_TURN, 24),  // 9
    with_health(AI_DIFFICULTY.medium, 35),   // 10, the second mini-boss
    tier_row(5, 1, 0, DRAW_EVERY_TURN, 26),  // 11
    tier_row(6, 1, 0, DRAW_EVERY_TURN, 28),  // 12
    tier_row(6, 1, 1, DRAW_EVERY_TURN, 30),  // 13
    tier_row(7, 1, 1, DRAW_EVERY_TURN, 32),  // 14
    with_health(AI_DIFFICULTY.hard, 50),     // 15, the final boss
];
/// DR5, R3586001, a strawman: an elite's own rows, `(tier, row)`, one per tier it stands on, none weaker than
/// the one before, each stronger than that tier's `RUN_TIERS` row. Tier 1's is tier 2's (#4154); both open
/// with a whole hand (R4159000); tiers 1 to 3 cap at 5 mana (R6828000, R9280000).
pub const RUN_ELITE_TIERS: [(usize, Handicap); RUN_ACTS * RUN_ACT_TIERS] = [
    (1, tier_row(5, 0, 0, DRAW_EVERY_TURN, 20)),
    (2, tier_row(5, 0, 0, DRAW_EVERY_TURN, 20)),
    (3, tier_row(5, 0, 0, DRAW_EVERY_TURN, 20)),
    (4, tier_row(5, 0, 0, DRAW_EVERY_TURN, 22)),
    (6, tier_row(5, 0, 0, DRAW_EVERY_TURN, 24)),
    (7, tier_row(5, 1, 0, DRAW_EVERY_TURN, 26)),
    (8, tier_row(6, 1, 0, DRAW_EVERY_TURN, 28)),
    (9, tier_row(6, 1, 1, DRAW_EVERY_TURN, 30)),
    (11, tier_row(6, 1, 1, DRAW_EVERY_TURN, 32)),
    (12, tier_row(7, 1, 1, DRAW_EVERY_TURN, 34)),
    (13, tier_row(7, 1, 1, DRAW_EVERY_TURN, 36)),
    (14, tier_row(8, 1, 1, DRAW_EVERY_TURN, 38)),
];
/// DR5: an enemy's deck: its own cards first, the rest dealt from the pool.
pub const RUN_ENEMY_DECK_SIZE: usize = DECK_SIZE as usize;
/// DR5: lowest tier of a mini-boss's drop when its content names none.
pub const RUN_MINI_BOSS_DROP_TIER: RunTier = RunTier::Gold;

/// DR6: the percent chance a won fight offers an artifact; a boss's drop is preseeded.
pub const RUN_ARTIFACT_PERCENT: RunByFight = RunByFight {
    fight: 10,
    elite: 25,
    ghost: 25,
    mini_boss: 100,
    boss: 100,
};
/// DR6, a strawman: Coins a won fight pays.
pub const RUN_COINS: RunByFight = RunByFight {
    fight: 15,
    elite: 30,
    ghost: 30,
    mini_boss: 60,
    boss: 100,
};
/// DR6, a strawman: Tickets a won fight pays.
pub const RUN_TICKETS: RunByFight = RunByFight {
    fight: 1,
    elite: 2,
    ghost: 2,
    mini_boss: 5,
    boss: 10,
};
/// §15.7: packs a won fight deals (the beaten enemy's, a random one, a set's, one filtered).
pub const RUN_REWARD_PACKS: usize = 4;
/// DR6: cards an opened pack shows, before passives add more.
pub const RUN_PACK_SIZE: usize = 8;
/// DR6: cards of an opened pack the player keeps, before passives add more.
pub const RUN_KEEP: usize = 3;
/// DR6: most cards of a pack anyone keeps.
pub const RUN_KEEP_MAX: usize = 5;
/// DR6, R2701000: most cards a run deck holds, the engine's library cap, so every fight's setup starts; a
/// card a full deck would gain is not gained.
pub const RUN_DECK_MAX: usize = LIBRARY_CAP as usize;

/// DR5/DR6: max HP each won fight adds for the rest of the run, before refilling to the new max.
pub const RUN_WIN_MAX_HP: i32 = 5;
/// DR7: max HP a campfire's rest adds for the rest of the run.
pub const RUN_CAMPFIRE_MAX_HP: i32 = 5;
/// DR7: cards a campfire removes.
pub const RUN_CAMPFIRE_REMOVE: usize = 2;
/// DR7: cards a shop sells.
pub const RUN_SHOP_CARDS: usize = 5;
/// DR7: artifacts a shop sells.
pub const RUN_SHOP_ARTIFACTS: usize = 2;
/// DR7, a strawman: a shop card's Coin price by rarity.
pub const RUN_CARD_PRICE: [(PrintedRarity, i32); 5] = [
    (PrintedRarity::Common, 20),
    (PrintedRarity::Rare, 35),
    (PrintedRarity::Epic, 60),
    (PrintedRarity::Legendary, 90),
    (PrintedRarity::Mythic, 130),
];
/// DR7, a strawman: a shop artifact's Coin price by tier.
pub const RUN_ARTIFACT_PRICE: [(RunTier, i32); 5] = [
    (RunTier::Bronze, 50),
    (RunTier::Silver, 80),
    (RunTier::Gold, 120),
    (RunTier::Platinum, 160),
    (RunTier::Diamond, 220),
];
/// DR7: the shop's Coin price to remove a card.
pub const RUN_REMOVE_PRICE: i32 = 50;
/// DR7: the shop's Ticket price to make a card Radiant (free at a campfire).
pub const RUN_RADIANT_TICKETS: i32 = 3;
/// DR7: the shop's Ticket price to buff a card (free at a campfire).
pub const RUN_BUFF_TICKETS: i32 = 2;
/// DR7: Tickets an artifact's next level costs, times its current level.
pub const RUN_LEVEL_TICKETS: i32 = 5;
/// DR7: an artifact's highest level.
pub const RUN_ARTIFACT_LEVEL_MAX: i32 = 3;
/// DR7: Coins a chest holds.
pub const RUN_CHEST_COINS: i32 = 40;
/// DR7: Tickets a chest holds.
pub const RUN_CHEST_TICKETS: i32 = 2;
/// DR7: percent chance a chest also holds an artifact.
pub const RUN_CHEST_ARTIFACT_PERCENT: i32 = 50;
/// DR7: blessings a shrine offers to choose from.
pub const RUN_SHRINE_OFFERS: usize = 3;

/// DR9, a strawman: score per row of the map reached.
pub const RUN_SCORE_ROW: i64 = 10;
/// DR9, a strawman: score per fight won, by kind.
pub const RUN_SCORE_FIGHT: RunByFight = RunByFight {
    fight: 20,
    elite: 50,
    ghost: 50,
    mini_boss: 100,
    boss: 200,
};
/// DR9, a strawman: score per point of damage the fights' reports dealt.
pub const RUN_SCORE_DAMAGE: i64 = 1;
/// DR9, a strawman: score per point of healing the fights' reports did.
pub const RUN_SCORE_HEALING: i64 = 1;
/// DR9, a strawman: score per card the fights' reports drew.
pub const RUN_SCORE_CARD_DRAWN: i64 = 2;
/// DR9: percent multiplier on the score for each mini-boss beaten.
pub const RUN_SCORE_MINI_BOSS_PERCENT: i64 = 150;
/// DR9: percent multiplier on the score for beating the final boss.
pub const RUN_SCORE_FINAL_BOSS_PERCENT: i64 = 200;
/// DR8, DR9, a strawman: percent each curse point adds to the score.
pub const RUN_SCORE_CURSE_POINT_PERCENT: i64 = 10;
/// DR9, a strawman: the score one Ember is worth.
pub const RUN_SCORE_PER_EMBER: i64 = 100;

// The Infinite Assault (docs/infinite-assault.md IA1 to IA6): every number a strawman to tune against
// assault-sim (IA10).

/// IA4: the set the Assault deals (C1's, R4577000).
pub const ASSAULT_SET: SetName = SetName::InfiniteAssault;
/// IA4: the tag a Commander's cards carry (C1's, R4577001).
pub const ASSAULT_COMMANDER_TAG: Tag = Tag::Commander;
/// IA1: the prefix of a day's seed (`assault_day_seed`).
pub const ASSAULT_SEED_PREFIX: &str = "assault-";
/// IA2: the Assault's levels a deal; a strawman.
pub const ASSAULT_LEVELS: u8 = 20;
/// IA2: the Commander levels, ranks I to IV in order; a strawman.
pub const ASSAULT_COMMANDER_LEVELS: [u8; 4] = [5, 10, 15, 20];
/// IA6: the weeks of records the device keeps, one record a week ([[R9498000]]); a strawman.
pub const ASSAULT_HISTORY_WEEKS: u32 = 30;
/// IA2: the resources every level starts from: Easy's, the human's opening draw included.
pub const ASSAULT_BASE_HANDICAP: Handicap = AI_DIFFICULTY.easy;
/// IA2: a normal level's hero health, `(base, per level)`; a strawman.
pub const ASSAULT_HERO_HEALTH: (i32, i32) = (20, 1);
/// IA2: a Commander level's hero health, `(base, per level)`; a strawman. 5 a level since #4783
/// (R4583000), 40 at base since the release (R4597002), with `ASSAULT_COMMANDER_UPGRADES`; 6 a level
/// since #5156 (R5156001), 12 since Pile On's (6) re-dealt the band's day decks (R7203034).
pub const ASSAULT_COMMANDER_HEALTH: (i32, i32) = (40, 12);
/// IA2: the Common slots each Commander level adds to the deck, kept by every later level (R7203034); with
/// Bigger Dataset's most, level 20's deck is `LIBRARY_CAP`.
pub const ASSAULT_COMMANDER_DECK_GROWTH: i32 = 5;
/// IA2: the upgrades a Commander level takes after its card step; a strawman. 2 since the release
/// (#4597, R4597002).
pub const ASSAULT_COMMANDER_UPGRADES: usize = 2;
/// IA6: the cards a Commander level's fight draws each turn beyond its level's handicap (R7867008): 2 since
/// Vainglorious IV re-dealt the band's day decks (R9131022), 1 before it.
pub const ASSAULT_COMMANDER_EXTRA_DRAWS: i32 = 2;
/// IA2: cards fewer in the opening draw on the first levels; a strawman.
pub const ASSAULT_FEWER_OPENING: i32 = 1;
/// IA2: the last level dealing fewer opening cards; a strawman.
pub const ASSAULT_FEWER_OPENING_LEVELS: u8 = 3;
/// IA2: the deck's size before Bigger Dataset; a strawman.
pub const ASSAULT_DECK_SIZE: i32 = DECK_SIZE;
/// IA2: the rarities a deck's slots count, Common to Mythic.
pub const ASSAULT_RARITIES: usize = 5;
/// IA2: level 1's deck as Common, Rare, Epic, Legendary and Mythic slots; a strawman.
pub const ASSAULT_START_SLOTS: [i32; ASSAULT_RARITIES] = [19, 6, 0, 0, 0];
/// IA2: slots a card step promotes; a strawman.
pub const ASSAULT_CARD_STEP: i32 = 4;
/// IA2: the rarest slot a level may hold, each `(from level, rarest slot)`; a strawman.
pub const ASSAULT_RARITY_CEILING: [(u8, PrintedRarity); 4] = [
    (1, PrintedRarity::Rare),
    (4, PrintedRarity::Epic),
    (8, PrintedRarity::Legendary),
    (14, PrintedRarity::Mythic),
];
/// IA2: percent chance a normal level's escalation is a card step; a strawman.
pub const ASSAULT_CARD_STEP_PERCENT: i32 = 50;
/// IA2: the percent of a deck dealt from its doctrine; a strawman.
pub const ASSAULT_DOCTRINE_SHARE: i32 = 60;
/// IA3: the upgrades, each `(kind, per stack, most stacks, from level, weight)`; strawmen.
pub const ASSAULT_UPGRADES: [(AssaultUpgradeKind, i32, i32, u8, i32); 9] = [
    (AssaultUpgradeKind::OpeningCards, 1, 3, 4, 3),
    (AssaultUpgradeKind::DeckSize, 5, 3, 2, 2),
    (AssaultUpgradeKind::Radiant, 3, 5, 2, 4),
    (AssaultUpgradeKind::Buffed, 3, 5, 2, 3),
    (AssaultUpgradeKind::ManaBonus, 1, 2, 8, 2),
    (AssaultUpgradeKind::ManaCap, 1, 3, 6, 2),
    (AssaultUpgradeKind::HeroHealth, 10, 3, 2, 3),
    (AssaultUpgradeKind::HeroArmor, 5, 3, 2, 3),
    (AssaultUpgradeKind::ExtraDraw, 1, 1, 12, 1),
];

// ---- Puzzles (§17, issue #8352) ----

/// R8352000, R8352002: the puzzle's rules numbers, the engine's (a position's bounds, the enemy policy's
/// guard), named here so §17's constants table holds every puzzle number in one place.
pub use jackioh_engine::config::{PUZZLE_HEALTH_MAX, PUZZLE_MANA_MAX, PUZZLE_POLICY_MAX_ACTIONS};

/// R8352004, a strawman: the most actions a log the judge folds may hold, a guard against a client's log
/// far longer than any turn takes.
pub const PUZZLE_LOG_MAX_ACTIONS: usize = 200;

/// R8353000, a strawman until the generator (§17, part 3) tunes it: the nodes (`reduce` calls) the solver
/// searches an Easy puzzle's turn with before it stops unfinished. Node counts, never a clock (rule 4).
pub const SOLVER_NODES_EASY: u64 = 20_000;
/// R8353000, a strawman: a Medium puzzle's node budget, and a bare position's.
pub const SOLVER_NODES_MEDIUM: u64 = 100_000;
/// R8353000, a strawman: a Hard puzzle's node budget.
pub const SOLVER_NODES_HARD: u64 = 500_000;
/// R8353000, a strawman: a Hall of Fame puzzle's node budget.
pub const SOLVER_NODES_EXTREME: u64 = 2_000_000;
/// R8353001: the distinct winning end states the solver's report keeps; a further one only sets `more`.
pub const SOLVER_SOLUTION_CAP: usize = 4;
/// R8353003, a strawman: the seeded reorderings of the winning line's moves `orderShare` tries.
pub const SOLVER_ORDER_SAMPLES: u32 = 32;
/// R8353001: words whose presence in a card's text (either face, lowercased) makes the card lane-aware, so
/// no two lanes merge while it can act: its text reads where a card stands, or a random pick that a lane
/// order feeds. Held to the §17.4 row by `solver_lane_words_match_the_spec_row`.
pub const SOLVER_LANE_WORDS: [&str; 11] = [
    "lane", "adjacent", "neighbo", "beside", "left", "right", "opposite", "across", "middle", "random",
    "zone",
];
/// R8353001, R10343020, R10481000: keywords that read where a card stands (§6.1) or roll at random,
/// which make a card lane-aware.
pub const SOLVER_LANE_KEYWORDS: [KeywordKind; 18] = [
    KeywordKind::Cleave,
    KeywordKind::Giga,
    KeywordKind::Wide,
    KeywordKind::TwoManL,
    KeywordKind::TwoManR,
    KeywordKind::Crater,
    KeywordKind::Stack,
    KeywordKind::Animated,
    KeywordKind::AnimatedOnYourTurn,
    KeywordKind::Flexible,
    KeywordKind::Flying,
    KeywordKind::Ranged,
    KeywordKind::StarshipPiece,
    KeywordKind::Starship,
    KeywordKind::Lucky,
    KeywordKind::Unlucky,
    KeywordKind::Crit,
    KeywordKind::Evolve,
];

/// R8445000: the keywords a plain Unit may hold: the bound reads each, or it only ever helps the enemy.
pub const SOLVER_PLAIN_UNIT_KEYWORDS: [KeywordKind; 13] = [
    KeywordKind::Taunt,
    KeywordKind::Armor,
    KeywordKind::DivineShield,
    KeywordKind::Lifesteal,
    KeywordKind::Pierce,
    KeywordKind::Rush,
    KeywordKind::Charge,
    KeywordKind::FirstStrike,
    KeywordKind::ImmuneToSpells,
    KeywordKind::CantAttack,
    KeywordKind::CantDefend,
    KeywordKind::Cleave,
    KeywordKind::Stack,
];
/// R8445000: the keywords the enemy's plain Units may hold beside those: the solver's own would attack again.
pub const SOLVER_PLAIN_ENEMY_KEYWORDS: [KeywordKind; 1] = [KeywordKind::Frenzy];
/// R8445001: the Armor Defense Position adds (§4.1), as the engine's layers grant it.
pub const DEFENSE_ARMOR: i32 = 1;
/// R8445000: the keywords a plain spell may hold.
pub const SOLVER_PLAIN_SPELL_KEYWORDS: [KeywordKind; 2] = [KeywordKind::Pierce, KeywordKind::Lifesteal];

// ---- Puzzle generator and ratings (§17.5, §17.6, #8354) ----

/// R9269001: how far short of its goal an end state may fall, in health, and still be a near miss.
pub const SOLVER_NEAR_MISS: i32 = 2;
/// R9269001: the most near misses a report counts.
pub const SOLVER_NEAR_MISS_CAP: usize = 99;
/// R8354003: the generator's version; bumped with the sweep's golden.
pub const PUZZLE_GENERATOR_VERSION: u32 = 10;
/// R8354000: an Easy deal's solution cards (hand and field), fewest and most.
pub const EASY_SOLUTION_CARDS: (usize, usize) = (3, 5);
/// R8354000: a Medium deal's solution cards.
pub const MEDIUM_SOLUTION_CARDS: (usize, usize) = (7, 9);
/// R8354000: an Easy deal's distractors.
pub const EASY_DISTRACTORS: (usize, usize) = (0, 1);
/// R8354000: a Medium deal's distractors.
pub const MEDIUM_DISTRACTORS: (usize, usize) = (2, 3);
/// R8354000, a strawman: a Medium line's most `orderShare` percent.
pub const MEDIUM_ORDER_SHARE_MAX: u32 = 90;
/// R8354001, a strawman: how far short of the optimum an Easy number may be.
pub const EASY_GOAL_SLACK: i32 = 2;
/// R8354000, a strawman: the most solution cards a Medium deal puts in the hand; the rest stand ready on the
/// field, whose attacks in any order reach one state.
pub const MEDIUM_HAND_CARDS: usize = 3;
/// R8365000: the Extreme profile's name, in a seed and on the command line.
pub const EXTREME_TIER_WORD: &str = "extreme";
/// R9689000: the lab's cards, whose texts it plays; a card here needs its text in `puzzle/lab/kit.rs`.
pub const PUZZLE_LAB_CARDS: [&str; 57] = [
    // Vanilla Units.
    "puzzlebox-001",
    "puzzlebox-002",
    "core-008",
    "traininggrounds-001",
    "traininggrounds-006",
    "traininggrounds-007",
    "traininggrounds-043",
    // Vanilla GIGA Units, then ones that fly.
    "felinorsvshumans-089",
    "felinorsvshumans-193",
    "stinkyscape-068",
    "stinkyscapeplus-115",
    "stinkyscapeplus-116",
    // Units with a Cry, held alone.
    "classic-071",
    "puzzlebox-012",
    // Units with a Death.
    "puzzlebox-005",
    "puzzlebox-006",
    "puzzlebox-017",
    "puzzlebox-018",
    "puzzlebox-019",
    "puzzlebox-024",
    "puzzlebox-025",
    "puzzlebox-026",
    "classic-051",
    "classic-082",
    "core-081",
    "felinorsvshumans-120",
    "felinorsvshumans-140",
    "traininggrounds-032",
    "puzzlebox-035",
    // Coda Aeterna, which the Win goal alone deals.
    "stinkyscapeplusplus-039",
    // Fuse Box.
    "puzzlebox-009",
    // Field Spells.
    "puzzlebox-021",
    "puzzlebox-022",
    "puzzlebox-023",
    "core-014",
    "traininggrounds-031",
    "traininggrounds-035",
    "puzzlebox-027",
    "puzzlebox-030",
    "puzzlebox-031",
    "puzzlebox-032",
    "puzzlebox-033",
    // Spells.
    "puzzlebox-004",
    "puzzlebox-020",
    "classic-024",
    "classicplus-021",
    "classicplus-057",
    "core-016",
    "core-036",
    "core-044",
    "puzzlebox-028",
    "puzzlebox-029",
    "puzzlebox-034",
    "puzzlebox-036",
    // Terminus Spells.
    "puzzlebox-037",
    "puzzlebox-038",
    "stinkyscape-004-1",
];
/// R9689000: the Armor of a Unit in Defense Position (§4.1), as the lab counts it.
pub const PUZZLE_LAB_DEFENSE_ARMOR: i32 = 1;
/// R9689000: a lab deal's cards, each the fewest and the most, and the widest turn it walks.
#[derive(Clone, Copy, Debug)]
pub struct LabSize {
    pub own: (usize, usize),
    pub enemy: (usize, usize),
    pub own_fields: (usize, usize),
    pub enemy_fields: (usize, usize),
    pub hand: (usize, usize),
    pub library: (usize, usize),
    pub mana: (usize, usize),
    /// The solver's hero's health.
    pub health: (usize, usize),
    /// The positions one walk may hold, and the walk that proves a Lethal.
    pub states: usize,
    pub proof: usize,
}
/// R9689000: what a lab deal's answer must be at least.
#[derive(Clone, Copy, Debug)]
pub struct LabTarget {
    /// The fewest moves of any answer.
    pub moves: usize,
    /// The fewest moves of any answer that show no progress.
    pub quiet: usize,
    /// How many halvings a random player's chance of an answer is below certain.
    pub rarity: u32,
    /// The Deaths its shortest answer sets off.
    pub links: usize,
}
/// R9689000: how a tier's lab puzzles are dealt.
#[derive(Clone, Copy, Debug)]
pub struct LabProfile {
    pub size: LabSize,
    pub target: LabTarget,
    /// R9689001: the target when the goal is to clear everything, where every kill on either side is progress.
    pub clear_all: LabTarget,
    /// The positions one seed's walks hold together before it deals no further candidate.
    pub positions: usize,
}
/// R9689000, a strawman: Hard's.
pub const HARD_LAB: LabProfile = LabProfile {
    size: LabSize {
        own: (2, 4),
        enemy: (3, 4),
        own_fields: (1, 2),
        enemy_fields: (0, 1),
        hand: (2, 4),
        library: (0, 4),
        mana: (1, 5),
        health: (2, 20),
        states: 12_000,
        proof: 200_000,
    },
    target: LabTarget {
        moves: 8,
        quiet: 4,
        rarity: 13,
        links: 4,
    },
    clear_all: LabTarget {
        moves: 7,
        quiet: 2,
        rarity: 13,
        links: 4,
    },
    positions: 30_000_000,
};
/// R9689000, a strawman: Easy's.
pub const EASY_LAB: LabProfile = LabProfile {
    size: LabSize {
        own: (1, 3),
        enemy: (1, 3),
        own_fields: (0, 1),
        enemy_fields: (0, 0),
        hand: (1, 2),
        library: (0, 2),
        mana: (0, 3),
        states: 2_000,
        proof: 10_000,
        ..HARD_LAB.size
    },
    target: LabTarget {
        moves: 4,
        quiet: 1,
        rarity: 6,
        links: 2,
    },
    clear_all: LabTarget {
        moves: 4,
        quiet: 0,
        rarity: 6,
        links: 2,
    },
    positions: 3_000_000,
};
/// R9689000, a strawman: Medium's.
pub const MEDIUM_LAB: LabProfile = LabProfile {
    size: LabSize {
        own: (2, 3),
        enemy: (2, 4),
        own_fields: (0, 1),
        hand: (1, 3),
        library: (0, 3),
        mana: (0, 4),
        states: 8_000,
        proof: 50_000,
        ..HARD_LAB.size
    },
    target: LabTarget {
        moves: 6,
        quiet: 3,
        rarity: 11,
        links: 3,
    },
    clear_all: LabTarget {
        moves: 6,
        quiet: 2,
        rarity: 11,
        links: 3,
    },
    positions: 10_000_000,
};
/// R8365000, R9689000, a strawman: the Extreme profile, which deals the Hall of Fame's candidates.
pub const EXTREME_LAB: LabProfile = LabProfile {
    size: LabSize {
        hand: (2, 5),
        library: (0, 5),
        states: 60_000,
        proof: 500_000,
        ..HARD_LAB.size
    },
    target: LabTarget {
        moves: 10,
        quiet: 5,
        rarity: 18,
        links: 5,
    },
    clear_all: LabTarget {
        moves: 9,
        quiet: 3,
        rarity: 18,
        links: 5,
    },
    positions: 150_000_000,
};
/// R9689000, a strawman: what each part of an answer adds to the score a climb betters, and what a card on the table
/// takes from it.
pub struct LabScore {
    pub moves: i64,
    pub quiet: i64,
    pub rarity: i64,
    pub links: i64,
    pub drawn: i64,
    pub shown: i64,
}
pub const PUZZLE_LAB_SCORE: LabScore = LabScore {
    moves: 100,
    quiet: 60,
    rarity: 25,
    links: 30,
    drawn: 40,
    shown: 12,
};
/// R9689000, a strawman: the percent of a deal's Units with a Death, of its cards Radiant, of its Units hurt, and of
/// its changes and extra cards that are about drawing.
pub const PUZZLE_LAB_DEATH_PERCENT: i32 = 65;
pub const PUZZLE_LAB_RADIANT_PERCENT: i32 = 20;
pub const PUZZLE_LAB_DAMAGED_PERCENT: i32 = 30;
pub const PUZZLE_LAB_DRAW_PERCENT: i32 = 35;
/// R9983013, a strawman: how often a deal is about each theme, in `Theme::ALL`'s order: Deaths, Lanes, Locks, Space,
/// Terminus, Sky, Luck.
pub const PUZZLE_LAB_THEMES: [i32; 7] = [1, 3, 5, 3, 4, 2, 3];
/// R9983013, a strawman: the fewest and the most zones Locked at the start of a deal about Locks.
pub const PUZZLE_LAB_LOCKS: (usize, usize) = (2, 6);
/// R9983013, a strawman: the most mana of a deal about GIGA Units or a Terminus card, whose cards cost up to 5.
pub const PUZZLE_LAB_THEME_MANA: usize = 5;
/// R9983013, a strawman: the percent of a theme's cards that could stand on the field that start in the hand.
pub const PUZZLE_LAB_HELD_PERCENT: i32 = 50;
/// R9983013, a strawman: how many of the kit's cards one deal draws from, by the part they play: about a third of
/// each, so that none is in more than a third of the puzzles.
pub struct LabShelf {
    pub deaths: usize,
    pub plain: usize,
    /// Field Spells for the solver's side alone, and ones for either.
    pub fields: usize,
    pub shared: usize,
    pub spells: usize,
    /// The theme's own cards.
    pub staples: usize,
}
pub const PUZZLE_LAB_SHELF: LabShelf = LabShelf {
    deaths: 5,
    plain: 4,
    fields: 2,
    shared: 2,
    spells: 3,
    staples: 2,
};
/// R9983013, a strawman: how many shelves of a hundred have a card that draws, one of two.
pub const PUZZLE_LAB_DRAWS_PERCENT: i32 = 70;
/// R9983013: the cards the climb makes the most of, War Drum, Corpse Recycler, Sheeople, Updraft and Book of Knowledge,
/// and how many deals of a hundred may have each on the shelf at all, a strawman.
pub const PUZZLE_LAB_STRONG: [&str; 5] = [
    "puzzlebox-026",
    "traininggrounds-035",
    "classic-082",
    "puzzlebox-029",
    "classic-024",
];
pub const PUZZLE_LAB_STRONG_PERCENT: i32 = 35;
/// R9983013, a strawman: how many shelves a seed's positions are for: it keeps to one until its share is spent, so a
/// strong card gets no second chance to be drawn.
pub const PUZZLE_LAB_SHELVES: usize = 4;
/// R9983013: the most puzzles of a hundred one card may be in, over a sweep of the tiers and the lab's goals.
pub const PUZZLE_LAB_SHARE_MAX: usize = 33;
/// R9689000, a strawman: the changes in a row that better nothing before a board is as good as it gets.
pub const PUZZLE_LAB_STALE: u32 = 40;
/// R9689000, a strawman: the fewest moves the answer of a board drawn at random takes for it to be bettered.
pub const PUZZLE_LAB_START: usize = 3;
/// R9689000, a strawman: the percent of its changes made two at a time.
pub const PUZZLE_LAB_TWICE_PERCENT: i32 = 35;
/// R9689000: the enemy hero's health where the goal does not ask for it: more than a turn of the lab's takes.
pub const PUZZLE_LAB_PLENTY: i32 = PUZZLE_HEALTH_MAX;
/// R8354000: text that heals, one card of which a Reach health deal deals first.
pub const PUZZLE_HEAL_WORD: &str = "heal";
/// R8354000: text that opens a prompt the solver cannot list, or hands the turn to the AI, whose search would
/// run at every node of the solver (R1183003).
pub const PUZZLE_POOL_EXCLUDED_WORDS: [&str; 3] = ["craft", "market", "the ai plays"];
/// R8354000: text that draws from the `Rng`, kept out of Easy and Medium deals.
pub const PUZZLE_RNG_WORDS: [&str; 6] = ["random", "discover", "shuffle", "tradable", "crit", "chance"];
/// R8354000: verbs two cards share, for the dealer's weights.
pub const PUZZLE_SYNERGY_VERBS: [&str; 12] = [
    "deal",
    "damage",
    "heal",
    "summon",
    "draw",
    "destroy",
    "attack",
    "health",
    "buff",
    "discard",
    "graveyard",
    "armor",
];
/// R8354000, a strawman: a pool card's base weight.
pub const PUZZLE_DEAL_WEIGHT_BASE: i32 = 1;
/// R8354000, a strawman: weight per shared mark.
pub const PUZZLE_DEAL_WEIGHT_SHARED: i32 = 3;
/// R8354000, a strawman: percent of solution Units dealt onto the field.
pub const PUZZLE_FIELD_PERCENT: i32 = 80;
/// R8354000, a strawman: the enemy's units.
pub const PUZZLE_ENEMY_UNITS: (usize, usize) = (1, 3);
/// R8354000, a strawman: a Survive deal's enemy units.
pub const PUZZLE_SURVIVE_ENEMY_UNITS: (usize, usize) = (3, 5);
/// R8354000: the enemy keyword answering a solution card's word.
pub const PUZZLE_ANSWERS: [(&str, KeywordKind); 5] = [
    ("pierce", KeywordKind::Taunt),
    ("destroy", KeywordKind::Taunt),
    ("deal 1 damage", KeywordKind::DivineShield),
    ("cleave", KeywordKind::Taunt),
    ("collateral", KeywordKind::Taunt),
];
/// R8354000: text that draws, so a library is dealt.
pub const PUZZLE_DRAW_WORD: &str = "draw";
/// R8354000, a strawman: that library's cards.
pub const PUZZLE_LIBRARY_CARDS: usize = 3;
/// R8363005, a strawman: how many of a hundred Medium deals use a Puzzle Box card.
pub const PUZZLE_BOX_PERCENT_MEDIUM: i32 = 10;

/// R8445002: a tight deal's groups of hits, each one Unit's whole health or the enemy hero's.
pub const PUZZLE_TIGHT_GROUPS: (usize, usize) = (3, 4);
/// R8445002: the plans a tight candidate deals before it is dropped for having no numbers with one answer.
pub const PUZZLE_TIGHT_TRIES: u32 = 1_000;
/// R8445002: how much sturdier than it must be a tight deal makes a Unit, less one.
pub const PUZZLE_TIGHT_SPARE_HEALTH: i32 = 4;
/// R8445002: the damage a Mirror deal starts a Unit with past what the plan needs, less one.
pub const PUZZLE_TIGHT_DAMAGE: i32 = 3;
/// R8445002: how many Units with Lifesteal a Reach health deal fields.
pub const PUZZLE_TIGHT_DRAINERS: (usize, usize) = (1, 2);
/// R8445002: their Attack, set apart from the printed so two of a card differ.
pub const PUZZLE_TIGHT_DRAIN_ATTACK: (usize, usize) = (2, 7);
/// R8354000, a strawman: a deal's turn.
pub const PUZZLE_DEAL_TURN: i32 = 9;
/// R8354000, a strawman: each hero's dealt health.
pub const PUZZLE_DEAL_HEALTH: i32 = 20;
/// R8354000, a strawman: candidates a seed deals.
pub const GENERATOR_MAX_CANDIDATES: u32 = 100;
/// R8445003, a strawman: the nodes one search of a candidate walks before it is dropped. A kept puzzle's search
/// rarely takes more, so a candidate past it costs less dropped than finished.
pub const GENERATOR_SEARCH_NODES: u64 = 4_000;
/// R8445003, a strawman: a seed that has walked this many nodes deals no further candidate.
pub const GENERATOR_MAX_NODES: u64 = 60_000;
/// R8354000, a strawman: the daily sweep's fewest accepted percent a tier.
pub const GENERATOR_MIN_ACCEPT_RATE: u32 = 20;
/// R8354002: Easy's rating band.
pub const PUZZLE_BAND_EASY: (i32, i32) = (400, 1000);
/// R8354002: Medium's rating band.
pub const PUZZLE_BAND_MEDIUM: (i32, i32) = (1000, 1600);
/// R8354002: Hard's rating band.
pub const PUZZLE_BAND_HARD: (i32, i32) = (1600, 2200);
/// R8365000: Extreme's rating band.
pub const PUZZLE_BAND_EXTREME: (i32, i32) = (2200, 3000);
/// R8354002, a strawman.
pub const PUZZLE_RATING_PER_ACTION: i32 = 30;
/// R8354002, a strawman.
pub const PUZZLE_RATING_PER_TREE_DOUBLING: i32 = 25;
/// R8354002, a strawman.
pub const PUZZLE_RATING_PER_DISTRACTOR: i32 = 40;
/// R8354002, a strawman.
pub const PUZZLE_RATING_PER_ORDER_PERCENT: i32 = 2;
/// R8354002, a strawman.
pub const PUZZLE_RATING_PER_EXTRA_SOLUTION: i32 = 50;
/// R9689000, a strawman: what each move, quiet move, halving and Death of a lab answer past its tier's fewest adds.
pub const PUZZLE_RATING_PER_LAB_MOVE: i32 = 60;
pub const PUZZLE_RATING_PER_LAB_QUIET: i32 = 40;
pub const PUZZLE_RATING_PER_LAB_HALVING: i32 = 15;
pub const PUZZLE_RATING_PER_LAB_LINK: i32 = 20;
/// R8354004.
pub const PUZZLE_DAY_SEED_PREFIX: &str = "puzzle-";
/// R8354004.
pub const PUZZLE_RUSH_SEED_PREFIX: &str = "puzzle-rush-";

// ---- Battlegrounds: the automatic combat (`battlegrounds::combat`) ----

/// The attacks and thaws after which a combat is a tie, for boards that cannot hurt each other (Indestructible,
/// high Armor, a healer). Of 12,000 random five-a-side fights, the longest one a side won took 84.
pub const BG_ATTACK_CAP: usize = 100;
/// R9264005: the attacks in a row that leave every Unit as it was after which a combat is a tie. By then each Unit
/// of two full sides has had three.
pub const BG_QUIET_ATTACKS: usize = 30;
/// The steps that are no attack (opening Spells, starts of combat, thaws, launches, Burn, perks) after which a combat
/// is a tie, whatever its cards do (R9254008). Units that attack reach `BG_ATTACK_CAP` first: a turn Burns once.
pub const BG_OTHER_STEP_CAP: usize = 300;
/// The hero health a combat's board shows when its warband names none.
pub const BG_HERO_HEALTH: i32 = HERO_HEALTH;

// ---- Battlegrounds: the lobby (`battlegrounds`, docs/battlegrounds.md) ----

/// BG13: fewest seats of a lobby.
pub const BG_SEATS_MIN: usize = 2;
/// BG0: most seats of a lobby.
pub const BG_SEATS_MAX: usize = 8;
/// BG0: the places that count as a win.
pub const BG_TOP_PLACES: i32 = 4;
/// BG0: Unit lanes, and backrow lanes behind them.
pub const BG_LANES: usize = 5;
/// BG2: seconds to pick a hero.
pub const BG_HERO_SECONDS: i32 = 30;
/// BG2: seconds of round 1's shop.
pub const BG_SHOP_SECONDS: i32 = 35;
/// BG2: seconds each later round's shop adds.
pub const BG_SHOP_SECONDS_STEP: i32 = 5;
/// BG2: most seconds of a shop, before an augment round's.
pub const BG_SHOP_SECONDS_MAX: i32 = 75;
/// BG2: seconds an augment round adds.
pub const BG_AUGMENT_SECONDS: i32 = 15;
/// BG13: a slow lobby's shop, in percent of its normal seconds (R9258001).
pub const BG_SHOP_SLOW_PERCENT: i32 = 150;
/// BG13: a fast lobby's shop, in percent of its normal seconds (R9258001).
pub const BG_SHOP_FAST_PERCENT: i32 = 60;
/// BG2: most seconds a combat's playback takes.
pub const BG_COMBAT_SECONDS_MAX: i32 = 25;
/// BG2: gold on round 1.
pub const BG_GOLD_START: i32 = 3;
/// BG2: gold each later round adds.
pub const BG_GOLD_STEP: i32 = 1;
/// BG2: most gold a round starts with, before what cards and augments add.
pub const BG_GOLD_MAX: i32 = 10;
/// BG3: the top tavern tier.
pub const BG_TIER_MAX: i32 = 6;
/// BG3: Units a shop shows, by tavern tier from 1.
pub const BG_SHOP_UNITS: [i32; 6] = [3, 4, 4, 5, 5, 5];
/// BG3: gold to reach tiers 2 to 6.
pub const BG_TIER_COST: [i32; 5] = [5, 7, 9, 10, 11];
/// BG3: what each round waited takes off the next tier.
pub const BG_TIER_COST_STEP: i32 = 1;
/// BG3: copies of each Unit in the lobby's pool, by the Unit's tier from 1.
pub const BG_POOL_COPIES: [i32; 6] = [16, 15, 13, 11, 9, 7];
/// BG3: open backrow slots, by tavern tier from 1.
pub const BG_BACKROW_SLOTS: [usize; 6] = [1, 2, 2, 3, 4, 5];
/// The Units a backrow takes at a time, however many of its slots are open (R9948000).
pub const BG_BACKROW_UNITS: usize = SKIRMISH_BACKROW_UNITS;
/// BG3: gold a Unit costs when its entry names no price.
pub const BG_UNIT_PRICE: i32 = 3;
/// BG3: gold a sold Unit pays.
pub const BG_SELL_PRICE: i32 = 1;
/// BG3: gold a refresh costs.
pub const BG_REFRESH_PRICE: i32 = 1;
/// BG3: cards a hand holds.
pub const BG_HAND_MAX: usize = 10;
/// BG4: copies that fuse into a Radiant one.
pub const BG_FUSE_COPIES: usize = 3;
/// BG4: what a Radiant copy multiplies its entry's stats by.
pub const BG_RADIANT_FACTOR: i32 = 2;
/// BG4: cards a find offers.
pub const BG_FIND_OPTIONS: usize = 3;
/// BG7: heroes each player picks from.
pub const BG_HERO_OPTIONS: usize = 4;
/// BG8: the rounds that open with an augment offer.
pub const BG_AUGMENT_ROUNDS: [i32; 3] = [3, 6, 9];
/// BG8: augments an offer holds.
pub const BG_AUGMENT_OPTIONS: usize = 3;
/// BG8: from this round a tribe augment is offered only to a warband that fields the tribe.
pub const BG_AUGMENT_TRIBE_ROUND: i32 = 6;
/// BG8: how often an augment is drawn against the others of its tier, unless its entry says another number.
pub const BG_AUGMENT_WEIGHT: i32 = 100;
/// BG8: the weights of a lobby's three augment tiers.
pub const BG_AUGMENT_TIER_WEIGHTS: [([BgAugmentTier; 3], i32); 18] = {
    use BgAugmentTier::{Gold as G, Prismatic as P, Silver as S};
    [
        ([G, G, G], 22),
        ([G, S, G], 18),
        ([S, G, G], 12),
        ([G, G, P], 12),
        ([G, P, G], 10),
        ([G, P, S], 6),
        ([S, S, G], 5),
        ([S, S, P], 5),
        ([S, G, P], 5),
        ([P, S, G], 4),
        ([G, S, P], 2),
        ([P, G, G], 2),
        ([P, P, P], 1),
        ([P, S, P], 1),
        ([S, P, P], 1),
        ([G, P, P], 1),
        ([P, G, P], 1),
        ([P, P, G], 1),
    ]
};
/// BG10: the most damage a combat deals, by the last round it holds for.
pub const BG_DAMAGE_CAPS: [(i32, i32); 2] = [(3, 5), (7, 10)];
/// BG10: the most damage after `BG_DAMAGE_CAPS`' rounds.
pub const BG_DAMAGE_CAP_LATE: i32 = 15;
/// BG10: with this many alive or fewer, damage has no cap.
pub const BG_DAMAGE_UNCAPPED_ALIVE: usize = 4;
/// BG10: the tier a survivor that is no Unit of the pool counts as.
pub const BG_TOKEN_TIER: i32 = 1;
/// BG10: the rounds a past opponent is avoided for, by players alive at least.
pub const BG_REMATCH_ROUNDS: [(usize, usize); 3] = [(5, 3), (4, 2), (3, 1)];
/// BG10: the round after whose combat a game ends, ranking the living by Health.
pub const BG_ROUNDS_MAX: i32 = 30;
/// Health a card or augment may take a hero down to: only a combat puts a player out (BG10).
pub const BG_HEALTH_FLOOR: i32 = 1;
/// Actions a seat may take in one shop, Ready and conceding apart: far more than its clock has time for, so what it
/// stops is a script.
pub const BG_ACTIONS_MAX: i32 = 300;
/// Another seat's latest results a view shows (BG10).
pub const BG_RIVAL_RESULTS: usize = 3;
/// How deep one effect may set off Cries and tavern spells inside another, so two that set each other off end.
pub const BG_NESTED_MAX: i32 = 3;
/// A combat's own seed is a draw below this, so no player's client is sent the lobby's.
pub const BG_COMBAT_SEEDS: i32 = 1_000_000_000;
/// The fights a Battlegrounds puzzle is judged over, and the most it may name (R9971002).
pub const BG_PUZZLE_FIGHTS: usize = 100;
/// The most gold, Armor, tavern spells cast or gained stats a puzzle's position may write (R9971000).
pub const BG_PUZZLE_NUMBER_MAX: i32 = 999;
/// R9972000: what the Battlegrounds solver searches a puzzle with unless told otherwise: the moves of the longest
/// answer it looks for, the actions it tries and the fights it fights.
pub const BG_PUZZLE_SOLVE_MOVES: usize = 9;
pub const BG_PUZZLE_SOLVE_STEPS: u64 = 1_000_000;
pub const BG_PUZZLE_SOLVE_FIGHTS: u64 = 200_000;
/// R9972000: the answers a solver's report writes out.
pub const BG_PUZZLE_ANSWERS_SHOWN: usize = 10;
/// R9972001: the bots of a lobby a puzzle is taken from, and the fewest Units an enemy of one fields.
pub const BG_PUZZLE_LOBBY_SEATS: usize = 4;
pub const BG_PUZZLE_UNITS_LEAST: usize = 2;
/// R9972001: the rounds an enemy's warband is taken from, the position's own first.
pub const BG_PUZZLE_ENEMY_ROUNDS: i32 = 2;
/// R9972001: an enemy is searched only when the strongest bot's own turn wins so many of its first fights with it, at
/// least and at most: a shop that is never or always enough holds few puzzles.
pub const BG_PUZZLE_CLOSE_FIGHTS: usize = 20;
pub const BG_PUZZLE_CLOSE: (usize, usize) = (1, 19);
/// R9972002: the most different warbands that may answer a generated puzzle in the fewest moves.
pub const BG_PUZZLE_ANSWERS_MOST: usize = 3;
/// R9972002: of the swaps of two Units in the answer, the percent that must miss for its lanes to matter.
pub const BG_PUZZLE_LANES_PERCENT: usize = 50;
/// R9972003: what a generated puzzle's rating is made of, over its band's lowest: a move past the tier's fewest, a
/// doubling of the states walked, and a different answer past the first, which takes off.
pub const BG_PUZZLE_RATING_PER_MOVE: i32 = 100;
pub const BG_PUZZLE_RATING_PER_DOUBLING: i32 = 25;
pub const BG_PUZZLE_RATING_PER_ANSWER: i32 = 50;

/// R9972003: how a tier's Battlegrounds puzzles are made.
#[derive(Clone, Copy, Debug)]
pub struct BgPuzzleDeal {
    /// The fewest and the most moves of the shortest answer.
    pub moves: (usize, usize),
    /// The rounds a position is taken from.
    pub rounds: (i32, i32),
    /// The refreshes a position lists.
    pub refreshes: usize,
    /// The Units a shop shows and the cards in hand, at most: the first of them.
    pub shop: usize,
    pub hand: usize,
    /// The lobbies one seed looks through.
    pub lobbies: u32,
    /// The actions tried in one position, and in all of a seed's.
    pub walk: u64,
    pub steps: u64,
    /// The fights of a seed.
    pub fights: u64,
}
pub const BG_PUZZLE_DEAL_EASY: BgPuzzleDeal = BgPuzzleDeal {
    moves: (2, 3),
    rounds: (3, 5),
    refreshes: 1,
    shop: 5,
    hand: 4,
    lobbies: 20,
    walk: 30_000,
    steps: 300_000,
    fights: 20_000,
};
pub const BG_PUZZLE_DEAL_MEDIUM: BgPuzzleDeal = BgPuzzleDeal {
    moves: (4, 6),
    rounds: (2, 4),
    refreshes: 1,
    shop: 4,
    hand: 3,
    lobbies: 20,
    walk: 100_000,
    steps: 1_000_000,
    fights: 60_000,
};
pub const BG_PUZZLE_DEAL_HARD: BgPuzzleDeal = BgPuzzleDeal {
    moves: (7, 9),
    rounds: (2, 3),
    refreshes: 1,
    shop: 2,
    hand: 1,
    lobbies: 40,
    walk: 200_000,
    steps: 4_000_000,
    fights: 200_000,
};

// ---- Battlegrounds: the bots (`battlegrounds::bot`), tuned in lobbies against each other. A worth is in tenths of
// a point of Attack or Health. ----

/// BG11: by strength from 1, how much a card's worth is misjudged by at most.
pub const BG_BOT_NOISE: [i32; 5] = [420, 220, 70, 50, 0];
/// The most an augment's worth moves a bot: worths past it are guesses no measured place bears out (R9264000).
pub const BG_BOT_AUGMENT_MOST: i32 = 40;
/// R9264000: what a bot of any strength likes for its own sake, at most: a hero, an augment, and a Unit of the tribe
/// it leans to.
pub const BG_BOT_TASTE_HERO: i32 = 40;
pub const BG_BOT_TASTE_AUGMENT: i32 = 115;
pub const BG_BOT_TASTE_TRIBE: i32 = 40;
/// By strength, the percent it sees of what a card does beyond its stats, tier and copies.
pub const BG_BOT_CARE: [i32; 5] = [25, 40, 55, 70, 100];
/// By strength, the rounds after `BG_BOT_TIER_ROUNDS` it wants each tier: a clumsy one rushes them.
pub const BG_BOT_TIER_LAG: [i32; 5] = [-1, -1, 0, 0, 0];
/// The weakest strength that swaps augments, and that orders its lanes.
pub const BG_BOT_ORDERS_FROM: usize = 3;
/// The weakest strength that freezes a shop, and refreshes with gold it cannot spend.
pub const BG_BOT_FREEZES_FROM: usize = 4;
/// Actions a bot takes in one shop at most.
pub const BG_BOT_SHOP_BUDGET: i32 = 80;
/// The last of them, kept for picks that are open.
pub const BG_BOT_PICKS_KEPT: i32 = 20;
/// The round from which a bot wants tiers 2 to 6.
pub const BG_BOT_TIER_ROUNDS: [i32; 5] = [3, 5, 7, 10, 12];
/// A point of Attack or Health.
pub const BG_BOT_STAT: i32 = 10;
/// A gold.
pub const BG_BOT_GOLD: i32 = 15;
/// A Unit's tier, over its stats.
pub const BG_BOT_TIER_WORTH: i32 = 15;
/// A body on an empty lane.
pub const BG_BOT_BODY: i32 = 30;
/// A card not known yet: a random one, and what each tier of it adds.
pub const BG_BOT_CARD: (i32, i32) = (30, 40);
/// The second copy of a Unit.
pub const BG_BOT_PAIR_WORTH: i32 = 70;
/// Each Unit fielded that shares its tribe.
pub const BG_BOT_KIN_WORTH: i32 = 8;
/// Words that act in a fight, by its tier: a Death, an aura.
pub const BG_BOT_WORDS_WORTH: i32 = 12;
/// A Starship Piece's own stats again, and its own keywords', in percent: they fight once more in its Starship.
pub const BG_BOT_PIECE: (i32, i32) = (150, 200);
/// A point of the hero's Health or Armor.
pub const BG_BOT_HEALTH: i32 = 6;
/// A Trap in a close fight.
pub const BG_BOT_TRAP: i32 = 20;
/// How far apart two seats' streaks and tiers are for their fight to be called close.
pub const BG_BOT_CLOSE: i32 = 4;
/// R9966001: the Attack and Health of the best Unit an enemy has, by round, as lobbies of bots have it;
/// from round 17, lobbies whose heroes have 80 more Armor, so games last that long.
pub const BG_BOT_GIANT: [i32; 30] = [
    5, 6, 8, 10, 12, 15, 17, 23, 30, 38, 48, 59, 73, 88, 105, 129, 129, 144, 169, 196, 224, 256, 291, 328,
    368, 398, 437, 480, 545, 564,
];
/// Of that Unit, the percent a Poisonous one destroys: it hits any of them.
pub const BG_BOT_POISON: i32 = 45;
/// In percent, what a trick for one fight is worth to a seat that is behind.
pub const BG_BOT_BEHIND: i32 = 125;
/// The weakest strength that sends its smallest Unit first when it is ahead.
pub const BG_BOT_LEADS_SMALL_FROM: usize = 4;
/// The rounds a Unit is expected to stay.
pub const BG_BOT_STAY: i32 = 3;
/// The round a game is expected to last to.
pub const BG_BOT_GAME: i32 = 13;
/// What a card must be worth over its price to be bought before the shop is refreshed.
pub const BG_BOT_LOOK: i32 = 50;
/// How much better than the weakest Unit a card must be to take its lane.
pub const BG_BOT_REPLACE_MARGIN: i32 = 25;
/// Cards in hand from which a bot sells even one of a pair it cannot play.
pub const BG_BOT_HAND_FULL: usize = 8;
/// Health and Armor from which a bot on a losing streak puts off its next tier.
pub const BG_BOT_DANGER: i32 = 12;
/// How often a trigger comes up, in tenths of a round.
pub const BG_BOT_TRIGGERS: [(BgTrigger, i32); 15] = [
    (BgTrigger::RoundStart, 10),
    (BgTrigger::ShopEnd, 10),
    (BgTrigger::Bought, 30),
    (BgTrigger::FriendPlayed, 25),
    (BgTrigger::SpellCast, 7),
    (BgTrigger::TrapSet, 4),
    (BgTrigger::FriendSold, 6),
    (BgTrigger::Ate, 3),
    (BgTrigger::Refreshed, 10),
    (BgTrigger::TieredUp, 4),
    (BgTrigger::Won, 5),
    (BgTrigger::Lost, 5),
    (BgTrigger::FriendDied, 40),
    (BgTrigger::EnemyDied, 40),
    (BgTrigger::Combat, 10),
];
/// The cards a shop is expected to see played.
pub const BG_BOT_PLAYS: i32 = 4;
/// A keyword's worth on a Unit: flat, and for each point of its Attack.
pub const BG_BOT_KEYWORDS: [(KeywordKind, i32, i32); 14] = [
    (KeywordKind::Taunt, 8, 0),
    (KeywordKind::DivineShield, 20, 5),
    (KeywordKind::Reborn, 12, 7),
    (KeywordKind::Windfury, 0, 7),
    (KeywordKind::Cleave, 0, 9),
    (KeywordKind::Poisonous, 60, 0),
    (KeywordKind::FirstStrike, 0, 4),
    (KeywordKind::Ranged, 15, 0),
    (KeywordKind::Flying, 25, 0),
    (KeywordKind::Charge, 0, 5),
    (KeywordKind::Indestructible, 120, 0),
    (KeywordKind::Armor, 15, 0),
    (KeywordKind::CantAttack, 0, -9),
    (KeywordKind::Flexible, 15, 0),
];
/// Room in the backrow for one more Unit once every lane is taken: what the Flexible that gives it is worth on top.
pub const BG_BOT_SLOT: i32 = 60;
/// Each lane further right is worth this percent less to a Unit's first attack.
pub const BG_BOT_LANE_STEP: i32 = 4;

/// Tests only (here and below): the whole-run walks' tuning (`walk_tests`). Each is `#[cfg(test)]`, so the
/// shipped crate and the spec's constants table (B33's check reads only the lines before the first
/// `#[cfg(test)]`, as the engine's `config.rs` does) hold dungeon rules only. Seeded runs each content
/// plays in `walk_tests` (§15.13, a strawman).
#[cfg(test)]
pub const WALK_SEEDS: usize = 25;
/// A walk's refused random picks retried before it falls back to the free way on.
#[cfg(test)]
pub const WALK_TRIES: usize = 8;
/// Percent of a walk's steps forced onto the free way on, so narrow paths stay covered.
#[cfg(test)]
pub const WALK_WAY_ON_PERCENT: i32 = 10;
/// Percent of a walk's fights lost, so losses and dead runs stay covered.
#[cfg(test)]
pub const WALK_LOSS_PERCENT: i32 = 10;
/// Seeds past `WALK_SEEDS` the ignored daily content-coverage sweep (`walk_tests`) walks, every one of them,
/// with the forced-leftover walks after them.
#[cfg(test)]
pub const WALK_DAILY_SEEDS: usize = 300;
/// Forced walks the content-coverage tests (`walk_tests`) run after their random ones until nothing is left
/// unused, each rigging the nodes stepped on and each offer as it opens with ids no walk has met yet; alone
/// they meet every id.
#[cfg(test)]
pub const WALK_FORCE_WALKS: usize = 4;
/// Steps before a walk counts as a loop: the map is 24 rows and every shop stay spends stock or funds, so
/// only a real loop reaches it.
#[cfg(test)]
pub const WALK_MAX_STEPS: usize = 5000;
/// Most damage a walk's random fight report deals.
#[cfg(test)]
pub const WALK_DAMAGE_MAX: i32 = 50;
/// Most healing a walk's random fight report does.
#[cfg(test)]
pub const WALK_HEALING_MAX: i32 = 10;
/// Most cards a walk's random fight report draws.
#[cfg(test)]
pub const WALK_DRAWN_MAX: i32 = 15;
/// Most turns a walk's random fight report lasts.
#[cfg(test)]
pub const WALK_TURNS_MAX: i32 = 12;
/// Damage a walk's synthetic lost-fight report deals (nonzero, so a reducer that drops it fails the step check).
#[cfg(test)]
pub const WALK_LOSS_DAMAGE: i32 = 7;
/// Healing a walk's synthetic lost-fight report does.
#[cfg(test)]
pub const WALK_LOSS_HEALING: i32 = 2;
/// Cards a walk's synthetic lost-fight report draws.
#[cfg(test)]
pub const WALK_LOSS_DRAWN: i32 = 5;
/// Turns a walk's synthetic lost-fight report lasts.
#[cfg(test)]
pub const WALK_LOSS_TURNS: i32 = 4;
/// Seeds per content the map fuzz test (`map_fuzz_tests`) walks, fight reports stubbed.
#[cfg(test)]
pub const MAP_FUZZ_SEEDS: usize = 10;
/// Seeds per content the abandon walk (`map_fuzz_tests`) runs: each stops at a step its own rng picks and
/// abandons.
#[cfg(test)]
pub const MAP_FUZZ_ABANDON_SEEDS: usize = 40;
/// The abandon walk draws its stop step below this: about a run's length in steps, so the abandons reach
/// the later phases as well as the first fights.
#[cfg(test)]
pub const MAP_FUZZ_ABANDON_STEP_MAX: i32 = 60;
/// Seeds per content the ignored daily map fuzz sweep walks.
#[cfg(test)]
pub const MAP_FUZZ_DAILY_SEEDS: usize = 300;
/// Seeds per day the Assault walk (`assault::walk_tests`) folds: wins, losses and abandons across several
/// days, so the day deal varies.
#[cfg(test)]
pub const ASSAULT_WALK_SEEDS: usize = 8;
/// Days the Assault walk folds on.
#[cfg(test)]
pub const ASSAULT_WALK_DAYS: [&str; 3] = ["2027-05-06", "2027-05-07", "2027-08-11"];
/// Percent of a walked fight lost, so losses stay covered.
#[cfg(test)]
pub const ASSAULT_WALK_LOSS_PERCENT: i32 = 30;
/// Percent of a walked briefing or fight abandoned, so abandons stay covered.
#[cfg(test)]
pub const ASSAULT_WALK_ABANDON_PERCENT: i32 = 15;
/// Most turns a walked synthetic fight report lasts (`turns == 0` counts; only a negative count is refused).
#[cfg(test)]
pub const ASSAULT_WALK_TURNS_MAX: i32 = 12;
/// Extra dates past `ASSAULT_WALK_DAYS` the deal-coverage test (`assault::walk_tests`) walks, in year
/// order, until every doctrine, Commander and escalation kind is dealt or the cap runs out.
#[cfg(test)]
pub const ASSAULT_WALK_COVER_DAYS: usize = 60;
/// Seeds `map_tests` deals a map from on each content (R3583000, R3583001).
#[cfg(test)]
pub const MAP_SEEDS: usize = 200;
/// Seeds whose maps `map_tests` pins by checksum: the deal's rarer branches (a route's spread within the
/// bounds, a row of one kind alone) turn up once in some hundreds of seeds.
#[cfg(test)]
pub const MAP_PIN_SEEDS: usize = 3000;
/// Lobbies of bots the Battlegrounds walk (`battlegrounds::walk_tests`) plays, 2 to 8 seats in turn.
#[cfg(test)]
pub const BG_WALK_GAMES: usize = 210;
/// Lobbies the ignored daily walk plays.
#[cfg(test)]
pub const BG_WALK_DAILY_GAMES: usize = 1000;
/// Tests that share the walk's lobbies.
#[cfg(test)]
pub const BG_WALK_SHARDS: usize = 4;
/// Of this many lobbies in a row the walk folds the first `BG_WALK_SHARDS` again from their logs.
#[cfg(test)]
pub const BG_WALK_FOLD_EACH: usize = 20;
