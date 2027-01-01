// The choice pickers (BUILD M5-T2, SPEC §10.6). One modal, a picker for every prompt kind, no rules.
// Two things open it, and telling them apart is R81: (1) `view.pending`, a `PendingChoice` the engine opened
// during resolution, answered by an `answer` action (or, for the mulligan, §10.2's own `mulligan` action);
// (2) `props.interaction`, a play the player is still building, with NO `view.pending`: nothing is paused and
// it submits a `play`, never an `answer`. Both render the same picker with the same `data-prompt-kind` (§10.6
// keeps `x`, `embiggen`, `zone`, `tribute` and `direction` for later sets). A targeting cost's discards
// (Classic #89) are random at pay time (R682) and need no picker. A card option is drawn as the card in play
// (faces.ts, SPEC §10.10). #1204: a new prompt is a new `PromptModal` (its `key`), so a folded picker opens
// unfolded. #2646: in a choice of DISCOVER_OPTION_LIMIT options or fewer, every option naming no card is a
// choice card (ChoiceCard.tsx), art, label and what it does, no cost, stats, id, inspect overlay or sheet.
// No rule is applied here: `min`, `max` and the options come from the engine, from `PendingView` (the first)
// and the `legalActions` candidates (`actions.ts`, the second).
// #2738: a live card picker (`isCardLayout`, `data-bare`) is its cards alone over the dimmed board, as
// Hearthstone draws a Discover: no panel, title, count or quest banner, and no Confirm when one tap
// answers (`immediate` with `min` of at least 1). Folded (#1204), read-only (R2211000) and a lesson's
// mulligan (`worded`) keep every word, and an `answer` keeps its problem (R420).
// R2739000: the other seat's card picker is its backs (OpponentChoice.tsx) when the view counts its options,
// else the notice (`Waiting`). R2739001: an engine card picker sends the option under the pointer or the
// focus as it changes (`choiceHover`), and the backs outline the one the opponent's is on.
// #2757: a Choose one of lanes (`lane-<n>`, Showdown, or a lane the option's `at` names, S+ #78) is no picker at
// all: LanePick.tsx lights each lane on the board and R514's board answer picks it, so the modal is only its hint
// and a play's Cancel. #3864, R5718000: a choice of board zones (a play's zone, a `cell` prompt, a declared zone
// target, a `mode` over tiles) is the same, at any count: a hint and Cancel, answered on the board
// (`Picker.boardOnly`), with a count and Confirm when it takes several or none; only an option naming no cell
// stays a button.

import {
  Fragment,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
} from "react";

import {
  fillParams,
  type ActionBody,
  type CardDef,
  type CardView,
  type MulliganView,
  type PendingView,
  type PlayerId,
  type PlayerView,
  type PromptKind,
  type Row,
  type Selection,
} from "@jackioh/shared";

import {
  IDLE,
  hiddenTargetZone,
  highlightFor,
  isBuilding,
  isPlaguePlacementPrompt,
  laneOf,
  laneZoneTestids,
  needLaneOptions,
  outstandingNeed,
  optionTestid,
  pendingLanes,
  pickInPlay,
  answerAction,
  plagueKey,
  selectionForOption,
  selectionKey,
  targetBoardKeys,
  zoneKey,
  withoutPickPrefix,
  zonesInBoardOrder,
  parseZoneKey,
  type FaceDownChoice,
  type PlaceChoice,
  type Interaction,
  type PlagueChoice,
  type PlayBuild,
  type PlayNeed,
} from "./actions.ts";
import { CardBack, CardFace, useInspectTrigger, type FaceModel } from "../cards/index.ts";
import { OwnCopy } from "../cards/fullArt.ts";
import { drawnName } from "../cards/chinese.ts";
import { FlaggedName } from "../cards/FlaggedName.tsx";
import { pastVersionOf } from "../cards/fused.ts";
import { setMarkOf } from "../cards/setMark.ts";
import { formatNumber, joined, t, useLocale } from "../i18n/i18n.ts";
import {
  CatalogContext,
  MatchCardsProvider,
  useCardInfo,
  useOptionCardInfo,
  useCopiedDef,
  useFieldPower,
  withMatchDefs,
  type CardLookup,
} from "./catalog.ts";
import { CraftEditor } from "./craft/CraftEditor.tsx";
import { closeSequence, useSequenceSecondsLeft } from "./sequenceClock.ts";
import MarketPrompt from "./MarketPrompt.tsx";
import { PromptClockWords, PromptCountdown } from "./PromptCountdown.tsx";
import { faceModelIn, liveFace, sameFaceInfo, useLiveFace } from "./faces.ts";
import { pickRange } from "./promptRange.ts";
import { useKept } from "./useKept.ts";
import { lastInputWasKey } from "./focusKeeper.ts";
import { DISCOVER_OPTION_LIMIT, X_CARD_LIMIT, cardsPerRow, sideOf, testid } from "./contract.ts";
import { budgetWord, plagueCounterWord, readyBackWord } from "./countWords.ts";
import {
  backrowPlace,
  exilePlace,
  graveyardPlace,
  handPlace,
  heroPlace,
  lanePlace,
  rowGroup,
  unitPlace,
  zonePlace,
} from "./placeWords.ts";
import { abilityLabel, usesWords } from "./ActivateControl.tsx";
import { opponentChoosingWords } from "./opponentWords.ts";
import { ChoiceCard, choiceSeed, type ChoiceArt } from "./ChoiceCard.tsx";
import { useChoiceHoverEmitter, type ChoiceHover } from "./choiceHover.ts";
import LanePick, { neighbourZone, type LaneChoice } from "./LanePick.tsx";
import { mightyLabel, modeText } from "./modeText.ts";
import OpponentChoice from "./OpponentChoice.tsx";
import { useWearerSeat } from "./wearer.ts";
import "./prompt.css";
import { backrowShown, placedRears, unitsShown } from "./twoMan.ts";

export type PromptProps = {
  view: PlayerView;
  /** The play or activation in flight, for the inline R81 pickers. */
  interaction?: Interaction;
  legal?: readonly ActionBody[];
  onAction: (body: ActionBody) => void;
  /** When the clock the open prompt is under (R79) runs out, on this tab's monotonic clock: its dialog's countdown. */
  promptEndsAt?: number | null;
  onInteraction?: (next: Interaction) => void;
  /**
   * R4781000: where the open several-pick `target` prompt's picker registers its toggle, so a
   * board click toggles through `Game`'s handler. Set by `Game` alone.
   */
  boardPickRef?: { current: ((key: string) => void) | null };
  onCancel?: () => void;
  /** The event type animating the open modal (`promptAnswered` fades it out), for `data-animating`. */
  animating?: string;
  /** A tutorial lesson's board: the mulligan picker keeps the engine's instruction and its count. */
  lesson?: boolean;
  /** R2211000: a replay's board: the open prompt as offered, folded and inert; nothing calls `onAction`. */
  readOnly?: boolean;
  /** R3727003: false on a daily game's board, whose question sequence has no 60-second window (the move's deadline is its window); absent, true (R1563006). */
  sequenceClock?: boolean;
  /**
   * R2739001: a live online board's relay of card-picker hovers: this seat's engine card picker sends through
   * `emit`, and the opponent's backs outline `opponent`. Absent (hotseat, practice, a replay), nothing is sent.
   */
  choiceHover?: ChoiceHover;
};

/**
 * The seat only watching gets NO `data-prompt-kind`: §10.8 gives that view the fact that a choice is open and
 * nothing else. Its own flag keeps "a prompt is open for me" and "somebody is choosing" apart in the DOM.
 */
const WAITING_FLAG = "waiting";

/** R14 / §3.1: the only two directions a rotation can take (`RotationDirection` in the engine). */
const DIRECTIONS = ["left", "right"] as const;
const ARROWS: Record<string, string> = { left: "←", right: "→" };

/**
 * R420: an `answer` prompt's options are lettered in the order offered, as the engine names them
 * (`ANSWER_OPTION_IDS`), so a letter is a place and says nothing about which answer is right.
 */
const ANSWER_LETTERS: readonly string[] = ["A", "B", "C", "D", "E", "F", "G", "H"];
/** The answers stand in one column, so the arrows walk them up and down. */
const ANSWER_COLUMNS = 1;
/**
 * R1184000: a question of a sequence (Meditative+ #20) offers Stop after its answers, a `none` pick
 * under no letter, as the engine keys it (`ANSWER_STOP_KEY`).
 */
const ANSWER_STOP = "none";
/** C #18's 0 to 10 sit as 0–5 over 6–10: the arrows move by this, and prompt.css lays the pad out by it. */
const NUMBER_PAD_COLUMNS = 6;
/** B5 E18's kinds take the focus as they open; R7363003 adds the mulligan and a keyboard play's zone. */
const FOCUS_ON_OPEN: ReadonlySet<PromptKind> = new Set(["number", "answer", "cell", "reward", "pick", "mulligan", "zone"]);
/** R7363003: the first of the `lit` zones in the board's Tab order. */
function firstLitZone(lit: readonly string[]): HTMLElement | undefined {
  const wanted = new Set(lit);
  return [...document.querySelectorAll<HTMLElement>('[data-testid^="zone-"]')].find((zone) => wanted.has(zone.dataset.testid ?? ""));
}
/** R404: the reward picker's header; the engine's prompt names the quest after one of its own. */
const QUEST_COMPLETE = "Quest complete!";
const QUEST_COMPLETE_PREFIX = /^quest complete[:!]?\s*/i;
/** R515: what a card that would go over a pick's budget says in its tooltip, its label and, once pressed, on its face. */
const OVER_BUDGET = "Over the budget";

/** R515: a refused press's line under the sticky actions or past the panel's edge scrolls just into view. */
function showRefusal(line: HTMLElement | null): void {
  line?.scrollIntoView?.({ block: "nearest" });
}

/**
 * The one actions bar both prompt branches render (board-pick and cards): the Confirm/Ready
 * submit, Cancel and the board peek. The submit keeps `aria-disabled` (never `disabled`) so an
 * out-of-range tap still arrives; while out of range it carries the already-rendered count words
 * as its `title` and `aria-describedby` (a bare picker has no count line to name), and the tap draws
 * those same words in the `notice` line over the buttons (a greyed Buy shows its reason the same
 * way), so the tap reports instead of dying. In range it renders exactly as before.
 */
function PromptActions(props: {
  showSubmit: boolean;
  submitLabel: string;
  inRange: boolean;
  /** The count line's words, or null where the branch renders no count line. */
  hint: string | null;
  hintId: string;
  /** The out-of-range tap's line, or null where none is showing: the same count words. */
  notice: string | null;
  onSubmit: () => void;
  /** Records an out-of-range tap for its line; sends nothing. */
  onOutOfRange: () => void;
  extras?: ReactNode;
  showCancel: boolean;
  onCancel?: () => void;
  showPeek: boolean;
  folded?: boolean;
  onToggleFold?: () => void;
}) {
  return (
    <div className="prompt-actions">
      {props.showSubmit && props.notice !== null ? (
        <span ref={showRefusal} className="prompt-count-tap" data-testid="prompt-count-tap" role="status">
          {props.notice}
        </span>
      ) : null}
      {props.extras}
      {props.showSubmit ? (
        <button
          type="button"
          className="button-primary"
          data-testid="prompt-submit"
          aria-disabled={!props.inRange}
          title={props.inRange || props.hint === null ? undefined : props.hint}
          aria-describedby={props.inRange || props.hint === null ? undefined : props.hintId}
          onClick={() => {
            if (props.inRange) props.onSubmit();
            else props.onOutOfRange();
          }}
        >
          {props.submitLabel}
        </button>
      ) : null}
      {props.showCancel ? (
        <button type="button" data-testid="prompt-cancel" onClick={props.onCancel}>
          {t("Cancel")}
        </button>
      ) : null}
      {props.showPeek ? (
        <button type="button" data-testid="prompt-peek" aria-pressed={props.folded} onClick={props.onToggleFold}>
          {props.folded ? t("Back to the choice") : t("View the board")}
        </button>
      ) : null}
    </div>
  );
}

type PickerItem = {
  key: string;
  label: string;
  defId?: string;
  /**
   * R8688000: the definition the option is drawn as when the view hands it over whole (`PendingOption.face`,
   * a past version under its card's id), which wins over the catalog's.
   */
  face?: CardDef;
  /** R9534000: the version `face` comes from, which its name ends with: the option's key names it. */
  past?: string;
  radiant?: boolean;
  /** R1301: the option says the card is shown in Chinese (`PendingOption.chinese`). */
  chinese?: boolean;
  cost?: number;
  card?: CardView;
  where?: string;
  /** The row a zone option sits in, so the zone grid can group by it without parsing keys. */
  group?: string;
  /** Which arrow a direction option draws. Never read off the key, which is the engine's. */
  arrow?: "left" | "right";
  detail?: string;
  /** R831004: the set an option names (#82 KY's Trial's first Discover), whose mark is its picture. */
  set?: string;
  /** R420: an answer's letter, its place in the order offered. */
  letter?: string;
  /** #492: what picking a card option chooses, under its face ("Embiggened", "X = 2"). */
  caption?: string;
  /** #492: an embiggen option, whose face shows the price that form is played for (`pricedFace`). */
  price?: EmbiggenPrice;
  /**
   * R1183005: the option is a card's code block alone (`PendingOption.code`, Meditative+ #25 KY's
   * Intuition): its label is the code, drawn as code, untranslated, and it names no card.
   */
  code?: boolean;
  /**
   * R3291000: the card whose art a choice card wears in place of its seeded picture: an Activate option's,
   * the card that prints the ability (`ActivationView.printedOn`, else the activated card).
   */
  art?: ChoiceArt;
};

