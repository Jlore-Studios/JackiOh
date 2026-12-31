//! The event union (SPEC §10.3), one per visible state change, each animated per BUILD M5-T4. Payloads carry
//! only ids and numbers, so an event list replays exactly (SURFACE §6.4).

use serde::{Deserialize, Serialize};

use crate::state::PlayRecord;
use crate::wire::actions::Selection;
use crate::wire::catalog_types::{
    CardType, Keyword, KeywordKind, PlayerId, PromptKind, Row, Zone, ZoneName, ZoneRef,
};
use crate::wire::emotes::EmoteId;
use crate::wire::string_union;
use crate::zones::TokenFace;

string_union! {
    /// A unit's battle position (§4.1).
    pub enum Position {
        Atk = "ATK",
        Def = "DEF",
    }
}

string_union! {
    /// `cardPlayed.from` (B5 E11, R454): played from the graveyard.
    pub enum PlayedFrom {
        Graveyard = "graveyard",
    }
}

/// R5237005 (FvH #60.1, #60.2): `cardPlayed.fromHand`, its hand place at the announce (§10.5): `index` 0 the
/// leftmost (R3558000) of `of` cards, it included. Public.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct HandPlace {
    pub index: i32,
    pub of: i32,
}

string_union! {
    /// `counterChanged.counter`.
    pub enum CounterKind {
        Plague = "plague",
        Grade = "grade",
        Brittle = "brittle",
        /// R3540000: a Unit's or a hero's Burn.
        Burn = "burn",
        /// R3540000: a Unit's or a hero's Toxic.
        Toxic = "toxic",
        /// R3548000: a player's Woozy, under its old name (R5181000) so events serialize as before.
        Woozy = "tipsy",
        /// R3548002: the game-wide worth of every Warhero Token.
        Warhero = "warhero",
        /// R5236000: Durability left after a use spent one (`spend_durability`).
        Durability = "durability",
    }
}

string_union! {
    /// `rotated.direction`.
    pub enum RotationDirection {
        Left = "left",
        Right = "right",
    }
}

string_union! {
    /// `swapped.what`.
    pub enum SwapWhat {
        Health = "health",
        Board = "board",
        Library = "library",
    }
}

string_union! {
    /// `PlayerId | "draw"`: who won (`gameOver.winner`, `GameState.result.winner`).
    pub enum Winner {
        P1 = "p1",
        P2 = "p2",
        Draw = "draw",
    }
}

impl From<PlayerId> for Winner {
    fn from(player: PlayerId) -> Winner {
        match player {
            PlayerId::P1 => Winner::P1,
            PlayerId::P2 => Winner::P2,
        }
    }
}

impl Winner {
    /// The winning seat, or `None` for a draw.
    pub fn player(self) -> Option<PlayerId> {
        match self {
            Winner::P1 => Some(PlayerId::P1),
            Winner::P2 => Some(PlayerId::P2),
            Winner::Draw => None,
        }
    }
}

string_union! {
    /// `countered.to` (E2: a steal sends it to a hand).
    pub enum CounteredTo {
        Graveyard = "graveyard",
        Exile = "exile",
        Hand = "hand",
        Gone = "gone",
    }
}

string_union! {
    /// R1366: `controlChanged.how`, §6.3 Steal or R1423's give; absent for a board move.
    pub enum ControlHow {
        Steal = "steal",
        Give = "give",
    }
}

string_union! {
    /// ME-SECRET, R860: Mind Games' hidden choice (`secretRevealed.choice`, a Fortify Mind's `guess`).
    pub enum SecretChoice {
        Greed = "greed",
        Attack = "attack",
        Defend = "defend",
    }
}

string_union! {
    /// ME-SECRET, R864: a prediction's outcome (`predicted.outcome`).
    pub enum PredictOutcome {
        Won = "won",
        Same = "same",
        Lost = "lost",
    }
}

string_union! {
    /// `redirected.what`.
    pub enum RedirectWhat {
        Damage = "damage",
        Attack = "attack",
        Target = "target",
    }
}

string_union! {
    /// R676: Glitch's four outcomes (`glitched.outcome`, config `GLITCH_OUTCOMES`).
    pub enum GlitchOutcome {
        Reset = "reset",
        Swap = "swap",
        Boards = "boards",
        Void = "void",
    }
}

string_union! {
    /// R1847000: what a starscape node gives (config `STARSCAPE_REWARDS`); `Edge` is the last node's.
    /// R8566017: the dealt map's nodes (`STARSCAPE_DEALT_NODES`) and its rare `AncientFleet`.
    pub enum StarscapeReward {
        Heal = "heal",
        Draw = "draw",
        Mana = "mana",
        Damage = "damage",
        Edge = "edge",
        Empty = "empty",
        Asteroid = "asteroid",
        FriendlyDrone = "friendlyDrone",
        JadeComet = "jadeComet",
        SpiceCrate = "spiceCrate",
        AncientFleet = "ancientFleet",
    }
}

string_union! {
    /// R981: a Feng Shui's verdict on a play (`fengShui.outcome`); a neutral play has none.
    pub enum FengShuiOutcome {
        Positive = "positive",
        Negative = "negative",
    }
}

string_union! {
    /// R1843002: what fleeing leaves the other player (`fled.opponent`): a draw, or a loss on Stinkyscape
    /// #148.1's Radiant face (`fled-decisive`).
    pub enum FleeOpponent {
        Draw = "draw",
        Loss = "loss",
    }
}

/// R1843000: a tally's vote (`VoteTally.ballots`, `votedOut.ballots`), counted once: the card's id and
/// definition.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Ballot {
    pub instance_id: String,
    pub def_id: String,
}

string_union! {
    /// R2652001: what a `rolled` batch threw: coins, or dice of `rolled.sides` faces.
    pub enum RollKind {
        Coin = "coin",
        Die = "die",
    }
}

string_union! {
    /// R2783000: the hook a `hookResolving` marks (a Spell's effect is a Cry). R5189000 adds, each named as
    /// its `Script` hook: `onPlayHook`, the attack and ally hooks, a start-of-game and an enters-hand clause,
    /// and a delayed effect at its R62 point (`delayed`).
    pub enum HookKind {
        Cry = "cry",
        Death = "death",
        StartOfTurn = "startOfTurn",
        EndOfTurn = "endOfTurn",
        Whenever = "whenever",
        Activate = "activate",
        OnPlayHook = "onPlayHook",
        WhenAttacks = "whenAttacks",
        AfterAttack = "afterAttack",
        AfterAttacked = "afterAttacked",
        AllyAttacked = "allyAttacked",
        AllyAttack = "allyAttack",
        StartOfGame = "startOfGame",
        EntersHand = "entersHand",
        Delayed = "delayed",
    }
}

/// R2652001: one coin or die of a `rolled` batch: `faces` every face drawn, Lucky and Luck rerolls after the
/// first (§6.1, R987, R1438); `kept` indexes the kept one.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RollResult {
    pub faces: Vec<i32>,
    pub kept: i32,
}

impl RollResult {
    /// The kept face, or 0 if none was drawn.
    pub fn kept_face(&self) -> i32 {
        usize::try_from(self.kept)
            .ok()
            .and_then(|at| self.faces.get(at))
            .copied()
            .unwrap_or(0)
    }

    /// Whether a coin landed heads (R2652001: `ROLL_HEADS`).
    pub fn heads(&self) -> bool {
        self.kept_face() == crate::config::ROLL_HEADS
    }
}

/// R4707000: the faces `from` to `to` a branching card checks its dice for, which the record keeps.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RollHit {
    pub from: i32,
    pub to: i32,
}

impl RollHit {
    /// Whether the card checks for `face`.
    pub fn holds(self, face: i32) -> bool {
        (self.from..=self.to).contains(&face)
    }
}

/// How a game ended: its winner and reason.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct GameResult {
    pub winner: Winner,
    pub reason: GameOverReason,
}

/// R1180005 (Meditative+ #17): the hand or deck card (`by`) answering its player's resolved enemy-targeting
/// Spell, and that enemy (`at`) (§10.5 step 7); on `cardResolved`, never forwarded.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SpellAnswer {
    pub by: String,
    pub at: Selection,
}

/// R8856000: one outcome a roll could have, at `odds` in `ROLL_EXPECTED_SCALE`ths.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ChanceOutcome {
    pub key: String,
    pub label: String,
    pub odds: i32,
}

