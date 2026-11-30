//! The event union (SPEC §10.3), one per visible state change, each animated per BUILD M5-T4. Payloads carry
//! ids and numbers only, so an event list replays exactly (SURFACE §6.4).

use serde::{Deserialize, Serialize};

use crate::wire::actions::Selection;
use crate::wire::catalog_types::{
    CardType, Keyword, KeywordKind, PlayerId, PromptKind, Row, Zone, ZoneName, ZoneRef,
};
use crate::wire::emotes::EmoteId;
use crate::wire::string_union;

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

/// R5237005 (FvH #60.1, #60.2): `cardPlayed.fromHand`, the card's hand place at the announce (§10.5): `index`
/// 0 is leftmost (R3558000), `of` the hand's size, the card included. Public.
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
        /// R3548000: a player's Woozy, under its old name so events are as before (R5181000).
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
    /// R1366: `controlChanged.how`, §6.3 Steal or R1423's give; absent for a board move (swap, rotation,
    /// rollback's restore).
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
    pub enum StarscapeReward {
        Heal = "heal",
        Draw = "draw",
        Mana = "mana",
        Damage = "damage",
        Edge = "edge",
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
    /// R1843002: what fleeing leaves the other player (`fled.opponent`): a draw, or a loss on
    /// Stinkyscape #148.1's Radiant face (`fled-decisive`).
    pub enum FleeOpponent {
        Draw = "draw",
        Loss = "loss",
    }
}

/// R1843000: a vote in a tally (`VoteTally.ballots`, `votedOut.ballots`): the casting card's id and
/// definition, which a tally counts once.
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
    /// R2783000: the hook a `hookResolving` marks: Cry (a Spell's effect is one), Death, start or end of
    /// turn, Whenever or Activate.
    pub enum HookKind {
        Cry = "cry",
        Death = "death",
        StartOfTurn = "startOfTurn",
        EndOfTurn = "endOfTurn",
        Whenever = "whenever",
        Activate = "activate",
    }
}

/// R2652001: one coin or die of a `rolled` batch: `faces` every face it drew in order, Lucky and Luck rerolls
/// after its own (§6.1, R987, R1438); `kept` indexes the one kept.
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