type EmbiggenPrice = "normal" | "embiggen";

type Submitted = { action?: ActionBody; interaction?: Interaction };

type Picker = {
  /** Which picker to draw, and the `data-prompt-kind` value M5-T4 animates on. */
  chrome: PromptKind;
  /**
   * A play's payment drawn its own way whatever its chrome: `plague` is the Plague Counter count of a
   * graveyard play (Classic #74), a `number` prompt to the DOM and a row of chips to the eye.
   */
  variant?: "plague";
  /** #492: drawn as the card picker (`isCardLayout`) whatever its chrome. The chrome stays the `data-prompt-kind`. */
  cards?: boolean;
  title: string;
  /** The card asking, when the picker knows it: its name heads the title ("Pocket Chaos: choose one"). */
  sourceDefId?: string;
  /** #2646: the card whose options the choice cards are, which seeds their art when no title names it. */
  artSource?: string;
  /**
   * #617: the card being played, as the view lists it, when the options are words ("Choose one"): its name in
   * the title opens its preview and long-press sheet, so the card can be read while its choice is open
   * (a list's title; a bare card picker has none, #2738).
   */
  sourceCard?: CardView;
  items: PickerItem[];
  min: number;
  max: number;
  /** A one-of-N picker sends as soon as an option is clicked. */
  immediate: boolean;
  /** What is chosen before the player touches anything: every card, for a mulligan. */
  initial?: readonly string[];
  submit: (keys: readonly string[]) => Submitted;
  /** R515: a `pick` prompt's budget, and what each option counts against it (its `cost`). */
  budget?: { limit: number; costs: ReadonlyMap<string, number> };
  /** R7203050: the board each set of modes would leave, by `modesKey`, as the played card's `modePreview` says. */
  boards?: ReadonlyMap<string, string>;
  /** R514: the board zones that answer a `cell` prompt, by testid, to the option each answers with. */
  boardKeys?: ReadonlyMap<string, string>;
  /** #2757: a Choose one of lanes, its lanes in board order: drawn on the board (`LanePick.tsx`), answered by `boardKeys`. */
  lanes?: readonly LaneChoice[];
  /** #3864: a choice of one board zone, answered on the board alone (`BoardHint`, plus any option naming no cell). */
  boardOnly?: true;
  /** R1184000: a sequence question's right answers so far, as the view carries them. */
  streak?: number;
  /** R1563006: the sequence question's choice id, which its countdown keys on. */
  sequenceChoice?: string;
  /** No "Choose N: M chosen" line under the title: the mulligan outside a lesson. */
  uncounted?: boolean;
  /** #2738: a card picker that keeps its panel and words: a tutorial lesson's mulligan, whose instruction and count the lesson teaches. */
  worded?: boolean;
};

const CARD_CHROMES: ReadonlySet<PromptKind> = new Set(["discover", "hand", "mulligan", "pick"]);

/**
 * #492: the card picker, front and center (`CardChoice`). #2646: a short choice of options naming no card is
 * one too, its options choice cards. `data-prompt-layout="cards"` keeps it out of the small pickers' dock (prompt.css).
 */
function isCardLayout(picker: Picker): boolean {
  return picker.cards === true || CARD_CHROMES.has(picker.chrome);
}

// Labels. Read out of the view, never computed.

type CardRef = { defId: string; radiant: boolean; cost: number; card: CardView };

function refOf(card: CardView): CardRef {
  return { defId: card.defId, radiant: card.radiant, cost: card.cost, card };
}

function cardRefFor(view: PlayerView, instanceId: string): CardRef | null {
  for (const side of [view.you, view.opponent]) {
    for (const pile of unitsShown(side)) {
      if (pile !== null && pile.instanceId === instanceId) return refOf(pile);
    }
    for (const slot of backrowShown(side)) {
      if (slot !== null && slot.faceDown === false && slot.instanceId === instanceId) return refOf(slot);
    }
    const piles = [Array.isArray(side.hand) ? side.hand : [], side.graveyard, side.exile];
    for (const pile of piles) {
      for (const card of pile) {
        if (card.instanceId === instanceId) return refOf(card);
      }
    }
  }
  return null;
}

/**
 * Where an instance sits, as a player would say it, for a list picker's label: a target or a
 * Tribute is told apart from another copy of the same card by its place, never by its instance id.
 */
function whereOf(view: PlayerView, instanceId: string): string | null {
  for (const side of [view.you, view.opponent]) {
    // One whole sentence per side, so "Your" and "Enemy" are the reader's words too.
    const yours = side === view.you;
    const unitAt = side.units.findIndex((pile) => pile !== null && pile.instanceId === instanceId);
    if (unitAt >= 0) return unitPlace(yours ? "you" : "opponent", unitAt + 1);
    const rear = placedRears(side).find(({ unit }) => unit.instanceId === instanceId);
    if (rear !== undefined) return (rear.row === "units" ? unitPlace : backrowPlace)(yours ? "you" : "opponent", rear.lane);
    const backrowAt = side.backrow.findIndex(
      (slot) => slot !== null && slot.faceDown === false && slot.instanceId === instanceId,
    );
    if (backrowAt >= 0) return backrowPlace(yours ? "you" : "opponent", backrowAt + 1);
    const hand = Array.isArray(side.hand) ? side.hand : [];
    if (hand.some((card) => card.instanceId === instanceId)) return handPlace(yours ? "you" : "opponent");
    if (side.graveyard.some((card) => card.instanceId === instanceId)) return graveyardPlace(yours ? "you" : "opponent");
    if (side.exile.some((card) => card.instanceId === instanceId)) return exilePlace(yours ? "you" : "opponent");
  }
  // R3777001: a face-down target the viewer may not read is placed by the zone its back lies in.
  const hidden = hiddenTargetZone(view, instanceId);
  if (hidden === null) return null;
  return backrowPlace(hidden.side, hidden.lane);
}

function itemForInstance(view: PlayerView, instanceId: string, fallback: string): PickerItem {
  const ref = cardRefFor(view, instanceId);
  const where = whereOf(view, instanceId);
  const item: PickerItem = ref === null
    ? { key: instanceId, label: fallback }
    : { key: instanceId, label: fallback, defId: ref.defId, radiant: ref.radiant, cost: ref.cost, card: ref.card };
  if (where !== null) item.where = where;
  return item;
}

/** A zone option naming no player is the viewer's own (R5238002), so its place reads as theirs. */
function zoneGroup(view: PlayerView, player: PlayerId | undefined, row: Row): string {
  return rowGroup(player === undefined ? "you" : sideOf(view, player), row);
}

function selectionLabel(view: PlayerView, selection: Selection): string {
  switch (selection.pick) {
    case "instance": {
      const defId = cardRefFor(view, selection.instanceId)?.defId;
      if (defId !== undefined) return defId;
      // R3777001: a face-down target names no card: it reads as a back, told apart by where it lies
      // (as `ListOption` joins a card's name and its place).
      const where = hiddenTargetZone(view, selection.instanceId) === null ? null : whereOf(view, selection.instanceId);
      return where === null ? selection.instanceId : joined([t("Face-down card"), where], " — ");
    }
    case "hero":
      return heroPlace(sideOf(view, selection.player));
    case "zone": {
      const { lane } = selection;
      return zonePlace(sideOf(view, selection.player), selection.row, lane);
    }
    case "mode":
      return t(selection.option);
    case "craft":
      return `${selection.recipe.adjective} ${selection.recipe.noun}`;
    case "none":
      return t("Nothing");
  }
}

/**
 * #2757: a lane pick's lanes in board order, each in the asking card's words (a card that says nothing of a lane
 * calls it "Lane 3"), and the four zones of each lane mapped to the option that lane answers with.
 */
function laneAnswers(
  offered: readonly { key: string; option: string; lane: number }[],
  source: string | undefined,
  radiant: boolean,
  lookup: CardLookup | null,
  card?: CardView,
): { lanes: LaneChoice[]; boardKeys: Map<string, string> } {
  const lanes: LaneChoice[] = [];
  const boardKeys = new Map<string, string>();
  for (const { key, option, lane } of offered) {
    const text = filledModeText(lookup, source, option, radiant, card);
    lanes.push(
      text.detail === undefined
        ? { lane, key, label: lanePlace(lane) }
        : { lane, key, label: text.label, detail: text.detail },
    );
    for (const id of laneZoneTestids(lane)) boardKeys.set(id, key);
  }
  return { lanes: lanes.sort((a, b) => a.lane - b.lane), boardKeys };
}

/** A mode's translated words with its declared numbers filled from the visible card, or its printed face. */
function filledModeText(
  lookup: CardLookup | null,
  defId: string | undefined,
  option: string,
  radiant: boolean,
  card?: CardView,
): { label: string; detail?: string } {
  // Translate while the dictionary can still see the `{key}`s; the same placeholders are then filled in either language.
  const text = modeText(defId, option, radiant);
  const def = defId === undefined ? undefined : lookup?.(defId, radiant)?.def;
  if (def === undefined) return text;
  const face = radiant ? "radiant" : "base";
  const fill = (words: string): string =>
    fillParams(
      { params: def.params, base: { ...def.base, text: words }, radiant: { ...def.radiant, text: words } },
      face,
      card?.params,
    );
  // R10803000: a past version may lack the number its card's name for the option has; its own word is named instead.
  const label = fill(text.label);
  return {
    label: /\{\w+\}/u.test(label) ? modeText(undefined, option).label : label,
    ...(text.detail === undefined ? {} : { detail: fill(text.detail) }),
  };
}

// Route 1: an open `PendingChoice`.

/**
 * R5718000: the board zone each option of a choice of zones answers with, by testid, or null when the choice is
 * not one: a `cell` or `zone` prompt, or a `mode` prompt whose options name tiles (`at`), whose every option
 * names a zone save those naming no place at all ("Done").
 */
function boardZoneKeys(view: PlayerView, pending: Extract<PendingView, { forYou: true }>): Map<string, string> | null {
  if (pending.kind !== "cell" && pending.kind !== "zone" && pending.kind !== "mode") return null;
  const keys = new Map<string, string>();
  for (const option of pending.options) {
    const named = option.row !== undefined || option.at !== undefined;
    const where = named ? optionTestid(view, option) : null;
    if (where !== null) keys.set(where, option.key);
    else if (named) return null;
  }
  return keys.size === 0 ? null : keys;
}