/// R9983002: the row and the lanes a card filled as it died, `first` to `last` (a GIGA's two, R3546001).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DeathPlace {
    pub row: Row,
    pub first: i32,
    pub last: i32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum GameEvent {
    /// `formerId` (R227): its id before a play set it face-down under a new one; hidden with the card (R97).
    CardPlayed {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        cost_paid: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        x: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        embiggened: Option<bool>,
        /// R4672000: the declared choices (R81) in option order, for the game record only; never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        modes: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        former_id: Option<String>,
        /// B5 E11, R454: played from the graveyard, not the hand. Public.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        from: Option<PlayedFrom>,
        /// R119: permanents that arrived in this play before §10.5 step 4's announce, so do not answer it;
        /// never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        arrived_during: Option<Vec<String>>,
        /// R174, R212: the exit mark at the announce, for a later response to judge the card's stay; never
        /// forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        exits_from: Option<u32>,
        /// R2179002: a cast on draw or from its deck (R3920001), which no play count or trigger answers;
        /// never `false`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        on_draw: Option<bool>,
        /// R5237005: the card's `HandPlace`, only in a game holding a Felinors vs Humans card so no other
        /// hash moves; rules read it (`query::played_leftmost`). Public.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        from_hand: Option<HandPlace>,
        /// R7600000: the parts of the text the card gained off the field (a Smoothie's Fruits, R4440006), each
        /// on its face (R469); hidden with the card (R97), outside the rules' read.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        runs: Option<Vec<PlayRecord>>,
    },
    /// §10.5 step 7: the card finished resolving, after its Cry and Echo repeats and a Spell's move to
    /// graveyard or exile; R17's post-resolution traps answer this. `permanent`: still in play (R61).
    /// `costPaid` is `cardPlayed`'s (R65), 0 for a cast (R70). `radiant` is the face that resolved, on the
    /// event as the instance may have been reset (R89): its flag at step 7 if the card exists (a copy carries
    /// it, R34, R57), else the one it was played with; hidden with the card (R97).
    CardResolved {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        permanent: bool,
        cost_paid: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        radiant: Option<bool>,
        /// R119: permanents that arrived while this play resolved, which do not answer it. Never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        arrived_during: Option<Vec<String>>,
        /// R174, R212: the exit mark at step 7. A cast's `cardResolved` waits for its effect's loop (R70),
        /// which can remove the card and Reborn return a new body that, judged from here, is not "it". Never
        /// forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        exits_from: Option<u32>,
        /// R1180005: the hand or deck card answering this enemy-targeting Spell, and the enemy; never
        /// forwarded (a hidden card).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        answer: Option<SpellAnswer>,
        /// R2179002: a cast on draw or from its deck (R3920001), no play; never `false`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        on_draw: Option<bool>,
    },
    Summoned {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        row: Row,
        lane: i32,
        /// `formerId` (R227): as on `cardPlayed`, when the summon put an existing card face-down.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        former_id: Option<String>,
        /// R1088: the summoning card, for the client; no rule reads it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        source_id: Option<String>,
        /// R119: on a played card's step-4 `summoned`, as on `cardPlayed`; never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        arrived_during: Option<Vec<String>>,
        /// R174, R212: likewise, as on `cardPlayed`; never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        exits_from: Option<u32>,
        /// R2089000: as on `addedToHand`, the summoning seat when not `player`, for the game record (§9.11).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        creator: Option<PlayerId>,
        /// R2783001: the client's cue (Reborn's return, §6.1), as on `damage`; hidden with the card (R97).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        via: Option<KeywordKind>,
    },
    /// §4.4 step 5: `amount` got through. `absorbed` (R1360): what the target's Armor alone took at step 2 (0
    /// under Pierce), off the wire at 0 so an Armor-free hit serializes as before (D14). Public.
    Damage {
        source_id: Option<String>,
        target_id: String,
        amount: i32,
        combat: bool,
        #[serde(default, skip_serializing_if = "is_zero")]
        absorbed: i32,
        /// R2783001: the keyword behind it (Cleave, Trample, First Strike, Pierce), the client's cue, set by
        /// the engine, never a card (CLAUDE.md rule 5); hidden with the card (R97).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        via: Option<KeywordKind>,
        /// R5865000: a critical strike, shown with a "!" after its number. Only `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        crit: Option<bool>,
    },
    HealthLost {
        player: PlayerId,
        amount: i32,
    },
    Healed {
        target_id: String,
        amount: i32,
        /// R2783001: the cue (Lifesteal's heal, §4.4 step 8), as on `damage`; hidden with the card (R97).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        via: Option<KeywordKind>,
    },
    DivineShieldLost {
        instance_id: String,
    },
    /// R89: the card as it died: the layers' attack and max health, and its killer.
    Destroyed {
        instance_id: String,
        def_id: String,
        owner: PlayerId,
        /// Its controller as it died (R172), though a stolen unit goes to its owner's graveyard.
        controller: PlayerId,
        attack: i32,
        max_health: i32,
        killer_id: Option<String>,
        /// R89: set when the unit died Radiant (C+ #12.8, R409); never `false`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
        /// R4395001: a Field Spell, Trap or Field Trap that died as an Animated Unit (R383); never `false`.
        /// The trigger loop drops it, so a script reads the action's `events`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        animated: Option<bool>,
        /// R4423000: the card's on-field type as it died, if not its printed one (a Trap or Field Trap for a
        /// Cloaked set, R3777000, R783008; a Unit for an Animated one, R383). Rules read it; hidden with the
        /// card (R97).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        died_as: Option<CardType>,
        /// R8817000: the X/X and Armor X a token was summoned with, for a copy of it. Rules read it; hidden
        /// with the card (R97), out of every hash.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        token_face: Option<TokenFace>,
        /// R8974001: the killer's controller, set only when it died in the same check as a token or a stolen card
        /// exiled (R1849002). In no view and no hash.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        killer_controller: Option<PlayerId>,
        /// R9983002: where it stood, set only while a card on the field reads it (`tells_death_places`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        fell: Option<DeathPlace>,
        /// R2783001: the cue (Poisonous, else First Strike for §4.3's moved strike), as on `damage`; hidden
        /// with the card (R97).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        via: Option<KeywordKind>,
    },
    EnteredGraveyard {
        instance_id: String,
        def_id: String,
        owner: PlayerId,
    },
    Exiled {
        instance_id: String,
        def_id: String,
        owner: PlayerId,
    },
    Bounced {
        instance_id: String,
        def_id: String,
        owner: PlayerId,
    },
    /// §2.4, R4: a card burned on its way into a full hand, the hand cap's only event (R317); an ordinary
    /// card's `enteredGraveyard` follows, a unit-token card ceases to exist (R11).
    Burned {
        instance_id: String,
        def_id: String,
        owner: PlayerId,
        /// R5355000 (S #159): the burned card is Radiant, for the "Hand full" notice, as on R316's
        /// `libraryOverflow`; hidden with the card (R97), never `false`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
    },
    /// §2.4, R3, R315: an empty library's draw: `count` the fatigue count after, `amount` the hit before
    /// Armor; the hero's `damage` or a `damageAbsorbed` follows (R240, R1362). A replaced draw has none.
    /// Public.
    Fatigue {
        player: PlayerId,
        count: i32,
        amount: i32,
    },
    /// §2.4, R80, R316: a card a full library refused: `notCreated` a new card, `graveyard` (its owner's) an
    /// existing one, `ceased` a unit-token card (R11) or one R11 ends on its way into a library with room
    /// (R4821000). `player` owns the library; `instanceId` and `defId` follow R97.
    LibraryOverflow {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        outcome: LibraryOverflowOutcome,
        /// R316: the refused card is Radiant, so the board shows that face; hidden with the card (R97),
        /// never `false`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
        /// R316: the card a `notCreated` copy copied, by which a view judges it so a face-down trap's copy
        /// does not name it (R97); never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        copy_of: Option<String>,
    },
    Discarded {
        instance_id: String,
        def_id: String,
        owner: PlayerId,
        /// R3536001: Temporary discarded it; never `false`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        by_temporary: Option<bool>,
    },
    /// `turnDraw` (B5 E4, R457): the draw's number among `player`'s draws this turn (a fatigue draw counts, a
    /// limited one not). Public. Absent in setup (§2.1), hiding which draw a Quickdraw card replaced (R225).
    Drawn {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        turn_draw: Option<i32>,
        /// B5 E33: the draw took the drawer's last library card; never `false`. Public, as the library count
        /// says as much.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        emptied: Option<bool>,
    },
    /// `creator` (R2089000): on a Created card, the seat that made it when not `player`, for the game record
    /// (§9.11); never forwarded.
    AddedToHand {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        creator: Option<PlayerId>,
    },
    /// `creator` (R2089000): as on `addedToHand`, for a Created card shuffled into another seat's library.
    ShuffledIn {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        position: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        creator: Option<PlayerId>,
    },
    Buffed {
        instance_id: String,
        attack: i32,
        health: i32,
    },
    KeywordGranted {
        instance_id: String,
        keyword: Keyword,
        /// R46: the unit loses the keyword instead (the Taunt an Indestructible unit's knock-down takes for
        /// the turn), else no event (§10.3, R91); absent on a grant, never `false`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        lost: Option<bool>,
    },
    /// `brittle` is B3.3's count (R385). `placed` (B5 E19): the Plague Counters one placement put on, so
    /// "whenever Plague Counters are placed" answers it once. R3540000: for `burn` and `toxic`, `instance_id`
    /// may be `hero-<player>` and `placed` a gain's amount; a tick or a Vanilla's clearing has none.
    CounterChanged {
        instance_id: String,
        counter: CounterKind,
        value: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        placed: Option<i32>,
    },
    /// R177: `hiddenFrom` is set on a change to a library card, which no player could read (§3), so views
    /// keep it hidden for good; never forwarded.
    CostChanged {
        instance_id: String,
        cost: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        hidden_from: Option<Vec<PlayerId>>,
    },
    ModifierChanged {
        player: PlayerId,
        modifier_id: String,
        added: bool,
    },
    RadiantSet {
        instance_id: String,
        def_id: String,
        zone: Zone,
    },
    /// R177: `hiddenFrom` names who could not read the old card where it ceased (both for a library card, the
    /// other for a face-down trap, R33), so a view keeps it hidden from them; never forwarded. `creator`
    /// (R2089000): as on `addedToHand`, when not the new card's controller.
    Transformed {
        instance_id: String,
        from_def_id: String,
        to_def_id: String,
        new_instance_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        hidden_from: Option<Vec<PlayerId>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        creator: Option<PlayerId>,
    },
    Fused {
        instance_ids: Vec<String>,
        result_instance_id: String,
        def_id: String,
    },
    PositionSwitched {
        instance_id: String,
        position: Position,
    },
    /// `formerId` (R227): set when the move put the card face-down under a fresh id (C+ #35, R419); hidden
    /// with the card (R97). `how` (R1366): a steal or give, the client's. Public: which way, never which
    /// card.
    ControlChanged {
        instance_id: String,
        controller: PlayerId,
        row: Row,
        lane: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        former_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        how: Option<ControlHow>,
    },
    Rotated {
        direction: RotationDirection,
    },
    Swapped {
        what: SwapWhat,
    },
    Locked {
        player: PlayerId,
        row: Row,
        lane: i32,
    },
    /// R154: `row` and `lane` name the zone that flipped, for a client to point at without knowing the card;
    /// `instanceId` and `defId` follow §10.8's redaction (R97) for both seats (R2734000).
    TrapFired {
        instance_id: String,
        def_id: String,
        controller: PlayerId,
        row: Row,
        lane: i32,
        /// R2657001: a face-up Field Trap firing again, a plain trigger no "when one of your Traps reveals"
        /// answers; never `false`, so a first firing hashes as before.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        again: Option<bool>,
        /// R4586007: the attacker the firing answers, for a Figment's reveal to copy; set only in a game
        /// holding an Infinite Assault card (`recursion_log::kept`), so no other game's firing changes.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        attacker_id: Option<String>,
    },
    AttackDeclared {
        attacker_id: String,
        target_id: String,
        forced: bool,
        /// ME-ATTACKSUMMON (R1202): on a summoned substitute's attack, the card whose attack it replaces.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        instead_of: Option<String>,
    },
    AttackCancelled {
        attacker_id: String,
        target_id: String,
        by_instance_id: String,
    },
    ManaChanged {
        player: PlayerId,
        current: i32,
        max: i32,
    },
    TurnStarted {
        player: PlayerId,
        turn: i32,
        /// R845 (Meditative #19.1): an extra turn's banner turn; never `false`, so a normal turn serializes
        /// and hashes as before.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        extra: Option<bool>,
    },
    TurnEnded {
        player: PlayerId,
        turn: i32,
        unspent_mana: i32,
    },
    TurnAutoEnded {
        player: PlayerId,
        turn: i32,
    },
    /// R81, §10.6: `choiceId` and `kind` are the holder's; the other seat's view drops both (`view_for`).
    PromptOpened {
        player: PlayerId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        choice_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        kind: Option<PromptKind>,
    },
    /// R81, §10.6: `choiceId` as on `promptOpened`.
    PromptAnswered {
        player: PlayerId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        choice_id: Option<String>,
    },
    DrawOffered {
        player: PlayerId,
    },
    DrawAnswered {
        player: PlayerId,
        accept: bool,
    },
    /// MD-D29, R1127: `player` emoted, public; only a card that hears emotes answers it. Other emotes are
    /// R643's relay outside `reduce`.
    Emoted {
        player: PlayerId,
        emote: EmoteId,
    },
    GameOver {
        winner: Winner,
        reason: GameOverReason,
        /// R7053001: the card whose held win ended the game (`winGame`, `altWin`, `flee` or a carried win),
        /// public once it wins; absent on every other ending and on a draw between two holders.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        won_by: Option<String>,
    },
    // B3 and B5 events: each has BUILD M5-T4 rows in the client's `ANIMATIONS` and `SOUND_CUES` and follows
    // R97 in `viewFor`.
    /// B5 E1: a play or cast is paid for and about to move (§10.5 steps 3 to 4), the window a Counter
    /// answers. `cardType` is the type it is played as (B2.7); `targets` what it declared, a hero as
    /// `hero-<player>`. A face-down set shows the other player only its zone, as `cardPlayed` would (R97,
    /// R227).
    CardAnnounced {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        card_type: CardType,
        cost_paid: i32,
        targets: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        row: Option<Row>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        lane: Option<i32>,
        /// Never `false`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        face_down: Option<bool>,
    },
    /// B5 E1: an announced play was canceled; `to` is where the card went (E2: a steal, to a hand).
    Countered {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        by_instance_id: Option<String>,
        to: CounteredTo,
    },
    /// B5 E2, E16, R466: a card changed owner moving to the thief's hand from `zone`. A viewer reads it if
    /// they could there (the hand's holder, all for a public pile or face-up zone, a face-down zone's
    /// controller, none for a library) or can now (R97). `readableFrom` names the former; never forwarded.
    Stolen {
        instance_id: String,
        def_id: String,
        from: PlayerId,
        to: PlayerId,
        /// One of "hand" | "library" | "resolving" | "graveyard" | "exile" | "field".
        #[cfg_attr(
            feature = "ts",
            ts(type = "\"hand\" | \"library\" | \"resolving\" | \"graveyard\" | \"exile\" | \"field\"")
        )]
        zone: ZoneName,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        readable_from: Option<Vec<PlayerId>>,
    },
    /// B5 E20: a Locked zone opened again.
    Unlocked {
        player: PlayerId,
        row: Row,
        lane: i32,
    },
    /// B3.2, R384: a card's Activate ability was used; `ability` names it (`"activate"` if it has one).
    Activated {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        ability: String,
    },
    /// B3.1, R383: a backrow card stepped into a unit zone as a Unit. `carried` (R446): a carried Unit
    /// stepping down, still on the field, as its zone stopped carrying it.
    Animated {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        backrow_lane: i32,
        unit_lane: i32,
        /// Never `false`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        carried: Option<bool>,
    },
    /// B3.1, R383: an "Animated on your turn" card went back to its backrow zone.
    Deanimated {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        unit_lane: i32,
        backrow_lane: i32,
    },
    /// B3.3, R385, R638: a Brittle count on the field reached 0, destroying the card.
    Crumbled {
        instance_id: String,
        def_id: String,
        owner: PlayerId,
        /// Always "field".
        #[cfg_attr(feature = "ts", ts(type = "\"field\""))]
        zone: ZoneName,
    },
    /// B3.4, R386: one Degrade or Upgrade change. `hiddenFrom` (R177): who could not read the card where it
    /// changed, kept hidden for good; never forwarded.
    Degraded {
        instance_id: String,
        def_id: String,
        change: TuningChange,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        hidden_from: Option<Vec<PlayerId>>,
    },
    Upgraded {
        instance_id: String,
        def_id: String,
        change: TuningChange,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        hidden_from: Option<Vec<PlayerId>>,
    },
    /// B3.4, Classic+ #41: a card's number set outright (`key` as in `numbersOn`); `hiddenFrom` as on
    /// `degraded`.
    NumberChanged {
        instance_id: String,
        def_id: String,
        key: String,
        value: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        hidden_from: Option<Vec<PlayerId>>,
    },
    /// B5 E9: a damage instance, attack or chosen target moved; ids as `damage` writes them.
    Redirected {
        what: RedirectWhat,
        from_id: String,
        to_id: String,
        by_instance_id: Option<String>,
    },
    /// B5 E7: a hero's health was set, not damage or heal (R18's lose health is nearest).
    HealthSet {
        player: PlayerId,
        health: i32,
        source_id: Option<String>,
    },
    /// Classic #90 (E33): a quest's count moved or it completed.
    QuestProgressed {
        player: PlayerId,
        instance_id: String,
        quest: String,
        progress: i32,
        goal: i32,
    },
    QuestCompleted {
        player: PlayerId,
        instance_id: String,
        quest: String,
    },
    /// Classic+ #35 (E29): the board went back `turnsAgo` turns on the named sides.
    RolledBack {
        player: PlayerId,
        turns_ago: i32,
        sides: Vec<PlayerId>,
    },
    /// R436: Call to Chaos's rolled effects, to both players, in resolution order.
    ChaosRolled {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        effects: Vec<String>,
        /// R4707000: each rolled effect's place in its card's table, absent for a list done whole; the
        /// record's, never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        indices: Option<Vec<i32>>,
        /// R4707000: the table's size, set with `indices`; the record's too.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        table_size: Option<i32>,
    },
    /// B5 E22: a card left the field and came straight back to its zone (R78's reset, no Cry, no Death).
    Flickered {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        row: Row,
        lane: i32,
    },
    /// B5 E3: a draw a draw limit stopped: no card moved, no fatigue. Public, naming no card.
    DrawLimited {
        player: PlayerId,
    },
    /// B5 E10: an effect ended `player`'s turn (the turn's own `turnEnded` follows).
    TurnCutShort {
        player: PlayerId,
        by_instance_id: Option<String>,
    },
    /// R676–R679: `player`'s Glitch did one of four things. Public, naming no card: `reset` restarts the
    /// match, `swap` swaps the accounts' seats (`GameState.seatSwaps`), `boards` gives both fields other
    /// games' boards, `void` voids the match (`gameOver` `voided` follows).
    Glitched {
        player: PlayerId,
        outcome: GlitchOutcome,
    },
    /// R983: Feng Shui `source_id` judged `player`'s play of `instance_id` at §10.5 step 3: `positive` (made
    /// Radiant) or `negative` (Brittle 2 once it resolves). Public: only a face-up play is judged (R982).
    FengShui {
        instance_id: String,
        source_id: String,
        player: PlayerId,
        outcome: FengShuiOutcome,
    },
    /// R437: a card gained or lost a mark (a pending effect aimed at it), in both views; `color` is a client
    /// color key.
    Marked {
        instance_id: String,
        mark: String,
        color: String,
        added: bool,
    },
    /// ME-CN, R1301: a card both players read shows in Chinese from now on; one someone cannot read is
    /// translated silently (R440).
    Translated {
        instance_id: String,
    },
    /// R800: a discard guard stopped an effect's discard from `player`'s hand (no card moved, no random
    /// number drawn), `count` it would have taken. Public.
    DiscardPrevented {
        player: PlayerId,
        count: i32,
    },
    /// MD-D6 (Meditative #53): De-Radiant cleared the flag; the face swaps back, damage, buffs and tuning
    /// stay (§5.2). Hidden per zone like `radiantSet` (R440).
    Deradianted {
        instance_id: String,
        def_id: String,
        zone: Zone,
    },
    /// MD-D26 (Meditative #69): `player` paid `amount` mana for a play or activation. Public; emitted only
    /// while a card answers it, so other games hash as before.
    ManaSpent {
        player: PlayerId,
        amount: i32,
        #[serde(rename = "for")]
        for_: ManaSpentFor,
    },
    // M8, MN05: BUILD M5-T4 rows, redacted as `damage`.
    /// R1361: a hit the target's Armor took whole at §4.4 step 2, `absorbed` the hit after Spell Damage: a
    /// report, no damage instance (R63), so nothing answers it; `damage`'s fields and redaction (R97). R1362:
    /// an absorbed fatigue draw is one, from no source.
    DamageAbsorbed {
        source_id: Option<String>,
        target_id: String,
        absorbed: i32,
        combat: bool,
        /// R2783001: the client's cue, as on `damage`, for the hit Armor took; hidden with the card (R97).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        via: Option<KeywordKind>,
    },
    /// R5045000: a damage pool (R3550004) nullified `amount` of a hit on `target_id` at §4.4 step 3b;
    /// `instance_id` is the pool card (S+ #42, #123), one report per pool card in R68's order (R4022000).
    /// Nothing answers it (no number in R68's order, no hash moved). `source_id`, `target_id` and `combat`
    /// are `damage`'s, redacted alike (R97); the pool card is face up on the field, public.
    DamageNullified {
        instance_id: String,
        source_id: Option<String>,
        target_id: String,
        amount: i32,
        combat: bool,
    },
    /// R3857000: `player`'s hero gained `amount` kept Armor, `armor` after (§10.8). Nothing answers it (no
    /// number in R68's order). Public.
    ArmorGained {
        player: PlayerId,
        amount: i32,
        armor: i32,
    },
    /// R5183000: a hit on `player`'s hero's Armor (§4.4 step 2) wore 1 off it, `armor` after (§10.8). Nothing
    /// answers it (no number in R68's order). Public.
    ArmorWorn {
        player: PlayerId,
        armor: i32,
    },
    /// R3925000, §10.3: `player`'s interaction hit `RESOLUTION_EVENT_CAP` events: the rest was dropped and
    /// card text is off until the next interaction. Public.
    LoopCapped {
        player: PlayerId,
    },
    // M5, MB10's ME-JADE: BUILD M5-T4 rows, sent to both seats as is.
    /// R961: a player's Jade Counter rose to `value` (`effects::jade`). Public.
    JadeChanged {
        player: PlayerId,
        value: i32,
    },
    // Meditative MB05 (ME-SECRET, R860–R865)
    /// R860: a secret was kept; public only that it exists (player and id), never the choice.
    SecretChosen {
        player: PlayerId,
        secret_id: String,
    },
    /// R864: a secret was revealed by its reward resolving or a Fortify Mind's judging. Public.
    SecretRevealed {
        player: PlayerId,
        secret_id: String,
        choice: SecretChoice,
    },
    /// R864: a Fortify Mind's guess was judged against its linked secret. Public.
    Predicted {
        player: PlayerId,
        secret_id: String,
        guess: SecretChoice,
        outcome: PredictOutcome,
    },
    /// R831003: C+ #62's Papaya drew its curve for `player`: the zones it passes, at most one per lane, in
    /// lane order, before their cards are destroyed (R1704000). Public.
    CurveDrawn {
        player: PlayerId,
        cells: Vec<ZoneRef>,
    },
    /// R3554005 (S+ #109, #126, #127): `player`'s line from the source's zone through the lattice to the
    /// tile; public, board positions only.
    LineDrawn {
        player: PlayerId,
        cells: Vec<ZoneRef>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        laser: Option<bool>,
    },
    /// R1183002 (Meditative+ #18): the autopilot plays the rest of `player`'s turn `turn`. Public.
    AutopilotEngaged {
        player: PlayerId,
        turn: i32,
    },
    /// R1839002 (Stinkyscape's Dormant, §6.1): `player`'s Dormant card awakened into a Unit; its "When this
    /// awakens" answers this (§6.2). Public.
    Awakened {
        player: PlayerId,
        instance_id: String,
        def_id: String,
    },
    /// R3536000, R3536005: `player`'s card evolved; its Evolve text runs next. Public: the card was on the
    /// field or in a graveyard its viewer may read.
    Evolved {
        player: PlayerId,
        instance_id: String,
        def_id: String,
    },
    /// R1838000, R1838001: `player` Traded a Tradable card from hand. Public, naming no card: the card in is
    /// the next `shuffledIn`, the card out the `drawn` after, each hidden per zone (R97).
    Traded {
        player: PlayerId,
    },
    /// R7760020: `player` Disenchanted the card from hand into their graveyard. Public: the graveyard shows
    /// it. No discard, play or cast (R7760021).
    Disenchanted {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        /// R7783005: it left the leftmost slot; never `false`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        leftmost: Option<bool>,
    },
    // Stinkyscape's Credits and Marketplace: a Resource is a hand card (R2250000), so its events are a
    // hand's.
    /// R1840005: `player`'s Credits are now `value`. Public.
    MarketCreditsChanged {
        player: PlayerId,
        value: i32,
    },
    /// R1853003: `player` bought a card at the Marketplace for `credits` Credits (public). It names the card
    /// as `addedToHand` does, so a view hides it, face included, where the viewer may not read it (R97).
    MarketBought {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        /// The card bought is Radiant (R1853001); hidden with the card (R97), never `false`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
        credits: i32,
    },
    /// R1853003, R1861000: `player` sold a hand card at the Marketplace for `credits` Credits, ending it;
    /// public. Nothing emits it now (R4410000).
    MarketSold {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        /// The card sold is Radiant; never `false`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
        credits: i32,
    },
    /// R1852000 (Stinkyscape's Starship, §6.1): `player`'s Starship Piece `piece_id` died and a copy fused
    /// into their Dormant Starship `instance_id`, now of `pieces` pieces. `fresh`: a card made it
    /// fuse, no death (R7373000). Public, each card judged where it is (R97).
    StarshipFused {
        player: PlayerId,
        instance_id: String,
        piece_id: String,
        def_id: String,
        pieces: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        fresh: Option<bool>,
    },
    /// R1852003 (§6.3 Launch): `player` launched Starship `instance_id` as `name`; `pieces` are its
    /// definitions, oldest first. Its fused Cries and "When launched" answer this (§6.2). Public, judged
    /// where it is (R97).
    StarshipLaunched {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        name: String,
        pieces: Vec<String>,
    },
    // #1843: voted out and fled (R1843000–R1843005)
    /// R1843000: a card voted to remove `player`: the tally's `votes` now and `needed` (`VOTE_TALLY_SIZE`); a
    /// vote adding nothing has no event. The card is named as itself (R97).
    VoteCast {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        votes: i32,
        needed: i32,
    },
    /// R1843000: `player`'s tally was full at the state check's game-end point, removing them: the agreeing
    /// cards in vote order, just before `gameOver`, each named as itself (R97).
    VotedOut {
        player: PlayerId,
        ballots: Vec<Ballot>,
    },
    /// R1843002: `player` fled at the game-end point, leaving the other a draw or loss, just before
    /// `gameOver`. Public.
    Fled {
        player: PlayerId,
        opponent: FleeOpponent,
    },
    /// R1847001: `player` traveled to `node` (1 to `STARSCAPE_EDGE_TRAVELS`) of their starscape map, gaining
    /// `reward`; public.
    StarscapeTravelled {
        player: PlayerId,
        node: i32,
        reward: StarscapeReward,
    },
    /// R1850003: `player`'s permanent `instance_id` is held beneath `holder_id` until that card leaves the
    /// field. Only a face-up card is held; a view judges each card where it is, as for `exiled` (R97).
    Held {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        holder_id: String,
    },
    // #1855: Anomalies, the board swap (R1855000–R1855003)
    /// R1855000: `player`'s board is replaced by a preset: the `exiled` events after are its cards going, the
    /// `summoned` the preset's coming. Public.
    BoardReplaced {
        player: PlayerId,
        /// R3337000: the laid Stinkyscape Anomaly's code (`"WH"`, `"BF"`, …), set by Anomaly Found! and Call
        /// to Chaos (Scape Edition). Public.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        anomaly: Option<String>,
    },
    // #2652: coin flips and die rolls (R2652000, R2652001)
    /// R2652001: `player`'s card `instance_id` (`""` once gone; `def_id` names it) flipped coins or rolled
    /// `sides`-faced dice, one batch per verb call or hook, in draw order. Nothing answers it (no number in
    /// R68's order). R2652000: one its card made face-down in a backrow reaches only its controller unless
    /// that trap's `trapFired` follows in the same action, else both, the card named as itself (R97).
    /// `faceDown`: never `false` or forwarded.
    Rolled {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        kind: RollKind,
        sides: i32,
        rolls: Vec<RollResult>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        face_down: Option<bool>,
        /// R4707000: the faces a branching card checks its dice for; the game record's, never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        hit: Option<RollHit>,
        /// R8850002: each roll kept its worst face; the game record's, never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        worst_kept: Option<bool>,
    },
    // #2783: the event stream says why (R2783000, R2783001)
    /// R2783000: card `source_id` (of `def_id`; for a cardless hook, R127, its owner card, R3182000, `""`
    /// only where none holds it) begins resolving `hook` for `controller`, just before its effects, a
    /// fizzling one included; a continuation after a prompt has none. Nothing answers it (no number in R68's
    /// order, no hash moved). A seat that could not read the card where it stood never gets it; else it is
    /// named as itself (R97).
    HookResolving {
        source_id: String,
        def_id: String,
        controller: PlayerId,
        hook: HookKind,
        /// R2783000, R177: the seats that could not read the card where it stood as the hook began; never
        /// forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        hidden_from: Option<Vec<PlayerId>>,
    },
    /// R5865403: a Heroic option of `instance_id` begins resolving; a client cue.
    HeroicOption {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        option: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        mighty: Option<bool>,
    },
    /// R8389003: a named option of `instance_id`'s begins resolving (VG #190 Deal with the Devil's deal),
    /// `random` when a roll took it, not a choice; a client cue the board's banner names.
    OptionTaken {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        option: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        random: Option<bool>,
    },
    /// R5865402: an Unlucky outcome of `player`'s by `instance_id`, `count` so far; a client cue.
    Unlucky {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        count: i32,
    },
    /// R7781009: a crit roll of `player`'s card settled, a crit or a miss.
    CritRolled {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        crit: bool,
        /// R8850000: its chance to crit in `ROLL_EXPECTED_SCALE`ths, the game record's alone; absent when Crit X
        /// can't miss.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        odds: Option<i32>,
    },
    /// R8856000: a script's own roll of `outcomes` settled on `landed`; the game record's alone, never forwarded.
    OutcomeRolled {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        /// Which of the card's rolls, when it makes several.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        roll: Option<String>,
        landed: String,
        outcomes: Vec<ChanceOutcome>,
    },
    /// R5865990: a field pile stepped whole to another lane of its own row, or (R9663012) from its backrow to
    /// `to_lane` of its unit row, `row` the one it stands in now.
    UnitMoved {
        instance_id: String,
        player: PlayerId,
        row: Row,
        from_lane: i32,
        to_lane: i32,
    },
    /// Jlore Jlards (§19.3): `player` bought a copy from `pile`; public, as is where it goes.
    Bought {
        player: PlayerId,
        pile: String,
        instance_id: String,
        def_id: String,
        radiant: bool,
        /// What was paid: mana, or Prophet at a Prophet pile.
        price: i32,
    },
    /// §19.4: Valor gained, or lost below 0, and what is held now.
    ValorChanged {
        player: PlayerId,
        amount: i32,
        total: i32,
    },
    /// §19.4: Prophet gained, or spent below 0, and what is held now.
    ProphetChanged {
        player: PlayerId,
        amount: i32,
        total: i32,
    },
    /// §19.3: the Buys `player` now has.
    BuysChanged {
        player: PlayerId,
        buys: i32,
    },
    /// §19.4: `player`'s Valor reached a threshold for the first time, which owes them its reward.
    GloryReached {
        player: PlayerId,
        threshold: i32,
    },
    /// §19.3: nobody buys from `pile` through turn `through`.
    PileLocked {
        pile: String,
        through: i32,
    },
    /// §19.1: an empty library took the graveyard's `count` cards back, shuffled.
    LibraryRecycled {
        player: PlayerId,
        count: i32,
    },
    /// §19.1: the hand left as a turn ended went to the graveyard, undiscarded.
    HandCleared {
        player: PlayerId,
        instance_ids: Vec<String>,
    },
    /// R7769005 (VG #109 Super Evil GIGAcorp): `player` gained `amount` of a resource other than mana
    /// (`resource`), after any multiplier (R7769000). Public: each such count is.
    ResourceGained {
        player: PlayerId,
        resource: GainedResource,
        amount: i32,
    },
}

