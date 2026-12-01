//! The event union (SPEC §10.3). Every visible state change emits one, and BUILD M5-T4 animates each type.
//! Payloads carry ids and numbers only, so an event list serializes and replays exactly.
//!
//! Port of `packages/shared/src/events.ts` (part 1's type freeze, SURFACE §6.4). TS's inline string
//! unions are named enums here (`Position`, `CounterKind`, `Winner`, …); `stolen.zone` and
//! `crumbled.zone` take `ZoneName`, whose literals they are.

use serde::{Deserialize, Serialize};

use crate::wire::actions::Selection;
use crate::wire::catalog_types::{
    CardType, Keyword, KeywordKind, PlayerId, PromptKind, Row, Zone, ZoneName, ZoneRef,
};
use crate::wire::emotes::EmoteId;
use crate::wire::string_union;

string_union! {
    /// A unit's battle position (§4.1). (TS `state.Position`, written inline on the wire.)
    pub enum Position {
        Atk = "ATK",
        Def = "DEF",
    }
}

string_union! {
    /// `cardPlayed.from`: B5 E11, R454 — the card was played from its player's graveyard.
    pub enum PlayedFrom {
        Graveyard = "graveyard",
    }
}

/// R5237005 (FvH #60.1, #60.2): `cardPlayed.fromHand`, where in its player's hand a played card was as it
/// left it at the announce (§10.5): `index` 0 is the leftmost card (R3558000), `of` the hand's size then,
/// the played card included, so `index == of - 1` is the rightmost and a one-card hand's card is both.
/// Public: every seat sees which card of a hand left it.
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
        /// R3548000: a player's Woozy counter, sent under the keyword's old name, so the events are
        /// what they were before the rename (R5181000).
        Woozy = "tipsy",
        /// R3548002: the game-wide worth of every Warhero Token.
        Warhero = "warhero",
        /// R5236000: a card's Durability left, after a use spent one (`spend_durability`).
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
    /// `countered.to`: where a countered card went (a steal sends it to a hand, E2).
    pub enum CounteredTo {
        Graveyard = "graveyard",
        Exile = "exile",
        Hand = "hand",
        Gone = "gone",
    }
}

string_union! {
    /// R1366: `controlChanged.how`, the verb that moved the card: §6.3 Steal (`steal`), or R1423's give
    /// to the other player (`give`). Absent for a card a board move carried across (a board swap, a
    /// rotation across the center line, a rollback's restore).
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
    /// R981: how a Feng Shui judged a play (`fengShui.outcome`). A neutral play has no event.
    pub enum FengShuiOutcome {
        Positive = "positive",
        Negative = "negative",
    }
}

string_union! {
    /// R1843002: what fleeing leaves the other player (`fled.opponent`, `PlayerState.fled`): a draw,
    /// the ending `fled`, or a loss, `fled-decisive` (Stinkyscape #148.1 Edge of the Universe's Radiant
    /// face lets the fleer choose).
    pub enum FleeOpponent {
        Draw = "draw",
        Loss = "loss",
    }
}

/// R1843000: one vote in a player's tally (`VoteTally.ballots`, `votedOut.ballots`): the card that
/// cast it, by its id when it voted and its definition, which is what a tally counts once.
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
    /// R2652001: what a `rolled` batch threw (`rolled.kind`): coins, or dice of `rolled.sides` faces.
    pub enum RollKind {
        Coin = "coin",
        Die = "die",
    }
}

string_union! {
    /// R2783000: which of a card's hooks a `hookResolving` marks (`hookResolving.hook`): its Cry (a
    /// Spell's effect is one), its Death, a start-of-turn hook (its own turn's or the opponent's), an
    /// end-of-turn hook, a Whenever trigger or an Activate ability. R5189000 adds the rest, each named
    /// as its `Script` hook is: an `onPlayHook`, an attack's hooks (`whenAttacks`, `afterAttack`,
    /// `afterAttacked`) and the ally hooks (`allyAttacked`, `allyAttack`), a start-of-game clause, a
    /// "When this enters your hand" clause and a delayed effect at its R62 point (`delayed`).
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

/// R2652001: one coin or one die of a `rolled` batch. `faces` is every face it drew in draw order: its
/// own roll first, then each extra roll a Lucky or a Luck made of it (§6.1, R987, R1438); `kept` is the
/// index into `faces` of the one the roll kept. A coin's faces are `ROLL_HEADS` and `ROLL_TAILS`.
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
    /// The face the roll kept, or 0 for a roll that drew none.
    pub fn kept_face(&self) -> i32 {
        usize::try_from(self.kept)
            .ok()
            .and_then(|at| self.faces.get(at))
            .copied()
            .unwrap_or(0)
    }

    /// Whether a coin landed heads (R2652001: face `ROLL_HEADS`).
    pub fn heads(&self) -> bool {
        self.kept_face() == crate::config::ROLL_HEADS
    }
}

/// R4707000: the faces a die's card checks for, `from` to `to` inclusive (Dice of Doom's 67 is 67 to 67),
/// on a `rolled` batch whose card branches on them, so the game record keeps whether each die landed there.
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
    /// Whether `face` is one the card checks for.
    pub fn holds(self, face: i32) -> bool {
        (self.from..=self.to).contains(&face)
    }
}

/// `{ winner: PlayerId | "draw"; reason: GameOverReason }`: how a game ended (`GameState.result`,
/// `PlayerView.result`).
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