function pickerForPending(
  pending: Extract<PendingView, { forYou: true }>,
  view: PlayerView,
  legal: readonly ActionBody[],
  lesson: boolean,
  lookup: CardLookup | null,
): Picker {
  const items = pending.options.map((option): PickerItem => {
    const base: PickerItem = { key: option.key, label: t(option.label) };
    // R1183005: a code option is its code as the engine wrote it, never a sentence to translate.
    if (option.code === true) {
      base.code = true;
      base.label = option.label;
    }
    if (option.defId !== undefined) base.defId = option.defId;
    if (option.face !== undefined) {
      base.face = option.face;
      // R9534000, R5239008: a past id's key says its version; a place's (`offer-N`) says none.
      const past = pastVersionOf(withoutPickPrefix(option.key));
      if (past !== null) base.past = past;
    }
    // B5 E17, E18: a card the view lists nowhere (the opponent's hand, C #11) is drawn from the
    // option itself, Radiant and at its cost where the option says so.
    if (option.radiant === true) base.radiant = true;
    if (option.chinese === true) base.chinese = true;
    if (option.cost !== undefined) base.cost = option.cost;
    // A face-down card's option names its zone too (R821000), but it is a card here, not a zone to group.
    if (option.row !== undefined && option.instanceId === undefined) base.group = zoneGroup(view, option.player, option.row);
    // R514: a `cell` is a zone of either side, so its list groups by side and row, lane by lane.
    if (pending.kind === "cell" && option.player !== undefined && option.row !== undefined && option.lane !== undefined) {
      base.group = rowGroup(sideOf(view, option.player), option.row);
      base.label = lanePlace(option.lane);
    }
    if (option.instanceId !== undefined) {
      const ref = cardRefFor(view, option.instanceId);
      if (ref !== null) {
        base.defId = ref.defId;
        base.radiant = ref.radiant;
        base.cost = ref.cost;
        base.card = ref.card;
      }
      const where = whereOf(view, option.instanceId);
      if (where !== null) base.where = where;
    }
    // The engine prefixes a direction key (`mode:left`), so the arrow comes off the label or the
    // key's tail, never off the whole key: `data-testid="direction-left"` is the M5-T2 contract.
    const arrow = DIRECTIONS.find((d) => option.label === d || option.key === d || option.key.endsWith(`:${d}`));
    if (arrow !== undefined) base.arrow = arrow;
    // #2646, R2646000: a card's Choose one reads each option's words off that card (modeText.ts) when
    // the view names the card asking. The label stays the engine's, which can carry a rolled number, unless
    // it is the option's own key (R10803000), which the card's words name.
    // R10005000: words the view itself carries win, their numbers already filled.
    if (pending.kind === "mode") {
      const selection = selectionForOption(option);
      if (selection.pick === "mode") {
        const words = filledModeText(lookup, pending.sourceDefId, selection.option, pending.sourceRadiant === true);
        if (option.label === selection.option && option.code !== true) base.label = words.label;
        if (words.detail !== undefined) base.detail = words.detail;
      }
      if (option.text !== undefined) base.detail = t(option.text);
      // R831004: an option that names a set (#82 KY's Trial's first Discover) wears the set's mark (R503).
      if (option.defId === undefined && setMarkOf(option.label).kind !== "unknown") base.set = option.label;
    }
    return base;
  });

  const short = pending.options.length <= DISCOVER_OPTION_LIMIT;
  // R1184000: a sequence's Stop is a button under the answers, never one of them.
  const answers = pending.options.filter((option) => option.key !== ANSWER_STOP).length;
  const lanes = pendingLanes(pending);
  // R5718000: a choice whose options are all zones of the board (a `cell` or `zone` prompt, a `mode` over tiles)
  // is a board pick at any count; an option naming no place ("Done") stays a button.
  const zoneKeys = boardZoneKeys(view, pending);
  const tiles = pending.kind === "mode" && zoneKeys !== null;
  const chrome = tiles ? "cell" : pending.kind === "mode" && short && lanes === null ? "discover" : pending.kind;
  // #492: an embiggen price and a short X are cards here too, as on a play (`pickerForNeed`); #2646:
  // so are a few answers (C+ #42) and a quest's rewards (Classic #90), each a choice card.
  const cards =
    pending.kind === "embiggen" ||
    (pending.kind === "x" && pending.options.length <= X_CARD_LIMIT) ||
    (pending.kind === "answer" && answers <= DISCOVER_OPTION_LIMIT) ||
    (pending.kind === "reward" && short);
  // Outside a lesson the mulligan's heading says who goes first, which bears on what to keep, rather
  // than how to answer it. §2.1: Player 1 takes the first turn, and is `active` until then.
  const turnOrder = pending.kind === "mulligan" && !lesson;
  const picker: Picker = {
    chrome,
    ...(cards ? { cards } : {}),
    ...(turnOrder ? { uncounted: true } : {}),
    ...(pending.kind === "mulligan" && lesson ? { worded: true } : {}),
    title: turnOrder
      ? view.active === view.viewer
        ? t("You're going first")
        : t("You're going second")
      : t(pending.kind === "reward" ? pending.prompt.replace(QUEST_COMPLETE_PREFIX, "") : pending.prompt),
    // #2646: a reward's choice card is named for its place, as an answer is, and says the reward.
    items: pending.kind === "reward" && cards ? items.map((item, at) => ({ ...item, label: t("Reward {letter}", { letter: ANSWER_LETTERS[at] ?? String(at + 1) }), detail: item.label })) : items,
    min: pending.min,
    max: pending.max,
    // The mulligan is per-card toggles plus a confirm, whatever its max.
    immediate: pending.kind !== "mulligan" && pending.max <= 1,
    // R9's answer names the cards KEPT, and Hearthstone keeps the whole hand until a card is
    // marked to go back, so a mulligan opens with every card kept.
    ...(pending.kind === "mulligan" ? { initial: items.slice(0, pending.max).map((item) => item.key) } : {}),
    // The picks in the order offered, so the same picks always build the same answer.
    submit: (keys) => ({
      action: answerAction(pending, items.map((item) => item.key).filter((key) => keys.includes(key)), view, legal),
    }),
  };
  // R2646000: the card asking, when the view names it, seeds its options' art, and a Choose one's title
  // names it as a play's does. A reward's title stays the quest (R404).
  if (pending.sourceDefId !== undefined) {
    picker.artSource = pending.sourceDefId;
    if (pending.kind === "mode") picker.sourceDefId = pending.sourceDefId;
  }
  if (pending.kind === "answer" && pending.streak !== undefined) {
    picker.streak = pending.streak;
    picker.sequenceChoice = pending.choiceId;
  }
  if (pending.kind === "pick" && pending.budget !== undefined) {
    picker.budget = { limit: pending.budget, costs: new Map(pending.options.map((option) => [option.key, option.cost ?? 0])) };
  }
  if (lanes !== null) {
    const offered = pending.options.map((option, at) => {
      const selection = selectionForOption(option);
      return { key: option.key, option: selection.pick === "mode" ? selection.option : "", lane: lanes[at] ?? 0 };
    });
    const answers = laneAnswers(offered, pending.sourceDefId, pending.sourceRadiant === true, lookup);
    picker.lanes = answers.lanes;
    picker.boardKeys = answers.boardKeys;
  }
  if (zoneKeys !== null) {
    picker.boardKeys = zoneKeys;
    // #3864, R5718000: a tap on the board answers one zone; a choice of several, or of none, toggles its zones
    // there and sends them with Confirm. No list either way.
    picker.boardOnly = true;
  }
  // R4781000: a several-pick `target` prompt toggles from the board too, through the picker's `pick`.
  // A one-pick one answers at once through `Game`'s handler, so it sets no keys; the list stays in
  // both cases (R3864000 kept target lists).
  if (pending.kind === "target" && !isPlaguePlacementPrompt(pending)) {
    picker.boardKeys = targetBoardKeys(view, pending) ?? undefined;
  }
  return picker;
}

// Route 2: an R81 choice of a play or an activation. Submits a `play` or an `activate`, never an `answer`.

function isDirection(options: readonly string[]): boolean {
  return options.length > 0 && options.every((option) => DIRECTIONS.some((d) => d === option));
}

/**
 * R81 puts a declared `hand` pick (#26 Glowy Jelly Bean) in the play action's `targets`, so it arrives as a
 * `target` need, but §10.6 names `hand` as its own prompt kind. Presentation only: the action is the same `play`.
 */
function isHandPick(need: PlayNeed, view: PlayerView): boolean {
  if (need.kind !== "target") return false;
  const hand = Array.isArray(view.you.hand) ? view.you.hand : [];
  if (hand.length === 0 || need.selections.length === 0) return false;
  return need.selections.every(
    (selection) =>
      selection.pick === "instance" &&
      hand.some((card) => card.instanceId === selection.instanceId),
  );
}

function plagueLabel(view: PlayerView, option: PlagueChoice, nameSource: boolean): string {
  if (option === "none") return t("Pay in mana only");
  const where = nameSource ? whereOf(view, option.from) : null;
  if (where === null) return plagueCounterWord(option.tokens, null);
  return plagueCounterWord(option.tokens, where);
}

function playedRef(interaction: Interaction, view: PlayerView): CardRef | null {
  return isBuilding(interaction) ? cardRefFor(view, interaction.instanceId) : null;
}

function playedFace(played: CardRef): Pick<PickerItem, "defId" | "radiant" | "cost" | "card"> {
  return { defId: played.defId, radiant: played.radiant, cost: played.cost, card: played.card };
}