string_union! {
    /// R7769005: the resources other than mana a `resourceGained` names: Credits (R1840005), Jade (R961),
    /// a Resource card (R2250000), the night market's yuan (R1000) and the item shop's gold (R7769010).
    pub enum GainedResource {
        Credits = "credits",
        Jade = "jade",
        Resource = "resource",
        Yuan = "yuan",
        Gold = "gold",
    }
}

string_union! {
    /// R7769010: the money a `market` prompt's purse and prices are in: the night market's yuan (R1000) or
    /// the item shop's gold (VG #101).
    pub enum MarketMoney {
        Yuan = "yuan",
        Gold = "gold",
    }
}

/// `skip_serializing_if` for a number off the wire at 0 (D14: `damage.absorbed`).
fn is_zero(value: &i32) -> bool {
    *value == 0
}

/// `skip_serializing_if` for a depth off the wire at 0 (D14).
fn is_root_depth(value: &u32) -> bool {
    *value == 0
}

/// R8517000: what caused the event beside it in its action's list (`AppliedAction.causes`,
/// `PlayerView.causes`), never part of the event, so no event serializes differently and no hash moves.
///
/// - `sourceId`: the instance whose effect list, trigger, Death, aura or Activate pushed it; absent for a
///   step of the game (a turn's stage, the state check, combat, fatigue) and the action itself. R8519005: a
///   Destroy's `destroyed`, a forced attack's `attackDeclared` and a draw's fatigue name the card that did it.
/// - `parent`: the index, in the same list, of the earlier event it answers; absent for a direct result of
///   the action (a root).
/// - `depth`: the parent's depth plus one; 0 at a root.
///
/// Each field is off the wire at rest (D14), so a root's cause is `{}`. R8517001: a view withholds a source
/// its viewer may not read, and the parent with it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct EventCause {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub source_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub parent: Option<u32>,
    #[serde(default, skip_serializing_if = "is_root_depth")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u32>", optional))]
    pub depth: u32,
}