/// R1180005 (Meditative+ #17 Dogpile): the card in a player's hand or deck that answers a resolved
/// Spell of theirs that targeted an enemy (`by`), and the enemy it is cast at (`at`), as §10.5 step 7
/// named them (`targeted.rs`). Engine bookkeeping on `cardResolved`: a view never forwards it.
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
    /// `formerId` (R227): the id the card had until this moment, set only when the play put it
    /// face-down into a backrow, which gives it a fresh id. Its controller's client finds the hand card
    /// by it; a view that hides the card hides this too (R97).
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
        /// R4672000: the play's declared choices (R81) in its card's option order; the game record's,
        /// which no rule reads (`as_rules_read`) and no view forwards.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        modes: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        former_id: Option<String>,
        /// B5 E11, R454: the card was played from its player's graveyard, not the hand. Public.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        from: Option<PlayedFrom>,
        /// R119: the permanents that arrived on the field during this play before §10.5 step 4
        /// announced it — a tributed unit's Death at step 2 (#22's copies) — which do not answer it, as
        /// `cardResolved`'s field says for step 7. Engine bookkeeping: a view never forwards it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        arrived_during: Option<Vec<String>>,
        /// R174, R212: the field's departures as the play was announced (the engine's exit mark), so a
        /// response the loop hands this event later judges the played card's stay from the moment the
        /// event happened. Engine bookkeeping: a view never forwards it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        exits_from: Option<u32>,
        /// R2179002: the card was cast by the draw that drew it (Cast on draw), or from its deck
        /// (R3920001), a cast that is no play: nothing that counts plays counted it, and no trigger
        /// answers this event. Public, as the cast is. Only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        on_draw: Option<bool>,
        /// R5237005: where in its player's hand the card was as it left it (`HandPlace`), on a play from
        /// a hand only, in a game holding a Felinors vs Humans card (`recursion_log::fvh_kept`), so no
        /// other game's hash moves; rules read it (`query::played_leftmost`). Public.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        from_hand: Option<HandPlace>,
    },
    /// §10.5 step 7: the card has finished resolving — after its Cry and any Echo repeats, and after a
    /// Spell has reached the graveyard or exile. R17 keys the post-resolution traps on this moment
    /// (Bear Honeypot, Unstable Clone Machine, Unlicensed Experimentation), as against Sheepish, which
    /// fires at step 4 and costs the card its Cry. `permanent` says whether the card is still in play,
    /// which is R61's distinction for Unlicensed Experimentation.
    ///
    /// `costPaid` repeats `cardPlayed`'s number — the mana actually charged after every modifier, R65's
    /// X and embiggen prices included, and 0 for a cast (R70). It is carried rather than looked up
    /// because R89 is the hazard: a trigger answering this event must find what it needs on the event,
    /// since the instance may have been reset between the two moments (#60 reads "costing 1 or less").
    ///
    /// `radiant` is the face that resolved, for the same reason: #33 Unstable Clone Machine copies the
    /// played card with its radiant flag (R34, R57), and by step 7 the card may have ceased to exist —
    /// #41 Sheepish transforms a played Unit at step 4 — so a trigger cannot look it up. It is the
    /// card's flag at step 7 when it still exists, and the flag it was played with otherwise. A view
    /// that hides the card hides this too (R97).
    CardResolved {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        permanent: bool,
        cost_paid: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        radiant: Option<bool>,
        /// R119: the permanents that arrived on the field while this play resolved, whatever put them
        /// there — a Recruit by its Cry (#98), #95's backrow, a Reborn body its own Cry brought back, a
        /// unit a trap answering the play summoned — which do not answer it, as the played card does not
        /// answer its own play. Engine bookkeeping: a view never forwards it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        arrived_during: Option<Vec<String>>,
        /// R174, R212: the field's departures as step 7 emitted this (the engine's exit mark). A cast's
        /// `cardResolved` waits for the loop of the effect that cast it (R70), and the rest of that
        /// effect's list, and the state check after it, can take the card off the field and Reborn put
        /// a new body back before the event reaches a response — which judges the card's stay from
        /// here, not from the dispatch, so that body is not "it". Engine bookkeeping: a view never
        /// forwards it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        exits_from: Option<u32>,
        /// R1180005: the card in the player's hand or deck that answers this Spell, which targeted an
        /// enemy, and the enemy it is cast at (Meditative+ #17 Dogpile). Engine bookkeeping, and it names
        /// a hidden card: a view never forwards it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        answer: Option<SpellAnswer>,
        /// R2179002: the card was cast by the draw that drew it, or from its deck (R3920001), a cast
        /// that is no play: a card whose text answers a play ("after you play", "when your opponent
        /// plays") passes this event by. Public, as the cast is. Only ever `Some(true)`.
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
        /// `formerId` (R227): as on `cardPlayed`, when this summon put an existing card face-down.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        former_id: Option<String>,
        /// R1088: the card whose effect summoned it, for the client; no rule reads it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        source_id: Option<String>,
        /// R119: on a played card's step-4 `summoned`, as on its `cardPlayed`. A view never forwards it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        arrived_during: Option<Vec<String>>,
        /// R174, R212: on a played card's step-4 `summoned`, as on its `cardPlayed`. A view never forwards it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        exits_from: Option<u32>,
        /// R2089000: as on `addedToHand`, the seat whose effect summoned the card, set only when that is
        /// not `player`; the game record credits a Created card to it (§9.11). Engine bookkeeping: no
        /// rule reads it and a view never forwards it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        creator: Option<PlayerId>,
        /// R2783001: the keyword behind this event — Reborn's return (§6.1) — for the client's cue; the
        /// engine sets it where the keyword applies, never a card (CLAUDE.md rule 5). No rule reads it
        /// (`as_rules_read`), and a view that hides the card hides it too (R97).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        via: Option<KeywordKind>,
    },
    /// §4.4 step 5: `amount` is what got through. `absorbed` (R1360) is what the target's Armor took
    /// off this hit at step 2 — never the hero's divisors or cap, Divine Shield or Indestructible, and 0
    /// under Pierce — and is left off the wire at 0 (D14), so a hit Armor had no part in serializes as
    /// it did before the field existed. Public, as `amount` is.
    Damage {
        source_id: Option<String>,
        target_id: String,
        amount: i32,
        combat: bool,
        #[serde(default, skip_serializing_if = "is_zero")]
        absorbed: i32,
        /// R2783001: the keyword behind this event — Cleave's neighbour hit, a Trample excess, the strike
        /// First Strike moved ahead, or a hit Pierce took past the Armor its target had — for the client's
        /// cue; the engine sets it where the keyword applies, never a card (CLAUDE.md rule 5). No rule reads
        /// it (`as_rules_read`), and a view that hides the card hides it too (R97).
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
        /// R2783001: the keyword behind this event — Lifesteal's heal (§4.4 step 8) — for the client's cue;
        /// the engine sets it where the keyword applies, never a card (CLAUDE.md rule 5). No rule reads it
        /// (`as_rules_read`), and a view that hides the card hides it too (R97).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        via: Option<KeywordKind>,
    },
    DivineShieldLost {
        instance_id: String,
    },
    /// R89: what the card was as it died — the layers' attack and max health, and who killed it.
    Destroyed {
        instance_id: String,
        def_id: String,
        owner: PlayerId,
        /// The player who controlled it as it died. R172: a stolen unit dies as its controller's, though
        /// it goes to its owner's graveyard — Classic #14 Shadowstep's "your Units" reads this.
        controller: PlayerId,
        attack: i32,
        max_health: i32,
        killer_id: Option<String>,
        /// R89: set when the unit died on its Radiant face (C+ #12.8 Frostspatula's memory, R409).
        /// Only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
        /// R4395001: set when a Field Spell, Trap or Field Trap died standing in a unit zone, as a Unit
        /// (Animated, R383), which its definition alone does not tell. Only ever `Some(true)`; left out
        /// of the events the trigger loop holds (`as_rules_read`), so a script reads it off the action's
        /// own `events`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        animated: Option<bool>,
        /// R4423000: what the card was on the field as it died (`faces::card_type_of`), only when that is
        /// not its face's printed type: a card set by its Cloaked dies as a Field Trap or a Trap (R3777000,
        /// R783008), an Animated one standing in a unit zone as a Unit (R383). Unlike `animated`, the rules
        /// read it (`as_rules_read` keeps it, `query::is_unit_death`), and a view that hides the card hides
        /// it too (R97).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        died_as: Option<CardType>,
        /// R2783001: the keyword behind this event — Poisonous when a Poisonous hit marked the unit, else
        /// First Strike when it fell to the strike §4.3 moved ahead and so struck nothing back — for the
        /// client's cue; the engine sets it where the keyword applies, never a card (CLAUDE.md rule 5). No
        /// rule reads it (`as_rules_read`), and a view that hides the card hides it too (R97).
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
    /// §2.4, R4: a card drawn or added to a full hand, burned on its way in. It is the hand cap's only
    /// event, so it is what "hand full" means on the board (R317). An ordinary card's `enteredGraveyard`
    /// follows it; a unit-token card ceases to exist instead (R11) and has none.
    Burned {
        instance_id: String,
        def_id: String,
        owner: PlayerId,
        /// R5355000: set when the burned card is Radiant (S #159 Faction: ETHICS's Radiant face adds six
        /// Radiant cards), so the board's "Hand full" notice shows the face it burned with, as R316's
        /// `libraryOverflow` does. It is the card's, so a view that hides the card hides this too (R97).
        /// Only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
    },
    /// §2.4, R3, R315: a draw from an empty library that fatigues. `count` is the owner's fatigue count
    /// after this draw (the Nth) and `amount` is the hit it deals before Armor (`FATIGUE_DAMAGE(count)`).
    /// The `damage` instance on the hero follows it, or, when Armor takes the whole hit, the
    /// `damageAbsorbed` that reports it (R240, R1362). A draw #75 Infinite Reserves replaces emits
    /// none. Public: it names no card.
    Fatigue {
        player: PlayerId,
        count: i32,
        amount: i32,
    },
    /// §2.4, R80, R316: a card refused by a full library. `outcome` says what became of it: a card the
    /// effect was creating is `notCreated` (it never existed, #33's and #90's copies), an existing card
    /// goes to its owner's `graveyard` (its `enteredGraveyard` follows), and an existing unit-token card
    /// has `ceased` to exist (R11). `player` owns the library. `instanceId` and `defId` follow R97.
    /// R4821000: `ceased` also reports a unit-token card R11 ends on its way into a library with room.
    LibraryOverflow {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        outcome: LibraryOverflowOutcome,
        /// R316: set when the refused card is Radiant (#33's Radiant face makes every copy Radiant, a
        /// Radiant Super-Virus copies Radiant), so the board shows the face it would have had. It is the
        /// card's, so a view that hides the card hides this too (R97). Only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
        /// R316: the card a `notCreated` copy was a copy of (#33 copies whatever its controller plays,
        /// a Trap set face-down included; #90.1 copies itself), so a view judges the copy that was never
        /// made by that card, and a face-down trap's copy does not name it (R97). Engine bookkeeping: a
        /// view never forwards it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        copy_of: Option<String>,
    },
    Discarded {
        instance_id: String,
        def_id: String,
        owner: PlayerId,
        /// R3536001: Temporary discarded it (`temporary::discard_temporary_cards`). Only ever
        /// `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        by_temporary: Option<bool>,
    },
    /// `turnDraw` (B5 E4, R457): this draw's number among `player`'s draws this turn, whoever's turn it
    /// is (1 for the first; a fatigue draw counts, a limited one does not). Public: the hand count and
    /// the fatigue count already say as much. Absent during setup, which is no player's turn (§2.1), so
    /// the opening deal says nothing of which draw a Quickdraw card replaced (R225).
    Drawn {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        turn_draw: Option<i32>,
        /// B5 E33: this draw took the last card of the drawer's own library — Classic #90's quest 9, "a
        /// draw of yours takes the last card of your deck". Present, and `true`, only then. Public: the
        /// library count already says as much.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        emptied: Option<bool>,
    },
    /// `creator` (R2089000): on a Created card an effect made, the seat whose card or effect made it,
    /// set only when that is not `player`; the game record credits the card to it (§9.11). Engine
    /// bookkeeping: no rule reads it (`as_rules_read`) and a view never forwards it.
    AddedToHand {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        creator: Option<PlayerId>,
    },
    /// `creator` (R2089000): as on `addedToHand`, for a Created card shuffled into another seat's
    /// library (M #28 Shade-iris's Ancient Curses).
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
        /// R46: set when the unit loses the keyword instead — the Taunt an Indestructible unit's
        /// knock-down takes for the rest of the turn, which a unit already in Attack Position would
        /// otherwise lose with no event (§10.3, R91). Absent on a grant. Only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        lost: Option<bool>,
    },
    /// `brittle` is B3.3's count (R385). `placed` (B5 E19) is how many Plague Counters one placement put
    /// on the card — set on a placement only, so "whenever Plague Counters are placed on this" answers the
    /// placement once however many tokens it placed, and never a removal. R3540000: for `burn` and
    /// `toxic`, `instance_id` may be `hero-<player>` (a hero holds them too), and `placed` is the amount a
    /// gain added; a tick's drop and a Vanilla's clearing carry none.
    CounterChanged {
        instance_id: String,
        counter: CounterKind,
        value: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        placed: Option<i32>,
    },
    /// R177: `hiddenFrom` is set on a change made to a card in a library — both players, who could not
    /// read it there (§3) — so a view keeps the event hidden from them for good, even once the card
    /// reads openly. The view uses it and never forwards it.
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
    /// R177: `hiddenFrom` names the players who could not read the old card where it ceased to exist —
    /// both of them for a library card, the other player for a face-down trap (R33) — so a view keeps
    /// it hidden from them for good, even after its replacement reaches a public pile. Absent when the
    /// old card was public. The view uses it and never forwards it. `creator` (R2089000): as on
    /// `addedToHand`, the seat whose effect made the new card, set only when that is not the new
    /// card's controller.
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
    /// `formerId` (R227): set when the move put the card face-down with a fresh id (C+ #35's restore,
    /// R419), as on `summoned`; a view that hides the card hides this too (R97). `how` (R1366): a steal
    /// or a give, which a board move is neither of; the client's report, which no rule reads
    /// (`as_rules_read`). Public: it says which way the move went, never which card moved.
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
    /// R154: `row` and `lane` say which zone flipped, so a client can point at it without being told
    /// which card it was. `instanceId` and `defId` follow §10.8's redaction (R97) on both seats alike
    /// (R2734000) — and a face-down trap is given no instance id in the view at all, so without the
    /// lane the opponent's side has nothing to animate on.
    TrapFired {
        instance_id: String,
        def_id: String,
        controller: PlayerId,
        row: Row,
        lane: i32,
        /// R2657001: a face-up Field Trap firing again, which reveals nothing: a Field Trap reveals
        /// once, the first time it fires, and each later firing is a plain trigger, so the client
        /// plays no reveal and "when one of your Traps reveals" does not answer it. Only ever
        /// `Some(true)`, so a first firing serializes and hashes as it did.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        again: Option<bool>,
        /// R4586007: the attacker of the attack the firing answers (`traps::fire_trap` on an
        /// `attackDeclared`), in a game holding an Infinite Assault card (`recursion_log::kept`), so a
        /// trigger on a Figment's reveal can copy it. Absent otherwise, so no other game's firing
        /// serializes otherwise than it did before the field existed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        attacker_id: Option<String>,
    },
    AttackDeclared {
        attacker_id: String,
        target_id: String,
        forced: bool,
        /// ME-ATTACKSUMMON (R1202): the id of the card whose attack this replaces — Windfast's —
        /// when a summoned substitute makes it. Absent otherwise.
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
        /// R845 (Meditative #19.1): set on an extra turn's banner turn. Only ever `Some(true)`,
        /// so a normal turn serializes exactly as before.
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
    /// R81, §10.6: `choiceId` and `kind` are the holder's. The other seat's view drops both
    /// (`view_for`), so it reads only that a prompt is open and whose. The engine always sets them.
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
    /// MD-D29, R1127: `player` emoted — public, and it names no card. Nothing but a card that hears
    /// emotes answers it; every other emote stays R643's cosmetic relay outside `reduce`.
    Emoted {
        player: PlayerId,
        emote: EmoteId,
    },
    GameOver {
        winner: Winner,
        reason: GameOverReason,
    },
    // -------------------------------------------------------------------------------------------
    // Patch v0.2.0 (docs/classic-sets.md B3, B5). Each has a BUILD M5-T4 row in the client's
    // `ANIMATIONS` and a `SOUND_CUES` row, and follows R97 in `viewFor` like every event above.
    // -------------------------------------------------------------------------------------------
    /// B5 E1: a play or cast has been paid for and is about to move (§10.5 between steps 3 and 4). The
    /// window it opens is where a Counter answers. `cardType` is the type it is played as (a face's own
    /// type, B2.7); `targets` names what the play declared, a hero as `hero-<player>`. A card being set
    /// face-down shows the other player only the zone it is going to (`row`, `lane`), as `cardPlayed`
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
    /// B5 E1: an announced play was canceled. `to` is where the card went (a steal sends it to a hand, E2).
    Countered {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        by_instance_id: Option<String>,
        to: CounteredTo,
    },
    /// B5 E2, E16, R466: a card changed owner as it moved to the thief's hand. `zone` is where it was
    /// taken from. A viewer reads the card if they could read it where it was taken from — the hand's
    /// holder, everyone for a public pile or a face-up zone, the controller of a face-down zone, nobody
    /// for a library — or can read it where it is now (R97). `readableFrom` names the first set, written
    /// as the card is taken; the view uses it and never forwards it.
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
    /// B3.2, R384: a card's Activate ability was used. `ability` names it (`"activate"` when it has one).
    Activated {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        ability: String,
    },
    /// B3.1, R383: a backrow card stepped into a unit zone as a Unit. `carried` (R446): it was a Unit a
    /// carrier held (Classic+ #33 Ivory Tower), stepping down because its zone no longer carries it — the
    /// same move, from a backrow zone to a unit zone without leaving the field.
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
    /// B3.3, R385, R638: a Brittle count on the field reached 0 and the card was destroyed.
    Crumbled {
        instance_id: String,
        def_id: String,
        owner: PlayerId,
        /// Always "field".
        #[cfg_attr(feature = "ts", ts(type = "\"field\""))]
        zone: ZoneName,
    },
    /// B3.4, R386: one Degrade or Upgrade change. `hiddenFrom` (R177) names the players who could not
    /// read the card where it changed — both for a library card, the other player for a hand card — so a
    /// view keeps it hidden from them for good. The view uses it and never forwards it.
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
    /// B3.4, Classic+ #41 KY's Constant: one of a card's numbers set outright (`key` as `numbersOn` names
    /// it: "cost", "attack", "health", a numbered keyword, a declared number's key). `hiddenFrom` as on
    /// `degraded`: the view uses it and never forwards it.
    NumberChanged {
        instance_id: String,
        def_id: String,
        key: String,
        value: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        hidden_from: Option<Vec<PlayerId>>,
    },
    /// B5 E9: a damage instance, an attack or a chosen target moved to a new one. Ids as `damage` writes them.
    Redirected {
        what: RedirectWhat,
        from_id: String,
        to_id: String,
        by_instance_id: Option<String>,
    },
    /// B5 E7: a hero's health was set — not damage, not a heal (R18's lose health is the nearest rule).
    HealthSet {
        player: PlayerId,
        health: i32,
        source_id: Option<String>,
    },
    /// Classic #90 (E33): a quest's count moved, or a quest was completed.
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
    /// R436: Call to Chaos names the effects it rolled, to both players, in the order they resolve.
    ChaosRolled {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        effects: Vec<String>,
        /// R4707000: each rolled effect's place in its card's table, beside `effects`; absent for a list
        /// done whole, which drew nothing. The game record's: no rule reads it (`as_rules_read`), no view
        /// forwards it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        indices: Option<Vec<i32>>,
        /// R4707000: how many entries the table holds, set with `indices`; the game record's likewise.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        table_size: Option<i32>,
    },
    /// B5 E22: a card left the field and came back into the same zone at once (R78's reset, no Cry, no Death).
    Flickered {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        row: Row,
        lane: i32,
    },
    /// B5 E3: a draw that a draw limit stopped — no card moved, no fatigue. Public: it names no card.
    DrawLimited {
        player: PlayerId,
    },
    /// B5 E10: an effect ended `player`'s turn (the turn's own `turnEnded` follows).
    TurnCutShort {
        player: PlayerId,
        by_instance_id: Option<String>,
    },
    /// R676–R679: a Glitch `player` played did one of its four things. Public, and it names no card:
    /// `reset` (the match starts again, its setup's events follow), `swap` (each account now plays the
    /// other seat; a host reads `GameState.seatSwaps`), `boards` (both fields became other games'
    /// boards) or `void` (the match never happened; `gameOver` with reason `voided` follows).
    Glitched {
        player: PlayerId,
        outcome: GlitchOutcome,
    },
    /// R983: the Feng Shui `source_id` judged the play of `instance_id` by `player` at §10.5 step 3:
    /// `positive` (it was made Radiant) or `negative` (it was given Brittle 2, and the hit follows once
    /// it has resolved). Public: only a face-up play is judged (R982), and a hidden id is redacted.
    FengShui {
        instance_id: String,
        source_id: String,
        player: PlayerId,
        outcome: FengShuiOutcome,
    },
    /// R437: a card gained or lost a mark — a pending effect aimed at it, shown on it in both views
    /// (#50 K-Pop Fanatic's steal is `"steal"`, purple). `color` is a key the client maps to a color.
    Marked {
        instance_id: String,
        mark: String,
        color: String,
        added: bool,
    },
    /// ME-CN, R1301: a card both players read is shown in Chinese from now on (`effects::translate`).
    /// A card someone cannot read is translated silently (R440), so the id always names a readable card.
    Translated {
        instance_id: String,
    },
    /// R800: an effect's discard from `player`'s hand that a discard guard stopped — no card moved and no
    /// random number was drawn. `count` is how many cards it would have taken. Public: it names no card.
    DiscardPrevented {
        player: PlayerId,
        count: i32,
    },
    /// MD-D6 (Meditative #53 Prestige): De-Radiant cleared the card's Radiant flag. The face swaps
    /// back while damage, buffs and tuning stay (§5.2's exception). Hidden per zone like `radiantSet`
    /// (R440): a hand or deck card reads redacted, a face-up card openly.
    Deradianted {
        instance_id: String,
        def_id: String,
        zone: Zone,
    },
    /// MD-D26 (Meditative #69 The Maestro): `player` paid `amount` mana for a play's price or an
    /// activation's price. Public: it names a player and a number, never a card. It is emitted only
    /// while a card answers it, so a game with no listener serializes, hashes and replays as before.
    ManaSpent {
        player: PlayerId,
        amount: i32,
        #[serde(rename = "for")]
        for_: ManaSpentFor,
    },
    // -------------------------------------------------------------------------------------------
    // Patch v0.3.X (docs/meditative-set.md M8, MN05). Its BUILD M5-T4 row, `ANIMATIONS` and
    // `SOUND_CUES` rows came with it, and `viewFor` redacts it as it does `damage`.
    // -------------------------------------------------------------------------------------------
    /// R1361: a hit the target's Armor took whole at §4.4 step 2 — `absorbed` is the whole hit, after
    /// Spell Damage. It is a report and no damage instance (R63's zero rule): nothing answers it, no
    /// trap, trigger or quest, and no Lifesteal, Poisonous or Trample comes of it. The fields are
    /// `damage`'s, redacted as `damage`'s are (R97). R1362: an absorbed fatigue draw is one, from no
    /// source.
    DamageAbsorbed {
        source_id: Option<String>,
        target_id: String,
        absorbed: i32,
        combat: bool,
        /// R2783001: the keyword behind this event — the route of the hit Armor took, as on `damage` — for
        /// the client's cue; the engine sets it where the keyword applies, never a card (CLAUDE.md rule 5).
        /// No rule reads it (`as_rules_read`), and a view that hides the card hides it too (R97).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        via: Option<KeywordKind>,
    },
    /// R5045000: a damage pool (`StaticFlags.damage_pool`, R3550004) nullified `amount` of a hit on
    /// `target_id` at §4.4 step 3b — `instance_id` is the card whose pool took it, S+ #42 Force Projector
    /// or S+ #123 Oct, one report per pool card in R68's order, emitted as the hit lands (R4022000)
    /// whether the pool took it whole or only part. A report nothing answers: it takes no number in
    /// R68's order and moves no hash. `source_id`, `target_id` and `combat` are `damage`'s, redacted as
    /// `damage`'s are (R97); the pool card is on the field face up, public.
    DamageNullified {
        instance_id: String,
        source_id: Option<String>,
        target_id: String,
        amount: i32,
        combat: bool,
    },
    /// R3857000: `player`'s hero gained `amount` Armor it keeps (`effects::gain_hero_armor`); `armor` is
    /// its Armor after, as the view's badge reads it (`damage::hero_armor_of`, §10.8). A report nothing
    /// answers: it takes no number in R68's order. Public: a player and two numbers.
    ArmorGained {
        player: PlayerId,
        amount: i32,
        armor: i32,
    },
    /// R5183000: a hit that `player`'s hero's Armor took something off (§4.4 step 2) wore 1 off the
    /// Armor the hero holds itself (`damage::wear_hero_armor`); `armor` is its Armor after, as the view's
    /// badge reads it (`damage::hero_armor_of`, §10.8). A report nothing answers: it takes no number in
    /// R68's order. Public: a player and a number.
    ArmorWorn {
        player: PlayerId,
        armor: i32,
    },
    /// R3925000, §10.3: the interaction `player` began reached `RESOLUTION_EVENT_CAP` events, so its
    /// resolution loop stopped: the rest was dropped and card text is off until the next interaction
    /// (`loop_cap.rs`). A report nothing answers. Public: a seat.
    LoopCapped {
        player: PlayerId,
    },
    // -------------------------------------------------------------------------------------------
    // Patch v0.3.X (docs/meditative-set.md M5, MB10's ME-JADE). Its BUILD M5-T4 row, `ANIMATIONS`
    // and `SOUND_CUES` rows came with it, and `viewFor` sends it to both seats as it is.
    // -------------------------------------------------------------------------------------------
    /// R961: a player's Jade Counter rose to `value` (`effects::jade`). Public: a player and a number.
    JadeChanged {
        player: PlayerId,
        value: i32,
    },
    // -------------------------------------------------------------------------------------------
    // Meditative MB05 (ME-SECRET, R860–R865)
    // -------------------------------------------------------------------------------------------
    /// R860: a secret was kept. Public only that it exists: the player and the id, never the choice.
    SecretChosen {
        player: PlayerId,
        secret_id: String,
    },
    /// R864: a secret was revealed — by its reward resolving, or by a Fortify Mind judged against it.
    /// Public: both players read the choice from here on.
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
    /// R831003: C+ #62 KY's Papaya drew its curve for `player`: the zones it passes through, one per
    /// lane at most, in lane order, before the cards there are destroyed (exiled through v0.4.0f,
    /// R1704000). Public: board positions only.
    CurveDrawn {
        player: PlayerId,
        cells: Vec<ZoneRef>,
    },
    /// R3554005 (S+ #109 Lancer, #126 Vela, #127 Corvus): the line was drawn for `player`: the
    /// source's zone first, then the lattice cells to the tile. Public: board positions only.
    LineDrawn {
        player: PlayerId,
        cells: Vec<ZoneRef>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        laser: Option<bool>,
    },
    /// R1183002 (Meditative+ #18 Cognitive Offloading): the engine plays the rest of `player`'s
    /// turn `turn` (the autopilot); the actions it takes follow as their own events. Public: a player
    /// and a number.
    AutopilotEngaged {
        player: PlayerId,
        turn: i32,
    },
    /// R1839002 (Stinkyscape's Dormant, §6.1): `player`'s Dormant card awakened — its countdown ran
    /// out at the start of their turn, or an effect awakened it — and is a Unit for every rule from now
    /// on; its own "When this awakens" answers this (§6.2). Public: the card was face-up on the field.
    Awakened {
        player: PlayerId,
        instance_id: String,
        def_id: String,
    },
    /// R3536000, R3536005: `player`'s card evolved — its `evolved` mark landed — and its Evolve text
    /// runs next (inline, or queued behind extra runs). Public: the card was acting on the field or
    /// lying in a graveyard its viewer may read.
    Evolved {
        player: PlayerId,
        instance_id: String,
        def_id: String,
    },
    /// R1838000, R1838001: `player` Traded a Tradable card from their hand. Public, and it names no
    /// card: the card going into the deck is the `shuffledIn` after it and the card coming out the
    /// `drawn` after that, each hidden per zone (R97), so the other player learns that a card was
    /// traded and not which.
    Traded {
        player: PlayerId,
    },
    // -------------------------------------------------------------------------------------------
    // Stinkyscape's Credits (#1840, `resources`) and its Marketplace (#1853, `marketplace`). Their
    // BUILD M5-T4 rows, `ANIMATIONS` and `SOUND_CUES` rows came with them. A Resource is a hand card
    // since #2250 (R2250000), so its gains, sales and discards are a hand's events.
    // -------------------------------------------------------------------------------------------
    /// R1840005: `player`'s Credits are now `value`. Public: a player and a number.
    MarketCreditsChanged {
        player: PlayerId,
        value: i32,
    },
    /// R1853003: `player` bought a fresh card at the Marketplace for `credits` Credits; it reaches
    /// their hand (`addedToHand`) next. It names the card
    /// as `addedToHand` does, so a view hides the card where the viewer may not read it, its face with
    /// it (R97). The price is public, as Credits are.
    MarketBought {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        /// Set when the card bought is Radiant (a Radiant lot, R1853001). It is the card's, so a view
        /// that hides the card hides this too (R97). Only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
        credits: i32,
    },
    /// R1853003, R1861000: `player` sold a card that sells from the hand at the Marketplace for
    /// `credits` Credits, and it ceased to exist; the `marketCreditsChanged` after it says the new
    /// count. Public, as a discarded card is. Nothing emits it since issue #4410 (R4410000).
    MarketSold {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        /// Set when the card sold is Radiant. Only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
        credits: i32,
    },
    /// R1852000 (Stinkyscape's Starship, §6.1 Starship Piece): `player`'s Starship Piece `piece_id`
    /// (of `def_id`) died, and a copy of it fused into their Dormant Starship `instance_id`, which now
    /// holds `pieces` pieces (after the `fused` the Fuse itself reports). Public, each card judged by
    /// where it is now (R97): `piece_id` and `def_id` go once the piece is where the viewer may not read
    /// it, `instance_id` once the Starship is.
    StarshipFused {
        player: PlayerId,
        instance_id: String,
        piece_id: String,
        def_id: String,
        pieces: u32,
    },
    /// R1852003 (§6.3 Launch): `player` launched their Starship `instance_id` — the Dormant Starship
    /// awakened — which took the Starship keyword and the name `name`; `pieces` are the definitions of
    /// the pieces it holds, oldest first. Its fused Cries fire next, then its fused "When launched",
    /// which answer this (§6.2). Public, the Starship judged by where it is now (R97).
    StarshipLaunched {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        name: String,
        pieces: Vec<String>,
    },
    // -------------------------------------------------------------------------------------------
    // Issue #1843: two new endings, voted out and fled (R1843000–R1843005)
    // -------------------------------------------------------------------------------------------
    /// R1843000: a card voted to remove `player` from the game (`effects::vote_out`): the tally's
    /// `votes` this turn now and the `needed` that removes them (`VOTE_TALLY_SIZE`). A vote that adds
    /// nothing (its card's definition already voted against them this turn) has no event. The card is
    /// named as the card itself is (R97).
    VoteCast {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        votes: i32,
        needed: i32,
    },
    /// R1843000: `player`'s tally was full at the state check's game-end point, so they are removed
    /// from the game: the cards that agreed, in the order they voted, just before the `gameOver` it
    /// brings. Each card is named as the card itself is (R97).
    VotedOut {
        player: PlayerId,
        ballots: Vec<Ballot>,
    },
    /// R1843002: `player` escaped the universe at the state check's game-end point (`effects::flee`),
    /// leaving the other player a draw or a loss, just before the `gameOver` it brings. Public: a
    /// player and a choice.
    Fled {
        player: PlayerId,
        opponent: FleeOpponent,
    },
    /// R1847001: `player` traveled to `node` (1 to `STARSCAPE_EDGE_TRAVELS`) of their starscape map,
    /// which gives `reward`. Public: a player, a number and a reward.
    StarscapeTravelled {
        player: PlayerId,
        node: i32,
        reward: StarscapeReward,
    },
    /// R1850003: the permanent `instance_id` (of `player`'s field) is held beneath the card
    /// `holder_id` until that card leaves the field — off the field, in no pile, and back as a summon.
    /// Only a face-up card is held, so both read it as it happens; a view judges the card and its
    /// holder by where each is now, as `exiled` is (R97).
    Held {
        player: PlayerId,
        instance_id: String,
        def_id: String,
        holder_id: String,
    },
    // -------------------------------------------------------------------------------------------
    // Issue #1855: Anomalies, the board swap (R1855000–R1855003)
    // -------------------------------------------------------------------------------------------
    /// R1855000: `player`'s board is replaced by a preset (`effects::replace_board`): the `exiled`
    /// events after it are their cards going and the `summoned` ones the preset's coming. Public: a
    /// player alone.
    BoardReplaced {
        player: PlayerId,
        /// R3337000: the code of the Stinkyscape Anomaly laid (`"WH"`, `"BF"`, …), set by Anomaly
        /// Found! and Call to Chaos (Scape Edition); absent for any other replacement and in older
        /// logs. Public, as the laid board is.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        anomaly: Option<String>,
    },
    // -------------------------------------------------------------------------------------------
    // Issue #2652: coin flips and die rolls (R2652000, R2652001)
    // -------------------------------------------------------------------------------------------
    /// R2652001: the card `instance_id` (`""` once it is gone, `def_id` still naming it) of `player`
    /// flipped coins or rolled dice of `sides` faces, every one of a verb call or a hook in one batch,
    /// in draw order. A report nothing answers: it takes no number in R68's order. R2652000: one its
    /// card made face-down in a backrow reaches its controller alone, unless that trap's `trapFired`
    /// follows in the same action; otherwise it reaches both, its card named as the card itself is
    /// (R97). `faceDown`: only ever `Some(true)`, the card was face-down as it rolled; engine
    /// bookkeeping no view forwards.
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
        /// R4707000: the faces the card checks its dice for, when it branches on them (Dice of Doom's 67).
        /// The game record's: no view forwards it, and the trigger loop never holds a `rolled`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        hit: Option<RollHit>,
    },
    // -------------------------------------------------------------------------------------------
    // Issue #2783: the event stream says why (R2783000, R2783001)
    // -------------------------------------------------------------------------------------------
    /// R2783000: the card `source_id` (of `def_id`; for a hook that runs with no card, R127, the card it
    /// belongs to, R3182000, and `""` only where no card holds it) begins to resolve its `hook` for
    /// `controller`, just before the hook's effects, a hook that
    /// fizzles included; a continuation after a prompt has none. A marker nothing answers: it takes no
    /// number in R68's order and moves no hash. One whose card a seat could not read where it stood as
    /// the hook began never reaches that seat; otherwise its card is named as the card itself is (R97).
    HookResolving {
        source_id: String,
        def_id: String,
        controller: PlayerId,
        hook: HookKind,
        /// R2783000, R177: the seats that could not read the card where it stood as the hook began.
        /// Engine bookkeeping: the view uses it and never forwards it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        hidden_from: Option<Vec<PlayerId>>,
    },
}