function pickerForNeed(need: PlayNeed, interaction: Interaction, view: PlayerView, lookup: CardLookup | null): Picker {
  const play = (patch: Partial<PlayBuild>): Submitted => {
    const result = pickInPlay(interaction, patch);
    return result.action === undefined
      ? { interaction: result.interaction }
      : { interaction: result.interaction, action: result.action };
  };
  const common = { min: need.min, max: need.max, immediate: need.max <= 1 };

  switch (need.kind) {
    case "ability": {
      // R1751000: picking an ability when a card has several.
      const played = isBuilding(interaction) ? cardRefFor(view, interaction.instanceId) : null;
      const source = played?.defId ?? undefined;
      const info = played && lookup ? lookup(played.defId, played.radiant) : undefined;
      const activations = played?.card.activations ?? [];
      const actMap = new Map(activations.map((a) => [a.ability, a]));
      return {
        ...common,
        // #2646: a few abilities are choice cards; more keep the plain list.
        chrome: need.abilities.length <= DISCOVER_OPTION_LIMIT ? "discover" : "mode",
        title: t("Choose an ability"),
        ...(source !== undefined ? { sourceDefId: source } : {}),
        ...(played !== null ? { sourceCard: played.card } : {}),
        items: need.abilities.map((abilityId) => {
          const act = actMap.get(abilityId);
          const rawLabel = act?.label ?? abilityId;
          // R5049000: a fused card's words read the numbers of the ingredient that prints them.
          const printedOn = act?.printedOn;
          const printer =
            printedOn === undefined
              ? undefined
              : {
                  def: withMatchDefs(lookup, view.defs)?.(printedOn.defId, printedOn.radiant === true)?.def,
                  radiant: printedOn.radiant === true,
                };
          const label = played === null ? rawLabel : abilityLabel(info, played.card, rawLabel, printer);
          // A choice card says what it does (#2646): how often the ability may still be used.
          const detail = act === undefined ? t("Use this ability.") : usesWords(act.usesLeft);
          // R3291000: it wears the art of the card that prints the ability: a fused ingredient's (a
          // Starship's Weapon), else the activated card's own.
          const art: ChoiceArt | undefined =
            act?.printedOn !== undefined
              ? { defId: act.printedOn.defId, radiant: act.printedOn.radiant === true }
              : played === null
                ? undefined
                : { defId: played.defId, radiant: played.radiant };
          return { key: abilityId, label: t(label), detail, ...(art === undefined ? {} : { art }) };
        }),
        submit: (keys) => (keys[0] === undefined ? {} : play({ ability: keys[0] })),
      };
    }
    case "zone":
      return {
        ...common,
        chrome: "zone",
        boardOnly: true,
        title: t("Choose a zone"),
        items: zonesInBoardOrder(need.zones).map((zone) => ({
          key: zoneKey(zone),
          // R5238002: a zone of the other side (a card that plays on either side, FvH #42) is named as the
          // enemy's, as a declared zone pick is; one naming no player is the viewer's own.
          label:
            zone.player === undefined
              ? zonePlace("you", zone.row, zone.lane)
              : selectionLabel(view, { pick: "zone", player: zone.player, row: zone.row, lane: zone.lane }),
          group: zoneGroup(view, zone.player, zone.row),
        })),
        submit: (keys) => {
          const zone = keys[0] === undefined ? null : parseZoneKey(keys[0]);
          return zone === null ? {} : play({ zone });
        },
      };
    case "x": {
      // #492: a few values are cards, the card being played once per X; more keep the stepper.
      const cards = need.values.length <= X_CARD_LIMIT;
      const played = cards ? playedRef(interaction, view) : null;
      return {
        ...common,
        chrome: "x",
        ...(cards ? { cards } : {}),
        ...(played === null ? {} : { sourceDefId: played.defId }),
        title: t("Choose X"),
        items: need.values.map((value) => {
          const item: PickerItem = { key: String(value), label: formatNumber(value) };
          return played === null ? item : { ...item, ...playedFace(played), caption: `X = ${formatNumber(value)}` };
        }),
        submit: (keys) => (keys[0] === undefined ? {} : play({ x: Number(keys[0]) })),
      };
    }
    case "embiggen": {
      // #492: the two prices are two cards. R1563004: a card of one price has a dearer price only
      // under Mountaintop Garden, which plays it Radiant, so its two cards are the card as it is and
      // the card Radiant.
      const played = playedRef(interaction, view);
      const printed = played === null ? undefined : lookup?.(played.defId, false)?.def?.cost;
      // R5865551: the dearer version is its Mighty one, named by its printed premium; a Heroic card of one
      // printed price (a Tribute or discarded-hand Mighty) is Mighty, not Radiant.
      const mighty = need.mighty === true;
      const radiantOnly = !mighty && (typeof printed === "number" || printed === "X");
      const dearer = mighty ? mightyLabel(printed) : radiantOnly ? t("Radiant") : t("Embiggened");
      return {
        ...common,
        chrome: "embiggen",
        cards: true,
        ...(played === null ? {} : { sourceDefId: played.defId }),
        title: radiantOnly
          ? t("Play it as it is, or Radiant?")
          : mighty
            ? t("Play the normal or the Mighty version?")
            : t("Play the normal or the Embiggened version?"),
        items: need.values.map((value) => {
          const label = value ? dearer : t("Normal");
          const item: PickerItem = { key: String(value), label };
          const price: EmbiggenPrice = value ? "embiggen" : "normal";
          if (played === null) return item;
          const face = playedFace(played);
          return { ...item, ...face, ...(radiantOnly && value ? { radiant: true } : {}), caption: label, price };
        }),
        submit: (keys) => (keys[0] === undefined ? {} : play({ embiggen: keys[0] === "true" })),
      };
    }
    case "tribute":
      return {
        ...common,
        chrome: "tribute",
        title: t("Choose Tributes"),
        items: need.instanceIds.map((id) => itemForInstance(view, id, id)),
        submit: (keys) => play({ tributes: [...keys] }),
      };
    case "equip": {
      // R1086: one zone with both a plain and an Equip play asks which: two choice cards (#2646), each
      // saying what it does in its keyword's words (the glossary, jackioh-shared).
      const cards = need.values.length <= DISCOVER_OPTION_LIMIT;
      const played = playedRef(interaction, view);
      return {
        ...common,
        chrome: "mode",
        ...(cards ? { cards } : {}),
        ...(played === null ? {} : { artSource: played.defId }),
        title: t("Equip or Stack?"),
        items: need.values.map((value) => ({
          key: String(value),
          label: value ? t("Equip") : t("Stack"),
          ...(cards ? { detail: value ? t("Fuse it into the Unit in this zone.") : t("Play it on top of the Unit in this zone.") } : {}),
        })),
        submit: (keys) => (keys[0] === undefined ? {} : play({ equip: keys[0] === "true" })),
      };
    }
    case "target": {
      const byKey = new Map(need.selections.map((selection) => [selectionKey(selection), selection]));
      // R81: a declared `target` pick whose selections are all hand cards is rendered with the hand
      // chrome, so the player sees the pick where the cards are; e2e spec 02 asserts it.
      const inHand = isHandPick(need, view);
      // #3864, R5718000: a pick of zones alone, of one or several (IA #125's Radiant two), is made on the board,
      // each click narrowing the play (`narrowByTarget`) until one remains. Cards and heroes keep their list.
      const zonesOnly =
        !inHand && need.min >= 1 && need.selections.length > 0 && need.selections.every((s) => s.pick === "zone");
      return {
        ...common,
        ...(zonesOnly ? { boardOnly: true as const } : {}),
        chrome: inHand ? "hand" : "target",
        title: inHand ? t("Choose a card in your hand") : t("Choose a target"),
        items: need.selections.map((selection) => {
          const key = selectionKey(selection);
          const label = selectionLabel(view, selection);
          if (selection.pick !== "instance") return { key, label };
          const ref = cardRefFor(view, selection.instanceId);
          const where = whereOf(view, selection.instanceId);
          const item: PickerItem =
            ref === null
              ? { key, label }
              : { key, label, defId: ref.defId, radiant: ref.radiant, cost: ref.cost, card: ref.card };
          if (where !== null) item.where = where;
          return item;
        }),
        submit: (keys) => {
          const targets = keys.flatMap((key) => {
            const selection = byKey.get(key);
            return selection === undefined ? [] : [selection];
          });
          return play({ targets });
        },
      };
    }
    case "plague": {
      // B5 E11, E19 (Classic #74): how much of the price Plague Counters pay, one option per way the
      // engine listed; the rest is mana. Several paying cards are told apart by where they stand.
      const sources = new Set(need.options.flatMap((option) => (option === "none" ? [] : [option.from])));
      const byKey = new Map(need.options.map((option) => [plagueKey(option), option]));
      // #2646: a few ways to pay are choice cards; more keep the row of chips.
      const cards = need.options.length <= DISCOVER_OPTION_LIMIT;
      const played = playedRef(interaction, view);
      return {
        ...common,
        chrome: "number",
        ...(cards ? { cards } : { variant: "plague" as const }),
        ...(played === null ? {} : { artSource: played.defId }),
        title: t("Pay with Plague Counters?"),
        items: need.options.map((option) => ({
          key: plagueKey(option),
          label: plagueLabel(view, option, sources.size > 1),
          ...(cards
            ? { detail: option === "none" ? t("The whole price is paid in mana.") : t("The counters pay that much of the price; mana pays the rest.") }
            : {}),
        })),
        submit: (keys) => {
          const choice: PlagueChoice | undefined = keys[0] === undefined ? undefined : byKey.get(keys[0]);
          return choice === undefined ? {} : play({ plague: choice });
        },
      };
    }
    case "faceDown": {
      // ME-ALTPLAY (R1040, R1044): how the card is played — face-up, or set as a Trap. R783004: a
      // Cloaked set has no timing; it reveals when its controller uses its Activate: Reveal.
      const labels: Record<FaceDownChoice, string> = {
        up: t("Play it face-up"),
        endOfThisTurn: t("Set face-down: reveal at the end of this turn"),
        startOfNextTurn: t("Set face-down: reveal at the start of your next turn"),
        endOfNextTurn: t("Set face-down: reveal at the end of your next turn"),
        cloaked: t("Set face-down: reveal it with its Activate"),
        // R10232002: Certified Throwcon's offer.
        replaced: t("Set it as a Scout Trap"),
      };
      // #2646: a few ways are choice cards, each named for how the card lies and saying when it
      // reveals; more keep the plain list of sentences.
      const names: Record<FaceDownChoice, string> = {
        up: t("Face-up"),
        endOfThisTurn: t("Face-down"),
        startOfNextTurn: t("Face-down"),
        endOfNextTurn: t("Face-down"),
        cloaked: t("Cloaked"),
        replaced: t("Scout Trap"),
      };
      const cards = need.options.length <= DISCOVER_OPTION_LIMIT;
      const played = playedRef(interaction, view);
      return {
        ...common,
        chrome: "mode",
        ...(cards ? { cards } : {}),
        ...(played === null ? {} : { artSource: played.defId }),
        title: t("Play it how?"),
        items: need.options.map((option) => (cards ? { key: option, label: names[option], detail: labels[option] } : { key: option, label: labels[option] })),
        submit: (keys) => {
          const choice: FaceDownChoice | undefined =
            keys[0] === undefined ? undefined : (keys[0] as FaceDownChoice);
          return choice === undefined || !Object.hasOwn(labels, choice) ? {} : play({ faceDown: choice });
        },
      };
    }
    case "place": {
      // R10742011: a Two-Man card played over a card that acts: on top of it, or beside it.
      const names: Record<PlaceChoice, string> = { stack: t("Stack"), left: t("Place on the left"), right: t("Place on the right") };
      const details: Record<PlaceChoice, string> = {
        stack: t("It covers the card there."),
        left: t("In front of the card there. Both act."),
        right: t("Behind the card there. Both act."),
      };
      const played = playedRef(interaction, view);
      return {
        ...common,
        chrome: "mode",
        cards: true,
        ...(played === null ? {} : { artSource: played.defId }),
        title: t("Stack it, or place it on the left or right?"),
        items: need.options.map((option) => ({ key: option, label: names[option], detail: details[option] })),
        submit: (keys) => {
          const choice = need.options.find((option) => option === keys[0]);
          return choice === undefined ? {} : play({ place: choice });
        },
      };
    }
    case "mode": {
      // The card being played (or activated, R384) is the one asking; its options read as that
      // card's words, on the face and with the live declared numbers it is played with.
      const played = isBuilding(interaction) ? cardRefFor(view, interaction.instanceId) : null;
      const source = played?.defId ?? undefined;
      const radiant = played?.radiant === true;
      // B5 E18, R81: C #18's number travels in the play's modes, every option a whole number.
      const numbers = need.options.length > 0 && need.options.every((option) => NUMBER_OPTION.test(option));
      const lanePick = needLaneOptions(need) !== null;
      const discover = !lanePick && !numbers && !isDirection(need.options) && need.options.length <= DISCOVER_OPTION_LIMIT;
      // R7203050: the board each choice leaves, from the engine; a number that names one is listed with it.
      const boards = new Map((played?.card.modePreview ?? []).map((entry) => [modesKey(entry.modes), t(entry.board)]));
      const picker: Picker = {
        ...common,
        chrome: numbers && boards.size === 0 ? "number" : isDirection(need.options) ? "direction" : discover ? "discover" : "mode",
        title: numbers ? t("Choose a number") : isDirection(need.options) ? t("Choose a direction") : t("Choose one"),
        items: need.options.map((option): PickerItem => {
          const arrow = DIRECTIONS.find((d) => d === option);
          if (arrow !== undefined) return { key: option, label: t(option), arrow };
          const text = filledModeText(lookup, source, option, radiant, played?.card);
          // R8688001: a mode that stands for a card (Superscout 2000's Scout Mine) is drawn as that card.
          const card = played?.card.modeCards?.[option];
          if (card !== undefined) return { key: option, label: text.label, defId: card.defId, ...(card.radiant ? { radiant: true } : {}) };
          const detail = boards.get(modesKey([option])) ?? text.detail;
          return detail === undefined ? { key: option, label: text.label } : { key: option, label: text.label, detail };
        }),
        submit: (keys) => play({ modes: [...keys] }),
      };
      if (boards.size > 0) picker.boards = boards;
      if (source !== undefined) picker.sourceDefId = source;
      if (played !== null) picker.sourceCard = played.card;
      if (lanePick) {
        const answers = laneAnswers(
          need.options.map((option) => ({ key: option, option, lane: laneOf(option) ?? 0 })),
          source,
          radiant,
          lookup,
          played?.card,
        );
        picker.lanes = answers.lanes;
        picker.boardKeys = answers.boardKeys;
      }
      return picker;
    }
  }
}

/** R7203050: a set of modes as one key in any order, as a play's modes are matched (`containsAll`). */
function modesKey(modes: readonly string[]): string {
  return [...modes].sort().join("\n");
}

// The modal.

/** R247: a Discover option that is a number rather than a card (#82 KY's Trial). */
const NUMBER_OPTION = /^\d+$/;

/**
 * The whole number an option is, in ASCII digits, or null when it is none: its label when that is plain
 * digits, or its key when its label is that key in the reader's digits (the X chips, #7002).
 */
function numberOf(item: Pick<PickerItem, "key" | "label">): string | null {
  if (NUMBER_OPTION.test(item.label)) return item.label;
  return NUMBER_OPTION.test(item.key) && item.label === formatNumber(Number(item.key)) ? item.key : null;
}

/** #492: the gem of an embiggened option whose price nothing vouches for (`pricedFace`). */
const UNKNOWN_PRICE = "?";

/**
 * #492: the embiggened form is at the view's `embiggenCost`, which the engine reads with the function it
 * charges that play by. Without it (a card not in its owner's hand) fall back to the price beside the face's
 * gem (`FaceCost.alt`, cards/model.ts), else "?": the client never works out an embiggen price (CLAUDE.md rule 7).
 */
function pricedFace(face: FaceModel, price: EmbiggenPrice, card: CardView | undefined, def: CardDef | undefined): FaceModel {
  if (price === "normal") return { ...face, cost: { ...face.cost, alt: null } };
  const live = card?.embiggenCost;
  if (live === undefined) {
    const text = face.cost.alt ?? UNKNOWN_PRICE;
    return { ...face, cost: { text, value: text, tone: "base", alt: null } };
  }
  const printed = typeof def?.cost === "object" ? def.cost.embiggen : live;
  const tone = live < printed ? "down" : live > printed ? "up" : "base";
  return { ...face, cost: { text: String(live), value: String(live), tone, alt: null } };
}

/** What an embiggen option pays, in R432's words: "Pay (4)", or "Pay the Embiggened cost" when nothing vouches for it (R1175000). */
function priceLine(face: FaceModel): string {
  return face.cost.text === UNKNOWN_PRICE ? t("Pay the Embiggened cost") : t("Pay ({cost})", { cost: face.cost.text });
}

/** R1563006: the seconds a question sequence has left, ticking; at 0 its host answers Stop. It reads through the prompt clock's shape. */
function SequenceCountdown(props: { choiceId: string; streak: number }) {
  useLocale();
  const left = useSequenceSecondsLeft(props.choiceId, props.streak);
  if (left === null) return null;
  return (
    <p className="prompt-clock" data-testid="prompt-sequence-clock" data-seconds={left} role="timer" aria-label={t("Time left")}>
      <PromptClockWords seconds={left} />
    </p>
  );
}

function isFlagged(item: PickerItem): boolean {
  return item.chinese === true || item.card?.chinese === true;
}

/** A card option's name in the reader's language, or in Chinese for a Chinese card (R1301). */
function nameOf(defId: string, info: { name: string; def?: CardDef }, flagged: boolean, past?: string): string {
  return drawnName(flagged, defId, info.name, info.def, past);
}