/// B3.4, R386: what one Degrade or Upgrade changed: a `cost` (`costMod`) step, `stats`, a `keyword` added or
/// removed, an `x` step of a numbered keyword or X (`key` names it), a declared `number`'s step (`key`: the
/// catalog `params` key) or `plague` counters placed (+) or removed (−), R1748002. `none`: R440's cue on an
/// unreadable card nothing could change, so events over a hidden pile count applications, never changes.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum TuningChange {
    Cost {
        delta: i32,
    },
    Stats {
        attack: i32,
        health: i32,
    },
    Keyword {
        keyword: Keyword,
        added: bool,
        /// R1160 (Meditative #84, ME-TUNEMULT): the other keywords one multiplied application moved; never
        /// `Some(empty)`, so shipped games hash as before (D14).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        also: Option<Vec<Keyword>>,
    },
    X {
        key: String,
        delta: i32,
    },
    Number {
        key: String,
        delta: i32,
    },
    Plague {
        delta: i32,
    },
    None,
}

string_union! {
    /// `GameEvent["type"]`, in `GAME_EVENT_TYPES` order.
    pub enum GameEventType {
        CardPlayed = "cardPlayed",
        CardResolved = "cardResolved",
        Summoned = "summoned",
        Damage = "damage",
        HealthLost = "healthLost",
        Healed = "healed",
        DivineShieldLost = "divineShieldLost",
        Destroyed = "destroyed",
        EnteredGraveyard = "enteredGraveyard",
        Exiled = "exiled",
        Bounced = "bounced",
        Burned = "burned",
        Fatigue = "fatigue",
        LibraryOverflow = "libraryOverflow",
        Discarded = "discarded",
        Drawn = "drawn",
        AddedToHand = "addedToHand",
        ShuffledIn = "shuffledIn",
        Buffed = "buffed",
        KeywordGranted = "keywordGranted",
        CounterChanged = "counterChanged",
        CostChanged = "costChanged",
        ModifierChanged = "modifierChanged",
        RadiantSet = "radiantSet",
        Transformed = "transformed",
        Fused = "fused",
        PositionSwitched = "positionSwitched",
        ControlChanged = "controlChanged",
        Rotated = "rotated",
        Swapped = "swapped",
        Locked = "locked",
        TrapFired = "trapFired",
        AttackDeclared = "attackDeclared",
        AttackCancelled = "attackCancelled",
        ManaChanged = "manaChanged",
        TurnStarted = "turnStarted",
        TurnEnded = "turnEnded",
        TurnAutoEnded = "turnAutoEnded",
        PromptOpened = "promptOpened",
        PromptAnswered = "promptAnswered",
        DrawOffered = "drawOffered",
        DrawAnswered = "drawAnswered",
        Emoted = "emoted",
        GameOver = "gameOver",
        CardAnnounced = "cardAnnounced",
        Countered = "countered",
        Stolen = "stolen",
        Unlocked = "unlocked",
        Activated = "activated",
        Animated = "animated",
        Deanimated = "deanimated",
        Crumbled = "crumbled",
        Degraded = "degraded",
        Upgraded = "upgraded",
        NumberChanged = "numberChanged",
        Redirected = "redirected",
        HealthSet = "healthSet",
        QuestProgressed = "questProgressed",
        QuestCompleted = "questCompleted",
        RolledBack = "rolledBack",
        ChaosRolled = "chaosRolled",
        Flickered = "flickered",
        DrawLimited = "drawLimited",
        TurnCutShort = "turnCutShort",
        Marked = "marked",
        Glitched = "glitched",
        FengShui = "fengShui",
        Translated = "translated",
        DiscardPrevented = "discardPrevented",
        Deradianted = "deradianted",
        ManaSpent = "manaSpent",
        DamageAbsorbed = "damageAbsorbed",
        DamageNullified = "damageNullified",
        ArmorGained = "armorGained",
        ArmorWorn = "armorWorn",
        LoopCapped = "loopCapped",
        JadeChanged = "jadeChanged",
        SecretChosen = "secretChosen",
        SecretRevealed = "secretRevealed",
        Predicted = "predicted",
        CurveDrawn = "curveDrawn",
        LineDrawn = "lineDrawn",
        AutopilotEngaged = "autopilotEngaged",
        Awakened = "awakened",
        Evolved = "evolved",
        Traded = "traded",
        Disenchanted = "disenchanted",
        MarketCreditsChanged = "marketCreditsChanged",
        MarketBought = "marketBought",
        MarketSold = "marketSold",
        StarshipFused = "starshipFused",
        StarshipLaunched = "starshipLaunched",
        VoteCast = "voteCast",
        VotedOut = "votedOut",
        Fled = "fled",
        StarscapeTravelled = "starscapeTravelled",
        Held = "held",
        BoardReplaced = "boardReplaced",
        Rolled = "rolled",
        HeroicOption = "heroicOption",
        OptionTaken = "optionTaken",
        Unlucky = "unlucky",
        CritRolled = "critRolled",
        OutcomeRolled = "outcomeRolled",
        UnitMoved = "unitMoved",
        HookResolving = "hookResolving",
        Bought = "bought",
        ValorChanged = "valorChanged",
        ProphetChanged = "prophetChanged",
        BuysChanged = "buysChanged",
        GloryReached = "gloryReached",
        PileLocked = "pileLocked",
        LibraryRecycled = "libraryRecycled",
        HandCleared = "handCleared",
        ResourceGained = "resourceGained",
    }
}

