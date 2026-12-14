// The pack-opening scene and the card packs panel (#1308, SPEC §14.3, §14.4), on the Shop screen;
// the odds and the pity counters are the Purchases page's (#1651).
//
// THE SERVER DECIDES (CLAUDE.md rule 7). `PackScene` never rolls: it draws the slots `POST
// /api/packs/open` already settled. The top crimp may track a pointer before that answer, but no slot,
// bar or rarity tell may; skip-all, the holds and the flips only choose how fast the answer is shown,
// and reduced motion shows it at once. Open all
// is one `POST /api/packs/open-all` per up to `PACKS_OPEN_ALL_BATCH` packs (R3212000, R7052000),
// whose openings the scene then shows one pack at a time, sending nothing more. The pack
// is a `PackObject` (#1663); the token bars (`OpeningBars`, SPEC §14.5) play once every card shows
// (R1953000, R1999000). A new cosmetic offers Equip (R1955000), a portrait's none. The scene is a
// modal overlay (#1757).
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
import { spendOutNow, useSpendOut } from "../net/spending.ts";
import { markNewLevels } from "../collection/newLevels.ts";
import GrantReveal, { type GrantItem } from "../economy/GrantReveal.tsx";
import { useSetting } from "../settings/store.ts";
import { isPerCardKind, withBought } from "../shop/shop.ts";
import { sharedHaptics } from "../haptics/haptics.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { COSMETICS } from "../wire/generated/cosmetics.ts";
import {
  GRANT_TAKEOVER_SHORT_MS,
  PACK_CHARGE_SCALE,
  PACK_CHARGE_SETTLE_MS,
  PACK_CHARGE_SHAKE_PX,
  PACK_CHARGE_TICK_MS,
  PACK_FLIP_MS,
  PACK_HAUL_STAGGER_MS,
  PACK_MYTHIC_SWEEP_MS,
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
  packName,
  packProgress,
  packTestid,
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
import PackObject from "./PackObject.tsx";
import { messageOf } from "../net/errors.ts";
import HeldPacksTray, { closeTray, selectTray, useTray } from "./HeldPacksTray.tsx";
import "./packs.css";

/** The scene shakes nothing: the pack is not the board. */
const NO_SHAKE: FxShakeSink = { apply: () => undefined, clear: () => undefined };

type PackTearPhase = "sealed" | "tracking" | "finishing" | "waiting";
type TearDrag = { pointerId: number; lastX: number; travel: number; width: number };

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

function PackSlotFace({ slot, look }: { slot: OpenedPackResponse["slots"][number]; look: string | null }): ReactElement {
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
      {detailOpen && def ? <CardDetail def={def} onClose={() => setDetailOpen(false)} /> : null}
    </div>
  );
}

export type PackSceneProps = {
  /** The kind of pack being opened: a shipped set's name, or `global`. */
  pack: string;
  /** The server's answer once it has given one; pulls and tells stay hidden until then. */
  opened: OpenedPackResponse | null;
  /** An open request is out. */
  busy: boolean;
  /**
   * R5571000: the collection as it stood when the cards were dealt, or null when the read was not
   * in hand: the stamps still show and the progress lines are left out.
   */
  collection?: CollectionResponse | null;
  /** The server's words for a refused open. */
  error: string | null;
  /** The packs still to open after this one in the batch. */
  left: number;
  /**
   * R5570000: every opening of the batch the server answered, in pack order; empty for a single-pack
   * open, which never shows a haul. The haul counts and orders these and nothing else.
   */
  batch: OpenedPackResponse[];
  onTear: () => void;
  onNext: () => void;
  onClose: () => void;
};