// A number option is a card back (R247), a code option its code (R1183005), and any other option that
// names no card a `ChoiceOption` (#2646).
function CardOption(props: {
  item: PickerItem;
  pressed: boolean;
  /** A mulligan's options say what Confirm will do to each card. */
  verdicts?: boolean;
  /** The option's delivered art is first paint (a mulligan's opening hand): it loads at high priority, as the hand's cards do. */
  firstPaint?: boolean;
  /** R1655000: the option is the viewer's own card (a mulligan's, on a board that wears cosmetics): it wears its picks. */
  own?: boolean;
  /** R515: the card would take a pick past its budget, so it is greyed and cannot be added. */
  over?: boolean;
  /** R515: the last press on it was refused for the budget, so while it is over, its face says why. */
  refused?: boolean;
  /** R2211000: a replay's option: greyed, and a click picks nothing. */
  readOnly?: boolean;
  onPick: () => void;
}) {
  // A language change rebuilds the face, as CardFace's labels redraw (R711000).
  const locale = useLocale();
  const info = useOptionCardInfo(props.item.defId ?? "", props.item.radiant === true, props.item.face, props.item.past);
  const fieldPower = useFieldPower(props.item.card?.instanceId);
  const copied = useCopiedDef(props.item.card);
  // faceModel reads the reader's language itself (R711000), so the face gets the raw flag.
  const flagged = isFlagged(props.item);
  const { defId, card, price, past } = props.item;
  const name = props.item.defId === undefined ? props.item.label : nameOf(props.item.defId, info, flagged, past);
  const radiant = props.item.radiant === true;
  const cost = props.item.cost;
  // #4511: the face (with its embiggen price) memoized on exactly the inputs it takes, as
  // `useLiveFace` does: a board re-render that leaves the options unchanged builds no face.
  // `info` is a fresh object per render; it keeps one identity while its `def`/`name` do not change,
  // so an unchanged option never crosses again.
  const kept = useKept(info, sameFaceInfo);
  const face = useMemo(() => {
    const drawn =
      defId === undefined
        ? null
        : card !== undefined
          ? liveFace(
              kept,
              card,
              {
                ...(fieldPower === undefined ? {} : { fieldPower }),
                ...(copied === undefined ? {} : { copied }),
              },
              locale,
            )
          : faceModelIn(
              {
                defId,
                def: kept.def,
                name: kept.name,
                radiant,
                chinese: flagged,
                ...(cost === undefined ? {} : { liveCost: cost }),
                inPlay: past === undefined ? {} : { past },
              },
              locale,
            );
    return drawn === null || price === undefined ? drawn : pricedFace(drawn, price, card, kept.def);
  }, [kept, card, fieldPower, copied, radiant, cost, flagged, price, defId, past, locale]);
  const caption = face === null ? undefined : props.item.caption;
  const pays = face === null || props.item.price === undefined ? undefined : priceLine(face);
  // R247: a number names no card here, so it is drawn on a card back and nothing opens it.
  const number = face === null ? numberOf(props.item) : null;
  const code = face === null && props.item.code === true ? props.item.label : null;
  const testId = `prompt-option-${props.item.key}`;
  // Lines of code is a hidden stat in matches.
  const inspect = useInspectTrigger(face === null ? null : { key: testId, face }, { prefer: "above", showLoc: false });
  const verdict = props.verdicts === true ? (props.pressed ? "keep" : "redraw") : undefined;
  // The name, then the cost the gem shows, so a screen reader hears what a sighted player reads, in
  // R432's words ("costs (3)").
  const faceLabel = t("{name}, costs ({cost})", { name, cost: face?.cost.text ?? "" });
  const named =
    face === null ? (number === null ? undefined : t("Number {n}", { n: formatNumber(Number(number)) })) : caption === undefined ? faceLabel : joined([caption, faceLabel], ": ");
  // R515: OVER_BUDGET's words in lower case after the name.
  const label = props.over === true && named !== undefined ? t("{name}, over the budget", { name: named }) : named;
  return (
    <>
      <button
        type="button"
        className={number !== null ? "prompt-card prompt-card--number" : code !== null ? "prompt-card prompt-card--code" : "prompt-card"}
        data-testid={testId}
        data-verdict={verdict}
        data-number={number ?? undefined}
        data-code={code === null ? undefined : "true"}
        data-price={face === null ? undefined : props.item.price}
        data-over-budget={props.over === true ? "true" : undefined}
        data-flagged-name={flagged && defId !== undefined ? name : undefined}
        aria-pressed={props.pressed}
        aria-disabled={props.over === true || props.readOnly === true ? "true" : undefined}
        aria-label={label}
        title={props.over === true ? t(OVER_BUDGET) : undefined}
        onClick={props.onPick}
        {...inspect.handlers}
      >
        {number !== null ? (
          <span className="cf-option prompt-number">
            <CardBack />
            <span className="prompt-number-value" aria-hidden="true">
              {formatNumber(Number(number))}
            </span>
          </span>
        ) : code !== null ? (
          <pre className="prompt-code">
            <code>{code}</code>
          </pre>
        ) : face === null ? null : (
          <span className="cf-option">
            <CardFace
              face={face}
              layout="full"
              worn={props.own === true}
              eagerArt
              fetchPriority={props.firstPaint === true ? "high" : undefined}
            />
          </span>
        )}
        {caption === undefined ? null : (
          <span className="prompt-card-caption">
            <span className="prompt-card-caption-label">{caption}</span>
            {pays === undefined ? null : <span className="prompt-card-caption-detail">{pays}</span>}
          </span>
        )}
        {verdict === undefined ? null : (
          <span className="prompt-card-verdict" aria-hidden="true">
            {verdict === "keep" ? t("Keep") : t("Redraw")}
          </span>
        )}
        {props.over === true && props.refused === true ? (
          // The label already ends in these words, so a reader is not told twice.
          <span ref={showRefusal} className="prompt-card-over" data-testid={`prompt-over-budget-${props.item.key}`} aria-hidden="true">
            {t(OVER_BUDGET)}
          </span>
        ) : null}
      </button>
      <OwnCopy own={props.own === true}>{inspect.overlay}</OwnCopy>
    </>
  );
}

/**
 * #2646: an option that names no card, in a short choice: a choice card (ChoiceCard.tsx), which is not
 * a card, so it opens no inspect overlay or long-press sheet. Read out as its label and what it does.
 */
function ChoiceOption(props: { item: PickerItem; seed: string; pressed: boolean; readOnly?: boolean; onPick: () => void }) {
  const { item } = props;
  const detail = item.detail === undefined || item.detail === "" ? undefined : item.detail;
  return (
    <button
      type="button"
      className="prompt-card prompt-card--choice"
      data-testid={`prompt-option-${item.key}`}
      data-letter={item.letter}
      data-set={item.set}
      aria-pressed={props.pressed}
      aria-disabled={props.readOnly === true ? "true" : undefined}
      aria-label={detail === undefined ? item.label : `${item.label}: ${detail}`}
      onClick={props.onPick}
    >
      <ChoiceCard
        seed={props.seed}
        label={item.label}
        {...(detail === undefined ? {} : { detail })}
        {...(item.set === undefined ? {} : { set: item.set })}
        {...(item.art === undefined ? {} : { art: item.art })}
        eagerArt
      />
    </button>
  );
}

function ListOption(props: { item: PickerItem; pressed: boolean; readOnly?: boolean; onPick: () => void }) {
  const info = useOptionCardInfo(props.item.defId ?? "", props.item.radiant === true, props.item.face, props.item.past);
  const flagged = isFlagged(props.item);
  const name = props.item.defId === undefined ? null : nameOf(props.item.defId, info, flagged, props.item.past);
  const flaggedName = flagged ? name : null;
  return (
    <li>
      <button
        type="button"
        data-testid={`prompt-option-${props.item.key}`}
        data-flagged-name={flaggedName ?? undefined}
        aria-pressed={props.pressed}
        aria-disabled={props.readOnly === true ? "true" : undefined}
        onClick={props.onPick}
      >
        <FlaggedName text={name === null ? props.item.label : `${name} — ${props.item.where ?? props.item.label}`} name={flaggedName} />
      </button>
    </li>
  );
}

function PlainOption(props: { item: PickerItem; pressed: boolean; readOnly?: boolean; onPick: () => void }) {
  return (
    <button
      type="button"
      className={props.item.detail === undefined ? undefined : "prompt-mode"}
      data-testid={`prompt-option-${props.item.key}`}
      aria-pressed={props.pressed}
      aria-disabled={props.readOnly === true ? "true" : undefined}
      onClick={props.onPick}
    >
      {props.item.detail === undefined ? (
        props.item.label
      ) : (
        <>
          <span className="prompt-mode-label">{props.item.label}</span>
          <span className="prompt-mode-detail">{props.item.detail}</span>
        </>
      )}
    </button>
  );
}

/**
 * Arrow keys walk a grid of option buttons `columns` wide, the options within the element that
 * listens; Enter or Space presses the focused one. A key pressed off the options is left alone.
 */
function arrowFocus(columns: number) {
  const steps: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -columns, ArrowDown: columns };
  return (event: ReactKeyboardEvent<HTMLElement>): void => {
    const step = steps[event.key];
    if (step === undefined) return;
    const buttons = [...event.currentTarget.querySelectorAll<HTMLElement>('button[data-testid^="prompt-option-"]')];
    const at = event.target instanceof HTMLElement ? buttons.indexOf(event.target) : -1;
    if (at < 0) return;
    event.preventDefault();
    buttons[at + step]?.focus();
  };
}

/**
 * R2646000: `title` without the asking card's name, which some engine prompts open with ("Pickle: choose one"),
 * so it is said once. A Chinese prompt writes its colon full-width and with no space.
 */
function askOf(title: string, name: string): string {
  const colon = [": ", "："].find((mark) => title.startsWith(name + mark));
  return colon === undefined ? title : title.slice(name.length + colon.length);
}

function PickerTitle(props: { title: string; sourceDefId: string | undefined; sourceCard: CardView | undefined }) {
  const info = useCardInfo(props.sourceDefId ?? "", props.sourceCard?.radiant === true);
  // #8678: the asking card's face memoized on what it draws, as the options are (#4511): typing in
  // the picker re-renders the title too, and an unchanged card builds no face. `null` stays no
  // source card (a list's title has no face), never the placeholder a null card draws.
  const face = useLiveFace(info, props.sourceCard ?? null);
  const shown = props.sourceCard === undefined ? null : face;
  const inspect = useInspectTrigger(shown === null ? null : { key: `prompt-source:${shown.defId}`, face: shown }, { prefer: "above", showLoc: false });
  if (props.sourceDefId === undefined) return <p className="prompt-title">{props.title}</p>;
  // R711000: the asking card's name as a reader of Chinese reads it.
  const name = nameOf(props.sourceDefId, info, false);
  const ask = askOf(props.title, name);
  return (
    <p className="prompt-title">
      {shown === null ? (
        <span className="prompt-title-source">{name}</span>
      ) : (
        <span className="prompt-title-source prompt-title-source--inspect" data-testid="prompt-title-source" {...inspect.handlers}>
          {name}
        </span>
      )}
      <span className="prompt-title-ask">{ask}</span>
      {inspect.overlay}
    </p>
  );
}

/**
 * #2738: a bare card picker's accessible name, the words its title would have shown: the asking
 * card's name before the ask, once (R2646000), and a reward's "Quest complete!" before its quest (R404).
 */
function useAskLabel(picker: Picker): string {
  const info = useCardInfo(picker.sourceDefId ?? "", picker.sourceCard?.radiant === true);
  if (picker.chrome === "reward") return `${t(QUEST_COMPLETE)} ${picker.title}`;
  if (picker.sourceDefId === undefined) return picker.title;
  const name = nameOf(picker.sourceDefId, info, false);
  return askOf(picker.title, name) === picker.title ? `${name}: ${picker.title}` : picker.title;
}

/**
 * A board pick's hint. A choice of one board zone (#3864) is this hint and Cancel at any width. On an upright
 * phone with drag to play on, a play's target and Tribute picks also fold to a bar with no options
 * (prompt.css): the answers glow on the board and are tapped there, and this says so.
 */
const BOARD_HINTS: Partial<Record<PromptKind, string>> = {
  zone: "Tap a highlighted zone on the board.",
  target: "Tap a highlighted target on the board.",
  tribute: "Tap a highlighted Unit on the board.",
};

function BoardHint(props: { chrome: PromptKind; lane?: boolean }) {
  // #2757: a lane pick says so, its lanes being lit by oblongs and not by the green of a zone pick.
  if (props.lane === true) return <p className="prompt-board-hint">{t("Tap a highlighted lane.")}</p>;
  const hint = BOARD_HINTS[props.chrome];
  return hint === undefined ? null : <p className="prompt-board-hint">{t(hint)}</p>;
}

/**
 * R689, R821000: "Place N Plague Counters" names one of every permanent on the field, so a list covered the
 * board. The pick is a click on the highlighted card or zone (`answerPlaguePlacement`, Game.tsx), so the
 * panel is only the question: no Confirm, and no Cancel (an engine prompt must be answered).
 */
function BoardOnlyPrompt(props: {
  pending: Extract<PendingView, { forYou: true }>;
  boardTestids: readonly string[];
  animating: string | undefined;
  promptEndsAt: number | null | undefined;
}) {
  const title = t(props.pending.prompt);
  return (
    <div className="prompt-scrim" data-testid="prompt-scrim">
      <div
        className="prompt prompt-target"
        data-testid="prompt-modal"
        data-prompt-kind="target"
        data-prompt-source="engine"
        data-board-only="true"
        data-animating={props.animating}
        data-board-testids={props.boardTestids.join(" ")}
        role="dialog"
        aria-modal="true"
        aria-label={title}
      >
        <PromptCountdown endsAt={props.promptEndsAt} />
        <p className="prompt-title">{title}</p>
        <p className="prompt-board-note">{t("Tap a highlighted target on the board.")}</p>
      </div>
    </div>
  );
}

