// The face of a card, and the interaction vocabulary every other board component shares (BUILD M5-T1).
// A card renders `CardView` / `UnitView` and nothing else (CLAUDE.md rule 7, SPEC §10.8); `card: null` draws
// a back (`BackrowView { faceDown: true }`, the opponent's hand): no identity to leak or key a testid off.
// No rule lives here: `legal` comes from the engine's `legalActions`; `canAct` / `usedThisTurn` are state.
// The face (`.cf`, which ignores the pointer, so the root and badges take every click) is the card
// presentation module's (apps/web/src/cards, https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, faces.ts, SPEC §10.10): the card in
// play, a hand Unit's grown stats (#89) included; a match-made card reads its definition from the view (R243).
// Marks: R667 (hand card `counteredOnPlay`, #87), R10176000 (`alluredOnPlay`, S #37), R437 (the view's marks, #50; a back too, R33), #2270 Brittle
// `BRITTLE_LAST_COUNT` (R385, R638) wears Allure's aura (R963, R1045000) in gray, a mark of its own outranks it;
// #2437 Temporary `TEMPORARY_LAST_COUNT` (R637, R2179001) fuchsia. R1295000: a stolen unit keeps its owner's
// look, the resolving strip wears defaults. R1655000: the viewer's own card wears its own picks. R384, R510:
// `activations` are Activate controls beside the face. R2321000: `tallies` pills (cards/Tallies.tsx). R3338002: a
// Ceaseless Void in the viewer's own hand drains its gem as its cost falls (cards/gemDrain.ts); no other card's does.

import { memo, useContext, useMemo, useRef, type CSSProperties, type DragEvent, type KeyboardEvent, type MouseEvent, type ReactElement } from "react";

import type { CardMark, CardType, CardView, PlayerId, RevealAt, UnitView } from "@jackioh/shared";

import {
  CardBack,
  CardFace,
  FACE_DOWN_TAG,
  FaceDownPreview,
  FaceDownSheet,
  INSPECT_KEY_SHORTCUT,
  Icon,
  MinionFace,
  PileDepth,
  REVEAL_AT_LABEL,
  REVEAL_AT_NOTE,
  REVEAL_AT_SHEET,
  SICK_WORDS,
  TermTips,
  UNREVEALED_NOTE,
  useCanOpenFullScreen,
  useFullScreenArtId,
  faceDownLabel,
  isHeld,
  isInspectKey,
  openFullScreenArt,
  useCardSettings,
  useInspectTrigger,
  useIsHeld,
  type FaceModel,
  type InspectRenderSubject,
  type InspectSubject,
} from "../cards/index.ts";
import { cx } from "../cards/CardFace.tsx";
import { gemDrainOf } from "../cards/gemDrain.ts";
import CardMarks from "../cards/CardMarks.tsx";
import { CatEars, wearsCatEars } from "../cards/CatEars.tsx";
import Tallies from "../cards/Tallies.tsx";
import { OwnCopy } from "../cards/fullArt.ts";
import { useLoopMotion } from "../cards/cosmetics.ts";
import { frameRarity } from "../cards/frame.ts";
import { useHostEngaged } from "../cards/motionSlots.ts";
import { BRITTLE_LAST_COUNT, TEMPORARY_LAST_COUNT } from "../cards/keywordVisuals.ts";
import { TheirCopy } from "../cards/loadouts.ts";
import { ALLURE_MARK_COLOR, BRITTLE_LAST_COLOR, TEMPORARY_LAST_COLOR, marksOf, paletteFor } from "../cards/marks.ts";
import ActivateControls from "./ActivateControl.tsx";
import { AttackSplashPreview, AttackTakenPreview, AttackTargetPreview } from "./AttackOutcome.tsx";
import { outcomeFor, splashFor } from "./attackOutcome.ts";
import { sameHighlightAt } from "./cardHighlight.ts";
import { cardLoops } from "./cardLoops.ts";
import { BadgeBubble } from "./badgeBubble.tsx";
import { BoardModeContext } from "./boardMode.ts";
import { BoundChains, boundOf } from "./BoundChains.tsx";
import FieldBadges from "./FieldBadges.tsx";
import HandHints from "./HandHints.tsx";
import type { HandHint, HintView } from "./handHints.ts";
import { usePhonePortrait } from "./phoneBar.ts";
import { WoozyBlurProvider } from "./woozy.tsx";
import { useCardInfo, useCopiedDef, useFieldPower, useTallies } from "./catalog.ts";
import { useLiveFace } from "./faces.ts";
import { printedCost } from "./decks.ts";
import { isSpent, useActingSeat } from "./spent.ts";
import { useKeywordLost } from "./keywordLoss.ts";
import { useAwakening } from "./awakening.ts";
import { useSeatDeckCosmetics, useTheirLoadout, useWearerSeat } from "./wearer.ts";
import { NO_HIGHLIGHT, testid, type AnimatingMap, type ClickTarget, type Highlight } from "./contract.ts";
import { ALLURED_NOTE, COUNTERED_NOTE, alluredAttr, conditionAttr, conditionTargetAttr, counteredAttr, countedAttr, glowAttr, mightyAttr, mightyConditionAttr, paretoAttr } from "./glow.ts";
import { Icon as SparkIcon } from "../icons/Icon.tsx";
import { useSetting } from "../settings/store.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import { CRIT_MARK } from "../fx/dom.ts";
import { EventTag } from "./EventTag.tsx";
import { SHORTCUTS } from "../shortcuts/shortcuts.ts";

import "./facedown.css";
import "./countered.css";
import "./allured.css";
import "./spent.css";