/// R4707000: the faces, `from` to `to` inclusive, a branching card checks its dice for, so the record keeps
/// whether each landed there.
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
/// Spell, and that enemy (`at`) (§10.5 step 7, `targeted.rs`). On `cardResolved`, never forwarded.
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

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum GameEvent {
    /// `formerId` (R227): its id before a play put it face-down in a backrow under a fresh one; hidden with
    /// the card (R97).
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
        /// R4672000: the declared choices (R81) in option order; the game record's, read by no rule
        /// (`as_rules_read`) and never forwarded.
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
        /// R119: permanents that arrived during this play before §10.5 step 4 announced it, so do not answer
        /// it (as `cardResolved`'s for step 7). Never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        arrived_during: Option<Vec<String>>,
        /// R174, R212: the field's departures at the announce (the exit mark), from which a later response
        /// judges the card's stay. Never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        exits_from: Option<u32>,
        /// R2179002: cast on draw or from its deck (R3920001), a cast that is no play: no play count or
        /// trigger answers it. Only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        on_draw: Option<bool>,
        /// R5237005: the card's `HandPlace`, on a play from hand in a game holding a Felinors vs Humans card
        /// (`recursion_log::fvh_kept`), so no other game's hash moves; rules read it
        /// (`query::played_leftmost`). Public.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        from_hand: Option<HandPlace>,
    },
    /// §10.5 step 7: the card finished resolving, after its Cry and Echo repeats and a Spell's move to
    /// graveyard or exile; R17's post-resolution traps answer this (Sheepish, step 4). `permanent`: still in
    /// play (R61).
    ///
    /// `costPaid` is `cardPlayed`'s, the mana charged after every modifier (R65), 0 for a cast (R70), and
    /// `radiant` the face that resolved: by R89 a trigger answering this finds what it needs on the event, as
    /// the instance may have been reset. #33 copies the played card with its flag (R34, R57), and by step 7
    /// it may be gone (#41 transforms a Unit at step 4), so `radiant` is its flag at step 7 if it exists,
    /// else the one it was played with; hidden with the card (R97).
    CardResolved {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        permanent: bool,
        cost_paid: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        radiant: Option<bool>,
        /// R119: permanents that arrived while this play resolved, by any means; they do not answer it, as
        /// the card does not answer its own play. Never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        arrived_during: Option<Vec<String>>,
        /// R174, R212: the field's departures as step 7 emitted this (the exit mark). A cast's `cardResolved`
        /// waits for its effect's loop (R70), whose rest can remove the card and Reborn return a new body
        /// before a response sees it; judged from here, that body is not "it". Never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        exits_from: Option<u32>,
        /// R1180005: the hand or deck card answering this enemy-targeting Spell, and the enemy; it names a
        /// hidden card, so is never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        answer: Option<SpellAnswer>,
        /// R2179002: cast on draw or from its deck (R3920001), no play, so a card answering a play passes it
        /// by. Only ever `Some(true)`.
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
        /// R2089000: as on `addedToHand`, the summoning seat when not `player`, credited by the game record
        /// (§9.11); read by no rule, never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        creator: Option<PlayerId>,
        /// R2783001: the client's cue, the keyword behind it (Reborn's return, §6.1), as on `damage`; hidden
        /// with the card (R97).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        via: Option<KeywordKind>,
    },
    /// §4.4 step 5: `amount` got through. `absorbed` (R1360): what the target's Armor took at step 2 (not the
    /// hero's divisors or cap, Divine Shield or Indestructible; 0 under Pierce), off the wire at 0 so a hit
    /// without Armor serializes as before (D14). Public.
    Damage {
        source_id: Option<String>,
        target_id: String,
        amount: i32,
        combat: bool,
        #[serde(default, skip_serializing_if = "is_zero")]
        absorbed: i32,
        /// R2783001: the keyword behind it, for the client's cue (Cleave's neighbour hit, a Trample excess,
        /// First Strike's moved strike, Pierce's hit past Armor). Set by the engine, never a card (CLAUDE.md
        /// rule 5); no rule reads it (`as_rules_read`); hidden with the card (R97).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        via: Option<KeywordKind>,
    },
    HealthLost {
        player: PlayerId,
        amount: i32,
    },
    Healed {
        target_id: String,
        amount: i32,
        /// R2783001: the client's cue, the keyword behind it (Lifesteal's heal, §4.4 step 8), as on `damage`;
        /// hidden with the card (R97).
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
        /// Its controller as it died; R172: a stolen unit dies as its controller's though it goes to its
        /// owner's graveyard.
        controller: PlayerId,
        attack: i32,
        max_health: i32,
        killer_id: Option<String>,
        /// R89: set when the unit died Radiant (C+ #12.8, R409). Only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
        /// R4395001: a Field Spell, Trap or Field Trap that died as a Unit in a unit zone (Animated, R383).
        /// Only ever `Some(true)`; the trigger loop drops it (`as_rules_read`), so a script reads it off the
        /// action's `events`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        animated: Option<bool>,
        /// R4423000: the card's on-field type as it died (`faces::card_type_of`), if not its printed one: a
        /// Field Trap or Trap for one its Cloaked set (R3777000, R783008), a Unit for an Animated one in a
        /// unit zone (R383). Rules read it (`query::is_unit_death`); hidden with the card (R97).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        died_as: Option<CardType>,
        /// R2783001: the client's cue, the keyword behind it (Poisonous, else First Strike when it fell to
        /// the strike §4.3 moved ahead), as on `damage`; hidden with the card (R97).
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
    /// §2.4, R4: a card drawn or added to a full hand, burned on its way in; the hand cap's only event, the
    /// board's "hand full" (R317). An ordinary card's `enteredGraveyard` follows; a unit-token card ceases to
    /// exist (R11).
    Burned {
        instance_id: String,
        def_id: String,
        owner: PlayerId,
        /// R5355000: the burned card is Radiant (S #159), for the "Hand full" notice's face, as on R316's
        /// `libraryOverflow`; hidden with the card (R97), only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
    },
    /// §2.4, R3, R315: an empty-library draw that fatigues: `count` the owner's fatigue count after, `amount`
    /// the hit before Armor (`FATIGUE_DAMAGE(count)`); the hero's `damage`, or a `damageAbsorbed`, follows
    /// (R240, R1362). A draw #75 replaces emits none. Public.
    Fatigue {
        player: PlayerId,
        count: i32,
        amount: i32,
    },
    /// §2.4, R80, R316: a card a full library refused. `outcome`: `notCreated` for a card being created,
    /// `graveyard` (its owner's) for an existing card, `ceased` for an existing unit-token card (R11) and for
    /// one R11 ends on its way into a library with room (R4821000). `player` owns the library; `instanceId`
    /// and `defId` follow R97.
    LibraryOverflow {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        outcome: LibraryOverflowOutcome,
        /// R316: the refused card is Radiant, so the board shows the face it would have had; hidden with the
        /// card (R97), only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
        /// R316: the card a `notCreated` copy copied (#33, #90.1), by which a view judges it, so a face-down
        /// trap's copy does not name it (R97). Never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        copy_of: Option<String>,
    },
    Discarded {
        instance_id: String,
        def_id: String,
        owner: PlayerId,
        /// R3536001: Temporary discarded it (`temporary::discard_temporary_cards`). Only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        by_temporary: Option<bool>,
    },
    /// `turnDraw` (B5 E4, R457): the draw's number among `player`'s draws this turn, on any turn (a fatigue
    /// draw counts, a limited one not). Public. Absent in setup (§2.1), hiding which draw a Quickdraw card
    /// replaced (R225).
    Drawn {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        turn_draw: Option<i32>,
        /// B5 E33: the draw took the drawer's last library card (Classic #90's quest 9); present, `true`,
        /// only then. Public, as the library count says as much.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        emptied: Option<bool>,
    },
    /// `creator` (R2089000): on a Created card, the seat whose card or effect made it, when not `player`, for
    /// the game record (§9.11); read by no rule (`as_rules_read`), never forwarded.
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
        /// the turn), else no event (§10.3, R91). Absent on a grant; only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        lost: Option<bool>,
    },
    /// `brittle` is B3.3's count (R385). `placed` (B5 E19): the Plague Counters one placement put on, on a
    /// placement only, so "whenever Plague Counters are placed" answers it once and no removal. R3540000: for
    /// `burn` and `toxic`, `instance_id` may be `hero-<player>` and `placed` a gain's amount; a tick's drop
    /// and a Vanilla's clearing carry none.
    CounterChanged {
        instance_id: String,
        counter: CounterKind,
        value: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        placed: Option<i32>,
    },
    /// R177: `hiddenFrom` is set on a change to a library card, which no player could read (§3), so a view
    /// keeps it hidden for good; used by the view, never forwarded.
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
    /// `formerId` (R227): set when the move put the card face-down under a fresh id (C+ #35, R419), as on
    /// `summoned`; hidden with the card (R97). `how` (R1366): a steal or give, never a board move; the
    /// client's (`as_rules_read`). Public: which way, never which card.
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
    /// R154: `row` and `lane` name the zone that flipped, for a client to point at without knowing the card.
    /// `instanceId` and `defId` follow §10.8's redaction (R97) for both seats (R2734000); a face-down trap
    /// has no instance id in the view, so the opponent's side animates by lane.
    TrapFired {
        instance_id: String,
        def_id: String,
        controller: PlayerId,
        row: Row,
        lane: i32,
        /// R2657001: a face-up Field Trap firing again: it revealed once, so this is a plain trigger no "when
        /// one of your Traps reveals" answers. Only ever `Some(true)`, so a first firing hashes as before.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        again: Option<bool>,
        /// R4586007: the attacker the firing answers (`traps::fire_trap` on an `attackDeclared`), in a game
        /// holding an Infinite Assault card (`recursion_log::kept`), for a Figment's reveal to copy; absent
        /// otherwise, so no other game's firing changes.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        attacker_id: Option<String>,
    },
    AttackDeclared {
        attacker_id: String,
        target_id: String,
        forced: bool,
        /// ME-ATTACKSUMMON (R1202): when a summoned substitute makes it, the card whose attack it replaces
        /// (Windfast's).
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
        /// R845 (Meditative #19.1): an extra turn's banner turn; only ever `Some(true)`.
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
    /// MD-D29, R1127: `player` emoted, public; only a card that hears emotes answers it. Other emotes stay
    /// R643's cosmetic relay outside `reduce`.
    Emoted {
        player: PlayerId,
        emote: EmoteId,
    },
    GameOver {
        winner: Winner,
        reason: GameOverReason,
    },
    // Patch v0.2.0 (docs/classic-sets.md B3, B5): each has BUILD M5-T4 rows in the client's `ANIMATIONS` and
    // `SOUND_CUES` and follows R97 in `viewFor`.
    /// B5 E1: a play or cast is paid for and about to move (§10.5 between steps 3 and 4), the window a
    /// Counter answers. `cardType` is the type it is played as (B2.7); `targets` what it declared, a hero as
    /// `hero-<player>`. A face-down set shows the other player only its zone (`row`, `lane`), as `cardPlayed`
    /// would (R97, R227).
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
        /// Only ever `Some(true)`.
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
    /// controller, none for a library) or can now (R97). `readableFrom` names the former; used by the view,
    /// never forwarded.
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
    /// (Classic+ #33) stepping down as its zone stopped carrying it, still on the field.
    Animated {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        backrow_lane: i32,
        unit_lane: i32,
        /// Only ever `Some(true)`.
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
    /// changed, kept hidden for good; used by the view, never forwarded.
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
        /// R4707000: each rolled effect's place in its card's table; absent for a list done whole. For the
        /// game record: read by no rule (`as_rules_read`), never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        indices: Option<Vec<i32>>,
        /// R4707000: the table's size, set with `indices`; likewise the record's.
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
    /// R676–R679: `player`'s Glitch did one of four things. Public, names no card: `reset` (the match
    /// restarts), `swap` (each account takes the other seat; `GameState.seatSwaps`), `boards` (both fields
    /// became other games' boards) or `void` (no match happened; `gameOver` `voided` follows).
    Glitched {
        player: PlayerId,
        outcome: GlitchOutcome,
    },
    /// R983: Feng Shui `source_id` judged `player`'s play of `instance_id` at §10.5 step 3: `positive` (made
    /// Radiant) or `negative` (Brittle 2, the hit once it resolves). Public: only a face-up play is judged
    /// (R982); a hidden id is redacted.
    FengShui {
        instance_id: String,
        source_id: String,
        player: PlayerId,
        outcome: FengShuiOutcome,
    },
    /// R437: a card gained or lost a mark (a pending effect aimed at it), in both views (#50's steal:
    /// `"steal"`); `color` is a client color key.
    Marked {
        instance_id: String,
        mark: String,
        color: String,
        added: bool,
    },
    /// ME-CN, R1301: a card both players read shows in Chinese from now on (`effects::translate`); one
    /// someone cannot read is translated silently (R440).
    Translated {
        instance_id: String,
    },
    /// R800: a discard guard stopped an effect's discard from `player`'s hand: no card moved, no random
    /// number drawn; `count` it would have taken. Public.
    DiscardPrevented {
        player: PlayerId,
        count: i32,
    },
    /// MD-D6 (Meditative #53): De-Radiant cleared the flag; the face swaps back, damage, buffs and tuning
    /// stay (§5.2's exception). Hidden per zone like `radiantSet` (R440).
    Deradianted {
        instance_id: String,
        def_id: String,
        zone: Zone,
    },
    /// MD-D26 (Meditative #69): `player` paid `amount` mana for a play's or activation's price. Public;
    /// emitted only while a card answers it, so a game without one hashes and replays as before.
    ManaSpent {
        player: PlayerId,
        amount: i32,
        #[serde(rename = "for")]
        for_: ManaSpentFor,
    },
    // Patch v0.3.X (docs/meditative-set.md M8, MN05): BUILD M5-T4 rows, redacted as `damage`.
    /// R1361: a hit the target's Armor took whole at §4.4 step 2, `absorbed` the whole hit after Spell
    /// Damage: a report, no damage instance (R63's zero rule), so nothing answers it. `damage`'s fields and
    /// redaction (R97). R1362: an absorbed fatigue draw is one, from no source.
    DamageAbsorbed {
        source_id: Option<String>,
        target_id: String,
        absorbed: i32,
        combat: bool,
        /// R2783001: the client's cue, as on `damage`: the route of the hit Armor took; hidden with the card
        /// (R97).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        via: Option<KeywordKind>,
    },
    /// R5045000: a damage pool (`StaticFlags.damage_pool`, R3550004) nullified `amount` of a hit on
    /// `target_id` at §4.4 step 3b, whole or part; `instance_id` is the pool card (S+ #42, #123), one report
    /// per pool card in R68's order as the hit lands (R4022000). Nothing answers it (no number in R68's
    /// order, no hash moves). `source_id`, `target_id` and `combat` are `damage`'s, redacted alike (R97).
    DamageNullified {
        instance_id: String,
        source_id: Option<String>,
        target_id: String,
        amount: i32,
        combat: bool,
    },
    /// R3857000: `player`'s hero gained `amount` kept Armor (`effects::gain_hero_armor`), `armor` after
    /// (`damage::hero_armor_of`, §10.8). Nothing answers it (no number in R68's order). Public.
    ArmorGained {
        player: PlayerId,
        amount: i32,
        armor: i32,
    },
    /// R5183000: a hit taking from `player`'s hero's Armor (§4.4 step 2) wore 1 off its own Armor
    /// (`damage::wear_hero_armor`), `armor` after (§10.8). Nothing answers it (no number in R68's order).
    /// Public.
    ArmorWorn {
        player: PlayerId,
        armor: i32,
    },
    /// R3925000, §10.3: `player`'s interaction hit `RESOLUTION_EVENT_CAP` events: the rest was dropped and
    /// card text is off until the next interaction (`loop_cap.rs`). Public.
    LoopCapped {
        player: PlayerId,
    },
    // Patch v0.3.X (docs/meditative-set.md M5, MB10's ME-JADE): BUILD M5-T4 rows, sent to both seats as is.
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
    /// R864: a secret was revealed by its reward resolving or a Fortify Mind judged against it. Public.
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
    /// lane order, before their cards are destroyed (exiled through v0.4.0f, R1704000). Public.
    CurveDrawn {
        player: PlayerId,
        cells: Vec<ZoneRef>,
    },
    /// R3554005 (S+ #109, #126, #127): `player`'s line, from the source's zone through the lattice cells to
    /// the tile. Public: board positions only.
    LineDrawn {
        player: PlayerId,
        cells: Vec<ZoneRef>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        laser: Option<bool>,
    },
    /// R1183002 (Meditative+ #18): the autopilot plays the rest of `player`'s turn `turn`, its actions as
    /// their own events. Public.
    AutopilotEngaged {
        player: PlayerId,
        turn: i32,
    },
    /// R1839002 (Stinkyscape's Dormant, §6.1): `player`'s Dormant card awakened (countdown out at their
    /// turn's start, or an effect) and is now a Unit; its "When this awakens" answers this (§6.2). Public.
    Awakened {
        player: PlayerId,
        instance_id: String,
        def_id: String,
    },
    /// R3536000, R3536005: `player`'s card evolved (`evolved` mark landed); its Evolve text runs next.
    /// Public: the card was on the field or in a graveyard its viewer may read.
    Evolved {
        player: PlayerId,
        instance_id: String,
        def_id: String,
    },
    /// R1838000, R1838001: `player` Traded a Tradable card from hand. Public, names no card: the card in is
    /// the next `shuffledIn`, the card out the `drawn` after, each hidden per zone (R97), so the other player
    /// learns only that a trade happened.
    Traded {
        player: PlayerId,
    },
    // Stinkyscape's Credits (#1840, `resources`) and Marketplace (#1853, `marketplace`). A Resource is a hand
    // card (R2250000), so its events are a hand's.
    /// R1840005: `player`'s Credits are now `value`. Public.
    MarketCreditsChanged {
        player: PlayerId,
        value: i32,
    },
    /// R1853003: `player` bought a fresh card at the Marketplace for `credits` Credits (public); the
    /// `addedToHand` next names it, face included (R97).
    MarketBought {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        /// The card bought is Radiant (R1853001); hidden with the card (R97), only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
        credits: i32,
    },
    /// R1853003, R1861000: `player` sold a hand card at the Marketplace for `credits` Credits, ending it.
    /// Public. Nothing emits it now (R4410000).
    MarketSold {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        /// The card sold is Radiant; only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
        credits: i32,
    },
    /// R1852000 (Stinkyscape's Starship, §6.1): `player`'s Starship Piece `piece_id` (of `def_id`) died and a
    /// copy fused into their Dormant Starship `instance_id`, now of `pieces` pieces. Public, each card judged
    /// where it is (R97).
    StarshipFused {
        player: PlayerId,
        instance_id: String,
        piece_id: String,
        def_id: String,
        pieces: u32,
    },
    /// R1852003 (§6.3 Launch): `player` launched Starship `instance_id`, taking the Starship keyword and
    /// `name`; `pieces` are its definitions, oldest first. Its fused Cries and "When launched" answer this
    /// (§6.2). Public, judged where it is (R97).
    StarshipLaunched {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        name: String,
        pieces: Vec<String>,
    },
    // #1843: voted out and fled (R1843000–R1843005)
    /// R1843000: a card voted to remove `player` (`effects::vote_out`): the tally's `votes` now and `needed`
    /// (`VOTE_TALLY_SIZE`); a vote adding nothing has no event. The card is named as itself (R97).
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
    /// R1843002: `player` escaped the universe at the game-end point (`effects::flee`), leaving the other a
    /// draw or loss, just before `gameOver`. Public.
    Fled {
        player: PlayerId,
        opponent: FleeOpponent,
    },
    /// R1847001: `player` traveled to `node` (1 to `STARSCAPE_EDGE_TRAVELS`) of their starscape map, gaining
    /// `reward`. Public.
    StarscapeTravelled {
        player: PlayerId,
        node: i32,
        reward: StarscapeReward,
    },
    /// R1850003: `player`'s permanent `instance_id` is held beneath `holder_id` until that card leaves the
    /// field (off it, in no pile, back as a summon). Only a face-up card is held; a view judges each card
    /// where it is, as for `exiled` (R97).
    Held {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        holder_id: String,
    },
    // #1855: Anomalies, the board swap (R1855000–R1855003)
    /// R1855000: `player`'s board is replaced by a preset (`effects::replace_board`): the `exiled` events
    /// after are their cards going, the `summoned` the preset's coming. Public.
    BoardReplaced {
        player: PlayerId,
        /// R3337000: the laid Stinkyscape Anomaly's code (`"WH"`, `"BF"`, …), set by Anomaly Found! and Call
        /// to Chaos (Scape Edition); absent otherwise and in older logs. Public.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        anomaly: Option<String>,
    },
    // #2652: coin flips and die rolls (R2652000, R2652001)
    /// R2652001: `player`'s card `instance_id` (`""` once gone; `def_id` names it) flipped coins or rolled
    /// `sides`-faced dice, a verb call's or hook's in one batch, in draw order. Nothing answers it (no number
    /// in R68's order). R2652000: one its card made face-down in a backrow reaches only its controller unless
    /// that trap's `trapFired` follows in the same action, else both, the card named as itself (R97).
    /// `faceDown`: only ever `Some(true)`, never forwarded.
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
        /// R4707000: the faces a branching card checks its dice for; the game record's, never forwarded (the
        /// trigger loop never holds a `rolled`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        hit: Option<RollHit>,
    },
    // #2783: the event stream says why (R2783000, R2783001)
    /// R2783000: card `source_id` (of `def_id`; for a cardless hook, R127, its owner card, R3182000, `""`
    /// only where none holds it) begins resolving `hook` for `controller`, just before the hook's effects, a
    /// fizzling one included; a continuation after a prompt has none. Nothing answers it (no number in R68's
    /// order, no hash moves). A seat that could not read the card where it stood never gets it; else it is
    /// named as itself (R97).
    HookResolving {
        source_id: String,
        def_id: String,
        controller: PlayerId,
        hook: HookKind,
        /// R2783000, R177: the seats that could not read the card where it stood as the hook began; used by
        /// the view, never forwarded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        hidden_from: Option<Vec<PlayerId>>,
    },
}

