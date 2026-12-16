//! Every number of the dungeon run (CLAUDE.md rule 9), each named by the section of
//! `docs/dungeon-run.md` (or, for the Assault, `docs/infinite-assault.md`) that sets it. The numbers
//! are spec §15's and §16's (their constants tables list each one); one the plan marks a strawman is
//! to be tuned (§15.13).

use jackioh_engine::config::{
    AI_DIFFICULTY, DECK_SIZE, DRAW_EVERY_TURN, HERO_HEALTH, HUMAN_HANDICAP, Handicap, LIBRARY_CAP,
};
use jackioh_engine::wire::{PrintedRarity, SetName, Tag};

use crate::assault::AssaultUpgradeKind;
use crate::{RunByFight, RunCampfireTier, RunNodeKind, RunTier};

/// DR2: the letters of a seed.
pub const RUN_SEED_LENGTH: usize = 6;

/// DR4: the map's acts, each ending at its boss's row: a mini-boss's, then the final boss's for the last.
pub const RUN_ACTS: usize = 3;
/// DR4, a strawman: the rows of nodes in each act before its boss's row.
pub const RUN_ACT_ROWS: usize = 7;
/// DR4, a strawman: the columns of the grid the map's rows lie on.
pub const RUN_MAP_COLUMNS: usize = 7;
/// DR4, a strawman: the seeded walks up each act, each from its own column of the act's first row.
pub const RUN_MAP_PATHS: usize = 6;
/// DR4: the fewest fights on any route from a start to the final boss, the bosses counted.
pub const RUN_ROUTE_FIGHTS_MIN: i32 = 12;
/// DR4: the most fights on any route from a start to the final boss, the bosses counted.
pub const RUN_ROUTE_FIGHTS_MAX: i32 = 16;
/// DR4: the fewest tiles on any route from a start to the final boss.
pub const RUN_ROUTE_TILES_MIN: i32 = 8;
/// DR4: the chance, in percent, that a fight node of the map is an elite.
pub const RUN_ELITE_PERCENT: i32 = 30;
/// DR5: the chance, in percent, that a fight node that is no elite is a ghost.
pub const RUN_GHOST_PERCENT: i32 = 10;
/// DR4, DR7: the weights of a tile node's kind.
pub const RUN_TILE_WEIGHTS: [(RunNodeKind, i32); 5] = [
    (RunNodeKind::Shop, 2),
    (RunNodeKind::Campfire, 2),
    (RunNodeKind::Event, 3),
    (RunNodeKind::Chest, 2),
    (RunNodeKind::Shrine, 1),
];