/// Every type in the union, for the animation-table test (BUILD M5-T4), kept in step by `event_type`'s match.
pub const GAME_EVENT_TYPES: &[GameEventType] = GameEventType::ALL;

impl GameEvent {
    /// The event as the rules read it, as the trigger loop holds it in `state.dispatch`: without the client's
    /// report fields (§10.10, §10.11) and the game record's (§9.11), that is `damage.absorbed` (R1360),
    /// `controlChanged.how` (R1366), `summoned.sourceId` (R1088), `creator` (R2089000), `cardPlayed.modes`
    /// (R4672000), `cardPlayed.runs` (R7600000), `chaosRolled`'s `indices` and `tableSize` (R4707000), `via` (R2783001; `hookResolving`
    /// never reaches the loop, R2783000), `damage.crit` (R5865000), `destroyed.animated` (R4395001) and `burned.radiant` (R5355000),
    /// but with `destroyed.diedAs` (R4423000), `destroyed.tokenFace` (R8817000) and `destroyed.killerController`
    /// (R8974001). A `damageAbsorbed` is a hit of 0 to the rules (R1361, R63),
    /// which nothing answers (R240's absorbed fatigue draw, R1362, alone reaches the loop). So every state
    /// hashes as before (D14) and a recorded replay keeps its final hash (R768).
    pub fn as_rules_read(&self) -> GameEvent {
        match self {
            GameEvent::Damage {
                source_id,
                target_id,
                amount,
                combat,
                absorbed: _,
                via: _,
                crit: _,
            } => GameEvent::Damage {
                source_id: source_id.clone(),
                target_id: target_id.clone(),
                amount: *amount,
                combat: *combat,
                absorbed: 0,
                via: None,
                crit: None,
            },
            GameEvent::DamageAbsorbed {
                source_id,
                target_id,
                combat,
                absorbed: _,
                via: _,
            } => GameEvent::Damage {
                source_id: source_id.clone(),
                target_id: target_id.clone(),
                amount: 0,
                combat: *combat,
                absorbed: 0,
                via: None,
                crit: None,
            },
            // R2783001: `via` is the client's; the rules drop it.
            GameEvent::Healed {
                target_id,
                amount,
                via: _,
            } => GameEvent::Healed {
                target_id: target_id.clone(),
                amount: *amount,
                via: None,
            },
            GameEvent::Destroyed {
                instance_id,
                def_id,
                owner,
                controller,
                attack,
                max_health,
                killer_id,
                radiant,
                animated: _,
                died_as,
                token_face,
                killer_controller,
                fell,
                via: _,
            } => GameEvent::Destroyed {
                instance_id: instance_id.clone(),
                def_id: def_id.clone(),
                owner: *owner,
                controller: *controller,
                attack: *attack,
                max_health: *max_health,
                killer_id: killer_id.clone(),
                radiant: *radiant,
                animated: None,
                died_as: *died_as,
                token_face: *token_face,
                killer_controller: *killer_controller,
                fell: *fell,
                via: None,
            },
            GameEvent::ControlChanged {
                instance_id,
                controller,
                row,
                lane,
                former_id,
                how: _,
            } => GameEvent::ControlChanged {
                instance_id: instance_id.clone(),
                controller: *controller,
                row: *row,
                lane: *lane,
                former_id: former_id.clone(),
                how: None,
            },
            // R2089000: `creator` is the game record's; dropped too.
            GameEvent::AddedToHand {
                player,
                instance_id,
                def_id,
                creator: _,
            } => GameEvent::AddedToHand {
                player: *player,
                instance_id: instance_id.clone(),
                def_id: def_id.clone(),
                creator: None,
            },
            GameEvent::ShuffledIn {
                player,
                instance_id,
                def_id,
                position,
                creator: _,
            } => GameEvent::ShuffledIn {
                player: *player,
                instance_id: instance_id.clone(),
                def_id: def_id.clone(),
                position: *position,
                creator: None,
            },
            GameEvent::Transformed {
                instance_id,
                from_def_id,
                to_def_id,
                new_instance_id,
                hidden_from,
                creator: _,
            } => GameEvent::Transformed {
                instance_id: instance_id.clone(),
                from_def_id: from_def_id.clone(),
                to_def_id: to_def_id.clone(),
                new_instance_id: new_instance_id.clone(),
                hidden_from: hidden_from.clone(),
                creator: None,
            },
            // R1088: `sourceId` is the client's; it goes with R2089000's `creator` and R2783001's `via`.
            GameEvent::Summoned {
                player,
                instance_id,
                def_id,
                row,
                lane,
                former_id,
                source_id: _,
                arrived_during,
                exits_from,
                creator: _,
                via: _,
            } => GameEvent::Summoned {
                player: *player,
                instance_id: instance_id.clone(),
                def_id: def_id.clone(),
                row: *row,
                lane: *lane,
                former_id: former_id.clone(),
                source_id: None,
                arrived_during: arrived_during.clone(),
                exits_from: *exits_from,
                creator: None,
                via: None,
            },
            // R4672000: `modes` is the game record's, as `creator` is.
            GameEvent::CardPlayed {
                player,
                instance_id,
                def_id,
                cost_paid,
                x,
                embiggened,
                modes: _,
                former_id,
                from,
                arrived_during,
                exits_from,
                on_draw,
                from_hand,
                runs: _,
            } => GameEvent::CardPlayed {
                player: *player,
                instance_id: instance_id.clone(),
                def_id: def_id.clone(),
                cost_paid: *cost_paid,
                x: *x,
                embiggened: *embiggened,
                modes: None,
                former_id: former_id.clone(),
                from: *from,
                arrived_during: arrived_during.clone(),
                exits_from: *exits_from,
                on_draw: *on_draw,
                // R5237005: kept, as the rules read it (`query::played_leftmost`).
                from_hand: *from_hand,
                // R7600000: the client's, as `modes` is the record's.
                runs: None,
            },
            GameEvent::CritRolled {
                player,
                instance_id,
                def_id,
                crit,
                odds: _,
            } => GameEvent::CritRolled {
                player: *player,
                instance_id: instance_id.clone(),
                def_id: def_id.clone(),
                crit: *crit,
                odds: None,
            },
            // R4707000: the table places are the game record's, as `modes` is.
            GameEvent::ChaosRolled {
                player,
                instance_id,
                def_id,
                effects,
                indices: _,
                table_size: _,
            } => GameEvent::ChaosRolled {
                player: *player,
                instance_id: instance_id.clone(),
                def_id: def_id.clone(),
                effects: effects.clone(),
                indices: None,
                table_size: None,
            },
            // R5355000: `radiant` is the "Hand full" notice's; no rule reads it.
            GameEvent::Burned {
                instance_id,
                def_id,
                owner,
                radiant: _,
            } => GameEvent::Burned {
                instance_id: instance_id.clone(),
                def_id: def_id.clone(),
                owner: *owner,
                radiant: None,
            },
            other => other.clone(),
        }
    }