/// serde's `skip_serializing_if` for a number left off the wire at 0 (D14: `damage.absorbed`).
fn is_zero(value: &i32) -> bool {
    *value == 0
}

/// B3.4, R386: what one Degrade or Upgrade application changed. `cost` is a `costMod` step; `stats`
/// the attack and health it moved (negative for a Degrade); `keyword` one keyword added or removed;
/// `x` a numbered keyword's or an X's step (`key` names it: "Armor", "Echo", "Activate", "X", …);
/// `number` a declared number's step (`key` is the catalog `params` key); `plague` the Plague Counters
/// placed on the card (+) or removed from it (−), R1748002. `delta` is how far the value moved. `none`
/// is R440's cue on a card someone may not read that nothing could change (Immutable, or no change
/// applies), so the events over a hidden pile number the applications, never the changes.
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
        /// R1160 (Meditative #84 Volatility, ME-TUNEMULT): the other keywords one multiplied
        /// application moved. Never `Some(empty)`, so shipped games hash as before (D14).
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

/// Every type in the union, for the animation-table test (BUILD M5-T4). In Rust the union and this
/// list cannot drift apart: `GameEvent::event_type` is an exhaustive match.
pub const GAME_EVENT_TYPES: &[GameEventType] = GameEventType::ALL;

