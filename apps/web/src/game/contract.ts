// The integration contract between the board (M5-T1), the action builders and prompts (M5-T2),
// the hotseat loop (M5-T3) and the animation runner (M5-T4).
//
// Everything here is presentation vocabulary. No rule lives in this file: the board reports what
// was clicked, `actions.ts` turns that into an `ActionBody` chosen from `legalActions`, and the
// engine decides. `Highlight` is a set of `data-testid`s the engine has already blessed.

import type { ReactNode } from "react";

import type {
  ActionBody,
  AttackForecast,
  EmoteGate,
  EmoteId,
  GameEvent,
  GameEventType,
  PlayerId,
  PlayerView,
  PortraitId,
  Row,
} from "@jackioh/shared";
import { PROMPT_CARD_OPTION_LIMIT } from "@jackioh/engine/config";

import type { DeckCosmetics } from "../cards/cosmetics.ts";
import type { SeatLoadouts } from "../cards/loadouts.ts";
import type { EmoteShow } from "../emotes/session.ts";
import type { HoveredAttack } from "./attackOutcome.ts";
import { backrowShown, unitsShown } from "./twoMan.ts";

/** Viewer-relative sides. `viewFor` already orients the view, so the DOM says "you"/"opponent". */
export type Side = "you" | "opponent";

/**
 * A "Choose one" menu (a card's modes, on a play or in a prompt) renders as a Discover pop-up
 * while it offers this many options or fewer; more options keep the plain mode list. #2646: so is
 * every other choice of options that name no card, each option a choice card (ChoiceCard.tsx).
 * The engine's (R2739000): it counts the other seat's backs by the same limit (OpponentChoice.tsx).
 */
export const DISCOVER_OPTION_LIMIT = PROMPT_CARD_OPTION_LIMIT;

/** R7962000: a card picker of this many cards or fewer keeps one row (a phone's choice cards, 2 by 2). */
export const ONE_ROW_CARDS = 4;
/** R7962000: the most cards a picker stands three to a row. */
export const THREE_ROW_CARDS = 6;

/** R7962000: `.prompt-cards`' `data-per-row` (prompt.css) for `count` cards, the chooser's and the other seat's alike. */
export function cardsPerRow(count: number): "3" | undefined {
  return count > ONE_ROW_CARDS && count <= THREE_ROW_CARDS ? "3" : undefined;
}

/** R5865020, R5865551: the engine's `heroic::MIGHTY`, the option a Heroic card's Mighty play declares alone. */
export const MIGHTY_OPTION = "mighty";

/**
 * #492: a play's X offered as this many values or fewer is picked from cards in the middle of the
 * screen, as a short "Choose one" is; more values keep the X stepper. R9280002: one per mana of the turn.
 */
export const X_CARD_LIMIT = 5;

/**
 * Lanes are 1-based, because the engine's are: `crates/engine/src/zones.rs` numbers a row's slots
 * from 1 and reads a unit pile at `lane - 1`, and `e2e/support/types.ts` declares
 * `Lane = 1 | 2 | 3 | 4 | 5`. A `ZoneChoice` inside a `play` action therefore carries 1..5, so
 * the client's zone testids must too or nothing the engine blesses would ever light up.
 */
export const LANES: readonly number[] = [1, 2, 3, 4, 5];

/** `SideView.units` / `.backrow` / `.locks` / `.reserved` are 0-based arrays over 1-based lanes. */
export function laneIndex(lane: number): number {
  return lane - 1;
}

/** The words a greyed Activate control gives when the view lists no reason for it (R3768000). */
export const NOT_NOW = "can't be activated right now";