/** R10176000: the Kwzka warning in Allure's pink, the palette table's (allured.css). */
const ALLURED_PALETTE = paletteFor(ALLURE_MARK_COLOR);
const ALLURED_STYLE = {
  "--allured-rim": ALLURED_PALETTE.rim,
  "--allured-core": ALLURED_PALETTE.core,
  "--allured-glow": ALLURED_PALETTE.glow,
} as CSSProperties;

/** #258: what the "can't act yet" badge says in words (spent.css draws it). */
export const SPENT_NOTE = "No action left this turn";

/** R90 (#992): what a hand card whose listed plays were cut says; informational, never "illegal". */
export const CHOICES_TRUNCATED_NOTE = "Not every combination of this card's choices is listed; each choice is in at least one listed play";

/** B17: the board's class joiner, still exported here, is the card face's own. */
export { cx };

export function isLegal(highlight: Highlight | undefined, testId: string | undefined): boolean {
  if (testId === undefined) return false;
  return (highlight ?? NO_HIGHLIGHT).legal.has(testId);
}

export function isSelected(highlight: Highlight | undefined, testId: string | undefined): boolean {
  if (testId === undefined) return false;
  return (highlight ?? NO_HIGHLIGHT).selected.has(testId);
}

/** `data-legal` is the only gate on firing `onClick` but R979000's and R3821000's reasons; see the drag note below. */
export function legalAttr(legal: boolean): "true" | "false" {
  return legal ? "true" : "false";
}

// Drag-to-attack: a drop reports two clicks, the source then what it landed on, so click-click and
// drag reach `actions.ts` through one path (BUILD M5-T2). Only the source is gated, at `dragstart`: at
// `drop` the target's `data-legal` still describes the board *before* the pickup and would refuse it.

export const DRAG_MIME = "application/x-jackioh-target";

export function encodeTarget(target: ClickTarget): string {
  return JSON.stringify(target);
}

export function decodeTarget(raw: string): ClickTarget | null {
  if (raw === "") return null;
  try {
    const parsed: unknown = JSON.parse(raw);
    if (typeof parsed === "object" && parsed !== null && "on" in parsed) return parsed as ClickTarget;
    return null;
  } catch {
    return null;
  }
}

export function beginDrag(event: DragEvent<HTMLElement>, legal: boolean, target: ClickTarget | null | undefined): void {
  if (!legal || target === null || target === undefined) {
    event.preventDefault();
    return;
  }
  event.dataTransfer.setData(DRAG_MIME, encodeTarget(target));
  event.dataTransfer.effectAllowed = "move";
}

export function allowDrop(event: DragEvent<HTMLElement>): void {
  const types: readonly string[] = Array.from(event.dataTransfer.types);
  if (types.includes(DRAG_MIME)) event.preventDefault();
}

export function completeDrop(
  event: DragEvent<HTMLElement>,
  target: ClickTarget | null | undefined,
  onClick: ((target: ClickTarget) => void) | undefined,
): void {
  if (target === null || target === undefined) return;
  const source = decodeTarget(event.dataTransfer.getData(DRAG_MIME));
  if (source === null) return;
  event.preventDefault();
  event.stopPropagation();
  onClick?.(source);
  onClick?.(target);
}

// Animation hooks (BUILD M5-T4). The runner owns timing; the board only owns the DOM it needs.
// `.damage-pop` text equals the amount in the `damage` event, then (R5865550) a "!" for a critical strike's.

/** `crit`: the damage was a critical strike's (`damage.crit`, R5865550). */
export type Pops = { damage?: number; heal?: number; loss?: number; crit?: true };

export function PopLayer({ pops }: { pops?: Pops }): ReactElement | null {
  if (pops === undefined) return null;
  const { damage, heal, loss, crit } = pops;
  if (damage === undefined && heal === undefined && loss === undefined) return null;
  return (
    <span className="pop-layer" aria-hidden="true">
      {damage !== undefined && (
        <span className="damage-pop" data-crit={crit === true ? "true" : undefined}>
          {crit === true ? `${formatNumber(damage)}${CRIT_MARK}` : formatNumber(damage)}
        </span>
      )}
      {heal !== undefined && <span className="heal-pop">{formatNumber(heal)}</span>}
      {loss !== undefined && <span className="loss-pop">{formatNumber(loss)}</span>}
    </span>
  );
}

export type CardProps = {
  /** Absent for a face-down back: the view gives it no instance id, so it has no testid. */
  testId?: string;
  /** `null` draws a back and renders no name, no def id and no stats (SPEC §10.8). */
  card: CardView | null;
  /** Present for a unit. */
  unit?: UnitView | null;
  /** A face-up backrow card's type, straight off `BackrowView`. */
  type?: CardType;
  /** R33: a public card names its owner and its controller; they differ after a steal or a swap. */
  owner?: PlayerId;
  controller?: PlayerId;
  /** R1295000: a card in the viewer's own hand, which wears the device's cosmetics: `CardView` names no owner. */
  inOwnHand?: boolean;
  /** R1834004: the seat whose hand the card lies in, whose loadout it wears where it is not `worn`: `CardView` names no owner. */
  inHandOf?: PlayerId;
  /**
   * R1297000, R1834004: the seat whose card back a back wears, the same for every back of a seat (a
   * back names no card, B16): the viewer's own pick on the wearer's side, the seat's loadout elsewhere.
   */
  backOf?: PlayerId;
  /** `gradeLetter` is the letter the view names #93's grade by (R372); the badge prints it. */
  counters?: { plague?: number; grade?: number; gradeLetter?: string; burn?: number; toxic?: number };
  /**
   * R370: a face-down backrow trap's back; absent for every other back. `at` names its zone ("opponent-3"),
   * which keys its inspect overlay (a back has no instance id). R437, R33: `marks`. R471: Plague Counters, public.
   */
  faceDown?: { cost?: number; at: string; marks?: readonly CardMark[]; plague?: number };
  /** R371: the viewer's own face-down trap (`BackrowView.unrevealed`), veiled: the other sees its back. */
  unrevealed?: boolean;
  /**
   * R1046: when the viewer's own face-down play reveals (`BackrowView.revealAt`). Shown beside the
   * "Face down" tag; the opponent's view never carries it, so their card shows no badge.
   */
  revealAt?: RevealAt;
  /** What a click reports. Absent means the element is not clickable and clicks bubble. */
  target?: ClickTarget | null;
  /** Units carry the switch-position button (BUILD M5-T2). */
  switchTarget?: boolean;
  /**
   * #2932: a face-up card standing in a field zone (a unit in the units row, a unit or a card in the
   * backrow). On the phone portrait layout its Activate control and keyword marks stand in its zone's
   * top-left corner (`FieldBadges.tsx`); anywhere else, and in a hand or an inspect view, they sit on the face.
   */
  onField?: boolean;
  draggable?: boolean;
  highlight?: Highlight;
  animating?: AnimatingMap;
  onClick?: (target: ClickTarget) => void;
  pops?: Pops;
  className?: string;
  /**
   * #2267: a hand card's hint row (HandHints.tsx), drawn as a child of the root so that a click
   * on it is the card's. A back draws none. #8624: `Hand` hands the row's inputs here instead of
   * a prebuilt row, and the card feeds the face it already computed into it, so a hinted card
   * crosses the face model once. Both stay absent (and no row is drawn) without the view's hints.
   */
  hintView?: HintView;
  hints?: readonly HandHint[] | undefined;
};

