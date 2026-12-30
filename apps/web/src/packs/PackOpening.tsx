// The pack-opening scene and the card packs panel (#1308, §14.3, §14.4), on the Shop screen; the odds
// and the pity counters are the Purchases page's (#1651).
//
// THE SERVER DECIDES (rule 7). `PackScene` never rolls: it draws the slots `POST /api/packs/open` already
// settled. The pack may be placed and its crimp torn before that answer, but no slot, bar or rarity tell shows
// before the tear plays over it (R10189000); skip-all, the holds and the flips only choose how fast the answer
// is shown, and reduced motion shows it
// at once. Open all is one `POST /api/packs/open-all` per up to `PACKS_OPEN_ALL_BATCH` packs (R3212000,
// R7052000), whose openings the scene shows one pack at a time, sending nothing more. The token bars
// (`OpeningBars`, §14.5) play once every card shows (R1953000, R1999000). A new cosmetic offers Equip
// (R1955000), a portrait's none. The scene is a modal overlay (#1757).
//
// THE ALTAR (R10189000, `PackAltar.tsx`): the pack waits in the room's tray, and placing it on the altar, by a drag, a
// tap or the keyboard, is the one spend. It rests there while the server answers, tears, and its cards fly out into a
// ring; the finish button dissolves them and the next held pack comes forward.
//
// ONE SPEND AT A TIME (R2378000): while any spend of the tab is out (`net/spending.ts`), Open, Open
// all, the sealed pack, Reveal all and Next pack wait, disabled (`economy/spend.css`).

import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type MouseEvent,
  type PointerEvent,
  type ReactElement,
} from "react";
import { createPortal } from "react-dom";

import { CATALOG } from "@jackioh/cards";
import { PACKS_OPEN_ALL_BATCH } from "@jackioh/server-config";

import { CardBack, CardFace, FullScreenArt, faceModel, useFullScreenTrigger } from "../cards/index.ts";
import { cardsWord } from "../game/countWords.ts";
import { CardDetail } from "../cards/inspect/CardDetail.tsx";
import { readerName } from "../cards/chinese.ts";
import { WhenEngineReady } from "../wasm/WhenEngineReady.tsx";
import { useModalOverlay } from "../cards/inspect/store.ts";
import { pointerFrames } from "../cards/pointerFrame.ts";
import { CosmeticLook, hasLook } from "../collection/CosmeticLook.tsx";
import EquipButton from "../collection/EquipButton.tsx";
import { flightsOf, mergeOpeningBars } from "../economy/bars.ts";
import OpeningBars from "../economy/OpeningBars.tsx";
import "../economy/spend.css";
import { resolveAnchor } from "../fx/anchors.ts";
import { FX_DEFAULT_SEED, FX_INTENSITY_SCALE } from "../fx/constants.ts";
import { capacityFor, createFxDirector, type FxDirector } from "../fx/director.ts";
import { defaultNow, defaultVisibility } from "../fx/FxLayer.tsx";
import { useFxSettings } from "../fx/settings.ts";
import { createSurface } from "../fx/surface.ts";
import type { FxShakeSink } from "../fx/types.ts";
import { reducedMotionNow } from "../game/animations.ts";
import { DialogClose } from "../game/Dialog.tsx";
import { formatNumber, t } from "../i18n/i18n.ts";
import {
  getCollection,
  getPacks,
  keptPaths,
  openAllPacks,
  openPack,
  type BoughtPackResponse,
  type CollectionResponse,
  type OpenedPackResponse,
  type PacksResponse,
} from "../net/api.ts";
import { cachedRead, forgetRead } from "../net/readCache.ts";
import { focusedByKeyboard } from "../focusedByKeyboard.ts";
import { spendOutNow, useSpendOut } from "../net/spending.ts";
import { markNewLevels } from "../collection/newLevels.ts";
import GrantReveal, { type GrantItem } from "../economy/GrantReveal.tsx";
import { useSetting } from "../settings/store.ts";
import { isPerCardKind, withBought } from "../shop/shop.ts";
import { sharedHaptics } from "../haptics/haptics.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { COSMETICS } from "../wire/generated/cosmetics.ts";
import { useToastClearance } from "../toast/Toast.tsx";
import {
  GRANT_TAKEOVER_SHORT_MS,
  PACK_ALTAR_DRAIN_MS,
  PACK_ALTAR_REST_MS,
  PACK_CHARGE_SCALE,
  PACK_CHARGE_SETTLE_MS,
  PACK_CHARGE_SHAKE_PX,
  PACK_CHARGE_TICK_MS,
  PACK_DEAL_FLIGHT_MS,
  PACK_DEAL_MS,
  PACK_DEAL_STAGGER_MS,
  PACK_DISSOLVE_MS,
  PACK_FLIP_MS,
  PACK_HAUL_STAGGER_FACES,
  PACK_HAUL_STAGGER_MS,
  PACK_HEAP_CARDS,
  PACK_HEAP_MS,
  PACK_LIFT_SLOP_PX,
  PACK_MYTHIC_SWEEP_MS,
  PACK_RARE_COOL_MS,
  PACK_RARE_EDGE_MS,
  PACK_RARE_CHARGE_MS,
  PACK_RARE_FACE_MS,
  PACK_RARE_TURN_MS,
  PACK_SLOT_HOVER_SCALE,
  PACK_SLOT_LIFT_MS,
  PACK_SLOT_LIFT_PX,
  PACK_STAMP_FROM_SCALE,
  PACK_STAMP_MS,
  PACK_TEAR_COMMIT_FRACTION,
  PACK_TEAR_FEEDBACK_STEP,
  PACK_TEAR_MS,
  RARITY_ORDER,
  bestRarity,
  bestRaysCues,
  chargeCues,
  chargeMomentFor,
  haulEntries,
  haulTally,
  holdMsFor,
  holdsToFlip,
  legendaryFlareCues,
  moteCues,
  packBurstCues,
  packName,
  packProgress,
  packTestid,
  playAltar,
  playChargeRiser,
  playPackHum,
  playStamp,
  playStinger,
  playTearFinish,
  playTearGrain,
  progressWords,
  revealCues,
  slotOutcome,
  withOpening,
} from "./packs.ts";
import { PackAltar, PackRoomTray, PackRoomWall } from "./PackAltar.tsx";
import PackObject from "./PackObject.tsx";
import { messageOf } from "../net/errors.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import HeldPacksTray, { closeTray, selectTray, useTray } from "./HeldPacksTray.tsx";
import "./packs.css";

const NO_SHAKE: FxShakeSink = { apply: () => undefined, clear: () => undefined };

type PackTearPhase = "sealed" | "tracking" | "finishing" | "waiting";
/** `spend`: this drag's commit is the spend, a refused pack's retry; a resting pack's was spent as it was placed. */
type TearDrag = { pointerId: number; lastX: number; travel: number; width: number; spend: boolean };
/** R10189000: a press on the pack in the tray, a drag once it has `moved`. */
type Lift = { pointerId: number; startX: number; startY: number; moved: boolean };

const NO_PACKS: PacksResponse["unopened"] = [];

function centerOf(element: Element): { x: number; y: number } {
  const box = element.getBoundingClientRect();
  return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
}

/**
 * R3349000: a slot's cosmetic roll as a reveal item, the card wearing it where the cosmetic goes on a card
 * (a level, foil, finish or border) and no card where it is the account's (a playmat, a portrait, a card
 * back): the slot's card is then only the one pulled, and the reveal and the Collection's "new" mark must
 * not name it. A cosmetic the registry does not know has no look to reveal.
 */
function revealOf(slot: OpenedPackResponse["slots"][number]): GrantItem | null {
  const grant = slot.grant;
  if (grant.kind !== "cosmetic") return null;
  const kind = COSMETICS.find((entry) => entry.id === grant.cosmeticId)?.kind;
  if (kind === undefined) return null;
  return {
    cosmeticId: grant.cosmeticId,
    cardId: isPerCardKind(kind) ? slot.cardId : null,
    rarity: grant.cosmeticRarity,
    below: grant.below,
  };
}

/**
 * R5570000: the face a slot's look draws in: a per-card cosmetic's look in the card's place, else the
 * card itself. Shared by the slots grid and the haul, so both show the same face.
 */
function lookOf(slot: OpenedPackResponse["slots"][number]): string | null {
  const cosmetic = slot.grant.kind === "cosmetic" ? slot.grant : null;
  return cosmetic !== null && hasLook(cosmetic.cosmeticId, slot.cardId) ? cosmetic.cosmeticId : null;
}

function PackSlotFace({
  slot,
  look,
  labeled,
  newDelayMs,
}: {
  slot: OpenedPackResponse["slots"][number];
  look: string | null;
  /** R10191000: whether the new-card outline names itself (the haul, which has no stamp) or stays silent (a slot, whose stamp already says it). */
  labeled: boolean;
  /** R10191000: how long the outline waits before fading in; null leaves the sheet's default. */
  newDelayMs: number | null;
}): ReactElement {
  const def = CATALOG[slot.cardId];
  const [detailOpen, setDetailOpen] = useState(false);
  const fs = useFullScreenTrigger(
    {
      defId: slot.cardId,
      rarity: slot.rarity,
      printedRarity: def?.printedRarity,
      // A dropped cosmetic's look that is a full-art level opens as a Mythic does.
      level: look,
      name: def ? readerName(def) : slot.cardId,
    },
    {
      onTouchHold: () => setDetailOpen(true),
    },
  );
  return (
    <div className="pack-slot__face" {...fs.handlers}>
      {/* The shop never waits for the module (#1577), and a face is worked out by it (#778). */}
      <WhenEngineReady>
        {() =>
          look === null ? (
            <CardFace face={faceModel({ defId: slot.cardId, def: CATALOG[slot.cardId], radiant: false })} />
          ) : (
            <CosmeticLook id={look} cardId={slot.cardId} />
          )
        }
      </WhenEngineReady>
      {/* R10191000: a new card keeps a lasting outline on its face, fading in after the stamp lands and
          then staying, so the new ones are still findable once every card is up. */}
      {slot.grant.kind === "card" ? (
        <span
          className="pack-slot__new"
          {...(labeled ? { role: "img" as const, "aria-label": t("New card") } : { "aria-hidden": true as const })}
          style={newDelayMs === null ? undefined : ({ "--pack-new-delay-ms": `${String(newDelayMs)}ms` } as CSSProperties)}
        />
      ) : null}
      {detailOpen && def ? <CardDetail def={def} onClose={() => setDetailOpen(false)} /> : null}
    </div>
  );
}