/** The `data-testid`s BUILD M5-T1 fixes. Every clickable element gets its id from here. */
export const testid = {
  zone: (side: Side, row: Row, lane: number): string => `zone-${side}-${row}-${lane}`,
  /** R8389010: the link a chained Unit's zone draws back to the zone before it. */
  chainLink: (side: Side, row: Row, lane: number): string => `chain-link-${side}-${row}-${lane}`,
  card: (instanceId: string): string => `card-${instanceId}`,
  hero: (side: Side): string => `hero-${side}`,
  handCard: (instanceId: string): string => `hand-card-${instanceId}`,
  switchPosition: (instanceId: string): string => `switch-${instanceId}`,
  /** R371: the "Face down" tag on the viewer's own face-down trap. */
  unrevealed: (instanceId: string): string => `unrevealed-${instanceId}`,
  /** R1046: the reveal timing on the viewer's own face-down play, which the opponent never sees. */
  revealAt: (instanceId: string): string => `reveal-at-${instanceId}`,
  /** R667: the Plague Chalice warning on the viewer's own hand card. */
  countered: (instanceId: string): string => `countered-${instanceId}`,
  /** R10176000: the Kwzka warning on the viewer's own hand card. */
  allured: (instanceId: string): string => `allured-${instanceId}`,
  /** R9686000: a Bound hand card's chains. */
  bound: (instanceId: string): string => `bound-${instanceId}`,
  /** R90 (#992): the note badge on the viewer's own hand card whose listed plays R90's bound cut. */
  choicesTruncated: (instanceId: string): string => `choices-truncated-${instanceId}`,
  endTurn: "end-turn",
  offerDraw: "offer-draw",
  power: "power",
  concede: "concede",
  log: "log",
  /** #4140: the log's screen-reader announcer: the newest shown line's plain words. */
  logLive: "log-live",
  board: "board",
  /** R3554000: the Black Hole lane's swallowed count (`"n/capacity"`). */
  blackHoleCount: "black-hole-count",
  seatSwitch: "seat-switch",
  result: "result-overlay",
  banner: "turn-banner",
  /** R2102000: "You have lethal", in the board's notices, while the practice AI's lethal hint is lit. */
  lethalHint: "lethal-hint",
  /** "Concede this game?" (ConfirmConcede.tsx): the dialog the `concede` control opens. */
  concedeDialog: "concede-dialog",
  /** In that dialog: the only thing that sends `{ type: "concede" }`. */
  concedeConfirm: "concede-confirm",
  /** In that dialog: close it and carry on (also Escape and a click outside). */
  concedeCancel: "concede-cancel",
  /** The offerer's line while its draw offer stands: "Draw offered — waiting for reply". */
  drawOfferStatus: "draw-offer-status",
  /** The other seat's notice while an offer stands: "Your opponent offers a draw", with the two answers. */
  drawOffer: "draw-offer",
  drawAccept: "draw-accept",
  drawDecline: "draw-decline",
  /** What became of the last offer (declined, accepted, expired); `data-outcome` says which. */
  drawOutcome: "draw-outcome",
  /** In the mulligan picker: `data-ready="true|false"`, whether the opponent has answered its own. */
  mulliganOpponentStatus: "mulligan-opponent-status",
  /** Inside that status, only once the opponent has answered: "Your opponent is ready". */
  mulliganOpponentReady: "mulligan-opponent-ready",
  /** After the viewer's own answer, until both are in: the hand with the cards going back marked. */
  mulliganWaiting: "mulligan-waiting",
  /**
   * R384, R510: the Activate control on a card the viewer controls (ActivateControl.tsx). `ability`
   * is named only when the card lists several (`CardView.activations`), so a card with one ability
   * is always `activate-<instanceId>`.
   */
  activate: (instanceId: string, ability?: string): string =>
    ability === undefined ? `activate-${instanceId}` : `activate-${instanceId}-${ability}`,
  /** R384, R510: that control's usable-count badge ("2", "∞"). */
  activateUses: (instanceId: string, ability?: string): string =>
    ability === undefined ? `activate-uses-${instanceId}` : `activate-uses-${instanceId}-${ability}`,
  /**
   * R43, R510: a Heroic Power after the first on the hero panel (the first is `power`): each is its
   * own control now, as each is separately once per turn.
   */
  powerOf: (instanceId: string): string => `power-${instanceId}`,
  /** B5 E11: "Play" on a card in the viewer's graveyard pile, present only while `legal` lists that play. */
  pilePlay: (instanceId: string): string => `pile-play-${instanceId}`,
  /**
   * A graveyard pile: the same string as `animTestid.graveyard` (animations.ts), named here so the
   * action layer can light the pile (B5 E11) without importing the animation table.
   */
  graveyard: (side: Side): string => `graveyard-${side}`,
  /** The hand region, and its count, cap and marked-count pills (Hand.tsx). */
  hand: (side: Side): string => `hand-${side}`,
  handCount: (side: Side): string => `hand-count-${side}`,
  handCap: (side: Side): string => `hand-cap-${side}`,
  handMarked: (side: Side): string => `hand-marked-${side}`,
  /** A pile's count badge (Board.tsx): `library`, `graveyard` or `exile`, per side. */
  pileCount: (pile: "library" | "graveyard" | "exile", side: Side): string => `${pile}-count-${side}`,
  /** The mana tray, and the credit line inside it (Board.tsx). */
  mana: (side: Side): string => `mana-${side}`,
  credit: (side: Side): string => `credit-${side}`,
  /**
   * R1838000: the Trade control on the viewer's own Tradable hand card (TradeControl.tsx), in its bar
   * over the card on a 1v1 board (`tradeBar`) or in the Duos card bar.
   */
  trade: (instanceId: string): string => `trade-${instanceId}`,
  tradeBar: "trade-bar",
  /** R8538000: the Disenchant control on the viewer's own Disenchant hand card, in the same bar or the Duos card bar. */
  disenchant: (instanceId: string): string => `disenchant-${instanceId}`,
  /** R1853003: the Marketplace's toggle (Marketplace.tsx), and the panel it opens. */
  marketplace: "marketplace-button",
  marketplacePanel: "marketplace-panel",
  /**
   * #2645: on a phone, the control bar's ⋯ (MatchMenu.tsx) and the menu it opens, which holds Offer
   * draw, Concede and Friends.
   */
  matchMenu: "match-menu",
  matchMenuPanel: "match-menu-panel",
  /** R1853003: "Buy" under the Marketplace's lot `offer` (its index, which `marketBuy` names). */
  marketBuy: (offer: number): string => `market-buy-${offer}`,
  /** R10343019: the Marketplace's Radiant mode button. */
  marketRadiant: "market-radiant",
  /** R10343017: the button that turns the Marketplace's pages, and the page shown. */
  marketCycle: "market-cycle",
  marketShop: "market-shop",
  /** R3768000: the line a press on a greyed "Buy" shows above it, the view's `reason` for lot `offer`. */
  marketReason: (offer: number): string => `market-reason-${offer}`,
  /** R8190007: the Jade Beauty portrait over the `side` hero's own. */
  jadeBeauty: (side: Side): string => `jade-beauty-${side}`,
  /** R8190004: the Glitch hovering over the Marketplace's lot `offer`. */
  marketGlitch: (offer: number): string => `market-glitch-${offer}`,
  /** R7580003: a Buffed lot `offer`'s Buffs, a line each, under its price. */
  marketBuffs: (offer: number): string => `market-buffs-${offer}`,
  /** The line a press on a craft keyword block its type cannot take shows under the keyword row (CraftEditor.tsx). */
  craftKeywordReason: "craft-keyword-reason",
  /**
   * R3477000: the attack outcome on a legal target of the aimed attack (AttackOutcome.tsx), `target` its
   * `card-…` or `hero-…` testid. No drag target reads it (drag/targets.ts), so a press walks up to the target.
   */
  attackOutcome: (target: string): string => `outcome-${target}`,
  /**
   * R3615000: the hovering attacker's own marker, wearing what the hovered target strikes back
   * (`taken` on the forecast entry; AttackOutcome.tsx). `attacker` is its `card-…` testid.
   */
  attackOutcomeTaken: (attacker: string): string => `outcome-taken-${attacker}`,
  /**
   * R4290000: the marker on a unit a hovered Cleave attack strikes beside its target, wearing its splash
   * (the forecast entry's `splash`; AttackOutcome.tsx). `unit` is its `card-…` testid.
   */
  attackOutcomeSplash: (unit: string): string => `outcome-splash-${unit}`,
  /**
   * R4290000: the marker on the hero a hovered Trample attack on a unit reaches, wearing its overflow (the
   * forecast entry's `overflow`; AttackOutcome.tsx). `hero` is its `hero-…` testid.
   */
  attackOutcomeOverflow: (hero: string): string => `outcome-overflow-${hero}`,
} as const;