/** Which face a card draws, straight from its props (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, "Card.tsx"). */
type Form = "back" | "minion" | "compact" | "full";

function formOf(card: CardView | null, unit: UnitView | null | undefined, type: CardType | undefined): Form {
  if (card === null) return "back";
  if (unit !== undefined && unit !== null) return "minion";
  if (type !== undefined) return "compact";
  return "full";
}

/** R849000: a card's native tooltip, its name and why your own unit cannot attack now; R979000: a card in hand that cannot be played says why instead. */
function cardTitle(name: string, unit: UnitView | null | undefined, card: CardView | null): string {
  const reason = unit?.attackReason ?? (unit == null ? card?.playReason : undefined);
  return reason === undefined ? name : t("{name}: {reason}", { name, reason: t(reason) });
}

function Card(props: CardProps): ReactElement {
  const { card, unit, target, testId } = props;
  const info = useCardInfo(card?.defId ?? "", card?.radiant ?? false);
  const fieldPower = useFieldPower(card?.instanceId);
  const copied = useCopiedDef(card);
  const tallies = useTallies(unit);
  const settings = useCardSettings();
  // The preview opens only while the panel's "Hover previews" is on too (useInspectTrigger.tsx).
  const panelHover = useSetting("hoverPreviews");
  const form = formOf(card, unit, props.type);
  // #2932: hooks run on every render, backs included; the list is kept per query (#6062).
  const portrait = usePhonePortrait();
  const offFace = props.onField === true && portrait;
  const acting = useActingSeat();
  const mode = useContext(BoardModeContext);
  const wearer = useWearerSeat();
  const { cardBack } = useSeatDeckCosmetics(props.backOf ?? null);
  // R1295000: the viewer's own card wears the device's cosmetics, on a board that wears them; R1834004:
  // any other card its owner's loadout, where the board carries one.
  const owner = props.owner ?? unit?.owner ?? props.inHandOf;
  const worn = wearer !== null && (props.inOwnHand === true || owner === wearer);
  const theirs = useTheirLoadout(card === null || worn ? null : owner);

  // The card in play: the unit's view when it is one, else the card's own. A back has no face at all.
  const shown = unit ?? card;
  // R3548001: the owner's-view-only Woozy blur of this card, from the unit's view when it is one.
  const blur = unit?.tipsyBlur ?? card?.tipsyBlur ?? null;
  // #3478: the face memoized on the view object, the definition, the live facts and the language.
  const model: FaceModel = useLiveFace(info, shown, {
    ...(props.type === undefined ? {} : { type: props.type }),
    ...(fieldPower === undefined ? {} : { fieldPower }),
    ...(copied === undefined ? {} : { copied }),
    ...(tallies.length === 0 ? {} : { tallies }),
    ...(props.inHandOf === undefined ? {} : { inHand: true }),
  });
  // A face-up backrow card is drawn as the type its `BackrowView` names: the view is what the
  // client renders (CLAUDE.md rule 7), and the catalog only fills in what the view leaves out.
  // #3633: one object while its parts are, so the face (memoized, CardFace.tsx) is not drawn again.
  const face: FaceModel = useMemo(() => (props.type === undefined ? model : { ...model, type: props.type }), [model, props.type]);
  // R849000: sick is public, so the sheet spells it for any unit on the board, the opponent's too, where the engine's
  // own `attackReason` (view_for.rs `attack_reason_of`) is None. A reason the engine sent keeps winning, and no other
  // unit's reason is ever copied here. #3633: one object while its parts are.
  const sickSheet = unit?.sick === true && face.attackReason === undefined;
  const sheetFace: FaceModel = useMemo(() => (sickSheet ? { ...face, attackReason: SICK_WORDS } : face), [face, sickSheet]);
  // R5264500: a Felinor tag the view gives a card its definition does not print wears cat ears (FvH #64, #68, #79).
  const catEars = wearsCatEars(shown?.tags, info.def?.tags);

  // Hooks run on every render, backs included. A back in the backrow (R370) opens what the view
  // says of it; any other back opens nothing. A full face sits in a row, so its preview rises over
  // it rather than covering the neighbour the pointer is heading for.
  const faceDown = props.faceDown;
  const subject: InspectSubject | InspectRenderSubject | null =
    card !== null
      ? {
          key: testId ?? card.instanceId,
          face: sheetFace,
          ...(props.unrevealed === true
            ? {
                note: t(UNREVEALED_NOTE),
                // R1046: only the owner's own card carries `revealAt`; the sheet spells it as the badge does.
                ...(props.revealAt === undefined ? {} : { noteDetail: t(REVEAL_AT_SHEET, { when: t(REVEAL_AT_LABEL[props.revealAt] ?? "") }) }),
              }
            : card.counteredOnPlay === true
              ? { note: t(COUNTERED_NOTE) }
              : card.alluredOnPlay === true
                ? { note: t(ALLURED_NOTE) }
                : card.choicesTruncated === true
                  ? { note: t(CHOICES_TRUNCATED_NOTE) }
                  : {}),
        }
      : faceDown !== undefined
        ? {
            key: `facedown-${faceDown.at}`,
            render: ({ mode, anchor, close }) =>
              mode === "hover" ? (
                <FaceDownPreview cost={faceDown.cost} plague={faceDown.plague} marks={faceDown.marks} anchor={anchor} />
              ) : (
                <FaceDownSheet cost={faceDown.cost} plague={faceDown.plague} marks={faceDown.marks} onClose={close} />
              ),
          }
        : null;
  // R3345000: Mythic / full-art view trigger. On the board, only own cards and not while the queue drains: `draining`
  // is subscribed, so the hold follows the queue, and the callback asks again as the hold fires.
  const inHand = props.inOwnHand === true;
  const opensFullScreen = useCanOpenFullScreen(card === null ? null : face, card?.defId ?? "", worn);
  const fullScreenArt = useFullScreenArtId(card?.defId ?? "");
  // #3633: only a worn unit of the viewer's that could open full screen reads the hold, so the queue
  // starting or stopping draws no other card again.
  const draining = useIsHeld(card !== null && opensFullScreen && !inHand && unit !== undefined && unit !== null && worn);
  const canFullScreen =
    card !== null &&
    opensFullScreen &&
    (inHand || (unit !== undefined && unit !== null && worn && !draining));

  // Lines of code is a hidden stat in matches.
  const inspect = useInspectTrigger(subject, {
    prefer: form === "full" ? "above" : "beside",
    showLoc: false,
    keyHint: SHORTCUTS.inspect,
    touchSheet: canFullScreen,
    holdAnyPointer: canFullScreen ? true : undefined,
    onLongPress: canFullScreen
      ? (pointerId) => {
          if (!inHand && isHeld()) return;
          openFullScreenArt({
            defId: card.defId,
            radiant: card.radiant,
            name: face.name,
            heldPointerId: pointerId,
            artId: fullScreenArt ?? undefined,
          });
        }
      : undefined,
  });

  const legal = isLegal(props.highlight, testId);
  const selected = isSelected(props.highlight, testId);
  const clickable = target !== null && target !== undefined;
  const animatingEvent = testId === undefined ? undefined : props.animating?.get(testId);
  // R3615000: the hovered attack's markers. The card wears the blow it takes when it is the hovered
  // target, and what it takes back when it is the hovering attacker (a strike back of 0 shows none).
  const hovered = props.highlight?.hoveredAttack;
  const targetOutcome = hovered?.target === testId ? outcomeFor(props.highlight, testId) : undefined;
  const takenOutcome =
    hovered !== undefined && hovered.attacker === testId && hovered.strikesBack
      ? outcomeFor(props.highlight, hovered.target)
      : undefined;
  // R4290000: the Cleave hit the card takes when it stands beside the hovered target.
  const splash = splashFor(props.highlight, testId);
  // #1598: a `keywordGranted` that takes the keyword away plays as the icon going (keywordLoss.ts).
  const keywordLost = useKeywordLost(testId);
  // #2435: an `awakened` in flight breaks the card's Dormant seal until the board catches up
  // (awakening.ts, R1839002, R1852003).
  const awakening = useAwakening(testId);
  // R979000: a card in your hand the view says cannot be played stays greyed out, as `legal` offers
  // it nothing, but its click still reaches the board, which shows `playReason` and sends nothing.
  // R3821000: likewise your own unit in a unit zone the view says cannot switch (or, R849000, attack)
  // now, a spent one among them, whose click also goes on to its zone, which a play being built may
  // pick (a Stack's or an Equip's), since the card's own click changes nothing then (`onClickTarget`).
  const explainsUnit =
    target?.on === "unit" && (unit?.switchReason !== undefined || unit?.attackReason !== undefined);
  const explains = card?.playReason !== undefined || explainsUnit;

  function fire(event: MouseEvent<HTMLElement> | KeyboardEvent<HTMLElement>): void {
    if (!clickable || !(legal || explains)) return;
    if (legal || !explainsUnit) event.stopPropagation();
    props.onClick?.(target);
  }

  function onKeyDown(event: KeyboardEvent<HTMLElement>): void {
    if (event.key !== "Enter" && event.key !== " ") return;
    // A key pressed on a control inside the card (a "+n" fold's button, #6896) is that control's, not a play of the card:
    // `preventDefault` here would also cancel the button's own click.
    if (event.target !== event.currentTarget) return;
    event.preventDefault();
    fire(event);
  }

  // #258: the inspect keys open the sheet; every card with something to inspect takes focus for it,
  // legal or not; Enter and Space play or pick only a legal one. A right-click stays the drag cancel.
  const keyInspect = subject !== null;
  function onInspectKey(event: KeyboardEvent<HTMLElement>): void {
    if (isInspectKey(event)) {
      event.preventDefault();
      event.stopPropagation();
      inspect.openSheet(event.currentTarget);
      return;
    }
    if (clickable) onKeyDown(event);
  }

  const marks = card === null ? [] : marksOf(unit ?? card);
  // #2270: the view's Brittle count, never the keyword's printed number (CLAUDE.md rule 7), on the field only.
  const onField = form === "minion" || form === "compact";
  const brittleLast = card !== null && onField && (unit?.brittle ?? card.brittle) === BRITTLE_LAST_COUNT;
  // #2437: the face's Temporary count, which only a hand card's carries, at its last.
  const temporaryLast = card !== null && face.temporary === TEMPORARY_LAST_COUNT;
  // R9686000: only a card in a hand is Bound.
  const bound = card === null ? null : boundOf(face);
  const spent = unit !== undefined && unit !== null && isSpent(unit, acting);

  // R5389000: the card's looping decorations make one claim on the shared loop budget, ranked first while the pointer or
  // focus is on the card, then while it glows; past the budget they hold still where they stand (`data-loop-motion`).
  const glowing = glowAttr(props.highlight, testId) === "ready" && !selected;
  const markCount = card === null ? (faceDown?.marks?.length ?? 0) : marks.length;
  const loops = cardLoops({
    glow: glowing,
    shield: unit !== undefined && unit !== null && face.keywords.some((keyword) => keyword.kind === "Divine Shield"),
    aura: card === null ? markCount > 0 : marks.length > 0 || brittleLast || temporaryLast,
    marks: markCount,
    spent,
    sick: unit?.sick === true,
    mythicInHand: card !== null && props.className?.split(" ").includes("card-hand") === true && frameRarity(face) === "Mythic",
    faceDown: card === null ? (faceDown === undefined ? null : "back") : props.unrevealed === true ? "unrevealed" : null,
    countered: card?.counteredOnPlay === true,
    dormant: onField && face.dormant !== null,
  });
  const rootRef = useRef<HTMLDivElement>(null);
  const engaged = useHostEngaged(rootRef, loops.cost > 0, `${form}:${faceDown === undefined ? "" : "facedown"}`);
  const loopsMoving = useLoopMotion(loops.cost > 0, { hovered: engaged, ready: glowing }, loops.cost, loops.look);

  const shared = {
    ref: rootRef,
    "data-testid": testId,
    "data-legal": clickable ? legalAttr(legal) : undefined,
    "data-selected": selected ? "true" : undefined,
    "data-animating": animatingEvent,
    "data-lost": keywordLost ? "true" : undefined,
    "data-awakening": awakening ? "true" : undefined,
    // R3536005: an Evolved unit is marked on its card, as its face is (MinionFace.tsx).
    "data-evolved": unit?.evolved === true ? "true" : undefined,
    "data-glow": glowAttr(props.highlight, testId),
    "data-loop-motion": loops.cost > 0 ? (loopsMoving ? "on" : "held") : undefined,
    "aria-disabled": clickable && !legal ? ("true" as const) : undefined,
    onClick: clickable ? fire : undefined,
    onKeyDown: keyInspect ? onInspectKey : clickable ? onKeyDown : undefined,
    tabIndex: (clickable && legal) || keyInspect ? 0 : undefined,
    "aria-keyshortcuts": keyInspect ? INSPECT_KEY_SHORTCUT : undefined,
    draggable: props.draggable === true && legal ? true : undefined,
    onDragStart: props.draggable === true ? (event: DragEvent<HTMLElement>) => beginDrag(event, legal, target) : undefined,
    onDragOver: clickable ? allowDrop : undefined,
    onDrop: clickable ? (event: DragEvent<HTMLElement>) => completeDrop(event, target, props.onClick) : undefined,
  };

  if (card === null) {
    // A back: no name, def id or instance id, as the view has none. A face-down trap shows its cost.
    if (faceDown === undefined) {
      return (
        // WCAG 4.1.2 (#757): a name needs a role; a back is a picture, or a button when it is clickable.
        <div
          {...shared}
          className={cx("card", "card-back", props.className)}
          data-face-down="true"
          role={clickable ? "button" : "img"}
          aria-label={t("Face-down card")}
        >
          <CardBack back={cardBack} />
        </div>
      );
    }
    // R471: the back's Plague Counters are public, so its label says them too.
    const label =
      faceDown.plague === undefined
        ? t(faceDownLabel(faceDown.cost))
        : t("{label}, Plague Counters: {count}", { label: t(faceDownLabel(faceDown.cost)), count: formatNumber(faceDown.plague) });
    return (
      <>
        <div
          {...shared}
          {...inspect.handlers}
          className={cx("card", "card-back", "card-facedown", props.className)}
          data-face-down="true"
          data-facedown-cost={faceDown.cost}
          data-facedown-plague={faceDown.plague}
          data-marks={faceDown.marks !== undefined && faceDown.marks.length > 0 ? faceDown.marks.map((entry) => entry.mark).join(" ") : undefined}
          role="img"
          aria-label={label}
          title={settings.hoverPreviews && panelHover ? undefined : label}
        >
          <CardBack back={cardBack} />
          {faceDown.cost === undefined ? null : (
            <span className="facedown-cost" data-cost={faceDown.cost} aria-hidden="true">
              {formatNumber(faceDown.cost)}
            </span>
          )}
          {faceDown.plague === undefined ? null : (
            // R471: the badge a face-up card's Plague Counters wear (board.css `.counter-plague`).
            <BadgeBubble note={t("Plague Counters")} className="counter counter-plague" data-counter="plague" title={t("Plague Counters")} aria-hidden="true">
              {formatNumber(faceDown.plague)}
            </BadgeBubble>
          )}
          <CardMarks marks={faceDown.marks ?? []} instanceId={`facedown-${faceDown.at}`} />
        </div>
        {inspect.overlay}
      </>
    );
  }

  // R7760040: the Mighty look, read off the engine's `heroic` view.
  const mighty = mightyAttr(card, unit);
  const side = target !== null && target !== undefined && "side" in target ? target.side : undefined;

  const position = unit?.position;
  const counters: CardProps["counters"] = props.counters ?? unit?.counters;
  const buried = unit?.buried ?? 0;
  const cardType = face.type;
  // R3338002: the card's own cost against its printed one, in its owner's own hand only (R202).
  const printed = info.def === undefined ? undefined : printedCost(info.def.cost);
  const gemDrain = props.inOwnHand === true ? gemDrainOf(card.defId, card.cost, printed) : null;

  const root = (
    <div
      {...shared}
      {...inspect.handlers}
      className={cx(
        "card",
        unit ? "card-unit" : "card-spell",
        card.radiant && "radiant",
        "cf-host",
        `cf-host--${form}`,
        props.className,
      )}
      data-face={form}
      data-def-id={card.defId}
      data-radiant={card.radiant ? "true" : undefined}
      data-rarity={face.rarity ?? undefined}
      data-card-type={cardType}
      // animations.css keeps a fired Field Trap on the board with its own flip (trapFired).
      data-field-trap={cardType === "Field Trap" ? "true" : undefined}
      data-condition-active={
        conditionAttr(card) ??
        conditionTargetAttr(props.highlight, testId) ??
        mightyConditionAttr(mighty, side, glowAttr(props.highlight, testId))
      }
      // R7760040: highlights.css outlines a Mighty card where the glow above is not drawn.
      data-mighty={mighty}
      // R667: the engine says a card on the field would counter this hand card if played now.
      data-countered-on-play={counteredAttr(card)}
      // R10176000: the engine says a card on the field would Allure this hand card if played now.
      data-allured-on-play={alluredAttr(card)}
      // R1844001: the engine says the judge would call this hand card's play optimal (the Pareto hint).
      data-pareto-optimal={paretoAttr(card)}
      // #991, R583: a hovered or selected hand card's preview counts this card (highlights.css rings it).
      data-counted={countedAttr(props.highlight, testId)}
      data-owner={props.owner ?? unit?.owner}
      data-controller={props.controller ?? unit?.controller}
      data-vanilla={unit?.vanilla === true ? "true" : undefined}
      data-marks={marks.length > 0 ? marks.map((entry) => entry.mark).join(" ") : undefined}
      data-unrevealed={props.unrevealed === true ? "true" : undefined}
      data-position={position}
      // R9491000: the card lets its Death skull hang past its bottom edge (board.css).
      data-death-mark={unit?.hasDeath === true ? "true" : undefined}
      // R3548001: which of this card blurs on its owner's view alone; never on a back.
      data-woozy-blur={blur?.kind}
      // `canAct` is drawn as state, never read as permission: legality is `props.highlight`.
      data-can-act={unit === undefined || unit === null ? undefined : unit.canAct ? "true" : "false"}
      // #258: no exertion left on the acting side's turn (spent.ts), drawn dimmed with a "Zz".
      data-spent={spent ? "true" : undefined}
      // DEF is a sideways card: the rotation is inline so a test can read `rotate(90deg)` off the
      // style (BUILD M5-T4 `positionSwitched`); the lane's `--def-scale` (board.css) keeps it in its lane.
      style={position === "DEF" ? { transform: "rotate(90deg) scale(var(--def-scale, 1))" } : undefined}
      // The hover preview replaces the native tooltip; with previews off, the name comes back, and
      // with it (R849000) the engine's reason a unit of yours cannot attack now.
      title={settings.hoverPreviews && panelHover ? undefined : cardTitle(face.name, unit, card)}
    >
      <WoozyBlurProvider blur={blur}>
        {unit !== undefined && unit !== null ? (
          <MinionFace face={face} unit={unit} worn={worn} defaultLooks={settings.boardDefaultLooks} keywordsOffFace={offFace} foldOpens attacking={animatingEvent === "attackDeclared"} eagerArt />
        ) : (
          // Issue #814: a Summit in play shortens to its header and next Ascent line; the overlays keep it all.
          // R2098000: its terms show their rule on hover and on a long press (cards/TermTip.tsx); a tap on one still reaches this root.
          // R2723000: a full-art card in the viewer's own hand draws its art alone; its inspect overlays draw it whole.
          <TermTips>
            <CardFace
              face={face}
              layout={form === "compact" ? "compact" : "full"}
              ascentLevel={face.ascent}
              worn={worn}
              ownHand={worn && props.inOwnHand === true}
              onBoard={form === "compact"}
              defaultLooks={settings.boardDefaultLooks}
              marksOffFace={offFace}
              gemDrain={gemDrain}
              tilt="host"
              eagerArt
              fetchPriority={inHand ? "high" : undefined}
            />
          </TermTips>
        )}
      </WoozyBlurProvider>

      {/* Everything below is a sibling of `.cf`, not inside it, so it stays clickable while the
          face has `pointer-events: none`. */}
      {catEars && <CatEars seed={card.instanceId} />}
      <CardMarks marks={marks} instanceId={card.instanceId} bareAura={brittleLast ? BRITTLE_LAST_COLOR : temporaryLast ? TEMPORARY_LAST_COLOR : undefined} />
      {/* R2321000: the counts cards on the field keep on the unit (Level Up!'s attacks). */}
      <Tallies tallies={tallies} instanceId={card.instanceId} />
      {bound !== null && <BoundChains bound={bound} instanceId={card.instanceId} />}
      {card.counteredOnPlay === true && (
        // R667: "don't play this" by shape as well as color. The film takes no pointer, and a click
        // or drag on the badge still reaches the card it sits in (countered.css).
        <span className="countered-warning" data-testid={testid.countered(card.instanceId)}>
          <BadgeBubble note={t(COUNTERED_NOTE)} className="countered-warning-badge" aria-hidden="true" title={t(COUNTERED_NOTE)} />
          <span className="countered-warning-sr">{t(COUNTERED_NOTE)}</span>
        </span>
      )}
      {card.alluredOnPlay === true && (
        // R10176000: a still ring, and a sparkle badge that passes its press on as the countered one does.
        <span className="allured-warning" data-testid={testid.allured(card.instanceId)} style={ALLURED_STYLE}>
          <BadgeBubble note={t(ALLURED_NOTE)} className="allured-warning-badge" aria-hidden="true" title={t(ALLURED_NOTE)}>
            <SparkIcon name="spark" />
          </BadgeBubble>
          <span className="allured-warning-sr">{t(ALLURED_NOTE)}</span>
        </span>
      )}
      {card.choicesTruncated === true && (
        // R90 (#992): legalActions lists a slice of this card's choice combinations, every pick among
        // them. A child of the root, so a click or drag on it reaches the card.
        <BadgeBubble note={t(CHOICES_TRUNCATED_NOTE)} className="choices-truncated-badge" data-testid={testid.choicesTruncated(card.instanceId)} title={t(CHOICES_TRUNCATED_NOTE)}>
          <span aria-hidden="true">⋯</span>
          <span className="choices-truncated-sr">{t(CHOICES_TRUNCATED_NOTE)}</span>
        </BadgeBubble>
      )}
      {/* #2267: the hint row takes no pointer event (handHints.css). #8624: the row reads the
          face this card already computed, so it crosses nothing on its own. */}
      {props.hintView !== undefined ? (
        <HandHints card={card} view={props.hintView} hints={props.hints} face={face} />
      ) : null}
      {position !== undefined && <span className="position-tag">{t(position)}</span>}
      <EventTag host={testId} animating={animatingEvent} />

      {counters?.plague !== undefined && (
        <BadgeBubble note={t("Plague Counters")} className="counter counter-plague" data-counter="plague" title={t("Plague Counters")}>
          {formatNumber(counters.plague)}
        </BadgeBubble>
      )}
      {counters?.grade !== undefined && (
        // R372: the grade by the letter the view names it with (E to S); the number is a fallback
        // for a view that names none.
        <BadgeBubble
          note={counters.gradeLetter === undefined ? t("Grade Counters") : t("Grade {letter}", { letter: counters.gradeLetter })}
          className="counter counter-grade"
          data-counter="grade"
          data-grade={counters.grade}
          data-grade-letter={counters.gradeLetter}
          title={counters.gradeLetter === undefined ? t("Grade Counters") : t("Grade {letter}", { letter: counters.gradeLetter })}
        >
          {counters.gradeLetter ?? formatNumber(counters.grade)}
        </BadgeBubble>
      )}
      {counters?.burn !== undefined && (
        // R3540000: the Burn the Unit takes once at the end of the turn (R4154000; board.css `.counter-burn`).
        <BadgeBubble note={t("Burn Counters")} className="counter counter-burn" data-counter="burn" title={t("Burn Counters")}>
          {formatNumber(counters.burn)}
        </BadgeBubble>
      )}
      {counters?.toxic !== undefined && (
        // R3540000: and its Toxic (board.css `.counter-toxic`).
        <BadgeBubble note={t("Toxic Counters")} className="counter counter-toxic" data-counter="toxic" title={t("Toxic Counters")}>
          {formatNumber(counters.toxic)}
        </BadgeBubble>
      )}

      {props.unrevealed === true && (
        // R371: the tag says it in words and with the struck-through eye, never by color alone.
        <span className="unrevealed-tag" data-testid={testid.unrevealed(card.instanceId)} title={t(UNREVEALED_NOTE)}>
          <Icon name="eyeOff" />
          <span className="unrevealed-tag-text">{t(FACE_DOWN_TAG)}</span>
          <span className="unrevealed-tag-sr">{t(": your opponent can't see this card")}</span>
        </span>
      )}

      {props.unrevealed === true && props.revealAt !== undefined && (
        // R1046: the owner's own reveal timing, in the same words the picker used.
        <span className="reveal-at-badge" data-testid={testid.revealAt(card.instanceId)} title={t(REVEAL_AT_NOTE)}>
          <span className="reveal-at-badge-text">{t(REVEAL_AT_LABEL[props.revealAt] ?? "")}</span>
        </span>
      )}

      {spent && (
        // #258: the "can't act yet" cue (spent.ts says which units wear it, spent.css draws it).
        <BadgeBubble note={t(SPENT_NOTE)} className="spent-badge" title={t(SPENT_NOTE)}>
          <span aria-hidden="true">Zz</span>
          <span className="spent-badge-sr">{t(SPENT_NOTE)}</span>
        </BadgeBubble>
      )}

      {/* §3.2: the cards beneath a Stack pile are out of play, so the board shows a depth badge and no
          second card; a press opens the pile as a wheel, each card beneath as the view lists it (R10178000). */}
      {buried > 0 && <PileDepth buried={buried} beneath={unit?.beneath} top={face} className="buried-badge" />}

      {/* R384, R510: the card's Activate abilities, which the view lists on its controller's own
          view of a card acting on the field (ActivateControl.tsx). Nothing when it lists none.
          #2932: on a phone's field they stand in the zone's corner instead (FieldBadges, below). */}
      {offFace ? null : <ActivateControls card={unit ?? card} highlight={props.highlight} animating={props.animating} onClick={props.onClick} />}

      {onField ? info.badge?.(card) : null}
      <PopLayer pops={props.pops} />
      {targetOutcome !== undefined && testId !== undefined && (
        <AttackTargetPreview outcome={targetOutcome} target={testId} />
      )}
      {takenOutcome !== undefined && takenOutcome.taken > 0 && testId !== undefined && (
        <AttackTakenPreview outcome={takenOutcome} attacker={testId} />
      )}
      {splash !== undefined && testId !== undefined && <AttackSplashPreview hit={splash} unit={testId} />}
    </div>
  );

  // The overlay is a sibling of the root, never its child, so the root's handlers never see an event from
  // inside a preview or a sheet. #258: so is the switch (⟳): a full 44 px target (board.css), never rotated by DEF.
  // #2932: and so, on a phone's field, are the Activate control and the keyword marks (FieldBadges.tsx).
  // R1313000, R1655000: the viewer's own card's overlay prints its full art and cosmetics; R1834004: another
  // seat's card wears that seat's loadout.
  return (
    <TheirCopy loadout={theirs}>
      {root}
      {offFace && (
        <FieldBadges
          card={unit ?? card}
          unit={unit}
          keywords={face.keywords}
          words={face.keywordWords}
          join={face.keywordJoin}
          highlight={props.highlight}
          animating={props.animating}
          onClick={props.onClick}
        />
      )}
      {props.switchTarget === true && mode === "cards" && unit !== undefined && unit !== null && (
        <SwitchButton
          instanceId={unit.instanceId}
          reason={unit.switchReason}
          highlight={props.highlight}
          animating={props.animating}
          onClick={props.onClick}
        />
      )}
      <OwnCopy own={worn}>{inspect.overlay}</OwnCopy>
    </TheirCopy>
  );
}

