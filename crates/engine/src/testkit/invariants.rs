//! Fuzz-level invariants: zones, summoning sickness, exertion, game over, hidden information, owed work (SPEC
//! §3, §4.1, §4.2, §9.3, §10.3, §10.8, R11, R49, R53, R83, R113, R171, R636;
//! https://github.com/Jlore-Studios/JackiOh/blob/ed35dcedf54153a081e84ed58e126bc6d7c44a4d/docs/polish/4-edge-cases.md
//! "Fuzz invariants"). `cargo jackioh fuzz` runs one monitor per game (SURFACE §8, §12), `fuzz --duos` one
//! per duel through `DuosInvariantMonitor` (§13.4, §13.6); the edge-case hunters reuse it.
//!
//! An oracle, not the fix restated: it reads `summonedTurn` only to settle what its shadow can bound. The
//! shadow is built from events and Stack piles alone: `turn`; `entered` and `stint` (latest entry turn and
//! count: plays, summons, control changes, `animated` (R383, R1062), a `transformed` to a new instance, a
//! Stack pile uncovering (R1829000, R212); `fused` keeps the entry, R77); `lastAttack` (declared, not forced,
//! R1202); `readied` (R424, Classic+ #73.1, R42); `kill_credits` (B5 E35, R1869002); `lastSwitch` (chosen and
//! confirmed, R20). `chosenExertion` snapshots the chosen attacker or switcher and its layered Deft before
//! reduction, as combat may remove it first.
//!
//! The checks (a message leads with its id and SPEC reference, so `signatureOf` groups one bug):
//!   I1 no sick attack is offered or chosen (§4.1, §6.1, R83, R171).
//!   I2 one declared attack per stint per turn, two with Windfury (R636), each held to the allowance the
//!      engine recorded as it judged it (R5646000); forced attacks are never extra (R53, R7167000).
//!   I3 every card on the field arrived by an event (§10.3).
//!   I4 `summonedTurn` and a spent exertion match the shadow's stint (R171, R424, R1839002, R1869002).
//!   I5 nothing happens after the game is over (§2.5, R216).
//!   I6 no seat is sent a card it may not read (§9.1, §10.8, R97, R177, R8688000, R8688001), judged off the
//!      zones, not `view_for` (R763, R764; Glitch resets, R676, R678); the AI's concealed copy blanks exactly
//!      the hand and backrow cards the hidden set hides (R222, R686, R4592003, R1714000:
//!      `concealed_copy_findings`).
//!   I7 no orphaned work (§9.3, §10.3, R113): `work` is empty in a live game with no prompt open (§10.6,
//!      R265).
//!   I8 every attack, switch, activation, play, Trade, Disenchant, shop buy and sale `reduce` accepts is
//!      listed (§4.1, §4.2, §6.3, §9.1, §10.2, §10.5; R1838000, R1853003, R7760020); in Duos, the `Duel`
//!      bodies `duos_reduce` accepts are held to the seat's `duos_legal_actions`
//!      (`DuosInvariantMonitor::unlisted`, §13.3). Not probed: R345, R923000, R79, a well-formed `answer`
//!      (R90); a target under a Mayor (R1200).
//!   I9 the wire tells the truth (§10.3, §10.10): `turnEnded` (§2.2), `fatigue` as `FATIGUE_DAMAGE(count)`
//!      (§2.4, R3, R315), the last `manaChanged` (§2.3), and every 1v1 hero health move (R2201000); a
//!      `cardAnnounced` zone is its `summoned` zone (§10.5 step 4, R227), from events alone, carried across a
//!      prompt. Lawful: a hand-over to the other seat (R360), a Counter or steal, and any event between that
//!      may change the open zones (`announce_window_opens_zones`, R64).
//!   I10 no prompt open for a player who is not the active player (§10.6, R1279000, R5710000).
//!   I11 no Unit token, by definition, in a graveyard, exile pile or `held` (§3, §3.2, R11).
//!   I12 a chosen switch and a declared attack share no turn and stint without layered Deft (R49), nor two
//!      switches; effects (R20) spend nothing, Windfury's first attack spends the switch (R636), a forced one
//!      its attack (R7167000).
//!   I13 a card a seat may play with no listed play carries `playReason`, and only then (§10.8, R979000,
//!      R1571000, R2975000); not for a tutorial seat (R2533000).
//!   I14 every action `legal_actions` lists, `reduce` accepts (§10.2), I8's converse: up to `I14_ACTION_CAP`
//!      per seat, on a copy, held to the stateless invariants (I5, I7, I10, I11, I16, I17, I24, I35, I36) and to I19,
//!      I21, I22, I23 and the I29 step, plus, on every `I14_LISTING_STRIDE`-th sampled branch, the result's
//!      own listing (I13, I15, I25, I27 and the I29 and I32 listing halves) and I34. At setup and every
//!      `I14_GATE_STRIDE`-th state; in Duos on every seat's `duos_legal_actions` through `duos_reduce`, each
//!      duel a branch changes held so, and the pools (§13.4, R7358000).
//!   I15 each Activate ability a seat may see is `usable` exactly when listed, else carries `reason` (§10.8,
//!      R384, R3061000).
//!   I16 every card's record agrees with its pile (§3.2, R78, R766): `zone`, `owner` and `controller` (R747,
//!      R2618000, R73, R12), and off the field no state R78's reset clears (bar a waiting play's choices,
//!      R226) nor, in a graveyard or exile, R766's price; each card in a hand's `revealedHandCards` sits in
//!      that hand (R5865300, R7599000).
//!   I17 the state check ran (§4.5): no field unit at layered health 0 or less unless Indestructible with max
//!      health above 0 (R69) or Dormant (R3539003), none in Defense that may not be (§4.5 step 1: R2179000,
//!      R2657000, R3543002, R1849006), no losable hero (R2201000) at 0 or less (Duos: its pool, §13.4); mana
//!      and `damage` 0 or more (§2.3), with no mana ceiling (R7372001), each `damage` event above 0 (R63,
//!      R1361, R1362).
//!   I18 every plain attack does what its seat's forecast said (R3100000, R4111000; R4290000, R5453000,
//!      R5238001), bar what `foreseeable_attack` and `plain_combat` exclude (a Prime's joiners among them,
//!      R5344005). Each Duos duel is held to its state's full forecast, never the partial one `duos_view_for`
//!      shows.
//!   I19 nothing reaches a Dormant card before it wakes (§6.1 Dormant, §3.2, R1839000; R1839001, R1839002),
//!      each event's card read off `seams`' run record (R5432000, R5500000); lawful: R1852000, R3539004,
//!      R3539002, R3554002, R3567000, R4454000, R4454002, R5359001, R5575003, R5575002, R4454001, R7905000
//!      (`slumber_reach_findings`). I14's branches and each Duos duel run it.
//!   I20 stored damage is what its events say (§4.4, §10.3, R78). Played path only; each Duos duel runs it.
//!   I21 no Spell changes a Unit Immune to Spells on the field (§6.1, R4453000), its pusher read off the run
//!      record (R5432000); a face-down card runs as a Trap (M #99's row, R3806000, R4599002); lawful:
//!      R4508001, R5359001, R4508004, R4599010, R4599014, R4508003; released: R4604005, R4599015, R4604012,
//!      R5575004 (`immune_reach_findings`). Never reads `restrictions::unaffected_by`; I14's branches and
//!      each Duos duel run it.
//!   I22 every `target` pick is one its source may aim at (§10.5 step 1, R450): no Dormant card (R1839000),
//!      no face-up Evasive one from a Spell or Field Spell (R781001, R4353002), no face-up card Immune to
//!      Spells from a Spell (R450), none across the slash from its source but a play's (R3554003, via
//!      `geometry::reaches`); never via `restrictions` or `targeting`. Random draws (R452, R1200) are judged
//!      on their state; an effect's random pick is no targeting (R4353002). Each Duos duel runs it, and each
//!      I14 branch: its draws, the `target` prompt it leaves open and, in 1v1, its sampled listing.
//!   I23 nothing changes an Immutable card's text (§6.1 Immutable, §6.3, R23, R386, R4353000, R4609000): no
//!      `transformed`, `degraded`, `upgraded`, `fused` onto it or silent change (R1185002), and no grant of
//!      another card's ability (R5653000), keyword or stored buff (R5113000, R6620000); lawful: R4609001,
//!      R4353003, R4609002, R4609003, R6620001, R7767009 (`immutable_text_findings`); Radiant is never read
//!      (R23). Never via `layers::is_immutable` or `restrictions`; I14's branches and each Duos duel run it.
//!   I24 an option captioned as a lane or zone has a place (R5718000, `prompt_place_findings`).
//!   I25 no listed play fills a zone in an open Black Hole's lane (R3554000, `hole_play_findings`).
//!   I26 a settled board holds no live card in an open Black Hole's lane, either row, either seat, a GIGA met
//!      once: only a pile holding a Dormant card, under a hole that does not swallow them, stands there
//!      (R3554000, R4524000, R7905000, `hole_standing_findings`).
//!   I27 no listed play fills a zone in the slashed void lane (R3554002, `void_play_findings`).
//!   I28 a settled board holds no card in the slashed void lane, even a Dormant one (R3554002,
//!      `void_standing_findings`).
//!   I29 a card lying on a unit zone, no Unit, is no attacker or target, takes no combat damage and switches
//!      no position (R4665000, §3.2: `lying_step_findings`, `lying_listing_findings`); I14's branches and
//!      each Duos duel run the step.
//!   I30 no settled card's keywords carry both Lucky and Unlucky (R6554000).
//!   I31 every discarded Cast on Discard owes its free cast, and no unowed one appears (§6.2, R5865010,
//!      R3920001, R459, R2533000, R452, R11, R7767003, `discard_cast_step`).
//!   I32 every hand card's Mighty progress is its stay's feeds (§6.3, R5865401, R5865402, R7759000):
//!      `heroic.unlucky` its holder's `unlucky` cues, `spelled` whether a counting play's words spelled its
//!      letters (`spelledPlays` how many did, for terms that count them, R10742002), since it entered that hand (a leave or a change of holder ends the stay, R1140; a countered
//!      play and a cast feed nothing, R70, R448; an opponent's play feeds an `eitherPlayer` face only
//!      face-up), and no listed play offers a Mighty that progress keeps shut. Played path and each Duos
//!      duel; the listing half also on I14's sampled branches.
//!   I33 an option captioned with a card's name is drawn as a card: the chooser's view names it (`defId`), so
//!      no card choice reaches the client as a word (R8688000, R8688001, `card_option_findings`).
//!   I34 every event of a recorded step has a cause (R8517000, `cause_findings`): one per event, each parent
//!      before its child, each depth its parent's plus one (0 at a root), each source the card whose span the
//!      run record puts it in (R5432000), none in a game step's but (R8519005) a Destroy's `destroyed`, the
//!      marking card's, and a forced attack's `attackDeclared`, the forcing card's; a span with no instance
//!      is not judged. Played path, each Duos duel and I14's sampled branches (`I14_LISTING_STRIDE`); a duel
//!      whose step is not one `applied` entry (a pass, a round's end) goes unjudged.
//!   I35 a Two-Man pair keeps its shape (R10343020, R10343021, R10343023, `pair_shape_findings`): no rear
//!      without a front, atop its pile or of several zones, and its hits go to its front, or to no one behind a
//!      Field Spell. A covered pair is lawful.
//!   I36 every shop pile still holds its dealt copies minus its bought and taken ones (§19.3, R10743000,
//!      `jlards_pile_findings`): no pile below none, none with no dealt count. The played path and I14's
//!      branches run it.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};

use indexmap::{IndexMap, IndexSet};
use serde_json::{Map, Value};

use crate::combat::{HERO_TARGET_PREFIX, hero_seat_of};
use crate::config::{BACKROW_ZONES, FATIGUE_DAMAGE, MIN_CHOSEN_X, MIN_PLAGUE_PAYMENT, UNIT_ZONES};
use crate::damage::DamageTarget;
use crate::duos::{DuosReduceResult, DuosState, duos_legal_actions, duos_view_of};
use crate::heroic;
use crate::layers::AuraTable;
use crate::play_choices::PlayAction;
use crate::play_steps::{self, PlaySource};
use crate::prompts::prompt_owner_of;
use crate::reduce::ReduceResult;
use crate::state::{
    CardInstance, GameState, Grant, PendingChoice, TimedBuff, TurnAttack, TurnBuff, find_instance,
};
use crate::subsystems::activate::ActivateAction;
use crate::testkit::played_attack::PlayedAttack;
use crate::testkit::seams::{GameStep, RunCard, RunLog, RunRecord, SpanBy, TargetDraw, TargetDrawBy};
use crate::wire::{
    Action, ActionBody, ActivationView, AttackHealth, BackrowView, CardType, CardView, DUOS_DUELS,
    DUOS_SEATS, DuosAction, DuosActionBody, DuosEvent, DuosSeat, DuosView, Enchantment, FaceKind, GameEvent,
    GameOverReason, GameResult, HandView, Keyword, KeywordKind, PLAYER_IDS, PerPlayer, Phase, PlagueSpend,
    PlayerId, PlayerView, Position, PromptKind, RedirectWhat, RevealAt, Row, Selection, SwapWhat, Team,
    Tuning, TuningChange, Zone, ZoneChoice, ZoneName, has_keyword, opponent_of,
};
use crate::zones::{BOTH_ROWS, ZoneSlot};

/// I6 in the 1,000-seed gate: every this-many-th state plus setup's and the last (a 25% time budget); the
/// daily sweeps check all. The AI's concealed copy (R222) rides it at no measured cost (#7583).
pub const I6_GATE_STRIDE: usize = 5;

/// I8 in the 1,000-seed waves, Duos included: every this-many-th state (#1192); the daily sweeps check all.
/// On every state `fuzz` takes three times as long, at this stride about 1% longer.
pub const I8_GATE_STRIDE: usize = 100;

/// I14 in every wave and the tools' tests: every this-many-th state, setup's always (#3062). On every state
/// uncapped `fuzz` takes four times as long, at this stride and cap about 13% longer.
pub const I14_GATE_STRIDE: usize = 20;

/// I14's cap per seat and state (a mulligan lists up to `MAX_MULLIGAN_SUBSETS`, a play
/// `MAX_CHOICE_COMBINATIONS`).
pub const I14_ACTION_CAP: usize = 32;

/// `branch_listing_findings` and `cause_findings` (I34) run on every this-many-th sampled branch from index
/// 0, per seat and state, in the order `sampled` returns them (a listing of `I14_ACTION_CAP` actions or fewer
/// keeps `legal_actions`' order: plays card by card, then attacks, switches, activations). The others get
/// only the step checks, so a hole, void, lying card, shut Mighty or lost cause that only a skipped branch
/// holds goes unjudged on that state, though later sampled states cover other positions. On every branch the
/// listing took `fuzz` 21-28% longer, past the daily job's limit in `super.yml`.
pub const I14_LISTING_STRIDE: usize = 4;

/// The nonce of I14's actions (the copy holds no history, as I8's).
pub const I14_NONCE: &str = "i14-probe";

/// The nonce of I8's actions: its history-less copy could replay none (§9.3).
pub const I8_NONCE: &str = "i8-probe";

/// What one seat may not read: instance ids, and definitions naming a card only it hides.
struct HiddenSet {
    /// Instance id -> where the card sits, for the message.
    ids: IndexMap<String, String>,
    /// Definition id -> where a hidden card of it sits; none a readable card carries.
    defs: IndexMap<String, String>,
    /// Face-down traps' ids: R177 lets `legal_actions` offer one as a bare target.
    bare: IndexSet<String>,
    /// The bare ids the viewer's prompt offers: R177 lets each be only a bare option's `instanceId`.
    offered_bare: IndexSet<String>,
}

/// R33, R686: another seat's armed Trap or Field Trap, not flipped (`faceUp`) and not revealed (R638).
fn face_down_to(state: &GameState, card: &CardInstance, viewer: PlayerId) -> bool {
    if card.controller == viewer || card.face_up == Some(true) || card.revealed == Some(true) {
        return false;
    }
    let type_ = crate::faces::card_type_of(state, card);
    crate::catalog::TRAP_TYPES.contains(&type_)
}

/// R448: a card the other seat is setting face-down waits in `resolving`.
fn set_face_down_by(state: &GameState, card: &CardInstance, viewer: PlayerId) -> bool {
    match crate::announce::announce_of(state, &card.id) {
        Some(record) => record.face_down == Some(true) && record.player != viewer,
        None => false,
    }
}

/// A mulligan return in the owed work item, read defensively off the JSON.
struct Returned {
    id: String,
    def_id: String,
    owner: Option<PlayerId>,
}

/// R224: cards a mulligan returned, awaiting their shuffle-back in no pile.
fn awaiting_shuffle(state: &GameState) -> Vec<Returned> {
    let waiting: IndexSet<String> = crate::setup::returned_awaiting_shuffle(state)
        .into_iter()
        .collect();
    let mut out: Vec<Returned> = Vec::new();
    for item in &state.work {
        let returned = item
            .resume
            .data
            .get("owed")
            .and_then(Value::as_object)
            .and_then(|owed| owed.get("returned"))
            .and_then(Value::as_array);
        for card in returned.into_iter().flatten() {
            let Some(id) = card.get("id").and_then(Value::as_str) else {
                continue;
            };
            if !waiting.contains(id) {
                continue;
            }
            out.push(Returned {
                id: id.to_string(),
                def_id: card
                    .get("defId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                owner: card
                    .get("owner")
                    .and_then(Value::as_str)
                    .and_then(|owner| PLAYER_IDS.into_iter().find(|player| player.as_str() == owner)),
            });
        }
    }
    out
}

/// Every card in every pile (`find_instance`'s) and beneath a holder (R1850003).
fn cards_of(state: &GameState) -> Vec<&CardInstance> {
    let mut out: Vec<&CardInstance> = crate::state::every_instance(state).collect();
    // R1850003: held beneath another, face-up when taken (`effects::hold`).
    out.extend(state.held.iter().flatten().map(|entry| &entry.card));
    out
}

/// For one viewer, the log's word on cards that took a new id or ceased to exist.
struct Lineage {
    /// Each vanished id's successor: R227's `formerId`, §6.3's `transformed`, R77's `fused`, R316's `copyOf`.
    next: IndexMap<String, String>,
    /// R177: ids that ceased to exist unread by this viewer (`transformed.hiddenFrom`).
    unread: IndexSet<String>,
    /// R316: ids a full library refused, copying nothing (`notCreated`): open to both seats.
    never_made: IndexSet<String>,
    /// Each id, and the definitions the engine's events pair with it.
    ties: IndexMap<String, IndexSet<String>>,
    /// R11, R97: the definition each id last left a zone as (`LEAVING_EVENTS`) or was last fused into, as a
    /// token's exit may have no event (R9157001); surer than all it wore (R77, R419).
    gone_as: IndexMap<String, String>,
    /// R1074000: in a duel, each id last seen in a hand, with its player; one now in no pile was passed
    /// (B20).
    in_hand: IndexMap<String, PlayerId>,
    /// R1853003, R1861000: each id a public `marketSold` names, read by both seats.
    sold: IndexSet<String>,
    /// R9131026: ids that last acted face-up on the field, not in a hand or library since.
    acted: IndexSet<String>,
}

/// An event's id field; R127: a graveyard Cry's `chaosRolled` has an empty one (R436).
fn card_id(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str).filter(|id| !id.is_empty())
}

fn lineage_of(state: &GameState, viewer: PlayerId) -> Lineage {
    let mut next: IndexMap<String, String> = IndexMap::new();
    let mut unread: IndexSet<String> = IndexSet::new();
    let mut never_made: IndexSet<String> = IndexSet::new();
    let mut ties: IndexMap<String, IndexSet<String>> = IndexMap::new();
    let mut gone_as: IndexMap<String, String> = IndexMap::new();
    let mut in_hand: IndexMap<String, PlayerId> = IndexMap::new();
    let mut ceased: IndexSet<String> = IndexSet::new();
    let mut sold: IndexSet<String> = IndexSet::new();
    let mut acted: IndexSet<String> = IndexSet::new();
    let tie =
        |ties: &mut IndexMap<String, IndexSet<String>>, id: Option<&Value>, values: &[Option<&Value>]| {
            let Some(id) = card_id(id) else {
                return;
            };
            let tied = ties.entry(id.to_string()).or_default();
            for def in strings_of(values) {
                tied.insert(def);
            }
        };
    for event in state.applied.iter().flat_map(|entry| entry.events.iter()) {
        let value = serde_json::to_value(event).expect("a GameEvent serializes");
        walk_objects(&value, &mut |object| {
            let id = object.get("instanceId");
            let hidden_to = object.get("hiddenFrom").and_then(Value::as_array);
            let unread_here = hidden_to.is_some_and(|players| {
                players
                    .iter()
                    .any(|player| player.as_str() == Some(viewer.as_str()))
            });
            // A card transformed where the viewer could not read it was never theirs to read (R177).
            tie(
                &mut ties,
                id,
                &[
                    object.get("defId"),
                    if unread_here {
                        None
                    } else {
                        object.get("fromDefId")
                    },
                ],
            );
            tie(&mut ties, object.get("newInstanceId"), &[object.get("toDefId")]);
            tie(&mut ties, object.get("resultInstanceId"), &[object.get("defId")]);
            // R7600000: a play names its Smoothie's Fruits, public while the Smoothie reads.
            if let Some(Value::Array(parts)) = object.get("runs") {
                let parts: Vec<Option<&Value>> = parts.iter().map(|part| part.get("defId")).collect();
                tie(&mut ties, id, &parts);
            }
            // R2783000: a hook's marker names its card by `sourceId`, as it stood when the hook began.
            if object.get("type").and_then(Value::as_str) == Some("hookResolving") && !unread_here {
                tie(&mut ties, object.get("sourceId"), &[object.get("defId")]);
            }
            let Some(id) = card_id(id) else {
                return;
            };
            if let (Some(kind), Some(def)) = (
                object.get("type").and_then(Value::as_str),
                object.get("defId").and_then(Value::as_str),
            ) && LEAVING_EVENTS.contains(&kind)
            {
                gone_as.insert(id.to_string(), def.to_string());
            }
            let former = object.get("formerId").and_then(Value::as_str);
            // R419: Classic+ #35 recreates a transformed card with the old id as `formerId`, so R177's mark
            // and the old id are spent.
            if let Some(former) = former {
                next.insert(former.to_string(), id.to_string());
                unread.shift_remove(former);
            }
            if let Some(copy_of) = object.get("copyOf").and_then(Value::as_str) {
                next.insert(id.to_string(), copy_of.to_string());
            } else if object.get("type").and_then(Value::as_str) == Some("libraryOverflow")
                && object.get("outcome").and_then(Value::as_str) == Some("notCreated")
            {
                never_made.insert(id.to_string());
            }
            let fresh = object.get("newInstanceId").and_then(Value::as_str);
            if object.get("type").and_then(Value::as_str) == Some("transformed")
                && let Some(fresh) = fresh
                && fresh != id
            {
                next.insert(id.to_string(), fresh.to_string());
                if unread_here {
                    unread.insert(id.to_string());
                }
            }
        });
        match event {
            GameEvent::Activated { instance_id, .. } | GameEvent::TrapFired { instance_id, .. } => {
                acted.insert(instance_id.clone());
            }
            GameEvent::Bounced { instance_id, .. }
            | GameEvent::AddedToHand { instance_id, .. }
            | GameEvent::Drawn { instance_id, .. }
            | GameEvent::Stolen { instance_id, .. }
            | GameEvent::ShuffledIn { instance_id, .. } => {
                acted.shift_remove(instance_id);
            }
            _ => {}
        }
        match event {
            // R11: a unit token bounced or stolen ceased to exist, in no later hand.
            GameEvent::Bounced {
                instance_id, def_id, ..
            }
            | GameEvent::Stolen {
                instance_id,
                def_id,
                zone: ZoneName::Field | ZoneName::Resolving,
                ..
            } if is_unit_token_def(state, def_id) => {
                in_hand.shift_remove(instance_id);
                ceased.insert(instance_id.clone());
            }
            GameEvent::Drawn {
                player, instance_id, ..
            }
            | GameEvent::AddedToHand {
                player, instance_id, ..
            }
            | GameEvent::Bounced {
                owner: player,
                instance_id,
                ..
            }
            | GameEvent::Stolen {
                to: player,
                instance_id,
                ..
            } => {
                if !ceased.contains(instance_id) {
                    in_hand.insert(instance_id.clone(), *player);
                }
            }
            // R227: a card set face-down from a hand left it under its `formerId`.
            GameEvent::CardPlayed {
                instance_id,
                former_id,
                ..
            }
            | GameEvent::Summoned {
                instance_id,
                former_id,
                ..
            }
            | GameEvent::ControlChanged {
                instance_id,
                former_id,
                ..
            } => {
                in_hand.shift_remove(instance_id);
                if let Some(former) = former_id {
                    in_hand.shift_remove(former);
                }
            }
            GameEvent::CardAnnounced { instance_id, .. }
            | GameEvent::Discarded { instance_id, .. }
            | GameEvent::Disenchanted { instance_id, .. }
            | GameEvent::Burned { instance_id, .. }
            | GameEvent::ShuffledIn { instance_id, .. }
            | GameEvent::Exiled { instance_id, .. }
            | GameEvent::EnteredGraveyard { instance_id, .. } => {
                in_hand.shift_remove(instance_id);
            }
            GameEvent::MarketSold { instance_id, .. } => {
                in_hand.shift_remove(instance_id);
                sold.insert(instance_id.clone());
            }
            GameEvent::Transformed {
                instance_id,
                new_instance_id,
                ..
            } => {
                if let Some(holder) = in_hand.shift_remove(instance_id) {
                    in_hand.insert(new_instance_id.clone(), holder);
                }
            }
            GameEvent::Fused {
                instance_ids,
                result_instance_id,
                ..
            } => {
                let mut holder = None;
                for id in instance_ids {
                    if let Some(h) = in_hand.shift_remove(id) {
                        holder = Some(h);
                    }
                }
                if let Some(holder) = holder {
                    in_hand.insert(result_instance_id.clone(), holder);
                }
            }
            _ => {}
        }
        if let GameEvent::Fused {
            instance_ids,
            result_instance_id,
            def_id,
        } = event
        {
            gone_as.insert(result_instance_id.clone(), def_id.clone());
            for id in instance_ids {
                if id != result_instance_id {
                    next.insert(id.clone(), result_instance_id.clone());
                }
            }
        }
    }
    // Only a Duos seat passes (B20).
    in_hand.retain(|id, holder| state.players[*holder].duos.is_some() && find_instance(state, id).is_none());
    Lineage {
        next,
        unread,
        never_made,
        ties,
        gone_as,
        in_hand,
        sold,
        acted,
    }
}

/// R11: a unit token ceases to exist when it leaves the field.
fn is_unit_token_def(state: &GameState, def_id: &str) -> bool {
    crate::catalog::find_def(Some(state), def_id).is_some_and(|def| def.token && def.type_ == CardType::Unit)
}

/// I11 (§3, §3.2, R11): no public pile or `held` card is a Unit token.
fn unit_token_pile_findings(state: &GameState) -> Vec<String> {
    let mut found = Vec::new();
    for player in PLAYER_IDS {
        let side = &state.players[player];
        for (location, cards) in [
            ("graveyard", side.graveyard.as_slice()),
            ("exile", side.exile.as_slice()),
        ] {
            for card in cards {
                if is_unit_token_def(state, &card.def_id) {
                    found.push(format!(
                        "I11 unit token in pile: {} ({}) is in {player}'s {location} on turn {} \
                         (§3, §3.2, R11)",
                        card.id, card.def_id, state.turn
                    ));
                }
            }
        }
    }
    for held in state.held.iter().flatten() {
        let card = &held.card;
        if is_unit_token_def(state, &card.def_id) {
            found.push(format!(
                "I11 unit token in pile: {} ({}) is in held beneath {} on turn {} (§3, §3.2, R11)",
                card.id, card.def_id, held.holder_id, state.turn
            ));
        }
    }
    found
}

/// A card in a pile or field slot (I16): the zone it must record, and its holder.
struct Placed<'a> {
    card: &'a CardInstance,
    zone: Zone,
    holder: &'static str,
}

impl Placed<'_> {
    /// For a finding: "p1's graveyard", "p2's unit zone 3".
    fn slot(&self) -> String {
        match self.zone {
            Zone::Field { player, lane, .. } => format!("{player}'s {} {lane}", self.holder),
            _ => format!("{}'s {}", self.zone.player(), self.holder),
        }
    }
}

/// Every card in a pile or field slot; a `held` card is in none (R1850003).
fn placed_cards(state: &GameState) -> Vec<Placed<'_>> {
    let mut out = Vec::new();
    for player in PLAYER_IDS {
        let side = &state.players[player];
        for (zone, holder, pile) in [
            (Zone::Hand { player }, "hand", &side.hand),
            (Zone::Library { player }, "library", &side.library),
            (Zone::Graveyard { player }, "graveyard", &side.graveyard),
            (Zone::Exile { player }, "exile", &side.exile),
            (Zone::Resolving { player }, "resolving", &side.resolving),
        ] {
            out.extend(pile.iter().map(|card| Placed {
                card,
                zone: zone.clone(),
                holder,
            }));
        }
        // Lane N is index N - 1 in all four field slots (§3.2).
        let on_field = |card, row, index: usize, holder| Placed {
            card,
            zone: Zone::Field {
                player,
                row,
                lane: index as i32 + 1,
            },
            holder,
        };
        for (index, pile) in side.units.iter().enumerate() {
            out.extend(
                pile.iter()
                    .flatten()
                    .map(|card| on_field(card, Row::Units, index, "unit zone")),
            );
        }
        for (index, top) in side.backrow.iter().enumerate() {
            out.extend(
                top.iter()
                    .map(|card| on_field(card, Row::Backrow, index, "backrow zone")),
            );
        }
        for (index, beneath) in side.backrow_piles.iter().flatten().enumerate() {
            out.extend(
                beneath
                    .iter()
                    .map(|card| on_field(card, Row::Backrow, index, "backrow pile")),
            );
        }
        for (index, carried) in side.carried.iter().flatten().enumerate() {
            out.extend(
                carried
                    .iter()
                    .map(|card| on_field(card, Row::Backrow, index, "carried unit")),
            );
        }
    }
    out
}

/// A zone as a finding spells it.
fn zone_text(zone: &Zone) -> String {
    match zone {
        Zone::Field { player, row, lane } => format!("{player}'s {row} {lane}"),
        other => format!("{}'s {}", other.player(), other.z()),
    }
}

/// The names among `checks` whose test holds.
fn held_names(checks: &[(bool, &'static str)]) -> Vec<&'static str> {
    checks
        .iter()
        .filter(|(held, _)| *held)
        .map(|(_, name)| *name)
        .collect()
}

/// What R78's reset changes that any pile may keep (I16): `controller` (the owner check covers it), `memory`
/// (R1841003's `tributeLowered`; R429's `@returnPrice`, R766; R178's `@exileOnLanding`) and `brittle` (R385,
/// R441).
const KEPT_IN_EVERY_PILE: [&str; 3] = ["controller", "memory", "brittle"];

/// What a hand or library card may hold but not a graveyard or exile one: Buff and grant state (B5 E38,
/// R215), a copy's `statsOverride` and `armorOverride` (R57, R1242, R2198001; R175 reads them before R78's
/// reset), the Woozy stamp `tipsy` (R3548001, R5181000), what a given Lucky or Unlucky cancelled, which
/// goes with the given keywords (R6554000), and the `element` Feng Shui gave it (R10742016).
const KEPT_IN_HAND_OR_LIBRARY: [&str; 10] = [
    "buffs",
    "grantedKeywords",
    "givenLuckCancelled",
    "grants",
    "vanilla",
    "counters",
    "statsOverride",
    "armorOverride",
    "tipsy",
    "element",
];

/// R5865939: Mighty progress a hand card holds (R5865401).
const KEPT_IN_HAND: [&str; 1] = ["heroic"];

/// R65, R226: the choices step 1 stamps on a card, kept where it waits to be announced (`waiting_plays`).
const KEPT_BY_A_WAITING_PLAY: [&str; 3] = ["x", "embiggened", "setAs"];

/// R9663030: what a first-attack rider (R5865217) lends a card whose attack from the hand is not over.
const KEPT_BY_A_HAND_ATTACK: [&str; 2] = ["turnBuff", "attackRider"];

/// R5262000, R3546002: a graveyard card's all-GIGA grants (FvH #100), made there since R78's reset drops
/// field ones; an exiled card keeps them (R215 resets only one from a hand or library).
const KEPT_BY_A_GIGA_GRANT: [&str; 1] = ["grantedKeywords"];

/// Evolve gains a graveyard or exile card keeps for its Flashback (R3566004, S+ #6.2; `evolved` clears off
/// the field, R3536000), and those a `PILE_GAINS_KEY` mark keeps (R7619005).
const KEPT_BY_AN_EVOLVE: [&str; 4] = ["evolved", "buffs", "grantedKeywords", "statsOverride"];

/// I19 (§6.1 Dormant, R1839000): what a sleeping card keeps. Left out: `slumber` (R1839001), `summonedTurn`
/// and `exertion` (R171), bookkeeping `memory` and `starship` (R1852000), `zone` (R14), `brittle` (R4454004).
const SLUMBER_KEPT: [&str; 20] = [
    "defId",
    "radiant",
    "controller",
    "position",
    "damage",
    "buffs",
    "grantedKeywords",
    "vanilla",
    "costMod",
    "costOverride",
    "counters",
    "statsOverride",
    "armorOverride",
    "markedDestroyed",
    "markedExiled",
    "tuning",
    "enchantments",
    "frozen",
    "grants",
    "grantedTags",
];

/// I19: board sweeps, each with the ruling letting it exile a Dormant card (R3539002, R3554002); its `exiled`
/// looks like a random pick's (R4322000), so only the running card tells. Fusions sweep too (R43, R102); an id
/// covers its past versions (R7780007).
const BOARD_SWEEPS: [(&str, &str); 7] = [
    // S+ #4 through v0.6.5b: cards named with M, O, U, S or E (`exile_named`).
    ("stinkyscapeplus-004@v0.6.5b", "R3567000"),
    // S+ #78: the slashed lane.
    ("stinkyscapeplus-078", "R3554002"),
    // S+ #79: every permanent (R4154200's `exile_board`).
    ("stinkyscapeplus-079", "R3539002"),
    // S+ #80: its caster's board; Radiant, both.
    ("stinkyscapeplus-080", "R3539002"),
    // S+ #81: its controller's board as their turn starts.
    ("stinkyscapeplus-081", "R3539002"),
    // FvH #82: its caster's hand and board (`exile_board`).
    ("felinorsvshumans-082", "R3539002"),
    // S #151: the Drone Battleship's mode exiles its caster's board first.
    ("stinkyscape-151", "R5700058"),
];

/// I19: lasting GIGA that grows a field card in place, bouncing what it covers, as a Fuse's does.
const GIGA_GROWTHS: [(&str, &str); 1] = [("felinorsvshumans-100", "R5700060")];

/// I19, I21: `def_id` is in `table`, or is a fusion holding one and so its text (R43, R102).
fn listed_or_fused(state: &GameState, table: &[(&str, &str)], def_id: &str) -> bool {
    let card = crate::catalog::past_card_of(def_id);
    table
        .iter()
        .any(|(listed, _)| *listed == def_id || *listed == card)
        || crate::subsystems::fuse::fused_ingredients(state, def_id)
            .is_some_and(|parts| parts.iter().any(|part| listed_or_fused(state, table, part)))
}

/// I19, I21: `source_id` runs a copied Spell's text `table` names (C #57, R399, R546).
fn copies_listed(state: &GameState, table: &[(&str, &str)], source_id: &str) -> bool {
    find_instance(state, source_id)
        .and_then(|card| crate::subsystems::copied_text::copied_text_of(state, card))
        .is_some_and(|copy| listed_or_fused(state, table, &copy.def_id))
}

/// I19, I21: `card`'s list is `table`'s by itself, fusion or copy.
fn runs_listed(state: &GameState, table: &[(&str, &str)], card: &RunCard) -> bool {
    listed_or_fused(state, table, &card.def_id)
        || match &card.copied {
            // #7345: as the copier ran.
            Some(copy) => copy
                .as_deref()
                .is_some_and(|def_id| listed_or_fused(state, table, def_id)),
            None => card
                .instance_id
                .as_deref()
                .is_some_and(|id| copies_listed(state, table, id)),
        }
}

/// A card's fields by name: an unset optional field is absent.
fn card_fields(card: &CardInstance) -> Map<String, Value> {
    match serde_json::to_value(card).expect("a CardInstance serializes") {
        Value::Object(fields) => fields,
        other => panic!("a CardInstance serializes as an object, not {other}"),
    }
}

/// R226, R454: each card a paused play has yet to announce, with the pile it comes from.
fn waiting_plays(state: &GameState) -> Vec<(String, Zone)> {
    let owed = state.work.iter().map(|item| &item.resume);
    owed.chain(state.pending.iter().map(|prompt| &prompt.resume))
        .filter(|resume| play_steps::is_play_resume(resume))
        .filter_map(play_steps::run_of)
        .filter(|run| run.announced != Some(true) && run.lost != Some(true) && run.cast != Some(true))
        .map(|run| {
            let player = run.player;
            let from = match run.source {
                Some(PlaySource::Graveyard) => Zone::Graveyard { player },
                None => Zone::Hand { player },
            };
            (run.instance_id, from)
        })
        .collect()
}

/// The field-only state a card off the field in `zone` holds (I16): its diff with `zones::reset_instance`'s
/// result (R78), bar what `zone` lawfully keeps (the constants above).
fn field_state_held(
    state: &GameState,
    card: &CardInstance,
    zone: &Zone,
    waiting: &[(String, Zone)],
) -> Vec<String> {
    let over = state.result.is_some();
    let mut reset = card.clone();
    crate::zones::reset_instance(&mut reset);
    // Nearly every card holds nothing the reset takes: skip serializing.
    if reset == *card {
        return Vec::new();
    }
    let (held, clean) = (card_fields(card), card_fields(&reset));
    let in_hand_or_library = matches!(zone, Zone::Hand { .. } | Zone::Library { .. });
    let in_hand = matches!(zone, Zone::Hand { .. });
    // R7619005: or one holding gains it marked there.
    let evolved_here =
        matches!(zone, Zone::Graveyard { .. } | Zone::Exile { .. }) && crate::zones::holds_pile_gains(card);
    let giga_granted_here = matches!(zone, Zone::Graveyard { .. } | Zone::Exile { .. })
        && !card.granted_keywords.is_empty()
        && card
            .granted_keywords
            .iter()
            .all(|keyword| keyword.kind() == KeywordKind::Giga);
    // R9157007: or did as the game ended.
    let waits_here = waiting.iter().any(|(id, from)| *id == card.id && from == zone)
        || (over && matches!(zone, Zone::Hand { .. } | Zone::Graveyard { .. }));
    let attacks_here = crate::hand_attack::owes_resummon(state, &card.id);
    let lawful = |field: &str| {
        KEPT_IN_EVERY_PILE.contains(&field)
            || (in_hand_or_library && KEPT_IN_HAND_OR_LIBRARY.contains(&field))
            || (in_hand && KEPT_IN_HAND.contains(&field))
            || (waits_here && KEPT_BY_A_WAITING_PLAY.contains(&field))
            || (attacks_here && KEPT_BY_A_HAND_ATTACK.contains(&field))
            || (evolved_here && KEPT_BY_AN_EVOLVE.contains(&field))
            || (giga_granted_here && KEPT_BY_A_GIGA_GRANT.contains(&field))
    };
    held.keys()
        .chain(clean.keys().filter(|field| !held.contains_key(*field)))
        .filter(|field| held.get(*field) != clean.get(*field) && !lawful(field))
        .cloned()
        .collect()
}

/// R766's price on a graveyard or exile card (I16); its `@returnPrice` sits in unread `memory`.
fn price_held(card: &CardInstance) -> Vec<&'static str> {
    held_names(&[
        (card.cost_mod != 0, "costMod"),
        (card.cost_override.is_some(), "costOverride"),
        (card.embiggen_cost_override.is_some(), "embiggenCostOverride"),
        (card.no_embiggen_premium.is_some(), "noEmbiggenPremium"),
        (card.fixed_x.is_some(), "fixedX"),
    ])
}

/// I16 (§3.2): each card's `zone`, `owner` and `controller` agree with its pile or slot, and off the field it
/// holds no R78 field-only state nor, in a graveyard or exile, R766's price.
fn card_record_findings(state: &GameState) -> Vec<String> {
    let mut found = Vec::new();
    let waiting = waiting_plays(state);
    for placed in placed_cards(state) {
        let Placed { card, zone, .. } = &placed;
        let (named, slot, turn) = (
            format!("{} ({})", card.id, card.def_id),
            placed.slot(),
            state.turn,
        );
        if card.zone != *zone {
            found.push(format!(
                "I16 zone drift: {named} says {} but sits in {slot} on turn {turn} (§3.2)",
                zone_text(&card.zone)
            ));
        }
        match zone {
            // Mid-play it holds what its play set and may be a stolen Spell (R12): only its zone is read.
            Zone::Resolving { .. } => {}
            Zone::Field { player, .. } => {
                if card.controller != *player {
                    found.push(format!(
                        "I16 controller drift: {named} is controlled by {} but sits in {slot} on turn {turn} \
                         (§3.2)",
                        card.controller
                    ));
                }
            }
            _ => {
                let side = zone.player();
                if card.owner != side || card.controller != side {
                    found.push(format!(
                        "I16 owner drift: {named} is owned by {} and controlled by {} but sits in {slot} on \
                         turn {turn} (§3.2, R747, R2618000)",
                        card.owner, card.controller
                    ));
                }
                let gone = matches!(zone, Zone::Graveyard { .. } | Zone::Exile { .. });
                let state_held = field_state_held(state, card, zone, &waiting);
                if !state_held.is_empty() {
                    found.push(format!(
                        "I16 field state off the field: {named} in {slot} still holds {} on turn {turn} (R78)",
                        state_held.join(", ")
                    ));
                }
                let price = if gone { price_held(card) } else { Vec::new() };
                if !price.is_empty() {
                    found.push(format!(
                        "I16 price kept in a pile: {named} in {slot} still holds {} on turn {turn} (R766)",
                        price.join(", ")
                    ));
                }
            }
        }
    }
    // R5865300, R7599000: a card that left the hand is unseen if it returns.
    for player in PLAYER_IDS {
        let side = &state.players[player];
        for id in side.revealed_hand_cards.iter().flatten() {
            if !side.hand.iter().any(|card| &card.id == id) {
                found.push(format!(
                    "I16 stale reveal: \"{id}\" is revealed in {player}'s hand but is not in it on turn {} (R7599000)",
                    state.turn
                ));
            }
        }
    }
    found
}

/// I35 (R10343020, R10343021, R10343023): each `two_man` card that breaks its pair's shape. One below an unflagged
/// card is lawful wherever it lies, a covered pair's included. Off the field, I16 names the flag (R78).
pub fn pair_shape_findings(state: &GameState) -> Vec<String> {
    let mut found = Vec::new();
    let flagged = |card: &CardInstance| card.two_man == Some(true);
    for player in PLAYER_IDS {
        for row in BOTH_ROWS {
            for lane in 1..=crate::zones::row_size(row) {
                let at = ZoneSlot { player, row, lane };
                let top = crate::zones::card_at(state, at);
                let beneath = crate::zones::beneath_at(state, at);
                let carried = crate::zones::carried_at(state, at);
                let mut report = |label: &str, card: &CardInstance, why: &str| {
                    found.push(format!(
                        "I35 {label}: {} in {player}'s {row} lane {lane} on turn {} {why}",
                        name_of(card),
                        state.turn
                    ));
                };
                let unfronted = beneath.iter().filter(|_| top.is_none());
                for rear in unfronted.chain(carried).filter(|card| flagged(card)) {
                    report("rear without a front", rear, "stands behind no card (R10343020)");
                }
                for card in top.into_iter().chain(beneath).chain(carried) {
                    if flagged(card) && crate::giga::size_of(card).is_multi_zone() {
                        report(
                            "rear of several zones",
                            card,
                            "fills more than the zone it shares (R10343020, R10343022)",
                        );
                    }
                }
                let Some(top) = top else {
                    continue;
                };
                if flagged(top) {
                    report("flag on a pile top", top, "tops its pile as a rear (R10343020)");
                    continue;
                }
                for rear in crate::zones::rears_among(beneath) {
                    let lawful = match crate::zones::taker_of(state, rear) {
                        Some(taker) => taker.id == top.id,
                        None => {
                            crate::catalog::BACKROW_TYPES.contains(&crate::faces::card_type_of(state, top))
                        }
                    };
                    if !lawful {
                        report(
                            "wrong taker",
                            rear,
                            "passes its hits neither to its front nor, behind a Field Spell, to no one (R10343021, R10343023)",
                        );
                    }
                }
            }
        }
    }
    found
}

/// I36 (§19.3, R10743000): every bought copy per pile id, from the mode's whole purchase record
/// (`JlardsSide.bought`, never truncated like `applied` is).
fn jlards_bought(jlards: &crate::jlards::Jlards) -> IndexMap<&str, i32> {
    let mut bought: IndexMap<&str, i32> = IndexMap::new();
    for player in PLAYER_IDS {
        for card in &jlards.sides[player].bought {
            *bought.entry(card.def_id.as_str()).or_insert(0) += 1;
        }
    }
    bought
}

/// I36 (§19.3, R10743000): the taken copies `state` already implies per pile: dealt minus left minus
/// bought, floored at none, so a shadow opened past the game's start still holds the shop whole. Piles
/// with no dealt count stay out; the check names them instead.
fn jlards_taken_anchor(state: &GameState) -> IndexMap<String, i32> {
    let mut anchor: IndexMap<String, i32> = IndexMap::new();
    let Some(jlards) = state.jlards.as_ref() else {
        return anchor;
    };
    let bought = jlards_bought(jlards);
    for pile in &jlards.piles {
        let Some(dealt) = crate::jlards::pool::dealt_copies_of(state, pile) else {
            continue;
        };
        let implied = dealt - pile.left - bought.get(pile.def_id.as_str()).copied().unwrap_or(0);
        if implied > 0 {
            anchor.insert(pile.id.clone(), implied);
        }
    }
    anchor
}

/// I36 (§19.3, R10743000): adds a step's takes to the shadow. A Glitch's reset (R676) deals the shop again once
/// the step has settled, so it empties the shadow instead, the step's own takes included.
fn join_pile_takes(taken: &mut IndexMap<String, i32>, events: &[GameEvent], reset: bool) {
    if reset {
        taken.clear();
        return;
    }
    for event in events {
        if let GameEvent::PileTaken { pile, copies, .. } = event {
            *taken.entry(pile.clone()).or_insert(0) += *copies;
        }
    }
}

/// I36 (§19.3, R10743000): each pile whose `left` disagrees with its dealt copies minus its bought and
/// taken copies, or which holds fewer than none, naming the pile. Bought copies come from the mode's
/// whole purchase record; taken copies are `taken`, the shadow of `pileTaken` since the monitor's start
/// (the played path) or the branch's start (I14). A pile with no dealt count is a finding, since
/// `deal_shop` builds every pile from its tables. `None` when the game holds no shop.
pub fn jlards_pile_findings(state: &GameState, taken: &IndexMap<String, i32>) -> Vec<String> {
    let Some(jlards) = state.jlards.as_ref() else {
        return Vec::new();
    };
    let bought = jlards_bought(jlards);
    let mut found = Vec::new();
    for pile in &jlards.piles {
        if pile.left < 0 {
            found.push(format!(
                "I36 pile below none: the {} pile holds {} on turn {} (§19.3, R10743000)",
                pile.id, pile.left, state.turn
            ));
            continue;
        }
        let Some(dealt) = crate::jlards::pool::dealt_copies_of(state, pile) else {
            found.push(format!(
                "I36 pile with no dealt count: the {} pile holds {} on turn {} (§19.3, R10743000)",
                pile.id, pile.left, state.turn
            ));
            continue;
        };
        let taken = taken.get(&pile.id).copied().unwrap_or(0);
        let want = dealt - bought.get(pile.def_id.as_str()).copied().unwrap_or(0) - taken;
        if pile.left != want {
            found.push(format!(
                "I36 pile astray: the {} pile holds {}, but its {dealt} dealt minus its bought and {taken} \
                 taken leave {want} on turn {} (§19.3, R10743000)",
                pile.id, pile.left, state.turn
            ));
        }
    }
    found
}

/// I17: why §4.5 step 1 (`state_check::leave_defense`) would switch this unit out of Defense.
fn forbidden_defense(auras: &AuraTable<'_>, unit: &CardInstance, barred: bool) -> Option<&'static str> {
    if auras.unit_has(unit, KeywordKind::Indestructible) && !crate::layers::taunt_works(unit) {
        Some("it is Indestructible (R2179000)")
    } else if auras.unit_has(unit, KeywordKind::CantDefend) {
        Some("it has Can't Defend (R2657000)")
    } else if auras.unit_has(unit, KeywordKind::Evasive) {
        Some("it is Evasive (R3543002)")
    } else if auras.unit_has(unit, KeywordKind::Wide) {
        Some("it is Wide (R10308001)")
    } else if barred {
        Some("an aura bars Defense Position (R1849006)")
    } else {
        None
    }
}

/// I17: what §4.5's state check and §4.4's pipeline leave (§2.3, R63, R69, R2201000, R3539003, R2179000,
/// R2657000, R3543002, R1849006); a Duos hero is its pool's (§13.4, `DuosInvariantMonitor::after`).
fn state_check_findings(events: &[GameEvent], state: &GameState) -> Vec<String> {
    let mut found = Vec::new();
    let turn = state.turn;
    for event in events {
        if let GameEvent::Damage {
            target_id, amount, ..
        } = event
            && *amount <= 0
        {
            found.push(format!(
                "I17 empty damage: a damage event of {amount} on {target_id} on turn {turn}; a hit of 0 \
                 emits none (§4.4, R63)"
            ));
        }
    }
    for player in PLAYER_IDS {
        let mana = state.players[player].mana;
        if mana.current < 0 || mana.max < 0 {
            found.push(format!(
                "I17 negative mana: {player} holds {} of {} mana on turn {turn} (§2.3)",
                mana.current, mana.max
            ));
        }
    }
    for placed in placed_cards(state) {
        let card = placed.card;
        if card.damage < 0 {
            found.push(format!(
                "I17 negative damage: {} ({}) in {} holds damage {} on turn {turn} (§4.4)",
                card.id,
                card.def_id,
                placed.slot(),
                card.damage
            ));
        }
    }
    if state.result.is_some() || state.pending.is_some() || state.mulligan.is_some() {
        return found;
    }
    found.extend(hole_standing_findings(state));
    found.extend(void_standing_findings(state));
    found.extend(luck_findings(state));
    let auras = AuraTable::new(state);
    let barred = crate::restrictions::defense_barred(state);
    for player in PLAYER_IDS {
        for unit in crate::zones::units_on_field_of(state, player) {
            // §4.5 step 1 (`leave_defense`) passes a Dormant card by (R4454005).
            if unit.position == Some(Position::Def)
                && !crate::slumber::is_slumbering(unit)
                && let Some(rule) = forbidden_defense(&auras, unit, barred)
            {
                found.push(format!(
                    "I17 forbidden Defense: {} stands in Defense Position on turn {turn} with no prompt open, \
                     but {rule} (§4.1, §4.5 step 1)",
                    name_of(unit)
                ));
            }
            // R3539003: no health judges a Dormant card (a 0/0 hull stands).
            if crate::slumber::is_slumbering(unit) {
                continue;
            }
            let view = auras.unit_view(unit);
            let stands = has_keyword(&view.keywords, KeywordKind::Indestructible) && view.max_health > 0;
            if view.health <= 0 && !stands {
                found.push(format!(
                    "I17 dead unit left standing: {} is at {} health of {} on turn {turn} with no prompt \
                     open (§4.5, R69)",
                    name_of(unit),
                    view.health,
                    view.max_health
                ));
            }
        }
        let side = &state.players[player];
        if side.duos.is_none() && crate::state::can_lose(state, player) && side.hero.health <= 0 {
            found.push(format!(
                "I17 live hero at 0: {player}'s hero has {} health on turn {turn} and the game goes on \
                 (§2.5, §4.5, R2201000)",
                side.hero.health
            ));
        }
    }
    found
}

/// I5: the check that ends the game happens last (§2.5, R216).
fn game_over_findings(events: &[GameEvent], state: &GameState) -> Vec<String> {
    let mut found = Vec::new();
    if let Some(over) = events
        .iter()
        .position(|event| matches!(event, GameEvent::GameOver { .. }))
        && over + 1 < events.len()
    {
        let later: Vec<&str> = events[over + 1..]
            .iter()
            .map(|event| event.event_type().as_str())
            .collect();
        found.push(format!(
            "I5 event after game over: {} followed gameOver on turn {} (§2.5, R216)",
            later.join(", "),
            state.turn
        ));
    }
    found
}

/// I7: a live game with no prompt open owes no work (§9.3, §10.3, R113).
fn orphaned_work_findings(state: &GameState) -> Vec<String> {
    let mut found = Vec::new();
    if state.result.is_none()
        && state.pending.is_none()
        && state.mulligan.is_none()
        && (!state.work.is_empty() || state.work_cursor != 0)
    {
        let owed: Vec<String> = state
            .work
            .iter()
            .map(|item| {
                format!(
                    "{} ({}, {}, {})",
                    item.id, item.resume.def_id, item.resume.hook, item.resume.step
                )
            })
            .collect();
        found.push(format!(
            "I7 orphaned work: {} item(s) owed [{}] with work cursor {} on turn {} and no prompt open \
             (§9.3, §10.3, R113)",
            state.work.len(),
            owed.join(", "),
            state.work_cursor,
            state.turn
        ));
    }
    found
}

/// I10: no prompt open off turn once settled (§10.6, R1279000, R5710000).
fn opponent_prompt_findings(state: &GameState) -> Vec<String> {
    let mut found = Vec::new();
    if state.result.is_none()
        && let Some(pending) = &state.pending
        && crate::prompts::asked_off_turn(state, pending.player_id)
    {
        let asked_by = pending.resume.instance_id.as_deref();
        let asker = match asked_by.and_then(|id| find_instance(state, id)) {
            Some(card) => name_of(card),
            None => format!(
                "{} ({})",
                asked_by.unwrap_or("no instance"),
                pending.resume.def_id
            ),
        };
        found.push(format!(
            "I10 prompt off turn: {asker} opened prompt {} for {}, held for {}, on turn {} while {} \
             is the active player (§10.6, R1279000, R5710000)",
            pending.id,
            pending.player_id,
            prompt_owner_of(pending),
            state.turn,
            state.active
        ));
    }
    found
}

/// R5718000: "Lane 3", "Your lane 2", "zone 4".
fn names_a_place(caption: &str) -> bool {
    let lower = caption.to_lowercase();
    ["lane ", "zone "].iter().any(|word| {
        lower
            .match_indices(word)
            .any(|(at, _)| lower[at + word.len()..].starts_with(|c: char| c.is_ascii_digit()))
    })
}

/// I24's exception: Toxopid's v0.6.6h kept Leg prompt, a list by #5718.
const I24_LISTED_STEPS: [&str; 1] = ["toxopidLeg"];

/// I24 (R5718000): no captioned place lacks `prompt_places`.
pub fn prompt_place_findings(state: &GameState) -> Vec<String> {
    let Some(pending) = &state.pending else {
        return Vec::new();
    };
    if pending.kind != PromptKind::Mode || I24_LISTED_STEPS.contains(&pending.resume.step.as_str()) {
        return Vec::new();
    }
    let places = crate::prompts::prompt_places(pending);
    pending
        .options
        .iter()
        .filter(|option| matches!(option.selection, Selection::Mode { .. }) && names_a_place(&option.label))
        .filter(|option| !places.as_ref().is_some_and(|places| places.contains_key(&option.key)))
        .map(|option| {
            format!(
                "I24 a place answered from a list: prompt {} (\"{}\", {}) captions option {} \"{}\" as a place on \
                 the board but `prompts::prompt_places` names none (R5718000)",
                pending.id, pending.prompt, pending.resume.def_id, option.key, option.label
            )
        })
        .collect()
}

/// I33 (R8688000, R8688001): options captioned with a card's name that the chooser's view names no card for.
pub fn card_option_findings(state: &GameState) -> Vec<String> {
    let Some(pending) = &state.pending else {
        return Vec::new();
    };
    let catalog = crate::catalog::registered_catalog();
    let names_a_card = |label: &str| catalog.values().any(|def| def.name == label);
    let captioned: Vec<&str> = pending
        .options
        .iter()
        .filter(|option| matches!(option.selection, Selection::Mode { .. }) && names_a_card(&option.label))
        .map(|option| option.key.as_str())
        .collect();
    if captioned.is_empty() {
        return Vec::new();
    }
    crate::view_for::chooser_options(state, pending)
        .into_iter()
        .filter(|option| captioned.contains(&option.key.as_str()) && option.def_id.is_none())
        .map(|option| {
            format!(
                "I33 a card choice drawn as a word: prompt {} (\"{}\", {}) captions option {} \"{}\" with a card's \
                 name but the chooser's view names no card for it; key it by the def id, or declare it in \
                 `Script.mode_cards` (R8688000, R8688001)",
                pending.id, pending.prompt, pending.resume.def_id, option.key, option.label
            )
        })
        .collect()
}

/// The stateless invariants (§10.2: I5, I7, I10, I11, I16, I17, I24, I33, I35), for the played path and I14's
/// branches.
pub fn branch_state_findings(events: &[GameEvent], state: &GameState) -> Vec<String> {
    let mut found = Vec::new();
    found.extend(prompt_place_findings(state));
    found.extend(card_option_findings(state));
    found.extend(game_over_findings(events, state));
    found.extend(orphaned_work_findings(state));
    found.extend(opponent_prompt_findings(state));
    found.extend(unit_token_pile_findings(state));
    found.extend(card_record_findings(state));
    found.extend(pair_shape_findings(state));
    found.extend(state_check_findings(events, state));
    found
}

/// I19: a field card Dormant as a step begins (§6.1 Dormant, R1839000).
#[derive(Clone, Debug)]
struct SlumberMark {
    label: String,
    /// The side whose field holds it as the step begins.
    side: PlayerId,
    kept: Map<String, Value>,
}

/// I19, I21: a list's board move, carrying cards whole (R4454000, R4508001; R5432000, R5500000).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BoardMove {
    /// `Swapped` of the board, or `Rotated` (R73, R14).
    Carry,
    /// `RolledBack` (C+ #35, S+ #84; R419, R3550007).
    Restore,
    /// `BoardReplaced` (R4599014); I21's alone.
    Replace,
    /// A Fuse's GIGA growth, bouncing what the kept card now covers (`grows_giga`, R5359001).
    Grow,
}

/// I19, I21: the board move `event` is; a GIGA growth is a `fused`, judged as any event.
fn board_move(event: &GameEvent) -> Option<BoardMove> {
    match event {
        GameEvent::Swapped {
            what: SwapWhat::Board,
        }
        | GameEvent::Rotated { .. } => Some(BoardMove::Carry),
        GameEvent::RolledBack { .. } => Some(BoardMove::Restore),
        GameEvent::BoardReplaced { .. } => Some(BoardMove::Replace),
        _ => None,
    }
}

/// I19, I21 (R5359000, R5359001): a `fused` making its kept card GIGA, owning later `bounced`.
fn grows_giga(after: &GameState, event: &GameEvent) -> bool {
    let GameEvent::Fused {
        result_instance_id,
        def_id,
        ..
    } = event
    else {
        return false;
    };
    let prints = crate::catalog::find_def(Some(after), def_id).is_some_and(|def| {
        [&def.base, &def.radiant]
            .into_iter()
            .any(|face| has_keyword(&face.keywords, KeywordKind::Giga))
    });
    prints || find_instance(after, result_instance_id).is_some_and(crate::giga::is_giga)
}

/// I19 (R1852000, R5359001): the event after the `fused` at `at`, past a growth's bounces (R5575003).
fn after_fused<'e>(events: &'e [GameEvent], at: usize, after: &GameState) -> Option<&'e GameEvent> {
    let grows = events.get(at).is_some_and(|event| grows_giga(after, event));
    let mut bounced: IndexSet<&str> = IndexSet::new();
    events.iter().skip(at + 1).find(|event| {
        if !grows {
            return true;
        }
        if let GameEvent::Bounced { instance_id, .. } = event {
            bounced.insert(instance_id);
            return false;
        }
        !bounce_landing(event).is_some_and(|id| bounced.contains(id))
    })
}

/// I19 (R5575003): the card a bounce's landing names.
fn bounce_landing(event: &GameEvent) -> Option<&str> {
    match event {
        GameEvent::AddedToHand { instance_id, .. }
        | GameEvent::Burned { instance_id, .. }
        | GameEvent::EnteredGraveyard { instance_id, .. }
        | GameEvent::Exiled { instance_id, .. }
        | GameEvent::ShuffledIn { instance_id, .. } => Some(instance_id),
        _ => None,
    }
}

/// I19: the Dormant field cards a step begins with, and the card whose Activate an answer resumes (R1839002).
#[derive(Clone, Debug)]
struct SlumberStep {
    marks: IndexMap<String, SlumberMark>,
    pending_instance: Option<String>,
    /// R4524002: field cards running a copied board sweep (R1850000), read first since a sweep exiles the
    /// copier (R78).
    sweepers: IndexSet<String>,
}

/// I19: a Dormant card's `SLUMBER_KEPT` fields.
fn kept_record(card: &CardInstance) -> Map<String, Value> {
    let mut fields = card_fields(card);
    fields.retain(|field, _| SLUMBER_KEPT.contains(&field.as_str()));
    fields
}

/// I19: every Dormant card in a field slot, piled, backrow or carried (R1839003, R446; R1850003).
fn slumber_step(state: &GameState) -> SlumberStep {
    let marks = placed_cards(state)
        .into_iter()
        .filter(|placed| {
            matches!(placed.zone, Zone::Field { .. }) && crate::slumber::is_slumbering(placed.card)
        })
        .map(|placed| {
            let mark = SlumberMark {
                label: name_of(placed.card),
                side: placed.zone.player(),
                kept: kept_record(placed.card),
            };
            (placed.card.id.clone(), mark)
        })
        .collect();
    let sweepers = placed_cards(state)
        .into_iter()
        .filter(|placed| matches!(placed.zone, Zone::Field { .. }))
        .filter(|placed| runs_a_copied_sweep(state, placed.card))
        .map(|placed| placed.card.id.clone())
        .collect();
    let pending_instance = state
        .pending
        .as_ref()
        .and_then(|pending| pending.resume.instance_id.clone());
    SlumberStep {
        marks,
        pending_instance,
        sweepers,
    }
}

/// I19 (R4524002): `card` runs a copied sweep's text, a Unit's (R1850000) or Spell's.
pub fn runs_a_copied_sweep(state: &GameState, card: &CardInstance) -> bool {
    crate::subsystems::unit_text::unit_text_of(card)
        .is_some_and(|copy| listed_or_fused(state, &BOARD_SWEEPS, &copy.def_id))
        || copies_listed(state, &BOARD_SWEEPS, &card.id)
}

/// I19: the cards an event changes and names (§10.3), each id once.
fn reached_ids(event: &GameEvent) -> Vec<&str> {
    let mut ids: Vec<&str> = match event {
        GameEvent::Damage { target_id, .. }
        | GameEvent::DamageAbsorbed { target_id, .. }
        | GameEvent::Healed { target_id, .. } => vec![target_id],
        GameEvent::AttackDeclared {
            attacker_id,
            target_id,
            ..
        } => vec![attacker_id, target_id],
        GameEvent::DivineShieldLost { instance_id }
        | GameEvent::Buffed { instance_id, .. }
        | GameEvent::KeywordGranted { instance_id, .. }
        | GameEvent::CounterChanged { instance_id, .. }
        | GameEvent::CostChanged { instance_id, .. }
        | GameEvent::RadiantSet { instance_id, .. }
        | GameEvent::Deradianted { instance_id, .. }
        | GameEvent::Degraded { instance_id, .. }
        | GameEvent::Upgraded { instance_id, .. }
        | GameEvent::NumberChanged { instance_id, .. }
        | GameEvent::Evolved { instance_id, .. }
        | GameEvent::Transformed { instance_id, .. }
        | GameEvent::PositionSwitched { instance_id, .. }
        | GameEvent::Stolen { instance_id, .. }
        | GameEvent::Bounced { instance_id, .. }
        | GameEvent::Destroyed { instance_id, .. }
        | GameEvent::Crumbled { instance_id, .. }
        | GameEvent::Exiled { instance_id, .. }
        | GameEvent::Held { instance_id, .. }
        | GameEvent::Flickered { instance_id, .. }
        | GameEvent::Animated { instance_id, .. }
        | GameEvent::Deanimated { instance_id, .. }
        | GameEvent::Translated { instance_id } => vec![instance_id],
        // R437: only an added mark aims at the card; a thaw shows in the record.
        GameEvent::Marked {
            instance_id,
            added: true,
            ..
        } => vec![instance_id],
        GameEvent::ControlChanged {
            instance_id,
            former_id,
            ..
        } => std::iter::once(instance_id.as_str())
            .chain(former_id.as_deref())
            .collect(),
        GameEvent::Fused {
            instance_ids,
            result_instance_id,
            ..
        } => instance_ids
            .iter()
            .chain(std::iter::once(result_instance_id))
            .map(String::as_str)
            .collect(),
        _ => Vec::new(),
    };
    let mut seen: IndexSet<&str> = IndexSet::new();
    ids.retain(|id| seen.insert(*id));
    ids
}

/// I19 (§6.1 Dormant, §3.2, R1839000): nothing reaches a card Dormant as the step began (`step`) until its
/// `awakened`, `starshipLaunched` or own `activated` frees it (R1839001, R1839002, R3539004); before that
/// each event changing and naming it (`reached_ids`) is a finding, bar the lawful ones. An event is the doing
/// of the card the run record (`log`, `testkit::seams`) says pushed it (R5432000, R5500000): the innermost
/// running list, none for a game step; a nested list is its own card's until it ends (R4604013). Lawful:
/// - a hull's `fused` then `starshipFused` (R1852000, R3539004), not an Equip's (R2260000) or other fuse;
/// - an `exiled` in a `BOARD_SWEEPS` list or a copied sweep's (`sweepers`, R4524002): R3539002, R3554002,
///   R3567000; or under `GameStep::BlackHole` (R7905000);
/// - a `controlChanged` or `bounced` after a board `swapped` or `rotated` in the same list (R4454000; R73,
///   R14, R88, R3554002);
/// - a board restore's in the same list (`rolledBack`, R4454002, R4524001);
/// - a `bounced` after a `fused` making its kept card GIGA (R5359001, R5575003, R5575002);
/// - a `radiantSet` under Tears of the Kwzki Tree (`radiantWorld`, R3569000, R4454001).
///
/// A board replacement carries nothing (R4599014 is I21's); an event no span covers is no card's (R5432000).
/// A card still the same instance, Dormant and on the field after, neither freed nor carried, keeps its
/// `SLUMBER_KEPT` record. One turning Dormant mid-step is judged from the next. I34 (R8517000) over `state`'s
/// newest `applied` entry, unjudged when that entry is another's (setup, a replayed nonce).
pub fn cause_findings(events: &[GameEvent], state: &GameState, log: &RunLog) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let Some(entry) = state.applied.last().filter(|entry| entry.events == events) else {
        return found;
    };
    let causes = &entry.causes;
    if causes.len() != events.len() {
        found.push(format!(
            "I34 cause count: action {} holds {} causes for {} events on turn {} (R8517000)",
            entry.nonce,
            causes.len(),
            events.len(),
            state.turn
        ));
        return found;
    }
    for (at, (cause, event)) in causes.iter().zip(events).enumerate() {
        let kind = event.event_type().as_str();
        let want_depth = match cause.parent.map(|parent| parent as usize) {
            Some(parent) if parent >= at => {
                found.push(format!(
                    "I34 parent after child: event {at} ({kind}) names event {parent} as its parent on turn {} \
                     (R8517000)",
                    state.turn
                ));
                continue;
            }
            Some(parent) => causes[parent].depth + 1,
            None => 0,
        };
        if cause.depth != want_depth {
            found.push(format!(
                "I34 depth drift: event {at} ({kind}) is at depth {}, but its parent puts it at {want_depth} on \
                 turn {} (R8517000)",
                cause.depth, state.turn
            ));
        }
        let want_source: Option<Option<&str>> = match log.span_at(at).map(|span| &log.spans[span].by) {
            Some(SpanBy::Card(card)) => card.instance_id.as_deref().map(Some),
            Some(SpanBy::Game(GameStep::StateCheck)) => mark_source(events, causes, at, log),
            Some(SpanBy::Game(GameStep::Combat)) if matches!(event, GameEvent::AttackDeclared { .. }) => {
                forced_source(at, log)
            }
            Some(SpanBy::Game(_)) | None => Some(None),
        };
        if let Some(want) = want_source
            && cause.source_id.as_deref() != want
        {
            found.push(format!(
                "I34 source drift: event {at} ({kind}) names source {:?}, but the run record says {want:?} pushed \
                 it on turn {} (R8517000, R5432000)",
                cause.source_id, state.turn
            ));
        }
    }
    found
}

/// I34's source of a state check's event: a `destroyed`'s first mark since the unit last died, unless a hit
/// doomed it first (R8519005), its parent or, from an earlier interaction, none. `None`: not judged.
fn mark_source<'a>(
    events: &'a [GameEvent],
    causes: &[crate::wire::EventCause],
    at: usize,
    log: &'a RunLog,
) -> Option<Option<&'a str>> {
    let GameEvent::Destroyed {
        instance_id: dead, ..
    } = &events[at]
    else {
        return Some(None);
    };
    // A mark's list may also answer a hit that did not doom the unit.
    let hit = causes[at]
        .parent
        .is_some_and(|parent| log.hit_doomed(dead, parent as usize));
    let since = events[..at]
        .iter()
        .rposition(|event| matches!(event, GameEvent::Destroyed { instance_id, .. } if instance_id == dead));
    let mark = log
        .marks_before(dead, at)
        .find(|mark| since.is_none_or(|died| mark.at > died));
    let hit_first = mark.is_some_and(|mark| {
        log.hits
            .iter()
            .any(|hit| hit.instance_id == *dead && hit.at < mark.at && since.is_none_or(|died| hit.at > died))
    });
    match mark {
        Some(mark) if !hit && !hit_first => mark.by.instance_id.as_deref().map(Some),
        _ => Some(None),
    }
}

/// I34's source of an `attackDeclared`: the span round its combat's (R8519005). `None`: not judged.
fn forced_source(at: usize, log: &RunLog) -> Option<Option<&str>> {
    let mut round: Vec<_> = log
        .spans
        .iter()
        .filter(|span| span.from <= at && at < span.to)
        .collect();
    // `RunLog::span_at`'s ranking.
    round.sort_by_key(|span| (std::cmp::Reverse(span.from), span.to));
    let by = round
        .into_iter()
        .map(|span| &span.by)
        .find(|by| !matches!(by, SpanBy::Game(GameStep::Combat)));
    match by {
        Some(SpanBy::Card(card)) => card.instance_id.as_deref().map(Some),
        Some(SpanBy::Game(_)) | None => Some(None),
    }
}

fn slumber_reach_findings(
    step: &SlumberStep,
    events: &[GameEvent],
    after: &GameState,
    log: &RunLog,
) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    if step.marks.is_empty() {
        return found;
    }
    // An answered prompt continues a Dormant card's own Activate (R1839002).
    let mut released: IndexSet<&str> = step
        .pending_instance
        .as_deref()
        .filter(|id| step.marks.contains_key(*id))
        .into_iter()
        .collect();
    let mut carried: IndexSet<&str> = IndexSet::new();
    // R4454000, R4454002, R5359001: each list's board move so far, by span (R5500000).
    let mut windows: IndexMap<usize, BoardMove> = IndexMap::new();
    // R5575002: an unspanned growth's window, until a span begins.
    let mut unspanned_grow = false;
    // R4454001: under Tears of the Kwzki Tree even Dormant cards are Radiant (R3569000).
    let radiant_world = after.radiant_world == Some(true);
    for (at, event) in events.iter().enumerate() {
        let span = log.span_at(at);
        // R5359001: a GIGA growth's bounces count as a board move's; the `fused` does not.
        if let Some(span) = span.filter(|_| grows_giga(after, event)) {
            windows.insert(span, BoardMove::Grow);
        }
        unspanned_grow = span.is_none() && (unspanned_grow || grows_giga(after, event));
        if let Some(moved) = board_move(event) {
            if let Some(span) = span {
                windows.insert(span, moved);
            }
            if let GameEvent::RolledBack { sides, .. } = event {
                // R4454002: a restored side's cards are freed (R4524001); one Dormant again is marked next
                // step.
                released.extend(
                    step.marks
                        .iter()
                        .filter(|(_, mark)| sides.contains(&mark.side))
                        .map(|(id, _)| id.as_str()),
                );
            }
            continue;
        }
        if let GameEvent::Awakened { instance_id, .. }
        | GameEvent::StarshipLaunched { instance_id, .. }
        | GameEvent::Activated { instance_id, .. } = event
        {
            released.insert(instance_id);
            continue;
        }
        // R5500000: the card whose list pushed it; a game step or no span is no card's.
        let source = span.and_then(|span| match &log.spans[span].by {
            SpanBy::Card(card) => Some(card),
            SpanBy::Game(_) => None,
        });
        let window = match span {
            Some(span) => windows.get(&span).copied(),
            None => unspanned_grow.then_some(BoardMove::Grow),
        };
        let carries = matches!(
            window,
            Some(BoardMove::Carry | BoardMove::Restore | BoardMove::Grow)
        );
        let growing = source.is_some_and(|card| runs_listed(after, &GIGA_GROWTHS, card));
        let sweeping = source.is_some_and(|card| {
            runs_listed(after, &BOARD_SWEEPS, card)
                || card
                    .instance_id
                    .as_deref()
                    .is_some_and(|id| step.sweepers.contains(id))
        });
        // R7905000: a Black Hole swallows Dormant piles under its own game step.
        let swallowing = span.is_some_and(|span| log.spans[span].by == SpanBy::Game(GameStep::BlackHole));
        let running = source
            .map(|card| card.def_id.as_str())
            .filter(|def_id| !def_id.is_empty())
            .unwrap_or("no card");
        for id in reached_ids(event) {
            let Some((id, mark)) = step.marks.get_key_value(id) else {
                continue;
            };
            let id = id.as_str();
            if released.contains(id) {
                continue;
            }
            match event {
                // R1852000, R3539004: a piece fusing into its hull (R5359001: past a growth's bounces).
                GameEvent::Fused { .. }
                    if matches!(
                        after_fused(events, at, after),
                        Some(GameEvent::StarshipFused { instance_id, .. }) if instance_id == id
                    ) =>
                {
                    carried.insert(id);
                }
                // R3539002, R3554002, R3567000: a board sweep's list.
                GameEvent::Exiled { .. } if sweeping || swallowing => {
                    released.insert(id);
                }
                // R4454000, R4454002: a board move carries or bounces it; R5359001: so does GIGA.
                GameEvent::ControlChanged { .. } if carries => {
                    carried.insert(id);
                }
                GameEvent::Bounced { .. } if carries || growing => {
                    released.insert(id);
                }
                // R4454002: Bogos Binted's Radiant face rebuilds its side Radiant.
                GameEvent::RadiantSet { .. } if window == Some(BoardMove::Restore) => {
                    carried.insert(id);
                }
                // R4454001: Tears of the Kwzki Tree's world.
                GameEvent::RadiantSet { .. } if radiant_world => {}
                _ => {
                    found.push(format!(
                        "I19 reached Dormant: {} names {} on turn {} while it is Dormant, in {}'s run (§6.1 \
                         Dormant, R1839000)",
                        event.event_type().as_str(),
                        mark.label,
                        after.turn,
                        running
                    ));
                    released.insert(id);
                }
            }
        }
    }
    for (id, mark) in &step.marks {
        if released.contains(id.as_str()) || carried.contains(id.as_str()) {
            continue;
        }
        let Some(card) = find_instance(after, id) else {
            continue;
        };
        if !crate::slumber::is_slumbering(card) {
            continue;
        }
        let now = kept_record(card);
        let changed: Vec<&str> = SLUMBER_KEPT
            .into_iter()
            .filter(|field| !(radiant_world && *field == "radiant"))
            .filter(|field| now.get(*field) != mark.kept.get(*field))
            .collect();
        if !changed.is_empty() {
            found.push(format!(
                "I19 Dormant record changed: {} holds a different {} after the step on turn {}, with no event \
                 naming it (§6.1 Dormant, R1839000)",
                mark.label,
                changed.join(", "),
                after.turn
            ));
        }
    }
    found
}

/// I21: a Unit Immune to Spells on the field as the step begins (§6.1).
#[derive(Clone, Debug)]
struct ImmuneMark {
    label: String,
    /// Its own keywords hold the immunity (`layers::card_keywords`), so it is judged off the field too.
    own: bool,
    /// R4604005: the side it stands on as the step begins, which a `rolledBack` may restore.
    side: PlayerId,
    /// R5575004: the turn starts ending its immunity.
    lapses: Vec<Lapse>,
    /// R5560001: the aura cards giving it the immunity.
    auras: Vec<String>,
    /// R9157006: where it stands as the step begins.
    slot: Option<ZoneSlot>,
}

/// I21, R5575004: the turn start ending one grant of the immunity.
#[derive(Clone, Copy, Debug)]
enum Lapse {
    /// "This turn" (R4587000).
    Turn,
    /// "For N turns" (R5237001): the caster's `starts`-th.
    Started { player: PlayerId, starts: i32 },
}

/// I21, R5575004: when `unit`'s immunity lapses, if only timed grants hold it.
fn immunity_lapses(state: &GameState, unit: &CardInstance) -> Vec<Lapse> {
    let mut lapses: Vec<Lapse> = Vec::new();
    if crate::effects::turn_buff::turn_buff_of(state, unit)
        .is_some_and(|held| has_keyword(&held.keywords, KeywordKind::ImmuneToSpells))
    {
        lapses.push(Lapse::Turn);
    }
    lapses.extend(
        crate::effects::turn_buff::timed_buffs_of(state, unit)
            .into_iter()
            .filter(|held| has_keyword(&held.keywords, KeywordKind::ImmuneToSpells))
            .map(|held| Lapse::Started {
                player: held.player,
                starts: held.until_turns_started - state.players[held.player].turns_started,
            }),
    );
    if lapses.is_empty() {
        return lapses;
    }
    let mut without = state.clone();
    if let Some(card) = crate::state::find_instance_mut(&mut without, &unit.id) {
        card.turn_buff = None;
        card.timed_buffs = None;
    }
    let immune_without = find_instance(&without, &unit.id)
        .is_some_and(|card| AuraTable::new(&without).unit_has(card, KeywordKind::ImmuneToSpells));
    if immune_without { Vec::new() } else { lapses }
}

/// I21: the step's starting Units Immune to Spells, and the cards then face-down, which run as Traps.
#[derive(Clone, Debug)]
struct ImmuneStep {
    marks: IndexMap<String, ImmuneMark>,
    set: IndexSet<String>,
    /// R5865909: where each aura card giving a mark stood as the step began.
    aura_slots: IndexMap<String, (PlayerId, Row, i32)>,
}

/// I21: every field Unit Immune to Spells through the layers (§10.4).
fn immune_step(state: &GameState) -> ImmuneStep {
    let table = AuraTable::new(state);
    let immune: Vec<&CardInstance> = PLAYER_IDS
        .into_iter()
        .flat_map(|player| crate::zones::active_units_of(state, player))
        .filter(|unit| table.unit_has(unit, KeywordKind::ImmuneToSpells))
        .collect();
    let entries = if immune.is_empty() {
        Vec::new()
    } else {
        crate::layers::aura_entries(state)
    };
    let marks: IndexMap<String, ImmuneMark> = immune
        .into_iter()
        .map(|unit| {
            let own = has_keyword(
                &crate::layers::card_keywords(state, unit),
                KeywordKind::ImmuneToSpells,
            ) || has_keyword(
                &crate::layers::conditional_keywords_of(state, unit),
                KeywordKind::ImmuneToSpells,
            );
            let auras = entries
                .iter()
                .filter(|sourced| {
                    sourced
                        .entry
                        .mod_
                        .keywords
                        .as_deref()
                        .is_some_and(|keywords| has_keyword(keywords, KeywordKind::ImmuneToSpells))
                        && (sourced.entry.applies)(unit)
                })
                .map(|sourced| sourced.source.to_string())
                .collect();
            let mark = ImmuneMark {
                label: name_of(unit),
                own,
                side: match unit.zone {
                    Zone::Field { player, .. } => player,
                    _ => unit.controller,
                },
                lapses: immunity_lapses(state, unit),
                auras,
                slot: crate::zones::slot_of(state, unit),
            };
            (unit.id.clone(), mark)
        })
        .collect();
    let set = placed_cards(state)
        .into_iter()
        .filter(|placed| matches!(placed.zone, Zone::Field { .. }) && placed.card.set_as.is_some())
        .map(|placed| placed.card.id.clone())
        .collect();
    let aura_slots = marks
        .values()
        .flat_map(|mark: &ImmuneMark| mark.auras.iter())
        .filter_map(
            |aura| match find_instance(state, aura).map(|card| card.zone.clone()) {
                Some(Zone::Field { player, row, lane }) => Some((aura.clone(), (player, row, lane))),
                _ => None,
            },
        )
        .collect();
    ImmuneStep {
        marks,
        set,
        aura_slots,
    }
}

/// I21: lane-taking Spells, each with its ruling (R4508004), by itself, fusion (R43, R102) or copier.
const LANE_TAKERS: [(&str, &str); 2] = [
    // S+ #77: the state check swallows the hole's lane (R3554000).
    ("stinkyscapeplus-077", "R4508004"),
    // S+ #78: the slashed lane is exiled and voided (R3554002).
    ("stinkyscapeplus-078", "R4508004"),
];

/// I21, R9157006: VG #106 Lyra's Heroic option raising a bulwark over the 8 zones around her (R8846000).
const BRIGHT_BULWARK: &str = "brightBulwark";

/// I21, R9157006: two different zones touch, corners included, on the board's four rows as shown (R8846000).
fn touches(one: (PlayerId, Row, i32), other: (PlayerId, Row, i32)) -> bool {
    let depth = |(player, row, _): (PlayerId, Row, i32)| match (player, row) {
        (PlayerId::P1, Row::Backrow) => 0_i32,
        (PlayerId::P1, Row::Units) => 1,
        (PlayerId::P2, Row::Units) => 2,
        (PlayerId::P2, Row::Backrow) => 3,
    };
    one != other && (one.2 - other.2).abs() <= 1 && (depth(one) - depth(other)).abs() <= 1
}

/// I21: `card`'s running list is a Spell's: its face (its own now, else the record's) is printed as a Spell.
/// A face-down card runs as a Trap (M #99's row, R3806000): set as its list ended (`face_down`), as the step
/// began (`set`) or ends, announced or fired in it (`fired`, R4599002). Never
/// `restrictions::effect_is_from_spell`.
fn runs_a_spell(state: &GameState, card: &RunCard, set: &IndexSet<String>, fired: &IndexSet<&str>) -> bool {
    if card.face_down
        || card.def_id.is_empty()
        || crate::catalog::find_def(Some(state), &card.def_id).is_none()
    {
        return false;
    }
    let source_id = card.instance_id.as_deref();
    let source = source_id.and_then(|id| find_instance(state, id));
    if source_id.is_some_and(|id| set.contains(id) || fired.contains(id))
        || source.is_some_and(|card| card.set_as.is_some())
    {
        return false;
    }
    let radiant = source.map_or(card.radiant, |card| card.radiant);
    crate::faces::card_type_of_face(state, &card.def_id, radiant) == CardType::Spell
}

/// R5865909: the card `event` moves to another field zone, and that zone, if named.
fn field_move_to(event: &GameEvent) -> Option<(&str, (PlayerId, Row, i32))> {
    match event {
        GameEvent::ControlChanged {
            instance_id,
            controller,
            row,
            lane,
            ..
        } => Some((instance_id, (*controller, *row, *lane))),
        GameEvent::UnitMoved {
            instance_id,
            player,
            row,
            to_lane,
            ..
        } => Some((instance_id, (*player, *row, *to_lane))),
        GameEvent::Animated {
            player,
            instance_id,
            unit_lane,
            ..
        } => Some((instance_id, (*player, Row::Units, *unit_lane))),
        GameEvent::Deanimated {
            player,
            instance_id,
            backrow_lane,
            ..
        } => Some((instance_id, (*player, Row::Backrow, *backrow_lane))),
        GameEvent::Flickered {
            player,
            instance_id,
            row,
            lane,
            ..
        }
        | GameEvent::Summoned {
            player,
            instance_id,
            row,
            lane,
            ..
        } => Some((instance_id, (*player, *row, *lane))),
        _ => None,
    }
}

/// I21 (§6.1 Immune to Spells, R4453000): no Spell changes a Unit Immune to Spells on the field. An event is
/// the doing of the card the run record (`log`, `testkit::seams`, R5432000) says pushed it, none for a game
/// step; the state check's killerless `destroyed` is the first Spell list's that marked the Unit (§6.3
/// Destroy marks, §4.5 collects). While that card is a Spell (`runs_a_spell`), each event changing and naming
/// (`reached_ids`) a Unit immune at the start (`step`) is a finding, once per Unit, bar:
/// - a `controlChanged` or `bounced` after a board `swapped`, `rotated` or `rolledBack` in the same list, or
///   a restore's `radiantSet` (R4508001; R4454000, R4454002);
/// - a `bounced` after a `fused` making its kept card GIGA (R5359001);
/// - an `exiled` in a `LANE_TAKERS` list (R4508004) or after a board restore or replacement in it (R4599010,
///   R4599014);
/// - a `radiantSet` under Tears of the Kwzki Tree (R4508003, R4454001).
///
/// A card announced face-down or fired in the step runs as a Trap (R4599002). A Unit is free once moved off
/// the field (R4599015), Nerfed out of its immunity (R4604012), past its grants' turn start (R5575004) or
/// every aura card giving it left (R5560001) or was summoned onto where it stood then (R5865909), and while
/// each one that did neither stands on the other side, as both stood before the event (R5865909); a
/// `rolledBack` releases its sides' Units off the field at the end (R4604005, R4524001). Judged only if still
/// on the field and immune after the step, or gone with its own keywords immune; nothing without a `before`.
fn immune_reach_findings(
    step: &ImmuneStep,
    events: &[GameEvent],
    after: &GameState,
    log: &RunLog,
) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    if step.marks.is_empty() {
        return found;
    }
    let table = AuraTable::new(after);
    let judged: IndexSet<&str> = step
        .marks
        .iter()
        .filter(|(id, mark)| match find_instance(after, id) {
            Some(card) if matches!(card.zone, Zone::Field { .. }) => {
                table.unit_has(card, KeywordKind::ImmuneToSpells)
            }
            _ => mark.own,
        })
        .map(|(id, _)| id.as_str())
        .collect();
    if judged.is_empty() {
        return found;
    }
    // R4599002: cards announced face-down in the step, by played id too, and fired traps.
    let mut fired: IndexSet<&str> = IndexSet::new();
    for event in events {
        match event {
            GameEvent::CardAnnounced {
                instance_id,
                face_down: Some(true),
                ..
            }
            | GameEvent::TrapFired { instance_id, .. } => {
                fired.insert(instance_id);
            }
            GameEvent::CardPlayed {
                instance_id,
                former_id: Some(former),
                ..
            } if fired.contains(former.as_str()) => {
                fired.insert(instance_id);
            }
            _ => {}
        }
    }
    // R4508003: under Tears of the Kwzki Tree every card is Radiant (R3569000).
    let radiant_world = after.radiant_world == Some(true);
    // R4508001: the board move each list made so far, by span.
    let mut windows: IndexMap<usize, BoardMove> = IndexMap::new();
    let mut released: IndexSet<&str> = IndexSet::new();
    let mut started: Vec<(PlayerId, i32)> = PLAYER_IDS.into_iter().map(|player| (player, 0)).collect();
    let mut left: IndexSet<&str> = IndexSet::new();
    // R9157006: the zones each bulwark standing at the end makes Vanilla.
    let walls: Vec<(&str, Vec<ZoneSlot>)> = PLAYER_IDS
        .into_iter()
        .flat_map(|player| after.players[player].bulwarks.iter().flatten())
        .map(|wall| {
            (
                wall.anchor_id.as_str(),
                crate::effects::lanes::bulwark_zones(after, wall),
            )
        })
        .collect();
    // R9157006: where each card that arrived or moved in the step stands.
    let mut arrived: IndexMap<&str, (PlayerId, Row, i32)> = IndexMap::new();
    // R5865909: each aura card's zone, followed through the step's moves.
    let mut slots: IndexMap<&str, (PlayerId, Row, i32)> = step
        .aura_slots
        .iter()
        .map(|(aura, slot)| (aura.as_str(), *slot))
        .collect();
    // R5865909: the side each arrived or moved card stood on before the event judged, so a Spell's own steal
    // of an immune Unit is still a reach.
    let mut stood: IndexMap<&str, PlayerId> = IndexMap::new();
    for (at, event) in events.iter().enumerate() {
        if let Some((moved, (side, ..))) = at.checked_sub(1).and_then(|last| field_move_to(&events[last])) {
            stood.insert(moved, side);
        }
        // R5865909: a card arriving on an aura card's current zone stacks on it (R13), stopping it.
        if let GameEvent::Summoned {
            player,
            row,
            lane,
            instance_id,
            ..
        } = event
        {
            left.extend(
                slots
                    .iter()
                    .filter(|(aura, slot)| **slot == (*player, *row, *lane) && **aura != instance_id.as_str())
                    .map(|(aura, _)| *aura),
            );
        }
        // R5560001: an aura card transformed into another is gone.
        if let GameEvent::Transformed {
            instance_id,
            new_instance_id,
            ..
        } = event
            && instance_id != new_instance_id
        {
            left.insert(instance_id);
        }
        if let Some((moved, slot)) = field_move_to(event)
            && let Some(at) = slots.get_mut(moved)
        {
            *at = slot;
        }
        if let Some((moved, slot)) = field_move_to(event) {
            arrived.insert(moved, slot);
        }
        if let GameEvent::HeroicOption {
            instance_id, option, ..
        } = event
            && option == BRIGHT_BULWARK
        {
            // R9157006: a bulwark raised in the step, gone before it ends.
            let anchor = arrived.get(instance_id.as_str()).copied().or_else(|| {
                let card = find_instance(after, instance_id)?;
                crate::zones::slot_of(after, card).map(|slot| (slot.player, slot.row, slot.lane))
            });
            released.extend(
                step.marks
                    .iter()
                    .filter(|(_, mark)| {
                        anchor
                            .zip(mark.slot)
                            .is_some_and(|(at, slot)| touches(at, (slot.player, slot.row, slot.lane)))
                    })
                    .map(|(id, _)| id.as_str()),
            );
        }
        if let GameEvent::HookResolving { source_id, .. } = event {
            for (_, zones) in walls.iter().filter(|(anchor, _)| anchor == source_id) {
                let walled = |mark: &ImmuneMark| mark.slot.is_some_and(|slot| zones.contains(&slot));
                released.extend(
                    step.marks
                        .iter()
                        .filter(|(_, mark)| walled(mark))
                        .map(|(id, _)| id.as_str()),
                );
            }
        }
        // R5575004: released once every grant holding it has lapsed.
        if let GameEvent::TurnStarted { player, .. } = event {
            for (seat, count) in &mut started {
                *count += i32::from(seat == player);
            }
            released.extend(
                step.marks
                    .iter()
                    .filter(|(_, mark)| {
                        !mark.lapses.is_empty()
                            && mark.lapses.iter().all(|lapse| match *lapse {
                                Lapse::Turn => true,
                                Lapse::Started { player, starts } => started
                                    .iter()
                                    .any(|(seat, count)| *seat == player && *count >= starts),
                            })
                    })
                    .map(|(id, _)| id.as_str()),
            );
        }
        let span = log.span_at(at);
        // R5359001: a GIGA growth's bounces are the board's; the `fused` is not.
        if let Some(span) = span.filter(|_| grows_giga(after, event)) {
            windows.insert(span, BoardMove::Grow);
        }
        if let Some(window) = board_move(event) {
            if let Some(span) = span {
                windows.insert(span, window);
            }
            // R4604005: a restored Unit (R4524001) drops its starting keywords; one off the field is
            // released.
            if let GameEvent::RolledBack { sides, .. } = event {
                released.extend(
                    step.marks
                        .iter()
                        .filter(|(id, mark)| {
                            sides.contains(&mark.side)
                                && find_instance(after, id)
                                    .is_none_or(|card| !matches!(card.zone, Zone::Field { .. }))
                        })
                        .map(|(id, _)| id.as_str()),
                );
            }
            continue;
        }
        // R4599015: once off the field, a Unit's id names no field Unit.
        let leaving = leaves_the_field(event);
        // R4604012: a Nerf removing the immunity frees later reaches, but is itself judged first.
        let unimmune = loses_spell_immunity(event).or_else(|| {
            // R9157004: so does a new text in place, unless an aura holds the immunity.
            retexted(event).filter(|id| step.marks.get(*id).is_some_and(|mark| mark.auras.is_empty()))
        });
        let by = span.map(|span| &log.spans[span].by);
        let source = match (event, by) {
            // §6.3 Destroy only marks; the state check collects under its own step.
            (
                GameEvent::Destroyed {
                    instance_id,
                    killer_id: None,
                    ..
                },
                Some(SpanBy::Game(GameStep::StateCheck)),
            ) => log
                .marks_before(instance_id, at)
                .map(|mark| &mark.by)
                .find(|card| runs_a_spell(after, card, &step.set, &fired)),
            (_, Some(SpanBy::Card(card))) => {
                Some(card).filter(|card| runs_a_spell(after, card, &step.set, &fired))
            }
            _ => None,
        };
        let Some(source) = source else {
            released.extend(leaving);
            left.extend(leaving);
            released.extend(unimmune);
            continue;
        };
        let window = span.and_then(|span| windows.get(&span)).copied();
        let takes_lane = runs_listed(after, &LANE_TAKERS, source);
        for id in reached_ids(event) {
            let Some((id, mark)) = step.marks.get_key_value(id) else {
                continue;
            };
            let id = id.as_str();
            // R5865909: an aura gives Immune to Spells to its controller's Units alone.
            let side = stood.get(id).copied().unwrap_or(mark.side);
            let apart = |aura: &str| {
                stood
                    .get(aura)
                    .copied()
                    .or_else(|| step.aura_slots.get(aura).map(|(side, ..)| *side))
                    .is_some_and(|stands| stands != side)
            };
            let unaura = !mark.own
                && !mark.auras.is_empty()
                && mark
                    .auras
                    .iter()
                    .all(|aura| left.contains(aura.as_str()) || apart(aura));
            if released.contains(id) || !judged.contains(id) || unaura {
                continue;
            }
            let lawful = match event {
                // R4508001: a board move carries or bounces it; R5359001: so does GIGA.
                GameEvent::ControlChanged { .. } | GameEvent::Bounced { .. } => window.is_some(),
                // R4508001: Bogos Binted's Radiant restore (R4454002); R4508003: Tears of the Kwzki Tree.
                GameEvent::RadiantSet { .. } => window == Some(BoardMove::Restore) || radiant_world,
                // R4508004: a lost lane; R4599010, R4599014: a board restore or replacement.
                GameEvent::Exiled { .. } => {
                    takes_lane || matches!(window, Some(BoardMove::Restore | BoardMove::Replace))
                }
                _ => false,
            };
            if lawful {
                continue;
            }
            found.push(format!(
                "I21 Spell reached Immune to Spells: {} names {} on turn {} in {}'s run (§6.1, R4453000)",
                event.event_type().as_str(),
                mark.label,
                after.turn,
                source.def_id
            ));
            released.insert(id);
        }
        released.extend(leaving);
        left.extend(leaving);
        released.extend(unimmune);
    }
    found
}

/// I21, R4599015: the Unit an event moves off the field; later events miss it (R175, §6.1).
fn leaves_the_field(event: &GameEvent) -> Option<&str> {
    match event {
        GameEvent::Destroyed { instance_id, .. }
        | GameEvent::Exiled { instance_id, .. }
        | GameEvent::Bounced { instance_id, .. }
        | GameEvent::ShuffledIn { instance_id, .. } => Some(instance_id),
        _ => None,
    }
}

/// I21, R4604012: the Unit a `degraded` strips of Immune to Spells (Meditative #49.1's Cry).
fn loses_spell_immunity(event: &GameEvent) -> Option<&str> {
    match event {
        GameEvent::Degraded {
            instance_id,
            change:
                TuningChange::Keyword {
                    keyword,
                    added: false,
                    ..
                },
            ..
        } if keyword.kind() == KeywordKind::ImmuneToSpells => Some(instance_id),
        _ => None,
    }
}

/// I21, R9157004: the Unit an in-place `transformed` names: Vanilla'd (§6.3), or running a copied text
/// (R1850000).
fn retexted(event: &GameEvent) -> Option<&str> {
    match event {
        GameEvent::Transformed {
            instance_id,
            new_instance_id,
            ..
        } if instance_id == new_instance_id => Some(instance_id),
        _ => None,
    }
}

/// I23: a card's text in its record (§6.1, §6.3): definition (R77), Vanilla flag, `tuning` (costs in
/// `costMod`), hidden Nerfs (R1845000), `statsOverride` (§6.3; R1185002; R78, R175), copied or fused text
/// (`unit_text::UNIT_TEXT_KEY`: R1850000, R4440006) and granted keywords and abilities, which I23 judges as
/// text (§6.1, R5113000, R5653000).
#[derive(Clone, Debug, PartialEq)]
struct TextRecord {
    def_id: String,
    vanilla: bool,
    tuning: Option<Tuning>,
    hidden_nerfs: Option<i32>,
    stats_override: Option<AttackHealth>,
    unit_text: Option<Value>,
    granted_keywords: Vec<Keyword>,
    grants: Option<Vec<Grant>>,
    bulwarked: bool,
}

impl TextRecord {
    fn of(card: &CardInstance) -> TextRecord {
        TextRecord {
            def_id: card.def_id.clone(),
            vanilla: card.vanilla,
            tuning: card.tuning.clone(),
            hidden_nerfs: card.hidden_nerfs,
            stats_override: card.stats_override,
            unit_text: card
                .memory
                .get(crate::subsystems::unit_text::UNIT_TEXT_KEY)
                .cloned(),
            granted_keywords: card.granted_keywords.clone(),
            grants: card.grants.clone(),
            bulwarked: card.memory.contains_key(crate::effects::lanes::BULWARK_KEY),
        }
    }

    /// `card` wearing this text again. The granted keyword and ability lists stay as the step left them: a
    /// grant lapsing inside the step lets the card go unjudged (R4353000), as a lapsed aura does, and the
    /// record comparison still sees what the step left.
    fn put_on(&self, card: &CardInstance) -> CardInstance {
        let mut worn = CardInstance {
            def_id: self.def_id.clone(),
            vanilla: self.vanilla,
            tuning: self.tuning.clone(),
            hidden_nerfs: self.hidden_nerfs,
            stats_override: self.stats_override,
            ..card.clone()
        };
        let key = crate::subsystems::unit_text::UNIT_TEXT_KEY;
        match &self.unit_text {
            Some(text) => {
                worn.memory.insert(key.to_string(), text.clone());
            }
            None => {
                worn.memory.shift_remove(key);
            }
        }
        worn
    }

    /// The wire names of the fields `now` changed; gaining only `kept` keywords (R4609003) is no change, nor
    /// is a granted keyword its step's `keywordGranted` backs or a granted ability of its own
    /// (`grant_is_own`, R5653000, R23).
    fn differing(&self, now: &TextRecord, kept: &[&Keyword], own_def: &str) -> Vec<&'static str> {
        held_names(&[
            (self.def_id != now.def_id, "defId"),
            // R7770011: a fading bulwark gives the text back.
            (
                self.vanilla != now.vanilla && !(self.bulwarked && !now.bulwarked),
                "vanilla",
            ),
            (
                {
                    let (was, is) = (but_luck(self.tuning.as_ref()), but_luck(now.tuning.as_ref()));
                    was != is && !kept_grants_only(was.as_ref(), is.as_ref(), kept)
                },
                "tuning",
            ),
            (self.hidden_nerfs != now.hidden_nerfs, "hiddenNerfs"),
            (self.stats_override != now.stats_override, "statsOverride"),
            (self.unit_text != now.unit_text, "unitText"),
            (
                granted_keywords_differ(&self.granted_keywords, &now.granted_keywords, kept),
                "grantedKeywords",
            ),
            (
                grants_differ(self.grants.as_ref(), now.grants.as_ref(), own_def),
                "grants",
            ),
        ])
    }
}

/// I23 (R5113000, R6620000): layer 4's stored changes on a card (§10.4), held raw: a lapsing turn stamp
/// changes none of them.
#[derive(Clone, Debug, PartialEq)]
struct StatRecord {
    buffs: AttackHealth,
    turn_buff: Option<TurnBuff>,
    timed_buffs: Option<Vec<TimedBuff>>,
    attack_this_turn: Option<TurnAttack>,
}

impl StatRecord {
    fn of(card: &CardInstance) -> StatRecord {
        StatRecord {
            buffs: card.buffs,
            turn_buff: card.turn_buff.clone(),
            timed_buffs: card.timed_buffs.clone(),
            attack_this_turn: card.attack_this_turn,
        }
    }

    /// `card` with these stored buffs put back (R6620001): a timed grant lapsing inside the step unjudges it.
    fn put_on(&self, card: &CardInstance) -> CardInstance {
        CardInstance {
            buffs: self.buffs,
            turn_buff: self.turn_buff.clone(),
            timed_buffs: self.timed_buffs.clone(),
            attack_this_turn: self.attack_this_turn,
            ..card.clone()
        }
    }

    /// The fields `now` holds differently, by wire name: a backed buff is none, a set Attack always one.
    fn differing(&self, now: &StatRecord, backed: bool) -> Vec<&'static str> {
        held_names(&[
            (self.buffs != now.buffs && !backed, "buffs"),
            (self.turn_buff != now.turn_buff && !backed, "turnBuff"),
            (self.timed_buffs != now.timed_buffs && !backed, "timedBuffs"),
            (self.attack_this_turn != now.attack_this_turn, "attackThisTurn"),
        ])
    }
}

/// I23 (R6620000): the instance of the innermost card span over event `at`, else `None` (I21's reading).
fn runner_at(log: &RunLog, at: usize) -> Option<&str> {
    match log.span_at(at).map(|span| &log.spans[span].by) {
        Some(SpanBy::Card(card)) => card.instance_id.as_deref(),
        _ => None,
    }
}

/// I23: what pushed event `at`, for a finding.
fn run_label(log: &RunLog, at: usize) -> String {
    match log.span_at(at).map(|span| &log.spans[span].by) {
        Some(SpanBy::Card(card)) => match &card.instance_id {
            Some(id) => format!("{} ({id})", card.def_id),
            None if card.def_id.is_empty() => "a delayed effect".to_string(),
            None => format!("{} (gone)", card.def_id),
        },
        Some(SpanBy::Game(step)) => format!("the game's {step:?}"),
        None => "no run".to_string(),
    }
}

/// I23 (R5653000, R23): whether `grant` is the card's own text: its `<defId>#<key>` (R5696000) names
/// `own_def`; a grant with no `#` is not own.
fn grant_is_own(grant: &Grant, own_def: &str) -> bool {
    grant.grant.split_once('#').is_some_and(|(def, _)| def == own_def)
}

/// I23: whether `after`'s granted keywords differ from `before`'s beyond what the step's `keywordGranted`
/// events back (R4609003's `kept`): each `before` keyword strikes the first equal `after` one, leftovers
/// are additions, and an unmatchable `before` keyword is a removal. Each addition is struck by an unused
/// `kept` keyword; any leftover addition or any removal means the field differs.
fn granted_keywords_differ(before: &[Keyword], after: &[Keyword], kept: &[&Keyword]) -> bool {
    let mut working: Vec<Keyword> = after.to_vec();
    for keyword in before {
        let Some(at) = working.iter().position(|held| held == keyword) else {
            return true;
        };
        working.remove(at);
    }
    let mut kept: Vec<&Keyword> = kept.to_vec();
    for addition in &working {
        let Some(at) = kept.iter().position(|held| *held == addition) else {
            return true;
        };
        kept.remove(at);
    }
    false
}

/// I23 (R5653000, R23): whether `after`'s granted abilities differ from `before`'s beyond the card's own
/// grants: matched like `granted_keywords_differ`, each addition struck only when `grant_is_own` holds;
/// any leftover addition or any removal means the field differs.
fn grants_differ(before: Option<&Vec<Grant>>, after: Option<&Vec<Grant>>, own_def: &str) -> bool {
    let before: &[Grant] = before.map_or(&[], Vec::as_slice);
    let after: &[Grant] = after.map_or(&[], Vec::as_slice);
    let mut working: Vec<Grant> = after.to_vec();
    for grant in before {
        let Some(at) = working.iter().position(|held| held == grant) else {
            return true;
        };
        working.remove(at);
    }
    working.iter().any(|addition| !grant_is_own(addition, own_def))
}

/// I23, R6554000: a tuning less what Lucky and Unlucky cancelled, which settles in silence as either lands or a
/// face that prints one turns up; I30 judges it.
fn but_luck(tuning: Option<&Tuning>) -> Option<Tuning> {
    let bare = Tuning {
        luck_cancelled: None,
        ..tuning?.clone()
    };
    (bare != Tuning::default()).then_some(bare)
}

/// I23, R4609003: whether `now` is `was` plus `addKeywords` the step kept for good (R1870007, R4154202), a
/// grant of the card's own text that Immutable never stops (R23, R5226000), and no Buff.
fn kept_grants_only(was: Option<&Tuning>, now: Option<&Tuning>, kept: &[&Keyword]) -> bool {
    let was = was.cloned().unwrap_or_default();
    let now = now.cloned().unwrap_or_default();
    let before = was.add_keywords.clone().unwrap_or_default();
    let after = now.add_keywords.clone().unwrap_or_default();
    after.starts_with(&before)
        && after[before.len()..]
            .iter()
            .all(|keyword| kept.contains(&keyword))
        && Tuning {
            add_keywords: was.add_keywords.clone(),
            ..now
        } == was
}

/// I23: a card Immutable as the step begins (§6.1, R4353000).
#[derive(Clone, Debug)]
struct ImmutableMark {
    label: String,
    /// Its zone as the step begins; its record is held only if it is there after.
    zone: ZoneName,
    /// Whether its own keywords (`layers::card_keywords`, its "while" ones too) make it Immutable, judged out
    /// of I23's zones too.
    own: bool,
    /// R7619010: whether they do without the "while" ones, which are read again where it ends the step.
    own_fixed: bool,
    /// R8245000: the card as the step begins, kept only where `own` rests on a "while" keyword alone.
    while_only: Option<CardInstance>,
    /// R9131023: whether another card's aura alone makes it Immutable, on the field.
    aura_only: bool,
    /// R5166001: whether its own keywords keep it Immutable past R78's reset, for a summon or Flicker anew.
    reset_own: bool,
    /// R6158000: its side as the step begins.
    side: PlayerId,
    /// R6158000: whether its printed keywords make it Immutable.
    printed: bool,
    /// R7770012: whether only an N-turn or this-turn grant makes it Immutable, which no aura would hold.
    lapsing: bool,
    text: TextRecord,
    /// R6620000: its stored buffs.
    stats: StatRecord,
}

/// I23: the Immutable cards a step begins with, by instance id, and the Glitch's reset count then (R676).
#[derive(Clone, Debug)]
struct ImmutableStep {
    marks: IndexMap<String, ImmutableMark>,
    resets: Option<i32>,
    /// R9131023: the board as the step begins, kept only where a mark has `while_only` or `aura_only`.
    start: Option<Box<GameState>>,
}

/// R9131023: the field card an event took out of its place, or `None`.
fn left_its_place(event: &GameEvent) -> Option<&str> {
    match event {
        GameEvent::Destroyed { instance_id, .. }
        | GameEvent::EnteredGraveyard { instance_id, .. }
        | GameEvent::Exiled { instance_id, .. }
        | GameEvent::Bounced { instance_id, .. }
        | GameEvent::ShuffledIn { instance_id, .. }
        | GameEvent::Transformed { instance_id, .. }
        | GameEvent::ControlChanged { instance_id, .. }
        | GameEvent::UnitMoved { instance_id, .. } => Some(instance_id),
        _ => None,
    }
}

/// R9131023: whether `mark`, Immutable only by a "while" keyword, lost it in the step: without the cards
/// that had `left` their places by then, the board the step began with does not give it.
fn while_lapsed(step: &ImmutableStep, mark: &ImmutableMark, left: &IndexSet<&str>) -> bool {
    let (Some(card), Some(start)) = (&mark.while_only, &step.start) else {
        return false;
    };
    if left.is_empty() {
        return false;
    }
    let mut thinned = GameState::clone(start);
    for id in left.iter().filter(|id| **id != card.id) {
        if let Some(mut gone) = find_instance(&thinned, id).cloned() {
            crate::zones::remove_from_any_zone(&mut thinned, &mut gone);
        }
    }
    !immutable_by_keywords(&thinned, card, &own_keywords(&thinned, card))
}

/// R9131023: whether `id`, Immutable only by an aura, lost it in `events`: without the cards that had left
/// their places by then, or whose own run changed what they remember (S++ #40's stance), the board the step
/// began with does not give it.
fn aura_lapsed(
    step: &ImmutableStep,
    (id, mark): (&str, &ImmutableMark),
    events: &[GameEvent],
    after: &GameState,
) -> bool {
    let (true, Some(start)) = (mark.aura_only, &step.start) else {
        return false;
    };
    let turned = |source: &str| {
        let memory = |state: &GameState| find_instance(state, source).map(|card| card.memory.clone());
        memory(start) != memory(after)
    };
    let moved_on: IndexSet<&str> = events
        .iter()
        .filter_map(|event| match event {
            GameEvent::HookResolving { source_id, .. } if turned(source_id) => Some(source_id.as_str()),
            _ => left_its_place(event),
        })
        .filter(|source| *source != id)
        .collect();
    if moved_on.is_empty() {
        return false;
    }
    let mut thinned = GameState::clone(start);
    for source in moved_on {
        if let Some(mut gone) = find_instance(&thinned, source).cloned() {
            crate::zones::remove_from_any_zone(&mut thinned, &mut gone);
        }
    }
    let table = AuraTable::new(&thinned);
    find_instance(&thinned, id).is_some_and(|card| {
        !judged_keywords(&thinned, &table, card, mark.zone)
            .is_some_and(|keywords| immutable_by_keywords(&thinned, card, &keywords))
    })
}

/// I23 (R4353000): whether `keywords` make `card` Immutable: the keyword, or Indestructible on a Unit running
/// face or a text that says so (R9131000). Never via `layers::is_immutable`, `layers::immutable_by` or `restrictions`.
fn immutable_by_keywords(state: &GameState, card: &CardInstance, keywords: &[Keyword]) -> bool {
    has_keyword(keywords, KeywordKind::Immutable)
        || (has_keyword(keywords, KeywordKind::Indestructible)
            && crate::catalog::find_def(Some(state), &card.def_id).is_some()
            && (crate::faces::card_type_of_face(state, &card.def_id, card.radiant) == CardType::Unit
                || crate::scripts::flags_of(state, card).indestructible_is_immutable == Some(true)))
}

/// I23 (R4609000): the keywords I23 reads `card` by in `zone`, or `None` if unjudged (Dormant, R1839000;
/// face-down, `face_down_now`; off the field, hand and library, §6.3): the layers' on the field (§10.4), its
/// own in a hand or library (`layers::card_keywords`).
fn judged_keywords(
    state: &GameState,
    table: &AuraTable,
    card: &CardInstance,
    zone: ZoneName,
) -> Option<Vec<Keyword>> {
    if crate::slumber::is_slumbering(card) {
        return None;
    }
    match zone {
        ZoneName::Field => (!face_down_now(state, card)).then(|| table.unit_view(card).keywords),
        ZoneName::Hand | ZoneName::Library => Some(crate::layers::card_keywords(state, card)),
        _ => None,
    }
}

/// I23: `card`'s own keywords in `state`, its "while" ones (`conditional_keywords_of`) read there.
fn own_keywords(state: &GameState, card: &CardInstance) -> Vec<Keyword> {
    let mut own = crate::layers::card_keywords(state, card);
    own.extend(crate::layers::conditional_keywords_of(state, card));
    own
}

/// R7770012: whether `card`'s live N-turn and this-turn grants make it Immutable.
fn timed_immutable(state: &GameState, card: &CardInstance) -> bool {
    let timed = crate::effects::turn_buff::timed_buffs_of(state, card);
    let keywords: Vec<Keyword> = timed
        .iter()
        .flat_map(|held| held.keywords.iter().cloned())
        .chain(
            crate::effects::turn_buff::turn_buff_of(state, card)
                .into_iter()
                .flat_map(|held| held.keywords.iter().cloned()),
        )
        .collect();
    immutable_by_keywords(state, card, &keywords)
}

/// I23's start state: each field slot (piled or carried), hand or library card Immutable by
/// `judged_keywords`.
fn immutable_step(state: &GameState) -> ImmutableStep {
    let table = AuraTable::new(state);
    let marks: IndexMap<String, ImmutableMark> = placed_cards(state)
        .into_iter()
        .filter_map(|placed| {
            let zone = placed.zone.z();
            let keywords = judged_keywords(state, &table, placed.card, zone)?;
            if !immutable_by_keywords(state, placed.card, &keywords) {
                return None;
            }
            let own = own_keywords(state, placed.card);
            let mut fresh = placed.card.clone();
            crate::zones::reset_instance(&mut fresh);
            let mut kept = crate::layers::card_keywords(state, &fresh);
            kept.extend(crate::layers::conditional_keywords_of(state, &fresh));
            let own_now = immutable_by_keywords(state, placed.card, &own);
            let own_fixed = immutable_by_keywords(
                state,
                placed.card,
                &crate::layers::card_keywords(state, placed.card),
            );
            let mark = ImmutableMark {
                label: name_of(placed.card),
                zone,
                own: own_now,
                own_fixed,
                while_only: (own_now && !own_fixed).then(|| placed.card.clone()),
                aura_only: !own_now && zone == ZoneName::Field,
                reset_own: immutable_by_keywords(state, &fresh, &kept),
                side: placed.zone.player(),
                printed: immutable_by_keywords(
                    state,
                    placed.card,
                    &crate::layers::printed_keywords_of(state, placed.card),
                ),
                lapsing: timed_immutable(state, placed.card) && {
                    let bare = CardInstance {
                        timed_buffs: None,
                        turn_buff: None,
                        ..placed.card.clone()
                    };
                    !judged_keywords(state, &table, &bare, zone)
                        .is_some_and(|keywords| immutable_by_keywords(state, &bare, &keywords))
                },
                text: TextRecord::of(placed.card),
                stats: StatRecord::of(placed.card),
            };
            Some((placed.card.id.clone(), mark))
        })
        .collect();
    let start = marks
        .values()
        .any(|mark| mark.while_only.is_some() || mark.aura_only)
        .then(|| Box::new(state.clone()));
    ImmutableStep {
        marks,
        resets: state.resets,
        start,
    }
}

/// I23 (§6.1 Immutable, R23, R386, R4353000; R4609000): nothing changes the text of a card Immutable as the
/// step began (`step`) and after. Each event changing and naming one's text is a finding, once per card:
/// - a `transformed` (Vanilla, copied or fused text too), bar a Replace off the field (R35, R921, R177;
///   R4609001) and one in an exile or graveyard the step sent it to (R4783002, R427);
/// - a `degraded` or `upgraded`, bar a `none` change (R440, R4609001) and one in an exile or graveyard the
///   step sent it to, no longer Immutable by its own keywords (R4604011);
/// - a `fused` keeping it (Fuse-onto, R77); a card the step made is not in `step` (R4353003, R4609002).
///
/// A card the same instance in the same zone after keeps its `TextRecord` and `StatRecord`, bar a keyword
/// (R4609003) or buff its own run's events back (R6620000), its own granted ability (R5653000, R23) and
/// lawful resets (R4609002): `flickered` or `summoned` anew (R78) from then on, the whole step after a
/// `rolledBack` (R419, R4454002) or a Glitch (R676, R678). Radiant is never read (R23). Judged while
/// Immutable after the step with its starting record put back (R4353000, R6620001; not once a lone timed
/// grant lapsed, R7770012), or, gone from field,
/// hand and library, by its own keywords read where it now is (R7619010). Draws nothing. A secret grant's
/// disguise (`shown_to_opponent`, R5238001) is not in the record: it marks decoys as well as the target.
///
/// R5166001: a card summoned or flickered anew past R78's reset is judged by what the reset kept; one
/// summoned straight from a hand or library keeps its grants. R6158000: one past a restore of its side, by
/// its printed keywords. R9131023: one countered into a hand is reset as well, and one Immutable only "while"
/// is let go once the cards its keyword rested on left their places, one Immutable only by an aura once that
/// aura's card left or turned (`aura_lapsed`).
fn immutable_text_findings(
    step: &ImmutableStep,
    events: &[GameEvent],
    after: &GameState,
    log: &RunLog,
) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    if step.marks.is_empty() {
        return found;
    }
    let table = AuraTable::new(after);
    let judged: IndexSet<&str> = step
        .marks
        .iter()
        .filter(|(id, mark)| {
            // R7770012: its timed grant ran out in the step (not struck off); an Immutable it ends with came
            // after.
            if mark.lapsing
                && find_instance(after, id)
                    .is_some_and(|card| !timed_immutable(after, &mark.stats.put_on(card)))
            {
                return false;
            }
            let Some(worn) = find_instance(after, id).map(|card| mark.stats.put_on(&mark.text.put_on(card)))
            else {
                // R8245000: a card gone from the state, Immutable only "while", by its "while" keywords read
                // in `after` where it stood.
                return match &mark.while_only {
                    Some(start) => immutable_by_keywords(after, start, &own_keywords(after, start)),
                    None => mark.own,
                };
            };
            match judged_keywords(after, &table, &worn, worn.zone.z()) {
                Some(keywords) => immutable_by_keywords(after, &worn, &keywords),
                // R7619010: out of I23's zones, by its own keywords where it now is, a "while" one (VG #37
                // Ardan's Gauntlet) only if it still holds there.
                None => {
                    mark.own
                        && (mark.own_fixed
                            || immutable_by_keywords(after, &worn, &own_keywords(after, &worn)))
                }
            }
        })
        .map(|(id, _)| id.as_str())
        .collect();
    if judged.is_empty() {
        return found;
    }
    // The cards a finding named, whose record is not held again.
    let mut released: IndexSet<&str> = IndexSet::new();
    // R4609002: the cards reset in place, whose record is not held.
    let mut reset: IndexSet<&str> = IndexSet::new();
    // R4783002: cards the step sent to an exile or graveyard and not back (Immutable stops nothing there,
    // §6.3).
    let mut unjudged: IndexSet<&str> = IndexSet::new();
    // R5166001: cards the step put through R78's reset (a hand or library summon keeps its grants).
    let mut wiped: IndexSet<&str> = IndexSet::new();
    // R6158000: the sides a restore put back.
    let mut put_back: Vec<PlayerId> = Vec::new();
    // R9131023: the cards that have left their places so far.
    let mut left: IndexSet<&str> = IndexSet::new();
    for (at, event) in events.iter().enumerate() {
        let left_before = left.len();
        left.extend(left_its_place(event));
        let (id, lawful) = match event {
            // R4609001: a Replace in a hand or library, or (R4783002) in an exile or graveyard it was sent
            // to.
            GameEvent::Transformed {
                instance_id,
                new_instance_id,
                hidden_from,
                ..
            } => (
                instance_id,
                new_instance_id != instance_id
                    && (hidden_from.is_some() || unjudged.contains(instance_id.as_str())),
            ),
            // R4609001, R440: a change of nothing on a hidden card. R4604011: or one on a card sent to an
            // exile or graveyard whose granted Immutable the move reset (R78).
            GameEvent::Degraded {
                instance_id, change, ..
            }
            | GameEvent::Upgraded {
                instance_id, change, ..
            } => (
                instance_id,
                *change == TuningChange::None
                    || (unjudged.contains(instance_id.as_str())
                        && !find_instance(after, instance_id).is_some_and(|card| {
                            immutable_by_keywords(after, card, &crate::layers::card_keywords(after, card))
                        })),
            ),
            GameEvent::Fused {
                result_instance_id, ..
            } => (result_instance_id, false),
            // R4609002, R78: left the field and back, or back through Reborn.
            GameEvent::Flickered { instance_id, .. } | GameEvent::Summoned { instance_id, .. } => {
                if matches!(event, GameEvent::Flickered { .. }) {
                    wiped.insert(instance_id);
                }
                reset.insert(instance_id);
                unjudged.swap_remove(instance_id.as_str());
                continue;
            }
            // R9131023, R215: a countered play lands reset, in a hand too; R9131026: so does a bounced card.
            GameEvent::Countered { instance_id, .. } | GameEvent::Bounced { instance_id, .. } => {
                wiped.insert(instance_id);
                reset.insert(instance_id);
                continue;
            }
            // R9131026: and one an exile or graveyard gave back to a hand or library.
            GameEvent::AddedToHand { instance_id, .. } | GameEvent::ShuffledIn { instance_id, .. } => {
                if unjudged.swap_remove(instance_id.as_str()) {
                    reset.insert(instance_id);
                }
                continue;
            }
            GameEvent::RolledBack { sides, .. } => {
                put_back.extend(sides.iter().copied());
                continue;
            }
            // R676, R678: both.
            GameEvent::Glitched { .. } => {
                put_back.extend([PlayerId::P1, PlayerId::P2]);
                continue;
            }
            // R4783002: into a zone I23 does not judge.
            GameEvent::Exiled { instance_id, .. } | GameEvent::EnteredGraveyard { instance_id, .. } => {
                wiped.insert(instance_id);
                unjudged.insert(instance_id);
                continue;
            }
            _ => continue,
        };
        let Some((id, mark)) = step.marks.get_key_value(id) else {
            continue;
        };
        let id = id.as_str();
        // R5166001: a card summoned or flickered anew past R78's reset is judged by what the reset kept.
        let reset_away =
            reset.contains(id) && (mark.zone == ZoneName::Field || wiped.contains(id)) && !mark.reset_own;
        // R6158000: past a restore of its side, by its printed keywords.
        let restored_away = put_back.contains(&mark.side) && !mark.printed;
        if lawful || reset_away || restored_away || released.contains(id) || !judged.contains(id) {
            continue;
        }
        let gone_before: IndexSet<&str> = left.iter().take(left_before).copied().collect();
        if while_lapsed(step, mark, &gone_before) || aura_lapsed(step, (id, mark), &events[..at], after) {
            continue;
        }
        found.push(format!(
            "I23 Immutable text changed: {} names {} on turn {} (§6.1, R23, R386, R4353000)",
            event.event_type().as_str(),
            mark.label,
            after.turn
        ));
        released.insert(id);
    }
    // R4609002: a board restore or a Glitch re-deals what it reaches.
    let restored = after.resets != step.resets
        || events
            .iter()
            .any(|event| matches!(event, GameEvent::RolledBack { .. } | GameEvent::Glitched { .. }));
    if restored {
        return found;
    }
    // R6620000: each `buffed` and `keywordGranted` naming a marked card, and whether its own run pushed it.
    let backing: Vec<(usize, &str, Option<&Keyword>, bool)> = events
        .iter()
        .enumerate()
        .filter_map(|(at, event)| {
            let (id, keyword) = match event {
                GameEvent::Buffed { instance_id, .. } => (instance_id.as_str(), None),
                GameEvent::KeywordGranted {
                    instance_id,
                    keyword,
                    lost: None,
                } => (instance_id.as_str(), Some(keyword)),
                _ => return None,
            };
            step.marks
                .contains_key(id)
                .then(|| (at, id, keyword, runner_at(log, at) == Some(id)))
        })
        .collect();
    for (id, mark) in &step.marks {
        let id = id.as_str();
        if !judged.contains(id) || released.contains(id) || reset.contains(id) {
            continue;
        }
        let Some(card) = find_instance(after, id) else {
            continue;
        };
        if card.zone.z() != mark.zone || while_lapsed(step, mark, &left) {
            continue;
        }
        let naming: Vec<&(usize, &str, Option<&Keyword>, bool)> =
            backing.iter().filter(|(_, named, ..)| *named == id).collect();
        // R4609003, R6620000: the keywords its own run kept on it.
        let kept: Vec<&Keyword> = naming
            .iter()
            .filter(|(.., own)| *own)
            .filter_map(|(_, _, keyword, _)| *keyword)
            .collect();
        // R6620000: a buff is backed only if every event naming it is its own run's.
        let foreign = naming.iter().find(|(.., own)| !*own).map(|(at, ..)| *at);
        if aura_lapsed(
            step,
            (id, mark),
            &events[..foreign.unwrap_or(events.len())],
            after,
        ) {
            continue;
        }
        // R7767009: a hand card's own growth is silent (R440), so its own run in the step backs it.
        let grew_in_hand = naming.is_empty()
            && card.zone.z() == ZoneName::Hand
            && crate::hand_growth::hand_growth_of(after, card).is_some()
            && log
                .spans
                .iter()
                .any(|span| matches!(&span.by, SpanBy::Card(run) if run.instance_id.as_deref() == Some(id)));
        let backed = (!naming.is_empty() && foreign.is_none()) || grew_in_hand;
        let mut changed = mark.text.differing(&TextRecord::of(card), &kept, &card.def_id);
        changed.extend(mark.stats.differing(&StatRecord::of(card), backed));
        if !changed.is_empty() {
            let by = foreign.map_or_else(String::new, |at| {
                format!("; {} pushed event {at} naming it", run_label(log, at))
            });
            found.push(format!(
                "I23 Immutable record changed: {} holds a different {} after the step on turn {}, with no \
                 transformed, degraded, upgraded or fused naming it (§6.1, R23, R4353000); only its own run \
                 backs a keyword or a buff (R5113000, R6620000){by}",
                mark.label,
                changed.join(", "),
                after.turn
            ));
        }
    }
    found
}

/// I22: what bars a field card as a `target` pick, read off the board (§6.1, §10.5 step 1).
#[derive(Clone, Copy, Debug)]
struct PickBars {
    /// Dormant: nothing targets it (R1839000).
    dormant: bool,
    /// Face-up and Evasive through the layers (R4353002).
    evasive: bool,
    /// Face-up and Immune to Spells through the layers (R450).
    immune: bool,
}

impl PickBars {
    /// Whether a bar holds whatever the source; the slash's (R3554003) is judged per source.
    fn any(self) -> bool {
        self.dormant || self.evasive || self.immune
    }
}

/// I22 (R1487000, R4353002): an unflipped, unrevealed Trap or Field Trap, set ones too; its keywords sleep.
fn face_down_now(state: &GameState, card: &CardInstance) -> bool {
    crate::catalog::TRAP_TYPES.contains(&crate::faces::card_type_of(state, card))
        && card.face_up != Some(true)
        && card.revealed != Some(true)
}

/// I22: the barred field cards among `picks` in pick order, read once via one lazy aura table; on a slashed
/// board every field card, as a source may stand across the slash from it (R3554003).
fn barred_picks<'p>(
    state: &GameState,
    picks: impl IntoIterator<Item = &'p Selection>,
) -> IndexMap<String, PickBars> {
    let named: IndexSet<&str> = picks
        .into_iter()
        .filter_map(|pick| match pick {
            Selection::Instance { instance_id } => Some(instance_id.as_str()),
            _ => None,
        })
        .collect();
    let on_field: Vec<&CardInstance> = named
        .into_iter()
        .filter_map(|id| find_instance(state, id))
        .filter(|card| matches!(card.zone, Zone::Field { .. }))
        .collect();
    if on_field.is_empty() {
        return IndexMap::new();
    }
    let auras = AuraTable::new(state);
    on_field
        .into_iter()
        .filter_map(|card| {
            let face_up = !face_down_now(state, card);
            let bars = PickBars {
                dormant: crate::slumber::is_slumbering(card),
                evasive: face_up && auras.unit_has(card, KeywordKind::Evasive),
                immune: face_up && auras.unit_has(card, KeywordKind::ImmuneToSpells),
            };
            (bars.any() || state.slashed_lane.is_some()).then(|| (card.id.clone(), bars))
        })
        .collect()
}

/// I22: why `source` may not aim at a card `bars` describes, with the ruling, or `None`. Dormant bars all
/// (R1839000); Evasive a Spell or Field Spell read as R781001 reads it (a face-down Spell aims as one,
/// R4353002); Immune to Spells a Spell read where it is (E35, R450), face-down being a Trap; last, `pick`,
/// when given, across the slash from it, face-down too (R3554003).
fn source_barred(
    state: &GameState,
    source: Option<&CardInstance>,
    bars: PickBars,
    pick: Option<&str>,
) -> Option<(&'static str, &'static str)> {
    if bars.dormant {
        return Some(("a Dormant card, which nothing targets", "R1839000"));
    }
    let source = source?;
    let aims_as = match source.zone {
        Zone::Field { row: Row::Units, .. } => CardType::Unit,
        _ => crate::faces::card_type_of_face(state, &source.def_id, source.radiant),
    };
    if bars.evasive && matches!(aims_as, CardType::Spell | CardType::FieldSpell) {
        return Some((
            "an Evasive card in play, which no Spell or Field Spell targets",
            "R4353002",
        ));
    }
    if bars.immune && crate::faces::card_type_of(state, source) == CardType::Spell {
        return Some(("a card Immune to Spells, which no Spell targets", "R450"));
    }
    let pick = pick.and_then(|id| find_instance(state, id))?;
    (!crate::geometry::reaches(state, Some(source), pick)).then_some((
        "a card across the slash, on the other half from its source",
        "R3554003",
    ))
}

/// I22: each random `target` draw's picks (`testkit::seams`), judged on its state (R452, R1200).
pub fn target_draw_findings(draw: &TargetDraw) -> Vec<String> {
    let (under, drawn_by) = match draw.by {
        TargetDrawBy::RandomCast => ("a random cast", "R452"),
        TargetDrawBy::Mayor => ("a Mayor", "R1200"),
    };
    let source = draw.source.as_ref();
    barred_picks(&draw.state, &draw.picks)
        .into_iter()
        .filter_map(|(id, bars)| {
            let (what, rule) = source_barred(&draw.state, source, bars, Some(&id))?;
            Some(format!(
                "I22 unlawful random target: {} drew {} for {} on turn {} under {under}: {what} ({rule}, {drawn_by})",
                source.map_or_else(|| "no card".to_string(), name_of),
                card_label(&draw.state, &id),
                draw.seat,
                draw.state.turn,
            ))
        })
        .collect()
}

/// I22: each `target` pick a listed play or activation of `viewer`'s declares is one its source may aim at
/// (§10.5 step 1, R450), matched by `play_choices::targeting_decls_of`; only `target` declarations are judged
/// (a Spell may Tribute its own Evasive Unit). None under a Mayor (R1200) or face-down (R1044). The slash
/// judges activations alone: a play takes its half as it resolves (R3554004).
pub fn listed_target_findings(state: &GameState, viewer: PlayerId, legal: &[ActionBody]) -> Vec<String> {
    if crate::random_targets::targets_random(state) {
        return Vec::new();
    }
    let barred = barred_picks(
        state,
        legal.iter().flat_map(|body| match body {
            ActionBody::Play {
                targets: Some(targets),
                face_down: None,
                ..
            }
            | ActionBody::Activate {
                targets: Some(targets),
                ..
            } => targets.as_slice(),
            _ => &[],
        }),
    );
    if barred.is_empty() {
        return Vec::new();
    }
    let mut found: IndexSet<String> = IndexSet::new();
    let names_barred = |targets: &[Selection], halves: bool| {
        targets.iter().any(|pick| match pick {
            Selection::Instance { instance_id } => {
                barred.get(instance_id).is_some_and(|bars| halves || bars.any())
            }
            _ => false,
        })
    };
    for body in legal {
        let (verb, source, targets, decls, halves) = match body {
            ActionBody::Play {
                instance_id,
                targets: Some(targets),
                modes,
                face_down: None,
                ..
            } if names_barred(targets, false) => {
                let (Some(card), Some(play)) =
                    (find_instance(state, instance_id), PlayAction::from_body(body))
                else {
                    continue;
                };
                let face = crate::play_choices::face_for_action(state, viewer, card, &play);
                let modes = modes.as_deref().unwrap_or(&[]);
                let decls =
                    crate::play_choices::targeting_decls_of(state, viewer, &face, targets, modes, None);
                ("play", face, targets, decls, false)
            }
            ActionBody::Activate {
                instance_id,
                ability,
                targets: Some(targets),
                modes,
                ..
            } if names_barred(targets, true) => {
                let Some(card) = find_instance(state, instance_id) else {
                    continue;
                };
                let abilities = crate::subsystems::activate::abilities_of(state, card);
                let Some(decl) = (match ability {
                    Some(ability) => abilities.into_iter().find(|decl| decl.id == *ability),
                    None => abilities.into_iter().next(),
                }) else {
                    continue;
                };
                let modes = modes.as_deref().unwrap_or(&[]);
                let decls = crate::play_choices::targeting_decls_of(
                    state,
                    viewer,
                    card,
                    targets,
                    modes,
                    Some(decl.targets.as_slice()),
                );
                ("activation", card.clone(), targets, decls, true)
            }
            _ => continue,
        };
        for (pick, decl) in targets.iter().zip(decls) {
            let (Selection::Instance { instance_id }, Some(_)) = (pick, decl) else {
                continue;
            };
            let Some(bars) = barred.get(instance_id) else {
                continue;
            };
            let pick = halves.then_some(instance_id.as_str());
            if let Some((what, rule)) = source_barred(state, Some(&source), *bars, pick) {
                found.insert(format!(
                    "I22 unlawful listed target: {viewer}'s {verb} of {} offers {} on turn {}: {what} ({rule})",
                    name_of(&source),
                    card_label(state, instance_id),
                    state.turn
                ));
            }
        }
    }
    found.into_iter().collect()
}

/// I22: each option an open `target` prompt offers is one its source may aim at (R450, R3554003;
/// `prompts::open_prompt`).
pub fn offered_target_findings(state: &GameState) -> Vec<String> {
    let Some(pending) = state
        .pending
        .as_ref()
        .filter(|pending| pending.kind == PromptKind::Target)
    else {
        return Vec::new();
    };
    let barred = barred_picks(state, pending.options.iter().map(|option| &option.selection));
    if barred.is_empty() {
        return Vec::new();
    }
    let source = pending
        .resume
        .instance_id
        .as_deref()
        .and_then(|id| find_instance(state, id));
    barred
        .into_iter()
        .filter_map(|(id, bars)| {
            let (what, rule) = source_barred(state, source, bars, Some(&id))?;
            Some(format!(
                "I22 unlawful target offered: prompt {} of {} offers {} to {} on turn {}: {what} ({rule})",
                pending.id,
                source.map_or_else(|| pending.resume.def_id.clone(), name_of),
                card_label(state, &id),
                pending.player_id,
                state.turn
            ))
        })
        .collect()
}

/// The events that take a card out of a zone and name the definition it left as (`Lineage::gone_as`).
const LEAVING_EVENTS: [&str; 7] = [
    "destroyed",
    "exiled",
    "burned",
    "discarded",
    "bounced",
    "held",
    "libraryOverflow",
];

/// Where a card an id names stands for one viewer (`standing_of`'s answer).
struct Standing {
    reads: bool,
    where_: String,
}

/// Whether this viewer reads the card an id names: a held card unless hidden, a vanished one by its
/// successor, else as below; an unknown id vouches for nothing.
fn standing_of(
    state: &GameState,
    held: &IndexSet<String>,
    viewer: PlayerId,
    ids: &IndexMap<String, String>,
    lineage: &Lineage,
    start: &str,
) -> Option<Standing> {
    let mut id: &str = start;
    for _hops in 0..=lineage.next.len() {
        if let Some(where_) = ids.get(id) {
            return Some(Standing {
                reads: false,
                where_: where_.clone(),
            });
        }
        if held.contains(id) {
            return Some(Standing {
                reads: true,
                where_: "a pile it reads".to_string(),
            });
        }
        if lineage.unread.contains(id) {
            return Some(Standing {
                reads: false,
                where_: format!("a pile {viewer} could not read when it was transformed"),
            });
        }
        let Some(successor) = lineage.next.get(id) else {
            // R316, #562: a card a full library refused before it existed, copying nothing, was never hidden.
            if lineage.never_made.contains(id) {
                return Some(Standing {
                    reads: true,
                    where_: "no pile (it was never created)".to_string(),
                });
            }
            // R1853003, R1861000: a card sold at the Marketplace was named to both seats.
            if lineage.sold.contains(id) {
                return Some(Standing {
                    reads: true,
                    where_: "no pile (it was sold, publicly)".to_string(),
                });
            }
            // R9131026: a Glitch took it off the field, face-up, as a delayed effect of its may still say.
            if lineage.acted.contains(id) {
                return Some(Standing {
                    reads: true,
                    where_: "no pile (it was face-up on the field)".to_string(),
                });
            }
            let defs = lineage.ties.get(id)?;
            // R1074000: in a duel, a card the log last shows in a hand, token or not, was passed out of it.
            if let Some(&holder) = lineage.in_hand.get(id) {
                return Some(Standing {
                    reads: holder == viewer,
                    where_: format!("{holder}'s hand, which it was passed out of"),
                });
            }
            // R11: a vanished token was public as it went, judged by what it left as; any other card in no
            // pile went unseen (R676, R678) and stays hidden.
            let token = match lineage.gone_as.get(id) {
                Some(def) => is_token_def(state, def, viewer),
                None => defs.iter().all(|def| is_token_def(state, def, viewer)),
            };
            return Some(Standing {
                reads: token,
                where_: "no pile (it ceased to exist)".to_string(),
            });
        };
        id = successor.as_str();
    }
    None
}

/// Whether `def_id` is a token's definition. A match-made one (R77's Fuse, a craft) a Glitch's reset (R676)
/// dropped from `transient_defs` is rebuilt from its id on a scratch copy, as C+ #29 does (R179); one that
/// cannot be (a digest, R468) is no token and stays hidden.
fn is_token_def(state: &GameState, def_id: &str, viewer: PlayerId) -> bool {
    if let Some(def) = crate::catalog::find_def(Some(state), def_id) {
        return def.token;
    }
    let mut scratch = state.clone();
    crate::subsystems::fuse::rebuild_fused_def(&mut scratch, def_id, viewer).is_some_and(|def| def.token)
}

/// The hidden set, from the zones, never `view_for`'s rules: the rival's hand and Resource tray while live
/// (R434, R1840000), both libraries (§9.1), its face-down traps and cards being set, mulligan returns and
/// former ids (R227); less each definition the viewer reads through a card.
/// R8688000: the card behind a place-keyed option (R5239008).
fn offered_card<'a>(prompt: Option<&'a PendingChoice>, mode: &str) -> Option<&'a str> {
    let at: usize = mode
        .strip_prefix(crate::effects::choose::OFFER_OPTION_PREFIX)?
        .parse()
        .ok()?;
    prompt?
        .resume
        .data
        .get(crate::effects::choose::DISCOVER_OFFERS_KEY)?
        .as_array()?
        .get(at)?
        .as_str()
}

fn hidden_from(state: &GameState, viewer: PlayerId) -> HiddenSet {
    let mut ids: IndexMap<String, String> = IndexMap::new();
    let mut defs: IndexMap<String, String> = IndexMap::new();
    let mut bare: IndexSet<String> = IndexSet::new();
    let mut hide =
        |ids: &mut IndexMap<String, String>, id: &str, def_id: &str, where_: String, with_def: bool| {
            ids.insert(id.to_string(), where_.clone());
            if with_def {
                defs.insert(def_id.to_string(), where_);
            }
        };
    let rival = opponent_of(viewer);
    if state.result.is_none() && !crate::revealed_hand::hand_revealed_to(state, rival, viewer) {
        // R5865300: but a card revealed one at a time.
        for card in &state.players[rival].hand {
            if crate::revealed_hand::hand_card_revealed_to(state, card, viewer) {
                continue;
            }
            hide(&mut ids, &card.id, &card.def_id, format!("{rival}'s hand"), true);
        }
    }
    for player in PLAYER_IDS {
        let side = &state.players[player];
        // R312: the owner reads a library card's definition only as `knownAs` records it, below.
        for card in &side.library {
            hide(
                &mut ids,
                &card.id,
                &card.def_id,
                format!("{player}'s library"),
                true,
            );
        }
        // R10742012: one lying on a unit zone is as hidden.
        let in_units = crate::zones::lying_on_unit_zones_of(state, player);
        for card in side.backrow.iter().flatten().chain(in_units) {
            if !face_down_to(state, card, viewer) {
                continue;
            }
            hide(
                &mut ids,
                &card.id,
                &card.def_id,
                format!("{player}'s face-down trap"),
                true,
            );
            bare.insert(card.id.clone());
        }
        // B5 E21: cards under a backrow top keep its zone, so a Trap there is face-down, never a bare target.
        for card in side.backrow_piles.iter().flatten().flatten() {
            if face_down_to(state, card, viewer) {
                hide(
                    &mut ids,
                    &card.id,
                    &card.def_id,
                    format!("{player}'s dormant face-down trap"),
                    true,
                );
            }
        }
        for card in &side.resolving {
            if set_face_down_by(state, card, viewer) {
                hide(
                    &mut ids,
                    &card.id,
                    &card.def_id,
                    format!("{player}'s card being set face-down"),
                    true,
                );
            }
        }
    }
    // The viewer's own mulligan returns are its opening hand, which it read (R224).
    for card in awaiting_shuffle(state) {
        hide(
            &mut ids,
            &card.id,
            &card.def_id,
            "a mulligan return awaiting its shuffle".to_string(),
            card.owner != Some(viewer),
        );
    }

    // §10.8: the viewer's own prompt offers what it may choose among, a revealed library card included.
    let mut offered_bare: IndexSet<String> = IndexSet::new();
    let prompt: Option<&PendingChoice> = match &state.pending {
        Some(pending) if pending.player_id == viewer => Some(pending),
        _ => crate::setup::mulligan_prompt_for(state, viewer),
    };
    for option in prompt.map(|prompt| prompt.options.as_slice()).unwrap_or(&[]) {
        match &option.selection {
            Selection::Mode { option: mode } => {
                defs.shift_remove(mode);
                // R8688000: the card a past version or a Discover place stands for is the option drawn.
                if crate::catalog::split_past_id(mode).is_some() {
                    defs.shift_remove(crate::catalog::past_card_of(mode));
                }
                if let Some(behind) = offered_card(prompt, mode) {
                    defs.shift_remove(crate::catalog::past_card_of(behind));
                }
                // R8688001: so is the card a face declares the option stands for (`Script.mode_cards`).
                if let Some((card, _)) =
                    prompt.and_then(|prompt| crate::view_for::mode_card_of(state, prompt, mode))
                {
                    defs.shift_remove(card);
                }
            }
            Selection::Craft { recipe } => {
                // R880: a `craft` option's recipe definition is readable to its holder (§10.8).
                defs.shift_remove(&crate::subsystems::craft::craft_id(recipe));
            }
            Selection::Instance { instance_id } => {
                // R177: a face-down trap's id shows only as that option's `instanceId`; its definition never.
                if bare.contains(instance_id) {
                    offered_bare.insert(instance_id.clone());
                    continue;
                }
                ids.shift_remove(instance_id);
                if let Some(card) = find_instance(state, instance_id) {
                    defs.shift_remove(&card.def_id);
                }
            }
            _ => {}
        }
    }

    // R227, R177: an id a card had before is that card, so it is hidden wherever the card is.
    let lineage = lineage_of(state, viewer);
    // A chain's end counts too (a card that ceased to exist unread).
    let held: IndexSet<String> = cards_of(state).into_iter().map(|card| card.id.clone()).collect();
    let chained: IndexSet<String> = lineage
        .next
        .keys()
        .cloned()
        .chain(lineage.unread.iter().cloned())
        .chain(lineage.ties.keys().cloned())
        .collect();
    for id in chained {
        if held.contains(&id) {
            continue;
        }
        let standing = if ids.contains_key(&id) {
            None
        } else {
            standing_of(state, &held, viewer, &ids, &lineage, &id)
        };
        if let Some(standing) = standing
            && !standing.reads
        {
            ids.insert(id, format!("{} (a former id)", standing.where_));
        }
    }

    // R1853001, R1881006: a definition on a lot offered to the viewer is public, whatever shares it.
    for offer in state.marketplace.iter().flat_map(|market| market.offers.iter()) {
        if offer.owner.is_none_or(|owner| owner == viewer) {
            defs.shift_remove(&offer.def_id);
        }
    }

    // Definitions on readable cards are public: unhidden cards, an Echo's Spell (R399), a swap's Book (R671).
    for card in cards_of(state) {
        if ids.contains_key(&card.id) {
            continue;
        }
        defs.shift_remove(&card.def_id);
        if let Some(copy) = crate::subsystems::copied_text::copied_text_of(state, card) {
            defs.shift_remove(&copy.def_id);
        }
        for enchantment in card.enchantments.iter().flatten() {
            if let Enchantment::SwapsBook { from } = enchantment {
                defs.shift_remove(from);
            }
        }
        // R1852005, R5865314: a Starship's pieces (R1852000) and a card's tracked plays, each face-up.
        for piece in crate::starship::starship_pieces_of(card) {
            defs.shift_remove(&piece.def_id);
        }
        for play in card.tracked_plays.iter().flatten() {
            defs.shift_remove(&play.def_id);
        }
        // R3291000, R468: a fused card's abilities name their ingredients (`ActivationView.printedOn`).
        for source in &crate::scripts::script_of(state, card).activation_sources {
            defs.shift_remove(&source.def_id);
        }
        // R1956001: a Created card's owner is told its creator (`CardView.createdBy`), read off the card.
        if card.owner == viewer
            && let Some(generator) = state.generators.get(&card.id)
        {
            defs.shift_remove(generator);
        }
        // R8748000: and each seat that could read the card's maker as it made it, that maker.
        if let Some(maker) = state.makers.get(&card.id)
            && maker.readers.contains(&viewer)
        {
            defs.shift_remove(&maker.card);
        }
    }
    // R311, R312: the viewer's own library reads as it was shown going in, and a card never shown not at all.
    for card in &state.players[viewer].library {
        if let Some(known_as) = &card.known_as {
            defs.shift_remove(&known_as.def_id);
        }
    }
    // Every card the log names that the viewer reads where it is now, as the engine's events named it.
    for (id, tied) in &lineage.ties {
        if standing_of(state, &held, viewer, &ids, &lineage, id).is_some_and(|standing| standing.reads) {
            for def in tied {
                defs.shift_remove(def);
            }
        }
    }
    HiddenSet {
        ids,
        defs,
        bare,
        offered_bare,
    }
}

/// R466: a `stolen` event reads openly to a viewer who could read the card where it was taken from.
fn readable_where_taken(event: &GameEvent, viewer: PlayerId) -> bool {
    let GameEvent::Stolen {
        from,
        zone,
        readable_from,
        ..
    } = event
    else {
        return false;
    };
    if let Some(readable_from) = readable_from {
        return readable_from.contains(&viewer);
    }
    if *zone == ZoneName::Graveyard || *zone == ZoneName::Exile || *zone == ZoneName::Resolving {
        return true;
    }
    *zone == ZoneName::Hand && *from == viewer
}

/// R1852003, R1852005: a launch publicly names its Starship's pieces (R78); dropped from the view's copy,
/// only what `view_for` added is scanned.
fn drop_launched_pieces(shown: &mut Value, launched: &[String]) {
    if let Some(Value::Array(pieces)) = shown.get_mut("pieces") {
        pieces.retain(|piece| {
            !piece
                .as_str()
                .is_some_and(|def| launched.iter().any(|named| named == def))
        });
    }
}

/// R1852000, R1852005: a fusion publicly names its dead piece's definition, whatever became of it since
/// (Classic+ #35); dropped as a launch's are, its id still scanned.
fn drop_fused_piece(shown: &mut Value, piece_def: &str) {
    if let Some(object) = shown.as_object_mut()
        && object.get("defId").and_then(Value::as_str) == Some(piece_def)
    {
        object.remove("defId");
    }
}

/// Every string and object inside `value`, with the path it was found at. Values only, never keys.
fn walk(
    value: &Value,
    path: &str,
    on_string: &mut dyn FnMut(&str, &str),
    on_object: &mut dyn FnMut(&Map<String, Value>),
) {
    match value {
        Value::String(text) => on_string(text, path),
        Value::Array(items) => {
            for (at, item) in items.iter().enumerate() {
                walk(item, &format!("{path}[{at}]"), on_string, on_object);
            }
        }
        Value::Object(object) => {
            on_object(object);
            for (key, item) in object {
                walk(item, &format!("{path}.{key}"), on_string, on_object);
            }
        }
        _ => {}
    }
}

/// `walk` with no string callback: every object inside `value`, parents first. Builds no paths.
fn walk_objects(value: &Value, on_object: &mut dyn FnMut(&Map<String, Value>)) {
    match value {
        Value::Array(items) => {
            for item in items {
                walk_objects(item, on_object);
            }
        }
        Value::Object(object) => {
            on_object(object);
            for item in object.values() {
                walk_objects(item, on_object);
            }
        }
        _ => {}
    }
}

fn strings_of(values: &[Option<&Value>]) -> Vec<String> {
    values
        .iter()
        .filter_map(|value| value.and_then(Value::as_str).map(str::to_string))
        .collect()
}

/// What follows `prefix` and an index `<n>]` in `at`, by hand (no regex crate, SURFACE §8).
fn past_index<'a>(at: &'a str, prefix: &str) -> Option<&'a str> {
    let (index, tail) = at.strip_prefix(prefix)?.split_once(']')?;
    (!index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit())).then_some(tail)
}

/// Whether `at` is `view.pending.options[<n>].instanceId`.
fn is_pending_option_instance_id(at: &str) -> bool {
    past_index(at, "view.pending.options[") == Some(".instanceId")
}

/// Whether `at` is `view.hiddenTargets[<n>].instanceId` (R3777001).
fn is_hidden_target_instance_id(at: &str) -> bool {
    past_index(at, "view.hiddenTargets[") == Some(".instanceId")
}

/// Whether `at` is `view.jlards.premoves[<n>].targets[<m>].instanceId` (R10370006).
fn is_premove_target_instance_id(at: &str) -> bool {
    past_index(at, "view.jlards.premoves[").and_then(|tail| past_index(tail, ".targets["))
        == Some(".instanceId")
}

/// R10370006: `view.hiddenTargets` names `id` once, with the backrow zone it is the top card of.
fn is_placed_hidden_target(state: &GameState, view: &PlayerView, id: &str) -> bool {
    let mut entries = view
        .hidden_targets
        .iter()
        .flatten()
        .filter(|entry| entry.instance_id == id);
    let (Some(entry), None) = (entries.next(), entries.next()) else {
        return false;
    };
    let crate::wire::ZoneRef { player, row, lane } = entry.zone;
    row == Row::Backrow
        && crate::zones::card_at(state, ZoneSlot { player, row, lane }).is_some_and(|card| card.id == id)
}

/// §19.6: `at` names a pile or a card of the Jlore Jlards shop, or a card bought from it: public, wherever a copy
/// now is.
fn is_public_shop_card(at: &str) -> bool {
    at.ends_with(".pile")
        || at.starts_with("view.jlards.piles[")
        || at.starts_with("view.jlards.you.bought[")
        || at.starts_with("view.jlards.opponent.bought[")
}

/// R8688001: `at` is a `modeCards` entry's card, script data whatever is hidden.
fn is_declared_mode_card(at: &str) -> bool {
    at.contains(".modeCards.") && at.ends_with(".defId")
}

/// I6 for one seat and state: `view_for` and `legal_actions` name no card it may not read (§10.8) but a
/// face-down trap's bare id `legal` offers (R177), also in `hiddenTargets` (R3777001) or a premove targets (R10370006).
pub fn hidden_information_violations(
    state: &GameState,
    viewer: PlayerId,
    view: &PlayerView,
    legal: &[ActionBody],
) -> Vec<String> {
    information_violations_against(state, viewer, view, legal, &hidden_from(state, viewer))
}

/// `hidden_information_violations` against a hidden set the caller made.
fn information_violations_against(
    state: &GameState,
    viewer: PlayerId,
    view: &PlayerView,
    legal: &[ActionBody],
    hidden: &HiddenSet,
) -> Vec<String> {
    let HiddenSet {
        ids,
        defs,
        bare,
        offered_bare,
    } = hidden;

    // The view's events, the log's tail less R2652000's withheld rolls, are lined up to find a `stolen`.
    let withheld = crate::view_for::withheld_rolls(state, viewer);
    let raw: Vec<&GameEvent> = state
        .applied
        .iter()
        .flat_map(|entry| entry.events.iter())
        .enumerate()
        .filter(|(at, _)| !withheld.contains(at))
        .map(|(_, event)| event)
        .collect();
    let offset = raw.len() as isize - view.events.len() as isize;
    let mut events: Vec<Value> = Vec::new();
    for (at, event) in view.events.iter().enumerate() {
        let source = usize::try_from(offset + at as isize)
            .ok()
            .and_then(|index| raw.get(index).copied());
        if source.is_some_and(|source| readable_where_taken(source, viewer)) {
            continue;
        }
        let mut shown = serde_json::to_value(event).expect("a GameEvent serializes");
        if let Some(GameEvent::StarshipLaunched { pieces, .. }) = source {
            drop_launched_pieces(&mut shown, pieces);
        }
        if let Some(GameEvent::StarshipFused { def_id, .. }) = source {
            drop_fused_piece(&mut shown, def_id);
        }
        // §19.6: the pile a purchase or a take (R10743000) was from, and so its card.
        if let (
            Some(GameEvent::Bought { .. } | GameEvent::PileLocked { .. } | GameEvent::PileTaken { .. }),
            Some(object),
        ) = (source, shown.as_object_mut())
        {
            object.remove("pile");
            object.remove("defId");
        }
        // R7053001: the card that won is public.
        if let (Some(GameEvent::GameOver { .. }), Some(object)) = (source, shown.as_object_mut()) {
            object.remove("wonBy");
        }
        events.push(shown);
    }
    // `defs` (R243) is skipped: copied only for named ids, whose bodies name what the viewer reads (R279).
    let mut scanned = serde_json::to_value(view).expect("a PlayerView serializes");
    if let Some(object) = scanned.as_object_mut() {
        object.remove("defs");
        object.insert("events".to_string(), Value::Array(events));
        // R8688000: an option's `face` is a definition, skipped as `defs` is; its `defId` is still judged.
        if let Some(options) = object
            .get_mut("pending")
            .and_then(|pending| pending.get_mut("options"))
            .and_then(Value::as_array_mut)
        {
            for option in options.iter_mut().filter_map(Value::as_object_mut) {
                option.remove("face");
            }
        }
    }

    let mut offered: IndexMap<String, String> = IndexMap::new();
    let legal_json = serde_json::to_value(legal).expect("ActionBodies serialize");
    walk(
        &legal_json,
        "legal",
        &mut |text, at| {
            if !offered.contains_key(text) && !is_public_shop_card(at) {
                offered.insert(text.to_string(), at.to_string());
            }
        },
        &mut |_| {},
    );
    let mut premoved: IndexSet<String> = IndexSet::new();
    if let Some(premoves) = scanned.pointer("/jlards/premoves")
        && state.active != viewer
    {
        walk(
            premoves,
            "view.jlards.premoves",
            &mut |text, at| {
                if bare.contains(text)
                    && is_premove_target_instance_id(at)
                    && is_placed_hidden_target(state, view, text)
                {
                    premoved.insert(text.to_string());
                }
            },
            &mut |_| {},
        );
    }
    let mut named: IndexMap<String, String> = IndexMap::new();
    walk(
        &scanned,
        "view",
        &mut |text, at| {
            // R177: the viewer's own prompt names a face-down trap by its id, as a bare option.
            if offered_bare.contains(text) && is_pending_option_instance_id(at) {
                return;
            }
            // R3777001: the view names the zone of a face-down card `legal` offers as a target, by its bare id.
            if bare.contains(text) && offered.contains_key(text) && is_hidden_target_instance_id(at) {
                return;
            }
            // R10370006: so does a premove, only beside the entry with its true zone.
            if premoved.contains(text)
                && (is_premove_target_instance_id(at) || is_hidden_target_instance_id(at))
            {
                return;
            }
            // R8688001: a card a script declares for its modes is script data, not the hidden card.
            if defs.contains_key(text) && (is_declared_mode_card(at) || is_public_shop_card(at)) {
                return;
            }
            if !named.contains_key(text) {
                named.insert(text.to_string(), at.to_string());
            }
        },
        &mut |_| {},
    );

    let mut found: Vec<String> = Vec::new();
    let mut report = |kind: &str, into: &str, needle: &str, path: &str, where_: &str| {
        found.push(format!(
            "I6 hidden {kind} in {into}: {viewer} is sent \"{needle}\" at {path}, a card in {where_}, on turn {} \
             (§9.1, §10.8, R97{})",
            state.turn,
            if into == "legalActions" { ", R177" } else { "" }
        ));
    };
    for (id, where_) in ids {
        if let Some(at) = named.get(id) {
            report("card", "the view", id, at, where_);
        }
        if let Some(offer) = offered.get(id)
            && !bare.contains(id)
        {
            report("card", "legalActions", id, offer, where_);
        }
    }
    for (def, where_) in defs {
        if let Some(at) = named.get(def) {
            report("definition", "the view", def, at, where_);
        }
        if let Some(offer) = offered.get(def) {
            report("definition", "legalActions", def, offer, where_);
        }
    }
    // R860: a `choice: Some` on an unrevealed record leaks via `secret_views`.
    if let Some(records) = &state.secrets {
        let hidden: Vec<&str> = records
            .iter()
            .filter(|secret| secret.owner != viewer && secret.revealed != Some(true))
            .map(|secret| secret.id.as_str())
            .collect();
        for entry in view.opponent.secrets.iter().flatten() {
            if entry.choice.is_some() && hidden.contains(&entry.id.as_str()) {
                found.push(format!(
                    "I6 hidden choice in the view: {viewer} is sent a choice for secret \"{}\" on turn {} (§9.1, §10.8, R860)",
                    entry.id,
                    state.turn,
                ));
            }
        }
    }
    found
}

/// R1714000, R222, R686, R4592003, R419 (#7231): one finding per hand or backrow card, snapshots too, that
/// `scorer::concealed_copy` blanks where the hidden set shows it, or the reverse. Libraries skipped (R222).
pub fn concealed_copy_findings(state: &GameState, viewer: PlayerId) -> Vec<String> {
    concealed_copy_findings_of(
        state,
        viewer,
        &crate::subsystems::scorer::concealed_copy(state, viewer),
        &hidden_from(state, viewer),
    )
}

thread_local! {
    /// The planted-proof seam for I6's concealed-copy check: this thread's tamper with the copy `hidden` judges.
    static COPY_TAMPER: Cell<Option<fn(&mut GameState)>> = const { Cell::new(None) };
}

/// Holds this thread's concealed-copy tamper until dropped (a panic included).
#[must_use = "the tamper is put back when the hold is dropped"]
pub struct CopyTamperHold(Option<fn(&mut GameState)>);

impl Drop for CopyTamperHold {
    fn drop(&mut self) {
        COPY_TAMPER.with(|cell| cell.set(self.0));
    }
}

/// Runs `tamper` over the concealed copy each `InvariantMonitor::hidden` judges on this thread until the hold
/// drops, so a test can plant a copy that shows or blanks the wrong card (R222, R686, R4592003, R1714000).
pub fn hold_concealed_copy_tamper(tamper: fn(&mut GameState)) -> CopyTamperHold {
    CopyTamperHold(COPY_TAMPER.with(|cell| cell.replace(Some(tamper))))
}

thread_local! {
    /// The planted-proof seam for I14's branch listing: this thread's tamper with each branch result's
    /// `view_for` before the I13/I15 checks, so a test can plant a missing or stray reason (R979000,
    /// R1571000, R2975000, R384, R3061000) a correct engine never lists.
    static BRANCH_VIEW_TAMPER: Cell<Option<fn(&mut PlayerView)>> = const { Cell::new(None) };
}

/// Holds this thread's branch-view tamper until dropped (a panic included).
#[must_use = "the tamper is put back when the hold is dropped"]
pub struct BranchViewTamperHold(Option<fn(&mut PlayerView)>);

impl Drop for BranchViewTamperHold {
    fn drop(&mut self) {
        BRANCH_VIEW_TAMPER.with(|cell| cell.set(self.0));
    }
}

/// Runs `tamper` over each branch result's view each `branch_listing_findings` judges on this thread until
/// the hold drops, so a test can plant a missing or stray play/activation reason.
pub fn hold_branch_view_tamper(tamper: fn(&mut PlayerView)) -> BranchViewTamperHold {
    BranchViewTamperHold(BRANCH_VIEW_TAMPER.with(|cell| cell.replace(Some(tamper))))
}

/// A tamper with a seat's `legal_actions` of a branch result.
type ListingTamper = fn(&GameState, PlayerId, &mut Vec<ActionBody>);

thread_local! {
    /// The planted-proof seam for I14's branch listing: this thread's tamper with each branch result's
    /// `legal_actions`, so a test can plant a shut Mighty play (R5865401) a correct engine never lists.
    static BRANCH_LISTING_TAMPER: Cell<Option<ListingTamper>> = const { Cell::new(None) };
}

/// Holds this thread's branch-listing tamper until dropped (a panic included).
#[must_use = "the tamper is put back when the hold is dropped"]
pub struct BranchListingTamperHold(Option<ListingTamper>);

impl Drop for BranchListingTamperHold {
    fn drop(&mut self) {
        BRANCH_LISTING_TAMPER.with(|cell| cell.set(self.0));
    }
}

/// Runs `tamper` over each seat's listing each `branch_listing_findings` judges on this thread until the
/// hold drops.
pub fn hold_branch_listing_tamper(tamper: ListingTamper) -> BranchListingTamperHold {
    BranchListingTamperHold(BRANCH_LISTING_TAMPER.with(|cell| cell.replace(Some(tamper))))
}

/// `concealed_copy_findings` over a `copy` and a hidden set the caller made.
fn concealed_copy_findings_of(
    state: &GameState,
    viewer: PlayerId,
    copy: &GameState,
    hidden: &HiddenSet,
) -> Vec<String> {
    use crate::subsystems::scorer::{HIDDEN_CARD_DEF_ID, HIDDEN_TRAP_DEF_ID};
    let hidden = &hidden.ids;
    let mut found: Vec<String> = Vec::new();
    // §10.8: the viewer's own open prompt offers a rival's hand card by name ("Look at your opponent's hand and
    // choose"), which the hidden set reads. The copy keeps it blurred, under-sharing but never leaking, so that
    // one direction is no finding (the AI's answer scoring is the engine's to change, not this check's).
    // R5865300: the rival's cards revealed one at a time show in the hidden set and the copy keeps them, so a
    // kept revealed card is shown where the hidden set shows it and needs no exception.
    let offered: IndexSet<&str> = state
        .pending
        .iter()
        .filter(|pending| pending.player_id == viewer)
        .flat_map(|pending| pending.options.iter())
        .filter_map(|option| match &option.selection {
            Selection::Instance { instance_id } => Some(instance_id.as_str()),
            _ => None,
        })
        .collect();
    let mut judge = |where_: String, id: &str, copied: &CardInstance, hides: bool| {
        let stand_in = copied.def_id == HIDDEN_CARD_DEF_ID || copied.def_id == HIDDEN_TRAP_DEF_ID;
        if stand_in && !hides && offered.contains(id) {
            return;
        }
        if stand_in != hides {
            found.push(format!(
                "I6 concealed copy: {viewer}'s copy shows \"{id}\" in {where_} as \"{}\", but the hidden set {} it (R222, R686, R4592003, R1714000)",
                copied.def_id,
                if hides { "hides" } else { "shows" },
            ));
        }
    };
    for player in PLAYER_IDS {
        let side = &copy.players[player];
        // A finished game shows both hands (`hidden_from`), while its copy still blurs the rival's: no
        // planner reads that copy, as `dry_run_base` takes none and no action is listed (R216, R222).
        let spent_rival_hand = state.result.is_some() && player != viewer;
        let live = side
            .hand
            .iter()
            .filter(|_| !spent_rival_hand)
            .map(|card| (format!("{player}'s hand"), card))
            .chain(
                side.backrow
                    .iter()
                    .flatten()
                    .map(|card| (format!("{player}'s backrow"), card)),
            )
            .chain(
                side.backrow_piles
                    .iter()
                    .flatten()
                    .flatten()
                    .map(|card| (format!("{player}'s backrow pile"), card)),
            );
        for (where_, card) in live {
            judge(where_, &card.id, card, hidden.contains_key(&card.id));
        }
    }
    let real = state.board_history.iter().flatten();
    let copied = copy.board_history.iter().flatten();
    for (at, (real, copied)) in real.zip(copied).enumerate() {
        for player in PLAYER_IDS {
            let (real, copied) = (&real.sides[player], &copied.sides[player]);
            let pairs = real
                .backrow
                .iter()
                .flatten()
                .zip(copied.backrow.iter().flatten())
                .chain(
                    real.backrow_piles
                        .iter()
                        .flatten()
                        .flatten()
                        .zip(copied.backrow_piles.iter().flatten().flatten()),
                );
            for (real, copied) in pairs {
                judge(
                    format!("snapshot {at}'s {player} backrow"),
                    &real.id,
                    copied,
                    face_down_to(state, real, viewer),
                );
            }
        }
    }
    found
}

/// Whether a listed play anchored left of `lane` fills it, sized as the listing sizes it: at the X and embiggen it
/// names (R3546002), in the row it names (R5865855), set where it is Cloaked. An Equip play joins its host's zone
/// (R1086) and a replaced one never lands (R10232002), so each fills only the zone it names.
fn spans_lane(
    state: &GameState,
    viewer: PlayerId,
    (instance_id, zone): (&str, &ZoneChoice),
    (x, embiggen): (Option<i32>, Option<bool>),
    (equip, face_down): (Option<bool>, Option<RevealAt>),
    lane: i32,
) -> bool {
    // A span runs right from its anchor.
    if zone.lane > lane || equip == Some(true) || face_down == Some(RevealAt::Replaced) {
        return false;
    }
    let Some(card) = find_instance(state, instance_id) else {
        return false;
    };
    let mut probe = match face_down {
        Some(reveal) => crate::alt_play::face_down_form(state, card, reveal),
        None => card.clone(),
    };
    probe.x = x.or(card.x);
    probe.embiggened = embiggen.or(card.embiggened);
    let anchor = crate::zones::ZoneSlot {
        player: zone.player.unwrap_or(viewer),
        row: zone.row,
        lane: zone.lane,
    };
    crate::giga::entry_size(state, &probe, zone.row)
        .slots(anchor)
        .is_some_and(|span| span.iter().any(|slot| slot.lane == lane))
}

/// The play walk I25 and I27 share: one finding per card and zone for each `play` in `legal` filling a zone in
/// `lane`, named or spanned (`spans_lane`), either side. `label` opens the finding (id and name), `tail`
/// closes it after "though ".
fn sealed_lane_play_findings(
    state: &GameState,
    viewer: PlayerId,
    legal: &[ActionBody],
    lane: i32,
    label: &str,
    tail: &str,
) -> Vec<String> {
    let mut found: IndexSet<String> = IndexSet::new();
    for body in legal {
        let ActionBody::Play {
            instance_id,
            zone: Some(zone),
            x,
            embiggen,
            equip,
            face_down,
            ..
        } = body
        else {
            continue;
        };
        let named = zone.lane == lane;
        if !named
            && !spans_lane(
                state,
                viewer,
                (instance_id, zone),
                (*x, *embiggen),
                (*equip, *face_down),
                lane,
            )
        {
            continue;
        }
        let span = if named {
            String::new()
        } else {
            format!(", filling lane {lane},")
        };
        let def_id = find_instance(state, instance_id).map_or("?", |card| card.def_id.as_str());
        found.insert(format!(
            "{label}: {viewer} is offered {instance_id} ({def_id}) in {} lane {}{}{span} on turn {}, though {tail}",
            zone.row,
            zone.lane,
            zone.player
                .map_or_else(String::new, |side| format!(" of {side}'s side")),
            state.turn
        ));
    }
    found.into_iter().collect()
}

/// The board walk I26 and I28 share: one finding for the top card each seat and row holds in `lane`, a GIGA
/// once. `lawful_passes_by` lets a pile the state check passes by (R4524000, R9131021) stand. `label` opens the finding
/// (id and name), `tail` closes it after "though ".
fn sealed_lane_standing_findings(
    state: &GameState,
    lane: i32,
    lawful_passes_by: bool,
    label: &str,
    tail: &str,
) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut met: IndexSet<String> = IndexSet::new();
    for player in PLAYER_IDS {
        for row in BOTH_ROWS {
            let at = crate::zones::ZoneSlot { player, row, lane };
            let Some(top) = crate::giga::occupant_at(state, at) else {
                continue;
            };
            let passed = crate::geometry::passes_by(state, top) || crate::zones::cant_be_exiled(state, top);
            if (lawful_passes_by && passed) || !met.insert(top.id.clone()) {
                continue;
            }
            found.push(format!(
                "{label}: {} stands in {player}'s {row} lane {lane} on turn {}, though {tail}",
                name_of(top),
                state.turn
            ));
        }
    }
    found
}

/// I25 (R3554000): no `play` in `legal` fills a zone in an open Black Hole's lane, either side; one finding per
/// card and zone. Reads `state.black_hole`, the listing and each listed card's size.
pub fn hole_play_findings(state: &GameState, viewer: PlayerId, legal: &[ActionBody]) -> Vec<String> {
    let Some(hole) = state.black_hole else {
        return Vec::new();
    };
    sealed_lane_play_findings(
        state,
        viewer,
        legal,
        hole.lane,
        "I25 play into the hole",
        "the Black Hole is open there (R3554000)",
    )
}

/// I26 (R3554000, R4524000, R7905000): with the Black Hole open, whatever a settled board holds in its lane,
/// either seat and row, is a pile holding a Dormant card under a hole that does not swallow them, or a card that can't be exiled (R9131021); anything else (a Unit,
/// a backrow card, a GIGA spanning the lane) is one finding naming the card and the zone, a GIGA once. Reads
/// `state.black_hole` and the board only; a closed hole judges nothing.
pub fn hole_standing_findings(state: &GameState) -> Vec<String> {
    let Some(hole) = state.black_hole else {
        return Vec::new();
    };
    sealed_lane_standing_findings(
        state,
        hole.lane,
        true,
        "I26 live card in the hole",
        "the Black Hole is open there and only a Dormant pile it passes by stays (R3554000, R4524000, R7905000)",
    )
}

/// I29: the cards lying on a unit zone as a step begins, by id with the zone each lies in (R4665000).
#[derive(Clone, Debug)]
struct LyingStep {
    lying: IndexMap<String, String>,
}

/// I29 (R4665000): the cards lying on a unit zone in `state`, judged off their own record: the top of a unit-row
/// pile, no `position`, a printed type that is no Unit. Keyed by id; the value names the zone.
fn lying_cards(state: &GameState) -> IndexMap<String, String> {
    let mut lying = IndexMap::new();
    for player in PLAYER_IDS {
        for (index, pile) in state.players[player].units.iter().enumerate() {
            let Some(top) = pile.as_ref().and_then(|pile| pile.first()) else {
                continue;
            };
            if top.position.is_some() {
                continue;
            }
            let Some(def) = crate::catalog::find_def(Some(state), &top.def_id) else {
                continue;
            };
            let face = if top.radiant { &def.radiant } else { &def.base };
            if face.type_.unwrap_or(def.type_) == CardType::Unit {
                continue;
            }
            lying.insert(top.id.clone(), format!("{player}'s unit zone {}", index + 1));
        }
    }
    lying
}

fn lying_step(state: &GameState) -> LyingStep {
    LyingStep {
        lying: lying_cards(state),
    }
}

/// I29 (R4665000): a card lying on a unit zone as the step began is no attacker or target of an `attackDeclared`,
/// is not hit by a combat `damage` (Cleave's splash, R2783001) and is not named by a `positionSwitched`. One finding
/// per card and kind; a card the step animates (R383) passes. Effect damage is left alone.
fn lying_step_findings(step: &LyingStep, events: &[GameEvent], state: &GameState) -> Vec<String> {
    let animated: IndexSet<&str> = events
        .iter()
        .filter_map(|event| match event {
            GameEvent::Animated { instance_id, .. } => Some(instance_id.as_str()),
            _ => None,
        })
        .collect();
    let mut found: IndexSet<String> = IndexSet::new();
    let mut breach = |id: &str, what: &str| {
        if animated.contains(id) {
            return;
        }
        if let Some(zone) = step.lying.get(id) {
            found.insert(format!(
                "I29 lying card acts as a Unit: {id} lying in {zone} {what} on turn {} though it is no Unit \
                 (R4665000, §3.2)",
                state.turn
            ));
        }
    };
    for event in events {
        match event {
            GameEvent::AttackDeclared {
                attacker_id,
                target_id,
                ..
            } => {
                for id in [attacker_id, target_id] {
                    breach(id, "is named in an attack");
                }
            }
            GameEvent::Damage {
                target_id,
                combat: true,
                ..
            } => breach(target_id, "takes combat damage"),
            GameEvent::PositionSwitched { instance_id, .. } => breach(instance_id, "switches position"),
            _ => {}
        }
    }
    found.into_iter().collect()
}

/// I29 (R4665000): no `attack` in `legal` names a card lying on a unit zone (`lying_cards`) as its attacker
/// or its target; one finding per card and role. Reads the board and the listing only.
pub fn lying_listing_findings(state: &GameState, viewer: PlayerId, legal: &[ActionBody]) -> Vec<String> {
    let lying = lying_cards(state);
    if lying.is_empty() {
        return Vec::new();
    }
    let mut found: IndexSet<String> = IndexSet::new();
    for body in legal {
        let ActionBody::Attack {
            attacker_id,
            target_id,
        } = body
        else {
            continue;
        };
        for (id, role) in [(attacker_id, "attacker"), (target_id, "target")] {
            if let Some(zone) = lying.get(id) {
                found.insert(format!(
                    "I29 listed attack on a lying card: {viewer} is offered {id} lying in {zone} as the {role} \
                     of an attack on turn {}, though it is no Unit (R4665000, §3.2)",
                    state.turn
                ));
            }
        }
    }
    found.into_iter().collect()
}

/// I27 (R3554002): no `play` in `legal` fills a zone in the slashed void lane, either side; one finding per
/// card and zone. Reads `state.slashed_lane`, the listing and each listed card's size.
pub fn void_play_findings(state: &GameState, viewer: PlayerId, legal: &[ActionBody]) -> Vec<String> {
    let Some(void) = state.slashed_lane else {
        return Vec::new();
    };
    sealed_lane_play_findings(
        state,
        viewer,
        legal,
        void,
        "I27 play into the void",
        "the slash voided that lane (R3554002)",
    )
}

/// I28 (R3554002): with a lane slashed, whatever a settled board holds there, either seat and row, is one
/// finding naming the card and the zone, a GIGA once. Unlike I26 nothing is lawful, a Dormant pile included:
/// the slash exiles Dormant cards too. Reads `state.slashed_lane` and the board only.
pub fn void_standing_findings(state: &GameState) -> Vec<String> {
    let Some(void) = state.slashed_lane else {
        return Vec::new();
    };
    sealed_lane_standing_findings(
        state,
        void,
        false,
        "I28 card in the void",
        "the slash voided that lane and exiled even a Dormant card (R3554002)",
    )
}

/// I30 (R6554000): each settled card whose keywords carry both Lucky and Unlucky.
pub fn luck_findings(state: &GameState) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for placed in placed_cards(state) {
        let keywords = crate::layers::card_keywords(state, placed.card);
        let held = |kind: KeywordKind| {
            keywords
                .iter()
                .any(|keyword| keyword.kind() == kind && keyword.n().unwrap_or(0) > 0)
        };
        if held(KeywordKind::Lucky) && held(KeywordKind::Unlucky) {
            found.push(format!(
                "I30 Lucky beside Unlucky: {} in {} holds {keywords:?} on turn {}, though the two cancel as they \
                 land (R6554000)",
                name_of(placed.card),
                placed.slot(),
                state.turn
            ));
        }
    }
    found
}

fn discard_flag(state: &GameState, instance_id: &str, def_id: &str) -> bool {
    if let Some(card) = find_instance(state, instance_id)
        && crate::discard_cast::casts_on_discard(state, card)
    {
        return true;
    }
    let scripts = crate::scripts::scripts_for(state, def_id);
    scripts.base.flags().cast_on_discard == Some(true)
        || scripts.radiant.flags().cast_on_discard == Some(true)
}

/// I31: a cast on draw or from its deck marks `onDraw` too (R2179002, R3920001), so it is no discard cast.
fn draw_flag(state: &GameState, instance_id: &str, def_id: &str) -> bool {
    let by_script = |script: &crate::script::Script| {
        script.flags().cast_on_draw == Some(true) || script.cast_from_deck_when.is_some()
    };
    if let Some(card) = find_instance(state, instance_id)
        && (by_script(&crate::scripts::script_of(state, card))
            || crate::enchantments::has_enchantment(card, crate::enchantments::EnchantmentKind::CastOnDraw))
    {
        return true;
    }
    let scripts = crate::scripts::scripts_for(state, def_id);
    by_script(&scripts.base) || by_script(&scripts.radiant)
}

/// R459, R5966000: a Unit needs an open unit zone, its whole fit when GIGA.
fn discard_room(state: &GameState, card: &CardInstance) -> bool {
    if crate::faces::card_type_of(state, card) != CardType::Unit {
        return true;
    }
    crate::giga::open_anchor(state, card.owner, card, Row::Units).is_some()
}

/// I31: a discarded flag card whose cast is owed, with what a settled state cannot show.
#[derive(Clone, Debug)]
struct OwedCast {
    owner: PlayerId,
    /// A later event cast the card or moved it on, so its entry ran (or it left the graveyard).
    moved: bool,
    /// An event after the discard may have opened a unit zone (R459), so room at rest says nothing.
    board_moved: bool,
}

/// I31: an event that leaves a graveyard card where it lies, or that moves it: names its instances.
fn discard_moved_ids(event: &GameEvent) -> Vec<&str> {
    match event {
        GameEvent::CardPlayed {
            instance_id,
            former_id,
            ..
        }
        | GameEvent::Summoned {
            instance_id,
            former_id,
            ..
        }
        | GameEvent::ControlChanged {
            instance_id,
            former_id,
            ..
        } => former_id
            .iter()
            .map(String::as_str)
            .chain([instance_id.as_str()])
            .collect(),
        GameEvent::CardAnnounced { instance_id, .. }
        | GameEvent::AddedToHand { instance_id, .. }
        | GameEvent::ShuffledIn { instance_id, .. }
        | GameEvent::Stolen { instance_id, .. }
        | GameEvent::Exiled { instance_id, .. }
        | GameEvent::Bounced { instance_id, .. }
        | GameEvent::Countered { instance_id, .. }
        | GameEvent::Flickered { instance_id, .. }
        | GameEvent::Transformed { instance_id, .. } => vec![instance_id.as_str()],
        _ => Vec::new(),
    }
}

/// I31: an event that cannot open a unit zone; every other kind may have (a death, a bounce, an unlock).
fn discard_board_quiet(event: &GameEvent) -> bool {
    matches!(
        event,
        GameEvent::CardPlayed { .. }
            | GameEvent::CardResolved { .. }
            | GameEvent::CardAnnounced { .. }
            | GameEvent::Discarded { .. }
            | GameEvent::EnteredGraveyard { .. }
            | GameEvent::Drawn { .. }
            | GameEvent::AddedToHand { .. }
            | GameEvent::ShuffledIn { .. }
            | GameEvent::Buffed { .. }
            | GameEvent::KeywordGranted { .. }
            | GameEvent::CounterChanged { .. }
            | GameEvent::CostChanged { .. }
            | GameEvent::ModifierChanged { .. }
            | GameEvent::ManaChanged { .. }
            | GameEvent::ManaSpent { .. }
            | GameEvent::HookResolving { .. }
            | GameEvent::Damage { .. }
            | GameEvent::HealthLost { .. }
            | GameEvent::Healed { .. }
            | GameEvent::DivineShieldLost { .. }
            | GameEvent::DamageAbsorbed { .. }
            | GameEvent::DamageNullified { .. }
            | GameEvent::ArmorGained { .. }
            | GameEvent::ArmorWorn { .. }
            | GameEvent::Fatigue { .. }
            | GameEvent::Burned { .. }
            | GameEvent::PromptOpened { .. }
            | GameEvent::PromptAnswered { .. }
            | GameEvent::Summoned { .. }
            | GameEvent::Emoted { .. }
    )
}

/// Whether the settled `card` still owes the cast its entry must have run (R5865010): in its discarder's
/// graveyard with its flag, no token (R11), not barred (R2533000), a Unit's room (R459) read only while
/// nothing could have changed it since the discard.
fn discard_still_owed(state: &GameState, card: &CardInstance, owed: &OwedCast) -> bool {
    matches!(&card.zone, Zone::Graveyard { player } if *player == owed.owner)
        && card.owner == owed.owner
        && crate::discard_cast::casts_on_discard(state, card)
        && !crate::zones::is_unit_token(state, card)
        && !crate::state::barred_from_play(state, owed.owner, card)
        && (crate::faces::card_type_of(state, card) != CardType::Unit
            || (!owed.board_moved && discard_room(state, card)))
}

/// I13 for one seat and state (§10.8, R979000, R1571000, R2975000): while it may act (R979000), each hand
/// card and admitted graveyard card carries `playReason` exactly when `legal` lists no `play` of it, other
/// graveyard cards never; not a tutorial seat (R2533000).
pub fn play_reason_violations(
    state: &GameState,
    viewer: PlayerId,
    view: &PlayerView,
    legal: &[ActionBody],
) -> Vec<String> {
    if state.result.is_some()
        || state.phase != Phase::Main
        || state.pending.is_some()
        || state.active != viewer
    {
        return Vec::new();
    }
    let listed: IndexSet<&str> = legal
        .iter()
        .filter_map(|action| match action {
            ActionBody::Play { instance_id, .. } => Some(instance_id.as_str()),
            _ => None,
        })
        .collect();
    let hand: &[CardView] = match &view.you.hand {
        HandView::Cards(cards) => cards,
        HandView::Count { .. } => &[],
    };
    let side = &state.players[viewer];
    let piles = [
        ("hand", &side.hand, hand, "R979000"),
        (
            "graveyard",
            &side.graveyard,
            view.you.graveyard.as_slice(),
            "R1571000",
        ),
    ];
    let mut found: Vec<String> = Vec::new();
    for (pile, cards, sent, ruling) in piles {
        for card in cards {
            if crate::state::barred_from_play(state, viewer, card) {
                continue;
            }
            let reason = sent
                .iter()
                .find(|shown| shown.instance_id == card.id)
                .and_then(|shown| shown.play_reason.as_deref());
            let admitted = pile == "hand" || crate::graveyard_play::playable_from_graveyard(state, card);
            let is_listed = listed.contains(card.id.as_str());
            match (admitted && !is_listed, reason) {
                (true, None) => found.push(format!(
                    "I13 silent card: {viewer}'s {pile} card {} ({}) has no play listed and no playReason on turn {} \
                     (§10.8, {ruling})",
                    card.id, card.def_id, state.turn
                )),
                (false, Some(reason)) => found.push(format!(
                    "I13 stray reason: {viewer}'s {pile} card {} ({}) carries playReason \"{reason}\" though {} on turn {} \
                     (§10.8, {ruling})",
                    card.id,
                    card.def_id,
                    if is_listed {
                        "a play of it is listed"
                    } else {
                        "no permission admits it"
                    },
                    state.turn
                )),
                _ => {}
            }
        }
    }
    found
}

/// I15 for one seat and state (§10.8, R384, R3061000): while it may act, each Activate ability shown on a
/// unit or public backrow top is `usable` exactly when an `activate` of it is listed, else carries `reason`;
/// a carried Unit (R446) is I8's.
pub fn activation_reason_violations(
    state: &GameState,
    viewer: PlayerId,
    view: &PlayerView,
    legal: &[ActionBody],
) -> Vec<String> {
    if state.result.is_some()
        || state.phase != Phase::Main
        || state.pending.is_some()
        || state.active != viewer
    {
        return Vec::new();
    }
    let listed: IndexSet<(&str, &str)> = legal
        .iter()
        .filter_map(|action| match action {
            ActionBody::Activate {
                instance_id,
                ability: Some(ability),
                ..
            } => Some((instance_id.as_str(), ability.as_str())),
            _ => None,
        })
        .collect();
    let mut shown: Vec<(&str, &str, &ActivationView)> = Vec::new();
    for side in [&view.you, &view.opponent] {
        for unit in side.units.iter().flatten() {
            for activation in unit.activations.iter().flatten() {
                shown.push((unit.instance_id.as_str(), unit.def_id.as_str(), activation));
            }
        }
        for top in side.backrow.iter().flatten() {
            if let BackrowView::Public(card) = top {
                for activation in card.activations.iter().flatten() {
                    shown.push((card.instance_id.as_str(), card.def_id.as_str(), activation));
                }
            }
        }
    }
    let mut found: Vec<String> = Vec::new();
    for (instance_id, def_id, activation) in shown {
        let ability = activation.ability.as_str();
        let is_listed = listed.contains(&(instance_id, ability));
        let what = format!("{viewer}'s view of {instance_id} ({def_id}) ability \"{ability}\"");
        let turn = state.turn;
        match (activation.usable, is_listed, activation.reason.as_deref()) {
            (true, false, _) => found.push(format!(
                "I15 usable but unlisted: {what} is usable though no activate of it is listed on turn {turn} \
                 (§10.8, R384, R3061000)"
            )),
            (false, true, _) => found.push(format!(
                "I15 listed but unusable: {what} is not usable though an activate of it is listed on turn \
                 {turn} (§10.8, R384, R3061000)"
            )),
            (false, false, None) => found.push(format!(
                "I15 silent ability: {what} is not usable and has no reason on turn {turn} \
                 (§10.8, R384, R3061000)"
            )),
            (true, true, Some(reason)) => found.push(format!(
                "I15 stray reason: {what} carries reason \"{reason}\" though an activate of it is listed on \
                 turn {turn} (§10.8, R384, R3061000)"
            )),
            _ => {}
        }
    }
    found
}

/// I14's branch listing (I13, I15, I25, I27 and the I29 and I32 listing halves): for both seats,
/// `legal_actions` and `view_for` of the branch result run the same six calls `hidden` runs (§10.2, §10.8,
/// R979000, R1571000, R2975000, R384, R3061000, R3554000, R3554002, R4665000, R5865401). A `view_for` or
/// `legal_actions` panic is a finding, as in `hidden`. Reads the branch result only.
pub fn branch_listing_findings(state: &GameState) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for viewer in PLAYER_IDS {
        let checked = catch_unwind(AssertUnwindSafe(|| {
            let mut legal = crate::reduce::legal_actions(state, viewer);
            if let Some(tamper) = BRANCH_LISTING_TAMPER.with(Cell::get) {
                tamper(state, viewer, &mut legal);
            }
            let mut violations = hole_play_findings(state, viewer, &legal);
            violations.extend(void_play_findings(state, viewer, &legal));
            violations.extend(lying_listing_findings(state, viewer, &legal));
            violations.extend(mighty_listing_findings(state, viewer, &legal));
            // I13 and I15 read the view and the listing (R2975000, R3061000), as `hidden` does, and both
            // return nothing unless `viewer` is the active seat in a settled Main phase: the view, the
            // dearest call here, is built only then (the daily fuzz's shards run 90 minutes).
            if state.result.is_none()
                && state.phase == Phase::Main
                && state.pending.is_none()
                && state.active == viewer
            {
                let mut view = crate::view_for::view_for(state, viewer);
                if let Some(tamper) = BRANCH_VIEW_TAMPER.with(Cell::get) {
                    tamper(&mut view);
                }
                violations.extend(play_reason_violations(state, viewer, &view, &legal));
                violations.extend(activation_reason_violations(state, viewer, &view, &legal));
            }
            violations
        }));
        match checked {
            Ok(violations) => found.extend(violations),
            Err(payload) => {
                found.push(format!(
                    "I6 view threw: viewFor or legalActions for {viewer} on turn {}: {} (§10.8)",
                    state.turn,
                    panic_text(&*payload)
                ));
            }
        }
    }
    found
}

/// I8's cards on one side: field, pile tops and dormant cards in both rows, carried Units (§3.2, R13, R446).
fn field_cards_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let side = &state.players[player];
    let mut out: Vec<&CardInstance> = Vec::new();
    out.extend(side.units.iter().flatten().flatten());
    out.extend(side.backrow.iter().flatten());
    out.extend(side.backrow_piles.iter().flatten().flatten());
    out.extend(side.carried.iter().flatten().flatten());
    out
}

/// I8's forged activations of a card for `player`, with the `activate` the list would hold: each ability by
/// its combinations (`play_choice_combinations`, R90), spelled as listed (R1200), plus a mode- and
/// Tribute-free `activatePower` alias (`reduce::activate_card`; §10.2, R43, R384).
fn forged_activations(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
) -> Vec<(ActionBody, ActionBody)> {
    let abilities = crate::subsystems::activate::abilities_of(state, card);
    let aliased: Option<String> = crate::subsystems::hero_power::power_ability_of(state, card)
        .map(|decl| decl.id)
        .or_else(|| match abilities.as_slice() {
            [only] => Some(only.id.clone()),
            _ => None,
        });
    let units: Vec<String> = crate::zones::active_units_of(state, player)
        .into_iter()
        .filter(|unit| unit.id != card.id)
        .map(|unit| unit.id.clone())
        .collect();
    let random = crate::random_targets::targets_random(state);
    let mut out: Vec<(ActionBody, ActionBody)> = Vec::new();
    for decl in &abilities {
        let need = usize::try_from(decl.cost.and_then(|cost| cost.tribute).unwrap_or(0)).unwrap_or(0);
        let tributes = (need > 0).then(|| units.iter().take(need).cloned().collect::<Vec<String>>());
        let declared = crate::play_choices::DeclaredChoices {
            targets: decl.targets.clone(),
            modes: decl.modes.clone(),
        };
        for choice in crate::play_choices::play_choice_combinations(state, player, card, Some(&declared)) {
            let activate = ActionBody::Activate {
                instance_id: card.id.clone(),
                ability: Some(decl.id.clone()),
                targets: choice.targets.clone(),
                modes: choice.modes.clone(),
                tributes: tributes.clone(),
            };
            // R1200: under a Mayor a no-pick activation lists no picks
            // (`play_choices::without_target_picks`).
            let listed = if random && choice.targets.as_ref().is_some_and(Vec::is_empty) {
                ActionBody::Activate {
                    instance_id: card.id.clone(),
                    ability: Some(decl.id.clone()),
                    targets: None,
                    modes: choice.modes.clone(),
                    tributes: tributes.clone(),
                }
            } else {
                activate.clone()
            };
            if aliased.as_deref() == Some(decl.id.as_str()) && choice.modes.is_none() && tributes.is_none() {
                let alias = ActionBody::ActivatePower {
                    instance_id: card.id.clone(),
                    targets: choice.targets.clone(),
                };
                out.push((alias, listed.clone()));
            }
            out.push((activate, listed));
        }
    }
    out
}

/// A zone group in `unlisted_accepted`: card, X, embiggen, Equip, Tributes and face-down (all but the zone).
type PlayZoneGroup = (
    String,
    Option<i32>,
    Option<bool>,
    Option<bool>,
    Option<Vec<String>>,
    Option<RevealAt>,
);

/// I8 for one seat: every `switchPosition`, `attack`, `activate`, `activatePower`, `trade`, `marketBuy`,
/// `marketSell` and `play` `reduce` accepts but `legal` lacks (§4.1, §4.2, §6.3, §9.1, §10.2, §10.5), forged
/// from the board, hand and offers, plays by card and by lane. Empty when clean.
pub fn unlisted_accepted(state: &GameState, player: PlayerId, legal: &[ActionBody]) -> Vec<String> {
    let mut probed = state.clone();
    probed.applied = Vec::new();
    unlisted_forged(state, player, &player, legal, "legalActions", |body| {
        crate::reduce::reduce(&probed, &Action::new(body, player, I8_NONCE))
            .error
            .is_none()
    })
}

/// I8 for one Duos seat (§10.2, §13.3, §13.4): `unlisted_accepted`'s forges, each sent as a `Duel` body from
/// `seat` through `reducer` on a copy with no history under `I8_NONCE` (not a `duos:` nonce, which the
/// reducer would refuse as reused), checked against the seat's `duos_legal_actions`. Empty when clean.
pub fn duos_unlisted_accepted(
    state: &DuosState,
    seat: DuosSeat,
    legal: &[DuosActionBody],
    reducer: impl Fn(&DuosState, &DuosAction) -> DuosReduceResult,
) -> Vec<String> {
    let Some(game) = state.duels.get(seat.duel()) else {
        return Vec::new();
    };
    let duel_legal: Vec<ActionBody> = legal
        .iter()
        .filter_map(|body| match body {
            DuosActionBody::Duel { body } => Some(body.clone()),
            DuosActionBody::Pass { .. } | DuosActionBody::Concede => None,
        })
        .collect();
    let mut probed = state.clone();
    for duel in &mut probed.duels {
        duel.applied = Vec::new();
    }
    unlisted_forged(
        game,
        seat.player(),
        &seat,
        &duel_legal,
        "duos_legal_actions",
        |body| {
            let action = DuosAction {
                seat,
                nonce: I8_NONCE.to_string(),
                body: DuosActionBody::Duel { body },
                judged: Vec::new(),
            };
            reducer(&probed, &action).error.is_none()
        },
    )
}

/// I8's forges for `player` of `state`, each held to `legal` and sent through `reduces` (true when accepted);
/// the findings name `actor` (the player, or the Duos seat) and `listing` as the list that lacks it.
fn unlisted_forged(
    state: &GameState,
    player: PlayerId,
    actor: &dyn std::fmt::Display,
    legal: &[ActionBody],
    listing: &str,
    reduces: impl Fn(ActionBody) -> bool,
) -> Vec<String> {
    let accepts_as = |body: ActionBody, listed: &ActionBody| !legal.contains(listed) && reduces(body);
    let accepts = |body: ActionBody| {
        let listed = body.clone();
        accepts_as(body, &listed)
    };
    let field: Vec<&CardInstance> = PLAYER_IDS
        .into_iter()
        .flat_map(|side| field_cards_of(state, side))
        .collect();
    let mut found: Vec<String> = Vec::new();
    for card in &field {
        if accepts(ActionBody::SwitchPosition {
            instance_id: card.id.clone(),
        }) {
            found.push(format!(
                "I8 unlisted switch accepted: {actor} may switch {} on turn {}, though {listing} does not \
                 list it (§4.1, §9.1)",
                name_of(card),
                state.turn
            ));
        }
    }
    let mut target_ids: Vec<String> = field.iter().map(|card| card.id.clone()).collect();
    target_ids.extend(
        PLAYER_IDS
            .into_iter()
            .map(|side| crate::reduce::attack_target_id(&DamageTarget::Hero { player: side })),
    );
    for attacker in field_cards_of(state, player) {
        for target_id in &target_ids {
            if accepts(ActionBody::Attack {
                attacker_id: attacker.id.clone(),
                target_id: target_id.clone(),
            }) {
                found.push(format!(
                    "I8 unlisted attack accepted: {actor} may attack {target_id} with {} on turn {}, though \
                     {listing} does not list it (§4.2, §9.1)",
                    name_of(attacker),
                    state.turn
                ));
            }
        }
    }
    for card in &field {
        for (forged, listed) in forged_activations(state, player, card) {
            if accepts_as(forged.clone(), &listed) {
                found.push(format!(
                    "I8 unlisted activation accepted: {actor} may send {} for {} on turn {}, though \
                     {listing} does not list it (§10.2, R384)",
                    serde_json::to_string(&forged).unwrap_or_default(),
                    name_of(card),
                    state.turn
                ));
            }
        }
    }
    // I8's forged deals (§10.2, §6.3): a `trade`, `disenchant` (R7760020) and `marketSell` per hand card, a `marketBuy` per offer;
    // reducer and listing share their refusals, and a `marketSell` is always refused (R4410000).
    for card in &state.players[player].hand {
        if accepts(ActionBody::Trade {
            instance_id: card.id.clone(),
        }) {
            found.push(format!(
                "I8 unlisted trade accepted: {actor} may trade {} on turn {}, though {listing} does not \
                 list it (§10.2, R1838000)",
                name_of(card),
                state.turn
            ));
        }
        if accepts(ActionBody::Disenchant {
            instance_id: card.id.clone(),
        }) {
            found.push(format!(
                "I8 unlisted disenchant accepted: {player} may disenchant {} on turn {}, though legalActions \
                 does not list it (§10.2, R7760020)",
                name_of(card),
                state.turn
            ));
        }
        if accepts(ActionBody::MarketSell {
            instance_id: card.id.clone(),
        }) {
            found.push(format!(
                "I8 unlisted marketSell accepted: {actor} may sell {} on turn {}, though {listing} does \
                 not list it (§10.2, R1853003, R1861000)",
                name_of(card),
                state.turn
            ));
        }
    }
    let offers = state.marketplace.as_ref().map_or(0, |market| market.offers.len());
    for offer in 0..offers as i32 {
        for radiant in [None, Some(true)] {
            if !accepts(ActionBody::MarketBuy { offer, radiant }) {
                continue;
            }
            let lot = state
                .marketplace
                .as_ref()
                .and_then(|market| crate::marketplace::offered_to(market, player).nth(offer as usize))
                .map_or("no such offer", |(_, lot)| lot.def_id.as_str());
            found.push(format!(
                "I8 unlisted marketBuy accepted: {actor} may buy offer {offer} ({lot}, Radiant {}) on turn {}, though \
                 {listing} does not list it (§10.2, R1853003, R2250002, R10343019)",
                radiant.is_some(),
                state.turn
            ));
        }
    }
    // §19.3: every pile, both faces.
    let piles = state.jlards.iter().flat_map(|jlards| &jlards.piles);
    for (pile, radiant) in piles.flat_map(|pile| [(pile, None), (pile, Some(true))]) {
        let body = ActionBody::Buy {
            pile: pile.id.clone(),
            radiant,
        };
        if accepts(body) {
            found.push(format!(
                "I8 unlisted buy accepted: {actor} may buy from the pile {} (Radiant: {}) on turn {}, though \
                 {listing} does not list it (§19.3)",
                pile.id,
                radiant == Some(true),
                state.turn
            ));
        }
    }
    // I8's forged plays (§10.2, §10.5): R90's bound drops only choice combinations, so card- and zone-level
    // forging is exact; none with a prompt or mulligan open or the game over.
    if state.pending.is_none() && state.mulligan.is_none() && state.result.is_none() {
        let listed_plays: Vec<PlayAction> = legal.iter().filter_map(PlayAction::from_body).collect();
        let listed_ids: IndexSet<&str> = listed_plays
            .iter()
            .map(|play| play.instance_id.as_str())
            .collect();
        // Card level: each unnamed hand or admitted graveyard card, default zone, least X (bar R90's cuts).
        let side = &state.players[player];
        let mut playable: Vec<&CardInstance> = side.hand.iter().collect();
        playable.extend(
            side.graveyard
                .iter()
                .filter(|card| crate::graveyard_play::playable_from_graveyard(state, card)),
        );
        for card in playable {
            if listed_ids.contains(card.id.as_str()) {
                continue;
            }
            if crate::play_choices::hand_play_choices_truncated(state, player, card) {
                continue;
            }
            let forged = PlayAction {
                instance_id: card.id.clone(),
                zone: None,
                x: crate::play_choices::chooses_x(state, card).then_some(MIN_CHOSEN_X),
                embiggen: None,
                equip: None,
                tributes: None,
                targets: None,
                modes: None,
                plague: None,
                face_down: None,
            };
            let forged = forged.into_body();
            if accepts(forged.clone()) {
                found.push(format!(
                    "I8 unlisted play accepted: {actor} may play {} for {} on turn {}, though \
                     {listing} does not list it (§10.2, §10.5)",
                    serde_json::to_string(&forged).unwrap_or_default(),
                    name_of(card),
                    state.turn
                ));
            }
        }
        // Zone level: one listed play per `PlayZoneGroup`, re-sent into each lane the group never lists; an
        // acceptance is a finding. Zone `None` is never forged (the default pick is listed behavior).
        let mut groups: IndexMap<PlayZoneGroup, (PlayAction, Vec<ZoneChoice>)> = IndexMap::new();
        for play in &listed_plays {
            let entry = groups
                .entry((
                    play.instance_id.clone(),
                    play.x,
                    play.embiggen,
                    play.equip,
                    play.tributes.clone(),
                    play.face_down,
                ))
                .or_insert_with(|| (play.clone(), Vec::new()));
            // R10742011: a zone listed for its ways in takes the bare zone too.
            if let Some(zone) = play.zone.map(|zone| ZoneChoice { place: None, ..zone })
                && !entry.1.contains(&zone)
            {
                entry.1.push(zone);
            }
        }
        for (template, zones) in groups.values() {
            if template.zone.is_none() {
                continue;
            }
            let card = find_instance(state, &template.instance_id);
            let lanes = (1..=UNIT_ZONES)
                .map(|lane| ZoneChoice {
                    row: Row::Units,
                    lane,
                    player: None,
                    place: None,
                })
                .chain((1..=BACKROW_ZONES).map(|lane| ZoneChoice {
                    row: Row::Backrow,
                    lane,
                    player: None,
                    place: None,
                }));
            for lane in lanes {
                if zones.contains(&lane) {
                    continue;
                }
                let forged = PlayAction {
                    zone: Some(lane),
                    ..template.clone()
                };
                let forged = forged.into_body();
                if accepts(forged.clone()) {
                    let name = card.map(name_of).unwrap_or_else(|| template.instance_id.clone());
                    found.push(format!(
                        "I8 unlisted play accepted: {actor} may play {} for {} on turn {}, though \
                         {listing} does not list it (§10.2, §10.5)",
                        serde_json::to_string(&forged).unwrap_or_default(),
                        name,
                        state.turn
                    ));
                }
            }
        }
    }
    found
}

/// I14's sample: up to `I14_ACTION_CAP` actions, spread evenly from a start set by `rng_cursor` (read, not
/// drawn); a 1v1 or a Duos listing.
fn sampled<T>(legal: &[T], rotate: u32) -> Vec<&T> {
    let len = legal.len();
    if len <= I14_ACTION_CAP {
        return legal.iter().collect();
    }
    let start = rotate as usize % len;
    (0..I14_ACTION_CAP)
        .map(|k| &legal[(start + k * len / I14_ACTION_CAP) % len])
        .collect()
}

/// I14 for one seat (§10.2): each `sampled` action reduced on a copy; a refusal, panic, stateless violation,
/// I19, I21, I22, I23 or I29 step finding, or on sampled branches an I34 or listing finding (I13, I15, I25,
/// I27, I29, I32) is a finding. Empty when clean.
pub fn listed_refused(
    state: &GameState,
    player: PlayerId,
    legal: &[ActionBody],
    reducer: impl Fn(&GameState, &Action) -> ReduceResult,
) -> Vec<String> {
    listed_findings(state, player, legal, reducer)
        .into_iter()
        .map(|finding| finding.message)
        .collect()
}

/// One I14 finding with its branch (action, seat, nonce and emitted events), for a fuzz step trace.
#[derive(Clone, Debug)]
pub struct ListedFinding {
    pub message: String,
    pub action: Action,
    pub events: Vec<GameEvent>,
}

/// `listed_refused` with each finding's branch beside its message (#5154).
pub fn listed_findings(
    state: &GameState,
    player: PlayerId,
    legal: &[ActionBody],
    reducer: impl Fn(&GameState, &Action) -> ReduceResult,
) -> Vec<ListedFinding> {
    let mut probed = state.clone();
    probed.applied = Vec::new();
    // Each branch's starting Dormant cards (I19), Units Immune to Spells (I21), Immutable cards (I23) and
    // lying cards (I29).
    let slumber = slumber_step(&probed);
    let immune = immune_step(&probed);
    let immutable = immutable_step(&probed);
    let lying = lying_step(&probed);
    let mut found: Vec<ListedFinding> = Vec::new();
    for (index, body) in sampled(legal, state.rng_cursor).into_iter().enumerate() {
        let action = Action::new(body.clone(), player, I14_NONCE);
        let sent = serde_json::to_string(body).unwrap_or_default();
        // I22: the sampled listing names only targets its source may aim at (§10.5 step 1, R450),
        // judged on the probed state whatever the branch does.
        let listing = listed_target_findings(&probed, player, std::slice::from_ref(body));
        // I19, I21 and I22: the branch's own run record and target draws (R5432000, R5500000, R452,
        // R1200), taken whatever the branch did.
        crate::testkit::seams::start_run_record();
        crate::testkit::seams::start_target_draws();
        let reduced = catch_unwind(AssertUnwindSafe(|| reducer(&probed, &action)));
        let record = crate::testkit::seams::take_run_record();
        let draws = crate::testkit::seams::take_target_draws();
        match reduced {
            Ok(result) => {
                if let Some(error) = result.error {
                    found.push(ListedFinding {
                        message: format!(
                            "I14 listed action refused: {player} sent {sent} on turn {} (seed {}), though legalActions \
                             lists it, and reduce refused it: {error} (§10.2)",
                            state.turn, state.seed
                        ),
                        action: action.clone(),
                        events: result.events.clone(),
                    });
                    for finding in listing {
                        found.push(ListedFinding {
                            message: format!(
                                "I14 branch: after {player} sent {sent} (listed, not played) on turn {} (seed {}): {finding}",
                                state.turn, state.seed
                            ),
                            action: action.clone(),
                            events: result.events.clone(),
                        });
                    }
                } else {
                    let log = record
                        .as_ref()
                        .map(|record| record.log_for(&probed.seed, &result.events))
                        .unwrap_or_default();
                    // I36 (§19.3, R10743000): the branch's takes join what the branch point implies.
                    let mut taken = jlards_taken_anchor(&probed);
                    join_pile_takes(&mut taken, &result.events, result.state.resets != probed.resets);
                    let branch = branch_state_findings(&result.events, &result.state)
                        .into_iter()
                        .chain(jlards_pile_findings(&result.state, &taken))
                        .chain(slumber_reach_findings(
                            &slumber,
                            &result.events,
                            &result.state,
                            &log,
                        ))
                        .chain(immune_reach_findings(
                            &immune,
                            &result.events,
                            &result.state,
                            &log,
                        ))
                        .chain(immutable_text_findings(
                            &immutable,
                            &result.events,
                            &result.state,
                            &log,
                        ))
                        .chain(lying_step_findings(&lying, &result.events, &result.state))
                        .chain(listing)
                        .chain(draws.iter().flat_map(target_draw_findings))
                        .chain(offered_target_findings(&result.state))
                        .chain(
                            (index % I14_LISTING_STRIDE == 0)
                                .then(|| {
                                    let mut found = branch_listing_findings(&result.state);
                                    found.extend(cause_findings(&result.events, &result.state, &log));
                                    found
                                })
                                .into_iter()
                                .flatten(),
                        );
                    for finding in branch {
                        found.push(ListedFinding {
                            message: format!(
                                "I14 branch: after {player} sent {sent} (listed, not played) on turn {} (seed {}): {finding}",
                                state.turn, state.seed
                            ),
                            action: action.clone(),
                            events: result.events.clone(),
                        });
                    }
                }
            }
            Err(payload) => {
                found.push(ListedFinding {
                    message: format!(
                        "I14 listed action panicked: {player} sent {sent} on turn {} (seed {}), though legalActions \
                         lists it, and reduce threw: {} (§10.2)",
                        state.turn,
                        state.seed,
                        panic_text(&*payload)
                    ),
                    action: action.clone(),
                    events: Vec::new(),
                });
                for finding in listing {
                    found.push(ListedFinding {
                        message: format!(
                            "I14 branch: after {player} sent {sent} (listed, not played) on turn {} (seed {}): {finding}",
                            state.turn, state.seed
                        ),
                        action: action.clone(),
                        events: Vec::new(),
                    });
                }
            }
        }
    }
    found
}

/// I14 for one Duos seat (§10.2, R7358000): each `sampled` action of `legal` (its `duos_legal_actions`)
/// reduced on a copy under `I14_NONCE`; a refusal or panic is a finding in the sender's duel, and each duel
/// the branch changed is held to the stateless invariants and I19, I21, I22, I23 and the I29 step plus, on
/// sampled branches, I34 and its own listing (I13, I15, I25, I27, I29) in its own name, the pools to §13.4.
/// Never fed to a duel monitor, whose shadows (I2, I4, I12) follow the played game. Empty when clean.
pub fn duos_listed_refused(
    state: &DuosState,
    seat: DuosSeat,
    legal: &[DuosActionBody],
    reducer: impl Fn(&DuosState, &DuosAction) -> DuosReduceResult,
) -> Vec<String> {
    let sender = seat.duel();
    let Some(game) = state.duels.get(sender) else {
        return Vec::new();
    };
    // A copy with no history: a duel replays a nonce it applied (§9.3) rather than reduce it.
    let mut probed = state.clone();
    for duel in &mut probed.duels {
        duel.applied = Vec::new();
    }
    // Each duel's starting Dormant cards (I19), Units Immune to Spells (I21), Immutable cards (I23) and lying
    // cards (I29).
    let steps: Vec<(SlumberStep, ImmuneStep, ImmutableStep, LyingStep)> = probed
        .duels
        .iter()
        .map(|duel| {
            (
                slumber_step(duel),
                immune_step(duel),
                immutable_step(duel),
                lying_step(duel),
            )
        })
        .collect();
    let at = format!(
        "round {}, duel turn {} (seed {})",
        state.round, game.turn, state.seed
    );
    let mut found: Vec<String> = Vec::new();
    for (index, body) in sampled(legal, game.rng_cursor).into_iter().enumerate() {
        let action = DuosAction {
            seat,
            nonce: I14_NONCE.to_string(),
            body: body.clone(),
            judged: Vec::new(),
        };
        let sent = serde_json::to_string(body).unwrap_or_default();
        // I19, I21 and I22: the branch's own run record and target draws (R5432000, R5500000, R452,
        // R1200); each duel reads its seed's streams.
        crate::testkit::seams::start_run_record();
        crate::testkit::seams::start_target_draws();
        let reduced = catch_unwind(AssertUnwindSafe(|| reducer(&probed, &action)));
        let record = crate::testkit::seams::take_run_record();
        let draws = crate::testkit::seams::take_target_draws();
        let result = match reduced {
            Ok(result) => result,
            Err(payload) => {
                found.push(format!(
                    "duel {sender}: I14 listed action panicked: {seat} sent {sent} in {at}, though \
                     duos_legal_actions lists it, and duos_reduce threw: {} (§10.2)",
                    panic_text(&*payload)
                ));
                continue;
            }
        };
        if let Some(error) = &result.error {
            found.push(format!(
                "duel {sender}: I14 listed action refused: {seat} sent {sent} in {at}, though duos_legal_actions \
                 lists it, and duos_reduce refused it: {error} (§10.2)"
            ));
            continue;
        }
        let duel_events = duos_duel_events(&result.events);
        for (duel, events) in duel_events.iter().enumerate() {
            let (Some(before), Some(after), Some((slumber, immune, immutable, lying))) = (
                probed.duels.get(duel),
                result.state.duels.get(duel),
                steps.get(duel),
            ) else {
                continue;
            };
            // A duel the branch left as it was is the state `after` already held.
            if events.is_empty() && after == before {
                continue;
            }
            let log = record
                .as_ref()
                .map(|record| record.log_for(&after.seed, events))
                .unwrap_or_default();
            let branch = branch_state_findings(events, after)
                .into_iter()
                .chain(slumber_reach_findings(slumber, events, after, &log))
                .chain(immune_reach_findings(immune, events, after, &log))
                .chain(immutable_text_findings(immutable, events, after, &log))
                .chain(lying_step_findings(lying, events, after))
                .chain(offered_target_findings(after))
                .chain(
                    (index % I14_LISTING_STRIDE == 0)
                        .then(|| {
                            let mut found = branch_listing_findings(after);
                            found.extend(cause_findings(events, after, &log));
                            found
                        })
                        .into_iter()
                        .flatten(),
                );
            found.extend(branch.map(|finding| {
                format!("duel {duel}: I14 branch: after {seat} sent {sent} (listed, not played) in {at}: {finding}")
            }));
        }
        // I22: each random `target` draw aimed where its source may (R452, R1200), in its duel's name.
        for draw in &draws {
            let duel = result
                .state
                .duels
                .iter()
                .position(|duel| duel.seed == draw.state.seed);
            found.extend(target_draw_findings(draw).into_iter().map(|finding| match duel {
                Some(duel) => format!(
                    "duel {duel}: I14 branch: after {seat} sent {sent} (listed, not played) in {at}: {finding}"
                ),
                None => format!(
                    "duel {sender}: I14 branch: after {seat} sent {sent} (listed, not played) in {at}: {finding}"
                ),
            }));
        }
        found.extend(duos_pool_findings(&result.state).into_iter().map(|finding| {
            format!(
                "duel {sender}: I14 branch: after {seat} sent {sent} (listed, not played) in {at}: {finding}"
            )
        }));
    }
    found
}

/// A Duos step's duel events, split by duel.
fn duos_duel_events(events: &[DuosEvent]) -> [Vec<GameEvent>; DUOS_DUELS] {
    let mut duel_events: [Vec<GameEvent>; DUOS_DUELS] = [Vec::new(), Vec::new()];
    for event in events {
        if let DuosEvent::Duel { duel, event } = event {
            let idx = *duel as usize;
            if idx < DUOS_DUELS {
                duel_events[idx].push(event.clone());
            }
        }
    }
    duel_events
}

/// The team pool bounds (§13.4): no pool above its cap, none at or below 0 while the game is live.
fn duos_pool_findings(state: &DuosState) -> Vec<String> {
    let mut found = Vec::new();
    for &team in Team::ALL {
        let pool = state.teams[team].pool;
        let cap = state.teams[team].rules.pool_health;
        if pool > cap {
            found.push(format!("pool bound: team {team} pool {pool} > cap {cap} (§13.4)"));
        }
        if state.result.is_none() && pool <= 0 {
            found.push(format!(
                "pool bound: live game has team {team} pool {pool} <= 0 (§13.4)"
            ));
        }
    }
    found
}

/// The malformed-answer probe's variants (#1574), each named in its failure.
pub const STALE_CHOICE_ANSWER: &str = "stale-choice";
pub const OTHER_SEAT_ANSWER: &str = "other-seat";
pub const DROPPED_PICK_ANSWER: &str = "dropped-pick";
pub const DOUBLED_PICK_ANSWER: &str = "doubled-pick";
pub const UNOFFERED_PICK_ANSWER: &str = "unoffered-pick";
/// What `stale-choice` appends to the open prompt's id: a prompt that is not open.
const STALE_CHOICE_SUFFIX: &str = "-stale";
/// The pick `unoffered-pick` makes: no instance has this id, so no prompt offers it.
const UNOFFERED_INSTANCE_ID: &str = "i8-unoffered";

/// `answer` (listed) made malformed every way `prompts::why_answer_refused` refuses (§10.6, R221), with its
/// seat, by construction since R90's bound lists only some. Empty with no prompt or `answer` not one.
pub fn malformed_answers(
    state: &GameState,
    answer: &ActionBody,
) -> Vec<(&'static str, PlayerId, ActionBody)> {
    let (Some(pending), ActionBody::Answer { choice_id, selection }) = (&state.pending, answer) else {
        return Vec::new();
    };
    if pending.kind == PromptKind::Mulligan || *choice_id != pending.id {
        return Vec::new();
    }
    let holder = pending.player_id;
    let answer_with = |selection: Vec<Selection>| ActionBody::Answer {
        choice_id: choice_id.clone(),
        selection,
    };
    let mut out: Vec<(&'static str, PlayerId, ActionBody)> = vec![
        (
            STALE_CHOICE_ANSWER,
            holder,
            ActionBody::Answer {
                choice_id: format!("{choice_id}{STALE_CHOICE_SUFFIX}"),
                selection: selection.clone(),
            },
        ),
        (OTHER_SEAT_ANSWER, opponent_of(holder), answer.clone()),
    ];
    if let Ok(keep) = usize::try_from(pending.min - 1) {
        let mut dropped = selection.clone();
        dropped.truncate(keep);
        out.push((DROPPED_PICK_ANSWER, holder, answer_with(dropped)));
    }
    if let Some(first) = selection.first() {
        let mut doubled = selection.clone();
        match doubled.len() {
            1 => doubled.push(first.clone()),
            len => doubled[len - 1] = first.clone(),
        }
        out.push((DOUBLED_PICK_ANSWER, holder, answer_with(doubled)));
    }
    let unoffered = Selection::Instance {
        instance_id: UNOFFERED_INSTANCE_ID.to_string(),
    };
    let mut swapped = selection.clone();
    match swapped.first_mut() {
        Some(first) => *first = unoffered,
        None => swapped.push(unoffered),
    }
    out.push((UNOFFERED_PICK_ANSWER, holder, answer_with(swapped)));
    out
}

/// The malformed-action probe's variants (#1694), each named in its failure.
pub const UNOFFERED_TARGET_ACTION: &str = "unoffered-target";
pub const UNOFFERED_MODE_ACTION: &str = "unoffered-mode";
pub const UNOFFERED_ZONE_ACTION: &str = "unoffered-zone";
pub const UNOFFERED_ROW_ACTION: &str = "unoffered-row";
pub const NEGATIVE_X_ACTION: &str = "negative-x";
pub const UNOFFERED_TRIBUTE_ACTION: &str = "unoffered-tribute";
pub const UNOFFERED_PLAGUE_ACTION: &str = "unoffered-plague";
pub const UNOFFERED_REVEAL_ACTION: &str = "unoffered-reveal";
pub const UNOFFERED_ABILITY_ACTION: &str = "unoffered-ability";
pub const UNOFFERED_POWER_TARGET_ACTION: &str = "unoffered-power-target";
pub const UNDEALT_KEEP_ACTION: &str = "undealt-keep";
pub const ANSWERED_MULLIGAN_ACTION: &str = "answered-mulligan";
/// The mode `unoffered-mode` names: no card declares it.
const UNOFFERED_MODE: &str = "i8-unoffered-mode";
/// The ability `unoffered-ability` names: no card has it.
const UNOFFERED_ABILITY: &str = "i8-unoffered-ability";
/// The lane `unoffered-zone` names: a row's zones are numbered from 1 (§3.2), so no row has it.
const UNOFFERED_LANE: i32 = 0;
/// The X `negative-x` chooses: an X is never negative (§2.3, R348, `play_choices::why_x_refused`).
const NEGATIVE_X: i32 = -1;
/// The timing `unoffered-reveal` asks, offered to no card: only Cloaked sets face-down (R783004, R1044).
const UNOFFERED_REVEAL: RevealAt = RevealAt::EndOfThisTurn;

/// `picks` with its first replaced by `unoffered`, or `unoffered` alone when there are none.
fn with_unoffered<T: Clone>(picks: Option<&[T]>, unoffered: T) -> Vec<T> {
    let mut out: Vec<T> = picks.unwrap_or_default().to_vec();
    match out.first_mut() {
        Some(first) => *first = unoffered,
        None => out.push(unoffered),
    }
    out
}

/// R3543000, R10014000 (§3.2, §10.5 `refuse_zone`): the other row's first open lane at the card's
/// entry size, for a play that may not stand there: never for an Equip (the zone follows the host),
/// a zoneless Spell or stacker, a card the gate lets cross rows, or a play already listed outside
/// its lawful row (a carried or stack-base Unit: forging back would name a lawful zone the gate
/// accepts). Face-down sets are Traps (backrow only), so the Flexible carve-out never skips them.
/// `None` when no such lane stands open: a refused-for-occupancy probe would prove nothing about
/// the row.
fn unoffered_row_zone(state: &GameState, player: PlayerId, play: &PlayAction) -> Option<ZoneChoice> {
    if play.equip == Some(true) {
        return None;
    }
    let card = find_instance(state, &play.instance_id)?;
    if !crate::play_choices::needs_zone(state, card) {
        return None;
    }
    // A set reads the Trap's row; an unnamed face-up zone the card's own.
    let named = match play.zone.map(|zone| zone.row) {
        Some(row) => row,
        None if play.face_down.is_some() => Row::Backrow,
        None => crate::play_choices::row_for_card(state, card),
    };
    // The row the gate requires of this play: a set is a Trap (backrow only, R3806000), anything
    // else the card's own. A listed carrier or stack-base play already stands outside it, so the
    // way back is lawful and forges nothing.
    let lawful = if play.face_down.is_some() {
        Row::Backrow
    } else {
        crate::play_choices::row_for_card(state, card)
    };
    if named != lawful {
        return None;
    }
    let other = crate::giga::other_row(named);
    // R10232002: what lands is the replacement, and a Flexible one takes either row.
    if play.face_down == Some(RevealAt::Replaced)
        && crate::play_rules::offered_replacement(state, player, card)
            .is_some_and(|replacement| has_keyword(&replacement.keywords, KeywordKind::Flexible))
    {
        return None;
    }
    // The gate's carve-outs, face-up only (R3806000).
    if play.face_down.is_none() {
        if crate::play_choices::row_for_card(state, card) == Row::Units {
            if crate::layers::is_flexible(state, card) {
                return None;
            }
        } else if crate::layers::lies_flexibly(state, card) {
            return None;
        }
    }
    let anchor = crate::giga::open_anchor(state, player, card, other)?;
    Some(ZoneChoice {
        row: other,
        lane: anchor.lane,
        player: None,
        place: None,
    })
}

/// `chosen`, a listed action of `player`'s, with one declared choice made impossible (not merely unlisted),
/// with its seat, as `play_choices::why_choices_refused` (§10.5 step 1, R81, R90, R454),
/// `activate::why_activate_refused` (R384) and `setup::why_mulligan_refused` (R265) refuse it. Empty for
/// other actions.
pub fn malformed_actions(
    state: &GameState,
    player: PlayerId,
    chosen: &ActionBody,
) -> Vec<(&'static str, PlayerId, ActionBody)> {
    let unoffered_pick = || Selection::Instance {
        instance_id: UNOFFERED_INSTANCE_ID.to_string(),
    };
    let unoffered_id = || UNOFFERED_INSTANCE_ID.to_string();
    let mut out: Vec<(&'static str, PlayerId, ActionBody)> = Vec::new();
    if let Some(play) = PlayAction::from_body(chosen) {
        let mut push = |name: &'static str, forged: PlayAction| out.push((name, player, forged.into_body()));
        push(
            UNOFFERED_TARGET_ACTION,
            PlayAction {
                targets: Some(with_unoffered(play.targets.as_deref(), unoffered_pick())),
                ..play.clone()
            },
        );
        push(
            UNOFFERED_MODE_ACTION,
            PlayAction {
                modes: Some(with_unoffered(play.modes.as_deref(), UNOFFERED_MODE.to_string())),
                ..play.clone()
            },
        );
        push(
            UNOFFERED_ZONE_ACTION,
            PlayAction {
                zone: Some(ZoneChoice {
                    row: play.zone.map_or(Row::Units, |zone| zone.row),
                    lane: UNOFFERED_LANE,
                    player: None,
                    place: None,
                }),
                ..play.clone()
            },
        );
        // R3543000, R10014000 (§3.2, §10.5): the same play into the other row, where only a
        // Flexible Unit or a Flexible Field Spell may stand. `judge_probe` fails an acceptance.
        if let Some(zone) = unoffered_row_zone(state, player, &play) {
            push(
                UNOFFERED_ROW_ACTION,
                PlayAction {
                    zone: Some(zone),
                    ..play.clone()
                },
            );
        }
        // R43: an X a cost hook fixes is ignored whatever the play names, so only a chosen X is forged.
        if play.x.is_some() {
            push(
                NEGATIVE_X_ACTION,
                PlayAction {
                    x: Some(NEGATIVE_X),
                    ..play.clone()
                },
            );
        }
        push(
            UNOFFERED_TRIBUTE_ACTION,
            PlayAction {
                tributes: Some(with_unoffered(play.tributes.as_deref(), unoffered_id())),
                ..play.clone()
            },
        );
        push(
            UNOFFERED_PLAGUE_ACTION,
            PlayAction {
                plague: Some(PlagueSpend {
                    from: unoffered_id(),
                    tokens: MIN_PLAGUE_PAYMENT,
                }),
                ..play.clone()
            },
        );
        push(
            UNOFFERED_REVEAL_ACTION,
            PlayAction {
                face_down: Some(UNOFFERED_REVEAL),
                ..play
            },
        );
    }
    if let Some(activate) = ActivateAction::from_body(chosen) {
        let mut push =
            |name: &'static str, forged: ActivateAction| out.push((name, player, forged.into_body()));
        push(
            UNOFFERED_ABILITY_ACTION,
            ActivateAction {
                ability: Some(UNOFFERED_ABILITY.to_string()),
                ..activate.clone()
            },
        );
        push(
            UNOFFERED_TARGET_ACTION,
            ActivateAction {
                targets: Some(with_unoffered(activate.targets.as_deref(), unoffered_pick())),
                ..activate.clone()
            },
        );
        push(
            UNOFFERED_MODE_ACTION,
            ActivateAction {
                modes: Some(with_unoffered(
                    activate.modes.as_deref(),
                    UNOFFERED_MODE.to_string(),
                )),
                ..activate.clone()
            },
        );
        push(
            UNOFFERED_TRIBUTE_ACTION,
            ActivateAction {
                tributes: Some(with_unoffered(activate.tributes.as_deref(), unoffered_id())),
                ..activate.clone()
            },
        );
        out.push((
            UNOFFERED_POWER_TARGET_ACTION,
            player,
            ActionBody::ActivatePower {
                instance_id: activate.instance_id.clone(),
                targets: Some(with_unoffered(activate.targets.as_deref(), unoffered_pick())),
            },
        ));
    }
    if let ActionBody::Mulligan { keep } = chosen {
        out.push((
            UNDEALT_KEEP_ACTION,
            player,
            ActionBody::Mulligan {
                keep: with_unoffered(Some(keep.as_slice()), unoffered_id()),
            },
        ));
        let other = opponent_of(player);
        if state.mulligan.is_some() && !crate::setup::mulligan_owed(state).contains(&other) {
            out.push((
                ANSWERED_MULLIGAN_ACTION,
                other,
                ActionBody::Mulligan { keep: Vec::new() },
            ));
        }
    }
    out
}

/// The prompt-blocked probe's variants (#2829), each named in its failure.
pub const PROMPT_OPEN_PLAY_ACTION: &str = "prompt-open-play";
pub const PROMPT_OPEN_END_TURN_ACTION: &str = "prompt-open-end-turn";

/// A non-answer action, with its seat, under an open non-mulligan prompt, which `reduce` refuses (§9.3,
/// §10.6, R79): a `Play` of its first card, else `EndTurn`; `None` otherwise (R265-R266).
pub fn prompt_blocked_action(
    state: &GameState,
    player: PlayerId,
) -> Option<(&'static str, PlayerId, ActionBody)> {
    let pending = state.pending.as_ref()?;
    if pending.kind == PromptKind::Mulligan {
        return None;
    }
    match state.players[player].hand.first() {
        Some(held) => Some((
            PROMPT_OPEN_PLAY_ACTION,
            player,
            ActionBody::Play {
                instance_id: held.id.clone(),
                zone: None,
                x: None,
                embiggen: None,
                equip: None,
                tributes: None,
                targets: None,
                modes: None,
                plague: None,
                face_down: None,
            },
        )),
        None => Some((PROMPT_OPEN_END_TURN_ACTION, player, ActionBody::EndTurn)),
    }
}

/// An instance's latest attack's turn and stint, declared or forced, and how many it made in them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AttackMark {
    turn: i32,
    stint: i32,
    count: i32,
    /// R9157003: whether the last of them was forced.
    forced: bool,
}

/// The turn and stint of an instance's latest chosen position switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SwitchMark {
    turn: i32,
    stint: i32,
}

/// I12's pre-reduction snapshot: an attack may remove its Unit before `attackDeclared`; Deft as chosen (R49).
#[derive(Clone, Debug, PartialEq, Eq)]
struct ChosenExertion {
    instance_id: String,
    def_id: String,
    kind: crate::combat::ExertionKind,
    deft: bool,
}

/// B5 E35, R1869002: the attacks kills gave back in one stint and turn (R9659000): `at` with this kill's (none
/// once settled back), `before` without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KillCredit {
    turn: i32,
    stint: i32,
    at: Option<i32>,
    before: Option<i32>,
}

/// R424: the latest attack and whether it killed its target (R42); a forced one (R53) readies no transform
/// but may earn a credit (R1869002); `answered`: R3139004's given.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ShadowAttack {
    attacker_id: String,
    target_id: String,
    killed: bool,
    forced: bool,
    answered: bool,
}

/// I18 (R3100000): the chosen attack's forecast, with turn, labels and `foreseeable_attack` read before it.
#[derive(Clone, Debug)]
struct KeptForecast {
    entry: crate::query::AttackForecast,
    turn: i32,
    attacker: String,
    target: String,
    foreseeable: bool,
}

/// Every card on the field, a card dormant under a Stack pile and the backrow included (§3.2).
fn field_cards(state: &GameState) -> Vec<&CardInstance> {
    let mut out: Vec<&CardInstance> = Vec::new();
    for player in PLAYER_IDS {
        let side = &state.players[player];
        out.extend(side.units.iter().flatten().flatten());
        out.extend(side.backrow.iter().flatten());
        // R10343020: a backrow pair's rears.
        let piles = side.backrow_piles.iter().flatten();
        out.extend(piles.flat_map(|pile| crate::zones::rears_among(pile)));
    }
    out
}

/// I20: every card `field_cards_of` finds on either side, with the damage it stores.
fn field_damage(state: &GameState) -> IndexMap<String, i32> {
    PLAYER_IDS
        .into_iter()
        .flat_map(|player| field_cards_of(state, player))
        .map(|card| (card.id.clone(), card.damage))
        .collect()
}

/// R1062: the keyword as a card holds it itself, whatever an aura of its zone takes off.
fn holds_animated_on_your_turn(state: &GameState, card: &CardInstance) -> bool {
    crate::layers::tuned_face_keywords(state, card)
        .iter()
        .chain(&card.granted_keywords)
        .any(|keyword| keyword.kind() == KeywordKind::AnimatedOnYourTurn)
}

/// R1062: the backrow cards that animate at their controller's start of turn.
fn turn_animated_cards(state: &GameState) -> IndexSet<String> {
    PLAYER_IDS
        .iter()
        .flat_map(|player| state.players[*player].backrow.iter().flatten())
        .filter(|card| holds_animated_on_your_turn(state, card))
        .map(|card| card.id.clone())
        .collect()
}

/// R1829000: the zone each field card stands in.
fn standing_zones(state: &GameState) -> IndexMap<String, (PlayerId, Row, i32)> {
    field_cards(state)
        .into_iter()
        .filter_map(|card| match card.zone {
            Zone::Field { player, row, lane } => Some((card.id.clone(), (player, row, lane))),
            _ => None,
        })
        .collect()
}

/// R1829000: the cards dormant beneath the top of a unit pile or a backrow pile (§3.2, R13), a Two-Man rear not one
/// (R10343020).
fn dormant_cards(state: &GameState) -> IndexSet<String> {
    let mut out = IndexSet::new();
    for player in PLAYER_IDS {
        let side = &state.players[player];
        let units = side.units.iter().flatten();
        let backrow = side.backrow_piles.iter().flatten();
        let beneath = units
            .map(|pile| pile.get(1..).unwrap_or(&[]))
            .chain(backrow.map(Vec::as_slice));
        out.extend(
            beneath
                .flat_map(|cards| &cards[crate::zones::rears_among(cards).len()..])
                .map(|card| card.id.clone()),
        );
    }
    out
}

/// A caught panic's message.
fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "a panic with no message".to_string()
    }
}

fn name_of(card: &CardInstance) -> String {
    format!("{} ({}, {}'s)", card.id, card.def_id, card.controller)
}

/// I18: a card's message label, `<id> (<def id> "<name>")` or `hero-<player>`; `?` if uncatalogued (`def_of`
/// panics).
fn card_label(state: &GameState, id: &str) -> String {
    match find_instance(state, id) {
        Some(card) => {
            let name =
                crate::catalog::find_def(Some(state), &card.def_id).map_or("?", |def| def.name.as_str());
            format!("{id} ({} \"{name}\")", card.def_id)
        }
        None => id.to_string(),
    }
}

/// I18: whether the forecast foretells all of `attacker_id`'s attack on `target_id` on this board; `false`
/// for each source R3100000's forecast leaves out:
/// - no attacker card;
/// - attacker, Unit target or Cleave-struck unit (R4290000) in a split or shared damage chain (§4.4 steps 0b
///   and 8b, R3554007; R4032000);
/// - an attacker whose attack summons joiners from its side's hand and deck (a Prime's `attack_joiners`,
///   R1203): a joiner that cannot attack may stay and change the combat by its aura (R3550004), and the
///   forecast reads no hand or deck (R5344005);
/// - a Unit target whose side reflects a strike back onto the attacker (§4.4 step 8a, R1849003);
/// - a Unit target whose side reflects onto the attacker's hero while the attacker's side has a damage pool
///   (R1849003, R3550004, R4221004);
/// - attacker, Unit target or Cleave-struck unit (R4290000) with dormant (R1829000, R13) or held (R1850003)
///   cards it would bring in at the state check (R4221002);
/// - a Unit the post-combat state check takes off (R4379000; §4.4 step 10, R3554008) with a dormant or held
///   card (R4221002, R4318000);
/// - an attacker reflecting onto the enemy hero with a Unit target (R1849003, R4555001);
/// - a combat where a striking card has Crit, whose roll the forecast never reads (R5865530).
///
/// The five attack hooks (R2285000, R2285001, MD-C26, R2199000, R1849008), "would die" or "lethal hit"
/// replacements (R4221000, R4604010) and "When …, Tribute this" (R4984000) are reported as they run
/// (`testkit::seams::record_hook_run`) and `plain_combat` skips that step (R5453000).
fn foreseeable_attack(state: &GameState, attacker_id: &str, target_id: &str) -> bool {
    let Some(attacker) = find_instance(state, attacker_id) else {
        return false;
    };
    let (target, target_side) = match hero_seat_of(target_id) {
        Some(seat) => (None, seat),
        None => match find_instance(state, target_id) {
            Some(unit) => (Some(unit), unit.controller),
            None => return false,
        },
    };
    // R4290000: a Cleave attack's other units are judged too, so they are skipped as its target is.
    let struck: Vec<CardInstance> = target.map_or_else(Vec::new, |unit| {
        crate::query::cleave_struck(state, attacker, unit)
    });
    let chained = |card: &CardInstance| card.split_chain.is_some() || card.shared_chain.is_some();
    if chained(attacker) || struck.iter().any(chained) {
        return false;
    }
    // R5238001: a disguised enemy unit (FvH #46) reads as shown, so an attack on one is not judged.
    let disguised =
        |card: &CardInstance| card.shown_to_opponent.is_some() && card.controller != attacker.controller;
    if target.is_some_and(disguised) || struck.iter().any(disguised) {
        return false;
    }
    // R5344005: a Prime's "When this attacks: Summon …" is its `attack_joiners` flag, not a hook (R1203)
    // the engine reports (R5453000); its joiners come at random from its side's hand and deck, which the
    // forecast never reads.
    if crate::scripts::flags_of(state, attacker).attack_joiners == Some(true) {
        return false;
    }
    let defending_side = crate::damage::acting_texts_of(state, target_side);
    let brings_in = |card: &CardInstance| {
        crate::zones::slot_of(state, card)
            .is_some_and(|slot| !crate::zones::beneath_at(state, slot).is_empty())
            || !crate::query::held_beneath(state, card).is_empty()
    };
    if brings_in(attacker) || struck.iter().any(brings_in) {
        return false;
    }
    let Some(aimed) = crate::combat::attack_target_of(state, target_id) else {
        return false;
    };
    let settled = crate::query::attack_deaths(state, attacker, &aimed);
    if settled
        .gone()
        .filter_map(|id| find_instance(state, id))
        .any(brings_in)
    {
        return false;
    }
    if vg_unforeseen(state, attacker, target, target_side) {
        return false;
    }
    // R4555001: an attacker reflecting what it takes onto the enemy hero (R1849003).
    if target.is_some() && crate::scripts::flags_of(state, attacker).reflects_damage == Some(true) {
        return false;
    }
    let pool_soaks_reflection = crate::query::damage_pool_of(state, attacker.controller, false) > 0;
    !(target.is_some()
        && defending_side.iter().any(|card| {
            let flags = crate::scripts::flags_of(state, card);
            flags.reflects_to_attacker == Some(true)
                || (pool_soaks_reflection && flags.reflects_damage == Some(true))
        }))
}

/// R5865854: a crit roll (R5865530), a first-attack rider, a delayed or chained hit, a chained side, or a
/// taker of friendly damage (R9663010), whose stats a Cleave's first hit moves before its next.
fn vg_unforeseen(
    state: &GameState,
    attacker: &CardInstance,
    target: Option<&CardInstance>,
    side: PlayerId,
) -> bool {
    let crits = |card: &CardInstance| crate::crit::crit_on(state, card) > 0;
    let own = crate::scripts::flags_of(state, attacker);
    let chains =
        |card: &CardInstance| crate::scripts::flags_of(state, card).chains_attack_damage == Some(true);
    let chained_side = |player: PlayerId| {
        crate::damage::acting_texts_of(state, player).iter().any(|card| {
            let flags = crate::scripts::flags_of(state, card);
            flags.chains_enemies.is_some()
                || flags.spreads_enemies.is_some()
                || flags.chains_allies.is_some()
                || flags.takes_friendly_damage.is_some()
                || flags.first_attack_rider.is_some()
        })
    };
    // R7771002: a tie of VG #209's fight that a coin decides.
    let coin_fight = |unit: &CardInstance| {
        crate::ranks::fight_call(state, attacker, unit) == crate::ranks::FightCall::Coin
    };
    crits(attacker)
        || target.is_some_and(|unit| crits(unit) || chains(unit) || coin_fight(unit))
        || own.delays_attack_damage == Some(true)
        || chains(attacker)
        || chained_side(attacker.controller)
        || chained_side(side)
}

/// I18: whether one step's `events`, and the `state` it left, were `entry`'s attack and nothing the forecast
/// does not foretell. All hold:
/// - no prompt is open after it (R3477000);
/// - no attack hook, `wouldDie` or `lethalHit` replacement or Tribute ran (`hook_runs`, R5453000);
/// - exactly one `attackDeclared`, with the entry's ids, not forced (R53) and no substitute's (R1202);
/// - no `hookResolving` (R2783000), `trapFired` (R3477000), `attackCancelled` or `redirected` (of the attack,
///   R1122, or a hit, §4.4 steps 0a and 4a, R4032000);
/// - no `turnEnded`, `turnAutoEnded` or `turnCutShort`: the next turn's hits would read as the attack's
///   (R82);
/// - no exile of the target once the attacker is resummoned, and nothing destroyed or exiled once one that
///   attacked from the hand is (R9663030); a Reborn body (R83) is told from it by the fall before it.
fn plain_combat(
    events: &[GameEvent],
    state: &GameState,
    entry: &crate::query::AttackForecast,
    hook_runs: &[crate::testkit::seams::HookRun],
) -> bool {
    if state.pending.is_some() || !hook_runs.is_empty() {
        return false;
    }
    let mut declared = 0;
    let mut resummoned = false;
    let mut fell = false;
    for event in events {
        match event {
            GameEvent::Summoned { instance_id, .. } if *instance_id == entry.attacker_id => resummoned = true,
            // R9663030: what its return to the field (its aura, S #115's) takes is not the attack's.
            GameEvent::Exiled { instance_id, .. } if resummoned && *instance_id == entry.target_id => {
                return false;
            }
            // R9663030: nor what falls after a return from the hand, its combat closed: the Unit itself, under
            // an aura that lowers its Health.
            GameEvent::Exiled { .. } | GameEvent::Destroyed { .. } if resummoned && !fell => return false,
            GameEvent::Destroyed { instance_id, .. } if *instance_id == entry.attacker_id => fell = true,
            GameEvent::AttackDeclared {
                attacker_id,
                target_id,
                forced,
                instead_of,
            } => {
                if *attacker_id != entry.attacker_id
                    || *target_id != entry.target_id
                    || *forced
                    || instead_of.is_some()
                {
                    return false;
                }
                declared += 1;
            }
            GameEvent::HookResolving { .. }
            | GameEvent::TrapFired { .. }
            | GameEvent::AttackCancelled { .. }
            | GameEvent::Redirected { .. }
            | GameEvent::TurnEnded { .. }
            | GameEvent::TurnAutoEnded { .. }
            | GameEvent::TurnCutShort { .. }
            // R5865607: the forecast rolls no crit (R5865550).
            | GameEvent::Damage { crit: Some(true), .. } => return false,
            _ => {}
        }
    }
    declared == 1
}

/// Whether `attack`'s own combat dealt a hit since it was last declared.
fn struck_since_declared(events: &[GameEvent], attack: &ShadowAttack) -> bool {
    events
        .iter()
        .rev()
        .take_while(|event| {
            !matches!(event, GameEvent::AttackDeclared { attacker_id, .. } if *attacker_id == attack.attacker_id)
        })
        .any(|event| {
            matches!(event, GameEvent::Damage { source_id: Some(id), combat: true, .. } if *id == attack.attacker_id)
        })
}

/// The monitor (`create_invariant_monitor`): the header's shadow and its checks. `before` is I1, I3 and the
/// snapshots (I12's chosen action, I18's forecast and hook record, I2's, I19's, I21's and I22's records);
/// `after` feeds an action's events to the shadow and runs I2, I4, I5, I7, I9, I10, I11, I12, I16, I17, I18,
/// I19, I20, I21, I32, I34 and I22's draws; `hidden` is I6, I13, I15, I22, I25, I27, I29 and I32's listed targets and open prompt;
/// `unlisted` is I8; `listed` is I14 (I19, I21, I22, I23 and I29 on each branch,
/// I32's listing and I34 on sampled ones).
#[derive(Clone, Debug)]
pub struct InvariantMonitor {
    turn: i32,
    /// The player whose turn it is, from `turnStarted`: R1062's start-of-turn animation is theirs.
    active: PlayerId,
    entered: IndexMap<String, i32>,
    stint: IndexMap<String, i32>,
    last_attack: IndexMap<String, AttackMark>,
    last_switch: IndexMap<String, SwitchMark>,
    chosen_exertion: Option<ChosenExertion>,
    /// R3543003, R781004: units that may have drawn keywords (M #65), or printed Frenzy and left no trace (a
    /// token), whose Frenzy may answer a kill though gone by the end.
    drawn_keywords: IndexSet<String>,
    /// R3543003: each field unit's Frenzy stint at the action's start, which a kill answers to (R78,
    /// R781004).
    frenzy: IndexMap<String, i32>,
    /// Cards fired as traps this turn: one animates as its firing ends, an entry on any turn (R383, R1062).
    fired: IndexSet<String>,
    readied: IndexSet<String>,
    /// B5 E35, R1869002: each instance's latest kill credit.
    kill_credits: IndexMap<String, KillCredit>,
    /// R1869002: attackers credited since the last settling whose kill is still their latest.
    unsettled_credits: IndexSet<String>,
    /// R424: the latest attack, and whether its attacker destroyed its target (R42).
    attack: Option<ShadowAttack>,
    /// R1203: attacks held behind forced ones, a Prime's behind its joiners' (fuzz seed 867), outermost first.
    behind_joiners: Vec<ShadowAttack>,
    /// R424, R1869002: the last action left a prompt or work owed, so its attack is kept, maybe resolving.
    attack_open: bool,
    /// I9: the zone a `cardAnnounced` named, until the `summoned` that lands the card.
    open_announce: Option<OpenAnnounce>,
    /// I9: `state.resets` as the last state `after` read left it; a move is a Glitch's reset (R676).
    resets: Option<i32>,
    /// I9: each seat's counted fatigue draws (§2.4, R3, R315), restarted by a Glitch's reset (R676).
    fatigue: PerPlayer<i32>,
    /// I9: each hero's health as events moved it (§10.3), floored as `duos_life` floors it (R2201000); a
    /// Glitch's reset (R676) restarts it.
    health: PerPlayer<i32>,
    /// I20: each field card's damage tally from 0 on arrival (§4.4, §10.3); `counted_damage` re-anchors it.
    unit_damage: IndexMap<String, i32>,
    /// R1829000: the cards dormant beneath a pile's top, either row, in the last state read.
    dormant: IndexSet<String>,
    /// R1829000: where each field card stood in the last state read.
    stood: IndexMap<String, (PlayerId, Row, i32)>,
    /// R1062: `turn_animated_cards` of the last state read.
    turn_animated: IndexSet<String>,
    /// I18: whether attacks are held to their forecast; on for 1v1 and for each Duos duel monitor, which
    /// keeps the duel state's full forecast, not the seat's partial view.
    judge_forecast: bool,
    /// I18: the forecast of the attack `before` saw chosen, for `after` to judge.
    forecast_kept: Option<KeptForecast>,
    /// I18: how many attacks `after` held to their forecast, so a filter that judges nothing shows.
    forecast_judged: usize,
    /// I19: the step's starting Dormant cards, from `before` (or the Duos monitor) and taken by `after`.
    slumber_step: Option<SlumberStep>,
    /// I21: the Units Immune to Spells the step began with, noted and taken as `slumber_step` is.
    immune_step: Option<ImmuneStep>,
    /// I23: the Immutable cards the step began with, noted and taken as `slumber_step` is.
    immutable_step: Option<ImmutableStep>,
    /// I29: the cards lying on a unit zone as the step began, noted and taken as `slumber_step` is.
    lying_step: Option<LyingStep>,
    /// I32: each hand card's stay (R5865401, R1140), as I4's stint shadow keeps entries.
    hand_stay: IndexMap<String, HandStay>,
    /// I32: each player's `unlucky` cues (R5865402).
    unlucky_cues: PerPlayer<i32>,
    /// I32: each player's count before the first cue.
    unlucky_base: PerPlayer<i32>,
    /// I32: every play, a feed of letters (R5865401, R7759000).
    heroic_plays: Vec<HeroicPlay>,
    /// I32: `heroic_plays`' words.
    heroic_words: Vec<Option<String>>,
    /// I31: discards with no cast seen yet, paired across windows until a settled state judges them (R5865010).
    discard_cast_owed: IndexMap<String, OwedCast>,
    /// I31: the casts begun since the last settled state, which a R452 chain's cap needs (20) to refuse one.
    discard_casts_begun: i32,
    /// I36 (§19.3, R10743000): the taken copies per pile since the monitor's start, fed from `pileTaken`.
    jlards_taken: IndexMap<String, i32>,
}

/// I32: a hand card's Mighty-progress stay (R5865401, R1140).
#[derive(Clone, Debug)]
struct HandStay {
    holder: PlayerId,
    start_cues: i32,
    /// The cues and plays already credited.
    seen_cues: i32,
    seen_plays: usize,
    /// The progress expected, each feed credited under the terms of its moment (R5865401).
    unlucky: i32,
    spelled: bool,
    /// R10742002: the plays that spelled its letters, credited under terms that count them.
    spelled_plays: i32,
    /// The terms the last check read.
    terms: Option<StayTerms>,
    /// Whether a `radiantSet` or `deradianted` named the card since the stay began, so it may have worn its
    /// other face. Only may: a hidden Radiant card is cued too (R97, R177).
    turned: bool,
    /// Whether any check read `unlucky` (`letters`) terms on it, so progress is no stray.
    ever_unlucky: bool,
    ever_letters: bool,
}

impl HandStay {
    fn new(holder: PlayerId, start_cues: i32, start_plays: usize) -> HandStay {
        HandStay {
            holder,
            start_cues,
            seen_cues: 0,
            seen_plays: start_plays,
            unlucky: 0,
            spelled: false,
            spelled_plays: 0,
            terms: None,
            turned: false,
            ever_unlucky: false,
            ever_letters: false,
        }
    }
}

/// I32: a stay for every hand card of `state`, taking the progress it holds as its own (a monitor's start, a
/// Glitch's reset, R676), its feeds counted from `cues` and play `plays` on.
fn anchored_stays(state: &GameState, cues: &PerPlayer<i32>, plays: usize) -> IndexMap<String, HandStay> {
    let mut stays: IndexMap<String, HandStay> = IndexMap::new();
    for player in PLAYER_IDS {
        for card in &state.players[player].hand {
            let memory = card.heroic.clone().unwrap_or_default();
            let mut stay = HandStay::new(player, cues[player], plays);
            stay.unlucky = memory.unlucky.unwrap_or(0);
            stay.spelled = memory.spelled == Some(true);
            stay.spelled_plays = memory.spelled_plays.unwrap_or(0);
            stay.ever_unlucky = memory.unlucky.is_some();
            stay.ever_letters = memory.spelled.is_some() || memory.spelled_plays.is_some();
            stays.insert(card.id.clone(), stay);
        }
    }
    stays
}

/// I32: the part of a card's Mighty terms that feeds its hand progress (R5865401).
#[derive(Clone, Debug, PartialEq)]
struct StayTerms {
    unlucky: bool,
    letters: Option<String>,
    either: bool,
    /// R10742002: its letters are counted, never marked.
    counted: bool,
}

impl StayTerms {
    fn of(terms: Option<&heroic::MightyTerms>) -> StayTerms {
        StayTerms {
            unlucky: terms.is_some_and(|terms| terms.unlucky.is_some()),
            letters: terms.and_then(|terms| terms.letters.clone()),
            either: terms.is_some_and(|terms| terms.either_player == Some(true)),
            counted: terms.is_some_and(|terms| terms.plays.is_some()),
        }
    }
}

/// I32: one play's letters feed (R5865401, R7759000). `counts` is `None` when no run record says whether it
/// was a cast (R70): the shadow then takes either.
#[derive(Clone, Debug)]
struct HeroicPlay {
    player: PlayerId,
    instance_id: String,
    def_id: String,
    face_down: bool,
    radiant: Option<bool>,
    counts: Option<bool>,
}

/// I32: the words a play spelled letters with (R7759000), its played definition on its played face. Unrecorded,
/// the face is its card's on the end state while it wears that definition, else its `cardResolved`'s.
fn heroic_play_words(events: &[GameEvent], state: &GameState, play: &HeroicPlay) -> Option<String> {
    let def = crate::catalog::find_def(Some(state), &play.def_id)?;
    let radiant = play.radiant.or_else(|| {
        find_instance(state, &play.instance_id)
            .filter(|card| card.def_id == play.def_id)
            .map(|card| card.radiant)
            .or_else(|| {
                events.iter().find_map(|event| match event {
                    GameEvent::CardResolved {
                        instance_id, radiant, ..
                    } if instance_id == &play.instance_id => *radiant,
                    _ => None,
                })
            })
    });
    let face = if radiant == Some(true) {
        FaceKind::Radiant
    } else {
        FaceKind::Base
    };
    Some(format!(
        "{} {}",
        def.name,
        crate::wire::fill_params(def, face, None)
    ))
}

/// I32 for one seat's listing: no listed Mighty play of a hand card its progress keeps shut (§6.3, R5865401),
/// judged off the progress I32 holds, not `mighty_open`: short of its tuned `unlucky` count (R5865754) or
/// unspelled `letters`; a card marked Mighty (R7782008) or with `always` (R7760030) is open. Only that way: an
/// open Mighty may still go unlisted for its price.
fn mighty_listing_findings(state: &GameState, viewer: PlayerId, legal: &[ActionBody]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for card in &state.players[viewer].hand {
        let Some(terms) = heroic::mighty_terms(state, card) else {
            continue;
        };
        let memory = card.heroic.clone().unwrap_or_default();
        if memory.mighty == Some(true) || terms.always == Some(true) {
            continue;
        }
        let seen = memory.unlucky.unwrap_or(0);
        let short = heroic::mighty_unlucky_needed(state, card).filter(|need| seen < *need);
        // R10742002: a count of plays shuts it until its need, and one play otherwise.
        let needed = heroic::mighty_plays_needed(state, card);
        let plays = memory.spelled_plays.unwrap_or(0);
        let unspelled = terms.letters.as_deref().filter(|_| match needed {
            Some(need) => plays < need,
            None => memory.spelled != Some(true),
        });
        let why = match (short, unspelled, needed) {
            (Some(need), ..) => format!("it counted {seen} of {need} Unlucky outcomes"),
            (None, Some(letters), Some(need)) => format!("{plays} of {need} plays spelled {letters}"),
            (None, Some(letters), None) => format!("no play spelled {letters}"),
            (None, None, _) => continue,
        };
        let listed = legal.iter().any(|action| {
            matches!(action, ActionBody::Play { instance_id, embiggen: Some(true), .. } if instance_id == &card.id)
        });
        if listed {
            found.push(format!(
                "I32 heroic shut mighty listed: {} may play Mighty on turn {}, but {why} in hand (§6.3, R5865401)",
                name_of(card),
                state.turn
            ));
        }
    }
    found
}

/// I9: a zone a `cardAnnounced` named.
#[derive(Clone, Debug)]
struct OpenAnnounce {
    instance_id: String,
    def_id: String,
    player: PlayerId,
    row: Row,
    lane: i32,
    turn: i32,
}

/// I9: whether `event` may change which zones are open, so step 4 rereads the leftmost free zone (R64, R70)
/// and the card lands elsewhere than announced: a summon, control change, Animate or Deanimate, lock or
/// unlock, rotation, swap, Feng Shui, board replace, Glitch, Rollback, a move off the field, an awakening,
/// a Starship launch, a Transform, Fuse, Trade or flight (R3546000, R5966000).
fn announce_window_opens_zones(event: &GameEvent) -> bool {
    match event {
        GameEvent::Summoned { .. }
        | GameEvent::ControlChanged { .. }
        | GameEvent::Animated { .. }
        | GameEvent::Deanimated { .. }
        | GameEvent::Locked { .. }
        | GameEvent::Unlocked { .. }
        | GameEvent::Rotated { .. }
        | GameEvent::UnitMoved { .. }
        | GameEvent::Swapped { .. }
        | GameEvent::FengShui { .. }
        | GameEvent::BoardReplaced { .. }
        | GameEvent::Glitched { .. }
        | GameEvent::RolledBack { .. }
        | GameEvent::Destroyed { .. }
        | GameEvent::Exiled { .. }
        | GameEvent::Bounced { .. }
        | GameEvent::Crumbled { .. }
        | GameEvent::Flickered { .. }
        | GameEvent::EnteredGraveyard { .. }
        | GameEvent::Held { .. }
        | GameEvent::Awakened { .. }
        | GameEvent::StarshipLaunched { .. }
        | GameEvent::Transformed { .. }
        | GameEvent::Fused { .. }
        | GameEvent::Traded { .. }
        | GameEvent::Fled { .. } => true,
        GameEvent::Stolen { zone, .. } => *zone == ZoneName::Field,
        _ => false,
    }
}

/// R781004: whether `later` events summon `id` again (Reborn), whose fresh draw the end state holds.
fn summoned_later(id: &str, later: &[GameEvent]) -> bool {
    later
        .iter()
        .any(|event| matches!(event, GameEvent::Summoned { instance_id, .. } if instance_id == id))
}

pub fn create_invariant_monitor(start: &GameState) -> InvariantMonitor {
    InvariantMonitor::new(start)
}

/// R5865856.
fn has_alt_attack(state: &GameState, id: &str) -> bool {
    find_instance(state, id).is_some_and(|card| {
        crate::scripts::script_of(state, card)
            .activations
            .iter()
            .any(crate::items::is_attack_ability)
    })
}

impl InvariantMonitor {
    /// A shadow that starts on `start`'s turn with nothing entered.
    pub fn new(start: &GameState) -> InvariantMonitor {
        InvariantMonitor {
            turn: start.turn,
            active: start.active,
            entered: IndexMap::new(),
            stint: IndexMap::new(),
            last_attack: IndexMap::new(),
            last_switch: IndexMap::new(),
            chosen_exertion: None,
            frenzy: IndexMap::new(),
            drawn_keywords: IndexSet::new(),
            fired: IndexSet::new(),
            readied: IndexSet::new(),
            kill_credits: IndexMap::new(),
            unsettled_credits: IndexSet::new(),
            attack: None,
            behind_joiners: Vec::new(),
            attack_open: false,
            open_announce: None,
            resets: start.resets,
            fatigue: start.players.map(|_, side| side.fatigue_count),
            health: start.players.map(|_, side| side.hero.health),
            unit_damage: field_damage(start),
            dormant: dormant_cards(start),
            stood: standing_zones(start),
            turn_animated: turn_animated_cards(start),
            judge_forecast: true,
            forecast_kept: None,
            forecast_judged: 0,
            slumber_step: None,
            immune_step: None,
            immutable_step: None,
            lying_step: None,
            hand_stay: anchored_stays(start, &start.players.map(|_, _| 0), 0),
            unlucky_cues: start.players.map(|_, _| 0),
            unlucky_base: start.players.map(|_, side| side.unlucky.unwrap_or(0)),
            heroic_plays: Vec::new(),
            heroic_words: Vec::new(),
            discard_cast_owed: IndexMap::new(),
            discard_casts_begun: 0,
            jlards_taken: jlards_taken_anchor(start),
        }
    }

    /// I19: the Dormant cards `state` holds as a step begins on it, for `after` to judge.
    fn note_slumber(&mut self, state: &GameState) {
        self.slumber_step = Some(slumber_step(state));
    }

    /// I21: the Units Immune to Spells `state` holds as a step begins on it, for `after` to judge.
    fn note_immune(&mut self, state: &GameState) {
        self.immune_step = Some(immune_step(state));
    }

    /// I23: the Immutable cards `state` holds as a step begins on it, for `after` to judge.
    fn note_immutable(&mut self, state: &GameState) {
        self.immutable_step = Some(immutable_step(state));
    }

    /// I29: the cards lying on a unit zone `state` holds as a step begins on it, for `after` to judge.
    fn note_lying(&mut self, state: &GameState) {
        self.lying_step = Some(lying_step(state));
    }

    /// I18: how many attacks this monitor held to their forecast (#4111).
    pub fn forecast_judged(&self) -> usize {
        self.forecast_judged
    }

    fn stint_of(&self, id: &str) -> i32 {
        self.stint.get(id).copied().unwrap_or(0)
    }

    /// An attack `id` spends with no declaration (R1202, R5865856): marked uncounted, unless one is already.
    fn note_spent_attack(&mut self, id: &str, turn: i32) {
        let stint = self.stint_of(id);
        let marked = self
            .last_attack
            .get(id)
            .is_some_and(|mark| mark.turn == turn && mark.stint == stint);
        if !marked {
            let mark = AttackMark {
                turn,
                stint,
                count: 0,
                forced: false,
            };
            self.last_attack.insert(id.to_string(), mark);
        }
    }

    /// R3543003: the field units with Frenzy as the action begins, each in its stint (`frenzy`).
    fn note_frenzy(&mut self, state: &GameState) {
        self.frenzy.clear();
        for card in field_cards(state) {
            if crate::layers::unit_has(state, card, KeywordKind::Frenzy) {
                let stint = self.stint_of(&card.id);
                self.frenzy.insert(card.id.clone(), stint);
            }
        }
    }

    /// R3543003, R781004: drawn keywords last till the unit leaves (R78); one gone by the end or back in a
    /// later stint (`back_later`) may have drawn Frenzy (`drawn_keywords`); one gone without a trace
    /// (a token) may have printed it, read off either face.
    fn note_drawn_keywords(&mut self, id: &str, def_id: &str, state: &GameState, back_later: bool) {
        let draws = match find_instance(state, id) {
            // On the field at the end, read there, unless a later stint's.
            Some(card) if card.zone.z() == ZoneName::Field => {
                back_later
                    && crate::scripts::script_of(state, card)
                        .conditional_keywords
                        .is_some()
            }
            Some(card) => crate::scripts::script_of(state, card)
                .conditional_keywords
                .is_some(),
            None => {
                crate::scripts::script_of(state, def_id)
                    .base
                    .conditional_keywords
                    .is_some()
                    || crate::catalog::find_def(Some(state), def_id).is_some_and(|def| {
                        [&def.base, &def.radiant]
                            .into_iter()
                            .any(|face| has_keyword(&face.keywords, KeywordKind::Frenzy))
                    })
            }
        };
        if draws {
            self.drawn_keywords.insert(id.to_string());
        }
    }

    /// R424: a stint readied with no `summonedTurn` by the transform or (R1869002) an unsettled kill credit.
    fn is_readied(&self, card: &CardInstance) -> bool {
        // R1869002: maybe readied by an unsettled credit, which `settle_kill_credits` may take back.
        (self.readied.contains(&card.id)
            || self.credited_at(&card.id).is_some()
            || self.unsettled_credits.contains(&card.id))
            && card.summoned_turn.is_none()
    }

    /// B5 E35, R1869002: its attack count this stint and turn at its latest kill credit, if any.
    fn credited_at(&self, id: &str) -> Option<i32> {
        self.kill_credits
            .get(id)
            .filter(|credit| credit.turn == self.turn && credit.stint == self.stint_of(id))
            .and_then(|credit| credit.at)
    }

    /// R1869002: a kill credit, one more attack (R9659000) of those declared, keeping the prior one for a
    /// settling.
    fn credit_kill(&mut self, id: &str) {
        let stint = self.stint_of(id);
        let declared = self
            .last_attack
            .get(id)
            .filter(|mark| mark.turn == self.turn && mark.stint == stint)
            .map_or(0, |mark| mark.count);
        let before = self.credited_at(id);
        let credit = KillCredit {
            turn: self.turn,
            stint,
            at: Some((before.unwrap_or(0) + 1).min(declared)),
            before,
        };
        self.kill_credits.insert(id.to_string(), credit);
        self.unsettled_credits.insert(id.to_string());
    }

    /// R9689002, R9659000: an effect that names `id` let it attack again: one of its declared attacks and its switch are back.
    /// Unlike a kill's credit the step recorded it, so no settling takes it back.
    fn credit_refresh(&mut self, id: &str) {
        let stint = self.stint_of(id);
        let declared = self
            .last_attack
            .get(id)
            .filter(|mark| mark.turn == self.turn && mark.stint == stint)
            .map_or(0, |mark| mark.count);
        let one_more = |credit: Option<i32>| (credit.unwrap_or(0) + 1).min(declared);
        let at = self.credited_at(id);
        let before = if self.unsettled_credits.contains(id) {
            self.kill_credits.get(id).and_then(|credit| credit.before)
        } else {
            at
        };
        let credit = KillCredit {
            turn: self.turn,
            stint,
            at: Some(one_more(at)),
            before: Some(one_more(before)),
        };
        self.kill_credits.insert(id.to_string(), credit);
        self.last_switch.shift_remove(id);
    }

    /// R1869002: a credited attacker still on the field with each exertion half spent was readied by nothing:
    /// its credit goes (only a reset proves `mayAttackAgain` ran, a forced attack's kill too, R7167000), as
    /// does one spent past the attacks declared since the credit (R7619007). Settled once nothing is owed, as
    /// a paused `afterAttack` runs later (R113).
    fn settle_kill_credits(&mut self, state: &GameState) {
        if state.pending.is_some() || !state.work.is_empty() {
            return;
        }
        for id in std::mem::take(&mut self.unsettled_credits) {
            let Some(credit) = self.kill_credits.get(&id).copied() else {
                continue;
            };
            let attack_was_spent = credit.at.unwrap_or(0) > credit.before.unwrap_or(0);
            let switch_was_spent = self
                .last_switch
                .get(&id)
                .is_some_and(|mark| mark.turn == credit.turn && mark.stint == credit.stint);
            // R7619007: attacks declared after the credit (a forced run's, Wild System's) spend it again. Spent
            // less than every attack since the credit before would leave unrefreshed (a forced attack spends
            // none past the allowance, R7167000), it was given one back (R9659000).
            let declared = self
                .last_attack
                .get(&id)
                .filter(|mark| mark.turn == credit.turn && mark.stint == credit.stint)
                .map_or(0, |mark| mark.count);
            let unrefreshed = (declared - credit.before.unwrap_or(0)).max(0);
            let refreshed = find_instance(state, &id).is_some_and(|card| {
                let per_turn = crate::combat::attacks_per_turn(state, card);
                let spent = card
                    .exertion
                    .attacks
                    .unwrap_or(if card.exertion.attacked { 1 } else { 0 });
                card.zone.z() == ZoneName::Field
                    && ((attack_was_spent && (!card.exertion.attacked || spent < unrefreshed.min(per_turn)))
                        || (switch_was_spent && !card.exertion.switched))
            });
            if refreshed {
                self.readied.insert(id.clone());
                self.last_switch.shift_remove(&id);
            } else if let Some(credit) = self.kill_credits.get_mut(&id) {
                credit.at = credit.before;
                // R9157003: forced attacks under the credit taken back were past the allowance: none count.
                if let Some(card) = find_instance(state, &id)
                    && let Some(mark) = self.last_attack.get_mut(&id)
                    && mark.forced
                    && mark.turn == credit.turn
                    && mark.stint == credit.stint
                {
                    let allowed = crate::combat::attacks_per_turn(state, card) + credit.before.unwrap_or(0);
                    mark.count = mark.count.min(allowed);
                }
            }
        }
    }

    pub fn enter(&mut self, id: &str) {
        self.entered.insert(id.to_string(), self.turn);
        let stint = self.stint_of(id) + 1;
        self.stint.insert(id.to_string(), stint);
        self.readied.shift_remove(id);
    }

    /// I32: `id` left its hand, ending its stay (R1140); a later stay starts fresh.
    fn drop_hand_stay(&mut self, id: &str) {
        self.hand_stay.shift_remove(id);
    }

    /// I32: `id` entered `holder`'s hand, starting its stay at the feeds' lengths (R5865401, R1140).
    fn ensure_hand_stay(&mut self, id: &str, holder: PlayerId) {
        if self.hand_stay.contains_key(id) {
            return;
        }
        self.hand_stay.insert(
            id.to_string(),
            HandStay::new(holder, self.unlucky_cues[holder], self.heroic_plays.len()),
        );
    }

    /// I32: feeds one event to the heroic shadow; returns a cue-integrity finding, if any. A leave ends
    /// the stay (R1140); a countered play feeds nothing, having no `cardPlayed` (R448); whether a
    /// `cardPlayed` was a cast (R70), set as a Trap and Radiant is the run record's (`PlayFacts`).
    fn feed_heroic(
        &mut self,
        event: &GameEvent,
        at: usize,
        log: &RunLog,
        state: &GameState,
    ) -> Option<String> {
        match event {
            GameEvent::Unlucky { player, count, .. } => {
                self.unlucky_cues[*player] += 1;
                let want = self.unlucky_base[*player] + self.unlucky_cues[*player];
                if *count != want {
                    return Some(format!(
                        "I32 heroic cue drift: {player}'s unlucky names outcome {count} on turn {}, but it is outcome {want} since the count began (§6.3, R5865402)",
                        state.turn
                    ));
                }
                None
            }
            GameEvent::CardPlayed {
                instance_id,
                former_id,
                on_draw,
                player,
                def_id,
                ..
            } => {
                self.hand_stay.shift_remove(instance_id);
                if let Some(former) = former_id {
                    self.hand_stay.shift_remove(former);
                }
                // R2179002: a cast on draw is no play; R70: nor is a cast, which only the record tells.
                if on_draw.is_none() {
                    let facts = log.plays.iter().find(|facts| facts.at == at);
                    self.heroic_plays.push(HeroicPlay {
                        player: *player,
                        instance_id: instance_id.clone(),
                        def_id: def_id.clone(),
                        // R227, R1040: set face-down from a hand, or played as a Trap.
                        face_down: former_id.is_some() || facts.is_some_and(|facts| facts.set_as),
                        radiant: facts.map(|facts| facts.radiant),
                        counts: facts.map(|facts| !facts.cast),
                    });
                }
                None
            }
            GameEvent::CardAnnounced { instance_id, .. }
            | GameEvent::Discarded { instance_id, .. }
            | GameEvent::Disenchanted { instance_id, .. }
            | GameEvent::Burned { instance_id, .. }
            | GameEvent::ShuffledIn { instance_id, .. }
            | GameEvent::Exiled { instance_id, .. }
            | GameEvent::EnteredGraveyard { instance_id, .. }
            | GameEvent::MarketSold { instance_id, .. } => {
                self.hand_stay.shift_remove(instance_id);
                None
            }
            GameEvent::Summoned {
                instance_id,
                former_id,
                ..
            }
            | GameEvent::ControlChanged {
                instance_id,
                former_id,
                ..
            } => {
                self.hand_stay.shift_remove(instance_id);
                if let Some(former) = former_id {
                    self.hand_stay.shift_remove(former);
                }
                None
            }
            GameEvent::Drawn {
                player, instance_id, ..
            }
            | GameEvent::AddedToHand {
                player, instance_id, ..
            } => {
                self.ensure_hand_stay(instance_id, *player);
                None
            }
            GameEvent::Bounced {
                owner,
                instance_id,
                def_id,
                ..
            } => {
                // R11: a bounced Unit token ceases instead of reaching the hand.
                if !is_unit_token_def(state, def_id) {
                    self.ensure_hand_stay(instance_id, *owner);
                }
                None
            }
            GameEvent::Stolen {
                instance_id,
                to,
                zone,
                ..
            } => {
                self.hand_stay.shift_remove(instance_id);
                // R12: off the field it goes to the thief's field instead of a hand.
                if *zone != ZoneName::Field {
                    self.ensure_hand_stay(instance_id, *to);
                }
                None
            }
            GameEvent::Transformed {
                instance_id,
                new_instance_id,
                ..
            } => {
                // Changed in place (§6.3 Vanilla): the card never left, so its stay stands.
                if new_instance_id == instance_id {
                    return None;
                }
                // A new instance: the stay restarts on it only when the old one was a hand stay.
                if let Some(stay) = self.hand_stay.shift_remove(instance_id) {
                    self.hand_stay.insert(
                        new_instance_id.clone(),
                        HandStay::new(
                            stay.holder,
                            self.unlucky_cues[stay.holder],
                            self.heroic_plays.len(),
                        ),
                    );
                }
                None
            }
            GameEvent::Fused {
                instance_ids,
                result_instance_id,
                ..
            } => {
                // R77: unkept ingredients cease; a kept card is mutated in place, so its stay stands.
                for id in instance_ids {
                    if id != result_instance_id {
                        self.hand_stay.shift_remove(id);
                    }
                }
                None
            }
            GameEvent::RadiantSet { instance_id, .. } | GameEvent::Deradianted { instance_id, .. } => {
                // Turned in place: its stay stands.
                if let Some(stay) = self.hand_stay.get_mut(instance_id) {
                    stay.turned = true;
                }
                None
            }
            _ => None,
        }
    }

    /// I32 on an action's end state: every hand card's Mighty progress is its stay's feeds (R5865401,
    /// R5865402, R7759000); a Glitch's reset (R676) re-anchors the shadow on what it left. (`hidden`'s
    /// `mighty_listing_findings` holds the legal listing.)
    fn heroic_stay_findings(&mut self, events: &[GameEvent], state: &GameState, reset: bool) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        if reset {
            self.unlucky_base = state
                .players
                .map(|player, side| side.unlucky.unwrap_or(0) - self.unlucky_cues[player]);
            self.hand_stay = anchored_stays(state, &self.unlucky_cues, self.heroic_plays.len());
            return found;
        }
        // Hands as the state holds them: a stay with no card is over, a card with no stay began silently.
        let mut held: IndexMap<String, PlayerId> = IndexMap::new();
        for player in PLAYER_IDS {
            for card in &state.players[player].hand {
                held.insert(card.id.clone(), player);
            }
        }
        // A card that changed hands with no event is a new stay too (R5865401: taken).
        self.hand_stay
            .retain(|id, stay| held.get(id).is_some_and(|holder| *holder == stay.holder));
        for (id, holder) in &held {
            self.ensure_hand_stay(id, *holder);
        }
        // Words new plays spelled, each once.
        while self.heroic_words.len() < self.heroic_plays.len() {
            let play = &self.heroic_plays[self.heroic_words.len()];
            self.heroic_words.push(heroic_play_words(events, state, play));
        }
        // R5865402's gate: the count is the cues – no cue without a count, none missed.
        for player in PLAYER_IDS {
            let have = state.players[player].unlucky.unwrap_or(0);
            let want = self.unlucky_base[player] + self.unlucky_cues[player];
            if have != want {
                found.push(format!(
                    "I32 heroic gate drift: {player} holds unlucky {have} on turn {}, but the stream cued {want} outcomes since the count began (§6.3, R5865402)",
                    state.turn
                ));
            }
        }
        for (id, holder) in &held {
            let Some(card) = find_instance(state, id) else {
                continue;
            };
            let Some(stay) = self.hand_stay.get(id) else {
                continue;
            };
            let memory = card.heroic.as_ref();
            let terms = heroic::mighty_terms(state, card);
            // A fused card may lawfully keep pre-fusion counts under post-fusion terms (R77): only the
            // terms' feeds are ever held, never an absence of memory on one.
            let fused = crate::catalog::fused_id_parts(Some(state), &card.def_id).is_some();
            // The engine counts under the terms of the moment a feed came, and a Radiant face, a Fuse or a
            // Transform may change them inside a stay: a feed new this step is credited under the terms the
            // last check read or the ones now, either lawful. A stay no check has read yet, whose card turned
            // since it began, has its other face's terms for the last check's.
            let now = StayTerms::of(terms.as_ref());
            let old = stay.terms.clone().unwrap_or_else(|| {
                if !stay.turned {
                    return now.clone();
                }
                let other = CardInstance {
                    radiant: !card.radiant,
                    ..card.clone()
                };
                StayTerms::of(heroic::mighty_terms(state, &other).as_ref())
            });
            let ever_unlucky = stay.ever_unlucky || old.unlucky || now.unlucky;
            let ever_letters = stay.ever_letters || old.letters.is_some() || now.letters.is_some();
            let fresh_cues = self.unlucky_cues[*holder] - stay.start_cues - stay.seen_cues;
            // R5865401: its holder's Unlucky outcomes since the stay began.
            let have_unlucky = memory.and_then(|memory| memory.unlucky).unwrap_or(0);
            let credit = |terms: &StayTerms| stay.unlucky + if terms.unlucky { fresh_cues } else { 0 };
            let (want_old, want_new) = (credit(&old), credit(&now));
            let mut unlucky = stay.unlucky;
            if ever_unlucky {
                if have_unlucky != want_old && have_unlucky != want_new {
                    found.push(format!(
                        "I32 heroic unlucky drift: {} holds unlucky {have_unlucky} on turn {}, but its stay's Unlucky outcomes for {holder} are {want_new} (§6.3, R5865401, R5865402)",
                        name_of(card),
                        state.turn
                    ));
                    unlucky = want_new;
                } else {
                    unlucky = have_unlucky;
                }
            } else if have_unlucky != 0 && !fused {
                found.push(format!(
                    "I32 heroic stray unlucky: {} holds Unlucky progress on turn {} with no `unlucky` terms (§6.3, R5865401)",
                    name_of(card),
                    state.turn
                ));
            }
            // R5865401, R7759000: whether a counting play's words spelled its letters since the stay began; a
            // play no record judged (`counts: None`) may have been a cast or not.
            let new_plays = &self.heroic_plays[stay.seen_plays..];
            let spelling_plays = |terms: &StayTerms, sure: bool| {
                let Some(letters) = terms.letters.as_deref() else {
                    return 0;
                };
                let spelling = new_plays.iter().enumerate().filter(|(offset, play)| {
                    let counts = play.counts.unwrap_or(!sure);
                    let reaches = play.player == *holder || (terms.either && !play.face_down);
                    counts
                        && reaches
                        && self.heroic_words[stay.seen_plays + offset]
                            .as_deref()
                            .is_some_and(|words| heroic::spells(words, letters))
                });
                crate::capped_i32(spelling.count())
            };
            let spells_under = |terms: &StayTerms, sure: bool| {
                stay.spelled || (!terms.counted && spelling_plays(terms, sure) > 0)
            };
            // R10742002: terms that count them count each such play.
            let counted_under = |terms: &StayTerms, sure: bool| {
                let new = if terms.counted {
                    spelling_plays(terms, sure)
                } else {
                    0
                };
                stay.spelled_plays + new
            };
            let have_plays = memory.and_then(|memory| memory.spelled_plays).unwrap_or(0);
            let count_lawful = |terms: &StayTerms| {
                (counted_under(terms, true)..=counted_under(terms, false)).contains(&have_plays)
            };
            let mut plays = have_plays;
            if !fused && !count_lawful(&old) && !count_lawful(&now) {
                plays = counted_under(&now, true);
                found.push(format!(
                    "I32 heroic spelled count drift: {} counts {have_plays} plays on turn {}, but {plays} counting plays' words spelled its letters since its stay began (§6.3, R5865401, R10742002)",
                    name_of(card),
                    state.turn
                ));
            }
            let have_spelled = memory.and_then(|memory| memory.spelled) == Some(true);
            let lawful = |terms: &StayTerms| {
                if have_spelled {
                    spells_under(terms, false)
                } else {
                    !spells_under(terms, true)
                }
            };
            let spelled_new = spells_under(&now, true);
            let mut spelled = stay.spelled;
            if ever_letters {
                if !lawful(&old) && !lawful(&now) {
                    found.push(format!(
                        "I32 heroic spelled drift: {} {} spelled on turn {}, but {} counting play's words spelled its letters since its stay began (§6.3, R5865401, R7759000)",
                        name_of(card),
                        if have_spelled { "is" } else { "is not" },
                        state.turn,
                        if spelled_new { "a" } else { "no" }
                    ));
                    spelled = spelled_new;
                } else {
                    spelled = have_spelled;
                }
            } else if have_spelled && !fused {
                found.push(format!(
                    "I32 heroic stray spelled: {} is spelled on turn {} with no `letters` terms (§6.3, R5865401)",
                    name_of(card),
                    state.turn
                ));
            }
            let seen_plays = self.heroic_plays.len();
            if let Some(stay) = self.hand_stay.get_mut(id) {
                stay.seen_cues += fresh_cues;
                stay.seen_plays = seen_plays;
                stay.unlucky = unlucky;
                stay.spelled = spelled;
                stay.spelled_plays = plays;
                stay.terms = Some(now);
                stay.ever_unlucky = ever_unlucky;
                stay.ever_letters = ever_letters;
            }
        }
        found
    }

    /// R1062: an "Animated on your turn" card entered earlier enters nothing animating at its turn start, but
    /// does on the other `side` (R1126, R383); read off `later`, never `summonedTurn`. A `rolledBack` in
    /// `later` leaves the card as it once was, so its keyword is read as the step began.
    fn on_its_side_before_this_turn(
        &self,
        id: &str,
        side: PlayerId,
        state: &GameState,
        later: &[GameEvent],
    ) -> bool {
        if side != self.active {
            return false;
        }
        let Some(at) = self.entered.get(id).copied() else {
            return false;
        };
        let changed = later.iter().find_map(|event| match event {
            GameEvent::Degraded {
                instance_id,
                change: TuningChange::Keyword { keyword, added, also },
                ..
            }
            | GameEvent::Upgraded {
                instance_id,
                change: TuningChange::Keyword { keyword, added, also },
                ..
            } if instance_id == id
                && std::iter::once(keyword)
                    .chain(also.iter().flatten())
                    .any(|keyword| keyword.kind() == KeywordKind::AnimatedOnYourTurn) =>
            {
                Some(!*added)
            }
            GameEvent::KeywordGranted {
                instance_id,
                keyword,
                lost,
            } if instance_id == id && keyword.kind() == KeywordKind::AnimatedOnYourTurn => {
                Some(lost.is_some())
            }
            _ => None,
        });
        let restored = later
            .iter()
            .any(|event| matches!(event, GameEvent::RolledBack { sides, .. } if sides.contains(&side)));
        // An aura of the zone it animates into (a Vanilla zone) may take the keyword off, a Nerf not (R1062).
        let had = changed.unwrap_or_else(|| {
            find_instance(state, id).is_some_and(|card| {
                crate::layers::unit_has(state, card, KeywordKind::AnimatedOnYourTurn)
                    || holds_animated_on_your_turn(state, card)
            })
        });
        at < self.turn && (had || (restored && self.turn_animated.contains(id)))
    }

    /// R1829000: entries an action made by uncovering Stack pile cards, unreported (R212): a card dormant in
    /// the last state that acts now (not on a `rolledBack` side, R566, nor a fusion's kept card, R77, R1086),
    /// on `summonedTurn`'s turn from `began_on`, else the last. One uncovered unseen (R14), named by the
    /// action's `summoned` or `controlChanged`, or standing before it in a zone it names trusts `summonedTurn`
    /// only within the action, as the hole's pull is silent (R3554001).
    fn note_uncoverings(&mut self, events: &[GameEvent], state: &GameState, began_on: i32) {
        let mut restored: Vec<PlayerId> = Vec::new();
        let mut landed: Vec<(PlayerId, Row, i32)> = Vec::new();
        // `landed` as the events named it, before any rotation.
        let mut named: Vec<(PlayerId, Row, i32)> = Vec::new();
        let mut arrived: Vec<&str> = Vec::new();
        let mut kept: Vec<&str> = Vec::new();
        // §8 #52: the rotating player is the one whose card played (`RotationArgs.perspective`).
        let mut playing: Option<PlayerId> = None;
        for event in events {
            match event {
                GameEvent::CardPlayed { player, .. } => playing = Some(*player),
                // R14: the rings turn with every pile on them, so a zone a play covered is one step on.
                GameEvent::Rotated { direction } => {
                    if let Some(perspective) = playing {
                        named.extend_from_slice(&landed[named.len()..]);
                        for (player, row, lane) in landed.iter_mut() {
                            let from = crate::zones::ZoneSlot {
                                player: *player,
                                row: *row,
                                lane: *lane,
                            };
                            let to = crate::zones::ring_neighbor(from, *direction, perspective);
                            (*player, *row, *lane) = (to.player, to.row, to.lane);
                        }
                    }
                }
                GameEvent::RolledBack { sides, .. } => restored.extend(sides.iter().copied()),
                GameEvent::Summoned {
                    player,
                    row,
                    lane,
                    instance_id,
                    ..
                } => {
                    landed.push((*player, *row, *lane));
                    arrived.push(instance_id);
                }
                GameEvent::ControlChanged {
                    controller,
                    row,
                    lane,
                    instance_id,
                    ..
                } => {
                    landed.push((*controller, *row, *lane));
                    arrived.push(instance_id);
                }
                // R5865943, R9663035: a rotation or a raise covers its pile's top, and a move to the bottom the
                // card moved, which the step may uncover.
                GameEvent::Activated {
                    instance_id, ability, ..
                } if ability == crate::effects::ROTATE_PILE_ABILITY
                    || ability == crate::effects::RAISE_FROM_PILE_ABILITY
                    || ability == crate::effects::PILE_MOVE_ABILITY =>
                {
                    if let Some(Zone::Field { player, row, lane }) =
                        find_instance(state, instance_id).map(|card| card.zone.clone())
                    {
                        landed.push((player, row, lane));
                    }
                }
                // R5865941: a Unit moved onto a zone may cover, and uncover, what stands there.
                GameEvent::UnitMoved {
                    player, row, to_lane, ..
                } => landed.push((*player, *row, *to_lane)),
                GameEvent::Animated {
                    player, unit_lane, ..
                } => landed.push((*player, Row::Units, *unit_lane)),
                GameEvent::Deanimated {
                    player, backrow_lane, ..
                } => landed.push((*player, Row::Backrow, *backrow_lane)),
                GameEvent::CardAnnounced {
                    player,
                    row: Some(row),
                    lane: Some(lane),
                    ..
                } => landed.push((*player, *row, *lane)),
                GameEvent::Fused {
                    result_instance_id, ..
                } => kept.push(result_instance_id),
                _ => {}
            }
        }
        named.extend_from_slice(&landed[named.len()..]);
        let now = self.turn;
        for card in field_cards(state) {
            let Zone::Field { player, row, lane } = card.zone else {
                continue;
            };
            // I3 reports a card with no entry, which only an event gives it.
            if !self.entered.contains_key(&card.id) {
                continue;
            }
            let was_dormant = self.dormant.contains(&card.id);
            let uncovered = was_dormant
                && !restored.contains(&player)
                && !kept.contains(&card.id.as_str())
                && crate::zones::acts_on_field(state, card);
            let may_have_been = was_dormant
                || landed.contains(&(player, row, lane))
                || self
                    .stood
                    .get(&card.id)
                    .is_some_and(|stood| named.contains(stood))
                || arrived.contains(&card.id.as_str());
            let during = card.summoned_turn.filter(|turn| (began_on..=now).contains(turn));
            let at = match during {
                Some(turn) if may_have_been => Some(turn),
                None if uncovered => Some(now),
                _ => None,
            };
            if let Some(at) = at {
                self.entered.insert(card.id.clone(), at);
            }
        }
    }

    /// I1 for one unit and one would-be target set.
    fn sick_attack(
        state: &GameState,
        unit: &CardInstance,
        target_ids: &[String],
        what: &str,
    ) -> Option<String> {
        if target_ids.is_empty() {
            return None;
        }
        let keywords = crate::layers::keywords_of(state, unit);
        if has_keyword(&keywords, KeywordKind::Charge) {
            return None;
        }
        if !has_keyword(&keywords, KeywordKind::Rush) {
            return Some(format!(
                "I1 sick attack {what}: {} entered on turn {} and has neither Rush nor Charge, yet may attack {} \
                 (§4.1, R171)",
                name_of(unit),
                state.turn,
                target_ids.join(", ")
            ));
        }
        let heroes: Vec<&str> = target_ids
            .iter()
            .map(String::as_str)
            .filter(|id| id.starts_with("hero-"))
            .collect();
        if heroes.is_empty() {
            return None;
        }
        Some(format!(
            "I1 sick hero attack {what}: {} entered on turn {} with Rush and no Charge, yet may attack {} \
             (§6.1, R171)",
            name_of(unit),
            state.turn,
            heroes.join(", ")
        ))
    }

    /// I9: a `cardAnnounced` zone is its `summoned` zone (§10.5 step 4, R227), from events alone (#6522).
    /// The card matches by `instanceId` or `formerId` (R227); a hand-over to the other seat is skipped (R360,
    /// R6383000). A Counter, steal, turn end or `announce_window_opens_zones` event drops the announce; a
    /// prompt or work owed keeps it open.
    fn announced_landing(&mut self, events: &[GameEvent], state: &GameState) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for event in events {
            match event {
                GameEvent::CardAnnounced {
                    player,
                    instance_id,
                    def_id,
                    row: Some(row),
                    lane: Some(lane),
                    ..
                } => {
                    self.open_announce = Some(OpenAnnounce {
                        instance_id: instance_id.clone(),
                        def_id: def_id.clone(),
                        player: *player,
                        row: *row,
                        lane: *lane,
                        turn: self.turn,
                    });
                }
                GameEvent::Summoned {
                    player,
                    instance_id,
                    former_id,
                    row,
                    lane,
                    ..
                } => {
                    let Some(open) = self.open_announce.take() else {
                        continue;
                    };
                    let landing = *instance_id == open.instance_id
                        || former_id.as_deref() == Some(open.instance_id.as_str());
                    if landing && *player == open.player && (*row, *lane) != (open.row, open.lane) {
                        found.push(format!(
                            "I9 wrong announced zone: cardAnnounced puts {} ({}) in {}'s {} lane {} on turn {}, \
                             but its summoned lands it in {} lane {} (§10.3, §10.5 step 4, R227)",
                            open.instance_id, open.def_id, open.player, open.row, open.lane, open.turn, row, lane
                        ));
                    }
                }
                GameEvent::Countered { instance_id, .. } | GameEvent::Stolen { instance_id, .. }
                    if self
                        .open_announce
                        .as_ref()
                        .is_some_and(|open| open.instance_id == *instance_id) =>
                {
                    self.open_announce = None;
                }
                GameEvent::TurnEnded { .. }
                | GameEvent::TurnAutoEnded { .. }
                | GameEvent::GameOver { .. } => {
                    self.open_announce = None;
                }
                other if announce_window_opens_zones(other) => self.open_announce = None,
                _ => {}
            }
        }
        if state.pending.is_none() && state.work.is_empty() {
            self.open_announce = None;
        }
        found
    }

    /// I9 on an action's end state: the last `turnStarted` names turn and player, each `gameOver` the result
    /// and on a held win its card (R7053001), each seat's last
    /// `manaChanged` its mana (none read after a Glitch's `reset`, R676).
    fn announced_state(events: &[GameEvent], state: &GameState, reset: bool) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for event in events {
            let GameEvent::GameOver {
                winner,
                reason,
                won_by,
            } = event
            else {
                continue;
            };
            let held_win = winner.player().is_some()
                && matches!(
                    reason,
                    GameOverReason::WonByEffect
                        | GameOverReason::AltWin
                        | GameOverReason::Fled
                        | GameOverReason::FledDecisive
                );
            match won_by {
                Some(card) if !held_win => found.push(format!(
                    "I9 stray wonBy: gameOver names {card} on {winner} by {reason}, turn {}, which no held \
                     win ended (R7053001)",
                    state.turn
                )),
                Some(card) if crate::catalog::find_def(Some(state), card).is_none() => found.push(format!(
                    "I9 unknown wonBy: gameOver names {card}, no card, on turn {} (R7053001)",
                    state.turn
                )),
                None if held_win => found.push(format!(
                    "I9 missing wonBy: gameOver names no card for {winner} by {reason} on turn {} (R7053001)",
                    state.turn
                )),
                _ => {}
            }
            let announced = GameResult {
                winner: *winner,
                reason: *reason,
            };
            if state.result != Some(announced) {
                let held = match state.result {
                    Some(result) => format!("{} by {}", result.winner, result.reason),
                    None => "none".to_string(),
                };
                found.push(format!(
                    "I9 wrong game over: gameOver names {winner} by {reason} on turn {}, but the result is \
                     {held} (§2.5, §10.3)",
                    state.turn
                ));
            }
        }
        if reset {
            return found;
        }
        let started = events.iter().rev().find_map(|event| match event {
            GameEvent::TurnStarted { player, turn, .. } => Some((*player, *turn)),
            _ => None,
        });
        if let Some((player, turn)) = started
            && (player, turn) != (state.active, state.turn)
        {
            found.push(format!(
                "I9 wrong turn start: turnStarted names {player}'s turn {turn}, but the state is at {}'s \
                 turn {} (§2.2, §10.3)",
                state.active, state.turn
            ));
        }
        for seat in PLAYER_IDS {
            let announced = events.iter().rev().find_map(|event| match event {
                GameEvent::ManaChanged { player, current, max } if *player == seat => Some((*current, *max)),
                _ => None,
            });
            let mana = &state.players[seat].mana;
            if let Some((current, max)) = announced
                && (current, max) != (mana.current, mana.max)
            {
                found.push(format!(
                    "I9 wrong mana: {seat}'s last manaChanged says {current}/{max} on turn {}, but {seat} \
                     holds {}/{} (§2.3, §10.3)",
                    state.turn, mana.current, mana.max
                ));
            }
        }
        found
    }

    /// I9: each seat's `fatigue_count` is its announced `fatigue` events (§2.4, §10.3, R315; R240, R1362),
    /// restarted by a Glitch's reset (R676).
    fn counted_fatigue(&mut self, state: &GameState, reset: bool) -> Vec<String> {
        if reset {
            self.fatigue = state.players.map(|_, side| side.fatigue_count);
            return Vec::new();
        }
        let mut found: Vec<String> = Vec::new();
        for seat in PLAYER_IDS {
            let (counted, held) = (self.fatigue[seat], state.players[seat].fatigue_count);
            if counted != held {
                found.push(format!(
                    "I9 silent fatigue: {seat} holds fatigue count {held} on turn {}, but the stream's count for \
                     {seat} is {counted} (§2.4, §10.3, R315)",
                    state.turn
                ));
            }
        }
        found
    }

    /// I9: each 1v1 hero's health is what `damage`, `healthLost`, `healed`, `healthSet` and health `swapped`
    /// left it (§10.3, R2201000); Duos is skipped (`duos::reduce` is silent), a Glitch's reset (R676)
    /// restarts it, a silent move is reported once.
    fn counted_health(&mut self, state: &GameState, reset: bool) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for seat in PLAYER_IDS {
            let side = &state.players[seat];
            let held = side.hero.health;
            if reset || side.duos.is_some() {
                self.health[seat] = held;
                continue;
            }
            let counted = self.health[seat];
            if counted != held {
                found.push(format!(
                    "I9 silent hero health: {seat} holds hero health {held} on turn {}, but the stream's tally for \
                     {seat} is {counted} (§10.3, R2201000)",
                    state.turn
                ));
                self.health[seat] = held;
            }
        }
        found
    }

    /// I20: feeds one event into the damage tally (§4.4, §10.3, R78); `anchored` takes silent lawful writes,
    /// `anchor_all` a redealt board. Blind spot: a "health" `numberChanged` tuning goes unheld.
    fn feed_damage(&mut self, event: &GameEvent, anchored: &mut IndexSet<String>, anchor_all: &mut bool) {
        match event {
            // §4.4 step 5: the amount is what got through; the pipeline adds exactly it to `damage`.
            GameEvent::Damage {
                target_id, amount, ..
            } => {
                if let Some(held) = self.unit_damage.get_mut(target_id) {
                    *held += *amount;
                }
            }
            // `heal_unit_by` removes what it healed and emits only when that is above 0.
            GameEvent::Healed {
                target_id, amount, ..
            } => {
                if let Some(held) = self.unit_damage.get_mut(target_id) {
                    *held -= *amount;
                }
            }
            // R78: a card arrives with its damage reset.
            GameEvent::CardPlayed { instance_id, .. } => {
                self.unit_damage.insert(instance_id.clone(), 0);
            }
            GameEvent::Summoned { instance_id, via, .. } => {
                self.unit_damage.insert(instance_id.clone(), 0);
                // `reborn_step` returns a card with `max_health - 1` damage, announced by this `summoned`.
                if matches!(via, Some(KeywordKind::Reborn)) {
                    anchored.insert(instance_id.clone());
                }
            }
            // Vanilla writes damage on the card it makes, so both ids take the state's.
            GameEvent::Transformed {
                instance_id,
                new_instance_id,
                ..
            } => {
                anchored.insert(instance_id.clone());
                anchored.insert(new_instance_id.clone());
            }
            // `set_stats_on` clears `damage` with no `healed`, announced only by this.
            GameEvent::NumberChanged { instance_id, key, .. } if key == "health" => {
                anchored.insert(instance_id.clone());
            }
            // R78: a card that left the field and came back at once is reset, with no `healed`.
            GameEvent::Flickered { instance_id, .. } => {
                anchored.insert(instance_id.clone());
            }
            // `restore_board` and a Glitch's boards rewrite fields with no event per card.
            GameEvent::RolledBack { .. }
            | GameEvent::Glitched {
                outcome: crate::wire::GlitchOutcome::Boards,
                ..
            } => *anchor_all = true,
            _ => {}
        }
    }

    /// I20 on an action's end state: each field card's `damage` is what `damage` and `healed` left it (§4.4,
    /// §10.3, R78), as `counted_health` does a hero's. An unseen card, or one `anchored` or under `reset`
    /// (R676), takes the state's; one gone from the field is dropped (R78 zeroed it). A silent move is
    /// reported once, then followed.
    ///
    /// No stride: one clone-free pass, so a stride would only delay a report. Seeds 1–200, 4 cores
    /// (2026-11-22): 1v1 52 s without, 54–57 s with; Duos 146 s, 151–152 s; handicap 51 s with: each under
    /// the 10% that would call for one.
    fn counted_damage(&mut self, state: &GameState, reset: bool, anchored: &IndexSet<String>) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        let held_now = field_damage(state);
        self.unit_damage.retain(|id, _| held_now.contains_key(id));
        for (id, held) in held_now {
            let counted = match self.unit_damage.get(&id) {
                Some(counted) if !reset && !anchored.contains(&id) => *counted,
                _ => held,
            };
            if counted != held {
                let name = find_instance(state, &id).map_or("a card", |card| card.def_id.as_str());
                found.push(format!(
                    "I20 silent card damage: {name} ({id}) holds damage {held} on turn {}, but the stream's tally \
                     for it is {counted} (§4.4, §10.3, R78)",
                    state.turn
                ));
            }
            self.unit_damage.insert(id, held);
        }
        found
    }

    /// R2201000: a floored hero's tally reads its floor after any move that would take it lower.
    fn hold_hero_floor(&mut self, seat: PlayerId, state: &GameState) {
        if let Some(floor) = crate::state::hero_floor_of(state, seat)
            && self.health[seat] < floor
        {
            self.health[seat] = floor;
        }
    }

    fn hero_loses(&mut self, seat: PlayerId, amount: i32, state: &GameState) {
        self.health[seat] -= amount;
        self.hold_hero_floor(seat, state);
    }

    /// I1 and I3 on the state the next action is chosen in, noting I12, I18, I19, I21, I23 and I29's start; opens
    /// I22's draw and I18's hook records (`testkit::seams`). Empty when clean.
    pub fn before(&mut self, state: &GameState, player: PlayerId, action: &ActionBody) -> Vec<String> {
        // I22's draws and the run record from here to `after` are the step's (R5432000, R5500000, R5646000).
        crate::testkit::seams::start_target_draws();
        crate::testkit::seams::start_run_record();
        // I18: the forecast the seat was shown for the attack it chose, kept for `after` (R3100000).
        self.forecast_kept = None;
        self.note_slumber(state);
        self.note_immune(state);
        self.note_immutable(state);
        self.note_lying(state);
        if self.judge_forecast
            && let ActionBody::Attack {
                attacker_id,
                target_id,
            } = action
        {
            self.forecast_kept = crate::query::combat_forecast(state, player)
                .attacks
                .into_iter()
                .find(|entry| entry.attacker_id == *attacker_id && entry.target_id == *target_id)
                .map(|entry| KeptForecast {
                    turn: state.turn,
                    attacker: card_label(state, attacker_id),
                    target: card_label(state, target_id),
                    foreseeable: foreseeable_attack(state, attacker_id, target_id),
                    entry,
                });
        }
        // I18: hook runs from here are the step's, opened after the hook-free forecast (R5453000).
        crate::testkit::seams::start_hook_runs();
        let mut found: Vec<String> = Vec::new();
        self.chosen_exertion = match action {
            ActionBody::Attack { attacker_id, .. } => {
                Some((attacker_id, crate::combat::ExertionKind::Attack))
            }
            ActionBody::SwitchPosition { instance_id } => {
                Some((instance_id, crate::combat::ExertionKind::Switch))
            }
            _ => None,
        }
        .and_then(|(instance_id, kind)| {
            find_instance(state, instance_id).map(|card| ChosenExertion {
                instance_id: instance_id.clone(),
                def_id: card.def_id.clone(),
                kind,
                deft: crate::layers::unit_has(state, card, KeywordKind::Deft),
            })
        });
        self.note_frenzy(state);

        // R1202: a barred substitute spends its declarer's exertion with no declaration (fuzz seed 2550):
        // pre-recorded uncounted, for I4 and I2.
        // R5865856: and an Alt-Attack spends one.
        let spender = match action {
            ActionBody::Attack { attacker_id, .. } => Some(attacker_id),
            ActionBody::Activate { instance_id, .. } if has_alt_attack(state, instance_id) => {
                Some(instance_id)
            }
            _ => None,
        };
        if let Some(attacker_id) = spender {
            self.note_spent_attack(attacker_id, state.turn);
        }

        // I3: nothing is on the field that no event put there.
        for card in field_cards(state) {
            if !self.entered.contains_key(&card.id) {
                found.push(format!(
                    "I3 silent arrival: {} is on the field on turn {} with no entry event (§10.3)",
                    name_of(card),
                    state.turn
                ));
            }
        }

        // I1: only where attacks can be offered at all.
        if state.result.is_some()
            || state.pending.is_some()
            || state.phase != Phase::Main
            || player != state.active
        {
            return found;
        }
        for unit in crate::zones::active_units_of(state, player) {
            let unit: &CardInstance = unit;
            if self.entered.get(&unit.id) != Some(&state.turn) || self.is_readied(unit) {
                continue;
            }
            let targets: Vec<String> = crate::combat::attack_targets(state, unit)
                .iter()
                .map(crate::reduce::attack_target_id)
                .collect();
            if let Some(violation) = InvariantMonitor::sick_attack(state, unit, &targets, "offered") {
                found.push(violation);
            }
        }
        if let ActionBody::Attack {
            attacker_id,
            target_id,
            ..
        } = action
            && let Some(attacker) = find_instance(state, attacker_id)
            && self.entered.get(&attacker.id) == Some(&state.turn)
            && !self.is_readied(attacker)
            && let Some(violation) =
                InvariantMonitor::sick_attack(state, attacker, std::slice::from_ref(target_id), "chosen")
        {
            found.push(violation);
        }
        found
    }

    /// I31 (R5865010): pairs each flag discard with its cast by instance id (a Trap's cast sets it face down
    /// under a new one, `formerId`, R227), across windows, and judges what is owed once the state settles.
    fn discard_cast_step(&mut self, events: &[GameEvent], state: &GameState) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        let mut window_discards: i32 = 0;
        for event in events {
            if matches!(event, GameEvent::CardAnnounced { .. }) {
                self.discard_casts_begun += 1;
            }
            if let GameEvent::CardPlayed {
                instance_id,
                former_id,
                def_id,
                on_draw: Some(true),
                ..
            } = event
            {
                let paired = [Some(instance_id), former_id.as_ref()]
                    .into_iter()
                    .flatten()
                    .any(|id| self.discard_cast_owed.contains_key(id.as_str()));
                if !paired
                    && discard_flag(state, instance_id, def_id)
                    && !draw_flag(state, instance_id, def_id)
                {
                    let label = find_instance(state, instance_id)
                        .map_or_else(|| format!("{instance_id} ({def_id})"), name_of);
                    found.push(format!(
                        "I31 unowed discard cast: {label} cast with the deck-cast marker on turn {} with no discard of it before (R5865010, R3920001)",
                        state.turn,
                    ));
                }
            }
            for id in discard_moved_ids(event) {
                if let Some(owed) = self.discard_cast_owed.get_mut(id) {
                    owed.moved = true;
                }
            }
            if !discard_board_quiet(event) {
                for owed in self.discard_cast_owed.values_mut() {
                    owed.board_moved = true;
                }
            }
            if let GameEvent::Discarded {
                instance_id,
                def_id,
                owner,
                ..
            } = event
            {
                // A flag the card no longer shows (it moved on, a Trap set under a new id) still pairs its cast.
                if discard_flag(state, instance_id, def_id) {
                    window_discards += 1;
                    if window_discards > crate::config::CAST_ON_DISCARD_ACTION_CAP {
                        continue;
                    }
                }
                self.discard_cast_owed.insert(
                    instance_id.clone(),
                    OwedCast {
                        owner: *owner,
                        moved: false,
                        board_moved: false,
                    },
                );
            }
        }
        if state.result.is_none() && state.pending.is_none() && state.mulligan.is_none() {
            // R452: a chain's cap refuses a cast only after RANDOM_CAST_CHAIN_CAP casts began in it, and a
            // refusal leaves no event.
            let chain_cap = self.discard_casts_begun >= crate::config::RANDOM_CAST_CHAIN_CAP;
            for (id, owed) in std::mem::take(&mut self.discard_cast_owed) {
                let Some(card) = find_instance(state, &id) else {
                    continue;
                };
                if chain_cap || owed.moved || !discard_still_owed(state, card, &owed) {
                    continue;
                }
                found.push(format!(
                    "I31 missing discard cast: {} discarded to {}'s graveyard still sits there on turn {} with its flag, room, an unbarred owner and cap headroom, but no cast of it carries the deck-cast marker (R5865010, R3920001)",
                    name_of(card),
                    owed.owner,
                    state.turn,
                ));
            }
            self.discard_casts_begun = 0;
        }
        found
    }

    /// Feeds an action's events to the shadow; runs I2, I4, I5, I7, I9–I12, I16–I21, I23, I24, I29, I31, I35, I36 and I22 per random
    /// `target` draw (I19, I21: `before`'s run record, R5432000, R5500000).
    pub fn after(&mut self, events: &[GameEvent], state: &GameState) -> Vec<String> {
        let record = crate::testkit::seams::take_run_record();
        self.after_recorded(events, state, record.as_ref())
    }

    /// `after` with the run record already taken (as `DuosInvariantMonitor::after` does): I19 and I21 read
    /// this step's share (`RunRecord::log_for`, R5432000, R5500000).
    pub fn after_recorded(
        &mut self,
        events: &[GameEvent],
        state: &GameState,
        record: Option<&RunRecord>,
    ) -> Vec<String> {
        // The kept forecast, hook runs and I19, I21, I22 and I23 records are this step's alone.
        let kept = self.forecast_kept.take();
        let slumber = self.slumber_step.take();
        let immune = self.immune_step.take();
        let immutable = self.immutable_step.take();
        let lying = self.lying_step.take();
        let draws = crate::testkit::seams::take_target_draws();
        // In Duos, only the duel whose attack was forecast takes the hook runs (R5453000).
        let hook_runs = if kept.is_some() {
            crate::testkit::seams::take_hook_runs()
        } else {
            Vec::new()
        };
        let mut found: Vec<String> = Vec::new();
        // R1829000: the turn the action began on; an uncovering inside it happened on a turn from here on.
        let began_on = self.turn;
        // R424: an earlier action's attack readies nothing unless it left a prompt or work owed (R1869002).
        if !self.attack_open {
            self.attack = None;
            self.behind_joiners.clear();
        }

        // I2, I19 and I21: the step's share of the run record (R5432000, R5500000, R5646000).
        let log = record.map_or_else(RunLog::default, |record| record.log_for(&state.seed, events));
        let mut anchored: IndexSet<String> = IndexSet::new();
        let mut anchor_all = false;
        let mut refreshes = log.refreshes.iter().peekable();
        for (index, event) in events.iter().enumerate() {
            while let Some(refresh) = refreshes.next_if(|refresh| refresh.at <= index) {
                self.credit_refresh(&refresh.instance_id);
            }
            self.feed_damage(event, &mut anchored, &mut anchor_all);
            if let Some(violation) = self.feed_heroic(event, index, &log, state) {
                found.push(violation);
            }
            match event {
                GameEvent::TurnStarted { player, turn, .. } => {
                    self.turn = *turn;
                    self.active = *player;
                    self.attack = None;
                    self.behind_joiners.clear();
                    self.fired.clear();
                }
                GameEvent::TurnEnded { player, turn, .. } | GameEvent::TurnAutoEnded { player, turn } => {
                    // I9: a turn ends as the turn under way, the shadow's (§2.2).
                    if (*player, *turn) != (self.active, self.turn) {
                        found.push(format!(
                            "I9 wrong turn end: {} names {player}'s turn {turn}, but the turn under way is {}'s \
                             turn {} (§2.2, §10.3)",
                            event.event_type().as_str(),
                            self.active,
                            self.turn
                        ));
                    }
                }
                GameEvent::Fatigue {
                    player,
                    count,
                    amount,
                } => {
                    // I9: a fatigue draw is the seat's next, dealing FATIGUE_DAMAGE of it (§2.4, R3, R315).
                    let expected = self.fatigue[*player] + 1;
                    self.fatigue[*player] = expected;
                    if *count != expected {
                        found.push(format!(
                            "I9 wrong fatigue count: fatigue names {player}'s fatigue draw {count} on turn {}, but it \
                             is their fatigue draw {expected} (§2.4, R3, R315)",
                            self.turn
                        ));
                    }
                    let dealt = FATIGUE_DAMAGE(*count);
                    if *amount != dealt {
                        found.push(format!(
                            "I9 wrong fatigue damage: fatigue says {player}'s fatigue draw {count} deals {amount} on \
                             turn {}, but FATIGUE_DAMAGE({count}) is {dealt} (§2.4, R3, R315)",
                            self.turn
                        ));
                    }
                }
                GameEvent::Damage {
                    target_id, amount, ..
                } => {
                    // I9: the amount is what got through Armor (§4.4 step 5); a unit's hit moves no hero.
                    if let Some(seat) = hero_seat_of(target_id) {
                        self.hero_loses(seat, *amount, state);
                    }
                }
                GameEvent::HealthLost { player, amount } => self.hero_loses(*player, *amount, state),
                GameEvent::Healed {
                    target_id, amount, ..
                } => {
                    if let Some(seat) = hero_seat_of(target_id) {
                        self.health[seat] += *amount;
                    }
                }
                GameEvent::HealthSet { player, health, .. } => self.health[*player] = *health,
                GameEvent::Swapped {
                    what: SwapWhat::Health,
                } => {
                    let (one, other) = (self.health[PlayerId::P1], self.health[PlayerId::P2]);
                    self.health[PlayerId::P1] = other;
                    self.health[PlayerId::P2] = one;
                    for seat in PLAYER_IDS {
                        self.hold_hero_floor(seat, state);
                    }
                }
                GameEvent::CardPlayed { instance_id, .. }
                | GameEvent::Summoned { instance_id, .. }
                | GameEvent::ControlChanged { instance_id, .. } => {
                    self.enter(instance_id);
                    if let GameEvent::Summoned { def_id, .. } = event {
                        let back_later = summoned_later(instance_id, &events[index + 1..]);
                        self.note_drawn_keywords(instance_id, def_id, state, back_later);
                    }
                }
                GameEvent::TrapFired { instance_id, .. } => {
                    self.fired.insert(instance_id.clone());
                }
                // R5865856: one used within a step too, as in a turn My Pawn Trap plays out (R84).
                GameEvent::Activated { instance_id, .. } if has_alt_attack(state, instance_id) => {
                    self.note_spent_attack(instance_id, self.turn);
                }
                // R678: a Glitch's boards redeal both fields silently: all entered this turn.
                GameEvent::Glitched {
                    outcome: crate::wire::GlitchOutcome::Boards,
                    ..
                } => {
                    for card in field_cards(state) {
                        self.enter(&card.id);
                    }
                }
                GameEvent::Awakened { instance_id, .. } => {
                    // R2259000: an awakened card is sick this turn (`awaken_card` stamps it).
                    self.enter(instance_id);
                }
                GameEvent::Animated {
                    player,
                    instance_id,
                    carried,
                    ..
                } => {
                    // R383: entering the unit row is an entry, bar a carried Unit (C+ #33) or an unfired
                    // Animated card at its turn start (R1062, R1126); a set Unit's reveal is one (R4237000).
                    // The turn's own stage animates a Trap that fired earlier in that start: no entry (R1062).
                    let staged = log
                        .span_at(index)
                        .is_some_and(|span| log.spans[span].by == SpanBy::Game(GameStep::Turn));
                    if *carried != Some(true)
                        && ((self.fired.contains(instance_id) && !staged)
                            || !self.on_its_side_before_this_turn(
                                instance_id,
                                *player,
                                state,
                                &events[index + 1..],
                            ))
                    {
                        self.enter(instance_id);
                    }
                }
                GameEvent::Transformed {
                    instance_id,
                    new_instance_id,
                    ..
                } => {
                    if new_instance_id != instance_id {
                        self.enter(new_instance_id);
                    }
                    // R2285002: a target transformed on attack is fought and killed as its replacement.
                    if let Some(attack) = self.attack.as_mut()
                        && attack.target_id == *instance_id
                        && !attack.killed
                    {
                        attack.target_id = new_instance_id.clone();
                    }
                    if self.attack.as_ref().is_some_and(|attack| {
                        attack.killed && !attack.forced && attack.attacker_id == *instance_id
                    }) {
                        self.readied.insert(new_instance_id.clone());
                    }
                }
                GameEvent::Destroyed {
                    instance_id,
                    killer_id,
                    ..
                } => {
                    // R1203: the latest attack's, or a Prime's held behind its joiners, whose combat is last.
                    let killed_by = self
                        .attack
                        .iter_mut()
                        .chain(self.behind_joiners.iter_mut().rev())
                        .find(|attack| {
                            attack.target_id == *instance_id
                                && killer_id.as_deref() == Some(attack.attacker_id.as_str())
                                && !attack.killed
                        })
                        .map(|attack| {
                            attack.killed = true;
                            attack.attacker_id.clone()
                        });
                    if let Some(attacker_id) = killed_by {
                        // R1869002: a kill readies its attacker only via its own `afterAttack`; R3543003: or
                        // its Frenzy. R3543003: the Frenzy it began the action with, in its current stint.
                        let began_frenzied =
                            self.frenzy.get(&attacker_id) == Some(&self.stint_of(&attacker_id));
                        let answers = began_frenzied
                            // R9131026: or the Frenzy it declared with, drawn and gone within the action.
                            || log.frenzy_for(&attacker_id, index) == Some(true)
                            || find_instance(state, &attacker_id).is_some_and(|attacker| {
                                crate::scripts::script_of(state, attacker).after_attack.is_some()
                                    || crate::layers::unit_has(state, attacker, KeywordKind::Frenzy)
                            })
                            // R3543003, R781004: a gone drawn-keyword unit may have drawn Frenzy.
                            || (self.drawn_keywords.contains(&attacker_id)
                                && find_instance(state, &attacker_id)
                                    .is_none_or(|card| card.zone.z() != ZoneName::Field));
                        if answers {
                            self.credit_kill(&attacker_id);
                        }
                    }
                }
                GameEvent::Redirected {
                    what: RedirectWhat::Attack,
                    from_id,
                    to_id,
                    ..
                } => {
                    // R1122: a redirected attack's new Unit is the one a Golem must kill (R424, R42).
                    if let Some(attack) = self.attack.as_mut()
                        && attack.target_id == *from_id
                    {
                        attack.target_id = to_id.clone();
                    }
                }
                // R1086, R3543003: a Fuse (Equip too) brings ingredients' text, drawn keywords among it,
                // unreported.
                GameEvent::Fused {
                    result_instance_id,
                    def_id,
                    ..
                } => {
                    let back_later = summoned_later(result_instance_id, &events[index + 1..]);
                    self.note_drawn_keywords(result_instance_id, def_id, state, back_later);
                }
                // R3778000, R3543003: a raised number tops up a drawn-keywords list, Frenzy among it.
                GameEvent::Upgraded {
                    instance_id,
                    def_id,
                    change: TuningChange::Number { .. },
                    ..
                }
                | GameEvent::NumberChanged {
                    instance_id, def_id, ..
                }
                | GameEvent::RadiantSet {
                    instance_id, def_id, ..
                } => {
                    let back_later = summoned_later(instance_id, &events[index + 1..]);
                    self.note_drawn_keywords(instance_id, def_id, state, back_later);
                }
                GameEvent::PositionSwitched { instance_id, .. } => {
                    // R20: an effect's switch spends nothing; I12 counts only the chosen `switchPosition`'s.
                    let chosen = self
                        .chosen_exertion
                        .as_ref()
                        .filter(|chosen| {
                            chosen.kind == crate::combat::ExertionKind::Switch
                                && chosen.instance_id == *instance_id
                        })
                        .cloned();
                    if let Some(chosen) = chosen {
                        // The chosen action owns only its first matching event; later ones are effects'
                        // (R20).
                        self.chosen_exertion = None;
                        let current = self.stint_of(instance_id);
                        let switched_here = self
                            .last_switch
                            .get(instance_id)
                            .is_some_and(|mark| mark.turn == self.turn && mark.stint == current);
                        if switched_here {
                            found.push(format!(
                                "I12 second switch: {} ({}) switched position twice on turn {} in the same \
                                 field stint (§4.1 one switch exertion per turn; Deft keeps only one, R49)",
                                chosen.instance_id, chosen.def_id, self.turn
                            ));
                        }
                        let credited = self.credited_at(instance_id).unwrap_or(0);
                        let attacked_since_refresh = self.last_attack.get(instance_id).is_some_and(|mark| {
                            mark.turn == self.turn && mark.stint == current && mark.count > credited
                        });
                        if attacked_since_refresh && !chosen.deft {
                            found.push(format!(
                                "I12 switch after attack: {} ({}) switched position after declaring an attack \
                                 on turn {} in the same field stint without Deft (§4.1, R49; Windfury's first \
                                 attack spends the switch exertion, R636)",
                                chosen.instance_id, chosen.def_id, self.turn
                            ));
                        }
                        self.last_switch.insert(
                            instance_id.clone(),
                            SwitchMark {
                                turn: self.turn,
                                stint: current,
                            },
                        );
                    }
                }
                GameEvent::AttackDeclared {
                    attacker_id,
                    target_id,
                    forced,
                    instead_of,
                } => {
                    // R3139004: the action's previous no-kill attack readied an attacker whose `afterAttack`
                    // answers it (Core #89); credited here, before its next attack counts.
                    if let Some(attack) = self.attack.as_mut().filter(|attack| {
                        !attack.killed
                            && !attack.answered
                            && !attack.target_id.starts_with(HERO_TARGET_PREFIX)
                    }) {
                        attack.answered = true;
                        let previous = attack.attacker_id.clone();
                        if find_instance(state, &previous).is_some_and(|attacker| {
                            crate::scripts::script_of(state, attacker).after_attack.is_some()
                        }) {
                            self.credit_kill(&previous);
                        }
                    }
                    // R7167000: a forced attack spends (below), readies nothing (R424), may earn a credit.
                    let previous = self.attack.take();
                    // R1203: a Prime's attack waits behind its joiners' forced ones; any attack not yet fought
                    // waits behind those a Trap it met makes (Duos fuzz seed 221).
                    if *forced {
                        let unfought = |held: &ShadowAttack| !struck_since_declared(&events[..index], held);
                        self.behind_joiners
                            .retain(|prime| prime.target_id == *target_id || unfought(prime));
                        if let Some(prime) = previous.filter(|prime| {
                            !prime.killed
                                && (unfought(prime)
                                    || prime.target_id == *target_id
                                        && find_instance(state, &prime.attacker_id).is_some_and(|card| {
                                            crate::scripts::flags_of(state, card).attack_joiners == Some(true)
                                        }))
                        }) {
                            self.behind_joiners.push(prime);
                        }
                    } else {
                        self.behind_joiners.clear();
                    }
                    if *forced {
                        // R1202: its declarer's attack; I2 and I12 do not judge it.
                        let declarer = instead_of.as_deref().unwrap_or(attacker_id);
                        let current = self.stint_of(declarer);
                        // Counted only while attacks are left, as `combat::spend_attack` does.
                        let per_turn = log.allowance_for(declarer, index).unwrap_or_else(|| {
                            find_instance(state, declarer)
                                .map_or(1, |card| crate::combat::attacks_per_turn(state, card))
                        });
                        let allowed = per_turn + self.credited_at(declarer).unwrap_or(0);
                        let count = match self.last_attack.get(declarer) {
                            Some(previous) if previous.turn == self.turn && previous.stint == current => {
                                if previous.count < allowed {
                                    previous.count + 1
                                } else {
                                    previous.count
                                }
                            }
                            _ => 1,
                        };
                        self.last_attack.insert(
                            declarer.to_string(),
                            AttackMark {
                                turn: self.turn,
                                stint: current,
                                count,
                                forced: true,
                            },
                        );
                        self.attack = Some(ShadowAttack {
                            attacker_id: attacker_id.clone(),
                            target_id: target_id.clone(),
                            killed: false,
                            forced: true,
                            answered: false,
                        });
                        continue;
                    }
                    // R1202: a substitute's declaration spends its declarer's exertion; the strike is its
                    // own.
                    let declarer = instead_of.as_deref().unwrap_or(attacker_id);
                    let current = self.stint_of(declarer);
                    // R1869002: a credited declarer attacking again spends I2's speculative baseline, but
                    // proves no I12 switch refresh (a no-op `afterAttack` may precede it), so a spent switch
                    // clears only once the field shows it reset. R1202: both are `declarer`'s.
                    let switch_spent = self
                        .last_switch
                        .get(declarer)
                        .is_some_and(|mark| mark.turn == self.turn && mark.stint == current);
                    let switch_refreshed = switch_spent
                        && find_instance(state, declarer)
                            .is_some_and(|card| card.zone.z() == ZoneName::Field && !card.exertion.switched);
                    if (!switch_spent || switch_refreshed) && self.unsettled_credits.shift_remove(declarer) {
                        self.readied.insert(declarer.to_string());
                        if switch_refreshed {
                            self.last_switch.shift_remove(declarer);
                        }
                    }
                    let chosen = self.chosen_exertion.as_ref().filter(|chosen| {
                        chosen.kind == crate::combat::ExertionKind::Attack && chosen.instance_id == declarer
                    });
                    // #7377: a nested attack (R84's autopilot) by the Deft it was declared with, not the end's.
                    let deft = chosen.map_or_else(
                        || {
                            log.deft_for(declarer, index).unwrap_or_else(|| {
                                find_instance(state, declarer).is_some_and(|card| {
                                    crate::layers::unit_has(state, card, KeywordKind::Deft)
                                })
                            })
                        },
                        |chosen| chosen.deft,
                    );
                    let switched_here = self
                        .last_switch
                        .get(declarer)
                        .is_some_and(|mark| mark.turn == self.turn && mark.stint == current);
                    if switched_here && !deft {
                        let who = chosen.map_or_else(
                            || find_instance(state, declarer).map_or_else(|| declarer.to_string(), name_of),
                            |chosen| format!("{} ({})", chosen.instance_id, chosen.def_id),
                        );
                        found.push(format!(
                            "I12 attack after switch: {who} declared an attack after switching position on turn \
                             {} in the same field stint without Deft (§4.1, R49; Windfury does not restore the \
                             switch exertion, R636)",
                            self.turn
                        ));
                    }
                    let previous = self.last_attack.get(declarer).copied();
                    let repeat = previous
                        .is_some_and(|previous| previous.turn == self.turn && previous.stint == current);
                    let mark = AttackMark {
                        turn: self.turn,
                        stint: current,
                        count: match previous {
                            Some(previous) if repeat => previous.count + 1,
                            _ => 1,
                        },
                        forced: false,
                    };
                    // R3550001: "can attack N times per turn" declares N; R636: Windfury two. R5646000: what
                    // the engine judged the declaration with, else, in a list no step recorded (a test's,
                    // setup's), the declarer as the action left it.
                    let per_turn = log.allowance_for(declarer, index).unwrap_or_else(|| {
                        find_instance(state, declarer)
                            .map_or(1, |card| crate::combat::attacks_per_turn(state, card))
                    });
                    // R1869002, R9659000: each kill credit is one attack more.
                    let allowed = per_turn + self.credited_at(declarer).unwrap_or(0);
                    if mark.count > allowed {
                        let who = match find_instance(state, declarer) {
                            None => declarer.to_string(),
                            Some(unit) => name_of(unit),
                        };
                        found.push(format!(
                            "I2 extra attack: {who} declared attack number {} on turn {} without re-entering the \
                             field (§4.1 one exertion per turn, R171; Windfury two, R636)",
                            mark.count, self.turn
                        ));
                    }
                    self.last_attack.insert(declarer.to_string(), mark);
                    self.attack = Some(ShadowAttack {
                        attacker_id: attacker_id.clone(),
                        target_id: target_id.clone(),
                        killed: false,
                        forced: false,
                        answered: false,
                    });
                }
                _ => {}
            }
        }

        for refresh in refreshes {
            self.credit_refresh(&refresh.instance_id);
        }

        // R3139004: an attacker answering an attack on a Unit (Core #89) is readied either way, earning a
        // kill's credit, taken back if still spent.
        let unanswered = self.attack.as_mut().filter(|attack| {
            !attack.killed && !attack.answered && !attack.target_id.starts_with(HERO_TARGET_PREFIX)
        });
        if let Some(attack) = unanswered {
            attack.answered = true;
            let attacker_id = attack.attacker_id.clone();
            let answers = find_instance(state, &attacker_id).is_some_and(|attacker| {
                attacker.zone.z() == ZoneName::Field
                    && crate::scripts::script_of(state, attacker).after_attack.is_some()
            });
            if answers {
                self.credit_kill(&attacker_id);
            }
        }
        self.settle_kill_credits(state);

        // I9: what the action announced is the state it left (§10.3); a Glitch's reset moves `resets` (R676).
        let reset = state.resets != self.resets;
        self.resets = state.resets;
        found.extend(InvariantMonitor::announced_state(events, state, reset));
        if reset {
            self.open_announce = None;
        }
        found.extend(self.announced_landing(events, state));
        found.extend(self.counted_fatigue(state, reset));
        found.extend(self.counted_health(state, reset));
        found.extend(self.counted_damage(state, reset || anchor_all, &anchored));
        found.extend(self.heroic_stay_findings(events, state, reset));

        // R1829000: a card a Stack pile uncovers has entered, though no event says so (R212).
        if !reset {
            self.note_uncoverings(events, state, began_on);
        }
        self.dormant = dormant_cards(state);
        self.stood = standing_zones(state);
        self.turn_animated = turn_animated_cards(state);
        self.attack_open = state.pending.is_some() || !state.work.is_empty();

        // I4: the engine's bookkeeping agrees with the shadow.
        for card in field_cards(state) {
            // I3 reports a card with no entry before the next action.
            let Some(at) = self.entered.get(&card.id).copied() else {
                continue;
            };
            if card.summoned_turn != Some(at) && !self.is_readied(card) {
                let summoned = match card.summoned_turn {
                    Some(turn) => turn.to_string(),
                    None => "undefined".to_string(),
                };
                found.push(format!(
                    "I4 entry mismatch: {} has summonedTurn {summoned} on turn {}, but its latest entry event was \
                     on turn {at} (§4.1, R83, R171)",
                    name_of(card),
                    state.turn
                ));
            }
            if card.exertion.attacked {
                let mark = self.last_attack.get(&card.id);
                if mark.is_none_or(|mark| mark.stint != self.stint_of(&card.id)) {
                    found.push(format!(
                        "I4 stale exertion: {} has a spent attack on turn {} that it did not declare since its \
                         latest entry (§4.1, R171)",
                        name_of(card),
                        state.turn
                    ));
                }
            }
        }

        // I36 (§19.3, R10743000): the step's takes join the shadow before the piles are held whole.
        join_pile_takes(&mut self.jlards_taken, events, reset);
        found.extend(jlards_pile_findings(state, &self.jlards_taken));
        found.extend(branch_state_findings(events, state));
        found.extend(self.discard_cast_step(events, state));
        // I19: nothing reached a card Dormant as the step began (§6.1 Dormant, R1839000).
        if let Some(step) = &slumber {
            found.extend(slumber_reach_findings(step, events, state, &log));
        }
        // I21: no Spell reached a Unit Immune to Spells as the step began (§6.1, R4453000).
        if let Some(step) = &immune {
            found.extend(immune_reach_findings(step, events, state, &log));
        }
        // I23: nothing changed the text of a card Immutable as the step began (§6.1, R23, R4353000).
        if let Some(step) = &immutable {
            found.extend(immutable_text_findings(step, events, state, &log));
        }
        // I29: no card lying on a unit zone as the step began attacked, was attacked, was hit in combat or
        // switched (R4665000).
        if let Some(step) = &lying {
            found.extend(lying_step_findings(step, events, state));
        }
        // I22: every random target draw aimed where its source may (R452, R1200).
        found.extend(draws.iter().flat_map(target_draw_findings));
        // I34 (R8517000).
        if record.is_some() {
            found.extend(cause_findings(events, state, &log));
        }
        // I18: a plain attack did what its seat's forecast said (R3100000, R4111000).
        if let Some(kept) = kept
            && kept.foreseeable
            && plain_combat(events, state, &kept.entry, &hook_runs)
        {
            self.forecast_judged += 1;
            let forecast = PlayedAttack::forecast(&kept.entry);
            let splashed: Vec<String> = kept
                .entry
                .splash
                .iter()
                .map(|hit| hit.instance_id.clone())
                .collect();
            let played = PlayedAttack::read(
                events,
                state,
                &kept.entry.attacker_id,
                &kept.entry.target_id,
                &splashed,
            );
            if played != forecast {
                found.push(format!(
                    "I18 forecast drift: {} attacking {} on turn {} was forecast {forecast} but did {played} \
                     (R3100000)",
                    kept.attacker, kept.target, kept.turn
                ));
            }
        }
        // A chosen action confirms only this reduction (in Duos, `after` also visits the other duel).
        self.chosen_exertion = None;
        found
    }

    /// I6 (the view, the listing and the AI's concealed copy, R222), I13, I15, I22, I25, I27, I29 and
    /// I32 for both seats on a fuzz state, panics reported. Empty when clean.
    pub fn hidden(&self, state: &GameState) -> Vec<String> {
        hidden_findings(state, &built_views(|| state))
    }

    /// I8 on a fuzz state for the seat that may act: each unlisted action `reducer` accepts. Empty when clean.
    pub fn unlisted(
        &self,
        state: &GameState,
        reducer: impl Fn(&GameState, &Action) -> ReduceResult,
    ) -> Vec<String> {
        let Some(player) = crate::reduce::seat_to_act(state) else {
            return Vec::new();
        };
        let legal = crate::reduce::legal_actions(state, player);
        let mut probed = state.clone();
        probed.applied = Vec::new();
        unlisted_forged(state, player, &player, &legal, "legalActions", |body| {
            reducer(&probed, &Action::new(body, player, I8_NONCE))
                .error
                .is_none()
        })
    }

    /// I14 on a fuzz state for both seats: the listed actions `reducer` refuses. Empty when clean.
    pub fn listed(
        &self,
        state: &GameState,
        reducer: impl Fn(&GameState, &Action) -> ReduceResult,
    ) -> Vec<String> {
        self.listed_findings(state, reducer)
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    /// `listed` with each finding's branch action and events beside its message (#5154).
    pub fn listed_findings(
        &self,
        state: &GameState,
        reducer: impl Fn(&GameState, &Action) -> ReduceResult,
    ) -> Vec<ListedFinding> {
        let mut found: Vec<ListedFinding> = Vec::new();
        for seat in PLAYER_IDS {
            let legal = crate::reduce::legal_actions(state, seat);
            found.extend(listed_findings(state, seat, &legal, &reducer));
        }
        found
    }
}

/// `run`'s value, or its panic's message.
fn caught<T>(run: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(run)).map_err(|payload| panic_text(&*payload))
}

/// A seat's `view_for`, or the message it threw, for each check that reads the view to report.
type BuiltView = Result<PlayerView, String>;

/// Both seats' views of `game`'s state, which it reads inside the catch.
fn built_views<'a>(game: impl Fn() -> &'a GameState) -> PerPlayer<BuiltView> {
    let build = |viewer| caught(|| crate::view_for::view_for(game(), viewer));
    PerPlayer::new(build(PlayerId::P1), build(PlayerId::P2))
}

/// `InvariantMonitor::hidden` over views already built.
fn hidden_findings(state: &GameState, views: &PerPlayer<BuiltView>) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for viewer in PLAYER_IDS {
        let checked = views[viewer].as_ref().map_err(String::clone).and_then(|view| {
            caught(|| {
                let legal = crate::reduce::legal_actions(state, viewer);
                // One hidden set a seat, for both checks that read it.
                let hidden = hidden_from(state, viewer);
                // I13 and I15 read the same view and listing (R2975000, R3061000).
                let mut violations = information_violations_against(state, viewer, view, &legal, &hidden);
                violations.extend(play_reason_violations(state, viewer, view, &legal));
                violations.extend(activation_reason_violations(state, viewer, view, &legal));
                violations.extend(hole_play_findings(state, viewer, &legal));
                violations.extend(void_play_findings(state, viewer, &legal));
                violations.extend(lying_listing_findings(state, viewer, &legal));
                // I6: and the AI's blurred copy, which blanks what the hidden set hides and no more (R222).
                let mut copy = crate::subsystems::scorer::concealed_copy(state, viewer);
                if let Some(tamper) = COPY_TAMPER.with(Cell::get) {
                    tamper(&mut copy);
                }
                violations.extend(concealed_copy_findings_of(state, viewer, &copy, &hidden));
                // I22: and every target the listing declares (R450, #4540).
                violations.extend(listed_target_findings(state, viewer, &legal));
                // I32: and no Mighty a shut terms lists (R5865401).
                violations.extend(mighty_listing_findings(state, viewer, &legal));
                violations
            })
        });
        match checked {
            Ok(violations) => found.extend(violations),
            Err(text) => {
                found.push(format!(
                    "I6 view threw: viewFor or legalActions for {viewer} on turn {}: {text} (§10.8)",
                    state.turn
                ));
            }
        }
    }
    // I22: every option an open target prompt offers (R450, #4540).
    found.extend(offered_target_findings(state));
    found
}

/// Redaction checks on a `DuosView` (§13.6, B22, B23): enemy `ended` all `false`, enemy `passes_left` all
/// `0`, `concede_offered_by` the viewer's own team.
pub fn check_duos_view_redaction(view: &DuosView) -> Vec<String> {
    let mut violations = Vec::new();
    if view.enemy.ended.iter().any(|&e| e) {
        violations.push(format!(
            "I6 duos leak: enemy ended leaked {:?} to {} (§13.6, B22)",
            view.enemy.ended, view.seat
        ));
    }
    if view.enemy.passes_left.iter().any(|&p| p != 0) {
        violations.push(format!(
            "I6 duos leak: enemy passes_left leaked {:?} to {} (§13.6, B22)",
            view.enemy.passes_left, view.seat
        ));
    }
    if let Some(offer) = view.concede_offered_by
        && offer.team() != view.seat.team()
    {
        violations.push(format!(
            "I6 duos leak: enemy concede offer from {offer} leaked to {} (§13.6)",
            view.seat
        ));
    }
    violations
}

/// A tamper callback for testing seat redaction on a generated `DuosView`.
pub type DuosViewTamper = std::sync::Arc<dyn Fn(&mut DuosView) + Send + Sync>;

/// The Duos monitor: a monitor per duel, plus cross-duel hidden information, redaction and pool bounds
/// (§13.4).
pub struct DuosInvariantMonitor {
    monitors: [InvariantMonitor; DUOS_DUELS],
    pub view_tamper: Option<DuosViewTamper>,
}

impl Clone for DuosInvariantMonitor {
    fn clone(&self) -> Self {
        DuosInvariantMonitor {
            monitors: self.monitors.clone(),
            view_tamper: self.view_tamper.clone(),
        }
    }
}

impl std::fmt::Debug for DuosInvariantMonitor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DuosInvariantMonitor")
            .field("monitors", &self.monitors)
            .field("view_tamper", &self.view_tamper.as_ref().map(|_| "<tamper fn>"))
            .finish()
    }
}

pub fn create_duos_invariant_monitor(start: &DuosState) -> DuosInvariantMonitor {
    DuosInvariantMonitor::new(start)
}

impl DuosInvariantMonitor {
    pub fn new(start: &DuosState) -> DuosInvariantMonitor {
        // I18 judges each Duos attack by its duel state's forecast (`combat_forecast(&state.duels[duel],
        // seat.player())`, as `before` passes it), never by the partial one the seat's `duos_view_for` shows.
        DuosInvariantMonitor {
            monitors: [
                InvariantMonitor::new(&start.duels[0]),
                InvariantMonitor::new(&start.duels[1]),
            ],
            view_tamper: None,
        }
    }

    /// I18: how many attacks both duels' monitors held to their forecast, so a Duos filter that judges
    /// nothing shows.
    pub fn forecast_judged(&self) -> usize {
        self.monitors.iter().map(|monitor| monitor.forecast_judged).sum()
    }

    pub fn duel_monitor_mut(&mut self, duel: usize) -> &mut InvariantMonitor {
        &mut self.monitors[duel]
    }

    /// I1 and I3 on the next Duos action's state, with I12's snapshot and both duels' I19, I21, I23 and I29 cards.
    pub fn before(&mut self, state: &DuosState, seat: DuosSeat, action: &DuosActionBody) -> Vec<String> {
        let duel = seat.duel();
        let violations = match action {
            DuosActionBody::Duel { body } => {
                self.monitors[duel].before(&state.duels[duel], seat.player(), body)
            }
            DuosActionBody::Pass { .. } | DuosActionBody::Concede => {
                self.monitors[duel].before(&state.duels[duel], seat.player(), &ActionBody::EndTurn)
            }
        };
        for (other, monitor) in self.monitors.iter_mut().enumerate() {
            if other != duel
                && let Some(other_state) = state.duels.get(other)
            {
                monitor.note_slumber(other_state);
                monitor.note_immune(other_state);
                monitor.note_immutable(other_state);
                monitor.note_lying(other_state);
            }
        }
        violations
            .into_iter()
            .map(|v| format!("duel {duel}: {v}"))
            .collect()
    }

    /// Feeds an action's events to both duels' monitors (I2, I4, I5, I7, I9–I12, I16, I17, I19–I21, I23, I24, I29, I32, I35), I22
    /// per draw by duel, and pool bounds (§13.4).
    pub fn after(&mut self, events: &[DuosEvent], state: &DuosState) -> Vec<String> {
        // I22: the draws, taken before the duels' `after`s would file all under the first; seeds name duels.
        let draws = crate::testkit::seams::take_target_draws();
        // I19 and I21: the run record, taken once; each duel reads its seed's streams (R5432000, R5500000).
        let record = crate::testkit::seams::take_run_record();
        let mut found = Vec::new();
        // I32: a passed card's new stay starts at the pass, before the settle that follows it (R5865401).
        for event in events {
            if let DuosEvent::Passed {
                from,
                to,
                instance_id,
                new_instance_id,
            } = event
            {
                let from_duel = from.duel();
                let to_duel = to.duel();
                if from_duel < DUOS_DUELS {
                    self.monitors[from_duel].drop_hand_stay(instance_id);
                }
                if to_duel < DUOS_DUELS {
                    self.monitors[to_duel].ensure_hand_stay(new_instance_id, to.player());
                }
            }
        }
        let duel_events = duos_duel_events(events);
        let reaching = duel_events.each_ref().map(|list| {
            list.iter().any(|event| {
                matches!(
                    event,
                    GameEvent::HookResolving { .. } | GameEvent::TrapFired { .. } | GameEvent::Damage { .. }
                )
            })
        });
        for (duel, duel_events_list) in duel_events.iter().enumerate().take(DUOS_DUELS) {
            // R5453000: the other duel's text or damage in the step may reach the pools, past this forecast.
            if reaching
                .iter()
                .enumerate()
                .any(|(other, reached)| other != duel && *reached)
            {
                self.monitors[duel].forecast_kept = None;
            }
            if duel < state.duels.len() {
                let violations =
                    self.monitors[duel].after_recorded(duel_events_list, &state.duels[duel], record.as_ref());
                found.extend(violations.into_iter().map(|v| format!("duel {duel}: {v}")));
            }
        }
        for draw in &draws {
            let duel = state.duels.iter().position(|duel| duel.seed == draw.state.seed);
            found.extend(target_draw_findings(draw).into_iter().map(|v| match duel {
                Some(duel) => format!("duel {duel}: {v}"),
                None => v,
            }));
        }
        found.extend(duos_pool_findings(state));
        found
    }

    /// I14 on every seat's `duos_legal_actions` (§10.2, R7358000), each through `reducer` on a copy; reads no
    /// duel monitor and feeds none (`duos_listed_refused`). Empty once the game is over.
    pub fn listed(
        &self,
        state: &DuosState,
        reducer: impl Fn(&DuosState, &DuosAction) -> DuosReduceResult,
    ) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for seat in DUOS_SEATS {
            let legal = duos_legal_actions(state, seat);
            found.extend(duos_listed_refused(state, seat, &legal, &reducer));
        }
        found
    }

    /// I8 on every seat's `duos_legal_actions` (§10.2, §13.3): each unlisted `Duel` body `reducer` accepts
    /// from the seat, forged as `unlisted_accepted` forges it and prefixed with its duel; reads no duel
    /// monitor (`duos_unlisted_accepted`). Empty once the game is over.
    pub fn unlisted(
        &self,
        state: &DuosState,
        reducer: impl Fn(&DuosState, &DuosAction) -> DuosReduceResult,
    ) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for duel in 0..DUOS_DUELS {
            for seat in DUOS_SEATS.into_iter().filter(|seat| seat.duel() == duel) {
                let legal = duos_legal_actions(state, seat);
                found.extend(
                    duos_unlisted_accepted(state, seat, &legal, &reducer)
                        .into_iter()
                        .map(|finding| format!("duel {duel}: {finding}")),
                );
            }
        }
        found
    }

    /// I6, I13, I15 and I22 for all seats via both duels' checks, plus `duos_view_for` redaction, over one
    /// `view_for` a seat.
    pub fn hidden(&self, state: &DuosState) -> Vec<String> {
        let views: [PerPlayer<BuiltView>; DUOS_DUELS] =
            std::array::from_fn(|duel| built_views(|| &state.duels[duel]));
        let mut found = Vec::new();
        for (duel, (game, views)) in state.duels.iter().zip(&views).enumerate() {
            let violations = hidden_findings(game, views);
            found.extend(violations.into_iter().map(|v| format!("duel {duel}: {v}")));
        }
        let view_of = |seat: DuosSeat| views[seat.duel()][seat.player()].clone();
        for seat in DUOS_SEATS {
            let checked = view_of(seat).and_then(|own| {
                let teammate = view_of(seat.teammate())?;
                caught(|| {
                    let mut view = duos_view_of(state, seat, own, teammate);
                    if let Some(tamper) = &self.view_tamper {
                        tamper(&mut view);
                    }
                    check_duos_view_redaction(&view)
                })
            });
            match checked {
                Ok(violations) => {
                    found.extend(
                        violations
                            .into_iter()
                            .map(|v| format!("duel {} (seat {seat}): {v}", seat.duel())),
                    );
                }
                Err(text) => {
                    found.push(format!(
                        "duel {} (seat {seat}): I6 duos view threw: duos_view_for: {text} (§13.6)",
                        seat.duel()
                    ));
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::DECK_SIZE;
    use crate::duos::{duos_duel_seed, duos_view_for};
    use crate::testkit::scenario::{catalog_override, register_catalog};
    use crate::testkit::seams::hold_view_probe;
    use crate::wire::{CardDefs, DuosDecks};

    fn test_decks() -> DuosDecks {
        if catalog_override().is_none() {
            let defs: CardDefs = serde_json::from_str(include_str!("../../../cards/catalog.json"))
                .expect("crates/cards/catalog.json parses as CardDefs");
            register_catalog(defs);
        }
        let defs = catalog_override().unwrap();
        let size = usize::try_from(DECK_SIZE).unwrap();
        let ids: Vec<String> = defs
            .iter()
            .filter(|(_, def)| !def.is_token())
            .map(|(id, _)| id.clone())
            .take(size * 4)
            .collect();
        DuosDecks {
            a1: ids[0..size].to_vec(),
            a2: ids[size..size * 2].to_vec(),
            b1: ids[size * 2..size * 3].to_vec(),
            b2: ids[size * 3..size * 4].to_vec(),
        }
    }

    #[test]
    fn r7780007_a_past_version_of_a_listed_sweep_is_listed() {
        let state =
            crate::testkit::duos_scenario::duos_scenario("r7780007", test_decks(), None).duels[0].clone();
        for id in [
            "stinkyscapeplus-079@v0.6.7k",
            "stinkyscapeplus-080@v0.7.3c",
            "stinkyscapeplus-004@v0.6.5b",
        ] {
            assert!(listed_or_fused(&state, &BOARD_SWEEPS, id), "{id}");
        }
        assert!(
            !listed_or_fused(&state, &BOARD_SWEEPS, "stinkyscapeplus-004"),
            "S+ #4 sweeps no more"
        );
    }

    fn announced(id: &str, player: PlayerId, row: Row, lane: i32) -> GameEvent {
        GameEvent::CardAnnounced {
            player,
            instance_id: id.to_string(),
            def_id: "c001".to_string(),
            card_type: CardType::Unit,
            cost_paid: 1,
            targets: Vec::new(),
            row: Some(row),
            lane: Some(lane),
            face_down: None,
        }
    }

    fn landed(id: &str, former: Option<&str>, player: PlayerId, row: Row, lane: i32) -> GameEvent {
        GameEvent::Summoned {
            player,
            instance_id: id.to_string(),
            def_id: "c001".to_string(),
            row,
            lane,
            former_id: former.map(str::to_string),
            source_id: None,
            arrived_during: None,
            exits_from: None,
            creator: None,
            via: None,
        }
    }

    /// The `I9 wrong announced zone` findings of steps fed to a fresh duel's monitor.
    fn i9_announce_steps(steps: &[(&[GameEvent], bool)]) -> Vec<String> {
        let duos = crate::testkit::duos_scenario::duos_scenario("i9-announce", test_decks(), None);
        let mut state = duos.duels[0].clone();
        let mut monitor = create_invariant_monitor(&state);
        let mut found = Vec::new();
        for (events, paused) in steps {
            state.work.clear();
            if *paused {
                state.work.push(crate::state::WorkItem {
                    id: "w".to_string(),
                    seq: 0,
                    owner: PlayerId::P1,
                    resume: crate::state::Resume {
                        def_id: "c001".to_string(),
                        hook: "onPlay".to_string(),
                        step: "s".to_string(),
                        radiant: false,
                        instance_id: None,
                        data: IndexMap::new(),
                    },
                });
            }
            found.extend(
                monitor
                    .after(events, &state)
                    .into_iter()
                    .filter(|f| f.starts_with("I9 wrong announced zone")),
            );
        }
        found
    }

    #[test]
    fn i9_announced_lane_must_be_the_landed_lane() {
        let events = [
            announced("p1-9", PlayerId::P1, Row::Units, 0),
            landed("p1-9", None, PlayerId::P1, Row::Units, 1),
        ];
        let found = i9_announce_steps(&[(&events, false)]);
        assert_eq!(found.len(), 1, "{found:?}");
        let turn = create_invariant_monitor(
            &crate::testkit::duos_scenario::duos_scenario("i9-announce", test_decks(), None).duels[0],
        )
        .turn;
        assert!(found[0].contains("p1-9"), "{}", found[0]);
        assert!(found[0].contains("units lane 0"), "{}", found[0]);
        assert!(found[0].contains("units lane 1"), "{}", found[0]);
        assert!(found[0].contains(&format!("turn {turn}")), "{}", found[0]);
    }

    #[test]
    fn i9_announce_matching_zone_and_untracked_events_give_no_finding() {
        let same = [
            announced("p1-9", PlayerId::P1, Row::Units, 2),
            landed("p1-9", None, PlayerId::P1, Row::Units, 2),
        ];
        let elsewhere = [
            announced("p1-9", PlayerId::P1, Row::Units, 2),
            landed("p1-8", None, PlayerId::P1, Row::Units, 0),
        ];
        let mut bare = announced("p1-9", PlayerId::P1, Row::Units, 2);
        if let GameEvent::CardAnnounced { row, lane, .. } = &mut bare {
            (*row, *lane) = (None, None);
        }
        let spell = [bare, landed("p1-9", None, PlayerId::P1, Row::Units, 0)];
        assert_eq!(
            i9_announce_steps(&[(&same, false), (&elsewhere, false), (&spell, false)]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i9_announce_matches_a_face_down_set_through_former_id() {
        let same = [
            announced("p1-9", PlayerId::P1, Row::Backrow, 1),
            landed("p1-40", Some("p1-9"), PlayerId::P1, Row::Backrow, 1),
        ];
        assert_eq!(i9_announce_steps(&[(&same, false)]), Vec::<String>::new());
        let moved = [
            announced("p1-9", PlayerId::P1, Row::Backrow, 1),
            landed("p1-40", Some("p1-9"), PlayerId::P1, Row::Backrow, 2),
        ];
        assert_eq!(i9_announce_steps(&[(&moved, false)]).len(), 1);
    }

    #[test]
    fn i9_a_countered_play_is_not_followed() {
        let countered = [
            announced("p1-9", PlayerId::P1, Row::Units, 0),
            GameEvent::Countered {
                player: PlayerId::P1,
                instance_id: "p1-9".to_string(),
                def_id: "c001".to_string(),
                by_instance_id: None,
                to: crate::wire::CounteredTo::Graveyard,
            },
            landed("p1-9", None, PlayerId::P1, Row::Units, 1),
        ];
        let stolen = [
            announced("p1-9", PlayerId::P1, Row::Units, 0),
            GameEvent::Stolen {
                instance_id: "p1-9".to_string(),
                def_id: "c001".to_string(),
                from: PlayerId::P1,
                to: PlayerId::P2,
                zone: ZoneName::Resolving,
                readable_from: None,
            },
            landed("p1-9", None, PlayerId::P1, Row::Units, 1),
        ];
        assert_eq!(
            i9_announce_steps(&[(&countered, false), (&stolen, false)]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i9_a_summon_in_the_announce_window_skips_the_comparison() {
        let events = [
            announced("p1-9", PlayerId::P1, Row::Units, 0),
            landed("p1-30", None, PlayerId::P1, Row::Units, 0),
            landed("p1-9", None, PlayerId::P1, Row::Units, 1),
        ];
        assert_eq!(i9_announce_steps(&[(&events, false)]), Vec::<String>::new());
        let locked = [
            announced("p1-9", PlayerId::P1, Row::Units, 0),
            GameEvent::Locked {
                player: PlayerId::P1,
                row: Row::Units,
                lane: 0,
            },
            landed("p1-9", None, PlayerId::P1, Row::Units, 1),
        ];
        assert_eq!(i9_announce_steps(&[(&locked, false)]), Vec::<String>::new());
    }

    #[test]
    fn i9_a_hand_over_to_the_opponent_is_lawful() {
        let events = [
            announced("p1-9", PlayerId::P1, Row::Units, 0),
            landed("p1-9", None, PlayerId::P2, Row::Units, 3),
        ];
        assert_eq!(i9_announce_steps(&[(&events, false)]), Vec::<String>::new());
    }

    #[test]
    fn i9_an_announce_carries_across_a_prompt() {
        let first = [announced("p1-9", PlayerId::P1, Row::Units, 0)];
        let second = [landed("p1-9", None, PlayerId::P1, Row::Units, 1)];
        assert_eq!(i9_announce_steps(&[(&first, true), (&second, false)]).len(), 1);
        assert_eq!(
            i9_announce_steps(&[(&first, false), (&second, false)]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i18_a_duos_duel_monitor_judges_the_forecast() {
        let state = crate::testkit::duos_scenario::duos_scenario("i18-duos", test_decks(), None);
        let monitor = create_duos_invariant_monitor(&state);
        assert_eq!(monitor.monitors.len(), DUOS_DUELS);
        assert!(monitor.monitors.iter().all(|duel| duel.judge_forecast));
        assert!(create_invariant_monitor(&state.duels[0]).judge_forecast);
        assert_eq!(monitor.forecast_judged(), 0);
    }

    /// R7372001: I17 holds no mana ceiling: 100 held, current or maximum, is no fault; below 0 still is.
    #[test]
    fn r7372001_i17_finds_no_fault_in_mana_past_15() {
        let duos = crate::testkit::duos_scenario::duos_scenario("r7372001-i17", test_decks(), None);
        let mut state = duos.duels[0].clone();
        let monitor = create_invariant_monitor(&state);
        let mana_faults = |state: &GameState| -> Vec<String> {
            monitor
                .clone()
                .after(&[], state)
                .into_iter()
                .filter(|found| found.starts_with("I17") && found.contains("mana"))
                .collect()
        };
        state.players[PlayerId::P1].mana.current = 100;
        state.players[PlayerId::P2].mana.max = 100;
        assert_eq!(mana_faults(&state), Vec::<String>::new(), "100 is held");
        state.players[PlayerId::P1].mana.current = -1;
        assert_eq!(mana_faults(&state).len(), 1, "below 0 is a fault");
    }

    #[test]
    fn r5453000_a_duos_duel_with_no_forecast_leaves_the_hook_runs() {
        let state = crate::testkit::duos_scenario::duos_scenario("r5453000-duos", test_decks(), None);
        let mut monitor = create_duos_invariant_monitor(&state);
        crate::testkit::seams::start_hook_runs();
        {
            let mut duel = state.duels[1].clone();
            let seed = duel.seed.clone();
            let mut events: Vec<GameEvent> = Vec::new();
            let mut rng = crate::rng::Rng::new(&seed, 0);
            let sink = crate::script::EngineSink::new(&mut duel, &mut events, &mut rng);
            let attack = crate::testkit::seams::HookRunKind::AttackHook(crate::combat::ALLY_ATTACKS_WORK);
            crate::testkit::seams::record_hook_run(&sink, "c1", attack);
        }
        monitor.after(&[], &state);
        assert_eq!(crate::testkit::seams::take_hook_runs().len(), 1);
    }

    #[test]
    fn r5453000_the_other_duels_text_voids_a_duos_forecast() {
        let state = crate::testkit::duos_scenario::duos_scenario("r5453000-void", test_decks(), None);
        let mut monitor = create_duos_invariant_monitor(&state);
        let entry = crate::query::AttackForecast {
            attacker_id: "c1".to_string(),
            target_id: "hero-p1".to_string(),
            dealt: 5,
            taken: 0,
            kills: false,
            survives: true,
            pops: false,
            attacker_size: 1,
            target_size: 1,
            splash: Vec::new(),
            overflow: None,
        };
        monitor.monitors[1].forecast_kept = Some(KeptForecast {
            entry,
            turn: 1,
            attacker: "c1".to_string(),
            target: "hero-p1".to_string(),
            foreseeable: true,
        });
        let hook = GameEvent::HookResolving {
            source_id: "c9".to_string(),
            def_id: "core-001".to_string(),
            controller: PlayerId::P2,
            hook: crate::wire::HookKind::EndOfTurn,
            hidden_from: None,
        };
        crate::testkit::seams::start_hook_runs();
        {
            let mut duel = state.duels[0].clone();
            let seed = duel.seed.clone();
            let mut events: Vec<GameEvent> = Vec::new();
            let mut rng = crate::rng::Rng::new(&seed, 0);
            let sink = crate::script::EngineSink::new(&mut duel, &mut events, &mut rng);
            let attack = crate::testkit::seams::HookRunKind::AttackHook(crate::combat::ALLY_ATTACKS_WORK);
            crate::testkit::seams::record_hook_run(&sink, "c9", attack);
        }
        monitor.after(&[DuosEvent::Duel { duel: 0, event: hook }], &state);
        assert_eq!(
            crate::testkit::seams::take_hook_runs().len(),
            1,
            "duel 1 kept no forecast to judge"
        );
    }

    #[test]
    fn duos_monitor_clean_on_fresh_game() {
        let decks = test_decks();
        let state = crate::testkit::duos_scenario::duos_scenario("clean-duos-monitor", decks, None);
        let mut monitor = create_duos_invariant_monitor(&state);
        assert_eq!(monitor.after(&[], &state), Vec::<String>::new());
        assert_eq!(monitor.hidden(&state), Vec::<String>::new());
    }

    #[test]
    fn duos_monitor_builds_each_seats_view_once() {
        thread_local! {
            static BUILT: Cell<Vec<(String, PlayerId)>> = const { Cell::new(Vec::new()) };
        }
        let state = crate::testkit::duos_scenario::duos_scenario("one-view-a-seat", test_decks(), None);
        let of_duel = |duel: usize| PLAYER_IDS.map(|player| (state.duels[duel].seed.clone(), player));
        let _hold = hold_view_probe(|state, viewer| {
            let mut built = BUILT.take();
            built.push((state.seed.clone(), viewer));
            BUILT.set(built);
        });

        assert_eq!(
            create_duos_invariant_monitor(&state).hidden(&state),
            Vec::<String>::new()
        );
        assert_eq!(BUILT.take(), [of_duel(0), of_duel(1)].concat());

        assert_eq!(
            InvariantMonitor::new(&state.duels[0]).hidden(&state.duels[0]),
            Vec::<String>::new()
        );
        assert_eq!(BUILT.take(), of_duel(0));
    }

    #[test]
    fn duos_monitor_reports_a_view_that_throws_with_its_duel_and_seat() {
        const SEED: &str = "a2-view-throws";
        let state = crate::testkit::duos_scenario::duos_scenario(SEED, test_decks(), None);
        let mut monitor = create_duos_invariant_monitor(&state);
        let _hold = hold_view_probe(|state, viewer| {
            let a2 = DuosSeat::A2;
            assert!(
                state.seed != duos_duel_seed(SEED, a2.duel()) || viewer != a2.player(),
                "planted view panic"
            );
        });
        let threw = [
            format!(
                "duel 1: I6 view threw: viewFor or legalActions for p1 on turn {}: planted view panic (§10.8)",
                state.duels[1].turn
            ),
            "duel 0 (seat a1): I6 duos view threw: duos_view_for: planted view panic (§13.6)".to_string(),
            "duel 1 (seat a2): I6 duos view threw: duos_view_for: planted view panic (§13.6)".to_string(),
        ];
        assert_eq!(monitor.hidden(&state), threw);

        monitor.view_tamper = Some(std::sync::Arc::new(|view| {
            if view.seat == DuosSeat::B1 {
                view.enemy.ended = vec![true, false];
            }
        }));
        let found = monitor.hidden(&state);
        assert_eq!(found.len(), threw.len() + 1, "{found:?}");
        assert!(threw.iter().all(|line| found.contains(line)), "{found:?}");
        assert!(
            found
                .iter()
                .any(|line| line.starts_with("duel 0 (seat b1): I6 duos leak: enemy ended leaked")),
            "{found:?}"
        );
    }

    #[test]
    fn duos_monitor_tamper_on_one_seat_leaves_its_teammates_view() {
        thread_local! {
            static RECEIVED: Cell<Option<DuosView>> = const { Cell::new(None) };
        }
        let state = crate::testkit::duos_scenario::duos_scenario("tamper-own-copy", test_decks(), None);
        let mut monitor = create_duos_invariant_monitor(&state);
        monitor.view_tamper = Some(std::sync::Arc::new(|view| match view.seat {
            DuosSeat::A1 => {
                view.own.turn += 1;
                view.teammate.turn += 1;
            }
            DuosSeat::A2 => RECEIVED.set(Some(view.clone())),
            _ => {}
        }));
        assert_eq!(monitor.hidden(&state), Vec::<String>::new());
        assert_eq!(RECEIVED.take(), Some(duos_view_for(&state, DuosSeat::A2)));
    }

    /// I32 (R5865401, R1168000): a passed card is a new stay in its new duel, so progress it carried over is
    /// a finding there, and none once the pass ends the stay.
    #[test]
    fn i32_a_passed_card_arrives_as_a_new_stay() {
        let decks = test_decks();
        let start = crate::testkit::duos_scenario::duos_scenario("i31-pass", decks, None);
        let (from, to) = (DuosSeat::A1, DuosSeat::A2);
        let mut state = start.clone();
        let sender = &mut state.duels[from.duel()].players[from.player()];
        let mut card = sender.hand.remove(0);
        let old_id = card.id.clone();
        let target = &mut state.duels[to.duel()];
        let new_id = format!("c{}", target.next_id);
        target.next_id += 1;
        card.id = new_id.clone();
        card.zone = Zone::Hand { player: to.player() };
        card.heroic = Some(crate::heroic::HeroicMemory {
            unlucky: Some(2),
            ..Default::default()
        });
        target.players[to.player()].hand.push(card);
        let events = [DuosEvent::Passed {
            from,
            to,
            instance_id: old_id,
            new_instance_id: new_id.clone(),
        }];
        let carried: Vec<String> = create_duos_invariant_monitor(&start)
            .after(&events, &state)
            .into_iter()
            .filter(|found| found.contains("I32"))
            .collect();
        assert_eq!(carried.len(), 1, "{carried:?}");
        assert!(
            carried[0].starts_with(&format!("duel {}: I32", to.duel())),
            "{}",
            carried[0]
        );
        let received = state.duels[to.duel()].players[to.player()]
            .hand
            .last_mut()
            .expect("the passed card");
        crate::heroic::end_hand_stay(received);
        let clean: Vec<String> = create_duos_invariant_monitor(&start)
            .after(&events, &state)
            .into_iter()
            .filter(|found| found.contains("I32"))
            .collect();
        assert_eq!(clean, Vec::<String>::new());
    }

    #[test]
    fn check_duos_view_redaction_flags_enemy_ended_and_passes_leak() {
        let decks = test_decks();
        let state = crate::testkit::duos_scenario::duos_scenario("redaction-test", decks, None);
        let mut view = duos_view_for(&state, DuosSeat::A1);

        assert_eq!(check_duos_view_redaction(&view), Vec::<String>::new());

        view.enemy.ended = vec![true, false];
        let violations = check_duos_view_redaction(&view);
        assert_eq!(violations.len(), 1);
        assert!(violations[0].contains("enemy ended leaked"));

        view.enemy.ended = vec![false, false];
        view.enemy.passes_left = vec![1, 0];
        let violations = check_duos_view_redaction(&view);
        assert_eq!(violations.len(), 1);
        assert!(violations[0].contains("enemy passes_left leaked"));

        // Enemy concede offer leak (offer from B1 leaked to A1)
        view.enemy.passes_left = vec![0, 0];
        view.concede_offered_by = Some(DuosSeat::B1);
        let violations = check_duos_view_redaction(&view);
        assert_eq!(violations.len(), 1);
        assert!(violations[0].contains("enemy concede offer from b1 leaked to a1"));
    }

    #[test]
    fn duos_monitor_flags_pool_bound_overflow() {
        let decks = test_decks();
        let mut state = crate::testkit::duos_scenario::duos_scenario("pool-overflow-test", decks, None);
        let mut monitor = create_duos_invariant_monitor(&state);

        assert_eq!(monitor.after(&[], &state), Vec::<String>::new());

        state.teams.a.pool = 25;
        let findings = monitor.after(&[], &state);
        assert!(
            findings
                .iter()
                .any(|f| f.contains("pool bound: team a pool 25 > cap 20"))
        );

        state.teams.a.pool = 0;
        let findings = monitor.after(&[], &state);
        assert!(
            findings
                .iter()
                .any(|f| f.contains("pool bound: live game has team a pool 0 <= 0"))
        );
    }

    #[test]
    fn duos_monitor_leaves_a_duos_seat_s_hero_to_the_pool_bound_but_holds_its_mana_i17() {
        let mut state = crate::testkit::duos_scenario::duos_scenario("i17-duos", test_decks(), None);
        let monitor = create_duos_invariant_monitor(&state);
        // The premise: duel 0 is settled and its p1 is a Duos seat, so only the `duos` guard stops I17.
        let duel = &state.duels[0];
        assert!(duel.result.is_none() && duel.pending.is_none() && duel.mulligan.is_none());
        assert!(duel.players[PlayerId::P1].duos.is_some());
        let i17 = |found: Vec<String>| -> Vec<String> {
            found.into_iter().filter(|f| f.contains(": I17 ")).collect()
        };

        // B15's `sync_pools` writes the pool into a spent hero where no state check runs (§13.4).
        state.duels[0].players[PlayerId::P1].hero.health = 0;
        assert_eq!(i17(monitor.clone().after(&[], &state)), Vec::<String>::new());

        // The contrast: the same hero on a 1v1 seat is a live hero at 0.
        let mut one_v_one = state.clone();
        one_v_one.duels[0].players[PlayerId::P1].duos = None;
        let found = i17(monitor.clone().after(&[], &one_v_one));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("duel 0: I17 live hero at 0"), "{}", found[0]);

        state.duels[0].players[PlayerId::P1].mana.current = -1;
        let found = i17(monitor.clone().after(&[], &state));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("duel 0: I17 negative mana"), "{}", found[0]);
    }
    #[test]
    fn duos_monitor_skips_a_duos_seat_s_hero_health_i9() {
        let mut state = crate::testkit::duos_scenario::duos_scenario("i9-duos-health", test_decks(), None);
        let monitor = create_duos_invariant_monitor(&state);
        assert!(state.duels[0].players[PlayerId::P1].duos.is_some());
        let silent = |found: Vec<String>| -> Vec<String> {
            found
                .into_iter()
                .filter(|f| f.contains(": I9 silent hero health"))
                .collect()
        };

        // `duos::reduce` copies the team pool into a spent hero with no event (§13.4).
        state.duels[0].players[PlayerId::P1].hero.health = 7;
        assert_eq!(silent(monitor.clone().after(&[], &state)), Vec::<String>::new());

        // The contrast: the same silent move on a 1v1 seat is reported.
        let mut one_v_one = state.clone();
        one_v_one.duels[0].players[PlayerId::P1].duos = None;
        let found = silent(monitor.clone().after(&[], &one_v_one));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("duel 0: I9 silent hero health: p1"),
            "{}",
            found[0]
        );
    }

    /// I19: each Duos duel judges its own starting Dormant cards whoever acts; no `before`, no judging.
    #[test]
    fn i19_each_duos_duel_judges_its_dormant_cards() {
        let mut state = crate::testkit::duos_scenario::duos_scenario("i19-duos", test_decks(), None);
        let duel = &mut state.duels[1];
        let def_id = duel.players[PlayerId::P1].hand[0].def_id.clone();
        let at = Zone::Field {
            player: PlayerId::P1,
            row: Row::Units,
            lane: 1,
        };
        let mut card = crate::state::new_instance(duel, &def_id, PlayerId::P1, at);
        card.slumber = Some(crate::state::Slumber { turns: Some(2) });
        let id = card.id.clone();
        duel.players[PlayerId::P1].units[0] = Some(vec![card]);
        let hit: GameEvent = serde_json::from_value(serde_json::json!({
            "type": "damage",
            "sourceId": null,
            "targetId": id,
            "amount": 1,
            "combat": false,
        }))
        .expect("a damage event");
        let events = [DuosEvent::Duel { duel: 1, event: hit }];
        let i19 = |found: Vec<String>| -> Vec<String> {
            found.into_iter().filter(|f| f.contains(": I19 ")).collect()
        };
        let end_turn = DuosActionBody::Duel {
            body: ActionBody::EndTurn,
        };
        // A seat of duel 0 acts, and duel 1 judges its own Dormant card; a seat of duel 1 likewise.
        for seat in [DuosSeat::A1, DuosSeat::A2] {
            let mut monitor = create_duos_invariant_monitor(&state);
            monitor.before(&state, seat, &end_turn);
            let found = i19(monitor.after(&events, &state));
            assert_eq!(found.len(), 1, "{seat}: {found:?}");
            assert!(
                found[0].starts_with("duel 1: I19 reached Dormant"),
                "{}",
                found[0]
            );
            assert!(found[0].contains(&id), "{}", found[0]);
        }
        let mut unprimed = create_duos_invariant_monitor(&state);
        assert_eq!(i19(unprimed.after(&events, &state)), Vec::<String>::new());
    }

    /// I21: each Duos duel judges its own starting immune Units whoever acts; no `before`, no judging.
    #[test]
    fn i21_each_duos_duel_judges_its_immune_units() {
        let mut state = crate::testkit::duos_scenario::duos_scenario("i21-duos", test_decks(), None);
        let duel = &mut state.duels[1];
        let at = Zone::Field {
            player: PlayerId::P1,
            row: Row::Units,
            lane: 1,
        };
        let card = crate::state::new_instance(duel, "stand-in (1) 4/4 Immune to Spells", PlayerId::P1, at);
        let id = card.id.clone();
        duel.players[PlayerId::P1].units[0] = Some(vec![card]);
        let event = |value: serde_json::Value| -> DuosEvent {
            DuosEvent::Duel {
                duel: 1,
                event: serde_json::from_value(value).expect("an event"),
            }
        };
        let events = [
            event(serde_json::json!({
                "type": "hookResolving",
                "sourceId": "i21-source",
                "defId": "stand-in (0) Spell",
                "controller": "p2",
                "hook": "cry",
            })),
            event(serde_json::json!({ "type": "buffed", "instanceId": id, "attack": 1, "health": 1 })),
        ];
        let i21 = |found: Vec<String>| -> Vec<String> {
            found.into_iter().filter(|f| f.contains(": I21 ")).collect()
        };
        let end_turn = DuosActionBody::Duel {
            body: ActionBody::EndTurn,
        };
        // Duel 1 judges its immune Unit when duel 0 acts and vice versa, its record off its marker
        // (R5432000).
        let duel_events: Vec<GameEvent> = events
            .iter()
            .filter_map(|event| match event {
                DuosEvent::Duel { event, .. } => Some(event.clone()),
                _ => None,
            })
            .collect();
        for seat in [DuosSeat::A1, DuosSeat::A2] {
            let mut monitor = create_duos_invariant_monitor(&state);
            monitor.before(&state, seat, &end_turn);
            crate::testkit::seams::push_stream(crate::testkit::seams::RunStream::from_markers(
                &state.duels[1].seed,
                &duel_events,
            ));
            let found = i21(monitor.after(&events, &state));
            assert_eq!(found.len(), 1, "{seat}: {found:?}");
            assert!(
                found[0].starts_with("duel 1: I21 Spell reached Immune to Spells"),
                "{}",
                found[0]
            );
            assert!(found[0].contains(&id), "{}", found[0]);
        }
        let mut unprimed = create_duos_invariant_monitor(&state);
        assert_eq!(i21(unprimed.after(&events, &state)), Vec::<String>::new());
    }

    /// R5646000: each Duos duel reads the allowances recorded under its own seed; a stream another duel's
    /// names none of its declarations, which are read off the board the action left.
    #[test]
    fn r5646000_each_duos_duel_reads_its_own_recorded_allowances() {
        let mut state = crate::testkit::duos_scenario::duos_scenario("i2-duos", test_decks(), None);
        let duel = &mut state.duels[1];
        let at = Zone::Field {
            player: PlayerId::P1,
            row: Row::Units,
            lane: 1,
        };
        let card = crate::state::new_instance(duel, "stand-in (1) 4/4", PlayerId::P1, at);
        let id = card.id.clone();
        duel.players[PlayerId::P1].units[0] = Some(vec![card]);
        let declared = || -> GameEvent {
            serde_json::from_value(serde_json::json!({
                "type": "attackDeclared", "attackerId": id, "targetId": "hero-p2", "forced": false,
            }))
            .expect("an event")
        };
        let duel_events = [declared(), declared()];
        let events: Vec<DuosEvent> = duel_events
            .iter()
            .map(|event| DuosEvent::Duel {
                duel: 1,
                event: event.clone(),
            })
            .collect();
        let allowances = [
            crate::testkit::seams::AttackAllowance::new(&id, 0, 2),
            crate::testkit::seams::AttackAllowance::new(&id, 1, 2),
        ];
        let i2 = |found: Vec<String>| -> Vec<String> {
            found.into_iter().filter(|f| f.contains(": I2 ")).collect()
        };
        let judged_under = |seed: &str| -> Vec<String> {
            let mut monitor = create_duos_invariant_monitor(&state);
            crate::testkit::seams::start_run_record();
            crate::testkit::seams::push_stream(
                crate::testkit::seams::RunStream::new(seed, &duel_events).with_allowances(&allowances),
            );
            i2(monitor.after(&events, &state))
        };
        assert_eq!(judged_under(&state.duels[1].seed), Vec::<String>::new());
        let found = judged_under(&state.duels[0].seed);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("duel 1: I2 extra attack"), "{}", found[0]);
        assert!(found[0].contains(&id), "{}", found[0]);
    }

    /// I23 (#4609): each Duos duel judges its own Immutable cards, whichever duel's seat acts.
    #[test]
    fn i23_each_duos_duel_judges_its_immutable_cards() {
        let mut state = crate::testkit::duos_scenario::duos_scenario("i23-duos", test_decks(), None);
        let duel = &mut state.duels[1];
        let at = Zone::Field {
            player: PlayerId::P1,
            row: Row::Units,
            lane: 1,
        };
        let card = crate::state::new_instance(duel, "stand-in (1) 4/4 Indestructible", PlayerId::P1, at);
        let id = card.id.clone();
        duel.players[PlayerId::P1].units[0] = Some(vec![card]);
        let events = [DuosEvent::Duel {
            duel: 1,
            event: serde_json::from_value(serde_json::json!({
                "type": "degraded",
                "instanceId": id,
                "defId": "stand-in (1) 4/4 Indestructible",
                "change": { "kind": "stats", "attack": -1, "health": -3 },
            }))
            .expect("an event"),
        }];
        let i23 = |found: Vec<String>| -> Vec<String> {
            found.into_iter().filter(|f| f.contains(": I23 ")).collect()
        };
        let end_turn = DuosActionBody::Duel {
            body: ActionBody::EndTurn,
        };
        for seat in [DuosSeat::A1, DuosSeat::A2] {
            let mut monitor = create_duos_invariant_monitor(&state);
            monitor.before(&state, seat, &end_turn);
            let found = i23(monitor.after(&events, &state));
            assert_eq!(found.len(), 1, "{seat}: {found:?}");
            assert!(
                found[0].starts_with("duel 1: I23 Immutable text changed: degraded"),
                "{}",
                found[0]
            );
            assert!(found[0].contains(&id), "{}", found[0]);
        }
        let mut unprimed = create_duos_invariant_monitor(&state);
        assert_eq!(i23(unprimed.after(&events, &state)), Vec::<String>::new());
    }

    /// R6620000: each Duos duel reads its own seed's run record for an Immutable card's buff: its own span
    /// under the duel's seed backs it, the same stream under the other duel's seed backs nothing.
    #[test]
    fn r6620000_each_duos_duel_reads_its_own_seed_s_run_record_for_an_immutable_card() {
        let def_id = "stand-in (1) 4/4 Indestructible";
        let mut state = crate::testkit::duos_scenario::duos_scenario("r6620000-duos", test_decks(), None);
        let duel = &mut state.duels[1];
        let at = Zone::Field {
            player: PlayerId::P1,
            row: Row::Units,
            lane: 1,
        };
        let card = crate::state::new_instance(duel, def_id, PlayerId::P1, at);
        let id = card.id.clone();
        duel.players[PlayerId::P1].units[0] = Some(vec![card]);
        let duel_events: [GameEvent; 1] = [serde_json::from_value(serde_json::json!({
            "type": "buffed", "instanceId": id, "attack": 1, "health": 1,
        }))
        .expect("an event")];
        let events: Vec<DuosEvent> = duel_events
            .iter()
            .map(|event| DuosEvent::Duel {
                duel: 1,
                event: event.clone(),
            })
            .collect();
        let mut after = state.clone();
        if let Some(card) = crate::state::find_instance_mut(&mut after.duels[1], &id) {
            card.buffs.attack += 1;
            card.buffs.health += 1;
        }
        let own = [crate::testkit::seams::RunSpan::card(
            0..1,
            RunCard::named(&id, def_id),
        )];
        let judged_under = |seed: &str| -> Vec<String> {
            let mut monitor = create_duos_invariant_monitor(&state);
            monitor.before(
                &state,
                DuosSeat::A1,
                &DuosActionBody::Duel {
                    body: ActionBody::EndTurn,
                },
            );
            crate::testkit::seams::push_stream(
                crate::testkit::seams::RunStream::new(seed, &duel_events).with_spans(&own),
            );
            monitor
                .after(&events, &after)
                .into_iter()
                .filter(|f| f.contains(": I23 "))
                .collect()
        };
        assert_eq!(judged_under(&state.duels[1].seed), Vec::<String>::new());
        let found = judged_under(&state.duels[0].seed);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("duel 1: I23 Immutable record changed"),
            "{}",
            found[0]
        );
        assert!(
            found[0].contains("buffs") && found[0].contains(&id),
            "{}",
            found[0]
        );
    }

    /// I20 (#4478): each Duos duel's monitor holds its own cards' stored damage to its own events.
    #[test]
    fn i20_each_duos_duel_s_monitor_holds_its_stored_damage() {
        let mut state = crate::testkit::duos_scenario::duos_scenario("i20-duos", test_decks(), None);
        let duel = &mut state.duels[1];
        let def_id = duel.players[PlayerId::P1].hand[0].def_id.clone();
        let at = Zone::Field {
            player: PlayerId::P1,
            row: Row::Units,
            lane: 1,
        };
        let card = crate::state::new_instance(duel, &def_id, PlayerId::P1, at);
        let id = card.id.clone();
        duel.players[PlayerId::P1].units[0] = Some(vec![card]);
        let monitor = create_duos_invariant_monitor(&state);
        let i20 = |found: Vec<String>| -> Vec<String> {
            found.into_iter().filter(|f| f.contains(": I20 ")).collect()
        };
        let hit: GameEvent = serde_json::from_value(serde_json::json!({
            "type": "damage",
            "sourceId": null,
            "targetId": id,
            "amount": 1,
            "combat": false,
        }))
        .expect("a damage event");
        let events = [DuosEvent::Duel { duel: 1, event: hit }];

        let bump = |state: &mut DuosState| {
            let card = state.duels[1].players[PlayerId::P1].units[0]
                .as_mut()
                .and_then(|pile| pile.first_mut())
                .expect("the unit");
            card.damage += 1;
        };
        bump(&mut state);
        let found = i20(monitor.clone().after(&[], &state));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("duel 1: I20 silent card damage"),
            "{}",
            found[0]
        );
        assert_eq!(i20(monitor.clone().after(&events, &state)), Vec::<String>::new());
    }

    /// I22: a random target draw in a Duos action is judged once, under its own duel, whichever seat acts.
    #[test]
    fn i22_a_duos_draw_is_judged_under_the_duel_it_was_drawn_in() {
        let mut state = crate::testkit::duos_scenario::duos_scenario("i22-duos", test_decks(), None);
        let duel = &mut state.duels[1];
        let def_id = duel.players[PlayerId::P1].hand[0].def_id.clone();
        let at = Zone::Field {
            player: PlayerId::P1,
            row: Row::Units,
            lane: 1,
        };
        let mut card = crate::state::new_instance(duel, &def_id, PlayerId::P1, at);
        card.slumber = Some(crate::state::Slumber { turns: Some(2) });
        let pick = Selection::Instance {
            instance_id: card.id.clone(),
        };
        let id = card.id.clone();
        duel.players[PlayerId::P1].units[0] = Some(vec![card]);
        let i22 = |found: Vec<String>| -> Vec<String> {
            found.into_iter().filter(|f| f.contains("I22 ")).collect()
        };
        let end_turn = DuosActionBody::Duel {
            body: ActionBody::EndTurn,
        };
        let mut monitor = create_duos_invariant_monitor(&state);
        monitor.before(&state, DuosSeat::A1, &end_turn);
        crate::testkit::seams::record_target_draw(
            &state.duels[1],
            None,
            PlayerId::P1,
            TargetDrawBy::Mayor,
            std::slice::from_ref(&pick),
        );
        let found = i22(monitor.after(&[], &state));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("duel 1: I22 unlawful random target"),
            "{}",
            found[0]
        );
        assert!(
            found[0].contains(&id) && found[0].contains("R1839000"),
            "{}",
            found[0]
        );
        assert_eq!(i22(monitor.after(&[], &state)), Vec::<String>::new());
    }

    /// I22: a Duos draw across its own duel's slash is judged under that duel (R3554003).
    #[test]
    fn i22_a_duos_draw_across_its_duels_slash_is_judged_under_that_duel() {
        let mut state = crate::testkit::duos_scenario::duos_scenario("i22-duos-slash", test_decks(), None);
        let duel = &mut state.duels[1];
        let def_id = duel.players[PlayerId::P1].hand[0].def_id.clone();
        let mut place = |player: PlayerId, lane: i32| {
            let at = Zone::Field {
                player,
                row: Row::Units,
                lane,
            };
            let card = crate::state::new_instance(duel, &def_id, player, at);
            let lane = usize::try_from(lane - 1).expect("a board lane");
            duel.players[player].units[lane] = Some(vec![card.clone()]);
            card
        };
        let source = place(PlayerId::P1, 1);
        let target = place(PlayerId::P2, 5);
        let pick = Selection::Instance {
            instance_id: target.id.clone(),
        };
        let i22 = |found: Vec<String>| -> Vec<String> {
            found.into_iter().filter(|f| f.contains("I22 ")).collect()
        };
        let end_turn = DuosActionBody::Duel {
            body: ActionBody::EndTurn,
        };
        let drawn_after = |state: &DuosState| {
            let mut monitor = create_duos_invariant_monitor(state);
            monitor.before(state, DuosSeat::A1, &end_turn);
            crate::testkit::seams::record_target_draw(
                &state.duels[1],
                Some(&source),
                PlayerId::P1,
                TargetDrawBy::Mayor,
                std::slice::from_ref(&pick),
            );
            i22(monitor.after(&[], state))
        };
        assert_eq!(drawn_after(&state), Vec::<String>::new());

        state.duels[1].slashed_lane = Some(3);
        let found = drawn_after(&state);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("duel 1: I22 unlawful random target"),
            "{}",
            found[0]
        );
        assert!(
            found[0].contains(&target.id) && found[0].contains("R3554003"),
            "{}",
            found[0]
        );
    }

    /// I32: Mighty progress in hand is its stay's feeds (R5865401, R5865402, R7759000), on synthetic
    /// Gambler/Speller cards (Miho/Yates-shaped terms) with real engine flows where cheap. Overrides are
    /// thread-local and cleared by the guard, so other tests on the thread are unaffected.
    mod i32_heroic {
        use super::*;
        use crate::config::{ROLL_COIN_SIDES, ROLL_HEADS, ROLL_TAILS};
        use crate::effects;
        use crate::script::{CardScripts, Script, hook};
        use crate::testkit::PlayerId::{P1, P2};
        use crate::testkit::json_as;
        use crate::testkit::scenario::{
            Scenario, clear_overrides, register_catalog, register_scripts, scenario,
        };
        use crate::testkit::seams::{PlayFacts, RunStream, push_stream, start_run_record};
        use crate::wire::{CardDef, CardDefs, RollKind, RollResult};

        /// (4) Heroic Unit, Mighty after 2 Unlucky outcomes in hand (Radiant 1).
        const GAMBLER: &str = "i31-gambler";
        /// (4) Heroic Unit, Mighty after a "MOUSE" play in hand (Radiant: either player's).
        const SPELLER: &str = "i31-speller";
        const COUNTER: &str = "i32-counter";
        /// (0) Spell "Mouse Squeak": its words spell MOUSE.
        const MOUSE: &str = "i31-mouse";
        /// (0) Spell "Plain Card": its words spell nothing.
        const PLAIN: &str = "i31-plain";
        /// (0) Trap "Mouse Trap": its words spell MOUSE, played face-down.
        const TRAP: &str = "i31-trap";
        /// (0) Spell reporting a coin kept tails (an Unlucky outcome).
        const TAILS: &str = "i31-tails";
        /// (0) Spell reporting a coin kept heads (no outcome).
        const HEADS: &str = "i31-heads";
        /// (0) Spell whose Cry casts `MOUSE`.
        const CASTER: &str = "i31-caster";
        /// (0) Spell whose Cry casts `BOLT`, which asks for a target (the cast pauses on its prompt).
        const ASKER: &str = "i31-asker";
        /// (0) Spell "Mouse Bolt" declaring one Unit target; its words spell MOUSE.
        const BOLT: &str = "i31-bolt";
        /// (0) Spell whose Cry hands its turn to the AI (R44).
        const PLAYOUT: &str = "i31-playout";

        const NEED: i32 = 2;

        struct I31Guard;
        impl Drop for I31Guard {
            fn drop(&mut self) {
                clear_overrides();
            }
        }

        fn unit(index: u32, id: &str, name: &str) -> CardDef {
            json_as(serde_json::json!({
                "id": id,
                "index": index.to_string(),
                "name": name,
                "set": "Core",
                "type": "Unit",
                "tags": [],
                "rarity": "Common",
                "token": false,
                "cost": 4,
                "base": { "attack": 2, "health": 12, "keywords": [], "text": id },
                "radiant": { "attack": 2, "health": 12, "keywords": [], "text": id },
            }))
        }

        fn spell(index: u32, id: &str, name: &str, text: &str) -> CardDef {
            json_as(serde_json::json!({
                "id": id,
                "index": index.to_string(),
                "name": name,
                "set": "Core",
                "type": "Spell",
                "tags": [],
                "rarity": "Common",
                "token": false,
                "cost": 0,
                "base": { "keywords": [], "text": text },
                "radiant": { "keywords": [], "text": text },
            }))
        }

        fn trap(index: u32, id: &str, name: &str, text: &str) -> CardDef {
            json_as(serde_json::json!({
                "id": id,
                "index": index.to_string(),
                "name": name,
                "set": "Core",
                "type": "Trap",
                "tags": [],
                "rarity": "Common",
                "token": false,
                "cost": 0,
                "base": { "keywords": [], "text": text },
                "radiant": { "keywords": [], "text": text },
            }))
        }

        /// A Heroic face with `terms` and no text.
        fn heroic(terms: Value) -> Script {
            Script {
                modes: vec![heroic::heroic_modes(&["one"])],
                static_flags: Some(json_as(serde_json::json!({ "mighty": terms }))),
                cry: Some(hook(|_: &mut crate::script::EffectContext<'_>| Vec::new())),
                ..Script::default()
            }
        }

        /// A Spell whose Cry reports one coin kept as `face`.
        fn coin(face: i32) -> Script {
            let cry = move |_: &mut crate::script::EffectContext<'_>| {
                vec![effects::report_rolls(
                    RollKind::Coin,
                    ROLL_COIN_SIDES,
                    vec![RollResult {
                        faces: vec![face],
                        kept: 0,
                    }],
                )]
            };
            Script {
                cry: Some(hook(cry)),
                ..Script::default()
            }
        }

        fn plain_script() -> CardScripts {
            CardScripts {
                base: Script::default(),
                radiant: Script::default(),
            }
        }

        fn install() -> I31Guard {
            let mut catalog: CardDefs = IndexMap::new();
            for def in [
                unit(1, GAMBLER, "Gambler"),
                unit(2, SPELLER, "Speller"),
                unit(9, COUNTER, "Counter"),
                spell(3, MOUSE, "Mouse Squeak", "Squeak."),
                spell(4, PLAIN, "Plain Card", "Nothing."),
                trap(5, TRAP, "Mouse Trap", "Snaps shut."),
                spell(6, TAILS, "Tails", "Tails."),
                spell(7, HEADS, "Heads", "Heads."),
                spell(8, CASTER, "Caster", "Casts."),
                spell(9, ASKER, "Asker", "Casts, asking."),
                spell(10, BOLT, "Mouse Bolt", "Squeak."),
                spell(11, PLAYOUT, "Playout", "Plays."),
            ] {
                catalog.insert(def.id.clone(), def);
            }
            // `create_game` fills decks from the catalog: enough inert Units.
            for n in 0..32 {
                let id = format!("i31-filler-{n:02}");
                let def = unit(100 + n, &id, "Filler");
                catalog.insert(def.id.clone(), def);
            }
            register_catalog(catalog);
            let mut scripts: IndexMap<String, CardScripts> = IndexMap::new();
            scripts.insert(
                GAMBLER.into(),
                CardScripts {
                    base: heroic(serde_json::json!({ "unlucky": NEED })),
                    radiant: heroic(serde_json::json!({ "unlucky": 1 })),
                },
            );
            scripts.insert(
                SPELLER.into(),
                CardScripts {
                    base: heroic(serde_json::json!({ "letters": "MOUSE" })),
                    radiant: heroic(serde_json::json!({ "letters": "MOUSE", "eitherPlayer": true })),
                },
            );
            let counted = || heroic(serde_json::json!({ "letters": "MOUSE", "plays": 2 }));
            scripts.insert(
                COUNTER.into(),
                CardScripts {
                    base: counted(),
                    radiant: counted(),
                },
            );
            scripts.insert(
                TAILS.into(),
                CardScripts {
                    base: coin(ROLL_TAILS),
                    radiant: coin(ROLL_TAILS),
                },
            );
            scripts.insert(
                HEADS.into(),
                CardScripts {
                    base: coin(ROLL_HEADS),
                    radiant: coin(ROLL_HEADS),
                },
            );
            for id in [MOUSE, PLAIN, TRAP] {
                scripts.insert(id.into(), plain_script());
            }
            let cry_of = |build: fn() -> Vec<crate::script::Effect>| {
                let script = Script {
                    cry: Some(hook(move |_: &mut crate::script::EffectContext<'_>| build())),
                    ..Script::default()
                };
                CardScripts {
                    base: script.clone(),
                    radiant: script,
                }
            };
            scripts.insert(
                CASTER.into(),
                cry_of(|| vec![effects::cast_new(json_as(serde_json::json!({ "def": MOUSE })))]),
            );
            scripts.insert(
                ASKER.into(),
                cry_of(|| vec![effects::cast_new(json_as(serde_json::json!({ "def": BOLT })))]),
            );
            scripts.insert(
                PLAYOUT.into(),
                cry_of(|| vec![effects::ai_plays_out_turn(json_as(serde_json::json!({})))]),
            );
            let bolt = Script {
                targets: vec![crate::wire::TargetDecl::target(
                    1,
                    1,
                    serde_json::json!({ "side": "any", "of": ["unit"] }),
                )],
                ..Script::default()
            };
            scripts.insert(
                BOLT.into(),
                CardScripts {
                    base: bolt.clone(),
                    radiant: bolt,
                },
            );
            register_scripts(scripts);
            I31Guard
        }

        fn board(seed: &str, active: &str, p1: Value, p2: Value) -> (Scenario, I31Guard) {
            let guard = install();
            let mut sides = [p1, p2];
            for side in &mut sides {
                side["library"] = serde_json::json!([]);
            }
            let [p1, p2] = sides;
            let mut s = scenario(serde_json::json!({ "seed": seed, "active": active, "p1": p1, "p2": p2 }));
            for player in [P1, P2] {
                s.state_mut().players[player].auto_end_turn = Some(false);
            }
            (s, guard)
        }

        fn hand_id(s: &Scenario, player: PlayerId, def_id: &str) -> String {
            s.hand(player)
                .into_iter()
                .find(|card| card.def_id == def_id)
                .expect("in hand")
                .id
        }

        fn after_last(monitor: &mut InvariantMonitor, s: &Scenario) -> Vec<String> {
            monitor.after(s.last_events(), s.state())
        }

        fn i32_only(found: Vec<String>) -> Vec<String> {
            found.into_iter().filter(|f| f.contains("I32")).collect()
        }

        fn spelled(s: &Scenario, id: &str) -> bool {
            s.card(id).heroic.as_ref().and_then(|memory| memory.spelled) == Some(true)
        }

        fn unlucky(s: &Scenario, id: &str) -> i32 {
            s.card(id)
                .heroic
                .as_ref()
                .and_then(|memory| memory.unlucky)
                .unwrap_or(0)
        }

        /// R5865401, R5865402: a Gambler-style card's count equals its stay's Unlucky outcomes.
        #[test]
        fn i32_unlucky_count_matches_the_stays_outcomes() {
            let (mut s, _guard) = board(
                "i31-unlucky",
                "p1",
                serde_json::json!({ "hand": [GAMBLER, TAILS, TAILS, HEADS] }),
                serde_json::json!({}),
            );
            let gambler = hand_id(&s, P1, GAMBLER);
            let mut monitor = create_invariant_monitor(s.state());
            assert!(i32_only(monitor.after(&[], s.state())).is_empty());
            for _ in 0..2 {
                let tails = hand_id(&s, P1, TAILS);
                s.play(tails.as_str(), serde_json::json!({}));
                assert!(i32_only(after_last(&mut monitor, &s)).is_empty());
            }
            let heads = hand_id(&s, P1, HEADS);
            s.play(heads.as_str(), serde_json::json!({}));
            assert!(i32_only(after_last(&mut monitor, &s)).is_empty());
            assert_eq!(unlucky(&s, gambler.as_str()), 2, "two kept tails, no heads");
        }

        /// A count that disagrees with the stay's outcomes fails loudly.
        #[test]
        fn i32_tampered_unlucky_count_is_a_drift() {
            let (mut s, _guard) = board(
                "i31-tamper",
                "p1",
                serde_json::json!({ "hand": [GAMBLER, TAILS] }),
                serde_json::json!({}),
            );
            let mut monitor = create_invariant_monitor(s.state());
            let tails = hand_id(&s, P1, TAILS);
            s.play(tails.as_str(), serde_json::json!({}));
            assert!(i32_only(after_last(&mut monitor, &s)).is_empty());
            s.card_mut(hand_id(&s, P1, GAMBLER).as_str()).heroic = Some(heroic::HeroicMemory {
                unlucky: Some(9),
                ..Default::default()
            });
            let found = i32_only(monitor.after(&[], s.state()));
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with("I32 heroic unlucky drift"), "{}", found[0]);
        }

        /// R5865401, R7759000: a Speller-style card is marked spelled exactly when a counting play's
        /// words hold its letters.
        #[test]
        fn i32_letters_spelled_exactly_on_counting_words() {
            let (mut s, _guard) = board(
                "i31-letters",
                "p1",
                serde_json::json!({ "hand": [SPELLER, PLAIN, MOUSE] }),
                serde_json::json!({}),
            );
            let speller = hand_id(&s, P1, SPELLER);
            let mut monitor = create_invariant_monitor(s.state());
            let plain = hand_id(&s, P1, PLAIN);
            s.play(plain.as_str(), serde_json::json!({}));
            assert!(i32_only(after_last(&mut monitor, &s)).is_empty());
            assert!(!spelled(&s, speller.as_str()));
            let mouse = hand_id(&s, P1, MOUSE);
            s.play(mouse.as_str(), serde_json::json!({}));
            assert!(i32_only(after_last(&mut monitor, &s)).is_empty());
            assert!(spelled(&s, speller.as_str()));
        }

        /// R10742002: terms that count their plays hold the count, never the mark, and stay shut short of it.
        #[test]
        fn r10742002_i32_counts_the_plays_that_spelled_its_letters() {
            let (mut s, _guard) = board(
                "i32-counted-letters",
                "p1",
                serde_json::json!({ "hand": [COUNTER, PLAIN, MOUSE, MOUSE] }),
                serde_json::json!({}),
            );
            let counter = hand_id(&s, P1, COUNTER);
            let plays = |s: &Scenario| heroic::spelled_plays(s.card(counter.as_str()));
            let mut monitor = create_invariant_monitor(s.state());
            for (def, counted) in [(PLAIN, 0), (MOUSE, 1), (MOUSE, 2)] {
                let id = hand_id(&s, P1, def);
                s.play(id.as_str(), serde_json::json!({}));
                assert!(i32_only(after_last(&mut monitor, &s)).is_empty());
                assert_eq!(plays(&s), counted);
                assert!(!spelled(&s, counter.as_str()));
                assert_eq!(
                    heroic::mighty_open(s.state(), s.card(counter.as_str())),
                    counted == 2
                );
            }
            s.card_mut(counter.as_str()).heroic = Some(heroic::HeroicMemory {
                spelled_plays: Some(1),
                ..Default::default()
            });
            let found = i32_only(monitor.after(&[], s.state()));
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(
                found[0].starts_with("I32 heroic spelled count drift"),
                "{}",
                found[0]
            );
            let mighty: Vec<ActionBody> = serde_json::from_value(serde_json::json!([{
                "type": "play", "playerId": "p1", "nonce": "n", "instanceId": counter, "embiggen": true,
            }]))
            .unwrap();
            let listed = mighty_listing_findings(s.state(), P1, &mighty);
            assert!(listed[0].contains("1 of 2 plays spelled MOUSE"), "{listed:?}");
        }

        /// R10742002, R1140: a card that leaves the hand, stolen or played, starts its count again.
        #[test]
        fn r10742002_a_count_ends_with_the_hand_stay() {
            let (mut s, _guard) = board(
                "i32-count-ends",
                "p1",
                serde_json::json!({ "hand": [COUNTER, MOUSE, PLAIN] }),
                serde_json::json!({}),
            );
            let (counter, mouse) = (hand_id(&s, P1, COUNTER), hand_id(&s, P1, MOUSE));
            s.play(mouse.as_str(), serde_json::json!({}));
            assert_eq!(heroic::spelled_plays(s.card(counter.as_str())), 1);
            heroic::end_hand_stay(s.card_mut(counter.as_str()));
            assert_eq!(s.card(counter.as_str()).heroic, None);
        }

        /// R448: a countered play feeds nothing, having no `cardPlayed`.
        #[test]
        fn i32_countered_play_feeds_nothing() {
            let (mut s, _guard) = board(
                "i31-countered",
                "p1",
                serde_json::json!({ "hand": [SPELLER] }),
                serde_json::json!({}),
            );
            let speller = hand_id(&s, P1, SPELLER);
            let events = vec![
                GameEvent::CardAnnounced {
                    player: P1,
                    instance_id: "i31-mouse-1".to_string(),
                    def_id: MOUSE.to_string(),
                    card_type: CardType::Spell,
                    cost_paid: 0,
                    targets: Vec::new(),
                    row: None,
                    lane: None,
                    face_down: None,
                },
                GameEvent::Countered {
                    player: P1,
                    instance_id: "i31-mouse-1".to_string(),
                    def_id: MOUSE.to_string(),
                    by_instance_id: None,
                    to: crate::wire::CounteredTo::Graveyard,
                },
            ];
            let mut monitor = create_invariant_monitor(s.state());
            assert!(i32_only(monitor.after(&events, s.state())).is_empty());
            s.card_mut(speller.as_str()).heroic = Some(heroic::HeroicMemory {
                spelled: Some(true),
                ..Default::default()
            });
            let found = i32_only(monitor.after(&[], s.state()));
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with("I32 heroic spelled drift"), "{}", found[0]);
        }

        /// A fabricated `cardPlayed` of a Mouse Squeak by `player`, `former` its face-down id if any.
        fn mouse_played(player: PlayerId, former: Option<&str>) -> Vec<GameEvent> {
            vec![GameEvent::CardPlayed {
                player,
                instance_id: "i31-played-1".to_string(),
                def_id: MOUSE.to_string(),
                cost_paid: 0,
                x: None,
                embiggened: None,
                modes: None,
                former_id: former.map(str::to_string),
                from: None,
                arrived_during: None,
                exits_from: None,
                on_draw: None,
                from_hand: None,
                runs: None,
            }]
        }

        /// The I32 findings of one step of `events` from `start` to `state`, its run record holding `facts`
        /// (none: no record).
        fn i32_step(
            start: &GameState,
            events: &[GameEvent],
            state: &GameState,
            facts: Option<PlayFacts>,
        ) -> Vec<String> {
            let mut monitor = create_invariant_monitor(start);
            if let Some(facts) = facts {
                start_run_record();
                push_stream(RunStream::new(&state.seed, events).with_plays(&[facts]));
            }
            i32_only(monitor.after(events, state))
        }

        fn facts(cast: bool, set_as: bool) -> PlayFacts {
            PlayFacts {
                at: 0,
                cast,
                set_as,
                radiant: false,
            }
        }

        /// R70: a cast feeds nothing, and only the run record tells one from a play; a play no record judged
        /// may be either.
        #[test]
        fn i32_cast_feeds_nothing() {
            let (mut s, _guard) = board(
                "i31-cast",
                "p1",
                serde_json::json!({ "hand": [SPELLER] }),
                serde_json::json!({}),
            );
            let speller = hand_id(&s, P1, SPELLER);
            let start = s.state().clone();
            let events = mouse_played(P1, None);
            assert!(i32_step(&start, &events, s.state(), Some(facts(true, false))).is_empty());
            let found = i32_step(&start, &events, s.state(), Some(facts(false, false)));
            assert_eq!(found.len(), 1, "a play spelled it: {found:?}");
            assert!(found[0].starts_with("I32 heroic spelled drift"), "{}", found[0]);
            assert!(
                i32_step(&start, &events, s.state(), None).is_empty(),
                "unjudged: either"
            );
            s.card_mut(speller.as_str()).heroic = Some(heroic::HeroicMemory {
                spelled: Some(true),
                ..Default::default()
            });
            let found = i32_step(&start, &events, s.state(), Some(facts(true, false)));
            assert_eq!(found.len(), 1, "a cast spelled nothing: {found:?}");
            assert!(found[0].starts_with("I32 heroic spelled drift"), "{}", found[0]);
            assert!(i32_step(&start, &events, s.state(), Some(facts(false, false))).is_empty());
            assert!(
                i32_step(&start, &events, s.state(), None).is_empty(),
                "unjudged: either"
            );
        }

        /// R5865401, R1040: an opponent's play set as a Trap is face-down, as one with a `formerId` is (R227),
        /// and feeds no `eitherPlayer` face; a face-up one does.
        #[test]
        fn i32_an_opponents_card_set_as_a_trap_feeds_no_either_player_face() {
            let (mut s, _guard) = board(
                "i31-set-as",
                "p2",
                serde_json::json!({ "hand": [{ "def": SPELLER, "radiant": true }] }),
                serde_json::json!({}),
            );
            let speller = hand_id(&s, P1, SPELLER);
            let start = s.state().clone();
            let up = mouse_played(P2, None);
            let found = i32_step(&start, &up, s.state(), Some(facts(false, false)));
            assert_eq!(found.len(), 1, "a face-up play spelled it: {found:?}");
            assert!(i32_step(&start, &up, s.state(), Some(facts(false, true))).is_empty());
            assert!(
                i32_step(
                    &start,
                    &mouse_played(P2, Some("c99")),
                    s.state(),
                    Some(facts(false, false))
                )
                .is_empty()
            );
            s.card_mut(speller.as_str()).heroic = Some(heroic::HeroicMemory {
                spelled: Some(true),
                ..Default::default()
            });
            assert!(i32_step(&start, &up, s.state(), Some(facts(false, false))).is_empty());
            let found = i32_step(&start, &up, s.state(), Some(facts(false, true)));
            assert_eq!(found.len(), 1, "a face-down play spelled nothing: {found:?}");
        }

        /// R70, R453: a real cast, from its caster's list, feeds nothing; its caster is a play, and counts.
        #[test]
        fn i32_a_real_cast_feeds_nothing() {
            let (mut s, _guard) = board(
                "i31-real-cast",
                "p1",
                serde_json::json!({ "hand": [SPELLER, CASTER] }),
                serde_json::json!({}),
            );
            let speller = hand_id(&s, P1, SPELLER);
            let mut monitor = create_invariant_monitor(s.state());
            let caster = hand_id(&s, P1, CASTER);
            start_run_record();
            s.play(caster.as_str(), serde_json::json!({}));
            assert_eq!(s.last_count("cardPlayed"), 2, "the caster and its cast");
            let record = crate::testkit::seams::take_run_record().expect("the step's record");
            let mut twin = monitor.clone();
            let found = i32_only(monitor.after_recorded(s.last_events(), s.state(), Some(&record)));
            assert!(found.is_empty(), "{found:?}");
            assert!(!spelled(&s, speller.as_str()), "the cast spelled nothing");
            // The record told the engine's cast from a play: spelled by it is a drift, which an unjudged
            // play would have let pass.
            s.card_mut(speller.as_str()).heroic = Some(heroic::HeroicMemory {
                spelled: Some(true),
                ..Default::default()
            });
            let found = i32_only(twin.after_recorded(s.last_events(), s.state(), Some(&record)));
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with("I32 heroic spelled drift"), "{}", found[0]);
        }

        /// R70, R453: a cast that waits on its caster's prompt pushes its `cardPlayed` in the step that
        /// answers it, outside any card's list; it is still a cast, and feeds nothing.
        #[test]
        fn i32_a_cast_answering_a_prompt_feeds_nothing() {
            let (mut s, _guard) = board(
                "i31-prompt-cast",
                "p1",
                serde_json::json!({ "hand": [SPELLER, ASKER] }),
                serde_json::json!({ "field": [GAMBLER] }),
            );
            let speller = hand_id(&s, P1, SPELLER);
            let asker = hand_id(&s, P1, ASKER);
            let foe = s.unit_at(P2, 1).id;
            let mut monitor = create_invariant_monitor(s.state());
            start_run_record();
            s.play(asker.as_str(), serde_json::json!({}));
            assert!(s.state().pending.is_some(), "the cast asks for its target");
            let found = i32_only(after_last(&mut monitor, &s));
            assert!(found.is_empty(), "{found:?}");
            start_run_record();
            s.answer(serde_json::json!([foe]));
            assert_eq!(
                s.last_count("cardPlayed"),
                1,
                "the cast, played as the prompt is answered"
            );
            let found = i32_only(after_last(&mut monitor, &s));
            assert!(found.is_empty(), "{found:?}");
            assert!(!spelled(&s, speller.as_str()), "the cast spelled nothing");
        }

        /// R44: a play the AI makes inside a card's list (a turn played out) is a play, and counts.
        #[test]
        fn i32_a_play_inside_a_playout_counts() {
            let mut counted = 0;
            for n in 0..12 {
                let (mut s, _guard) = board(
                    &format!("i31-playout-{n}"),
                    "p1",
                    serde_json::json!({ "hand": [SPELLER, MOUSE, PLAYOUT], "mana": 0 }),
                    serde_json::json!({}),
                );
                let speller = hand_id(&s, P1, SPELLER);
                let mut monitor = create_invariant_monitor(s.state());
                let playout = hand_id(&s, P1, PLAYOUT);
                start_run_record();
                s.play(playout.as_str(), serde_json::json!({}));
                let found = i32_only(after_last(&mut monitor, &s));
                assert!(found.is_empty(), "seed {n}: {found:?}");
                let played = s.last_events_of("cardPlayed").len() == 2;
                assert_eq!(spelled(&s, speller.as_str()), played, "seed {n}");
                counted += usize::from(played);
            }
            assert!(counted > 0, "the AI never played the Mouse Squeak in 12 games");
        }

        /// R5865401: the engine counts a play under the terms the card wears as it comes, so a card made
        /// Radiant mid-stay (`eitherPlayer` now) is not spelled by the opponent's earlier play, and is by a
        /// later one; the shadow credits each feed under the terms of its moment.
        #[test]
        fn i32_radiant_mid_stay_counts_each_feed_under_its_own_terms() {
            let (mut s, _guard) = board(
                "i31-radiant-mid-stay",
                "p2",
                serde_json::json!({ "hand": [SPELLER] }),
                serde_json::json!({ "hand": [MOUSE, MOUSE] }),
            );
            let speller = hand_id(&s, P1, SPELLER);
            let mut monitor = create_invariant_monitor(s.state());
            let mice: Vec<String> = s.hand(P2).into_iter().map(|card| card.id).collect();
            s.play(mice[0].as_str(), serde_json::json!({}));
            assert!(i32_only(after_last(&mut monitor, &s)).is_empty());
            assert!(
                !spelled(&s, speller.as_str()),
                "a base Speller counts its holder's plays alone"
            );
            s.card_mut(speller.as_str()).radiant = true;
            let found = i32_only(monitor.after(&[], s.state()));
            assert!(
                found.is_empty(),
                "the earlier play was no feed of the Radiant terms: {found:?}"
            );
            s.play(mice[1].as_str(), serde_json::json!({}));
            assert!(i32_only(after_last(&mut monitor, &s)).is_empty());
            assert!(
                spelled(&s, speller.as_str()),
                "the Radiant Speller counts the opponent's play"
            );
            s.card_mut(speller.as_str()).heroic = None;
            let found = i32_only(monitor.after(&[], s.state()));
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with("I32 heroic spelled drift"), "{}", found[0]);
        }

        /// One checked step in which P1 draws a Speller, `player` plays a Mouse Squeak face-up and the Speller
        /// then turns to its other face.
        struct ArrivalStep {
            s: Scenario,
            _guard: I31Guard,
            speller: String,
            /// The state before the Speller arrived.
            start: GameState,
            drawn: GameEvent,
            played: Vec<GameEvent>,
            turned: GameEvent,
        }

        impl ArrivalStep {
            fn new(seed: &str, player: PlayerId, radiant: bool) -> ArrivalStep {
                let speller = serde_json::json!({ "def": SPELLER, "radiant": radiant });
                let (active, p1, p2) = match player {
                    P1 => ("p1", serde_json::json!([speller, MOUSE]), serde_json::json!([])),
                    P2 => ("p2", serde_json::json!([speller]), serde_json::json!([MOUSE])),
                };
                let (mut s, guard) = board(
                    seed,
                    active,
                    serde_json::json!({ "hand": p1 }),
                    serde_json::json!({ "hand": p2 }),
                );
                let speller = hand_id(&s, P1, SPELLER);
                let mut start = s.state().clone();
                start.players[P1].hand.retain(|card| card.id != speller);
                let mouse = hand_id(&s, player, MOUSE);
                s.play(mouse.as_str(), serde_json::json!({}));
                let played = s.last_events().to_vec();
                s.card_mut(speller.as_str()).radiant = !radiant;
                let (kind, zone) = (
                    if radiant { "deradianted" } else { "radiantSet" },
                    Zone::Hand { player: P1 },
                );
                ArrivalStep {
                    drawn: json_as(
                        serde_json::json!({ "type": "drawn", "player": "p1", "instanceId": speller, "defId": SPELLER }),
                    ),
                    turned: json_as(serde_json::json!({
                        "type": kind, "instanceId": speller, "defId": SPELLER, "zone": zone,
                    })),
                    s,
                    _guard: guard,
                    speller,
                    start,
                    played,
                }
            }

            /// The I32 findings of the step, its events in the order they came.
            fn findings(&self) -> Vec<String> {
                self.findings_of(&[&self.drawn], &[&self.turned])
            }

            /// The same with `before` ahead of the play and `after` behind it.
            fn findings_of(&self, before: &[&GameEvent], after: &[&GameEvent]) -> Vec<String> {
                let events: Vec<GameEvent> = before
                    .iter()
                    .copied()
                    .chain(&self.played)
                    .chain(after.iter().copied())
                    .cloned()
                    .collect();
                let at = events
                    .iter()
                    .position(|event| matches!(event, GameEvent::CardPlayed { .. }))
                    .expect("the Mouse Squeak's play");
                let facts = PlayFacts {
                    at,
                    ..facts(false, false)
                };
                i32_step(&self.start, &events, self.s.state(), Some(facts))
            }
        }

        /// R5865401, R7759000 (fuzz handicap seed 15724): a base Speller that reaches a hand, sees the
        /// opponent's play and turns Radiant in one step is lawfully unspelled: its base terms counted the
        /// play, its holder's alone.
        #[test]
        fn i32_a_card_made_radiant_in_the_step_it_arrived_counts_earlier_plays_under_its_base_terms() {
            let step = ArrivalStep::new("i31-arrived-radiant", P2, false);
            assert!(!spelled(&step.s, &step.speller), "no play of its holder's");
            let found = step.findings();
            assert!(found.is_empty(), "{found:?}");
            // Turned before its stay began, it wore its Radiant face for the whole stay and owed the play.
            let found = step.findings_of(&[&step.turned, &step.drawn], &[]);
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with("I32 heroic spelled drift"), "{}", found[0]);
        }

        /// R5865401: turning Radiant in the step it arrived restarts no stay: its holder's earlier play,
        /// which either face counts, is still owed.
        #[test]
        fn i32_a_card_made_radiant_in_the_step_it_arrived_still_owes_a_play_its_base_terms_count() {
            let mut step = ArrivalStep::new("i31-arrived-owes", P1, false);
            assert!(spelled(&step.s, &step.speller), "its holder's play spelled it");
            let found = step.findings();
            assert!(found.is_empty(), "{found:?}");
            step.s.card_mut(step.speller.as_str()).heroic = None;
            let found = step.findings();
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with("I32 heroic spelled drift"), "{}", found[0]);
        }

        /// R5865401, R7759000: the mirror case, a Radiant Speller the opponent's play spells before it loses
        /// that face in the step it arrived.
        #[test]
        fn i32_a_card_that_lost_its_radiant_face_in_the_step_it_arrived_counts_earlier_plays_under_it() {
            let step = ArrivalStep::new("i31-arrived-deradianted", P2, true);
            assert!(spelled(&step.s, &step.speller), "either player's play counts");
            let found = step.findings();
            assert!(found.is_empty(), "{found:?}");
        }

        /// R5865401: the holder's own face-down play counts; the opponent's counts for neither face,
        /// even the `eitherPlayer` one.
        #[test]
        fn i32_either_player_and_face_down_rules() {
            let (mut s, _guard) = board(
                "i31-own-down",
                "p1",
                serde_json::json!({ "hand": [SPELLER, { "def": SPELLER, "radiant": true }, TRAP] }),
                serde_json::json!({}),
            );
            let base = s
                .hand(P1)
                .into_iter()
                .find(|card| card.def_id == SPELLER && !card.radiant)
                .expect("base holder")
                .id;
            let radiant = s
                .hand(P1)
                .into_iter()
                .find(|card| card.def_id == SPELLER && card.radiant)
                .expect("radiant holder")
                .id;
            let mut monitor = create_invariant_monitor(s.state());
            let trap = hand_id(&s, P1, TRAP);
            s.play(trap.as_str(), serde_json::json!({}));
            assert!(i32_only(after_last(&mut monitor, &s)).is_empty());
            assert!(
                spelled(&s, base.as_str()),
                "the holder's own face-down play counts"
            );
            assert!(
                spelled(&s, radiant.as_str()),
                "the holder's own face-down play counts"
            );

            let (mut foe, _guard) = board(
                "i31-foe-down",
                "p2",
                serde_json::json!({ "hand": [SPELLER, { "def": SPELLER, "radiant": true }] }),
                serde_json::json!({ "hand": [TRAP, MOUSE] }),
            );
            let mut monitor = create_invariant_monitor(foe.state());
            let trap = hand_id(&foe, P2, TRAP);
            foe.play(trap.as_str(), serde_json::json!({}));
            assert!(i32_only(after_last(&mut monitor, &foe)).is_empty());
            for card in foe.hand(P1) {
                assert!(
                    !spelled(&foe, card.id.as_str()),
                    "an opponent's face-down play counts for neither face"
                );
            }
            let radiant = foe
                .hand(P1)
                .into_iter()
                .find(|card| card.def_id == SPELLER && card.radiant)
                .expect("radiant holder")
                .id;
            foe.card_mut(radiant.as_str()).heroic = Some(heroic::HeroicMemory {
                spelled: Some(true),
                ..Default::default()
            });
            let found = i32_only(monitor.after(&[], foe.state()));
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with("I32 heroic spelled drift"), "{}", found[0]);

            let mouse = hand_id(&foe, P2, MOUSE);
            foe.play(mouse.as_str(), serde_json::json!({}));
            assert!(i32_only(after_last(&mut monitor, &foe)).is_empty());
            for card in foe.hand(P1) {
                let want = foe.card(card.id.as_str()).radiant;
                assert_eq!(
                    spelled(&foe, card.id.as_str()),
                    want,
                    "an opponent's face-up play counts for the eitherPlayer face only"
                );
            }
        }

        /// R5865401, R1140: a counted card discarded and returned restarts at zero.
        #[test]
        fn i32_leave_and_return_restarts_the_stay() {
            let (mut s, _guard) = board(
                "i31-stay",
                "p1",
                serde_json::json!({ "hand": [GAMBLER, TAILS] }),
                serde_json::json!({}),
            );
            let mut monitor = create_invariant_monitor(s.state());
            let tails = hand_id(&s, P1, TAILS);
            s.play(tails.as_str(), serde_json::json!({}));
            assert!(i32_only(after_last(&mut monitor, &s)).is_empty());
            let gambler = hand_id(&s, P1, GAMBLER);
            s.card_mut(gambler.as_str()).heroic = None;
            let events = vec![
                GameEvent::Discarded {
                    instance_id: gambler.clone(),
                    def_id: GAMBLER.to_string(),
                    owner: P1,
                    by_temporary: None,
                },
                GameEvent::AddedToHand {
                    player: P1,
                    instance_id: gambler.clone(),
                    def_id: GAMBLER.to_string(),
                    creator: None,
                },
            ];
            assert!(i32_only(monitor.after(&events, s.state())).is_empty());
            s.card_mut(gambler.as_str()).heroic = Some(heroic::HeroicMemory {
                unlucky: Some(1),
                ..Default::default()
            });
            let found = i32_only(monitor.after(&[], s.state()));
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with("I32 heroic unlucky drift"), "{}", found[0]);
        }

        /// R5865402's gate: no cue without a count, and in an ordinary game no cue at all.
        #[test]
        fn i32_gate_holds_the_count_to_the_cues() {
            let (mut s, _guard) = board(
                "i31-gate",
                "p1",
                serde_json::json!({ "hand": [PLAIN, TAILS] }),
                serde_json::json!({}),
            );
            let mut monitor = create_invariant_monitor(s.state());
            let tails = hand_id(&s, P1, TAILS);
            s.play(tails.as_str(), serde_json::json!({}));
            // No card counts Unlucky outcomes: the roll is kept silently, with no cue.
            assert!(i32_only(after_last(&mut monitor, &s)).is_empty());
            assert_eq!(s.state().players[P1].unlucky, None);
            let events = vec![GameEvent::Unlucky {
                player: P1,
                instance_id: "i31-ghost".to_string(),
                def_id: PLAIN.to_string(),
                count: 1,
            }];
            let found = i32_only(monitor.after(&events, s.state()));
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with("I32 heroic gate drift"), "{}", found[0]);
        }

        /// A cue skipping the count fails loudly.
        #[test]
        fn i32_cue_skipping_the_count_is_a_drift() {
            let (s, _guard) = board(
                "i31-skip",
                "p1",
                serde_json::json!({ "hand": [GAMBLER] }),
                serde_json::json!({}),
            );
            let events = vec![GameEvent::Unlucky {
                player: P1,
                instance_id: "i31-ghost".to_string(),
                def_id: GAMBLER.to_string(),
                count: 5,
            }];
            let mut monitor = create_invariant_monitor(s.state());
            let found = i32_only(monitor.after(&events, s.state()));
            assert!(
                found.iter().any(|f| f.starts_with("I32 heroic cue drift")),
                "{found:?}"
            );
        }

        /// Progress without the terms behind it fails loudly.
        #[test]
        fn i32_stray_progress_without_terms_is_a_finding() {
            let (mut s, _guard) = board(
                "i31-stray",
                "p1",
                serde_json::json!({ "hand": [SPELLER, GAMBLER] }),
                serde_json::json!({}),
            );
            let speller = hand_id(&s, P1, SPELLER);
            let gambler = hand_id(&s, P1, GAMBLER);
            let mut monitor = create_invariant_monitor(s.state());
            s.card_mut(speller.as_str()).heroic = Some(heroic::HeroicMemory {
                unlucky: Some(1),
                ..Default::default()
            });
            s.card_mut(gambler.as_str()).heroic = Some(heroic::HeroicMemory {
                spelled: Some(true),
                ..Default::default()
            });
            let found = i32_only(monitor.after(&[], s.state()));
            assert_eq!(found.len(), 2, "{found:?}");
            assert!(
                found.iter().any(|f| f.starts_with("I32 heroic stray unlucky")),
                "{found:?}"
            );
            assert!(
                found.iter().any(|f| f.starts_with("I32 heroic stray spelled")),
                "{found:?}"
            );
        }

        /// R77: a fused-kept card is mutated in place, so its stay stands.
        #[test]
        fn i32_fused_kept_card_keeps_its_stay() {
            let (mut s, _guard) = board(
                "i31-fused",
                "p1",
                serde_json::json!({ "hand": [GAMBLER, TAILS, PLAIN] }),
                serde_json::json!({}),
            );
            let mut monitor = create_invariant_monitor(s.state());
            let tails = hand_id(&s, P1, TAILS);
            s.play(tails.as_str(), serde_json::json!({}));
            assert!(i32_only(after_last(&mut monitor, &s)).is_empty());
            let gambler = hand_id(&s, P1, GAMBLER);
            let plain = hand_id(&s, P1, PLAIN);
            let events = vec![GameEvent::Fused {
                instance_ids: vec![gambler.clone(), plain.clone()],
                result_instance_id: gambler.clone(),
                def_id: "i31-fused".to_string(),
            }];
            assert!(i32_only(monitor.after(&events, s.state())).is_empty());
        }

        /// R5865401: a Vanilla changes the card in its hand, so its stay and its count stand (fuzz seed 21212); a
        /// Transform into a new card starts a new one.
        #[test]
        fn i32_a_vanilla_in_hand_keeps_its_stay() {
            let (mut s, _guard) = board(
                "i31-vanilla",
                "p1",
                serde_json::json!({ "hand": [GAMBLER, TAILS] }),
                serde_json::json!({}),
            );
            let mut monitor = create_invariant_monitor(s.state());
            let tails = hand_id(&s, P1, TAILS);
            s.play(tails.as_str(), serde_json::json!({}));
            assert!(i32_only(after_last(&mut monitor, &s)).is_empty());
            let gambler = hand_id(&s, P1, GAMBLER);
            s.card_mut(gambler.as_str()).vanilla = true;
            assert!(heroic::mighty_terms(s.state(), s.card(gambler.as_str())).is_none());
            let into = |new: &str| {
                vec![GameEvent::Transformed {
                    instance_id: gambler.clone(),
                    from_def_id: GAMBLER.to_string(),
                    to_def_id: GAMBLER.to_string(),
                    new_instance_id: new.to_string(),
                    hidden_from: None,
                    creator: None,
                }]
            };
            let kept = i32_only(monitor.clone().after(&into(&gambler), s.state()));
            assert!(kept.is_empty(), "{kept:?}");
            let fresh = i32_only(monitor.after(&into("i31-new"), s.state()));
            assert_eq!(fresh.len(), 1, "{fresh:?}");
            assert!(fresh[0].starts_with("I32 heroic stray unlucky"), "{}", fresh[0]);
        }

        /// A Mighty its outcomes open lists clean, as a shut one does.
        #[test]
        fn i32_an_opened_mighty_lists_clean() {
            let (mut s, _guard) = board(
                "i31-unlocked",
                "p1",
                serde_json::json!({ "hand": [GAMBLER, TAILS, TAILS] }),
                serde_json::json!({}),
            );
            let gambler = hand_id(&s, P1, GAMBLER);
            let mut monitor = create_invariant_monitor(s.state());
            assert!(i32_only(monitor.hidden(s.state())).is_empty());
            assert!(i32_only(monitor.after(&[], s.state())).is_empty());
            for _ in 0..2 {
                let tails = hand_id(&s, P1, TAILS);
                s.play(tails.as_str(), serde_json::json!({}));
                assert!(i32_only(after_last(&mut monitor, &s)).is_empty());
            }
            assert_eq!(unlucky(&s, gambler.as_str()), NEED);
            assert!(i32_only(monitor.hidden(s.state())).is_empty());
            assert!(i32_only(monitor.after(&[], s.state())).is_empty());
        }

        fn mighty_play(id: &str) -> ActionBody {
            ActionBody::Play {
                instance_id: id.to_string(),
                zone: None,
                x: None,
                embiggen: Some(true),
                equip: None,
                tributes: None,
                targets: None,
                modes: Some(vec![heroic::MIGHTY.to_string()]),
                plague: None,
                face_down: None,
            }
        }

        /// A listed Mighty play its progress keeps shut fails loudly, judged off the progress, not
        /// `mighty_open`: short of the count or unspelled; counted, spelled or marked Mighty (R7782008) is open.
        #[test]
        fn i32_shut_mighty_listed_is_a_finding() {
            let (mut s, _guard) = board(
                "i31-listed",
                "p1",
                serde_json::json!({ "hand": [GAMBLER, SPELLER] }),
                serde_json::json!({}),
            );
            let gambler = hand_id(&s, P1, GAMBLER);
            let speller = hand_id(&s, P1, SPELLER);
            let legal = vec![mighty_play(&gambler), mighty_play(&speller)];
            let found = mighty_listing_findings(s.state(), P1, &legal);
            assert_eq!(found.len(), 2, "{found:?}");
            assert!(
                found[0].starts_with("I32 heroic shut mighty listed"),
                "{}",
                found[0]
            );
            assert!(found[0].contains("counted 0 of 2"), "{}", found[0]);
            assert!(found[1].contains("no play spelled MOUSE"), "{}", found[1]);
            assert!(mighty_listing_findings(s.state(), P1, &[]).is_empty());
            s.card_mut(gambler.as_str()).heroic = Some(heroic::HeroicMemory {
                unlucky: Some(NEED),
                ..Default::default()
            });
            s.card_mut(speller.as_str()).heroic = Some(heroic::HeroicMemory {
                mighty: Some(true),
                ..Default::default()
            });
            assert!(mighty_listing_findings(s.state(), P1, &legal).is_empty());
            s.card_mut(speller.as_str()).heroic = Some(heroic::HeroicMemory {
                spelled: Some(true),
                ..Default::default()
            });
            assert!(mighty_listing_findings(s.state(), P1, &legal).is_empty());
        }

        /// Lists a Mighty play of each of `viewer`'s hand cards with Mighty terms, as a broken listing would.
        fn plant_mighty(state: &GameState, viewer: PlayerId, legal: &mut Vec<ActionBody>) {
            for card in &state.players[viewer].hand {
                if heroic::mighty_terms(state, card).is_some() {
                    legal.push(mighty_play(&card.id));
                }
            }
        }

        fn branch_i32(state: &GameState) -> (Vec<String>, Vec<String>) {
            let listing = i32_only(branch_listing_findings(state));
            let reduced = i32_only(listed_refused(
                state,
                P1,
                &[ActionBody::EndTurn],
                crate::reduce::reduce,
            ));
            (listing, reduced)
        }

        /// R5865401 on I14's branches: a branch result listing a shut Mighty fails loudly, whoever is active.
        #[test]
        fn i32_branch_lists_a_shut_mighty() {
            let (s, _guard) = board(
                "i31-branch",
                "p1",
                serde_json::json!({ "hand": [GAMBLER, SPELLER] }),
                serde_json::json!({}),
            );
            let _hold = hold_branch_listing_tamper(plant_mighty);
            let (listing, reduced) = branch_i32(s.state());
            assert_eq!(listing.len(), 2, "{listing:?}");
            for finding in &listing {
                assert!(finding.starts_with("I32 heroic shut mighty listed"), "{finding}");
            }
            assert!(
                listing[0].contains(GAMBLER) && listing[0].contains("counted 0 of 2"),
                "{}",
                listing[0]
            );
            assert!(
                listing[1].contains(SPELLER) && listing[1].contains("no play spelled MOUSE"),
                "{}",
                listing[1]
            );
            // After P1's end of turn P2 is active and P1's hand still lists the shut Mighty.
            assert_eq!(reduced.len(), 2, "{reduced:?}");
            for finding in &reduced {
                assert!(finding.starts_with("I14 branch:"), "{finding}");
                assert!(finding.contains("endTurn"), "{finding}");
                assert!(finding.contains("I32 heroic shut mighty listed"), "{finding}");
                assert!(finding.contains("R5865401"), "{finding}");
            }
        }

        /// The control: no shut Mighty listed on a branch result, no I32 finding (R5865401).
        #[test]
        fn i32_branch_without_a_shut_mighty_is_clean() {
            let (mut s, _guard) = board(
                "i31-branch-clean",
                "p1",
                serde_json::json!({ "hand": [GAMBLER, SPELLER] }),
                serde_json::json!({}),
            );
            assert_eq!(branch_i32(s.state()), (Vec::new(), Vec::new()));
            let gambler = hand_id(&s, P1, GAMBLER);
            let speller = hand_id(&s, P1, SPELLER);
            s.card_mut(gambler.as_str()).heroic = Some(heroic::HeroicMemory {
                unlucky: Some(NEED),
                ..Default::default()
            });
            s.card_mut(speller.as_str()).heroic = Some(heroic::HeroicMemory {
                spelled: Some(true),
                ..Default::default()
            });
            let _hold = hold_branch_listing_tamper(plant_mighty);
            assert_eq!(branch_i32(s.state()), (Vec::new(), Vec::new()));
        }

        /// R676: a Glitch's reset re-anchors the shadow on the progress it left, judged from there on.
        #[test]
        fn i32_a_glitch_reset_reanchors_the_shadow() {
            let (mut s, _guard) = board(
                "i31-reset",
                "p1",
                serde_json::json!({ "hand": [GAMBLER] }),
                serde_json::json!({}),
            );
            let gambler = hand_id(&s, P1, GAMBLER);
            let mut monitor = create_invariant_monitor(s.state());
            s.card_mut(gambler.as_str()).heroic = Some(heroic::HeroicMemory {
                unlucky: Some(1),
                ..Default::default()
            });
            s.state_mut().players[P1].unlucky = Some(3);
            let mut glitched = s.state().clone();
            glitched.resets = Some(glitched.resets.unwrap_or(0) + 1);
            assert!(i32_only(monitor.after(&[], &glitched)).is_empty());
            assert!(i32_only(monitor.after(&[], &glitched)).is_empty(), "anchored");
            let mut later = glitched.clone();
            crate::state::find_instance_mut(&mut later, &gambler)
                .expect("the gambler")
                .heroic = None;
            let found = i32_only(monitor.after(&[], &later));
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with("I32 heroic unlucky drift"), "{}", found[0]);
        }

        /// R5865401: a card that changes holder is a new stay, an event naming it or not; what it carried
        /// over is a drift.
        #[test]
        fn i32_a_card_changing_hands_silently_starts_a_new_stay() {
            let (mut s, _guard) = board(
                "i31-holder",
                "p1",
                serde_json::json!({ "hand": [GAMBLER, TAILS] }),
                serde_json::json!({}),
            );
            let mut monitor = create_invariant_monitor(s.state());
            let tails = hand_id(&s, P1, TAILS);
            s.play(tails.as_str(), serde_json::json!({}));
            assert!(i32_only(after_last(&mut monitor, &s)).is_empty());
            let gambler = hand_id(&s, P1, GAMBLER);
            assert_eq!(unlucky(&s, gambler.as_str()), 1);
            let mut moved = s.card(gambler.as_str()).clone();
            let mut state = s.state().clone();
            state.players[P1].hand.retain(|card| card.id != gambler);
            moved.zone = Zone::Hand { player: P2 };
            state.players[P2].hand.push(moved);
            let found = i32_only(monitor.clone().after(&[], &state));
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with("I32 heroic unlucky drift"), "{}", found[0]);
            crate::heroic::end_hand_stay(state.players[P2].hand.last_mut().expect("the gambler"));
            assert!(i32_only(monitor.after(&[], &state)).is_empty());
        }
    }

    const I31_SPELL: &str = "stand-in (0) Spell";
    const I31_UNIT: &str = "stand-in (1) 4/4";

    fn i31_state() -> GameState {
        let state = crate::testkit::duos_scenario::duos_scenario("i31-discard-cast", test_decks(), None);
        let duel = &state.duels[0];
        assert!(duel.result.is_none() && duel.pending.is_none() && duel.mulligan.is_none());
        duel.clone()
    }

    fn i31_graveyard_card(state: &mut GameState, owner: PlayerId, def_id: &str, flagged: bool) -> String {
        let mut card = crate::state::new_instance(state, def_id, owner, Zone::Graveyard { player: owner });
        if flagged {
            card.enchantments = Some(vec![Enchantment::CastOnDiscard]);
        }
        let id = card.id.clone();
        state.players[owner].graveyard.push(card);
        id
    }

    fn i31_discarded(id: &str, def_id: &str, owner: PlayerId) -> GameEvent {
        GameEvent::Discarded {
            instance_id: id.to_string(),
            def_id: def_id.to_string(),
            owner,
            by_temporary: None,
        }
    }

    fn i31_cast(player: PlayerId, id: &str, def_id: &str, on_draw: Option<bool>) -> GameEvent {
        GameEvent::CardPlayed {
            player,
            instance_id: id.to_string(),
            def_id: def_id.to_string(),
            cost_paid: 0,
            x: None,
            embiggened: None,
            modes: None,
            former_id: None,
            from: None,
            arrived_during: None,
            exits_from: None,
            on_draw,
            from_hand: None,
            runs: None,
        }
    }

    fn i31_after(events: &[GameEvent], state: &GameState) -> Vec<String> {
        create_invariant_monitor(state)
            .after(events, state)
            .into_iter()
            .filter(|found| found.starts_with("I31"))
            .collect()
    }

    #[test]
    fn i31_missing_discard_cast_is_named() {
        let mut state = i31_state();
        let id = i31_graveyard_card(&mut state, PlayerId::P1, I31_SPELL, true);
        let events = [i31_discarded(&id, I31_SPELL, PlayerId::P1)];
        let found = i31_after(&events, &state);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I31 missing discard cast"), "{}", found[0]);
        assert!(found[0].contains(&id), "{}", found[0]);
        assert!(found[0].contains("R5865010"), "{}", found[0]);
    }

    #[test]
    fn i31_answered_discard_cast_passes() {
        let mut state = i31_state();
        let spell = i31_graveyard_card(&mut state, PlayerId::P1, I31_SPELL, true);
        let mut field_unit = crate::state::new_instance(
            &mut state,
            I31_UNIT,
            PlayerId::P1,
            Zone::Field {
                player: PlayerId::P1,
                row: Row::Units,
                lane: 1,
            },
        );
        field_unit.enchantments = Some(vec![Enchantment::CastOnDiscard]);
        let unit = field_unit.id.clone();
        state.players[PlayerId::P1].units[0] = Some(vec![field_unit]);
        let events = [
            i31_discarded(&spell, I31_SPELL, PlayerId::P1),
            i31_announced(PlayerId::P1, &spell, I31_SPELL),
            i31_cast(PlayerId::P1, &spell, I31_SPELL, Some(true)),
            i31_discarded(&unit, I31_UNIT, PlayerId::P1),
            i31_cast(PlayerId::P1, &unit, I31_UNIT, Some(true)),
        ];
        assert_eq!(i31_after(&events, &state), Vec::<String>::new());
    }

    #[test]
    fn i31_unit_with_no_open_zone_stays() {
        let mut state = i31_state();
        let mut filled: Vec<Option<Vec<crate::state::CardInstance>>> = Vec::new();
        for lane in 1..=crate::config::UNIT_ZONES {
            filled.push(Some(vec![crate::state::new_instance(
                &mut state,
                I31_UNIT,
                PlayerId::P1,
                Zone::Field {
                    player: PlayerId::P1,
                    row: Row::Units,
                    lane,
                },
            )]));
        }
        state.players[PlayerId::P1].units = filled;
        let id = i31_graveyard_card(&mut state, PlayerId::P1, I31_UNIT, true);
        let events = [i31_discarded(&id, I31_UNIT, PlayerId::P1)];
        assert_eq!(i31_after(&events, &state), Vec::<String>::new());
    }

    #[test]
    fn i31_barred_owner_stays() {
        let mut state = i31_state();
        let mut handicap = crate::config::HUMAN_HANDICAP;
        handicap.tutorial_cards_only = Some(true);
        state.players[PlayerId::P1].handicap = Some(handicap);
        let id = i31_graveyard_card(&mut state, PlayerId::P1, I31_SPELL, true);
        let events = [i31_discarded(&id, I31_SPELL, PlayerId::P1)];
        assert_eq!(i31_after(&events, &state), Vec::<String>::new());
    }

    fn i31_announced(player: PlayerId, id: &str, def_id: &str) -> GameEvent {
        GameEvent::CardAnnounced {
            player,
            instance_id: id.to_string(),
            def_id: def_id.to_string(),
            card_type: CardType::Spell,
            cost_paid: 0,
            targets: Vec::new(),
            row: None,
            lane: None,
            face_down: None,
        }
    }

    #[test]
    fn i31_chain_cap_reached_stays() {
        let mut state = i31_state();
        let id = i31_graveyard_card(&mut state, PlayerId::P1, I31_SPELL, true);
        let chain = |casts: i32| -> Vec<GameEvent> {
            (0..casts)
                .map(|at| i31_announced(PlayerId::P1, &format!("i31-chain-{at}"), I31_SPELL))
                .collect()
        };
        // R452: a chain refuses a cast only after RANDOM_CAST_CHAIN_CAP began in it, and a refusal leaves no event.
        let mut short = chain(crate::config::RANDOM_CAST_CHAIN_CAP - 1);
        short.push(i31_discarded(&id, I31_SPELL, PlayerId::P1));
        assert_eq!(i31_after(&short, &state).len(), 1);
        let mut full = chain(crate::config::RANDOM_CAST_CHAIN_CAP);
        full.push(i31_discarded(&id, I31_SPELL, PlayerId::P1));
        assert_eq!(i31_after(&full, &state), Vec::<String>::new());
    }

    #[test]
    fn i31_unit_room_opened_in_the_action_stays() {
        let mut state = i31_state();
        let id = i31_graveyard_card(&mut state, PlayerId::P1, I31_UNIT, true);
        let destroyed = GameEvent::Destroyed {
            instance_id: "i31-filler".to_string(),
            def_id: I31_UNIT.to_string(),
            owner: PlayerId::P1,
            controller: PlayerId::P1,
            attack: 1,
            max_health: 1,
            killer_id: None,
            radiant: None,
            animated: None,
            died_as: None,
            token_face: None,
            killer_controller: None,
            fell: None,
            via: None,
        };
        // The room stands at rest, but a death after the discard may have opened it after the entry ran.
        let after = [i31_discarded(&id, I31_UNIT, PlayerId::P1), destroyed.clone()];
        assert_eq!(i31_after(&after, &state), Vec::<String>::new());
        let before = [destroyed, i31_discarded(&id, I31_UNIT, PlayerId::P1)];
        assert_eq!(i31_after(&before, &state).len(), 1);
    }

    #[test]
    fn i31_trap_cast_under_a_new_id_pairs_by_former_id() {
        let mut state = i31_state();
        let old = i31_graveyard_card(&mut state, PlayerId::P1, I31_SPELL, true);
        let mut set = crate::state::new_instance(
            &mut state,
            I31_SPELL,
            PlayerId::P1,
            Zone::Hand { player: PlayerId::P1 },
        );
        set.enchantments = Some(vec![Enchantment::CastOnDiscard]);
        let new = set.id.clone();
        state.players[PlayerId::P1].hand.push(set);
        state.players[PlayerId::P1].graveyard.clear();
        let mut cast = i31_cast(PlayerId::P1, &new, I31_SPELL, Some(true));
        if let GameEvent::CardPlayed { former_id, .. } = &mut cast {
            *former_id = Some(old.clone());
        }
        let events = [i31_discarded(&old, I31_SPELL, PlayerId::P1), cast];
        assert_eq!(i31_after(&events, &state), Vec::<String>::new());
    }

    #[test]
    fn i31_countered_cast_stays() {
        let mut state = i31_state();
        let id = i31_graveyard_card(&mut state, PlayerId::P1, I31_SPELL, true);
        let events = [
            i31_discarded(&id, I31_SPELL, PlayerId::P1),
            i31_announced(PlayerId::P1, &id, I31_SPELL),
            GameEvent::Countered {
                player: PlayerId::P1,
                instance_id: id.clone(),
                def_id: I31_SPELL.to_string(),
                by_instance_id: None,
                to: crate::wire::CounteredTo::Hand,
            },
        ];
        // It is cast and countered, so it never reached a `cardPlayed`; where it lies after is no debt.
        assert_eq!(i31_after(&events, &state), Vec::<String>::new());
    }

    #[test]
    fn i31_discard_cap_reached_stays() {
        let cap = usize::try_from(crate::config::CAST_ON_DISCARD_ACTION_CAP).expect("a cap that fits");
        let mut state = i31_state();
        let mut ids: Vec<String> = Vec::new();
        for _ in 0..=cap {
            ids.push(i31_graveyard_card(&mut state, PlayerId::P1, I31_SPELL, true));
        }
        let mut events: Vec<GameEvent> = ids[..cap]
            .iter()
            .map(|id| i31_discarded(id, I31_SPELL, PlayerId::P1))
            .collect();
        events.extend(
            ids[..cap - 1]
                .iter()
                .map(|id| i31_cast(PlayerId::P1, id, I31_SPELL, Some(true))),
        );
        let found = i31_after(&events, &state);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains(&ids[cap - 1]), "{}", found[0]);
        events.push(i31_discarded(&ids[cap], I31_SPELL, PlayerId::P1));
        events.push(i31_cast(PlayerId::P1, &ids[cap - 1], I31_SPELL, Some(true)));
        assert_eq!(i31_after(&events, &state), Vec::<String>::new());
    }

    #[test]
    fn i31_unit_token_casts_nothing() {
        let mut state = i31_state();
        let def_id = catalog_override()
            .expect("the test catalog")
            .iter()
            .find(|(_, def)| def.is_token() && def.type_ == CardType::Unit)
            .map(|(id, _)| id.clone())
            .expect("a Unit token in the catalog");
        let id = i31_graveyard_card(&mut state, PlayerId::P1, &def_id, true);
        let events = [i31_discarded(&id, &def_id, PlayerId::P1)];
        assert_eq!(i31_after(&events, &state), Vec::<String>::new());
    }

    #[test]
    fn i31_card_that_left_the_graveyard_stays() {
        let mut state = i31_state();
        let mut card = crate::state::new_instance(
            &mut state,
            I31_SPELL,
            PlayerId::P1,
            Zone::Hand { player: PlayerId::P1 },
        );
        card.enchantments = Some(vec![Enchantment::CastOnDiscard]);
        let id = card.id.clone();
        state.players[PlayerId::P1].hand.push(card);
        let events = [i31_discarded(&id, I31_SPELL, PlayerId::P1)];
        assert_eq!(i31_after(&events, &state), Vec::<String>::new());
    }

    #[test]
    fn i31_cast_with_no_discard_fails() {
        let mut state = i31_state();
        let id = i31_graveyard_card(&mut state, PlayerId::P1, I31_SPELL, true);
        let events = [i31_cast(PlayerId::P1, &id, I31_SPELL, Some(true))];
        let found = i31_after(&events, &state);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I31 unowed discard cast"), "{}", found[0]);
        assert!(found[0].contains(&id), "{}", found[0]);
        let plain = i31_graveyard_card(&mut state, PlayerId::P1, I31_SPELL, false);
        let mut both = crate::state::new_instance(
            &mut state,
            I31_SPELL,
            PlayerId::P1,
            Zone::Graveyard { player: PlayerId::P1 },
        );
        both.enchantments = Some(vec![Enchantment::CastOnDiscard, Enchantment::CastOnDraw]);
        let both_id = both.id.clone();
        state.players[PlayerId::P1].graveyard.push(both);
        let events = [
            i31_cast(PlayerId::P1, &plain, I31_SPELL, Some(true)),
            i31_cast(PlayerId::P1, &both_id, I31_SPELL, Some(true)),
        ];
        assert_eq!(i31_after(&events, &state), Vec::<String>::new());
    }

    #[test]
    fn i31_parked_entry_casts_in_the_answer_window() {
        let mut parked = i31_state();
        let owed = i31_graveyard_card(&mut parked, PlayerId::P1, I31_SPELL, true);
        parked.result = Some(crate::wire::GameResult {
            winner: crate::wire::Winner::Draw,
            reason: crate::wire::GameOverReason::TurnCap,
        });
        let mut monitor = create_invariant_monitor(&parked);
        let first = [i31_discarded(&owed, I31_SPELL, PlayerId::P1)];
        let i31 = |found: Vec<String>| -> Vec<String> {
            found.into_iter().filter(|f| f.starts_with("I31")).collect()
        };
        assert_eq!(i31(monitor.after(&first, &parked)), Vec::<String>::new());
        parked.result = None;
        let second = [i31_cast(PlayerId::P1, &owed, I31_SPELL, Some(true))];
        assert_eq!(i31(monitor.after(&second, &parked)), Vec::<String>::new());
    }

    #[test]
    fn i31_parked_entry_missing_cast_is_named() {
        let mut parked = i31_state();
        let owed = i31_graveyard_card(&mut parked, PlayerId::P1, I31_SPELL, true);
        parked.result = Some(crate::wire::GameResult {
            winner: crate::wire::Winner::Draw,
            reason: crate::wire::GameOverReason::TurnCap,
        });
        let mut monitor = create_invariant_monitor(&parked);
        let first = [i31_discarded(&owed, I31_SPELL, PlayerId::P1)];
        let i31 = |found: Vec<String>| -> Vec<String> {
            found.into_iter().filter(|f| f.starts_with("I31")).collect()
        };
        assert_eq!(i31(monitor.after(&first, &parked)), Vec::<String>::new());
        parked.result = None;
        let found = i31(monitor.after(&[], &parked));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains(&owed), "{}", found[0]);
        assert!(found[0].contains("R5865010"), "{}", found[0]);
    }

    /// I34 (R8517000): a fabricated step's state, `causes` laid beside `events` in its newest `applied` entry.
    fn i34_state(events: &[GameEvent], causes: Vec<crate::wire::EventCause>) -> GameState {
        let mut state =
            crate::testkit::duos_scenario::duos_scenario("i34", test_decks(), None).duels[0].clone();
        state.applied.push(crate::state::AppliedAction {
            nonce: "i34".into(),
            events: events.to_vec(),
            causes,
        });
        state
    }

    fn i34_events(count: usize) -> Vec<GameEvent> {
        (0..count)
            .map(|_| GameEvent::DrawOffered { player: PlayerId::P1 })
            .collect()
    }

    fn i34_cause(source: Option<&str>, parent: Option<u32>, depth: u32) -> crate::wire::EventCause {
        crate::wire::EventCause {
            source_id: source.map(str::to_string),
            parent,
            depth,
        }
    }

    fn i34_only(found: Vec<String>) -> Vec<String> {
        found.into_iter().filter(|f| f.starts_with("I34")).collect()
    }

    #[test]
    fn i34_flags_a_parent_after_its_child() {
        let events = i34_events(3);
        let causes = vec![
            i34_cause(None, None, 0),
            i34_cause(None, Some(2), 1),
            i34_cause(None, None, 0),
        ];
        let state = i34_state(&events, causes);
        let found = i34_only(cause_findings(&events, &state, &RunLog::default()));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("I34 parent after child: event 1"),
            "{}",
            found[0]
        );
        let sound = vec![
            i34_cause(None, None, 0),
            i34_cause(None, Some(0), 1),
            i34_cause(None, Some(1), 2),
        ];
        let state = i34_state(&events, sound);
        assert_eq!(
            cause_findings(&events, &state, &RunLog::default()),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i34_flags_a_depth_off_by_one() {
        let events = i34_events(3);
        let causes = vec![
            i34_cause(None, None, 0),
            i34_cause(None, Some(0), 2),
            i34_cause(None, None, 1),
        ];
        let state = i34_state(&events, causes);
        let found = i34_only(cause_findings(&events, &state, &RunLog::default()));
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].starts_with("I34 depth drift: event 1"), "{}", found[0]);
        assert!(found[1].starts_with("I34 depth drift: event 2"), "{}", found[1]);
        let state = i34_state(&events, vec![i34_cause(None, None, 0)]);
        let found = cause_findings(&events, &state, &RunLog::default());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I34 cause count"), "{}", found[0]);
    }

    #[test]
    fn i34_flags_a_source_the_run_record_disagrees_with() {
        let events = i34_events(4);
        let log = RunLog {
            spans: vec![
                crate::testkit::seams::RunSpan::card(0..2, RunCard::named("c9", "core-001")),
                crate::testkit::seams::RunSpan::game(2..3, GameStep::StateCheck),
            ],
            ..RunLog::default()
        };
        let causes = vec![
            i34_cause(Some("c8"), None, 0),
            i34_cause(Some("c9"), None, 0),
            i34_cause(Some("c9"), None, 0),
            i34_cause(Some("c9"), None, 0),
        ];
        let state = i34_state(&events, causes);
        let found = i34_only(cause_findings(&events, &state, &log));
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found[0].starts_with("I34 source drift: event 0"), "{}", found[0]);
        assert!(found[1].starts_with("I34 source drift: event 2"), "{}", found[1]);
        assert!(found[2].starts_with("I34 source drift: event 3"), "{}", found[2]);
        // A span with no instance (a gone continuation's) is not judged.
        let gone = RunLog {
            spans: vec![crate::testkit::seams::RunSpan::card(
                0..4,
                RunCard {
                    instance_id: None,
                    ..RunCard::named("c9", "core-001")
                },
            )],
            ..RunLog::default()
        };
        let causes = (0..4).map(|_| i34_cause(Some("c1"), None, 0)).collect();
        let state = i34_state(&events, causes);
        assert_eq!(cause_findings(&events, &state, &gone), Vec::<String>::new());
    }

    #[test]
    fn r8519005_i34_wants_the_marking_card_on_a_destroyed() {
        use crate::testkit::seams::{DestroyMark, RunSpan};
        let died = |id: &str| -> GameEvent {
            serde_json::from_value(serde_json::json!({
                "type": "destroyed", "instanceId": id, "defId": "core-008", "owner": "p1", "controller": "p1",
                "attack": 1, "maxHealth": 1,
            }))
            .expect("a `destroyed`")
        };
        let events = vec![
            GameEvent::DrawOffered { player: PlayerId::P1 },
            died("c1"),
            died("c2"),
        ];
        let log = RunLog {
            spans: vec![RunSpan::game(1..3, GameStep::StateCheck)],
            marks: vec![DestroyMark::new("c1", 1, RunCard::named("c9", "core-001"))],
            ..RunLog::default()
        };
        let judged = |first: Option<&str>, second: Option<&str>| {
            let causes = vec![
                i34_cause(None, None, 0),
                i34_cause(first, Some(0), 1),
                i34_cause(second, Some(0), 1),
            ];
            i34_only(cause_findings(&events, &i34_state(&events, causes), &log)).len()
        };
        assert_eq!(judged(Some("c9"), None), 0);
        assert_eq!(judged(None, None), 1, "the marking card is missing");
        assert_eq!(judged(Some("c8"), None), 1, "another card is blamed");
        assert_eq!(judged(Some("c9"), Some("c9")), 1, "no mark, no card");
    }

    #[test]
    fn r8519005_i34_tells_a_hit_that_doomed_from_one_a_mark_answers() {
        use crate::testkit::seams::{DestroyMark, DoomingHit, RunSpan};
        let events: Vec<GameEvent> = [
            serde_json::json!({ "type": "damage", "sourceId": "c8", "targetId": "c1", "amount": 1, "combat": false }),
            serde_json::json!({
                "type": "destroyed", "instanceId": "c1", "defId": "core-008", "owner": "p1", "controller": "p1",
                "attack": 1, "maxHealth": 1,
            }),
        ]
        .into_iter()
        .map(|event| serde_json::from_value(event).expect("an event"))
        .collect();
        let judged_under = |parent: Option<u32>, hits: Vec<DoomingHit>, source: Option<&str>| {
            let log = RunLog {
                spans: vec![
                    RunSpan::card(0..1, RunCard::named("c8", "core-001")),
                    RunSpan::game(1..2, GameStep::StateCheck),
                ],
                marks: vec![DestroyMark::new("c1", 1, RunCard::named("c9", "core-001"))],
                hits,
                ..RunLog::default()
            };
            let depth = parent.map_or(0, |_| 1);
            let causes = vec![i34_cause(Some("c8"), None, 0), i34_cause(source, parent, depth)];
            i34_only(cause_findings(&events, &i34_state(&events, causes), &log)).len()
        };
        let judged = |hits: Vec<DoomingHit>, source: Option<&str>| judged_under(Some(0), hits, source);
        let doomed = || vec![DoomingHit::new("c1", 0)];
        assert_eq!(
            judged(Vec::new(), Some("c9")),
            0,
            "it survived the hit, and the mark did it"
        );
        assert_eq!(judged(Vec::new(), None), 1, "the marking card is missing");
        assert_eq!(judged(doomed(), None), 0, "the hit did it first");
        assert_eq!(
            judged(doomed(), Some("c9")),
            1,
            "the hit did it first, not the mark"
        );
        assert_eq!(
            judged(vec![DoomingHit::new("c2", 0)], Some("c9")),
            0,
            "another unit's hit"
        );
        // Fuzz seed 282: the mark's card was cast in a later interaction, so the death has no parent.
        assert_eq!(judged_under(None, doomed(), None), 0, "the hit did it first");
        assert_eq!(judged_under(None, doomed(), Some("c9")), 1, "not the later mark");
        assert_eq!(
            judged_under(None, vec![DoomingHit::new("c1", 1)], None),
            1,
            "the mark was first"
        );
    }

    #[test]
    fn r8519005_i34_wants_the_forcing_card_on_an_attack_declared() {
        use crate::testkit::seams::RunSpan;
        let events: Vec<GameEvent> = vec![
            serde_json::from_value(serde_json::json!({
                "type": "attackDeclared", "attackerId": "c1", "targetId": "c2", "forced": true,
            }))
            .expect("an `attackDeclared`"),
        ];
        let combat = || RunSpan::game(0..1, GameStep::Combat);
        let judged = |spans: Vec<RunSpan>, source: Option<&str>| {
            let log = RunLog {
                spans,
                ..RunLog::default()
            };
            let state = i34_state(&events, vec![i34_cause(source, None, 0)]);
            i34_only(cause_findings(&events, &state, &log)).len()
        };
        let forced = || {
            vec![
                combat(),
                combat(),
                RunSpan::card(0..1, RunCard::named("c9", "core-001")),
            ]
        };
        assert_eq!(judged(forced(), Some("c9")), 0);
        assert_eq!(judged(forced(), None), 1, "the forcing card is missing");
        assert_eq!(judged(vec![combat()], None), 0);
        assert_eq!(judged(vec![combat()], Some("c9")), 1, "nothing forced it");
    }

    #[test]
    fn i34_holds_on_a_played_game() {
        let mut state =
            crate::testkit::duos_scenario::duos_scenario("i34-played", test_decks(), None).duels[0].clone();
        let mut monitor = create_invariant_monitor(&state);
        let mut caused = 0;
        for step in 0..60 {
            if state.result.is_some() {
                break;
            }
            let player = state
                .pending
                .as_ref()
                .map_or(state.active, |pending| pending.player_id);
            let legal = crate::reduce::legal_actions(&state, player);
            let Some(body) = legal
                .iter()
                .find(|body| !matches!(body, ActionBody::EndTurn | ActionBody::Concede))
                .filter(|_| step % 4 != 3)
                .or_else(|| legal.iter().find(|body| matches!(body, ActionBody::EndTurn)))
                .or(legal.first())
                .cloned()
            else {
                break;
            };
            let before = monitor.before(&state, player, &body);
            assert_eq!(i34_only(before), Vec::<String>::new());
            let result = crate::reduce::reduce(&state, &Action::new(body, player, format!("i34-{step}")));
            if result.error.is_some() {
                let _ = crate::testkit::seams::take_run_record();
                continue;
            }
            state = result.state;
            let found = monitor.after(&result.events, &state);
            assert_eq!(i34_only(found), Vec::<String>::new(), "step {step}");
            let entry = state.applied.last().expect("a played step is remembered");
            assert_eq!(entry.causes.len(), entry.events.len(), "step {step}");
            caused += entry.causes.len();
        }
        assert!(caused > 0, "the game kept causes");
    }
}