export type PackSceneProps = {
  /** R10189000: the pack brought forward; null once none is held, the empty altar. */
  pack: string | null;
  /** The packs of its kind the tray holds, this one included until it is placed. */
  held?: number;
  /** The other held kinds, and what brings one of them forward. */
  others?: PacksResponse["unopened"];
  onPick?: (pack: string) => void;
  /** The server's answer once it has given one; pulls and tells stay hidden until then. */
  opened: OpenedPackResponse | null;
  busy: boolean;
  /** R5571000: the collection as it stood when the cards were dealt; null: stamps show, progress lines do not. */
  collection?: CollectionResponse | null;
  error: string | null;
  /** R7052000: the packs an Open all had still to open when `error` stopped it; absent: the line shows no count. */
  unopenedLeft?: number | undefined;
  left: number;
  /** R5570000: every opening of the batch the server answered, in pack order; empty for a single pack (no haul). */
  batch: OpenedPackResponse[];
  onTear: () => void;
  onNext: () => void;
  /** R10189000: the last pack's cards are done with: back to the room. A scene in no room closes. */
  onDone?: () => void;
  onClose: () => void;
};

export function PackScene({
  pack,
  held = 1,
  others = NO_PACKS,
  onPick = () => undefined,
  opened,
  busy,
  error,
  unopenedLeft,
  left,
  batch,
  collection = null,
  onTear,
  onNext,
  onClose,
  onDone = onClose,
}: PackSceneProps): ReactElement {
  const [fx] = useFxSettings();
  const panelReduces = useSetting("reduceMotion");
  // R7325000: the toasts' stack sits above the pack's answers where they stick to a phone's foot.
  const clearOfToasts = useToastClearance("bottom");
  const reduced = panelReduces || reducedMotionNow(fx);
  const fxOn = !reduced && fx.intensity !== "off";
  const intensity: number = FX_INTENSITY_SCALE[fx.intensity];

  // R10189000: where the pack is, and whether its rest there is over. A scene mounted on an answer or a refusal has both
  // behind it.
  const [placed, setPlaced] = useState(opened !== null || error !== null);
  const [rested, setRested] = useState(placed);
  const [grip, setGrip] = useState<"none" | "pressed" | "dragging">("none");
  const [focused, setFocused] = useState(false);
  // R10189000: the cards are in their places, no longer flying out.
  const [landed, setLanded] = useState(false);
  const [dissolving, setDissolving] = useState(false);
  const [tearPhase, setTearPhase] = useState<PackTearPhase>("sealed");
  const [tearProgress, setTearProgress] = useState(0);
  const [tearDurationMs, setTearDurationMs] = useState(PACK_TEAR_MS);
  const [takeover, setTakeover] = useState(true);
  // R3349000: the roll whose reveal plays over the scene, queued by its slot's flip; reduced motion and Reveal all
  // deal every slot face-up at once, skipping the Mythic takeover, so they flip nothing.
  const [reveals, setReveals] = useState<GrantItem[]>([]);
  const [skipped, setSkipped] = useState(false);
  const [flipped, setFlipped] = useState<ReadonlySet<number>>(new Set());
  const [holding, setHolding] = useState<number | null>(null);
  // R5573000: a running hold's charge, 0 to 1 over the rarity's hold, null when no hold runs.
  const [charge, setCharge] = useState<number | null>(null);
  // R5573000: an early release's settle, its slot and the charge it eases back from; null when none runs.
  const [settling, setSettling] = useState<{ index: number; charge: number } | null>(null);
  // R10191000: the Rare slots turned by hand whose white-hot turn still owns them (the sheet's attribute,
  // kept while mounted so Reveal all never replays one), and the ones whose faces have cooled (whose stamp,
  // outcome line and Equip may show).
  const [rareTurn, setRareTurn] = useState<ReadonlySet<number>>(new Set());
  const [rareCooled, setRareCooled] = useState<ReadonlySet<number>>(new Set());
  // R10191000: a Rare turn's pending wake: the timer cooling its face, and the cosmetic roll waiting on it.
  const pendingRare = useRef<{ index: number; item: GrantItem | null; timer: number }[]>([]);
  // R10191000: whether this scene's haul starts as a heap: decided once, when the haul first shows —
  // offered only in full motion, so motion restored later with the haul up starts none.
  const [heapDecision, setHeapDecision] = useState<boolean | null>(null);
  const [heapDone, setHeapDone] = useState(false);
  const heapButtonRef = useRef<HTMLButtonElement | null>(null);
  // R5570000: the pack Skip to haul was pressed on; comparing by identity leaves haul mode on a
  // newly shown pack with no effect.
  const [haulFor, setHaulFor] = useState<OpenedPackResponse | null>(null);
  // R5627000: Skip to haul pressed on a sealed pack: the shown opening lands straight in the haul.
  const [sealedHaul, setSealedHaul] = useState(false);
  // R5568000: a press after a refusal starts a plain tear; the refusal stays in `error` until the next request,
  // so the press hides it, and it shows again only on a new answer.
  const [retrying, setRetrying] = useState(false);
  const [answerSeen, setAnswerSeen] = useState({ error, opened });
  if (answerSeen.error !== error || answerSeen.opened !== opened) {
    setAnswerSeen({ error, opened });
    setRetrying(false);
    if (error !== null && opened === null) setRested(true);
  }
  const refused = error !== null && !retrying;
  // A part-refused Open all's words show beside its openings (R7052000), whose pack tears as any other.
  const resealed = refused && opened === null;
  const spendOut = useSpendOut();

  const chargeTimer = useRef<number | null>(null);
  const settleTimer = useRef<number | null>(null);
  const finishTimer = useRef<number | null>(null);
  const restTimer = useRef<number | null>(null);
  const dissolveTimer = useRef<number | null>(null);
  const drag = useRef<TearDrag | null>(null);
  const lift = useRef<Lift | null>(null);
  const packRef = useRef<HTMLButtonElement | null>(null);
  const roomRef = useRef<HTMLDivElement | null>(null);
  const slotsRef = useRef<HTMLDivElement | null>(null);
  /** Where the pack was let go, for its slide into the socket. */
  const placedFrom = useRef<{ x: number; y: number } | null>(null);
  const feedbackStep = useRef(0);
  const committed = useRef(false);
  const suppressClick = useRef(false);
  const stung = useRef(false);
  const flared = useRef(false);
  // R5572000: whether this opening's best-rarity rays have played; reset per answer.
  const rayed = useRef(false);
  // R5569000: the sealed back the pointer or focus is humming on; one bounded swell per hover session.
  const humming = useRef<number | null>(null);
  const director = useRef<FxDirector | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const domRef = useRef<HTMLDivElement | null>(null);
  const sceneRef = useRef<HTMLDivElement | null>(null);

  useModalOverlay(onClose, sceneRef, !busy);

  // The director lives exactly as long as the canvas and the DOM root it draws into (FxLayer's).
  useLayoutEffect(() => {
    if (!fxOn) return undefined;
    const surface = createSurface(canvasRef.current!);
    const created = createFxDirector({
      surface,
      domRoot: domRef.current!,
      now: defaultNow,
      frames: pointerFrames(),
      visibility: defaultVisibility(),
      measure: resolveAnchor,
      shakeSink: NO_SHAKE,
      seed: FX_DEFAULT_SEED,
      capacity: capacityFor(window.innerWidth),
    });
    director.current = created;
    return () => {
      if (director.current === created) director.current = null;
      created.dispose();
      surface?.dispose();
    };
  }, [fxOn]);

  const endLift = (): void => {
    lift.current = null;
    setGrip("none");
  };

  // R10189000: the pack goes on the altar. The caller spends.
  const putOnAltar = (): void => {
    endLift();
    if (packRef.current !== null) placedFrom.current = centerOf(packRef.current);
    setPlaced(true);
  };

  // R10189000: placing the pack is the spend. Its rest runs from here, whatever the server takes to answer.
  const place = (dragged: boolean): void => {
    if (placed || busy || spendOutNow()) return;
    putOnAltar();
    onTear();
    if (reduced) {
      setRested(true);
      return;
    }
    playAltar("drop");
    if (!dragged && fxOn) director.current?.play(moteCues(packTestid.roomSpot, intensity));
    restTimer.current = window.setTimeout(() => {
      restTimer.current = null;
      setRested(true);
    }, PACK_ALTAR_REST_MS);
  };

  // The slide starts where the pack was let go, read before the paint that would show it in the socket.
  useLayoutEffect(() => {
    const from = placedFrom.current;
    placedFrom.current = null;
    if (!placed || from === null || packRef.current === null) return;
    const to = centerOf(packRef.current);
    packRef.current.style.setProperty("--place-x", `${String(from.x - to.x)}px`);
    packRef.current.style.setProperty("--place-y", `${String(from.y - to.y)}px`);
  }, [placed]);

  // Back to sealed for a retry or a canceled press: the gesture state, and a refused Reveal all or Skip to haul, asked
  // for again.
  const resetTear = useCallback((): void => {
    if (finishTimer.current !== null) window.clearTimeout(finishTimer.current);
    finishTimer.current = null;
    drag.current = null;
    feedbackStep.current = 0;
    committed.current = false;
    suppressClick.current = false;
    setSkipped(false);
    setSealedHaul(false);
    setTearDurationMs(PACK_TEAR_MS);
    setTearProgress(0);
    setTearPhase("sealed");
  }, []);

  // A move that arrives after the scene spent elsewhere (Reveal all) or answered only drops the
  // stale drag: the request state it did not set (`skipped`) outlives it, so the answer still shows.
  const abandonDrag = useCallback((): void => {
    drag.current = null;
    feedbackStep.current = 0;
    committed.current = false;
    suppressClick.current = false;
    setTearDurationMs(PACK_TEAR_MS);
    setTearProgress(0);
    setTearPhase("sealed");
  }, []);

  const finishTear = useCallback(
    (fromProgress: number, spend: boolean): void => {
      if (committed.current) return;
      committed.current = true;
      if (spend) onTear();
      if (reduced) return;

      const from = Math.min(1, Math.max(0, fromProgress));
      const duration = PACK_TEAR_MS * (1 - from);
      playTearFinish(from);
      sharedHaptics().moment("packTearCommit");
      // R10190000: the burst answers the tear, in the pack's own look, past its edges. Skip, haul
      // and reduced paths never reach a commit, so they play nothing, and a Reveal all mid-tear takes away the
      // pack the burst is anchored to; Low graphics holds intensity off (`fxOn` false), as R5128000 asks.
      if (fxOn && pack !== null) director.current?.play(packBurstCues(pack, packTestid.object, intensity, duration));
      if (finishTimer.current !== null) window.clearTimeout(finishTimer.current);
      setTearDurationMs(duration);
      setTearProgress(1);
      setTearPhase("finishing");
      finishTimer.current = window.setTimeout(() => {
        finishTimer.current = null;
        setTearPhase("waiting");
      }, duration);
    },
    [fxOn, intensity, onTear, pack, reduced],
  );

  // An answer still gets the accessible canned tear once the pack has rested (R10189000); an in-flight tracked tear
  // keeps its progress and uses the answer once complete.
  // R5627000: a pack Skip to haul was pressed on while sealed is never torn; the haul takes only its opening.
  useEffect(() => {
    if (opened === null || reduced || skipped || sealedHaul || !rested || tearPhase !== "sealed") return undefined;
    const timer = window.setTimeout(() => {
      // A press made while motion was reduced committed without a visual timer; if the setting was restored
      // before its answer, that answer starts the canned tear from a fresh guard.
      if (committed.current) committed.current = false;
      finishTear(0, false);
    });
    return () => {
      window.clearTimeout(timer);
    };
  }, [finishTear, opened, reduced, rested, skipped, sealedHaul, tearPhase]);

  // A refusal cancels the autonomous finish. The phase/progress below derive the spring-back from `error`; the
  // next press resets the rest of the state, leaving the pack sealed so a later skip-all is asked for again,
  // and hides the refusal (`retrying`) so the retry drag tears under the finger like the first. A part-refused Open
  // all has openings to show: a tear under way over them goes on.
  useEffect(() => {
    if (error === null || opened !== null) return;
    if (finishTimer.current !== null) {
      window.clearTimeout(finishTimer.current);
      // R10190000: a tear refused before it ends is taken back, its burst with it.
      director.current?.clear();
    }
    finishTimer.current = null;
    drag.current = null;
    feedbackStep.current = 0;
    committed.current = false;
    suppressClick.current = false;
  }, [error, opened]);

  useEffect(() => {
    if (opened === null || !(reduced || skipped) || stung.current) return;
    stung.current = true;
    playStinger(bestRarity(opened.slots));
    // R5571000: Reveal all and reduced motion deal every slot face-up, so one stamp sound covers every NEW card.
    // R5626000: only when a card slot is still face down; hand-flipped cards played their own stamp in `reveal`,
    // and reduced motion flips nothing so its one stamp stays.
    if (opened.slots.some((slot, index) => slot.grant.kind === "card" && !flipped.has(index))) playStamp();
  }, [opened, reduced, skipped, flipped]);

  // R10191000: a waiting Rare turn is dropped: Reveal all, a finish button, Skip to haul and unmount
  // never let one cool late or pop its roll over what came next.
  const clearPendingRare = useCallback((): void => {
    for (const pending of pendingRare.current) window.clearTimeout(pending.timer);
    pendingRare.current = [];
  }, []);

  useEffect(
    () => () => {
      if (chargeTimer.current !== null) window.clearInterval(chargeTimer.current);
      if (finishTimer.current !== null) window.clearTimeout(finishTimer.current);
      if (settleTimer.current !== null) window.clearTimeout(settleTimer.current);
      if (restTimer.current !== null) window.clearTimeout(restTimer.current);
      if (dissolveTimer.current !== null) window.clearTimeout(dissolveTimer.current);
      for (const pending of pendingRare.current) window.clearTimeout(pending.timer);
      pendingRare.current = [];
    },
    [],
  );

  const slots = opened?.slots ?? [];
  const shows = (index: number): boolean => reduced || skipped || flipped.has(index);
  const all = opened !== null && slots.every((_, index) => shows(index));
  // R5570000: the haul an Open all ends on. A single-pack open (`batch` of at most one) never shows one.
  const isBatch = batch.length > 1;
  // R5627000: Skip to haul is offered on any pack of the batch, sealed included, once the batch is
  // in hand; before the first tear the batch is empty, so it stays hidden.
  const haulable = isBatch;
  // R10191000: reduced motion turned on after a Rare turned leaves the plain face, its old back and white gone, and
  // motion turned back on never turns it again. Decided while rendering, like `heapDecision` below.
  if (reduced && rareTurn.size > 0) setRareTurn(new Set());
  // R10191000: a Rare still turning by hand; Reveal all cools every one at once.
  const turning = !skipped && [...rareTurn].some((index) => !rareCooled.has(index));
  // R10191000: the last pack's own haul waits for that turn, which needs its slot, so its roll never lands on a
  // running heap. Skip to haul waits for nothing.
  const haul =
    (haulFor !== null && haulFor === opened) ||
    (sealedHaul && opened !== null) ||
    (isBatch && left === 0 && all && !turning);
  // R5627000: the haul sweeps one merged answer over the openings whose bars have not played yet: the shown pack
  // onward, or the next when every card showed on its own screen (never a pack that landed straight in the haul).
  // An empty slice means no merge: the shown pack's bars rest where they are.
  const unplayedBars =
    haul && opened !== null
      ? batch.slice(batch.indexOf(opened) + (all && !sealedHaul ? 1 : 0)).map((opening) => opening.bars)
      : [];
  const mergedBars = unplayedBars.length > 0 ? mergeOpeningBars(unplayedBars) : null;
  const entries = haul ? haulEntries(batch) : [];
  const tally = haul ? haulTally(batch) : null;
  // R10191000: an Open all's cards land as a heap first, with the total in front, for a short beat, then
  // deal into the haul. The haul stays mounted whole from the first frame (held, with no animation) so its
  // order, tally and faces are the same during the heap and after it; a press skips the heap. Reduced motion
  // never shows it, and motion turned back on with the haul up starts none. The heap's clock waits while a
  // grant reveal is open over it.
  // Decided while rendering, like `answerSeen` above: once the haul first shows, the heap is offered
  // only in full motion, so motion restored later with the haul up starts none.
  if (haul && heapDecision === null) setHeapDecision(!reduced);
  const heapActive = haul && heapDecision === true && !heapDone;
  const endHeap = useCallback((): void => {
    const held = heapButtonRef.current !== null && document.activeElement === heapButtonRef.current;
    setHeapDone(true);
    // The heap held the focus, so it goes back to the scene's root with it.
    if (held) sceneRef.current?.focus({ preventScroll: true });
  }, []);
  useEffect(() => {
    if (!heapActive || reveals.length > 0) return undefined;
    const timer = window.setTimeout(() => {
      endHeap();
    }, PACK_HEAP_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [heapActive, reveals.length, endHeap]);
  useEffect(() => {
    if (heapActive && reveals.length === 0) heapButtonRef.current?.focus({ preventScroll: true });
  }, [heapActive, reveals.length]);
  // R3349000: a Mythic card pull tears the pack open into its takeover, closing to the grid on tap; reduced
  // motion keeps the instant all-revealed path, and Reveal all skips it.
  // R2785000: `bigMoments` off skips the takeover for the grid, short holds it briefly like GrantReveal's.
  const bigMoments = fx.bigMoments;
  const mythicFirst = opened === null ? -1 : opened.slots.findIndex((slot) => slot.rarity === "Mythic");
  const mythicSlot = mythicFirst >= 0 ? opened?.slots[mythicFirst] : undefined;
  const mythicDef = mythicSlot === undefined ? undefined : CATALOG[mythicSlot.cardId];
  const tearComplete = tearPhase === "waiting";
  const showTakeover =
    mythicSlot !== undefined &&
    mythicDef !== undefined &&
    tearComplete &&
    !reduced &&
    !skipped &&
    takeover &&
    bigMoments !== "off" &&
    !haul;
  // R5570000: the haul replaces the slots grid, the takeover and the pack actions.
  const showSlots = opened !== null && (reduced || skipped || tearComplete) && !showTakeover && !haul;

  // R10189000: Reveal all and reduced motion deal the cards in their places.
  const inPlace = landed || reduced || skipped;
  const dealing = showSlots && !inPlace;

  // Each card flies from the altar to its own place, measured before the first frame.
  useLayoutEffect(() => {
    if (!dealing || slotsRef.current === null) return;
    const altar = roomRef.current?.querySelector(`[data-testid="${packTestid.altar}"]`) ?? null;
    if (altar === null) return;
    const from = centerOf(altar);
    for (const slot of slotsRef.current.querySelectorAll<HTMLElement>(".pack-slot")) {
      const to = centerOf(slot);
      slot.style.setProperty("--deal-x", `${String(from.x - to.x)}px`);
      slot.style.setProperty("--deal-y", `${String(from.y - to.y)}px`);
    }
  }, [dealing]);

  useEffect(() => {
    if (!dealing) return undefined;
    const timer = window.setTimeout(() => {
      setLanded(true);
    }, PACK_DEAL_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [dealing]);

  // R2785000: a short Big moment holds the Mythic takeover briefly, then moves on; a tap moves on at once.
  useEffect(() => {
    if (!showTakeover || bigMoments !== "short") return undefined;
    const timer = window.setTimeout(() => {
      setTakeover(false);
    }, GRANT_TAKEOVER_SHORT_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [showTakeover, bigMoments]);

  // R3349000: a Legendary card pulled flares on its sealed tile once its tile has landed (R10189000: the flare is
  // drawn where the tile is as it plays), before any flip.
  useEffect(() => {
    if (!showSlots || !landed || reduced || skipped || opened === null || flared.current) return;
    flared.current = true;
    director.current?.play(
      opened.slots.flatMap((slot, slotIndex) =>
        slot.rarity === "Legendary" ? legendaryFlareCues(packTestid.slot(slotIndex), intensity) : [],
      ),
    );
  }, [showSlots, landed, reduced, skipped, opened, intensity]);

  // R5572000: the pack's best rarity, told honestly by the server's answer and by nothing before it.
  const best = opened === null ? null : bestRarity(opened.slots);
  // R5571000: the sets' progress from the collection snapshot, ticking up as each NEW card flips; Reveal all
  // and reduced motion deal every slot face-up, so every NEW card counts.
  const counted = skipped || reduced ? new Set(opened?.slots.keys() ?? []) : flipped;
  // R5626000: the earlier packs of the batch left their `card` grants behind, so each pack's `before`
  // counts them as owned. A reference miss (or no opening shown) passes none.
  const shownIndex = opened === null ? -1 : batch.indexOf(opened);
  const earlierCards =
    shownIndex < 0
      ? []
      : batch
          .slice(0, shownIndex)
          .flatMap((opening) => opening.slots.flatMap((slot) => (slot.grant.kind === "card" ? [slot.cardId] : [])));
  const progress = opened === null || pack === null ? [] : packProgress(collection, opened.slots, counted, pack, earlierCards);

  useEffect(() => {
    rayed.current = false;
  }, [opened]);

  // R5572000: a Legendary or Mythic pack's slow ray fan behind the pack, once the tear is done; ambient, so
  // `bigMoments` does not gate it, and never under reduced motion or at intensity off.
  useEffect(() => {
    if (opened === null || reduced || fx.intensity === "off" || rayed.current || !(tearComplete || skipped)) return;
    if (best !== "Legendary" && best !== "Mythic") return;
    rayed.current = true;
    director.current?.play(bestRaysCues(best, packTestid.scene));
  }, [opened, reduced, fx.intensity, tearComplete, skipped, best]);

  const reveal = (index: number): void => {
    const slot = slots[index];
    if (slot === undefined) return;
    setFlipped((before) => new Set(before).add(index));
    playStinger(slot.rarity);
    // R5573000: the flip lands heavier than the tear's spend point.
    sharedHaptics().moment("packFlipHeavy");
    // R10191000: a Rare turned by hand, with effects on, charges and turns white-hot over PACK_RARE_TURN_MS
    // instead of the plain flip: its state flips at the press, as today, and only the stamp, the outcome line,
    // the Equip and the cosmetic roll wait for the face to cool. Reveal all deals plain and never replays one.
    if (slot.rarity === "Rare" && fxOn && !skipped) {
      setRareTurn((before) => new Set(before).add(index));
      // R5571000: the stamp slams once the face has cooled. The sting and the haptic above stay at the press.
      if (slot.grant.kind === "card") playStamp(PACK_RARE_TURN_MS);
      // R3349000: the roll would hide the turn, so it waits for it; a second card turned meanwhile appends.
      const item = revealOf(slot);
      const timer = window.setTimeout(() => {
        pendingRare.current = pendingRare.current.filter((pending) => pending.timer !== timer);
        setRareCooled((before) => new Set(before).add(index));
        if (item !== null) setReveals((before) => [...before, item]);
      }, PACK_RARE_TURN_MS);
      pendingRare.current.push({ index, item, timer });
      // The burst waits for the face to turn in (R10191000's delay inside `revealCues`).
      director.current?.play(revealCues(slot.rarity, packTestid.slot(index), intensity));
      return;
    }
    // R5571000: a new card's stamp slams with one stamp sound.
    if (slot.grant.kind === "card") playStamp();
    // R3349000: a duplicate's roll reveals the card wearing its new level, by the level's own rarity.
    const item = revealOf(slot);
    // R10191000: a Rare's roll may already be open over a running hold, so this one plays after it.
    if (item !== null) setReveals((before) => [...before, item]);
    director.current?.play(revealCues(slot.rarity, packTestid.slot(index), intensity));
  };

  const endSettle = (): void => {
    if (settleTimer.current !== null) window.clearTimeout(settleTimer.current);
    settleTimer.current = null;
    setSettling(null);
  };

  // R5573000: letting go early leaves the card face down and settles it silently for PACK_CHARGE_SETTLE_MS from
  // its last charge. Only a running hold settles, so a later pointerleave leaves a settle alone; the riser
  // grain decays on its own.
  const cancelHold = (): void => {
    const timer = chargeTimer.current;
    if (timer !== null) window.clearInterval(timer);
    chargeTimer.current = null;
    setHolding(null);
    setCharge(null);
    if (timer === null || holding === null) return;
    endSettle();
    setSettling({ index: holding, charge: charge ?? 0 });
    settleTimer.current = window.setTimeout(() => {
      settleTimer.current = null;
      setSettling(null);
    }, PACK_CHARGE_SETTLE_MS);
  };

  // R5573000: holding an Epic-or-better card builds its charge 0 to 1 over the rarity's hold, then flips it
  // through `reveal`. Reveal all, a keyboard press, reduced motion and `bigMoments` off flip at once.
  const startHold = (index: number): void => {
    const slot = slots[index];
    const holdMs = slot === undefined ? null : holdMsFor(slot.rarity);
    if (slot === undefined || holdMs === null || reduced || skipped || bigMoments === "off") {
      if (slot !== undefined) reveal(index);
      return;
    }
    cancelHold();
    endSettle();
    setHolding(index);
    setCharge(0);
    const moment = chargeMomentFor(slot.rarity);
    if (moment !== null) sharedHaptics().moment(moment);
    // The completion lives in the same interval that reports the charge, so the 0-to-1 ramp and the
    // flip can never drift apart; each tick is one bounded riser grain, past the retrigger window.
    // R5573000: one short charge projectile per tick, so letting go early stops emission with it (no
    // `director.clear()`: that would also kill the ambient rays).
    let elapsed = 0;
    playChargeRiser(0);
    chargeTimer.current = window.setInterval(() => {
      elapsed += PACK_CHARGE_TICK_MS;
      const progress = Math.min(1, elapsed / holdMs);
      setCharge(progress);
      playChargeRiser(progress);
      if (fxOn) director.current?.play(chargeCues(slot.rarity, packTestid.slot(index), intensity));
      if (progress >= 1) {
        if (chargeTimer.current !== null) window.clearInterval(chargeTimer.current);
        chargeTimer.current = null;
        setHolding(null);
        setCharge(null);
        reveal(index);
      }
    }, PACK_CHARGE_TICK_MS);
  };

  const skipAll = (): void => {
    cancelHold();
    // R10191000: Reveal all deals plain: a waiting Rare turn cools at once with everything else.
    clearPendingRare();
    if (error !== null) resetTear();
    if (!placed) putOnAltar();
    setSkipped(true);
    if (opened === null) onTear();
  };

  // R5570000: Skip to haul shows the batch's haul at once, sending no request.
  // R5627000: on a sealed pack it takes the queued opening as `tear` does, landing straight in the haul.
  const goHaul = (): void => {
    cancelHold();
    // R10191000: a waiting Rare turn never pops its roll over the haul.
    clearPendingRare();
    if (opened !== null) {
      setHaulFor(opened);
      return;
    }
    if (!placed) putOnAltar();
    setSealedHaul(true);
    onTear();
  };

  // R10189000: the finish button's step, once the cards have dissolved. The cards come back if the step could not be
  // taken (another spend went out meanwhile), so they are never left dissolved.
  const steps = useRef({ onNext, onDone });
  useLayoutEffect(() => {
    steps.current = { onNext, onDone };
  });
  const finish = (step: "onNext" | "onDone"): void => {
    if (dissolving) return;
    // R10191000: a finish button drops a waiting Rare turn with the cards.
    clearPendingRare();
    if (reduced) {
      steps.current[step]();
      return;
    }
    setDissolving(true);
    dissolveTimer.current = window.setTimeout(() => {
      dissolveTimer.current = null;
      setDissolving(false);
      // R10191000: cards that come back show the stamp and Equip their dropped wake would have shown.
      setRareCooled(rareTurn);
      steps.current[step]();
    }, PACK_DISSOLVE_MS);
  };

  const capturePackPointer = (event: PointerEvent<HTMLButtonElement>): void => {
    if (typeof event.currentTarget.setPointerCapture !== "function") return;
    try {
      event.currentTarget.setPointerCapture(event.pointerId);
    } catch {
      // A pointer that is already gone cannot be captured, and a tap that short still places the pack.
    }
  };

  const releasePackPointer = (event: PointerEvent<HTMLButtonElement>): void => {
    if (typeof event.currentTarget.releasePointerCapture !== "function") return;
    try {
      event.currentTarget.releasePointerCapture(event.pointerId);
    } catch {
      // The browser may already have released capture as the pointer ended or the spend disabled the button.
    }
  };

  const onPackDown = (event: PointerEvent<HTMLButtonElement>): void => {
    // A short tracked drag's pointerup swallows its own synthetic click; on touch none fires, so the next
    // pointerdown disarms the flag first.
    suppressClick.current = false;
    if (!placed) {
      if (busy || spendOut || event.button > 0) return;
      lift.current = { pointerId: event.pointerId, startX: event.clientX, startY: event.clientY, moved: false };
      setGrip("pressed");
      capturePackPointer(event);
      return;
    }
    // R10189000: a resting pack's crimp tears under the finger, answered or not, and spends nothing more; a refused
    // pack's tears for its retry's spend (R5568000).
    const retry = error !== null && opened === null;
    // A refused Reveal all or Skip to haul left its bypass set; the retry's `resetTear` clears it.
    if (reduced) return;
    if (retry ? busy || spendOut : skipped || sealedHaul || tearPhase !== "sealed") return;
    const target = event.target instanceof HTMLElement ? event.target : null;
    if (target?.dataset.testid !== packTestid.tear) return;
    const object = target.closest(`[data-testid="${packTestid.object}"]`);
    const width = object?.getBoundingClientRect().width ?? 0;
    if (!(width > 0)) return;
    if (retry) {
      resetTear();
      setRetrying(true);
    }
    drag.current = { pointerId: event.pointerId, lastX: event.clientX, travel: 0, width, spend: retry };
    feedbackStep.current = 0;
    setTearProgress(0);
    setTearPhase("tracking");
    capturePackPointer(event);
  };

  /** Whether the scene moved on under a tear: Reveal all or Skip to haul was pressed, or a retry's spend went elsewhere. */
  const overtaken = (active: TearDrag): boolean =>
    skipped || sealedHaul || (active.spend && (busy || spendOut || opened !== null));

  const onLiftMove = (event: PointerEvent<HTMLButtonElement>, press: Lift): void => {
    const x = event.clientX - press.startX;
    const y = event.clientY - press.startY;
    if (!press.moved) {
      if (Math.hypot(x, y) <= PACK_LIFT_SLOP_PX) return;
      press.moved = true;
      setGrip("dragging");
      if (!reduced) playAltar("pickUp");
      if (fxOn) director.current?.play(moteCues(packTestid.roomSpot, intensity));
    }
    event.currentTarget.style.setProperty("--lift-x", `${String(x)}px`);
    event.currentTarget.style.setProperty("--lift-y", `${String(y)}px`);
  };

  /** Whether a pointer is over the altar's slab: the whole of it takes the pack, not the socket alone. */
  const overAltar = (event: PointerEvent<HTMLButtonElement>): boolean => {
    const box = roomRef.current?.querySelector(`[data-testid="${packTestid.altar}"]`)?.getBoundingClientRect();
    if (box === undefined || !(box.width > 0)) return false;
    return event.clientX >= box.left && event.clientX <= box.right && event.clientY >= box.top && event.clientY <= box.bottom;
  };

  const onPackMove = (event: PointerEvent<HTMLButtonElement>): void => {
    if (lift.current?.pointerId === event.pointerId) {
      onLiftMove(event, lift.current);
      return;
    }
    if (reduced) return;
    const active = drag.current;
    if (active === null || active.pointerId !== event.pointerId) return;
    if (overtaken(active)) {
      releasePackPointer(event);
      abandonDrag();
      return;
    }
    const moved = Math.abs(event.clientX - active.lastX);
    active.lastX = event.clientX;
    if (!(moved > 0)) return;
    active.travel += moved;
    const progress = Math.min(1, active.travel / active.width);
    setTearProgress(progress);

    const step = Math.floor((progress + Number.EPSILON) / PACK_TEAR_FEEDBACK_STEP);
    if (step <= feedbackStep.current) return;
    feedbackStep.current = step;
    playTearGrain(progress);
    if (progress >= PACK_TEAR_COMMIT_FRACTION) {
      // No click guard: `committed` already answers the drag's synthetic click with nothing.
      drag.current = null;
      releasePackPointer(event);
      finishTear(progress, active.spend);
    } else {
      sharedHaptics().moment("packTearTick");
    }
  };

  const onPackUp = (event: PointerEvent<HTMLButtonElement>): void => {
    const press = lift.current;
    if (press !== null && press.pointerId === event.pointerId) {
      releasePackPointer(event);
      endLift();
      // A press that never moved is a tap, and its click places the pack.
      if (!press.moved) return;
      suppressClick.current = true;
      if (overAltar(event) && !busy && !spendOutNow()) place(true);
      else if (!reduced) playAltar("returnToHand");
      return;
    }
    const active = drag.current;
    if (active === null || active.pointerId !== event.pointerId) return;
    drag.current = null;
    // Only a drag that tracked far enough to tick feedback swallows its synthetic click; a jittery tap still opens.
    const tracked = feedbackStep.current > 0;
    // A drag the scene spent elsewhere (Reveal all) or answered keeps the request state it did not set.
    if (!committed.current) {
      if (!active.spend || overtaken(active)) abandonDrag();
      else resetTear();
    }
    if (tracked) suppressClick.current = true;
    releasePackPointer(event);
  };

  const onPackCancel = (event: PointerEvent<HTMLButtonElement>): void => {
    if (lift.current?.pointerId === event.pointerId) {
      suppressClick.current = false;
      releasePackPointer(event);
      endLift();
      return;
    }
    const active = drag.current;
    if (active?.pointerId !== event.pointerId) return;
    suppressClick.current = false;
    releasePackPointer(event);
    if (!active.spend || overtaken(active)) abandonDrag();
    else resetTear();
  };

  const onPackClick = (event: MouseEvent<HTMLButtonElement>): void => {
    if (busy || spendOut || opened !== null) return;
    // R10189000: a tap on a resting pack does nothing.
    if (placed && error === null) return;
    // The click a drag ends in spends nothing, a refused pack's short one included.
    if (suppressClick.current && event.detail !== 0) {
      suppressClick.current = false;
      return;
    }
    if (error !== null) resetTear();
    suppressClick.current = false;
    if (placed) {
      // R10189000: a tap past a refusal is the retry's spend, as a drag past its threshold is: it
      // tears under the finger like the first, so the refusal hides for the tear (`retrying`).
      if (error !== null && opened === null) setRetrying(true);
      finishTear(0, true);
    } else place(false);
  };

  const visualPhase = resealed
    ? "sealed"
    : opened !== null && rested && tearPhase === "sealed" && !reduced
      ? "finishing"
      : tearPhase;
  const visibleProgress = resealed ? 0 : tearProgress;
  const hitState = visualPhase === "finishing" ? "tearing" : visualPhase;
  const objectState = visualPhase === "sealed" ? "idle" : visualPhase === "finishing" ? "tearing" : visualPhase;

  // R10189000: an answer that lands while the pack rests tells nothing: the tint, the glow and the bars wait for its tear.
  const told =
    opened !== null && (reduced || skipped || haul || visualPhase === "finishing" || visualPhase === "waiting");
  const shownBest = told ? best : null;
  // R10189000: a placed pack is this pack's own spend, its answer included. It stays out of the tab order but not
  // `disabled`, which would take the finger off its crimp; `disabled` is for another spend's (R2378000).
  const resting = placed && (busy || opened !== null);
  const inRoom = !showSlots && !showTakeover && !haul;

  const title = pack === null ? t("Card packs") : t("Opening {pack}", { pack: packName(pack) });
  const style = {
    "--pack-tear-ms": `${String(PACK_TEAR_MS)}ms`,
    "--pack-flip-ms": PACK_FLIP_MS,
    // R10189000: the altar's light, the cards' flight out of it, and their dissolve.
    "--pack-altar-drain-ms": `${String(PACK_ALTAR_DRAIN_MS)}ms`,
    "--pack-deal-ms": `${String(PACK_DEAL_FLIGHT_MS)}ms`,
    "--pack-deal-stagger-ms": `${String(PACK_DEAL_STAGGER_MS)}ms`,
    "--pack-dissolve-ms": `${String(PACK_DISSOLVE_MS)}ms`,
    // R5571000: the NEW stamp's slam length and start size.
    "--pack-stamp-ms": `${String(PACK_STAMP_MS)}ms`,
    "--pack-stamp-from": PACK_STAMP_FROM_SCALE,
    // R5573000: the held card's shake size and growth at full charge.
    "--pack-charge-shake-px": PACK_CHARGE_SHAKE_PX,
    "--pack-charge-scale": PACK_CHARGE_SCALE,
    // R10191000: the Rare turn's phases, and every back's hover growth.
    "--pack-rare-charge-ms": `${String(PACK_RARE_CHARGE_MS)}ms`,
    "--pack-rare-edge-ms": `${String(PACK_RARE_EDGE_MS)}ms`,
    "--pack-rare-face-ms": `${String(PACK_RARE_FACE_MS)}ms`,
    "--pack-rare-cool-ms": `${String(PACK_RARE_COOL_MS)}ms`,
    "--pack-rare-turn-ms": `${String(PACK_RARE_TURN_MS)}ms`,
    "--pack-slot-hover-scale": PACK_SLOT_HOVER_SCALE,
    // R5569000: the sealed backs' answer-gated rarity glow, lift and Mythic sweep.
    "--slot-glow-strength": intensity,
    "--pack-slot-lift-px": PACK_SLOT_LIFT_PX,
    "--pack-slot-lift-ms": `${String(PACK_SLOT_LIFT_MS)}ms`,
    "--pack-mythic-sweep-ms": `${String(PACK_MYTHIC_SWEEP_MS)}ms`,
    // R5570000: the haul faces' deal-in stagger.
    "--pack-haul-stagger-ms": `${String(PACK_HAUL_STAGGER_MS)}ms`,
  } as CSSProperties;

  return createPortal(
    <div
      className="pack-scene"
      data-testid={packTestid.scene}
      data-motion={reduced ? "reduce" : "full"}
      data-best={shownBest ?? undefined}
      data-hud={told ? "true" : undefined}
      data-stage={inRoom ? "room" : "table"}
      data-ring={showSlots ? "true" : undefined}
      data-dissolving={dissolving ? "true" : undefined}
      role="dialog"
      aria-modal="true"
      aria-label={title}
      ref={sceneRef}
      tabIndex={-1}
      style={style}
    >
      <h2 className="pack-scene__title">{title}</h2>

      <div className="pack-room" data-testid={packTestid.room} data-dim={inRoom ? undefined : "true"} ref={roomRef}>
        <PackRoomWall />
        {pack === null || !inRoom ? null : (
          <button
            type="button"
            ref={packRef}
            className="pack-hit"
            data-testid={packTestid.pack}
            data-state={hitState}
            data-spot={placed ? "altar" : "tray"}
            data-held={grip === "none" ? undefined : grip}
            data-best={shownBest ?? undefined}
            // A pack in hand stays enabled: a disabled button would never hear the finger lift.
            disabled={!resting && grip === "none" && (busy || spendOut)}
            aria-disabled={resting ? "true" : undefined}
            tabIndex={resting ? -1 : undefined}
            onClick={onPackClick}
            onPointerDown={onPackDown}
            onPointerMove={onPackMove}
            onPointerUp={onPackUp}
            onPointerCancel={onPackCancel}
            onFocus={(event) => {
              setFocused(focusedByKeyboard(event.currentTarget));
            }}
            onBlur={() => {
              setFocused(false);
            }}
          >
            <PackObject
              pack={pack}
              size="scene"
              state={objectState}
              tearProgress={visibleProgress}
              tearDurationMs={tearDurationMs}
              tearFrom={1 - tearDurationMs / PACK_TEAR_MS}
              testid={packTestid.object}
              glow={shownBest}
            >
              <span className="pack__hint">
                {busy || opened !== null || (placed && error === null)
                  ? t("Opening…")
                  : placed
                    ? t("Swipe or tap to open")
                    : t("Drag or tap to place")}
              </span>
            </PackObject>
          </button>
        )}
        <PackRoomTray
          pack={pack}
          waiting={held - (placed && opened === null ? 1 : 0)}
          away={placed}
          others={others}
          locked={placed || busy || spendOut || batch.length > 1}
          onPick={onPick}
          onShop={onClose}
        />
        <PackAltar lit={!placed && (grip !== "none" || focused)} empty={pack === null} />
        <span className="pack-room__dim" aria-hidden="true" />
      </div>

      {showTakeover && mythicSlot !== undefined ? (
        <div
          className="pack-takeover"
          data-testid={packTestid.takeover}
          data-card={mythicSlot.cardId}
          onClick={() => {
            setTakeover(false);
          }}
        >
          <FullScreenArt
            defId={mythicSlot.cardId}
            name={mythicDef === undefined ? mythicSlot.cardId : readerName(mythicDef)}
            onClose={() => {
              setTakeover(false);
            }}
          />
        </div>
      ) : null}

      {showSlots && opened !== null ? (
        <div className="pack-slots" data-testid={packTestid.slots} data-dealing={dealing ? "true" : undefined} ref={slotsRef}>
          {opened.slots.map((slot, index) => {
            const hold = holdsToFlip(slot.rarity);
            const shown = shows(index);
            // R5569000: only a sealed Legendary or Mythic back hums, and only with effects on.
            const hums = fxOn && (slot.rarity === "Legendary" || slot.rarity === "Mythic");
            const humEnd = (): void => {
              if (humming.current === index) humming.current = null;
            };
            // R1827000, R1833000: a dropped cosmetic shows its look in the card's place.
            const cosmetic = slot.grant.kind === "cosmetic" ? slot.grant : null;
            const look = lookOf(slot);
            // R5573000: the slot's charge while it holds, and its last one while an early release settles.
            const settleCharge = settling !== null && settling.index === index && !shown ? settling.charge : null;
            const slotCharge = holding === index && charge !== null ? charge : (settleCharge ?? 0);
            // R10191000: the Rare's white-hot turn owns this slot; Reveal all cools it at once with the rest.
            const turnsRare = rareTurn.has(index);
            const cooled = !turnsRare || skipped || rareCooled.has(index);
            return (
              <div
                key={index}
                className="pack-slot"
                data-testid={packTestid.slot(index)}
                data-rarity={slot.rarity}
                data-grant={slot.grant.kind}
                data-cosmetic-rarity={cosmetic?.cosmeticRarity}
                data-rare-turn={turnsRare ? "true" : undefined}
                data-revealed={shown ? "true" : "false"}
                data-holding={holding === index ? "true" : undefined}
                // R5573000: the hold's charge, 0 to 1, which the sheet's shake and glow read.
                data-charge={holding === index && charge !== null ? charge.toFixed(2) : undefined}
                data-settling={settleCharge === null ? undefined : "true"}
                style={{ "--charge": slotCharge, "--deal-index": index } as CSSProperties}
                data-flare={slot.rarity === "Legendary" && landed && !shown ? "true" : undefined}
              >
                {shown ? (
                  <>
                    <PackSlotFace
                      slot={slot}
                      look={look}
                      labeled={false}
                      newDelayMs={turnsRare ? PACK_RARE_TURN_MS + PACK_STAMP_MS : PACK_STAMP_MS}
                    />
                    {/* R10191000: the Rare's old back, a decorative layer over its turning face, and the
                        white it cools from: neither hears the pointer nor joins the accessible tree. */}
                    {turnsRare ? (
                      <span className="pack-slot__past" aria-hidden="true">
                        <CardBack />
                      </span>
                    ) : null}
                    {turnsRare ? <span className="pack-slot__white" aria-hidden="true" /> : null}
                    {/* R5571000: a new card's NEW stamp slams onto its face; the plain line stays as
                        the stamp's accessible text. Cosmetic and bars grants keep their lines. R10191000:
                        on a turning Rare the stamp, the outcome line and the Equip wait for the face to cool. */}
                    {cooled ? (
                      <>
                        {slot.grant.kind === "card" ? (
                          <span
                            className="pack-slot__stamp"
                            data-testid={packTestid.stamp(index)}
                            role="img"
                            aria-label={t("New card")}
                          >
                            {t("NEW")}
                          </span>
                        ) : (
                          <p className="pack-slot__outcome" data-testid={packTestid.outcome(index)}>
                            {slotOutcome(slot, opened.bars.slotPoints[index] ?? 0)}
                          </p>
                        )}
                        {/* R3015003: an out-of-order pull granted the levels below it too. */}
                        {cosmetic !== null && (cosmetic.below?.length ?? 0) > 0 ? (
                          <p className="pack-slot__below" data-testid={packTestid.below(index)}>
                            {t("and every level below it")}
                          </p>
                        ) : null}
                        {/* R1833000: a cosmetic's own rarity, never its card's (R1333000), a chase marked. */}
                        {cosmetic === null ? null : (
                          <p className="pack-slot__cosmetic-rarity">
                            {t(cosmetic.cosmeticRarity)}
                            {COSMETICS.some((entry) => entry.id === cosmetic.cosmeticId && entry.chase) ? ` · ${t("Chase")}` : null}
                          </p>
                        )}
                        {cosmetic === null ? null : (
                          <EquipButton cosmeticId={cosmetic.cosmeticId} cardId={slot.cardId} testid={packTestid.equip(index)} />
                        )}
                      </>
                    ) : null}
                  </>
                ) : (
                  <button
                    type="button"
                    className="pack-slot__back"
                    data-testid={packTestid.flip(index)}
                    // R5569000: the sealed back glows its rolled rarity, Common none; every tell reads
                    // the server's answer and nothing renders before it arrives.
                    data-glow={slot.rarity === "Common" ? undefined : slot.rarity}
                    aria-label={
                      hold
                        ? t("Hold to reveal {rarity} card {n}", { rarity: t(slot.rarity), n: formatNumber(index + 1) })
                        : t("Reveal {rarity} card {n}", { rarity: t(slot.rarity), n: formatNumber(index + 1) })
                    }
                    onClick={(event) => {
                      // A hold turns the card; a keyboard press (a click with no pointer) cannot hold, so it turns it too.
                      if (hold && event.detail !== 0) return;
                      reveal(index);
                    }}
                    onPointerDown={hold ? () => { startHold(index); } : undefined}
                    onPointerUp={hold ? cancelHold : undefined}
                    onPointerLeave={
                      hold || hums
                        ? () => {
                            cancelHold();
                            humEnd();
                          }
                        : undefined
                    }
                    onPointerCancel={hold ? cancelHold : undefined}
                    // R5569000: only a sealed Legendary or Mythic back hums, one bounded swell per hover session;
                    // the one-shot cue ends itself, and leaving only frees a re-entry to replay.
                    onPointerEnter={
                      hums
                        ? () => {
                            if (humming.current === index) return;
                            humming.current = index;
                            playPackHum(slot.rarity);
                          }
                        : undefined
                    }
                    onFocus={
                      hums
                        ? () => {
                            if (humming.current === index) return;
                            humming.current = index;
                            playPackHum(slot.rarity);
                          }
                        : undefined
                    }
                    onBlur={hums ? humEnd : undefined}
                  >
                    <span className="pack-slot__charge" data-testid={packTestid.charge(index)}>
                      <CardBack />
                    </span>
                  </button>
                )}
              </div>
            );
          })}
        </div>
      ) : null}

      {/* R5571000: the sets' progress under the slots, ticking up as each NEW card flips; absent
          when the collection was not in hand when the cards were dealt. */}
      {showSlots && progress.length > 0 ? (
        <ul className="pack-progress" data-testid={packTestid.progress}>
          {progress.map((line) => (
            <li key={line.set} data-testid={packTestid.progressLine(line.set)}>
              {progressWords(line)}
            </li>
          ))}
        </ul>
      ) : null}

      {/* R5570000: the haul an Open all ends on: the tally counted from the openings in hand, then
          every slot of the batch, rarest first and in pack order within a rarity, the best pull
          enlarged at the front. It makes no request; a haul card opens its detail as a revealed
          slot does. */}
      {haul && opened !== null && tally !== null ? (
        <div className="pack-haul" data-testid={packTestid.haul} data-heaped={heapActive ? "true" : undefined}>
          <p className="pack-haul__tally" data-testid={packTestid.haulTally}>
            {RARITY_ORDER.map((rarity, index) => (
              <span key={rarity}>
                {index === 0 ? null : " · "}
                {t(rarity)} {formatNumber(tally.rarities[rarity])}
              </span>
            ))}
            <span>
              {" · "}
              {t("New cards: {count}", { count: formatNumber(tally.newCards) })}
            </span>
            <span>
              {" · "}
              {t("New cosmetics: {count}", { count: formatNumber(tally.newCosmetics) })}
            </span>
          </p>
          {entries[0] === undefined ? null : (
            <p className="pack-slot__outcome">
              {slotOutcome(entries[0].slot, batch[entries[0].openingIndex]?.bars.slotPoints[entries[0].slotIndex] ?? 0)}
            </p>
          )}
          {entries.map((entry, position) => (
            <div
              key={`${String(entry.openingIndex)}-${String(entry.slotIndex)}`}
              className="pack-haul__face"
              data-testid={packTestid.haulSlot(position)}
              data-rarity={entry.slot.rarity}
              data-grant={entry.slot.grant.kind}
              data-best-pull={position === 0 ? "true" : undefined}
              style={{ "--haul-index": Math.min(position, PACK_HAUL_STAGGER_FACES - 1) } as CSSProperties}
            >
              <PackSlotFace slot={entry.slot} look={lookOf(entry.slot)} labeled newDelayMs={null} />
            </div>
          ))}
        </div>
      ) : null}

      {/* R10191000: the heap an Open all lands as first: up to PACK_HEAP_CARDS decorative backs at fixed
          offsets, with the total in front. One button over the scene, so a press, Enter or Space skips it. */}
      {heapActive && opened !== null && tally !== null ? (
        <button
          type="button"
          className="pack-heap"
          data-testid={packTestid.heap}
          ref={heapButtonRef}
          aria-label={`${cardsWord(entries.length)} · ${t("Skip")}`}
          onClick={endHeap}
        >
          {entries.slice(0, PACK_HEAP_CARDS).map((entry, position) => (
            <span
              key={`${String(entry.openingIndex)}-${String(entry.slotIndex)}`}
              className="pack-heap__card"
              aria-hidden="true"
              style={{ "--heap-index": position } as CSSProperties}
            >
              <CardBack />
            </span>
          ))}
          <span className="pack-heap__total" data-testid={packTestid.heapTotal}>
            {cardsWord(entries.length)}
          </span>
        </button>
      ) : null}

      {!refused ? null : (
        <p className="notice" role="alert" data-testid={packTestid.error}>
          {unopenedLeft === undefined
            ? t(error)
            : t("{reason} ({count} left)", { reason: t(error), count: formatNumber(unopenedLeft) })}
        </p>
      )}

      {/* R5627000: on the haul the HUD sweeps the merged answer over the unplayed openings'
          bars, with no slot flights, and plays at once; anywhere else it plays the shown opening's. */}
      {told ? (
        <OpeningBars
          bars={mergedBars ?? opened.bars}
          flights={
            mergedBars === null
              ? flightsOf(opened.bars, opened.slots.map((slot) => slot.rarity), packTestid.slot)
              : []
          }
          play={mergedBars === null ? all && inPlace : true}
          testid={packTestid.bars}
        />
      ) : null}

      {/* R5570000: the haul replaces the pack actions; the ✕ stays the only control on it. R10189000: on a desktop's ring
          they sit in its middle, and an empty altar has none. */}
      <div className="pack-actions" ref={clearOfToasts}>
        {haul || pack === null ? null : (
          <>
            {all ? null : (
              <button type="button" data-testid={packTestid.skipAll} disabled={busy || (spendOut && opened === null)} onClick={skipAll}>
                {t("Reveal all")}
              </button>
            )}
            {haulable ? (
              <button type="button" data-testid={packTestid.skipHaul} disabled={busy || spendOut || dissolving} onClick={goHaul}>
                {t("Skip to haul")}
              </button>
            ) : null}
            {all && left > 0 ? (
              <button
                type="button"
                className="pack-finish"
                data-testid={packTestid.next}
                disabled={spendOut}
                onClick={() => {
                  finish("onNext");
                }}
              >
                {t("Next pack ({left} left)", { left: formatNumber(left) })}
              </button>
            ) : null}
            {/* R10191000: a batch's last pack ends in its haul, so while a Rare's turn holds that back it offers no Done. */}
            {all && left < 1 && !isBatch ? (
              <button
                type="button"
                className="pack-finish"
                data-testid={packTestid.done}
                onClick={() => {
                  finish("onDone");
                }}
              >
                {t("Done")}
              </button>
            ) : null}
          </>
        )}
      </div>

      {fxOn ? (
        <div className="fx-layer pack-fx" data-testid={packTestid.fx} data-fx="on" aria-hidden="true">
          <canvas ref={canvasRef} className="fx-canvas" />
          <div ref={domRef} className="fx-dom" />
        </div>
      ) : null}

      {/* R3221000: the scene keeps its own body and closes by the one ✕ every dialog shows, not while busy. */}
      <DialogClose testid={packTestid.close} disabled={busy} onClick={onClose} />

      {reveals.length === 0 ? null : (
        <GrantReveal
          items={reveals}
          onDone={() => {
            setReveals([]);
          }}
        />
      )}
    </div>,
    document.body,
  );
}

/**
 * `pack`: null, the empty altar (R10189000). `all`: the scene was begun by Open all, whose tears open every pack of it
 * in batches (R7052000).
 */
type SceneState = { pack: string | null; left: number; all: boolean };

/**
 * `revision` counts the page's re-reads of the packs; `bought` is the last pack the page bought, whose count
 * the panel takes with no read (R3211000). `onClosed` fires once the scene closed after an opening, the one
 * moment the page reads what the answers did not carry.
 */
export default function PackOpening({
  token,
  revision = 0,
  bought,
  onChanged,
  onClosed,
}: {
  token: string;
  revision?: number;
  bought?: BoughtPackResponse | null;
  onChanged?: (opened: OpenedPackResponse) => void;
  onClosed?: () => void;
}): ReactElement {
  // R2125000: a revisit starts on the packs the last visit kept and reads again behind them.
  const [info, setInfo] = useState<PacksResponse | null>(
    () => cachedRead<PacksResponse>(token, keptPaths.packs) ?? null,
  );
  const [loadFailure, setLoadFailure] = useState<ReadFailure | null>(null);
  const [scene, setScene] = useState<SceneState | null>(null);
  const [round, setRound] = useState(0);
  const [opened, setOpened] = useState<OpenedPackResponse | null>(null);
  // R7052000, R711000: the refusal as the server or the client worded it, and the packs an Open all had left. The
  // scene words both as it draws them, so the line follows a language switch.
  const [openError, setOpenError] = useState<{ reason: string; left?: number } | null>(null);
  const [busy, setBusy] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const readKey = JSON.stringify([token, revision, attempt]);
  const [readDone, setReadDone] = useState<string | null>(null);
  const reading = readDone !== readKey;
  // A swipe's pointerup is followed by a click, and both ask to open: the ref answers the second at once.
  const inFlight = useRef(false);
  // Whether the scene has opened a pack since it began, so closing it tells the page once (R3211000).
  const spent = useRef(false);
  // R3212000: the openings an Open all answered that the scene has not shown yet, in order.
  const queued = useRef<OpenedPackResponse[]>([]);
  // R7052000: the packs of an Open all still to ask for. `start` sets it to the held count and each
  // answered batch subtracts what it opened, so a tear after a part-refused run asks for what is
  // left, never more than the server holds.
  const toOpen = useRef(0);
  // R5570000: every opening of the batch the server answered, in pack order; the haul counts and
  // orders these. It lives here so Next pack's remount of the scene keeps it.
  const [batch, setBatch] = useState<OpenedPackResponse[]>([]);
  // R5571000: the collection as it stood when the cards were dealt, dealt to the scene with the
  // answer; the opening never waits on its read.
  const [dealtCollection, setDealtCollection] = useState<CollectionResponse | null>(null);
  const collectionRef = useRef<CollectionResponse | null>(null);
  const spendOut = useSpendOut();
  // The tray's state, its choice included: the stack brought forward with Open and Open all, by its
  // shelf or by Open now, whichever came last. It keeps the scene's opener mounted while the scene is
  // open and after it closes, so #1757's focus return lands on it; when the answer leaves the kind
  // with none, the tray hides the forward pair itself.
  const tray = useTray();

  useEffect(() => {
    let canceled = false;
    getPacks(token).then(
      (response) => {
        if (!canceled) {
          setInfo(response);
          setLoadFailure(null);
          setReadDone(readKey);
        }
      },
      (cause: unknown) => {
        if (!canceled) {
          setReadDone(readKey);
          // R2125000: a failed read behind kept packs leaves them and says nothing; only a first visit says why.
          const kept = cachedRead<PacksResponse>(token, keptPaths.packs);
          if (kept === undefined) {
            setLoadFailure(readFailureOf(cause));
          } else {
            setInfo(kept);
            setLoadFailure(null);
          }
        }
      },
    );
    return () => {
      canceled = true;
    };
  }, [token, readKey]);

  // R3211000: a buy's answer holds the count it left; the panel shows it with no read, folded in during render.
  const [folded, setFolded] = useState<BoughtPackResponse | null | undefined>(undefined);
  if (bought !== folded) {
    setFolded(bought);
    if (bought !== undefined && bought !== null) {
      setInfo((before) => (before === null ? before : { ...before, unopened: withBought(before.unopened, bought) }));
    }
  }

  const begin = (next: SceneState | null): void => {
    setScene(next);
    setOpened(null);
    setOpenError(null);
  };

  const start = (pack: string, count: number): void => {
    queued.current = [];
    toOpen.current = count;
    setBatch([]);
    begin({ pack, left: count - 1, all: count > 1 });
    setRound((before) => before + 1);
    // R5571000: warm the collection read without waiting: a late landing never re-renders, a failure leaves null.
    collectionRef.current = cachedRead<CollectionResponse>(token, keptPaths.collection) ?? null;
    setDealtCollection(null);
    getCollection(token).then(
      (value) => {
        collectionRef.current = value;
      },
      () => {
        collectionRef.current = null;
      },
    );
  };

  const tear = (): void => {
    if (scene === null || inFlight.current || opened !== null) return;
    // R3212000: a pack an Open all already opened shows with no request.
    const shown = queued.current.shift();
    if (shown !== undefined) {
      setOpened(shown);
      return;
    }
    if (spendOutNow()) return;
    const { pack, all } = scene;
    if (pack === null) return;
    inFlight.current = true;
    setBusy(true);
    setOpenError(null);
    // R7052000: Open all opens every held pack of the kind, one `POST /api/packs/open-all` of up to
    // `PACKS_OPEN_ALL_BATCH` packs at a time, in order, each all-or-nothing (R3212000). Nothing shows
    // until every request has answered, so skip-all and Skip to haul work on the whole run unchanged.
    const openTorn = async (): Promise<{ openings: OpenedPackResponse[]; refused: unknown | null }> => {
      if (!all) {
        try {
          return { openings: [await openPack(token, pack)], refused: null };
        } catch (cause: unknown) {
          return { openings: [], refused: cause };
        }
      }
      const openings: OpenedPackResponse[] = [];
      while (toOpen.current > 0) {
        const batch = Math.min(toOpen.current, PACKS_OPEN_ALL_BATCH);
        try {
          const answer = await openAllPacks(token, pack, batch);
          openings.push(...answer.openings);
          // The tray's held count can be stale (a kept cache read, another tab), so the
          // server's own `unopened` wins: never ask for more than it says is left.
          toOpen.current = Math.min(toOpen.current - answer.openings.length, answer.openings.at(-1)?.unopened ?? 0);
        } catch (cause: unknown) {
          // A refusal past the first request keeps the packs already opened: they really are opened,
          // so the held count and the collection forget-reads reflect them, and the error says how
          // many are left. A refusal on the first request opens nothing, as today.
          return { openings, refused: cause };
        }
      }
      return { openings, refused: null };
    };
    openTorn()
      .then(({ openings, refused }) => {
        const [first, ...rest] = openings;
        const last = rest.at(-1) ?? first;
        if (first === undefined || last === undefined) {
          setOpenError({ reason: messageOf(refused) });
          return;
        }
        queued.current = rest;
        setBatch([first, ...rest]);
        // R3349000: every granted level marks its card "new" until the Collection views it; an account
        // cosmetic's slot card earned nothing, so its entry names no card.
        markNewLevels(
          token,
          [first, ...rest].flatMap((opening) =>
            opening.slots.flatMap((slot) => {
              const item = revealOf(slot);
              if (item === null) return [];
              return [item.cosmeticId, ...(item.below ?? [])].map((id) => ({ id, cardId: item.cardId }));
            }),
          ),
        );
        setOpened(first);
        // R5571000: the scene's progress reads whatever the collection held when the cards were dealt.
        setDealtCollection(collectionRef.current);
        // The last opening's counters are the account's; the panel and the page take them once.
        setInfo((before) => (before === null ? before : withOpening(before, last)));
        spent.current = true;
        onChanged?.(last);
        if (refused !== null) {
          setOpenError({ reason: messageOf(refused), left: toOpen.current });
        }
      })
      .finally(() => {
        inFlight.current = false;
        setBusy(false);
      });
  };

  const left = scene === null ? 0 : opened === null ? scene.left : Math.min(scene.left, opened.unopened);

  const next = (): void => {
    if (scene === null || left < 1 || spendOutNow()) return;
    begin({ ...scene, left: left - 1 });
    setRound((before) => before + 1);
  };

  // R10189000: Done goes back to the room: the same kind comes forward if one is held, else the first that is, else the
  // altar stands empty. The scene stays open, so the page is told once, on its close (R3211000).
  const done = (): void => {
    const heldNow = info?.unopened ?? [];
    const forward = (heldNow.find((entry) => entry.pack === scene?.pack) ?? heldNow[0])?.pack ?? null;
    // R5571000: the opening granted cards, so the next pack's progress starts from a fresh read.
    forgetRead(token, keptPaths.collection);
    if (forward !== null) {
      start(forward, 1);
      return;
    }
    queued.current = [];
    setBatch([]);
    begin({ pack: null, left: 0, all: false });
    setRound((before) => before + 1);
  };

  // R10189000: an Open all's answer already counts every pack of it as opened, so its tray counts the ones not shown yet.
  const heldOf = (pack: string | null): number =>
    scene?.all === true && batch.length > 0
      ? left + (opened === null ? 1 : 0)
      : (info?.unopened.find((entry) => entry.pack === pack)?.count ?? 0);

  // The ✕ and Escape both end here; "Next pack" keeps the scene, so a batch settles once (R3211000).
  const close = (): void => {
    if (busy) return;
    queued.current = [];
    setBatch([]);
    begin(null);
    if (spent.current) {
      spent.current = false;
      // R5571000: the opening granted cards, so the next collection read is fresh.
      forgetRead(token, keptPaths.collection);
      onClosed?.();
    }
  };

  return (
    <div className="form-card packs-panel" data-testid={packTestid.panel}>
      <h2 className="shop-heading">{t("Card packs")}</h2>
      {loadFailure === null ? null : (
        <LoadFailed
          compact
          what={t("The card packs didn't load.")}
          failure={loadFailure}
          busy={reading}
          testId={packTestid.loadError}
          retryTestId={packTestid.retry}
          onRetry={() => {
            setAttempt((before) => before + 1);
          }}
        />
      )}
      {info === null && loadFailure === null ? (
        <Skeleton variant="rows" label={t("Loading your packs…")} testId={packTestid.loading} />
      ) : null}
      {info === null ? null : (
        <HeldPacksTray
          info={info}
          waiting={spendOut}
          selected={tray.pack}
          onSelect={selectTray}
          onOpen={start}
          open={tray.open || info.unopened.length === 0}
          onToggle={closeTray}
        />
      )}
      {scene === null ? null : (
        <PackScene
          key={round}
          pack={scene.pack}
          held={heldOf(scene.pack)}
          others={scene.pack === null ? [] : info?.unopened.filter((entry) => entry.pack !== scene.pack)}
          onPick={(pack) => {
            start(pack, 1);
          }}
          opened={opened}
          busy={busy}
          error={openError?.reason ?? null}
          unopenedLeft={openError?.left}
          left={left}
          batch={batch}
          collection={dealtCollection}
          onTear={tear}
          onNext={next}
          onDone={done}
          onClose={close}
        />
      )}
    </div>
  );
}