    /// `event.type`.
    pub fn event_type(&self) -> GameEventType {
        match self {
            GameEvent::CardPlayed { .. } => GameEventType::CardPlayed,
            GameEvent::CardResolved { .. } => GameEventType::CardResolved,
            GameEvent::Summoned { .. } => GameEventType::Summoned,
            GameEvent::Damage { .. } => GameEventType::Damage,
            GameEvent::HealthLost { .. } => GameEventType::HealthLost,
            GameEvent::Healed { .. } => GameEventType::Healed,
            GameEvent::DivineShieldLost { .. } => GameEventType::DivineShieldLost,
            GameEvent::Destroyed { .. } => GameEventType::Destroyed,
            GameEvent::EnteredGraveyard { .. } => GameEventType::EnteredGraveyard,
            GameEvent::Exiled { .. } => GameEventType::Exiled,
            GameEvent::Bounced { .. } => GameEventType::Bounced,
            GameEvent::Burned { .. } => GameEventType::Burned,
            GameEvent::Fatigue { .. } => GameEventType::Fatigue,
            GameEvent::LibraryOverflow { .. } => GameEventType::LibraryOverflow,
            GameEvent::Discarded { .. } => GameEventType::Discarded,
            GameEvent::Drawn { .. } => GameEventType::Drawn,
            GameEvent::AddedToHand { .. } => GameEventType::AddedToHand,
            GameEvent::ShuffledIn { .. } => GameEventType::ShuffledIn,
            GameEvent::Buffed { .. } => GameEventType::Buffed,
            GameEvent::KeywordGranted { .. } => GameEventType::KeywordGranted,
            GameEvent::CounterChanged { .. } => GameEventType::CounterChanged,
            GameEvent::CostChanged { .. } => GameEventType::CostChanged,
            GameEvent::ModifierChanged { .. } => GameEventType::ModifierChanged,
            GameEvent::RadiantSet { .. } => GameEventType::RadiantSet,
            GameEvent::Transformed { .. } => GameEventType::Transformed,
            GameEvent::Fused { .. } => GameEventType::Fused,
            GameEvent::PositionSwitched { .. } => GameEventType::PositionSwitched,
            GameEvent::ControlChanged { .. } => GameEventType::ControlChanged,
            GameEvent::Rotated { .. } => GameEventType::Rotated,
            GameEvent::Swapped { .. } => GameEventType::Swapped,
            GameEvent::Locked { .. } => GameEventType::Locked,
            GameEvent::TrapFired { .. } => GameEventType::TrapFired,
            GameEvent::AttackDeclared { .. } => GameEventType::AttackDeclared,
            GameEvent::AttackCancelled { .. } => GameEventType::AttackCancelled,
            GameEvent::ManaChanged { .. } => GameEventType::ManaChanged,
            GameEvent::TurnStarted { .. } => GameEventType::TurnStarted,
            GameEvent::TurnEnded { .. } => GameEventType::TurnEnded,
            GameEvent::TurnAutoEnded { .. } => GameEventType::TurnAutoEnded,
            GameEvent::PromptOpened { .. } => GameEventType::PromptOpened,
            GameEvent::PromptAnswered { .. } => GameEventType::PromptAnswered,
            GameEvent::DrawOffered { .. } => GameEventType::DrawOffered,
            GameEvent::DrawAnswered { .. } => GameEventType::DrawAnswered,
            GameEvent::Emoted { .. } => GameEventType::Emoted,
            GameEvent::GameOver { .. } => GameEventType::GameOver,
            GameEvent::CardAnnounced { .. } => GameEventType::CardAnnounced,
            GameEvent::Countered { .. } => GameEventType::Countered,
            GameEvent::Stolen { .. } => GameEventType::Stolen,
            GameEvent::Unlocked { .. } => GameEventType::Unlocked,
            GameEvent::Activated { .. } => GameEventType::Activated,
            GameEvent::Animated { .. } => GameEventType::Animated,
            GameEvent::Deanimated { .. } => GameEventType::Deanimated,
            GameEvent::Crumbled { .. } => GameEventType::Crumbled,
            GameEvent::Degraded { .. } => GameEventType::Degraded,
            GameEvent::Upgraded { .. } => GameEventType::Upgraded,
            GameEvent::NumberChanged { .. } => GameEventType::NumberChanged,
            GameEvent::Redirected { .. } => GameEventType::Redirected,
            GameEvent::HealthSet { .. } => GameEventType::HealthSet,
            GameEvent::QuestProgressed { .. } => GameEventType::QuestProgressed,
            GameEvent::QuestCompleted { .. } => GameEventType::QuestCompleted,
            GameEvent::RolledBack { .. } => GameEventType::RolledBack,
            GameEvent::ChaosRolled { .. } => GameEventType::ChaosRolled,
            GameEvent::Flickered { .. } => GameEventType::Flickered,
            GameEvent::DrawLimited { .. } => GameEventType::DrawLimited,
            GameEvent::TurnCutShort { .. } => GameEventType::TurnCutShort,
            GameEvent::Glitched { .. } => GameEventType::Glitched,
            GameEvent::FengShui { .. } => GameEventType::FengShui,
            GameEvent::Marked { .. } => GameEventType::Marked,
            GameEvent::Translated { .. } => GameEventType::Translated,
            GameEvent::DiscardPrevented { .. } => GameEventType::DiscardPrevented,
            GameEvent::Deradianted { .. } => GameEventType::Deradianted,
            GameEvent::ManaSpent { .. } => GameEventType::ManaSpent,
            GameEvent::DamageAbsorbed { .. } => GameEventType::DamageAbsorbed,
            GameEvent::DamageNullified { .. } => GameEventType::DamageNullified,
            GameEvent::ArmorGained { .. } => GameEventType::ArmorGained,
            GameEvent::ArmorWorn { .. } => GameEventType::ArmorWorn,
            GameEvent::LoopCapped { .. } => GameEventType::LoopCapped,
            GameEvent::JadeChanged { .. } => GameEventType::JadeChanged,
            GameEvent::SecretChosen { .. } => GameEventType::SecretChosen,
            GameEvent::SecretRevealed { .. } => GameEventType::SecretRevealed,
            GameEvent::Predicted { .. } => GameEventType::Predicted,
            GameEvent::CurveDrawn { .. } => GameEventType::CurveDrawn,
            GameEvent::LineDrawn { .. } => GameEventType::LineDrawn,
            GameEvent::AutopilotEngaged { .. } => GameEventType::AutopilotEngaged,
            GameEvent::Awakened { .. } => GameEventType::Awakened,
            GameEvent::Evolved { .. } => GameEventType::Evolved,
            GameEvent::Traded { .. } => GameEventType::Traded,
            GameEvent::Disenchanted { .. } => GameEventType::Disenchanted,
            GameEvent::MarketCreditsChanged { .. } => GameEventType::MarketCreditsChanged,
            GameEvent::MarketBought { .. } => GameEventType::MarketBought,
            GameEvent::MarketSold { .. } => GameEventType::MarketSold,
            GameEvent::StarshipFused { .. } => GameEventType::StarshipFused,
            GameEvent::StarshipLaunched { .. } => GameEventType::StarshipLaunched,
            GameEvent::VoteCast { .. } => GameEventType::VoteCast,
            GameEvent::VotedOut { .. } => GameEventType::VotedOut,
            GameEvent::Fled { .. } => GameEventType::Fled,
            GameEvent::StarscapeTravelled { .. } => GameEventType::StarscapeTravelled,
            GameEvent::Held { .. } => GameEventType::Held,
            GameEvent::BoardReplaced { .. } => GameEventType::BoardReplaced,
            GameEvent::Rolled { .. } => GameEventType::Rolled,
            GameEvent::HookResolving { .. } => GameEventType::HookResolving,
            GameEvent::HeroicOption { .. } => GameEventType::HeroicOption,
            GameEvent::OptionTaken { .. } => GameEventType::OptionTaken,
            GameEvent::Unlucky { .. } => GameEventType::Unlucky,
            GameEvent::CritRolled { .. } => GameEventType::CritRolled,
            GameEvent::OutcomeRolled { .. } => GameEventType::OutcomeRolled,
            GameEvent::UnitMoved { .. } => GameEventType::UnitMoved,
            GameEvent::Bought { .. } => GameEventType::Bought,
            GameEvent::ValorChanged { .. } => GameEventType::ValorChanged,
            GameEvent::ProphetChanged { .. } => GameEventType::ProphetChanged,
            GameEvent::BuysChanged { .. } => GameEventType::BuysChanged,
            GameEvent::GloryReached { .. } => GameEventType::GloryReached,
            GameEvent::PileLocked { .. } => GameEventType::PileLocked,
            GameEvent::LibraryRecycled { .. } => GameEventType::LibraryRecycled,
            GameEvent::HandCleared { .. } => GameEventType::HandCleared,
            GameEvent::ResourceGained { .. } => GameEventType::ResourceGained,
        }
    }
}