/** The CSS selector for the element whose testid is `id`, its quotes and backslashes escaped. */
export function testidSelector(id: string): string {
  return `[data-testid="${id.replace(/["\\]/g, "\\$&")}"]`;
}

/** The page's element whose testid is `id`, or null. */
export function byTestid(id: string): Element | null {
  return document.querySelector(testidSelector(id));
}

export function sideOf(view: PlayerView, player: PlayerId): Side {
  return player === view.viewer ? "you" : "opponent";
}

/** R370: the cost the view gives the face-down card in `player`'s backrow lane `lane`, while one stands there. */
export function faceDownCost(view: PlayerView, player: PlayerId, lane: number): number | undefined {
  const seat = sideOf(view, player) === "you" ? view.you : view.opponent;
  const entry = seat.backrow[lane - 1];
  if (entry === null || entry === undefined || !entry.faceDown) return undefined;
  return "cost" in entry && typeof entry.cost === "number" ? entry.cost : undefined;
}

export function playerOf(view: PlayerView, side: Side): PlayerId {
  return side === "you" ? view.you.player : view.opponent.player;
}

export function sideView(view: PlayerView, side: Side) {
  return side === "you" ? view.you : view.opponent;
}

/** R1088: the defId the view reads on `instanceId`, or undefined when it shows the card nowhere. */
export function defIdOfInstance(view: PlayerView, instanceId: string): string | undefined {
  for (const side of ["you", "opponent"] as const) {
    const sv = side === "you" ? view.you : view.opponent;
    for (const unit of unitsShown(sv)) {
      if (unit !== null && unit.instanceId === instanceId) return unit.defId;
    }
    for (const unit of sv.carried ?? []) {
      if (unit !== null && unit.instanceId === instanceId) return unit.defId;
    }
    for (const slot of backrowShown(sv)) {
      if (slot !== null && !slot.faceDown && slot.instanceId === instanceId) return slot.defId;
    }
    for (const card of sv.resolving) {
      if (card.instanceId === instanceId) return card.defId;
    }
  }
  const hand = view.you.hand;
  if (Array.isArray(hand)) {
    for (const card of hand) {
      if (card.instanceId === instanceId) return card.defId;
    }
  }
  return undefined;
}