impl GameEvent {
    /// The event as the rules read it, which is how the trigger loop holds it in `state.dispatch` and
    /// hands it to the traps, the triggers and the quests. R1360: a `damage` without its `absorbed`,
    /// which reports what Armor took to the client (§10.10, §10.11) and which no rule reads. R1361: a
    /// `damageAbsorbed` as the hit of 0 it is to the rules (R63), which nothing answers — R240's report
    /// of an absorbed fatigue draw, the one that reaches the loop (R1362). R1366: a `controlChanged`
    /// without its `how`, likewise the client's. R1088: a `summoned` without its `sourceId`, the card
    /// whose effect summoned it, which no rule reads. R2089000: an `addedToHand`, a `shuffledIn`, a
    /// `summoned` and a `transformed` without their `creator`, the game record's (§9.11), and R4672000: a
    /// `cardPlayed` without its `modes`, the record's too, as R4707000's `chaosRolled` is without its
    /// `indices` and `tableSize`. So the state a
    /// game passes through, a frontier paused on a prompt or left by a game's end included, hashes as it
    /// did before any of them existed (D14), and a recorded game's replay keeps its final hash (R768).
    /// R2783001: a `damage`, a `damageAbsorbed`, a `healed`, a `destroyed` and a `summoned` without their
    /// `via`, the client's cue (the `hookResolving` marker never reaches the loop at all, R2783000).
    /// R4395001: a `destroyed` without its `animated`, which only a script reading the action's own
    /// `events` consults, so no state hash moves for it either. R4423000: a `destroyed` keeps its
    /// `diedAs`, which the rules read. R5355000: a `burned` without its `radiant`, the board's.
    /// Every other event is itself.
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
            // R2783001: `via` is the client's, so the rules drop it.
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
            // R2089000: `creator` is the game record's, so the rules drop it too.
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
            // R1088: `sourceId` is the client's, like `how` above, so the rules drop it, and R2089000's
            // `creator` and R2783001's `via` with it.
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
                // R5237005: the hand place is read by the rules (`query::played_leftmost`), so it stays.
                from_hand: *from_hand,
            },
            // R4707000: a roll's places in its table are the game record's, as `modes` is.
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
            // R5355000: a burned card's `radiant` is the board's "Hand full" notice's, which no rule reads.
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
    /// MD-D26: what the spent mana paid for — a play's price or an activation's price.
    pub enum ManaSpentFor {
        Play = "play",
        Activate = "activate",
    }
}