/**
 * #3633: the keys of the board's `animating` map a card's tree reads: its own testid, its unit's `card-`
 * one (its Activate controls flash on it) and its switch's. A queue step hands every card a new map; a
 * card whose keys all name what they named draws nothing new.
 */
export function cardAnimatingKeys(props: Pick<CardProps, "testId" | "card" | "unit">): string[] {
  const keys = props.testId === undefined ? [] : [props.testId];
  const instanceId = (props.unit ?? props.card)?.instanceId;
  if (instanceId !== undefined) keys.push(testid.card(instanceId), testid.switchPosition(instanceId));
  return keys;
}

/** Equal plain data: what a parent builds inline for a card on each render (its target, pops, back and counters). */
export function sameData(a: unknown, b: unknown): boolean {
  if (Object.is(a, b)) return true;
  if (typeof a !== "object" || typeof b !== "object" || a === null || b === null || Array.isArray(a) !== Array.isArray(b)) return false;
  const left = a as Record<string, unknown>;
  const right = b as Record<string, unknown>;
  const keys = Object.keys(left);
  return keys.length === Object.keys(right).length && keys.every((key) => Object.hasOwn(right, key) && sameData(left[key], right[key]));
}

/**
 * #3633: whether a card would draw what it drew. Every prop is the same object as before, but for the
 * `animating` map, of which only `cardAnimatingKeys` count, and the inline data and hint inputs a parent
 * builds anew on every render, which count by what they hold. Without it every queue step drew every
 * card on the board again, the slowest work of a throttled phone's frame (R3351000). #3609: `highlight`
 * counts by the card's own slice of it (cardHighlight.ts).
 */