export function PackScene({
  pack,
  opened,
  busy,
  error,
  left,
  batch,
  collection = null,
  onTear,
  onNext,
  onClose,
}: PackSceneProps): ReactElement {
  const [fx] = useFxSettings();
  const panelReduces = useSetting("reduceMotion");
  const reduced = panelReduces || reducedMotionNow(fx);
  const fxOn = !reduced && fx.intensity !== "off";
  const intensity: number = FX_INTENSITY_SCALE[fx.intensity];

  const [tearPhase, setTearPhase] = useState<PackTearPhase>("sealed");
  const [tearProgress, setTearProgress] = useState(0);
  const [tearDurationMs, setTearDurationMs] = useState(PACK_TEAR_MS);
  const [takeover, setTakeover] = useState(true);
  // R3349000: the roll whose reveal plays over the scene, queued by its slot's flip; reduced motion and Reveal all
  // deal every slot face-up at once, as they skip the Mythic takeover, so they flip nothing.
  const [reveals, setReveals] = useState<GrantItem[]>([]);
  const [skipped, setSkipped] = useState(false);
  const [flipped, setFlipped] = useState<ReadonlySet<number>>(new Set());
  const [holding, setHolding] = useState<number | null>(null);
  // R5573000: a running hold's charge, 0 to 1 over the rarity's hold, null when no hold runs.
  const [charge, setCharge] = useState<number | null>(null);
  // R5573000: an early release's settle, its slot and the charge it eases back from; null when none runs.
  const [settling, setSettling] = useState<{ index: number; charge: number } | null>(null);
  // R5570000: the pack Skip to haul was pressed on; comparing by identity leaves haul mode on a
  // newly shown pack with no effect.
  const [haulFor, setHaulFor] = useState<OpenedPackResponse | null>(null);
  // R5627000: Skip to haul pressed while the pack is still sealed: the shown opening lands
  // straight into the haul, so the merged sweep starts at it.
  const [sealedHaul, setSealedHaul] = useState(false);
  // R5568000: a press made after a refusal starts a plain tear. The refusal stays in `error` until the
  // next request goes out, so the press hides it from view instead; it shows again only on a new answer.
  const [retrying, setRetrying] = useState(false);
  const [answerSeen, setAnswerSeen] = useState({ error, opened });
  if (answerSeen.error !== error || answerSeen.opened !== opened) {
    setAnswerSeen({ error, opened });
    setRetrying(false);
  }
  const refused = error !== null && !retrying;
  const spendOut = useSpendOut();

  const chargeTimer = useRef<number | null>(null);
  const settleTimer = useRef<number | null>(null);
  const finishTimer = useRef<number | null>(null);
  const drag = useRef<TearDrag | null>(null);
  const feedbackStep = useRef(0);
  const committed = useRef(false);
  const suppressClick = useRef(false);
  const stung = useRef(false);
  const flared = useRef(false);
  // R5572000: whether this opening's best-rarity rays have played; reset per answer so every pack
  // of an Open-all batch gets its own.
  const rayed = useRef(false);
  // R5569000: the sealed back the pointer or focus is humming on; one bounded swell per hover session.
  const humming = useRef<number | null>(null);
  const director = useRef<FxDirector | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const domRef = useRef<HTMLDivElement | null>(null);
  const sceneRef = useRef<HTMLDivElement | null>(null);

  // Escape closes as the ✕ does: not while busy.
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

  // Back to sealed for a retry or a canceled press: the gesture state and a Reveal-all bypass,
  // which a new press asks for again.
  const resetTear = useCallback((): void => {
    if (finishTimer.current !== null) window.clearTimeout(finishTimer.current);
    finishTimer.current = null;
    drag.current = null;
    feedbackStep.current = 0;
    committed.current = false;
    suppressClick.current = false;
    setSkipped(false);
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
      if (finishTimer.current !== null) window.clearTimeout(finishTimer.current);
      setTearDurationMs(duration);
      setTearProgress(1);
      setTearPhase("finishing");
      finishTimer.current = window.setTimeout(() => {
        finishTimer.current = null;
        setTearPhase("waiting");
      }, duration);
    },
    [onTear, reduced],
  );

  // An answer supplied to a fresh scene still gets the accessible canned tear; an in-flight tracked
  // tear keeps its own progress and merely uses the answer once it has completed.
  // R5627000: a pack Skip to haul was pressed on while sealed is never torn; the haul takes only its opening.
  useEffect(() => {
    if (opened === null || reduced || skipped || sealedHaul || tearPhase !== "sealed") return undefined;
    const timer = window.setTimeout(() => {
      // A press made while motion was reduced committed without a visual timer. If the setting was
      // restored before its answer arrived, that answer starts the canned tear from a fresh guard.
      if (committed.current) committed.current = false;
      finishTear(0, false);
    });
    return () => {
      window.clearTimeout(timer);
    };
  }, [finishTear, opened, reduced, skipped, sealedHaul, tearPhase]);

  // Refusal immediately cancels the autonomous finish. The rendered phase/progress below derive
  // the spring-back from `error`, while the next press resets the remaining React state for retry,
  // leaving the pack sealed so a later skip-all is asked for again. That press also hides the refusal
  // (`retrying`), so the retry drag tears under the finger like the first.
  useEffect(() => {
    if (error === null) return;
    if (finishTimer.current !== null) window.clearTimeout(finishTimer.current);
    finishTimer.current = null;
    drag.current = null;
    feedbackStep.current = 0;
    committed.current = false;
    suppressClick.current = false;
  }, [error]);

  // Every card at once is one sting, the best card's.
  useEffect(() => {
    if (opened === null || !(reduced || skipped) || stung.current) return;
    stung.current = true;
    playStinger(bestRarity(opened.slots));
    // R5571000: Reveal all and reduced motion deal every slot face-up at once, so one stamp sound
    // covers every NEW card, exactly as the single sting does. R5626000: only when a card slot is
    // still face down; hand-flipped cards already played their own stamp in `reveal`, and reduced
    // motion flips nothing so its one stamp stays.
    if (opened.slots.some((slot, index) => slot.grant.kind === "card" && !flipped.has(index))) playStamp();
  }, [opened, reduced, skipped, flipped]);

  useEffect(
    () => () => {
      if (chargeTimer.current !== null) window.clearInterval(chargeTimer.current);
      if (finishTimer.current !== null) window.clearTimeout(finishTimer.current);
      if (settleTimer.current !== null) window.clearTimeout(settleTimer.current);
    },
    [],
  );

  const slots = opened?.slots ?? [];
  const shows = (index: number): boolean => reduced || skipped || flipped.has(index);
  const all = opened !== null && slots.every((_, index) => shows(index));
  // R5570000: the haul an Open all ends on. A single-pack open (`batch` of at most one) never shows
  // one: Skip to haul, or the last pack of a batch once every slot shows, with no request and no effect.
  const isBatch = batch.length > 1;
  // R5627000: Skip to haul is offered on any pack of the batch, sealed included, once the batch is
  // in hand; before the first tear the batch is empty, so it stays hidden.
  const haulable = isBatch;
  const haul =
    (haulFor !== null && haulFor === opened) || (sealedHaul && opened !== null) || (isBatch && left === 0 && all);
  // R5627000: the haul sweeps one merged answer over the openings whose bars have not played yet:
  // the shown pack onward, or the next pack when every card showed on its own screen (never a pack
  // that landed straight into the haul), through the last pack. When that slice is empty (the haul
  // on an already-played last pack) there is no merge, so the shown pack's bars rest where they are
  // and nothing replays.
  const unplayedBars =
    haul && opened !== null
      ? batch.slice(batch.indexOf(opened) + (all && !sealedHaul ? 1 : 0)).map((opening) => opening.bars)
      : [];
  const mergedBars = unplayedBars.length > 0 ? mergeOpeningBars(unplayedBars) : null;
  const entries = haul ? haulEntries(batch) : [];
  const tally = haul ? haulTally(batch) : null;
  // R3349000: a Mythic card pull tears the pack open into its takeover, with its own art, closing to
  // the slots grid on tap; reduced motion keeps today's instant all-revealed path, and Reveal all skips it.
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

  // R2785000: a short Big moment holds the Mythic takeover briefly, then moves on to the grid; a tap moves on at once.
  useEffect(() => {
    if (!showTakeover || bigMoments !== "short") return undefined;
    const timer = window.setTimeout(() => {
      setTakeover(false);
    }, GRANT_TAKEOVER_SHORT_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [showTakeover, bigMoments]);

  // R3349000: a Legendary card pulled flares on its sealed tile once its tile shows, before any flip.
  useEffect(() => {
    if (!showSlots || !tearComplete || reduced || skipped || opened === null || flared.current) return;
    flared.current = true;
    director.current?.play(
      opened.slots.flatMap((slot, slotIndex) =>
        slot.rarity === "Legendary" ? legendaryFlareCues(packTestid.slot(slotIndex), intensity) : [],
      ),
    );
  }, [showSlots, tearComplete, reduced, skipped, opened, intensity]);

  // R5572000: the pack's best rarity, told honestly by the server's answer and by nothing before it.
  const best = opened === null ? null : bestRarity(opened.slots);
  // R5571000: the sets' progress from the collection snapshot, ticking up as each NEW card
  // flips; Reveal all and reduced motion deal every slot face-up at once, so every NEW card counts.
  const counted = skipped || reduced ? new Set(opened?.slots.keys() ?? []) : flipped;
  // R5626000: the earlier packs of the batch left their `card` grants behind, so each pack's `before`
  // counts them as owned. A reference miss (or no opening shown) passes none, keeping today's lines.
  const shownIndex = opened === null ? -1 : batch.indexOf(opened);
  const earlierCards =
    shownIndex < 0
      ? []
      : batch
          .slice(0, shownIndex)
          .flatMap((opening) => opening.slots.flatMap((slot) => (slot.grant.kind === "card" ? [slot.cardId] : [])));
  const progress = opened === null ? [] : packProgress(collection, opened.slots, counted, pack, earlierCards);

  // A new answer is a new opening with its own rays.
  useEffect(() => {
    rayed.current = false;
  }, [opened]);

  // R5572000: a Legendary or Mythic pack's slow ray fan behind the pack, once the tear is done; an
  // ambient layer, so `bigMoments` does not gate it, and never under reduced motion or at intensity
  // off (with no director there is nothing to play through).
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
    // R5571000: a new card's stamp slams with one stamp sound.
    if (slot.grant.kind === "card") playStamp();
    // R3349000: a duplicate's roll reveals the card wearing its new level, by the level's own rarity.
    const item = revealOf(slot);
    if (item !== null) setReveals([item]);
    director.current?.play(revealCues(slot.rarity, packTestid.slot(index), intensity));
  };

  const endSettle = (): void => {
    if (settleTimer.current !== null) window.clearTimeout(settleTimer.current);
    settleTimer.current = null;
    setSettling(null);
  };

  // R5573000: letting go early leaves the card face down and settles it silently for PACK_CHARGE_SETTLE_MS
  // from its last charge. Only a running hold settles, so a later pointerleave leaves a settle alone; the
  // riser grain decays on its own.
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

  // R5573000: holding an Epic-or-better card builds its charge 0 to 1 over the rarity's hold, then
  // flips it through the unchanged `reveal`. Reveal all, a keyboard press, reduced motion and
  // `bigMoments` off skip the hold and the charge together and flip at once.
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
    // R5573000: one short charge projectile per tick, owned by this interval, so letting go early
    // stops emission with it (no `director.clear()`: that would also kill the ambient rays).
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
    if (error !== null) resetTear();
    setSkipped(true);
    if (opened === null) onTear();
  };

  // R5570000: Skip to haul shows the batch's haul at once. It calls nothing else, so it sends no request.
  // R5627000: on a sealed pack it takes the queued opening as `tear` does, landing straight into the haul.
  const goHaul = (): void => {
    cancelHold();
    if (opened !== null) {
      setHaulFor(opened);
      return;
    }
    setSealedHaul(true);
    onTear();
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
    // A short tracked drag's pointerup swallows its own synthetic click; on touch that click
    // never fires, so the next gesture's pointerdown disarms the flag before anything else.
    suppressClick.current = false;
    if (busy || spendOut || opened !== null || reduced || (error === null && tearPhase !== "sealed")) return;
    const target = event.target instanceof HTMLElement ? event.target : null;
    if (target?.dataset.testid !== packTestid.tear) return;
    const object = target.closest(`[data-testid="${packTestid.object}"]`);
    const width = object?.getBoundingClientRect().width ?? 0;
    if (!(width > 0)) return;
    if (error !== null) {
      resetTear();
      setRetrying(true);
    }
    drag.current = { pointerId: event.pointerId, lastX: event.clientX, travel: 0, width };
    feedbackStep.current = 0;
    setTearProgress(0);
    setTearPhase("tracking");
    if (typeof event.currentTarget.setPointerCapture === "function") event.currentTarget.setPointerCapture(event.pointerId);
  };

  const onPackMove = (event: PointerEvent<HTMLButtonElement>): void => {
    if (reduced) return;
    const active = drag.current;
    if (active === null || active.pointerId !== event.pointerId) return;
    if (busy || spendOut || opened !== null) {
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
      finishTear(progress, true);
    } else {
      sharedHaptics().moment("packTearTick");
    }
  };

  const onPackUp = (event: PointerEvent<HTMLButtonElement>): void => {
    const active = drag.current;
    if (active === null || active.pointerId !== event.pointerId) return;
    drag.current = null;
    // Only a drag that tracked far enough to tick feedback swallows its synthetic click: a tap
    // with pointer jitter never reaches the first step, so its click still opens the pack.
    const tracked = feedbackStep.current > 0;
    // A drag the scene spent elsewhere (Reveal all) or answered keeps the request state it did not set.
    if (!committed.current) {
      if (busy || spendOut || opened !== null) abandonDrag();
      else resetTear();
    }
    if (tracked) suppressClick.current = true;
    releasePackPointer(event);
  };

  const onPackCancel = (event: PointerEvent<HTMLButtonElement>): void => {
    if (drag.current?.pointerId !== event.pointerId) return;
    suppressClick.current = false;
    releasePackPointer(event);
    if (busy || spendOut || opened !== null) abandonDrag();
    else resetTear();
  };

  const onPackClick = (event: MouseEvent<HTMLButtonElement>): void => {
    if (busy || spendOut || opened !== null) return;
    if (error !== null) resetTear();
    if (suppressClick.current && event.detail !== 0) {
      suppressClick.current = false;
      return;
    }
    suppressClick.current = false;
    finishTear(0, true);
  };

  const visualPhase = refused ? "sealed" : opened !== null && tearPhase === "sealed" && !reduced ? "finishing" : tearPhase;
  const visibleProgress = refused ? 0 : tearProgress;
  const hitState = visualPhase === "finishing" ? "tearing" : visualPhase;
  const objectState = visualPhase === "sealed" ? "idle" : visualPhase === "finishing" ? "tearing" : visualPhase;

  const title = t("Opening {pack}", { pack: packName(pack) });
  const style = {
    "--pack-tear-ms": `${String(PACK_TEAR_MS)}ms`,
    "--pack-flip-ms": PACK_FLIP_MS,
    // R5571000: the NEW stamp's slam length and start size.
    "--pack-stamp-ms": `${String(PACK_STAMP_MS)}ms`,
    "--pack-stamp-from": PACK_STAMP_FROM_SCALE,
    // R5573000: the held card's shake size and growth at full charge.
    "--pack-charge-shake-px": PACK_CHARGE_SHAKE_PX,
    "--pack-charge-scale": PACK_CHARGE_SCALE,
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
      data-best={best ?? undefined}
      data-hud={opened === null ? undefined : "true"}
      role="dialog"
      aria-modal="true"
      aria-label={title}
      ref={sceneRef}
      tabIndex={-1}
      style={style}
    >
      <h2 className="pack-scene__title">{title}</h2>

      {showSlots || showTakeover || haul ? null : (
        <button
          type="button"
          className="pack-hit"
          data-testid={packTestid.pack}
          data-state={hitState}
          data-best={opened === null ? undefined : bestRarity(opened.slots)}
          disabled={busy || spendOut || opened !== null}
          onClick={onPackClick}
          onPointerDown={onPackDown}
          onPointerMove={onPackMove}
          onPointerUp={onPackUp}
          onPointerCancel={onPackCancel}
        >
          <PackObject
            pack={pack}
            size="scene"
            state={objectState}
            tearProgress={visibleProgress}
            tearDurationMs={tearDurationMs}
            testid={packTestid.object}
            glow={best}
          >
            <span className="pack__hint">{busy || opened !== null ? t("Opening…") : t("Swipe or tap to open")}</span>
          </PackObject>
        </button>
      )}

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
        <div className="pack-slots" data-testid={packTestid.slots}>
          {opened.slots.map((slot, index) => {
            const hold = holdsToFlip(slot.rarity);
            const shown = shows(index);
            // R5569000: only a sealed Legendary or Mythic back hums, and only with the effects on
            // (never under reduced motion or at intensity off).
            const hums = fxOn && (slot.rarity === "Legendary" || slot.rarity === "Mythic");
            const humEnd = (): void => {
              if (humming.current === index) humming.current = null;
            };
            // R1827000, R1833000: a dropped cosmetic shows its look in the card's place: a portrait's
            // art, a playmat's or backdrop's mini board, a card back, a per-card one on its card.
            const cosmetic = slot.grant.kind === "cosmetic" ? slot.grant : null;
            const look = lookOf(slot);
            // R5573000: the slot's charge while it holds, and its last one while an early release settles.
            const settleCharge = settling !== null && settling.index === index && !shown ? settling.charge : null;
            const slotCharge = holding === index && charge !== null ? charge : (settleCharge ?? 0);
            return (
              <div
                key={index}
                className="pack-slot"
                data-testid={packTestid.slot(index)}
                data-rarity={slot.rarity}
                data-grant={slot.grant.kind}
                data-cosmetic-rarity={cosmetic?.cosmeticRarity}
                data-revealed={shown ? "true" : "false"}
                data-holding={holding === index ? "true" : undefined}
                // R5573000: the hold's charge, 0 to 1, which the sheet's shake and glow read.
                data-charge={holding === index && charge !== null ? charge.toFixed(2) : undefined}
                data-settling={settleCharge === null ? undefined : "true"}
                style={{ "--charge": slotCharge } as CSSProperties}
                data-flare={slot.rarity === "Legendary" && tearComplete && !shown ? "true" : undefined}
              >
                {shown ? (
                  <>
                    <PackSlotFace slot={slot} look={look} />
                    {/* R5571000: a new card's NEW stamp slams onto its face; the plain line stays as
                        the stamp's accessible text. Cosmetic and bars grants keep their lines. */}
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
                    // R5569000: only a sealed Legendary or Mythic back hums, one bounded swell per
                    // hover session, and only with the effects on; the one-shot cue ends itself, and
                    // leaving only frees a re-entry to replay.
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

      {/* R5570000: the haul an Open all ends on: every slot of every opening in the batch, rarest
          first and in pack order within a rarity, the best pull enlarged at the front, with the tally
          counted from the openings in hand. It makes no request; a haul card opens its detail as a
          revealed slot does. */}
      {haul && opened !== null && tally !== null ? (
        <div className="pack-haul" data-testid={packTestid.haul}>
          {entries.map((entry, position) => (
            <div
              key={`${String(entry.openingIndex)}-${String(entry.slotIndex)}`}
              className="pack-haul__face"
              data-testid={packTestid.haulSlot(position)}
              data-rarity={entry.slot.rarity}
              data-grant={entry.slot.grant.kind}
              data-best-pull={position === 0 ? "true" : undefined}
              style={{ "--haul-index": position } as CSSProperties}
            >
              <PackSlotFace slot={entry.slot} look={lookOf(entry.slot)} />
            </div>
          ))}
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
        </div>
      ) : null}

      {!refused ? null : (
        <p className="notice" role="alert" data-testid={packTestid.error}>
          {t(error)}
        </p>
      )}

      {/* R5627000: on the haul the HUD sweeps the merged answer over the unplayed openings'
          bars, with no slot flights, and plays at once; anywhere else it plays the shown opening's. */}
      {opened !== null ? (
        <OpeningBars
          bars={mergedBars ?? opened.bars}
          flights={
            mergedBars === null
              ? flightsOf(opened.bars, opened.slots.map((slot) => slot.rarity), packTestid.slot)
              : []
          }
          play={mergedBars === null ? all : true}
          testid={packTestid.bars}
        />
      ) : null}

      {/* R5570000: the haul replaces the pack actions; the ✕ stays the only control on it. */}
      <div className="pack-actions">
        {haul ? null : (
          <>
            {all ? null : (
              <button type="button" data-testid={packTestid.skipAll} disabled={busy || (spendOut && opened === null)} onClick={skipAll}>
                {t("Reveal all")}
              </button>
            )}
            {haulable ? (
              <button type="button" data-testid={packTestid.skipHaul} disabled={busy || spendOut} onClick={goHaul}>
                {t("Skip to haul")}
              </button>
            ) : null}
            {all && left > 0 ? (
              <button type="button" data-testid={packTestid.next} disabled={spendOut} onClick={onNext}>
                {t("Next pack ({left} left)", { left: formatNumber(left) })}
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

/** `all`: the scene was begun by Open all, whose tears open every pack of it in batches (R7052000). */
type SceneState = { pack: string; left: number; all: boolean };

/**
 * The panel. `revision` is how many times the page has asked it to read the packs again; `bought` is the
 * last pack the page bought, whose count the panel takes with no read (R3211000). `onChanged` hands the
 * page each opening's answer, and `onClosed` tells it the scene closed after at least one opening, the
 * one moment it reads what the answers did not carry.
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
  const [loadError, setLoadError] = useState<string | null>(null);
  const [scene, setScene] = useState<SceneState | null>(null);
  const [round, setRound] = useState(0);
  const [opened, setOpened] = useState<OpenedPackResponse | null>(null);
  const [openError, setOpenError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [attempt, setAttempt] = useState(0);
  // The read in flight is the one for this token, revision and attempt until it answers.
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
          setLoadError(null);
          setReadDone(readKey);
        }
      },
      (cause: unknown) => {
        if (!canceled) {
          setReadDone(readKey);
          // R2125000: a read that fails behind kept packs leaves them and says nothing; only a first visit says why.
          const kept = cachedRead<PacksResponse>(token, keptPaths.packs);
          if (kept === undefined) {
            setLoadError(messageOf(cause));
          } else {
            setInfo(kept);
            setLoadError(null);
          }
        }
      },
    );
    return () => {
      canceled = true;
    };
  }, [token, readKey]);

  // R3211000: a buy's answer holds the count it left; the panel shows it with no read. Folded in
  // during render, once per answer (the first render's included).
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
    // R5571000: warm the collection read without waiting on it: a late landing never re-renders
    // and a failure leaves null, so the opening never waits and the stamps always show.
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
          setOpenError(messageOf(refused));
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
          setOpenError(`${messageOf(refused)} (${String(toOpen.current)} left)`);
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
      {loadError === null ? null : (
        <>
          <p className="notice" role="alert" data-testid={packTestid.loadError}>
            {t(loadError)}
          </p>
          <div className="account-actions">
            <button
              type="button"
              data-testid={packTestid.retry}
              disabled={reading}
              onClick={() => {
                setAttempt((before) => before + 1);
              }}
            >
              {t("Try again")}
            </button>
          </div>
        </>
      )}
      {info === null && loadError === null ? (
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
          opened={opened}
          busy={busy}
          error={openError}
          left={left}
          batch={batch}
          collection={dealtCollection}
          onTear={tear}
          onNext={next}
          onClose={close}
        />
      )}
    </div>
  );
}