string_union! {
    /// MD-D26: what the spent mana paid: a play's or an activation's price.
    pub enum ManaSpentFor {
        Play = "play",
        Activate = "activate",
    }
}

string_union! {
    /// R316: what became of a card R80's full library refused.
    pub enum LibraryOverflowOutcome {
        NotCreated = "notCreated",
        Graveyard = "graveyard",
        Ceased = "ceased",
    }
}

string_union! {
    /// How a game ended (`gameOver.reason`).
    pub enum GameOverReason {
        HeroDeath = "hero-death",
        BothHeroesDead = "both-heroes-dead",
        Concede = "concede",
        DrawAccepted = "draw-accepted",
        TurnCap = "turn-cap",
        Disconnect = "disconnect",
        MatchCeiling = "match-ceiling",
        /// R679: a Glitch voided the match: no winner, result or record (§2.5).
        Voided = "voided",
        /// R850 (Meditative #8, #20): a player holding an alternative win won.
        AltWin = "alt-win",
        /// R850 (Meditative #8): an effect won the game for a player outright.
        WonByEffect = "won-by-effect",
        /// R1843000 (Stinkyscape #18): a player's vote tally filled, removing them: their loss, the other's
        /// win.
        VotedOut = "voted-out",
        /// R1843001: both players' tallies filled at the same check, a draw.
        BothVotedOut = "both-voted-out",
        /// R1843002 (Stinkyscape #148.1): a player fled, their win and the other's draw (R1843004); two
        /// fleers draw.
        Fled = "fled",
        /// R1843002: a player fled choosing the other's loss (the card's Radiant face).
        FledDecisive = "fled-decisive",
        /// R8352001: a puzzle game reached its stop (§17): no winner; the puzzle's goal is read on the state.
        PuzzleSubmitted = "puzzle-submitted",
        /// §19.5 (Jlore Jlards): a player reached the Valor that wins, or held more of it at the turn cap.
        Valor = "valor",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_serialize_as_ts_writes_them() {
        let event = GameEvent::Damage {
            source_id: None,
            target_id: "hero-p2".into(),
            amount: 3,
            combat: false,
            absorbed: 0,
            via: None,
            crit: None,
        };
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(
            json,
            r#"{"type":"damage","sourceId":null,"targetId":"hero-p2","amount":3,"combat":false}"#
        );
        assert_eq!(serde_json::from_str::<GameEvent>(&json).unwrap(), event);
        let over = GameEvent::GameOver {
            winner: Winner::Draw,
            reason: GameOverReason::TurnCap,
            won_by: None,
        };
        assert_eq!(
            serde_json::to_string(&over).unwrap(),
            r#"{"type":"gameOver","winner":"draw","reason":"turn-cap"}"#
        );
        assert_eq!(over.event_type().as_str(), "gameOver");
        // Added since the 66: R1301, R800, R1127, R983, R961, R860, R864, R1102, R1109, R831003, R1183002,
        // R1839002, R1838001, R1840005, R1852000, R1852003, R1843000, R1843002, R1847001, R1850003, R1853003,
        // R1855000, R2652001, R2783000, R3536005, R3554005, R3857000, R3925000, R5045000, R5183000, R5865402,
        // R5865403, R5865990, R7760020, R7769005, R7781009, R8389003 and R8856000's events; the Resource tray's three went
        // (R2250000). Jlore Jlards' eight (§19).
        assert_eq!(GAME_EVENT_TYPES.len(), 115);
    }

    #[test]
    fn r7053001_won_by_rides_game_over_only_when_a_card_won() {
        let won = GameEvent::GameOver {
            winner: Winner::P1,
            reason: GameOverReason::WonByEffect,
            won_by: Some("meditative-008".into()),
        };
        let json = serde_json::to_string(&won).unwrap();
        assert_eq!(
            json,
            r#"{"type":"gameOver","winner":"p1","reason":"won-by-effect","wonBy":"meditative-008"}"#
        );
        assert_eq!(serde_json::from_str::<GameEvent>(&json).unwrap(), won);
        let plain: GameEvent =
            serde_json::from_str(r#"{"type":"gameOver","winner":"p2","reason":"hero-death"}"#).unwrap();
        assert_eq!(
            plain,
            GameEvent::GameOver {
                winner: Winner::P2,
                reason: GameOverReason::HeroDeath,
                won_by: None,
            }
        );
    }

    /// R1360, D14: `absorbed` is on the wire only when Armor took part of the hit, so an Armor-free hit reads
    /// as before and a line without it reads 0.
    #[test]
    fn r1360_absorbed_rides_the_damage_event_only_when_armor_took_part() {
        let event = GameEvent::Damage {
            source_id: Some("c4".into()),
            target_id: "c9".into(),
            amount: 1,
            combat: true,
            absorbed: 2,
            via: None,
            crit: None,
        };
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(
            json,
            r#"{"type":"damage","sourceId":"c4","targetId":"c9","amount":1,"combat":true,"absorbed":2}"#
        );
        assert_eq!(serde_json::from_str::<GameEvent>(&json).unwrap(), event);
        let old = r#"{"type":"damage","sourceId":null,"targetId":"hero-p1","amount":4,"combat":false}"#;
        assert!(matches!(
            serde_json::from_str::<GameEvent>(old).unwrap(),
            GameEvent::Damage { absorbed: 0, .. }
        ));
    }

    /// R1361: the report of a hit Armor took whole has `damage`'s fields, `absorbed` for `amount`.
    #[test]
    fn r1361_damage_absorbed_serializes_with_damages_fields() {
        let event = GameEvent::DamageAbsorbed {
            source_id: None,
            target_id: "hero-p2".into(),
            absorbed: 3,
            combat: false,
            via: None,
        };
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(
            json,
            r#"{"type":"damageAbsorbed","sourceId":null,"targetId":"hero-p2","absorbed":3,"combat":false}"#
        );
        assert_eq!(serde_json::from_str::<GameEvent>(&json).unwrap(), event);
        assert_eq!(event.event_type().as_str(), "damageAbsorbed");
        // Appended (later: R961's `jadeChanged`, R860–R865's secret events).
        assert!(GAME_EVENT_TYPES.contains(&GameEventType::DamageAbsorbed));
    }

    /// R5045000: a pool's soak names the pool card, the hit's source and target, the amount and whether
    /// combat's; the rules read it as is.
    #[test]
    fn r5045000_damage_nullified_serializes_with_its_pool_card_and_damages_fields() {
        let event = GameEvent::DamageNullified {
            instance_id: "c132".into(),
            source_id: Some("c136".into()),
            target_id: "c26".into(),
            amount: 4,
            combat: false,
        };
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(
            json,
            r#"{"type":"damageNullified","instanceId":"c132","sourceId":"c136","targetId":"c26","amount":4,"combat":false}"#
        );
        assert_eq!(serde_json::from_str::<GameEvent>(&json).unwrap(), event);
        assert_eq!(event.event_type().as_str(), "damageNullified");
        assert_eq!(event.as_rules_read(), event);
        assert!(GAME_EVENT_TYPES.contains(&GameEventType::DamageNullified));
    }

    /// R3857000: a kept Armor gain names its player, amount and the hero's Armor after; rules read it as is.
    #[test]
    fn r3857000_armor_gained_serializes_as_a_player_and_two_numbers() {
        let event = GameEvent::ArmorGained {
            player: PlayerId::P2,
            amount: 2,
            armor: 5,
        };
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(
            json,
            r#"{"type":"armorGained","player":"p2","amount":2,"armor":5}"#
        );
        assert_eq!(serde_json::from_str::<GameEvent>(&json).unwrap(), event);
        assert_eq!(event.event_type().as_str(), "armorGained");
        assert_eq!(event.as_rules_read(), event);
        assert!(GAME_EVENT_TYPES.contains(&GameEventType::ArmorGained));
    }

    /// R5183000: a wear of a hero's Armor names its player and the Armor after; the rules read it as is.
    #[test]
    fn r5183000_armor_worn_serializes_as_a_player_and_a_number() {
        let event = GameEvent::ArmorWorn {
            player: PlayerId::P1,
            armor: 3,
        };
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(json, r#"{"type":"armorWorn","player":"p1","armor":3}"#);
        assert_eq!(serde_json::from_str::<GameEvent>(&json).unwrap(), event);
        assert_eq!(event.event_type().as_str(), "armorWorn");
        assert_eq!(event.as_rules_read(), event);
        assert!(GAME_EVENT_TYPES.contains(&GameEventType::ArmorWorn));
    }

    /// R3925000: the loop cap's report names the seat whose interaction it stopped; the rules read it as is.
    #[test]
    fn r3925000_loop_capped_serializes_as_its_player() {
        let event = GameEvent::LoopCapped { player: PlayerId::P1 };
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(json, r#"{"type":"loopCapped","player":"p1"}"#);
        assert_eq!(serde_json::from_str::<GameEvent>(&json).unwrap(), event);
        assert_eq!(event.event_type().as_str(), "loopCapped");
        assert_eq!(event.as_rules_read(), event);
        assert!(GAME_EVENT_TYPES.contains(&GameEventType::LoopCapped));
    }

    /// R2783000: the marker names its card, definition, hook runner and hook, and the seats it is hidden from
    /// when there are any.
    #[test]
    fn r2783000_hook_resolving_serializes_without_its_bookkeeping() {
        let event = GameEvent::HookResolving {
            source_id: "c1".into(),
            def_id: "core-001".into(),
            controller: PlayerId::P1,
            hook: HookKind::StartOfTurn,
            hidden_from: None,
        };
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(
            json,
            r#"{"type":"hookResolving","sourceId":"c1","defId":"core-001","controller":"p1","hook":"startOfTurn"}"#
        );
        assert_eq!(serde_json::from_str::<GameEvent>(&json).unwrap(), event);
        assert_eq!(event.event_type().as_str(), "hookResolving");
        assert!(GAME_EVENT_TYPES.contains(&GameEventType::HookResolving));
        let hidden = GameEvent::HookResolving {
            source_id: "c1".into(),
            def_id: "core-001".into(),
            controller: PlayerId::P1,
            hook: HookKind::StartOfTurn,
            hidden_from: Some(vec![PlayerId::P2]),
        };
        assert!(
            serde_json::to_string(&hidden)
                .unwrap()
                .ends_with(r#""hook":"startOfTurn","hiddenFrom":["p2"]}"#)
        );
        let names: Vec<&str> = HookKind::ALL.iter().map(|kind| kind.as_str()).collect();
        assert_eq!(
            names[..6],
            ["cry", "death", "startOfTurn", "endOfTurn", "whenever", "activate"]
        );
    }

    /// R5189000: each new hook is named as its `Script` hook, after R2783000's six, so the client keys its
    /// sounds on the hook's own name.
    #[test]
    fn r5189000_hook_kind_names_each_new_hook_as_its_script_hook() {
        let names: Vec<&str> = HookKind::ALL.iter().map(|kind| kind.as_str()).collect();
        assert_eq!(
            names[6..],
            [
                "onPlayHook",
                "whenAttacks",
                "afterAttack",
                "afterAttacked",
                "allyAttacked",
                "allyAttack",
                "startOfGame",
                "entersHand",
                "delayed",
            ]
        );
        for kind in &HookKind::ALL[6..] {
            let json = serde_json::to_string(kind).unwrap();
            assert_eq!(json, format!("\"{}\"", kind.as_str()));
            assert_eq!(serde_json::from_str::<HookKind>(&json).unwrap(), *kind);
        }
    }

    /// R2783001: `via` is on the wire only when set, and the rules hold every event carrying one without it.
    #[test]
    fn r2783001_via_rides_the_wire_only_when_set_and_the_rules_never_read_it() {
        let hit = |via: Option<KeywordKind>| GameEvent::Damage {
            source_id: Some("c4".into()),
            target_id: "c9".into(),
            amount: 3,
            combat: true,
            absorbed: 0,
            via,
            crit: None,
        };
        assert_eq!(
            serde_json::to_string(&hit(Some(KeywordKind::FirstStrike))).unwrap(),
            r#"{"type":"damage","sourceId":"c4","targetId":"c9","amount":3,"combat":true,"via":"First Strike"}"#
        );
        assert!(!serde_json::to_string(&hit(None)).unwrap().contains("via"));
        assert_eq!(hit(Some(KeywordKind::Cleave)).as_rules_read(), hit(None));

        let routed = [
            GameEvent::DamageAbsorbed {
                source_id: None,
                target_id: "c9".into(),
                absorbed: 2,
                combat: true,
                via: Some(KeywordKind::Trample),
            },
            GameEvent::Healed {
                target_id: "hero-p1".into(),
                amount: 2,
                via: Some(KeywordKind::Lifesteal),
            },
            GameEvent::Destroyed {
                instance_id: "c9".into(),
                def_id: "core-001".into(),
                owner: PlayerId::P2,
                controller: PlayerId::P2,
                attack: 1,
                max_health: 1,
                killer_id: Some("c4".into()),
                radiant: None,
                animated: None,
                died_as: None,
                token_face: None,
                killer_controller: None,
                fell: None,
                via: Some(KeywordKind::Poisonous),
            },
            GameEvent::Summoned {
                player: PlayerId::P1,
                instance_id: "c4".into(),
                def_id: "core-001".into(),
                row: Row::Units,
                lane: 1,
                former_id: None,
                source_id: None,
                arrived_during: None,
                exits_from: None,
                creator: None,
                via: Some(KeywordKind::Reborn),
            },
        ];
        for event in routed {
            let read = serde_json::to_value(event.as_rules_read()).unwrap();
            assert!(read.get("via").is_none(), "{read}");
            assert!(serde_json::to_value(&event).unwrap().get("via").is_some());
        }
    }

    /// R4423000: a `destroyed` names what its card died as only when not the printed type, so an ordinary
    /// death's JSON is unchanged; the rules keep it.
    #[test]
    fn r4423000_died_as_rides_the_wire_only_when_set_and_the_rules_read_it() {
        let died = |died_as: Option<CardType>| GameEvent::Destroyed {
            instance_id: "c9".into(),
            def_id: "core-001".into(),
            owner: PlayerId::P2,
            controller: PlayerId::P2,
            attack: 1,
            max_health: 1,
            killer_id: None,
            radiant: None,
            animated: None,
            died_as,
            token_face: None,
            killer_controller: None,
            fell: None,
            via: None,
        };
        let plain = serde_json::to_value(died(None)).unwrap();
        assert!(plain.get("diedAs").is_none(), "{plain}");

        let set = died(Some(CardType::FieldTrap));
        let json = serde_json::to_string(&set).unwrap();
        assert!(json.contains(r#""diedAs":"Field Trap""#), "{json}");
        assert_eq!(serde_json::from_str::<GameEvent>(&json).unwrap(), set);
        assert_eq!(set.as_rules_read(), set);
    }

    #[test]
    fn r8974001_killer_controller_rides_only_when_set_and_the_rules_keep_it() {
        let stored = r#"{"type":"destroyed","instanceId":"c9","defId":"core-001","owner":"p2","controller":"p2","attack":1,"maxHealth":1,"killerId":"c4"}"#;
        let plain: GameEvent = serde_json::from_str(stored).unwrap();
        assert_eq!(serde_json::to_string(&plain).unwrap(), stored);

        let mut set = plain.clone();
        if let GameEvent::Destroyed {
            killer_controller, ..
        } = &mut set
        {
            *killer_controller = Some(PlayerId::P1);
        }
        assert_ne!(set, plain);
        let json = serde_json::to_string(&set).unwrap();
        assert!(json.contains(r#""killerController":"p1""#), "{json}");
        assert_eq!(serde_json::from_str::<GameEvent>(&json).unwrap(), set);
        assert_eq!(set.as_rules_read(), set);
    }

    /// R4707000: a `chaosRolled` carries its table places and size for the game record, on the wire only when
    /// set; the rules hold it without them, so no state hash moves. A `rolled` likewise carries its checked
    /// faces.
    #[test]
    fn r4707000_a_chaos_roll_s_places_are_the_record_s_and_the_rules_drop_them() {
        let rolled = |indices: Option<Vec<i32>>, table_size: Option<i32>| GameEvent::ChaosRolled {
            player: PlayerId::P1,
            instance_id: "c4".into(),
            def_id: "core-095".into(),
            effects: vec!["Heal your hero 30".into()],
            indices,
            table_size,
        };
        let plain = rolled(None, None);
        assert_eq!(
            serde_json::to_string(&plain).unwrap(),
            r#"{"type":"chaosRolled","player":"p1","instanceId":"c4","defId":"core-095","effects":["Heal your hero 30"]}"#
        );
        let placed = rolled(Some(vec![1]), Some(10));
        let json = serde_json::to_string(&placed).unwrap();
        assert!(json.ends_with(r#""indices":[1],"tableSize":10}"#), "{json}");
        assert_eq!(serde_json::from_str::<GameEvent>(&json).unwrap(), placed);
        assert_eq!(placed.as_rules_read(), plain);

        let die = |hit: Option<RollHit>| GameEvent::Rolled {
            player: PlayerId::P1,
            instance_id: "c4".into(),
            def_id: "stinkyscape-154".into(),
            kind: RollKind::Die,
            sides: 100,
            rolls: vec![RollResult {
                faces: vec![67],
                kept: 0,
            }],
            face_down: None,
            hit,
            worst_kept: None,
        };
        assert!(!serde_json::to_string(&die(None)).unwrap().contains("hit"));
        let checked = die(Some(RollHit { from: 67, to: 67 }));
        let json = serde_json::to_string(&checked).unwrap();
        assert!(json.ends_with(r#""hit":{"from":67,"to":67}}"#), "{json}");
        assert_eq!(serde_json::from_str::<GameEvent>(&json).unwrap(), checked);
        assert!(RollHit { from: 1, to: 50 }.holds(50));
        assert!(!RollHit { from: 1, to: 50 }.holds(51));
    }

    /// R7600000: `runs` reaches the wire, not the rules' read, so not `state.dispatch`'s hash.
    #[test]
    fn r7600000_the_rules_read_drops_runs() {
        let play = GameEvent::CardPlayed {
            player: PlayerId::P1,
            instance_id: "c1".into(),
            def_id: "stinkyscapeplus-017".into(),
            cost_paid: 3,
            x: None,
            embiggened: None,
            modes: None,
            former_id: None,
            from: None,
            arrived_during: None,
            exits_from: None,
            on_draw: None,
            from_hand: None,
            runs: Some(vec![PlayRecord {
                def_id: "classicplus-065".into(),
                radiant: true,
            }]),
        };
        let json = serde_json::to_string(&play).unwrap();
        assert!(
            json.contains(r#""runs":[{"defId":"classicplus-065","radiant":true}]"#),
            "{json}"
        );
        assert_eq!(serde_json::from_str::<GameEvent>(&json).unwrap(), play);
        let read = serde_json::to_string(&play.as_rules_read()).unwrap();
        assert!(!read.contains("runs"), "{read}");
    }

    /// R7769005: `resourceGained` is on the wire, the newest type, as a player, a resource and an amount.
    #[test]
    fn r7769005_resource_gained_serializes_and_is_the_newest_type() {
        let gained = GameEvent::ResourceGained {
            player: PlayerId::P1,
            resource: GainedResource::Credits,
            amount: 7,
        };
        let json = serde_json::to_string(&gained).unwrap();
        assert_eq!(
            json,
            r#"{"type":"resourceGained","player":"p1","resource":"credits","amount":7}"#
        );
        assert_eq!(serde_json::from_str::<GameEvent>(&json).unwrap(), gained);
        assert_eq!(gained.event_type().as_str(), "resourceGained");
        assert!(GAME_EVENT_TYPES.contains(&GameEventType::ResourceGained));
        assert_eq!(GAME_EVENT_TYPES.last(), Some(&GameEventType::ResourceGained));
    }
}