function CardChoice(props: {
  picker: Picker;
  /** The row's name, when it is a group of its own (the answers). */
  label?: string;
  spent: number;
  pressed: (key: string) => boolean;
  fits: (key: string) => boolean;
  /** R515: the option whose refused press is still showing its reason. */
  refused?: string | undefined;
  pick: (key: string) => void;
  readOnly: boolean;
  /** R2739001: the option under the pointer or the focus, by its place among the cards, or null when none is. */
  onHover?: (index: number | null) => void;
}) {
  const { picker } = props;
  const budget = picker.budget;
  // R1655000: a mulligan's options are the viewer's own hand.
  const wearer = useWearerSeat();
  const own = picker.chrome === "mulligan" && wearer !== null;
  // R247: a Discover of numbers offers no card, and each is drawn on a card back. A Choose one whose
  // options are numbers with words of their own (#51's cost brackets) is choice cards instead.
  const numbers = picker.items.every((item) => item.defId === undefined && item.detail === undefined && numberOf(item) !== null);
  const artSource = picker.artSource ?? picker.sourceDefId;
  /**
   * R2739001: an option's index is its place among the cards drawn, which is its place in the prompt's
   * options as the engine counts them for the other seat (R2739000): an answer's Stop, a button after
   * them, is no card on either side.
   */
  const hoverAt = (target: EventTarget): void => {
    const option = target instanceof Element ? target.closest('[data-testid^="prompt-option-"]') : null;
    const key = option?.getAttribute("data-testid")?.slice("prompt-option-".length);
    const at = key === undefined ? -1 : picker.items.findIndex((item) => item.key === key);
    props.onHover?.(at < 0 ? null : at);
  };
  return (
    <>
      {budget === undefined ? null : (
        <p className="prompt-budget" data-testid="prompt-budget" role="status">
          {budgetWord(props.spent, budget.limit)}
        </p>
      )}
      <div
        className="prompt-cards"
        data-testid="prompt-cards"
        data-choice={picker.chrome}
        data-per-row={cardsPerRow(picker.items.length)}
        {...(props.label === undefined ? {} : { role: "group", "aria-label": props.label })}
        onPointerOver={(event) => hoverAt(event.target)}
        onPointerLeave={() => props.onHover?.(null)}
        onFocus={(event) => hoverAt(event.target)}
        onBlur={(event) => {
          const next = event.relatedTarget;
          if (!(next instanceof Node && event.currentTarget.contains(next))) props.onHover?.(null);
        }}
      >
        {picker.items.map((item) =>
          item.defId !== undefined || item.code === true || numbers ? (
            <CardOption
              key={item.key}
              item={item}
              pressed={props.pressed(item.key)}
              verdicts={picker.chrome === "mulligan"}
              firstPaint={picker.chrome === "mulligan"}
              own={own}
              over={!props.pressed(item.key) && !props.fits(item.key)}
              refused={props.refused === item.key}
              readOnly={props.readOnly}
              onPick={() => props.pick(item.key)}
            />
          ) : (
            <ChoiceOption
              key={item.key}
              item={item}
              seed={choiceSeed(artSource, picker.chrome, item.key)}
              pressed={props.pressed(item.key)}
              readOnly={props.readOnly}
              onPick={() => props.pick(item.key)}
            />
          ),
        )}
      </div>
    </>
  );
}

/** #3633: the attribute an open cell pick sets on its game (prompt.css). */
export const PROMPT_CELL_MARK = "data-prompt-cell";