/// `skip_serializing_if` for a number off the wire at 0 (D14: `damage.absorbed`).
fn is_zero(value: &i32) -> bool {
    *value == 0
}

/// B3.4, R386: what one Degrade or Upgrade changed: `cost` a `costMod` step; `stats` attack and health moved;
/// `keyword` one keyword added or removed; `x` a numbered keyword's or X's step (`key` names it); `number` a
/// declared number's step (`key`: the catalog `params` key); `plague` Plague Counters placed (+) or removed
/// (−), R1748002. `none`: R440's cue on a card someone may not read that nothing could change, so events over
/// a hidden pile count applications, never changes.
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
        HookResolving = "hookResolving",
    }
}

/// Every type in the union, for the animation-table test (BUILD M5-T4), kept in step by
/// `GameEvent::event_type`'s exhaustive match.
pub const GAME_EVENT_TYPES: &[GameEventType] = GameEventType::ALL;

impl GameEvent {
    /// The event as the rules read it, as the trigger loop holds it in `state.dispatch`. It drops the
    /// client's report fields (§10.10, §10.11) and the game record's (§9.11): `damage`'s `absorbed` (R1360),
    /// `controlChanged`'s `how` (R1366), `summoned`'s `sourceId` (R1088), `creator` (R2089000),
    /// `cardPlayed`'s `modes` (R4672000), `chaosRolled`'s `indices` and `tableSize` (R4707000), `via`
    /// (R2783001; `hookResolving` never reaches the loop, R2783000), `destroyed`'s `animated` (R4395001; a
    /// script reads the action's `events`) and `burned`'s `radiant` (R5355000), but keeps `destroyed`'s
    /// `diedAs`, which the rules read (R4423000). A `damageAbsorbed` is the hit of 0 it is to the rules
    /// (R1361, R63), which nothing answers (R240's absorbed fatigue draw, R1362, is the one reaching the
    /// loop). Every other event is itself. So every state, a frontier paused on a prompt or a game's end
    /// included, hashes as before any existed (D14), and a recorded game's replay keeps its final hash
    /// (R768).
    pub fn as_rules_read(&self) -> GameEvent {
        match self {
            GameEvent::Damage {
                source_id,
                target_id,
                amount,
                combat,
                absorbed: _,
                via: _,
            } => GameEvent::Damage {
                source_id: source_id.clone(),
                target_id: target_id.clone(),
                amount: *amount,
                combat: *combat,
                absorbed: 0,
                via: None,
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
            // R1088: `sourceId` is the client's, like `how`; it goes with R2089000's `creator` and R2783001's
            // `via`.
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
        };
        assert_eq!(
            serde_json::to_string(&over).unwrap(),
            r#"{"type":"gameOver","winner":"draw","reason":"turn-cap"}"#
        );
        assert_eq!(over.event_type().as_str(), "gameOver");
        // Added since the 66: translated (R1301), discardPrevented (R800), emoted (R1127), fengShui (R983),
        // jadeChanged (R961), the three secret events (R860, R864), deradianted (R1102), manaSpent (R1109),
        // curveDrawn (R831003), autopilotEngaged (R1183002), awakened (R1839002), traded (R1838001),
        // marketCreditsChanged (R1840005), starshipFused (R1852000), starshipLaunched (R1852003), voteCast,
        // votedOut, fled (R1843000, R1843002), starscapeTravelled (R1847001), held (R1850003), marketBought,
        // marketSold (R1853003), boardReplaced (R1855000), rolled (R2652001), hookResolving (R2783000),
        // evolved (R3536005), lineDrawn (R3554005), armorGained (R3857000), loopCapped (R3925000),
        // damageNullified (R5045000), armorWorn (R5183000); the Resource tray's three went (R2250000).
        assert_eq!(GAME_EVENT_TYPES.len(), 99);
    }

    /// R1360, D14: `absorbed` is on the wire only when Armor took part of the hit, so an Armor-free hit reads
    /// as before and a line without it reads back as 0.
    #[test]
    fn r1360_absorbed_rides_the_damage_event_only_when_armor_took_part() {
        let event = GameEvent::Damage {
            source_id: Some("c4".into()),
            target_id: "c9".into(),
            amount: 1,
            combat: true,
            absorbed: 2,
            via: None,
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
        // Appended (later: M #39's `jadeChanged`, R961, MB05's secret events, R860–R865).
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
    /// only when there are any.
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
        assert_eq!(GAME_EVENT_TYPES.last(), Some(&GameEventType::HookResolving));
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
            names,
            vec!["cry", "death", "startOfTurn", "endOfTurn", "whenever", "activate"]
        );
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

    /// R4707000: a `chaosRolled` carries its table places and the table's size for the game record, on the
    /// wire only when set; the rules hold it without them, so no state hash moves. A `rolled` carries its
    /// checked faces likewise.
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
        };
        assert!(!serde_json::to_string(&die(None)).unwrap().contains("hit"));
        let checked = die(Some(RollHit { from: 67, to: 67 }));
        let json = serde_json::to_string(&checked).unwrap();
        assert!(json.ends_with(r#""hit":{"from":67,"to":67}}"#), "{json}");
        assert_eq!(serde_json::from_str::<GameEvent>(&json).unwrap(), checked);
        assert!(RollHit { from: 1, to: 50 }.holds(50));
        assert!(!RollHit { from: 1, to: 50 }.holds(51));
    }
}