/**
 * Something the player clicked, dragged to, or dropped on. Never a decision, only a report.
 *
 * `activate` is an Activate control (R384): a card's own, or a Heroic Power's on the hero panel.
 * `ability` is set only when the card lists several abilities. `graveyard` is "Play" on a card in
 * the viewer's graveyard pile (B5 E11). A Resource is a hand card (R2250000).
 */
export type ClickTarget =
  | { on: "hand"; instanceId: string }
  | { on: "unit"; instanceId: string; side: Side; lane: number }
  | { on: "backrow"; instanceId: string; side: Side; lane: number }
  | { on: "hero"; side: Side }
  | { on: "zone"; side: Side; row: Row; lane: number }
  | { on: "switch"; instanceId: string }
  | { on: "activate"; instanceId: string; ability?: string }
  | { on: "graveyard"; instanceId: string };

export type BoardControl = "end-turn" | "offer-draw" | "power" | "concede";

/**
 * What the board may offer. `legal` and `selected` hold `data-testid`s; anything clickable whose
 * testid is not in `legal` renders with `aria-disabled="true"` and `data-legal="false"` and does
 * not fire `onClick`. The client computes neither set from the rules — `actions.ts` derives them
 * from the `legalActions` array the engine returned.
 */
export type Highlight = {
  legal: ReadonlySet<string>;
  selected: ReadonlySet<string>;
  /**
   * The green glow (Hearthstone's "can act"): a subset of `legal`, derived by `highlightFor` from
   * `legalActions` and the open prompt's options alone. Absent means nothing glows.
   */
  glow?: ReadonlySet<string>;
  /**
   * MD-D5, R1121: the yellow a dragged or selected attack paints — the selected attacker's
   * `conditionTargets` inside `glow`. A subset of `glow`, derived by `highlightFor` while
   * attacking alone. Absent means nothing reads yellow from the drag layer.
   */
  condition?: ReadonlySet<string>;
  /**
   * R8750000: the viewer's piles a lifted hand card may be dropped on (the Deck for a listed Trade, the
   * Graveyard for a listed Disenchant), each also in `glow`: the board draws the wider drop area and its
   * mark on them. Apart from `glow`, which also says a card in the graveyard may be played. Absent means
   * no pile takes a drop.
   */
  dropPiles?: ReadonlySet<string>;
  /**
   * #991, R583: the cards the hovered or selected hand card's preview counts, as `card-<id>` testids:
   * its values' `ids` off the view (R1447 keeps them to cards the viewer reads), which Zone.tsx adds
   * from the hover context for the field alone (`countedTestids`, glow.ts). Never from `legalActions`;
   * no click reads it. Absent means nothing is ringed.
   */
  counted?: ReadonlySet<string>;
  /**
   * R3477000: the forecast of each legal target of the selected or dragged attacker, keyed by the
   * target's testid (attackOutcome.ts): the engine's entries, picked by their ids and never computed
   * here (CLAUDE.md rule 7). No click reads it. Absent means no target shows an outcome.
   */
  outcomes?: ReadonlyMap<string, AttackForecast>;
  /**
   * R3615000: the one hovered attack whose markers show (attackOutcome.ts): the target wears `dealt`,
   * the attacker wears `taken`. No click reads it. Absent means nothing hovered shows a marker.
   */
  hoveredAttack?: HoveredAttack;
};