export function PromptModal(props: {
  picker: Picker;
  /** The view the picker was built from: a refused press's line (R515) goes with the next one. */
  view: PlayerView;
  /** Which route opened it: an engine prompt (`view.pending`) or a play still being built (R81). */
  source: "engine" | "play";
  /** When the clock the open prompt is under (R79) runs out, on this tab's monotonic clock: its dialog's countdown. */
  promptEndsAt?: number | null;
  /** A line under the count: the mulligan's word on whether the opponent has answered (R265). */
  status?: ReactNode;
  boardTestids: readonly string[];
  onAction: (body: ActionBody) => void;
  onInteraction?: (next: Interaction) => void;
  /**
   * R4781000: where a several-pick `target` picker's toggle is registered for board clicks.
   * Forwarded from `PromptProps` on the engine branch alone.
   */
  boardPickRef?: { current: ((key: string) => void) | null };
  onCancel?: () => void;
  animating?: string;
  /** R2211000: a replay's picker: folded as it opens, its options greyed, and nothing it draws sends. */
  readOnly?: boolean;
  /** R3727003: false where the sequence's 60-second countdown is not drawn (a daily game's); absent, drawn. */
  sequenceClock?: boolean;
  /** R2739001: where an engine card picker sends the option under the pointer or the focus; absent, it sends nothing. */
  onHover?: ((index: number | null) => void) | undefined;
}) {
  useLocale();
  const { picker } = props;
  const readOnly = props.readOnly === true;
  const sequenceClock = props.sequenceClock !== false;
  // R2739001: one send per change, and null when the picker folds or closes.
  const hover = useChoiceHoverEmitter(props.onHover);
  const [selected, setSelected] = useState<readonly string[]>(() => picker.initial ?? []);
  /**
   * What is typed in the X field, apart from what is chosen: a cleared field, or a number the engine did not
   * offer, stages nothing. `null`: nothing typed since the last stepper press, so the field follows the stepper.
   */
  const [typedX, setTypedX] = useState<string | null>(null);
  // R515: what the picks cost together, and whether they fit the budget (a hint; the engine rules).
  const spent = (keys: readonly string[]): number => keys.reduce((sum, key) => sum + (picker.budget?.costs.get(key) ?? 0), 0);
  const fits = (keys: readonly string[]): boolean => picker.budget === undefined || spent(keys) <= picker.budget.limit;
  const inRange = selected.length >= picker.min && selected.length <= picker.max && fits(selected);
  // R515: the last press the budget refused, with the view and picks it was refused against: its line is
  // drawn only while both are current.
  const [refusal, setRefusal] = useState<{ key: string; view: PlayerView; picks: readonly string[] } | null>(null);
  const refused = refusal !== null && refusal.view === props.view && refusal.picks === selected ? refusal.key : undefined;
  // The last out-of-range tap on Confirm/Ready, with the view and picks it was tapped against: its
  // line is drawn only while both are still current, as R515's refusal line is above.
  const [countTap, setCountTap] = useState<{ view: PlayerView; picks: readonly string[] } | null>(null);
  const tappedCount = countTap !== null && countTap.view === props.view && countTap.picks === selected;
  const panel = useRef<HTMLDivElement>(null);
  // #3633: an open cell pick marks its game, where prompt.css crosses the zones it offers. It read
  // `.game:has([data-prompt-kind="cell"])`, and a `:has()` on the game made every change under it
  // restyle the board.
  useLayoutEffect(() => {
    const game = picker.chrome === "cell" ? (panel.current?.closest(".game") ?? null) : null;
    if (game === null) return undefined;
    game.setAttribute(PROMPT_CELL_MARK, "true");
    return () => game.removeAttribute(PROMPT_CELL_MARK);
  }, [picker.chrome]);
  /**
   * #1204: the card picker folded to a bar so the board shows. Never sent; `selected` outlasts it.
   * R2211000: a read-only one opens folded.
   */
  const [folded, setFolded] = useState(readOnly);
  // R2739001: a folded picker shows no card, so none is hovered.
  useEffect(() => {
    if (folded) hover(null);
  }, [folded, hover]);
  /**
   * #2738: a live card picker is its cards alone, as Hearthstone draws a Discover: no panel (prompt.css
   * keys on `data-bare`), no title, count or quest banner. Folded (#1204) it is the bar under its title;
   * a replay's (R2211000) and a lesson's mulligan (`worded`) keep every word. An answer keeps its
   * problem, which R420 shows and its cards do not.
   */
  const bare = isCardLayout(picker) && !folded && !readOnly && picker.worded !== true;
  /** One tap answers: no Confirm. A pick that may answer with nothing (`min` 0) keeps Confirm for that. */
  const oneTap = isCardLayout(picker) && picker.immediate && picker.min >= 1;
  // The mulligan (R268) and a sequence's question (R1563006) show their own countdowns.
  const promptCountdown =
    props.source === "engine" &&
    !readOnly &&
    picker.chrome !== "mulligan" &&
    !(sequenceClock && picker.streak !== undefined && picker.sequenceChoice !== undefined) ? (
      <PromptCountdown endsAt={props.promptEndsAt} />
    ) : null;
  const askLabel = useAskLabel(picker);
  /** The count line's id, so the shared submit's `aria-describedby` names the words it surfaces. */
  const countId = useId();
  /** The words both count lines already render; the shared submit surfaces this same string out of range. */
  const countText = t("Choose {range}: {count} chosen", {
    range: pickRange(picker.min, picker.max),
    count: formatNumber(selected.length),
  });

  function send(keys: readonly string[]): void {
    if (readOnly) return;
    setRefusal(null);
    setCountTap(null);
    const out = picker.submit(keys);
    if (out.interaction !== undefined) props.onInteraction?.(out.interaction);
    if (out.action !== undefined) props.onAction(out.action);
  }

  /** Records an out-of-range tap on Confirm/Ready for its line; sends nothing. */
  function tapOutOfRange(): void {
    setCountTap({ view: props.view, picks: selected });
  }

  /** Stages a value without sending it: the X stepper's − and +. */
  function stage(key: string): void {
    if (readOnly) return;
    setSelected([key]);
  }

  function pick(key: string): void {
    if (readOnly) return;
    if (!selected.includes(key) && !fits([...selected, key])) {
      setRefusal({ key, view: props.view, picks: selected });
      return;
    }
    setRefusal(null);
    setCountTap(null);
    if (picker.immediate) {
      send([key]);
      return;
    }
    setSelected((prev) => {
      if (prev.includes(key)) return prev.filter((k) => k !== key);
      if (prev.length >= picker.max) return prev;
      return [...prev, key];
    });
  }

  const pressed = (key: string): boolean => selected.includes(key);
  // R7203050: the board the choices made so far would leave, where the engine names one for them.
  const leaves = selected.length === 0 ? undefined : picker.boards?.get(modesKey(selected));
  // #10063: whether the dialog also lights the board. No picker sets both today (`pickerForNeed`'s
  // `mode` case alone sets `boards`, never on a `target`/`cell` chrome), but one line says both when a
  // future one does, so the dialog is never read twice.
  const boardLit = (picker.chrome === "target" || picker.chrome === "cell") && props.boardTestids.length > 0;

  const live = useRef({ pick, keys: picker.boardKeys, lanes: picker.lanes, boardOnly: picker.boardOnly === true, lit: props.boardTestids });
  useLayoutEffect(() => {
    live.current = { pick, keys: picker.boardKeys, lanes: picker.lanes, boardOnly: picker.boardOnly === true, lit: props.boardTestids };
  });
  useEffect(() => {
    if (readOnly || !FOCUS_ON_OPEN.has(picker.chrome)) return;
    // R7363003: only a play begun from the keyboard; a tap or a drag keeps its focus.
    if (picker.chrome === "zone" && !lastInputWasKey()) return;
    // #3864: a board-only cell prompt has no list to focus: its first lit zone takes the focus, and Tab walks the
    // rest. R7363003: so does a play's zone, which names no keys: its first lit zone in the board's order.
    const keys = live.current.keys;
    const litZone = !live.current.boardOnly
      ? undefined
      : keys === undefined
        ? firstLitZone(live.current.lit)
        : [...keys.keys()]
            .map((id) => document.querySelector<HTMLElement>(`[data-testid="${id}"]`))
            .find((element) => element !== null && element !== undefined);
    const first =
      litZone ?? panel.current?.querySelector<HTMLElement>('[data-testid^="prompt-option-"]:not([aria-disabled="true"])');
    first?.focus({ preventScroll: true });
  }, [picker.chrome, readOnly]);

  // R4781000: a several-pick `target` prompt's board toggle, for `Game`'s handler: a board click
  // on an offered card, hero or face-down zone toggles the picker's selection through it and sends
  // nothing until Confirm. Registered only while this picker is open; the cleanup below puts it
  // back to null, so a stale board click after it folds answers nothing.
  const takesBoardTargetPicks = picker.chrome === "target" && picker.boardKeys !== undefined && !readOnly;
  useEffect(() => {
    const ref = props.boardPickRef;
    if (ref === undefined || !takesBoardTargetPicks) return undefined;
    ref.current = (key: string) => live.current.pick(key);
    return () => {
      ref.current = null;
    };
  }, [takesBoardTargetPicks, props.boardPickRef]);

  // R514: a click on a zone of the board a `cell` prompt offers, or Enter or Space on it, picks that
  // cell (#2757: or a lane pick's lane, from any of its four zones). The board's own handler builds nothing from a zone while a prompt is open, so this is the
  // one answer. These are document listeners, enough for the one prompt kind the board answers; move
  // them into `onClickTarget` (actions.ts) if target prompts are ever answered on the board too.
  // R4781000: a `target` prompt answers on the board through `Game`'s handler above instead: a lit
  // card's own click stops at the card (`Card.tsx` `fire`), so a bubble listener never sees the main
  // case, and a zone click reaches both this listener and that handler, which would toggle twice.
  const answersOnBoard = picker.boardKeys !== undefined && picker.chrome !== "target" && !readOnly;
  useEffect(() => {
    if (!answersOnBoard) return;
    const zone = '[data-testid^="zone-"]';
    const keyOf = (element: Element | null): string | undefined =>
      live.current.keys?.get(element?.getAttribute("data-testid") ?? "");
    const onClick = (event: MouseEvent): void => {
      const target = event.target;
      if (!(target instanceof Element) || target.closest(".prompt") !== null) return;
      const key = keyOf(target.closest(zone));
      if (key !== undefined) live.current.pick(key);
    };
    const onKeyDown = (event: KeyboardEvent): void => {
      const target = event.target;
      // #2757: the arrows walk a lane pick's lit lanes. They ride this handler, so the board gains no key handler (R2126000).
      if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
        const to = live.current.lanes === undefined ? null : neighbourZone(live.current.lanes, target, event.key === "ArrowRight" ? 1 : -1);
        if (to === null) return;
        event.preventDefault();
        to.focus();
        return;
      }
      if ((event.key !== "Enter" && event.key !== " ") || !(target instanceof Element) || !target.matches(zone)) return;
      const key = keyOf(target);
      if (key !== undefined) live.current.pick(key);
    };
    document.addEventListener("click", onClick);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("click", onClick);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [answersOnBoard]);

  // R5718000: an engine choice of several zones, or of none, toggles them on the board, so each lit zone is a
  // toggle button and says whether it is chosen (WCAG 4.1.2), as the list's options did. The zones are the
  // board's, which knows nothing of this picker's selection, so the mark is set here, as the cell mark is.
  const togglesZones = !readOnly && props.source === "engine" && picker.boardOnly === true && picker.lanes === undefined && (!picker.immediate || picker.min < 1);
  useLayoutEffect(() => {
    if (!togglesZones) return undefined;
    const marked: Element[] = [];
    for (const [id, key] of picker.boardKeys ?? []) {
      // A zone a card stands in is a group whose card takes the focus (Zone.tsx, #757): the card is the toggle then.
      const zone = document.querySelector(`[data-testid="${id}"]`);
      const control = zone?.getAttribute("role") === "button" ? zone : (zone?.querySelector('[role="button"], button') ?? null);
      if (control === null || control === undefined) continue;
      control.setAttribute("aria-pressed", selected.includes(key) ? "true" : "false");
      marked.push(control);
    }
    return () => {
      for (const control of marked) control.removeAttribute("aria-pressed");
    };
  }, [togglesZones, picker.boardKeys, selected]);

  function body(): ReactNode {
    const items = picker.items;

    if (picker.variant === "plague") {
      return (
        <div className="prompt-chips prompt-plague" role="group" aria-label={t("Plague Counters")}>
          {items.map((item) => (
            <PlainOption key={item.key} item={item} pressed={pressed(item.key)} readOnly={readOnly} onPick={() => pick(item.key)} />
          ))}
        </div>
      );
    }

    if (picker.chrome === "answer") {
      // R1184000: a question of a sequence says how many it has right so far and offers Stop, under
      // no letter, after the lettered answers; a lone problem (C+ #42) has neither.
      const answers = items.filter((item) => item.key !== ANSWER_STOP);
      const stop = items.find((item) => item.key === ANSWER_STOP);
      const stopButton =
        stop === undefined ? null : (
          <button
            key={stop.key}
            type="button"
            className="prompt-answer-stop"
            data-testid={`prompt-option-${stop.key}`}
            aria-pressed={pressed(stop.key)}
            aria-disabled={readOnly ? "true" : undefined}
            onClick={() => pick(stop.key)}
          >
            {stop.label}
          </button>
        );
      return (
        <>
          {picker.streak === undefined ? null : (
            <p className="prompt-streak" data-testid="prompt-streak" data-streak={picker.streak}>
              {t("Right answers in a row: {count}", { count: formatNumber(picker.streak) })}
            </p>
          )}
          {readOnly || !sequenceClock || picker.streak === undefined || picker.sequenceChoice === undefined ? null : (
            <SequenceCountdown choiceId={picker.sequenceChoice} streak={picker.streak} />
          )}
          {isCardLayout(picker) ? (
            // #2646: a few answers are choice cards, each named by its letter (R420) and saying its
            // answer; Stop stays a button under them.
            <>
              <CardChoice
                picker={{
                  ...picker,
                  items: answers.map((item, at) => {
                    const letter = ANSWER_LETTERS[at] ?? String(at + 1);
                    return { ...item, label: letter, detail: item.label, letter };
                  }),
                }}
                label={t("Answers")}
                spent={spent(selected)}
                pressed={pressed}
                fits={(key) => fits([...selected, key])}
                pick={pick}
                readOnly={readOnly}
                onHover={hover}
              />
              {stopButton}
            </>
          ) : (
            <div className="prompt-answers" role="group" aria-label={t("Answers")}>
              {answers.map((item, at) => {
                const letter = ANSWER_LETTERS[at] ?? String(at + 1);
                return (
                  <button
                    key={item.key}
                    type="button"
                    data-testid={`prompt-option-${item.key}`}
                    data-letter={letter}
                    aria-pressed={pressed(item.key)}
                    aria-label={`${letter}: ${item.label}`}
                    aria-disabled={readOnly ? "true" : undefined}
                    onClick={() => pick(item.key)}
                  >
                    <span className="prompt-answer-letter" aria-hidden="true">
                      {letter}
                    </span>
                    <span>{item.label}</span>
                  </button>
                );
              })}
              {stopButton}
            </div>
          )}
        </>
      );
    }

    if (isCardLayout(picker)) {
      return (
        <CardChoice
          picker={picker}
          spent={spent(selected)}
          pressed={pressed}
          fits={(key) => fits([...selected, key])}
          refused={refused}
          pick={pick}
          readOnly={readOnly}
          onHover={hover}
        />
      );
    }

    if (picker.chrome === "direction") {
      return (
        <div className="prompt-direction">
          {items.map((item) => (
            <div
              key={item.key}
              className="prompt-arrow"
              data-testid={item.arrow === undefined ? `direction-${item.key}` : `direction-${item.arrow}`}
              role="button"
              tabIndex={0}
              aria-pressed={pressed(item.key)}
              aria-disabled={readOnly ? "true" : undefined}
              onClick={() => pick(item.key)}
              onKeyDown={(event) => {
                if (event.key === "Enter" || event.key === " ") pick(item.key);
              }}
            >
              <span aria-hidden="true">{item.arrow === undefined ? "•" : ARROWS[item.arrow]}</span>
              <span data-testid={`prompt-option-${item.key}`}>{item.label}</span>
            </div>
          ))}
        </div>
      );
    }

    if (picker.chrome === "x") {
      // The stepper walks the option list the engine offered; it never invents a value.
      const chosen = selected[0];
      const at = chosen === undefined ? 0 : Math.max(items.findIndex((item) => item.key === chosen), 0);
      const step = (delta: number): void => {
        const next = items[Math.min(Math.max(at + delta, 0), items.length - 1)];
        if (next === undefined) return;
        setTypedX(null);
        stage(next.key);
      };
      // Typing stages the value only when the engine offered it; anything else stages nothing, so
      // an X the play cannot take can never be confirmed.
      const typeX = (raw: string): void => {
        if (readOnly) return;
        setTypedX(raw);
        const match = items.find((item) => item.key === raw);
        setSelected(match === undefined ? [] : [match.key]);
      };
      return (
        <>
          <div className="prompt-stepper" data-testid="x-stepper" role="group" aria-label={t("Choose X")}>
            <button type="button" data-testid="x-minus" aria-label={t("Lower X")} aria-disabled={readOnly ? "true" : undefined} onClick={() => step(-1)}>
              −
            </button>
            {/* The number is both typeable and readable: `prompt-x` is the input the value is
                typed into, `x-value` the label the stepper moves. */}
            <input
              className="prompt-x-input"
              data-testid="prompt-x"
              type="number"
              inputMode="numeric"
              aria-label="X"
              min={items[0]?.key}
              max={items[items.length - 1]?.key}
              value={typedX ?? chosen ?? ""}
              readOnly={readOnly}
              onChange={(event) => typeX(event.target.value)}
            />
            <span className="prompt-stepper-value" data-testid="x-value">
              {items[at]?.label ?? ""}
            </span>
            <button type="button" data-testid="x-plus" aria-label={t("Raise X")} aria-disabled={readOnly ? "true" : undefined} onClick={() => step(1)}>
              +
            </button>
          </div>
          <div className="prompt-chips">
            {items.map((item) => (
              <PlainOption key={item.key} item={item} pressed={pressed(item.key)} readOnly={readOnly} onPick={() => pick(item.key)} />
            ))}
          </div>
        </>
      );
    }

    // #3864, R5718000: a choice of zones never gets here (`boardOnly`); this is the list of one whose options name none.
    if (picker.chrome === "zone" || picker.chrome === "cell") {
      const groups = [...new Set(items.map((item) => item.group ?? ""))];
      return (
        <div className="prompt-zones">
          {groups.map((group) => {
            const inGroup = items.filter((item) => (item.group ?? "") === group);
            return (
              <Fragment key={group}>
                {group === "" ? null : <span className="prompt-zone-row">{group}</span>}
                {inGroup.map((item) => (
                  <PlainOption key={item.key} item={item} pressed={pressed(item.key)} readOnly={readOnly} onPick={() => pick(item.key)} />
                ))}
              </Fragment>
            );
          })}
        </div>
      );
    }

    if (picker.chrome === "number") {
      return (
        <div
          className="prompt-numbers"
          role="group"
          aria-label={t("Numbers")}
          style={{ "--pad-columns": String(NUMBER_PAD_COLUMNS) } as CSSProperties}
          onKeyDown={arrowFocus(NUMBER_PAD_COLUMNS)}
        >
          {items.map((item) => (
            <PlainOption key={item.key} item={item} pressed={pressed(item.key)} readOnly={readOnly} onPick={() => pick(item.key)} />
          ))}
        </div>
      );
    }

    if (picker.chrome === "reward") {
      return (
        <div className="prompt-rewards" role="group" aria-label={t("Rewards")}>
          {items.map((item) => (
            <PlainOption key={item.key} item={item} pressed={pressed(item.key)} readOnly={readOnly} onPick={() => pick(item.key)} />
          ))}
        </div>
      );
    }

    if (picker.chrome === "target" || picker.chrome === "tribute") {
      return (
        <ul className="prompt-list">
          {items.map((item) => (
            <ListOption key={item.key} item={item} pressed={pressed(item.key)} readOnly={readOnly} onPick={() => pick(item.key)} />
          ))}
        </ul>
      );
    }

    return (
      <div className="prompt-modes">
        {items.map((item) => (
          <PlainOption key={item.key} item={item} pressed={pressed(item.key)} readOnly={readOnly} onPick={() => pick(item.key)} />
        ))}
      </div>
    );
  }

  // #2757: a lane pick is its lanes on the board, and #3864: so is a choice of one board zone: no panel, list,
  // count or Confirm. A play's zone and a zone target answer through the board's own click (`onClickTarget`),
  // a lane pick and a cell prompt through R514's effect above. The modal is the hint (a replay's title, where
  // nothing answers), any option naming no cell ("Done": nowhere on the board to tap for it) and a play's Cancel.
  if (picker.lanes !== undefined || picker.boardOnly === true) {
    const named = new Set(picker.boardKeys?.values() ?? []);
    // R5718000: an engine choice of several zones, or of none, toggles them on the board and sends them with
    // Confirm; the zones picked so far show here, a tap taking one back. A play's picks narrow it instead.
    const confirms = togglesZones;
    const extras =
      picker.lanes === undefined && picker.boardKeys !== undefined
        ? picker.items.filter((item) => !named.has(item.key) || (confirms && selected.includes(item.key)))
        : [];
    const cancels = !readOnly && props.onCancel !== undefined;
    return (
      <div className="prompt-scrim" data-testid="prompt-scrim" data-read-only={readOnly ? "true" : undefined}>
        {picker.lanes === undefined ? null : <LanePick lanes={picker.lanes} readOnly={readOnly} />}
        <div
          ref={panel}
          className={`prompt prompt-${picker.chrome}`}
          data-testid="prompt-modal"
          data-prompt-kind={picker.chrome}
          data-prompt-source={props.source}
          data-animating={props.animating}
          data-board-testids={props.boardTestids.join(" ")}
          data-read-only={readOnly ? "true" : undefined}
          data-lane-pick={picker.lanes === undefined ? undefined : "true"}
          data-board-pick="true"
          role="dialog"
          aria-modal={false}
          aria-label={askLabel}
        >
          {promptCountdown}
          {readOnly ? (
            <PickerTitle title={picker.title} sourceDefId={picker.sourceDefId} sourceCard={picker.sourceCard} />
          ) : (
            <BoardHint chrome={picker.lanes === undefined ? "zone" : picker.chrome} lane={picker.lanes !== undefined} />
          )}
          {confirms ? (
            <p id={countId} className="prompt-count" aria-live="polite">{countText}</p>
          ) : null}
          {extras.length === 0 && !cancels && !confirms ? null : (
            <PromptActions
              showSubmit={confirms}
              submitLabel={t("Confirm")}
              inRange={inRange}
              hint={confirms ? countText : null}
              hintId={countId}
              notice={confirms && tappedCount ? countText : null}
              onSubmit={() => send(selected)}
              onOutOfRange={tapOutOfRange}
              extras={extras.map((item) => (
                <PlainOption key={item.key} item={item} pressed={pressed(item.key)} readOnly={readOnly} onPick={() => pick(item.key)} />
              ))}
              showCancel={cancels}
              onCancel={props.onCancel}
              showPeek={false}
            />
          )}
        </div>
      </div>
    );
  }

  return (
    <div
      className="prompt-scrim"
      data-testid="prompt-scrim"
      data-collapsed={folded ? "true" : undefined}
      data-read-only={readOnly ? "true" : undefined}
    >
      <div
        ref={panel}
        className={`prompt prompt-${picker.chrome}`}
        data-testid="prompt-modal"
        data-prompt-kind={picker.chrome}
        data-prompt-layout={isCardLayout(picker) ? "cards" : undefined}
        data-bare={bare ? "true" : undefined}
        data-prompt-source={props.source}
        data-animating={props.animating}
        /* The board cells this prompt has blessed, so a `target` pick can be made on the board
           too (BUILD M5-T2). Derived by `highlightFor`, which reads only `legalActions` and the
           prompt's own options. */
        data-board-testids={props.boardTestids.join(" ")}
        data-collapsed={folded ? "true" : undefined}
        data-read-only={readOnly ? "true" : undefined}
        role="dialog"
        aria-modal={!folded && !readOnly}
        aria-label={bare ? askLabel : picker.title}
        // The answers, as cards or as a list, and Stop after them, walked by the arrows (R420).
        onKeyDown={picker.chrome === "answer" ? arrowFocus(ANSWER_COLUMNS) : undefined}
      >
        {promptCountdown}
        {picker.chrome === "reward" && !bare ? (
          <p className="prompt-quest-banner" data-testid="prompt-quest-complete">
            {t(QUEST_COMPLETE)}
          </p>
        ) : null}
        {bare && picker.chrome !== "answer" ? null : (
          <PickerTitle title={picker.title} sourceDefId={picker.sourceDefId} sourceCard={picker.sourceCard} />
        )}
        {folded ? null : (
          <>
            {picker.uncounted === true || bare ? null : (
              <p id={countId} className="prompt-count">
                {countText}
              </p>
            )}
            {props.status}
            {body()}
            {leaves === undefined && !boardLit ? null : leaves !== undefined && boardLit ? (
              <p
                className="prompt-board-preview prompt-board-note"
                data-testid="prompt-board-preview"
                role="status"
              >
                {t("The board this leaves: {board}, highlighted on the board.", { board: leaves })}
              </p>
            ) : leaves !== undefined ? (
              <p className="prompt-board-preview" data-testid="prompt-board-preview" role="status">
                {t("The board this leaves: {board}", { board: leaves })}
              </p>
            ) : (
              <p className="prompt-board-note">{t("Highlighted on the board as well.")}</p>
            )}
            {/* Shown only where the picker folds to a bar with no options in it (prompt.css). */}
            {props.source === "play" ? <BoardHint chrome={picker.chrome} /> : null}
          </>
        )}
        {/* R265: the mulligan's answer is sealed until both seats have given theirs. */}
        <PromptActions
          showSubmit={!folded && !readOnly && !oneTap}
          submitLabel={picker.chrome === "mulligan" ? t("Ready") : t("Confirm")}
          inRange={inRange}
          hint={picker.uncounted === true || bare ? null : countText}
          hintId={countId}
          // A bare picker draws no count line, so the tap is the one place it shows these words.
          notice={tappedCount ? countText : null}
          onSubmit={() => send(selected)}
          onOutOfRange={tapOutOfRange}
          showCancel={!folded && !readOnly && props.onCancel !== undefined}
          onCancel={props.onCancel}
          showPeek={isCardLayout(picker) || readOnly}
          folded={folded}
          onToggleFold={() => {
            setRefusal(null);
            setCountTap(null);
            setFolded((was) => !was);
          }}
        />
      </div>
    </div>
  );
}