export function sameCardProps(prev: Readonly<CardProps>, next: Readonly<CardProps>): boolean {
  const keys = new Set([...Object.keys(prev), ...Object.keys(next)] as (keyof CardProps)[]);
  for (const key of keys) {
    const a = prev[key];
    const b = next[key];
    if (Object.is(a, b)) continue;
    switch (key) {
      case "animating":
        if (cardAnimatingKeys(next).some((id) => prev.animating?.get(id) !== next.animating?.get(id))) return false;
        continue;
      case "hintView":
      case "hints":
        // #8624: the row's inputs from `Hand`. They count by what they hold — `hintView` stays the
        // same object while the viewer's Trades do (#3609), and two hint lists with the same
        // entries draw the same pips — so a queue step that changes neither draws no card again
        // (and crosses the face model nothing more).
        if (!sameData(a, b)) return false;
        continue;
      case "highlight":
        if (!sameHighlightAt(prev.highlight, next.highlight, { testId: next.testId, instanceId: (next.unit ?? next.card)?.instanceId })) return false;
        continue;
      case "target":
      case "pops":
      case "faceDown":
      case "counters":
        if (!sameData(a, b)) return false;
        continue;
      default:
        return false;
    }
  }
  return true;
}

export default memo(Card, sameCardProps);