export const NO_HIGHLIGHT: Highlight = { legal: new Set(), selected: new Set() };

/** Elements currently mid-animation, keyed by `data-testid` (M5-T4). */
export type AnimatingMap = ReadonlyMap<string, GameEventType>;

/** One animation entry as the board reads it: what it marks, and the events it is playing. */
export type AnimationFrames = { frames: AnimatingMap; events: readonly GameEvent[] };

/**
 * The emote surface one hero carries (R643–R644, issue §1–§5): its portrait, what it is showing,
 * and which menu — yours' picker or the opponent's "Mute emotes" — is open on it. Game owns the
 * state; the board only draws and reports. `onPortrait` is the click that is NOT a target pick
 * (the legal branch still goes to `onClick`), which toggles the menu hung off the portrait, and
 * `onPortraitHold` the hold that opens the hero's inspect view instead (R1449, R1330; issue §2:
 * targeting wins). `menu` says a menu is open and which, and `inspect` whether it is in the view.
 */
export type HeroEmotes = {
  portrait: PortraitId;
  /** R1343: the emotes the picker offers — the viewer's dealt hand, in the pool's order. */
  hand: readonly EmoteId[];
  show: EmoteShow | null;
  menu: "emotes" | "mute" | null;
  /** R1449: the open menu sits in the hero's inspect view (a hold) rather than on the portrait (a click). */
  inspect: boolean;
  muted: boolean;
  gate: () => EmoteGate;
  /** R7097000: false while a pick would go nowhere (an online match's socket is down): the picker greys. Absent, true. */
  canSend?: boolean;
  onPortrait: () => void;
  onPortraitHold: () => void;
  onPick: (emote: EmoteId) => void;
  onMute: () => void;
  onCloseMenu: () => void;
};

/** R642: both seats' portraits, by seat. */
export type SeatPortraits = Readonly<Record<PlayerId, PortraitId>>;

/** A seat's picture on a board with no emote session: its portrait, or a picture of the caller's own (a Battlegrounds hero's). */
export type SeatFace = PortraitId | { art: ReactNode };

/**
 * DR14 (#2706): a route's slot beside each hero, as `boardRail` is one in the rail: `own` beside the
 * viewer's hero, `enemy` beside the opponent's. The board draws what it is handed and reads nothing
 * of it; absent, nothing is drawn.
 */
export type HeroAside = { own?: ReactNode; enemy?: ReactNode };