string_union! {
    /// R316: what became of a card R80's full library refused (`libraryOverflow.outcome`).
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
        /// R679: a Glitch voided the match — no winner, no result, no record (§2.5).
        Voided = "voided",
        /// R850 (Meditative #8, #20): a player holding an alternative win won.
        AltWin = "alt-win",
        /// R850 (Meditative #8): an effect won the game for a player outright.
        WonByEffect = "won-by-effect",
        /// R1843000 (Stinkyscape #18's Brains): a player's vote tally filled, so they were removed
        /// from the game, a loss for them and a win for the other player.
        VotedOut = "voted-out",
        /// R1843001: both players' tallies filled at the same check, a draw.
        BothVotedOut = "both-voted-out",
        /// R1843002 (Stinkyscape #148.1 Edge of the Universe): a player fled, a win for them and a
        /// draw for the other player (R1843004); two fleers at once draw.
        Fled = "fled",
        /// R1843002: a player fled and chose a loss for the other player (the card's Radiant face).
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
        // Meditative added ten to the 66: `translated` (R1301), `discardPrevented` (R800), `emoted`
        // (R1127), `fengShui` (R983), `jadeChanged` (R961), the three secret events (R860, R864),
        // `deradianted` (R1102) and `manaSpent` (R1109); and #831's patch one more, `curveDrawn`
        // (R831003); and Meditative+ #18 one,
        // `autopilotEngaged` (R1183002); and Stinkyscape's two, `awakened` (R1839002) and `traded`
        // (R1838001); its Credits' `marketCreditsChanged` (R1840005), the Resource tray's three
        // events gone with it (R2250000); the
        // Starship's two, `starshipFused` (R1852000) and `starshipLaunched` (R1852003); #1843's
        // three, `voteCast`, `votedOut` and `fled` (R1843000, R1843002); the starscape map one,
        // `starscapeTravelled` (R1847001); #1850's one, `held` (R1850003); the Marketplace's two,
        // `marketBought` and `marketSold` (R1853003); and #1855's `boardReplaced` (R1855000); and
        // #2652's `rolled` (R2652001); and #2783's `hookResolving` (R2783000); and Stinkyscape+'s
        // `evolved` (R3536005); and E7's `lineDrawn` (R3554005); and #3857's `armorGained` (R3857000);
        // and #3925's `loopCapped` (R3925000); and #5045's `damageNullified` (R5045000); and #5183's
        // `armorWorn` (R5183000).
        assert_eq!(GAME_EVENT_TYPES.len(), 99);
    }

    /// R1360, D14: `absorbed` is on the wire only when Armor took part of the hit, so a hit it had no
    /// part in reads exactly as before (the test above), and a line without it reads back as 0.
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
        // Appended to the list (later sets append after it: M #39's `jadeChanged`, R961, and MB05's
        // secret events, R860–R865).
        assert!(GAME_EVENT_TYPES.contains(&GameEventType::DamageAbsorbed));
    }

    /// R5045000: a pool's soak names the pool card, the hit's source and target, the amount and
    /// whether it was combat's, and the rules read it as it is.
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

    /// R3857000: a kept Armor gain names its player, the amount and the hero's Armor after, and the
    /// rules read it as it is.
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

    /// R5183000: a wear of a hero's Armor names its player and the hero's Armor after, and the rules
    /// read it as it is.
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

    /// R3925000: the loop cap's report names the seat whose interaction it stopped, and the rules read
    /// it as it is.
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

    /// R2783000: the marker names its card, its definition, who runs the hook and which hook; the seats
    /// it is hidden from ride along only when there are any, for the view to use.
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
            names[..6],
            ["cry", "death", "startOfTurn", "endOfTurn", "whenever", "activate"]
        );
    }

    /// R5189000: each hook the ruling marks is named as its `Script` hook is, after R2783000's six, so
    /// the client keys its sounds on the hook's own name.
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

    /// R2783001: `via` is on the wire only when set, so an event no keyword caused reads as it did, and
    /// the rules hold every event that carries one without it.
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

    /// R4423000: a `destroyed` names what its card died as only when it is not the printed type, so an
    /// ordinary death's JSON is what it was; the rules keep it.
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

    /// R4707000: a `chaosRolled` carries its roll's places in its table and the table's size for the game
    /// record, on the wire only when set, and the rules hold it without them, so no state hash moves; a
    /// `rolled` carries the faces its card checks for likewise.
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