/**
 * §10.6, §10.8: the other seat learns that a choice is open and nothing else; a card picker whose options the
 * view counts is OpponentChoice.tsx instead (R2739000). The chooser is always the
 * viewer's opponent (a prompt for the viewer is `forYou`), so the line names the opponent. R2211000: on a
 * replay's board, the viewer's own craft, market or board-only placement is this panel, under the prompt's words.
 */
function Waiting(props: { pendingFor: PlayerId; prompt?: string }) {
  useLocale();
  const title = props.prompt ?? t("Waiting for choice");
  return (
    <div className="prompt-scrim" data-testid="prompt-scrim">
      <div
        className="prompt prompt-waiting"
        data-testid="prompt-modal"
        data-prompt-waiting={WAITING_FLAG}
        data-pending-for={props.pendingFor}
        data-read-only={props.prompt === undefined ? undefined : "true"}
        role="dialog"
        aria-modal="true"
        aria-label={title}
      >
        <p className="prompt-title">{title}</p>
        <p className="prompt-sub" role="status">
          {props.prompt === undefined ? opponentChoosingWords() : t("A replay doesn't show this choice.")}
        </p>
      </div>
    </div>
  );
}

/**
 * R265, R266: in the mulligan picker, whether the opponent has answered its own mulligan. That it
 * has is all the view says — never what it kept (§9.1).
 */
function OpponentMulliganStatus(props: { mulligan: MulliganView }) {
  useLocale();
  const ready = props.mulligan.opponentReady;
  return (
    <p
      className="prompt-sub mulligan-status"
      data-testid={testid.mulliganOpponentStatus}
      data-ready={ready ? "true" : "false"}
      role="status"
    >
      {ready ? <span data-testid={testid.mulliganOpponentReady}>{t("Your opponent is ready")}</span> : opponentChoosingWords()}
    </p>
  );
}

function WaitingCard(props: { card: CardView; keep: boolean }) {
  const info = useCardInfo(props.card.defId, props.card.radiant);
  const fieldPower = useFieldPower(props.card.instanceId);
  const copied = useCopiedDef(props.card);
  // #8678: the waiting card's face memoized on what it draws (#3478): a re-render with the same
  // hand builds no face. The reader's language stays a key (R711000), as `useLiveFace` keeps it.
  const face = useLiveFace(info, props.card, {
    ...(fieldPower === undefined ? {} : { fieldPower }),
    ...(copied === undefined ? {} : { copied }),
  });
  const verdict = props.keep ? "keep" : "redraw";
  // R1655000: the viewer's own hand, on a board that wears cosmetics.
  const own = useWearerSeat() !== null;
  // R711000: the card's name as a reader of Chinese reads it.
  const name = nameOf(props.card.defId, info, false);
  return (
    <span
      className="prompt-card"
      data-testid={`mulligan-waiting-card-${props.card.instanceId}`}
      data-verdict={verdict}
      aria-label={props.keep ? t("{name}: kept", { name }) : t("{name}: going back", { name })}
      role="img"
    >
      <span className="cf-option">
        <CardFace face={face} layout="full" worn={own} eagerArt />
      </span>
      <span className="prompt-card-verdict" aria-hidden="true">
        {props.keep ? t("Keep") : t("Redraw")}
      </span>
    </span>
  );
}

/**
 * R265, R266: the viewer has answered its mulligan and the opponent has not. The answer is sealed (the hand
 * changes once both are in), so the panel shows the hand as it is, each card stamped with what will happen to
 * it (`kept` is the view's record).
 */
function MulliganWaiting(props: { view: PlayerView; mulligan: MulliganView }) {
  useLocale();
  const hand = Array.isArray(props.view.you.hand) ? props.view.you.hand : [];
  const kept = new Set(props.mulligan.kept ?? hand.map((card) => card.instanceId));
  const back = hand.filter((card) => !kept.has(card.instanceId)).length;
  const titleId = useId();
  return (
    <div className="prompt-scrim" data-testid="prompt-scrim">
      <div
        className="prompt prompt-mulligan-waiting"
        data-testid={testid.mulliganWaiting}
        data-returning={back}
        // A labeled region, not a modal dialog: there is nothing in it to answer, and a modal
        // would hold a screen reader inside static text while Concede stays live on the board.
        role="region"
        aria-labelledby={titleId}
      >
        <p className="prompt-title" id={titleId}>
          {opponentChoosingWords()}
        </p>
        <p className="prompt-sub" role="status">
          {back === 0
            ? t("You're ready and keeping your whole hand.")
            : readyBackWord(back)}
        </p>
        <MatchCardsProvider view={props.view}>
          <div className="prompt-cards">
            {hand.map((card) => (
              <WaitingCard key={card.instanceId} card={card} keep={kept.has(card.instanceId)} />
            ))}
          </div>
        </MatchCardsProvider>
      </div>
    </div>
  );
}

function needKey(need: PlayNeed): string {
  return `${need.kind}:${need.min}:${need.max}`;
}

export default function Prompt(props: PromptProps) {
  useLocale();
  const lookup = useContext(CatalogContext);
  const interaction = props.interaction ?? IDLE;
  const readOnly = props.readOnly === true;
  // R2211000: a replay lights nothing, so no prompt says "Highlighted on the board as well."
  // Memoized on the inputs themselves: defaulting `props.legal ?? []` outside the memo would hand it a
  // fresh array each render and defeat it.
  const boardTestids: string[] = useMemo(
    () => (readOnly ? [] : [...highlightFor(props.view, props.legal ?? [], interaction).legal].sort()),
    [readOnly, props.view, props.legal, interaction],
  );
  const pending = props.view.pending;
  const mulligan = props.view.mulligan;

  // R1563006: whether the view carries a question of a sequence (an answer with a streak, as
  // `pickerForPending` marks it): the host's clock input (`MatchClock::sync_sequence`). Anything
  // else forgets the open sequence, as it does.
  const sequenceOpen = pending !== null && pending.forYou && pending.kind === "answer" && pending.streak !== undefined;
  useEffect(() => {
    if (!sequenceOpen) closeSequence();
    return () => closeSequence();
  }, [sequenceOpen]);

  // R265: the viewer's own answer is in and the opponent's is not; that is not "a choice is open
  // somewhere", it is the viewer's hand waiting to be dealt.
  if (mulligan?.youReady === true && (pending === null || !pending.forYou)) {
    return <MulliganWaiting view={props.view} mulligan={mulligan} />;
  }
  if (pending !== null && !pending.forYou) {
    // R2739000: the backs only where the view counts them; the client never works out whether it may.
    if (pending.optionCount === undefined) return <Waiting pendingFor={pending.pendingFor} />;
    return (
      <OpponentChoice
        view={props.view}
        pendingFor={pending.pendingFor}
        count={pending.optionCount}
        hovered={props.choiceHover?.opponent ?? null}
      />
    );
  }

  // R243: an option naming a match-made card (a crafted card in a hand pick) reads its definition
  // from the view, and a Heroic Power on the field its power.
  if (pending !== null) {
    // R2211000: a form only an answer fills is not drawn on a replay's board; the waiting panel says so.
    if (readOnly && (pending.kind === "craft" || pending.kind === "market" || isPlaguePlacementPrompt(pending))) {
      return <Waiting pendingFor={props.view.viewer} prompt={t(pending.prompt)} />;
    }
    // ME-CRAFT (Meditative #17, R880): a craft prompt opens the block editor, not the picker.
    if (pending.kind === "craft") {
      return (
        <MatchCardsProvider view={props.view}>
          <CraftEditor key={pending.choiceId} pending={pending} promptEndsAt={props.promptEndsAt} onAction={props.onAction} />
        </MatchCardsProvider>
      );
    }
    // ME-MARKET (Meditative #42, R1000): a night market opens its stall, not the picker.
    if (pending.kind === "market") {
      return (
        <MatchCardsProvider view={props.view}>
          <MarketPrompt
            key={pending.choiceId}
            view={props.view}
            pending={pending}
            legal={props.legal ?? []}
            onAction={props.onAction}
            promptEndsAt={props.promptEndsAt}
            {...(props.animating === undefined ? {} : { animating: props.animating })}
          />
        </MatchCardsProvider>
      );
    }
    if (isPlaguePlacementPrompt(pending)) {
      return (
        <BoardOnlyPrompt
          key={pending.choiceId}
          pending={pending}
          boardTestids={boardTestids}
          animating={props.animating}
          promptEndsAt={props.promptEndsAt}
        />
      );
    }
    return (
      <MatchCardsProvider view={props.view}>
        <PromptModal
          key={pending.choiceId}
          source="engine"
          view={props.view}
          picker={pickerForPending(pending, props.view, props.legal ?? [], props.lesson === true, lookup)}
          {...(props.boardPickRef === undefined ? {} : { boardPickRef: props.boardPickRef })}
          {...(pending.kind === "mulligan" && mulligan !== undefined
            ? { status: <OpponentMulliganStatus mulligan={mulligan} /> }
            : {})}
          {...(props.animating === undefined ? {} : { animating: props.animating })}
          boardTestids={boardTestids}
          onAction={props.onAction}
          {...(props.onInteraction === undefined ? {} : { onInteraction: props.onInteraction })}
          {...(props.onCancel === undefined ? {} : { onCancel: props.onCancel })}
          readOnly={readOnly}
          sequenceClock={props.sequenceClock !== false}
          {...(props.promptEndsAt === undefined ? {} : { promptEndsAt: props.promptEndsAt })}
          // R2739001: an engine prompt only (a play's own picker opens none of the sender's); never the
          // mulligan, whose cards the other seat is never shown a count of (R265), nor a replay's.
          onHover={pending.kind === "mulligan" || readOnly ? undefined : props.choiceHover?.emit}
        />
      </MatchCardsProvider>
    );
  }

  // R81: no prompt is open and nothing is paused, but the play in flight still needs a choice.
  if (readOnly) return null;
  const need = outstandingNeed(interaction);
  if (need === null) return null;

  return (
    <MatchCardsProvider view={props.view}>
      <PromptModal
        key={needKey(need)}
        source="play"
        view={props.view}
        picker={pickerForNeed(need, interaction, props.view, lookup)}
        boardTestids={boardTestids}
        onAction={props.onAction}
        {...(props.onInteraction === undefined ? {} : { onInteraction: props.onInteraction })}
        {...(props.onCancel === undefined ? {} : { onCancel: props.onCancel })}
      />
    </MatchCardsProvider>
  );
}