function SwitchButton({
  instanceId,
  reason,
  highlight,
  animating,
  onClick,
}: {
  instanceId: string;
  /** R3821000: the engine's reason the viewer's own unit cannot switch now (`UnitView.switchReason`). */
  reason: string | undefined;
  highlight?: Highlight;
  animating?: AnimatingMap;
  onClick?: (target: ClickTarget) => void;
}): ReactElement {
  const testId = testid.switchPosition(instanceId);
  const legal = isLegal(highlight, testId);
  // R3821000: a greyed switch names the engine's reason, in its accessible name and its tooltip.
  const name = t("Switch position");
  const label = legal || reason === undefined ? name : t("{name}: {reason}", { name, reason: t(reason) });
  return (
    <button
      type="button"
      className="switch-button"
      data-testid={testId}
      data-legal={legalAttr(legal)}
      data-selected={isSelected(highlight, testId) ? "true" : undefined}
      data-animating={animating?.get(testId)}
      aria-disabled={legal ? undefined : "true"}
      tabIndex={legal ? undefined : -1}
      title={label}
      aria-label={label}
      onClick={(event) => {
        event.stopPropagation();
        // R6987000: a greyed switch is no real `disabled` button, so its press arrives; `onClickTarget` answers it
        // with the engine's reason and sends nothing (R3768000's pattern), and it stays out of the tab order.
        onClick?.({ on: "switch", instanceId });
      }}
    >
      <span className="switch-glyph" aria-hidden="true">
        ⟳
      </span>
    </button>
  );
}