export type BoardProps = {
  view: PlayerView;
  highlight?: Highlight;
  /**
   * #5230: whether the turn still has a move (a playable card, an attacker, an Activate, a Heroic Power), read from
   * the turn's own idle highlight, so a card picked up or an attacker aimed does not read as none. Absent: the
   * board reads `hasMovesLeft(highlight)`.
   */
  movesLeft?: boolean;
  /** The opponent hero's seat label, drawn over the default `Opponent` (a practice game's `AI · Easy`). */
  enemyLabel?: string;
  /** R10040002: how long the opening deal runs, in ms, while it does (game/opening.ts); each hero's entrance plays with it. */
  entranceMs?: number | undefined;
  /** The viewer's own hero's, over the default `You`: a watched player's name. */
  ownLabel?: string;
  /** Route controls drawn as rows of the `⋯` match menu, beside Concede, on every layout (R7329000). */
  controlExtras?: ReactNode;
  animating?: AnimatingMap;
  /**
   * The animation entries the runner has started since the board last caught up (M5-T4), each one
   * the elements it marks paired with the events it is playing. The number pops read from these
   * rather than from `view`, for two reasons: `view` is the view the runner is still holding back,
   * so it does not carry the event being animated at all; and one action deals several numbers —
   * an attack pops one on the defender and then one on the attacker — which have to stay on screen
   * together rather than each vanishing as the next entry starts.
   */
  animated?: readonly AnimationFrames[];
  /** A route's server-synchronised clock, mounted in the physical End Turn housing. */
  turnClock?: ReactNode;
  /** #3727: End turn's words on a route whose turn end is sent on (a daily game's "End turn and send"); absent, "End turn". */
  endTurnLabel?: string;
  /**
   * A route status line, mounted on the board rail rather than a floating match bar. #7906: `null` keeps the row,
   * empty, for a line that comes and goes; absent, the route has none.
   */
  matchStatus?: ReactNode;
  /** #8289: the status is filled all game: a phone held upright keeps it in the control bar, not over the opponent's hand. */
  matchStatusStays?: boolean;
  /**
   * R7329000: a line of the turn plate (practice's "The AI is thinking…"), alone in the bar's row upright on a phone.
   * #7906: `null` keeps the line, empty; absent, the route has no note.
   */
  turnNote?: ReactNode;
  /**
   * #7906: the element the result chip is drawn into, End turn's housing: out of flow, in End turn's place once the game is over.
   */
  chipHostRef?: (element: HTMLDivElement | null) => void;
  /** Route chrome carved into the same physical side rail as the controls. */
  boardRail?: ReactNode;
  /**
   * R9625000: the route draws the transport under the board (an upright phone's replay): the control bar is the
   * board's first row, no End turn, turn plate or Marketplace is drawn, and `chipHostRef` is at the field's foot.
   */
  transportBelow?: boolean;
  /** Route chrome drawn beside each hero (`HeroAside`). */
  heroAside?: HeroAside;
  /** Alerts and offers inset into the board rail, never rendered as page overlays. */
  boardNotices?: ReactNode;
  /** R1853003: the Marketplace's shop, drawn in the control bar (#2645); absent (a replay), none. */
  market?: { legal: readonly ActionBody[]; onAction: (body: ActionBody) => void };
  /** §9.9, R188: Offer draw, in the bar or ⋯'s menu (#2645); absent or true, it is drawn. Practice turns it off (#2883). */
  showOfferDraw?: boolean;
  /** Cosmetic-only input guard for the sand playmat while the action builder owns a card gesture. */
  sandDisabled?: boolean;
  /** R3348001: the animation queue is draining, so the playmat's corner props answer quietly. Absent, false. */
  draining?: boolean;
  onClick?: (target: ClickTarget) => void;
  onControl?: (control: BoardControl) => void;
  /** One hero's emote surface per side, or undefined where a route does not run emotes. */
  emotes?: (side: Side) => HeroEmotes | undefined;
  /**
   * R3976000: each seat's portrait on a board with no emote session (a replay's), drawn and nothing
   * more; a hero's emote surface wins over it. Null or absent, the default.
   */
  portraits?: Readonly<Record<PlayerId, SeatFace>> | null;
  /**
   * R1295000: the viewer's own cards wear the device's card cosmetics (game/wearer.ts). A board
   * the viewer plays sets it; absent, every card draws the defaults.
   */
  wearCosmetics?: boolean;
  /**
   * R1297000: the picks of the deck the viewer plays (playmat, backdrop, card back), which beat the
   * account's on the viewer's own side. Null or absent: the account's choice applies.
   */
  deckCosmetics?: DeckCosmetics | null;
  /**
   * R1834004: both seats' frozen loadouts (R1834002) on an online board: a live match's, a watched
   * game's or a replay's. Every seat but the wearer wears its own; null or absent, they draw the defaults.
   */
  loadouts?: SeatLoadouts | null;
};