/// DR3: the cards of a starting deck, at every level.
pub const RUN_STARTER_SIZE: usize = 10;
/// DR3: the starting deck's kinds of slot: Common, Rare, Epic, Legendary, Mythic and Anything.
pub const RUN_SLOT_COUNT: usize = 6;
/// DR3, a strawman: the starting deck's slots at each level, from level 1, as counts of Common, Rare,
/// Epic, Legendary, Mythic and Anything slots. Each row holds `RUN_STARTER_SIZE`.
pub const RUN_SLOT_LADDER: [[usize; RUN_SLOT_COUNT]; 6] = [
    [5, 4, 0, 0, 0, 1],
    [4, 4, 1, 0, 0, 1],
    [3, 4, 2, 0, 0, 1],
    [2, 3, 3, 1, 0, 1],
    [1, 2, 3, 2, 1, 1],
    [0, 2, 3, 2, 1, 2],
];
/// DR3: the cards any starting deck may hold before anything is extracted. Placeholders until the
/// designer's list: the 20 Training Grounds Commons and Rares with the fewest script lines (the
/// catalog's `loc`), in catalog order, 14 Commons and 6 Rares. The first `RUN_STARTER_SIZE` fit level
/// 1's slots.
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
/// DR3: the named starting decks the start screen offers, as `(id, name, theme, cards)`.
/// Placeholders until the designer's lists (as `RUN_STARTER_CARDS` is): each holds
/// `RUN_STARTER_SIZE` distinct cards of `RUN_STARTER_CARDS` fitting level 1's slots, so any player
/// may pick any of them from their first run, then tweak the picks in the builder.
pub const RUN_PRESET_DECKS: [(&str, &str, &str, [&str; RUN_STARTER_SIZE]); 3] = [
    (
        "first-charge",
        "First Charge",
        "Cheap units that hit fast and hit hard.",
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
/// DR3, DR9, a strawman: the Embers each level of the starting deck costs from the one before it, so
/// `RUN_LEVEL_EMBERS[0]` buys level 2. One per step of `RUN_SLOT_LADDER`.
pub const RUN_LEVEL_EMBERS: [i64; RUN_SLOT_LADDER.len() - 1] = [10, 25, 45, 70, 100];
/// DR3: the most artifacts a run starts with.
pub const RUN_STARTER_ARTIFACTS_MAX: usize = 3;
/// DR3: the most points of artifacts a run starts with.
pub const RUN_STARTER_ARTIFACT_POINTS: i32 = 8;
/// DR3: an artifact's points by its tier.
pub const RUN_TIER_POINTS: [(RunTier, i32); 5] = [
    (RunTier::Bronze, 1),
    (RunTier::Silver, 2),
    (RunTier::Gold, 3),
    (RunTier::Platinum, 4),
    (RunTier::Diamond, 5),
];

/// DR5: the health a run starts with, before wins, campfires, events and passives raise it.
pub const RUN_MAX_HP: i32 = HERO_HEALTH;
/// DR5, R3586000: the enemy tiers each act's `RUN_ACT_ROWS` rows spread over, its first row at the
/// lowest and its last before the boss at the highest; its boss stands one tier higher.
pub const RUN_ACT_TIERS: usize = 4;
// R3586000: an act's last row before its boss reaches its highest tier.
const _: () = assert!(RUN_ACT_ROWS >= RUN_ACT_TIERS);

/// R3586001: `HUMAN_HANDICAP` at this mana cap and bonus (R181), `opening` more opening cards (R182)
/// or, below 0, that many fewer (R3582000), turn draws every `draw_every`th turn (R3582000) and a hero
/// at `hero_health` (R290).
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

/// R3586001: a boss's row: a practice tier's resources (`AI_DIFFICULTY`, R180), its hero at
/// `hero_health`.
const fn with_health(base: Handicap, hero_health: i32) -> Handicap {
    Handicap {
        hero_health: Some(hero_health),
        ..base
    }
}

/// DR5, R3586001, a strawman: each tier's enemy from tier 1, its handicap and hero health; every fight
/// but an elite reads it, ghosts and bosses included; tiers 5, 10 and 15 are Easy's, Medium's and
/// Hard's resources with their own health; a row's `deck_size` is not read.
pub const RUN_TIERS: [Handicap; RUN_ACTS * (RUN_ACT_TIERS + 1)] = [
    tier_row(2, 0, -2, 2, 10),               // 1
    tier_row(2, 0, -1, 2, 12),               // 2
    tier_row(3, 0, -1, 2, 14),               // 3
    tier_row(3, 0, -1, DRAW_EVERY_TURN, 16), // 4
    with_health(AI_DIFFICULTY.easy, 25),     // 5, the first mini-boss
    tier_row(3, 0, 0, DRAW_EVERY_TURN, 18),  // 6
    tier_row(4, 0, 0, DRAW_EVERY_TURN, 20),  // 7
    tier_row(4, 0, 0, DRAW_EVERY_TURN, 22),  // 8
    tier_row(4, 1, 0, DRAW_EVERY_TURN, 24),  // 9
    with_health(AI_DIFFICULTY.medium, 35),   // 10, the second mini-boss
    tier_row(4, 1, 0, DRAW_EVERY_TURN, 26),  // 11
    tier_row(5, 1, 0, DRAW_EVERY_TURN, 28),  // 12
    tier_row(5, 1, 1, DRAW_EVERY_TURN, 30),  // 13
    tier_row(6, 1, 1, DRAW_EVERY_TURN, 32),  // 14
    with_health(AI_DIFFICULTY.hard, 50),     // 15, the final boss
];
/// DR5, R3586001, a strawman: an elite's own rows, `(tier, row)`, one for each tier an elite stands
/// on, none weaker than the one before, each stronger than that tier's `RUN_TIERS` row. Tier 1's is
/// tier 2's since issue #4154, after which its old row (a turn draw every other turn, 16 health) cost
/// run-sim's player no more HP than tier 1's normal fight. Both open with a whole hand since issue #4159
/// (R4159000): with one card fewer, the hand evaluation alone cost that player 7 HP over the band's
/// six fights, against tier 1's 13.
pub const RUN_ELITE_TIERS: [(usize, Handicap); RUN_ACTS * RUN_ACT_TIERS] = [
    (1, tier_row(3, 0, 0, DRAW_EVERY_TURN, 19)),
    (2, tier_row(3, 0, 0, DRAW_EVERY_TURN, 19)),
    (3, tier_row(3, 0, 0, DRAW_EVERY_TURN, 20)),
    (4, tier_row(4, 0, 0, DRAW_EVERY_TURN, 22)),
    (6, tier_row(4, 0, 0, DRAW_EVERY_TURN, 24)),
    (7, tier_row(4, 1, 0, DRAW_EVERY_TURN, 26)),
    (8, tier_row(5, 1, 0, DRAW_EVERY_TURN, 28)),
    (9, tier_row(5, 1, 1, DRAW_EVERY_TURN, 30)),
    (11, tier_row(5, 1, 1, DRAW_EVERY_TURN, 32)),
    (12, tier_row(6, 1, 1, DRAW_EVERY_TURN, 34)),
    (13, tier_row(6, 1, 1, DRAW_EVERY_TURN, 36)),
    (14, tier_row(7, 1, 1, DRAW_EVERY_TURN, 38)),
];
/// DR5: an enemy's deck, its own cards first and the rest dealt from the pool.
pub const RUN_ENEMY_DECK_SIZE: usize = DECK_SIZE as usize;
/// DR5: the lowest tier of a mini-boss's drop when its content names none.
pub const RUN_MINI_BOSS_DROP_TIER: RunTier = RunTier::Gold;

/// DR6: the chance, in percent, that a won fight offers an artifact. A boss's drop is preseeded.
pub const RUN_ARTIFACT_PERCENT: RunByFight = RunByFight {
    fight: 10,
    elite: 25,
    ghost: 25,
    mini_boss: 100,
    boss: 100,
};
/// DR6, a strawman: the Coins a won fight pays.
pub const RUN_COINS: RunByFight = RunByFight {
    fight: 15,
    elite: 30,
    ghost: 30,
    mini_boss: 60,
    boss: 100,
};
/// DR6, a strawman: the Tickets a won fight pays.
pub const RUN_TICKETS: RunByFight = RunByFight {
    fight: 1,
    elite: 2,
    ghost: 2,
    mini_boss: 5,
    boss: 10,
};
/// DR6: the cards an opened pack shows, before passives add more.
pub const RUN_PACK_SIZE: usize = 8;
/// DR6: the cards of an opened pack the player keeps, before passives add more.
pub const RUN_KEEP: usize = 3;
/// DR6: the most cards of a pack anyone keeps.
pub const RUN_KEEP_MAX: usize = 5;
/// DR6, R2701000: the most cards a run deck holds, the engine's library cap, so every fight's setup
/// is one the engine starts. A card a full deck would gain is not gained.
pub const RUN_DECK_MAX: usize = LIBRARY_CAP as usize;

/// DR5/DR6: the max HP every won fight adds for the rest of the run, before refilling to the new max.
pub const RUN_WIN_MAX_HP: i32 = 5;
/// DR7: the max HP a campfire's rest adds for the rest of the run.
pub const RUN_CAMPFIRE_MAX_HP: i32 = 5;
/// DR7: the cards a campfire removes.
pub const RUN_CAMPFIRE_REMOVE: usize = 2;
/// DR7: the cards a shop sells.
pub const RUN_SHOP_CARDS: usize = 5;
/// DR7: the artifacts a shop sells.
pub const RUN_SHOP_ARTIFACTS: usize = 2;
/// DR7, a strawman: a shop card's Coin price by its rarity.
pub const RUN_CARD_PRICE: [(PrintedRarity, i32); 5] = [
    (PrintedRarity::Common, 20),
    (PrintedRarity::Rare, 35),
    (PrintedRarity::Epic, 60),
    (PrintedRarity::Legendary, 90),
    (PrintedRarity::Mythic, 130),
];
/// DR7, a strawman: a shop artifact's Coin price by its tier.
pub const RUN_ARTIFACT_PRICE: [(RunTier, i32); 5] = [
    (RunTier::Bronze, 50),
    (RunTier::Silver, 80),
    (RunTier::Gold, 120),
    (RunTier::Platinum, 160),
    (RunTier::Diamond, 220),
];
/// DR7: the shop's Coin price for removing a card.
pub const RUN_REMOVE_PRICE: i32 = 50;
/// DR7: the shop's Ticket price for making a card Radiant (a campfire does it free).
pub const RUN_RADIANT_TICKETS: i32 = 3;
/// DR7: the shop's Ticket price for buffing a card (a campfire does it free).
pub const RUN_BUFF_TICKETS: i32 = 2;
/// DR7: the Tickets an artifact's next level costs, times the level it is at.
pub const RUN_LEVEL_TICKETS: i32 = 5;
/// DR7: an artifact's highest level.
pub const RUN_ARTIFACT_LEVEL_MAX: i32 = 3;
/// DR7: the Coins a chest holds.
pub const RUN_CHEST_COINS: i32 = 40;
/// DR7: the Tickets a chest holds.
pub const RUN_CHEST_TICKETS: i32 = 2;
/// DR7: the chance, in percent, that a chest also holds an artifact.
pub const RUN_CHEST_ARTIFACT_PERCENT: i32 = 50;
/// DR7: the blessings a shrine offers to choose from.
pub const RUN_SHRINE_OFFERS: usize = 3;

/// DR9, a strawman: the score for each row of the map reached.
pub const RUN_SCORE_ROW: i64 = 10;
/// DR9, a strawman: the score for each fight won, by its kind.
pub const RUN_SCORE_FIGHT: RunByFight = RunByFight {
    fight: 20,
    elite: 50,
    ghost: 50,
    mini_boss: 100,
    boss: 200,
};
/// DR9, a strawman: the score for each point of damage the fights' reports dealt.
pub const RUN_SCORE_DAMAGE: i64 = 1;
/// DR9, a strawman: the score for each point of healing the fights' reports did.
pub const RUN_SCORE_HEALING: i64 = 1;
/// DR9, a strawman: the score for each card the fights' reports drew.
pub const RUN_SCORE_CARD_DRAWN: i64 = 2;
/// DR9: each mini-boss beaten multiplies the score by this percent.
pub const RUN_SCORE_MINI_BOSS_PERCENT: i64 = 150;
/// DR9: beating the final boss multiplies the score by this percent.
pub const RUN_SCORE_FINAL_BOSS_PERCENT: i64 = 200;
/// DR8, DR9, a strawman: each curse point adds this percent to the score.
pub const RUN_SCORE_CURSE_POINT_PERCENT: i64 = 10;
/// DR9, a strawman: the score one Ember is worth.
pub const RUN_SCORE_PER_EMBER: i64 = 100;

// The Vainglorious Sovereigns in the run (#6063 part 6, docs/vainglorious-sovereigns-set.md): the knobs that
// are not `sovereigns.json`'s data.

/// VS9, R6063503: an encounter's weight in the deal, by its rarity.
pub const RUN_ENCOUNTER_WEIGHTS: [(PrintedRarity, i32); 5] = [
    (PrintedRarity::Common, 8),
    (PrintedRarity::Rare, 4),
    (PrintedRarity::Epic, 2),
    (PrintedRarity::Legendary, 1),
    (PrintedRarity::Mythic, 1),
];
/// VS8, R6063504: the highest difficulty step an encounter is dealt at.
pub const RUN_ENCOUNTER_STEP_MAX: u8 = 3;
/// VS4, R6063502: an artifact card's run tier by its rarity, for its points and prices.
pub const RUN_ARTIFACT_RARITY_TIERS: [(PrintedRarity, RunTier); 5] = [
    (PrintedRarity::Common, RunTier::Bronze),
    (PrintedRarity::Rare, RunTier::Silver),
    (PrintedRarity::Epic, RunTier::Gold),
    (PrintedRarity::Legendary, RunTier::Platinum),
    (PrintedRarity::Mythic, RunTier::Diamond),
];
/// VS5, R6063506: each act's campfire tier, from the first act.
pub const RUN_CAMPFIRE_TIERS: [RunCampfireTier; RUN_ACTS] = [
    RunCampfireTier::Comfy,
    RunCampfireTier::Cozy,
    RunCampfireTier::CozyComfy,
];
/// VS5: Meditate's most cards removed, by campfire tier, Comfy first.
pub const RUN_MEDITATE_REMOVE: [usize; 3] = [1, 2, 3];
/// VS5: the least and the most a card Rest makes Radiant costs, by campfire tier; none for any card.
pub const RUN_REST_COSTS: [Option<(i32, i32)>; 3] = [Some((1, 2)), Some((0, 3)), None];
/// VS5: the tiers of a held artifact card Smith makes Radiant, by campfire tier; none for any.
pub const RUN_SMITH_TIERS: [Option<&[RunTier]>; 3] = [
    Some(&[RunTier::Bronze]),
    Some(&[RunTier::Bronze, RunTier::Silver, RunTier::Gold]),
    None,
];
/// VS5: the tiers of artifact Forage offers, by campfire tier; none for any.
pub const RUN_FORAGE_TIERS: [Option<&[RunTier]>; 3] = [
    Some(&[RunTier::Bronze]),
    Some(&[RunTier::Silver, RunTier::Gold]),
    None,
];
/// VS5: the artifacts Forage offers to take one of (Discover's three, §6.3).
pub const RUN_FORAGE_OFFERS: usize = 3;
/// VS5: Prepare's extra cards and turn-one mana in the next fight, by campfire tier.
pub const RUN_PREPARE: [i32; 3] = [1, 2, 3];

// The Infinite Assault (docs/infinite-assault.md IA1 to IA6): every number a strawman to tune
// against assault-sim (IA10).

/// IA4: the set the Assault deals (C1's, R4577000).
pub const ASSAULT_SET: SetName = SetName::InfiniteAssault;
/// IA4: the tag a Commander's cards carry (C1's, R4577001).
pub const ASSAULT_COMMANDER_TAG: Tag = Tag::Commander;
/// IA1: the prefix of a day's seed (`assault_day_seed`).
pub const ASSAULT_SEED_PREFIX: &str = "assault-";
/// IA2: the Assault's levels a day; a strawman.
pub const ASSAULT_LEVELS: u8 = 20;
/// IA2: the Commander levels, ranks I to IV in order; a strawman.
pub const ASSAULT_COMMANDER_LEVELS: [u8; 4] = [5, 10, 15, 20];
/// IA6: the days of records the device keeps; a strawman.
pub const ASSAULT_HISTORY_DAYS: u32 = 30;
/// IA2: the resources every level starts from: Easy's, the human's opening draw included.
pub const ASSAULT_BASE_HANDICAP: Handicap = AI_DIFFICULTY.easy;
/// IA2: a normal level's hero health, `(base, per level)`; a strawman.
pub const ASSAULT_HERO_HEALTH: (i32, i32) = (20, 1);
/// IA2: a Commander level's hero health, `(base, per level)`; a strawman. 5 a level since issue #4783,
/// whose card balance let level 20 be won 2 of 6 in the band (R4583000), from 2 (3 held it at 2 of 6);
/// 40 at base since the release (R4597002), from 30, with `ASSAULT_COMMANDER_UPGRADES`; 6 a level since
/// issue #5156 (R5156001), whose AI won level 20 on 2 of the band's 8 days at 5.
pub const ASSAULT_COMMANDER_HEALTH: (i32, i32) = (40, 6);
/// IA2: the upgrades a Commander level takes after its card step; a strawman. 2 since the release
/// (issue #4597, R4597002), whose real Commanders fell at level 5 more easily than level 4's deck.
pub const ASSAULT_COMMANDER_UPGRADES: usize = 2;
/// IA2: the cards fewer in the opening draw on the first levels; a strawman.
pub const ASSAULT_FEWER_OPENING: i32 = 1;
/// IA2: the last level dealing fewer opening cards; a strawman.
pub const ASSAULT_FEWER_OPENING_LEVELS: u8 = 3;
/// IA2: the deck's size before Bigger Dataset; a strawman.
pub const ASSAULT_DECK_SIZE: i32 = DECK_SIZE;
/// IA2: level 1's deck as Common, Rare, Epic, Legendary and Mythic slots; a strawman.
pub const ASSAULT_START_SLOTS: [i32; 5] = [19, 6, 0, 0, 0];
/// IA2: the slots a card step promotes; a strawman.
pub const ASSAULT_CARD_STEP: i32 = 4;
/// IA2: the rarest slot a level may hold, each `(from level, rarest slot)`; a strawman.
pub const ASSAULT_RARITY_CEILING: [(u8, PrintedRarity); 4] = [
    (1, PrintedRarity::Rare),
    (4, PrintedRarity::Epic),
    (8, PrintedRarity::Legendary),
    (14, PrintedRarity::Mythic),
];
/// IA2: the chance, in percent, that a normal level's escalation is a card step; a strawman.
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

/// Tests only: the whole-run walks' tuning (`walk_tests`). Each is `#[cfg(test)]`, so the shipped
/// crate and the spec's constants table (B33's check reads only the lines before the first
/// `#[cfg(test)]`, as the engine's `config.rs` does) hold dungeon rules only.
/// Tests only: the whole-run walks (`walk_tests`): how many seeded runs each content plays (§15.13,
/// a strawman tuned so `cargo test -p jackioh-run` stays a few seconds).
#[cfg(test)]
pub const WALK_SEEDS: usize = 25;
/// Tests only: a walk's refused random picks retried before it falls back to the free way on.
#[cfg(test)]
pub const WALK_TRIES: usize = 8;
/// Tests only: the percent of a walk's steps forced onto the free way on, so narrow paths stay
/// covered.
#[cfg(test)]
pub const WALK_WAY_ON_PERCENT: i32 = 10;
/// Tests only: the percent of a walk's fights lost, so losses and dead runs stay covered.
#[cfg(test)]
pub const WALK_LOSS_PERCENT: i32 = 10;
/// Tests only: the steps before a walk is a loop: the map is 24 rows, and every shop stay spends
/// stock or funds, so only a real loop reaches it.
#[cfg(test)]
pub const WALK_MAX_STEPS: usize = 5000;
/// Tests only: the most damage a walk's random fight report deals.
#[cfg(test)]
pub const WALK_DAMAGE_MAX: i32 = 50;
/// Tests only: the most healing a walk's random fight report does.
#[cfg(test)]
pub const WALK_HEALING_MAX: i32 = 10;
/// Tests only: the most cards a walk's random fight report draws.
#[cfg(test)]
pub const WALK_DRAWN_MAX: i32 = 15;
/// Tests only: the most turns a walk's random fight report lasts.
#[cfg(test)]
pub const WALK_TURNS_MAX: i32 = 12;
/// Tests only: the seeds per content the map fuzz test (`map_fuzz_tests`) walks with stubbed
/// fight reports.
#[cfg(test)]
pub const MAP_FUZZ_SEEDS: usize = 10;
/// Tests only: the seeds per content the ignored daily map fuzz sweep walks.
#[cfg(test)]
pub const MAP_FUZZ_DAILY_SEEDS: usize = 300;
/// Tests only: the seeds `map_tests` deals a map from on each content (R3583000, R3583001).
#[cfg(test)]
pub const MAP_SEEDS: usize = 200;
/// Tests only: the seeds whose maps `map_tests` pins by checksum: the deal's rarer branches (a route's
/// spread within the bounds, a row of one kind alone) come up once in some hundreds of seeds, so it deals
/// 3,000 rather than `MAP_SEEDS`.
#[cfg(test)]
pub const MAP_PIN_SEEDS: usize = 3000;
