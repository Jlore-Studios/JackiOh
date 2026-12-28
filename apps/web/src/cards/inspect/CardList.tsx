// Public graveyards/exile piles or the viewer's library (§10.8; R310, R313) in caller order, in
// inspect's sole slot (B23); entries are faces/counts or unopened backs (R312). B5 E11: the board
// supplies `play` only for `legalActions`; this client only reports it (CLAUDE.md rule 7). R1571000:
// where "Play" would be, an unplayable face says why, unclickable. R2121000: a swipe down closes it.
// R3221000: it closes by its ✕ at the top right.

import { useLayoutEffect, useRef, useState } from "react";
import type { ReactElement } from "react";
import { createPortal } from "react-dom";
import type { PlayerView } from "@jackioh/shared";
import { formatNumber, t, useLocale, type Locale } from "../../i18n/i18n.ts";
import type { CardLookup } from "../../game/catalog.ts";
import { cardsWord } from "../../game/countWords.ts";
import { DialogClose } from "../../game/Dialog.tsx";
import { POOL_FIRST_CARDS, mountedAt, poolCell, type PoolWindow } from "../../game/deckbuilder/poolWindow.ts";
import { usePoolWindow } from "../../game/deckbuilder/usePoolWindow.ts";
import { CardBack } from "../CardBack.tsx";
import { CardFace } from "../CardFace.tsx";
import { FACE_ASPECT } from "../constants.ts";
import type { FaceModel } from "../model.ts";
import {
  LIST_PREVIEW_COLUMNS,
  LIST_PREVIEW_FACE_HEIGHT_PX,
  LIST_PREVIEW_GAP_PX,
  LIST_PREVIEW_HEADER_PX,
  LIST_PREVIEW_MAX,
  LIST_PREVIEW_PADDING_PX,
} from "./constants.ts";
import { Glossary } from "./Glossary.tsx";
import { Printed } from "./Printed.tsx";
import { TermTips } from "../TermTip.tsx";
import { placePreview, type PreviewPrefer, type Rect } from "./placement.ts";
import { OVERLAY_ROOT_PROPS, useModalOverlay } from "./store.ts";
import { SHEET_HANDLE_PROPS, SheetGrip, useSheetSwipe } from "./useSheetSwipe.tsx";
import {
  INSPECT_CLOSE,
  INSPECT_FACE,
  INSPECT_LIST_BACK,
  INSPECT_LIST_CARD,
  INSPECT_LIST_COUNT,
  INSPECT_LIST_DETAIL,
  INSPECT_LIST_HOVER,
  INSPECT_LIST_MORE,
  INSPECT_LIST_SHEET,
  INSPECT_SCRIM,
} from "./testids.ts";
import "./inspect.css";
import "./list-play.css";

/** One face in the list, or a card back (`face: null`, R312); `key` is stable for what it shows. */
export type CardListEntry = {
  key: string;
  face: FaceModel | null;
  count?: number;
  play?: CardListPlay;
  /** R1297000: the card back a faceless entry wears (the viewer's own pick, board.tsx). */
  back?: string;
};

/** B5 E11: a card the viewer may play from this pile now. `testId` is the button's (`pile-play-<id>`, game/contract.ts). */
export type CardListPlay = { testId: string; glow: boolean; onPlay: () => void };

/**
 * #8626: a pile row without its face: everything the list shows but the face (key, count,
 * play, back). The board builds one per card of the whole pile without calling the face
 * model; the preview and the sheet build faces only for the rows they show.
 */
export type CardListDescriptor = {
  key: string;
  count?: number;
  play?: CardListPlay;
  /** R1297000: the card back a faceless entry wears (the viewer's own pick, board.tsx). */
  back?: string;
};

/**
 * #8626: a pile's lazy list: its faceless descriptors in order, a face builder over them,
 * and what invalidates the sheet's face cache. `faceAt(at)` builds the face of
 * `descriptors[at]` (null for a back, R312); the sheet calls it only for mounted rows.
 */
export type CardListSource = {
  descriptors: readonly CardListDescriptor[];
  faceAt: (at: number) => FaceModel | null;
  view: PlayerView;
  lookup: CardLookup | null;
};

const PLAY_WORD = "Play";

/** R1571000: the StateNotes glyph's sibling. */
const PLAY_REASON_GLYPH = "⊘";

function PlayReason({ reason }: { reason: string }): ReactElement {
  return (
    <span className="inspect-list-play-reason" data-state="playReason">
      <span aria-hidden="true">{PLAY_REASON_GLYPH}</span>
      <span>{t(reason)}</span>
    </span>
  );
}

export type CardListProps = {
  /** What the list is, in words: "Your graveyard". */
  title: string;
  entries: readonly CardListEntry[];
  /** What the order of the entries is, in words. */
  order?: string;
};

/** A pile's entries come newest first (the board's `Pile`). */
export const DEFAULT_ORDER = "Newest first";

/** What a card back in the list is called (R312). */
const UNKNOWN_NAME = "Unknown card";

function countOf(entry: { count?: number }): number {
  return entry.count ?? 1;
}

function totalOf(entries: readonly { count?: number }[]): number {
  return entries.reduce((sum, entry) => sum + countOf(entry), 0);
}

function nameOf(entry: CardListEntry): string {
  return entry.face?.name ?? t(UNKNOWN_NAME);
}

function entryLabel(entry: CardListEntry): string {
  const count = countOf(entry);
  return count > 1 ? `${formatNumber(count)} × ${nameOf(entry)}` : nameOf(entry);
}

function EntryFace({ entry }: { entry: CardListEntry }): ReactElement {
  const count = countOf(entry);
  return (
    <>
      {entry.face === null ? <CardBack back={entry.back} /> : <CardFace face={entry.face} layout="full" />}
      {count > 1 ? (
        <span className="inspect-list-badge" aria-hidden="true">
          ×{formatNumber(count)}
        </span>
      ) : null}
    </>
  );
}

function PlayButton({ entry, play, onClose }: { entry: CardListEntry; play: CardListPlay; onClose: () => void }): ReactElement {
  return (
    <button
      type="button"
      className="inspect-list-play"
      data-testid={play.testId}
      data-legal="true"
      data-glow={play.glow ? "ready" : undefined}
      aria-label={t("Play {name}", { name: nameOf(entry) })}
      onClick={() => {
        play.onPlay();
        onClose();
      }}
    >
      {t(PLAY_WORD)}
    </button>
  );
}

/** The preview's size before layout, from the numbers inspect.css uses. */
function estimatedSize(shown: number, more: boolean): { width: number; height: number } {
  const columns = Math.max(1, Math.min(LIST_PREVIEW_COLUMNS, shown));
  const rows = Math.max(1, Math.ceil(shown / columns));
  const faceWidth = LIST_PREVIEW_FACE_HEIGHT_PX * FACE_ASPECT;
  const width = columns * faceWidth + (columns - 1) * LIST_PREVIEW_GAP_PX + 2 * LIST_PREVIEW_PADDING_PX;
  const height =
    LIST_PREVIEW_HEADER_PX * (more ? 2 : 1) +
    rows * LIST_PREVIEW_FACE_HEIGHT_PX +
    rows * LIST_PREVIEW_GAP_PX +
    2 * LIST_PREVIEW_PADDING_PX;
  return { width, height };
}

function viewportSize(): { width: number; height: number } {
  return { width: window.innerWidth, height: window.innerHeight };
}

/** #8626: what the hover preview lists: either faced entries (a small hand) or a lazy pile source. */
export type CardListPreviewProps = {
  title: string;
  order?: string;
  anchor: Rect;
  prefer?: PreviewPrefer;
} & ({ entries: readonly CardListEntry[]; source?: undefined } | { source: CardListSource; entries?: undefined });

export function CardListPreview({
  title,
  order = DEFAULT_ORDER,
  anchor,
  prefer = "beside",
  ...rest
}: CardListPreviewProps): ReactElement {
  useLocale();
  const ref = useRef<HTMLDivElement>(null);
  // #8626: cap-then-build for a pile source: at most LIST_PREVIEW_MAX faces, while the
  // totals still count the whole pile. An eager caller keeps the old slice-then-show.
  let shown: CardListEntry[];
  let total: number;
  if (rest.source !== undefined) {
    const { descriptors, faceAt } = rest.source;
    total = totalOf(descriptors);
    shown = [];
    for (let at = 0; at < descriptors.length && at < LIST_PREVIEW_MAX; at += 1) {
      const descriptor = descriptors[at];
      if (descriptor === undefined) continue;
      shown.push({
        key: descriptor.key,
        face: faceAt(at),
        ...(descriptor.count === undefined ? {} : { count: descriptor.count }),
        ...(descriptor.play === undefined ? {} : { play: descriptor.play }),
        ...(descriptor.back === undefined ? {} : { back: descriptor.back }),
      });
    }
  } else {
    shown = rest.entries.slice(0, LIST_PREVIEW_MAX);
    total = totalOf(rest.entries);
  }
  // The cards the faces left out, not the faces: a grouped entry stands for several.
  const more = total - totalOf(shown);
  const placed = placePreview(anchor, viewportSize(), estimatedSize(shown.length, more > 0), prefer);

  // Once laid out, place it again by its real size. jsdom has no layout and keeps the estimate.
  useLayoutEffect(() => {
    const element = ref.current;
    if (element === null) return;
    const width = element.offsetWidth;
    const height = element.offsetHeight;
    if (width === 0 || height === 0) return;
    const measured = placePreview(anchor, viewportSize(), { width, height }, prefer);
    element.style.left = `${String(measured.left)}px`;
    element.style.top = `${String(measured.top)}px`;
    element.dataset.side = measured.side;
  });

  return createPortal(
    <div
      ref={ref}
      className="inspect-list-hover"
      data-testid={INSPECT_LIST_HOVER}
      data-side={placed.side}
      aria-hidden="true"
      style={{ position: "fixed", left: placed.left, top: placed.top, pointerEvents: "none" }}
      {...OVERLAY_ROOT_PROPS}
    >
      <span className="inspect-list-head">
        <span className="inspect-list-title">{t(title)}</span>
        <span className="inspect-list-count" data-testid={INSPECT_LIST_COUNT} data-count={total}>
          {cardsWord(total)}
        </span>
        <span className="inspect-list-order">{t(order)}</span>
      </span>
      <span className="inspect-list-grid">
        {shown.map((entry) => (
          <span
            key={entry.key}
            className={entry.face === null ? "inspect-list-face inspect-list-face--unknown" : "inspect-list-face"}
            data-testid={INSPECT_LIST_CARD}
            data-def-name={entry.face?.name ?? ""}
            data-count={countOf(entry)}
            data-unknown={entry.face === null ? "true" : undefined}
          >
            <EntryFace entry={entry} />
          </span>
        ))}
      </span>
      {more > 0 ? (
        <span className="inspect-list-more" data-testid={INSPECT_LIST_MORE}>
          {t("{more} more · tap to see them all", { more: formatNumber(more) })}
        </span>
      ) : null}
    </div>,
    document.body,
  );
}

/**
 * #7222: the sheet grid's selector for a card, which sets a row's height (`readShape`): every tile
 * holds exactly one face, all one height (`--list-face-h` in inspect.css).
 */
const SHEET_CARD = ".inspect-list-face";

/**
 * #7222: the sheet grid's row tracks for `count` cards. The pool's `poolRowTracks` fixes every row
 * at face height, which would paint a Play button or play reason standing under a face underneath
 * the next row's tile, hiding and unclicking it. Pile rows are not one height, so each track starts
 * at face height and grows where its own tiles need it; the tracks still hold every row's place, so
 * the scrollbar and every card's place stay the whole pile's. The window math (`poolWindow`,
 * `mountedAt`, `poolCell`) is still the pool's verbatim: the pile caps at 60 entries, so the few
 * taller rows move the band-to-row mapping by far less than the window's overscan.
 */
function sheetRowTracks(count: number, mounted: PoolWindow): string {
  return `repeat(${String(Math.ceil(count / mounted.columns))}, minmax(${String(mounted.rowHeight)}px, auto))`;
}

function FaceTile({
  entry,
  face,
  area,
  onOpen,
  onClose,
}: {
  entry: CardListEntry;
  face: FaceModel;
  /** #7222: the grid cell the windowed grid places the tile in; absent, the tile takes part in the grid's flow. */
  area?: string;
  onOpen: () => void;
  onClose: () => void;
}): ReactElement {
  // #7222: only the tile itself (the grid item under `li { display: contents }`) takes the
  // cell: the wrapper below when a Play button or reason stands under the face, the face button
  // when it stands alone. The tile stays in the grid's flow (never absolutely placed): its track
  // grows past face height where the wrapper's controls need it. The face button inside the wrapper
  // stays in the wrapper's flow, under the face, as before this change.
  const placed = area === undefined ? undefined : { gridArea: area };
  const lone = entry.play === undefined && face.playReason === undefined;
  const button = (
    <button
      type="button"
      className={
        lone && area !== undefined
          ? "inspect-list-face inspect-list-face--button inspect-list-placed"
          : "inspect-list-face inspect-list-face--button"
      }
      style={lone ? placed : undefined}
      data-testid={INSPECT_LIST_CARD}
      data-def-name={face.name}
      data-count={countOf(entry)}
      data-entry-key={entry.key}
      aria-label={t("{label}: show it large", { label: entryLabel(entry) })}
      onClick={onOpen}
    >
      <EntryFace entry={entry} />
    </button>
  );
  if (entry.play === undefined) {
    if (face.playReason === undefined) return button;
    return (
      <span
        className={area === undefined ? "inspect-list-playable" : "inspect-list-playable inspect-list-placed"}
        style={placed}
        data-playable="false"
      >
        {button}
        <PlayReason reason={face.playReason} />
      </span>
    );
  }
  return (
    <span
      className={area === undefined ? "inspect-list-playable" : "inspect-list-playable inspect-list-placed"}
      style={placed}
      data-playable="true"
    >
      {button}
      <PlayButton entry={entry} play={entry.play} onClose={onClose} />
    </span>
  );
}

/** #8626: what the list sheet lists: either faced entries (a small hand) or a lazy pile source. */
export type CardListSheetProps = {
  title: string;
  order?: string;
  onClose: () => void;
} & ({ entries: readonly CardListEntry[]; source?: undefined } | { source: CardListSource; entries?: undefined });

export function CardListSheet(props: CardListSheetProps): ReactElement {
  if (props.source !== undefined) {
    const { title, source, order = DEFAULT_ORDER, onClose } = props;
    return <CardListSheetLazy title={title} source={source} order={order} onClose={onClose} />;
  }
  const { title, entries, order = DEFAULT_ORDER, onClose } = props;
  return <CardListSheetEager title={title} entries={entries} order={order} onClose={onClose} />;
}

function CardListSheetEager({
  title,
  entries,
  order = DEFAULT_ORDER,
  onClose,
}: {
  title: string;
  entries: readonly CardListEntry[];
  order?: string;
  onClose: () => void;
}): ReactElement {
  useLocale();
  const closeButton = useRef<HTMLButtonElement>(null);
  const backButton = useRef<HTMLButtonElement>(null);
  const grid = useRef<HTMLUListElement>(null);
  const modal = useModalOverlay(onClose, closeButton);
  const { sheetRef, scrimRef, handlers: swipeHandlers } = useSheetSwipe(modal.close);
  const [open, setOpen] = useState<string | null>(null);
  // #7222: the grid mounts only the rows near the view, like the pool's (poolWindow.ts,
  // usePoolWindow.ts): a pile holds dozens of entries, each a full face with TermTips and art.
  // The detail branch below mounts one face and needs no window. With no layout (a test's jsdom)
  // every entry mounts, as before.
  const view = usePoolWindow(grid, entries.length, SHEET_CARD);
  // The card that has focus stays mounted where the grid scrolls away from it, or the focus would
  // fall to the page; the Back button's return below finds its tile the same way.
  const [held, setHeld] = useState<string | null>(null);
  const rows = view === null || view === "all" ? null : view;
  const heldAt = held === null ? -1 : entries.findIndex((entry) => entry.key === held);
  const mounted = mountedAt(view, entries.length, heldAt, POOL_FIRST_CARDS);
  // A back opens nothing: it has no face to show large.
  const openedEntry = open === null ? undefined : entries.find((entry) => entry.key === open);
  const opened: FaceModel | undefined = openedEntry?.face ?? undefined;
  // B5 E11: the face opened large keeps its "Play" while it is listed.
  const openedPlay = opened === undefined ? undefined : openedEntry?.play;
  const openedReason = openedPlay === undefined ? opened?.playReason : undefined;
  const total = totalOf(entries);
  /** The face last opened, so Back refocuses it rather than dropping focus on <body>. */
  const returnTo = useRef<string | null>(null);

  // Changing views removes the focused button, so move focus to Back or its returning tile.
  useLayoutEffect(() => {
    if (opened !== undefined) {
      backButton.current?.focus({ preventScroll: true });
      return;
    }
    const key = returnTo.current;
    if (key === null) return;
    returnTo.current = null;
    const tile = [...(grid.current?.querySelectorAll<HTMLButtonElement>("[data-entry-key]") ?? [])].find(
      (element) => element.dataset.entryKey === key,
    );
    tile?.focus();
  }, [opened]);

  return createPortal(
    <div className="inspect-layer inspect-layer--list" {...modal.layerProps}>
      <div className="inspect-scrim" ref={scrimRef} data-testid={INSPECT_SCRIM} aria-hidden="true" {...modal.dismissProps} />
      <div
        className="inspect-list-sheet"
        ref={sheetRef}
        data-testid={INSPECT_LIST_SHEET}
        role="dialog"
        aria-modal="true"
        aria-label={t(title)}
        {...swipeHandlers}
      >
        <SheetGrip />
        <header className="inspect-list-head" {...SHEET_HANDLE_PROPS}>
          <h2 className="inspect-list-title">{t(title)}</h2>
          <span className="inspect-list-count" data-testid={INSPECT_LIST_COUNT} data-count={total}>
            {cardsWord(total)}
          </span>
          <span className="inspect-list-order">{t(order)}</span>
        </header>

        {opened === undefined ? (
          <ul
            ref={grid}
            className={
              rows === null
                ? "inspect-list-grid inspect-list-grid--sheet"
                : "inspect-list-grid inspect-list-grid--sheet inspect-list-grid--virtual"
            }
            style={rows === null ? undefined : { gridTemplateRows: sheetRowTracks(entries.length, rows) }}
            onFocus={(event) => {
              const item =
                event.target instanceof Element
                  ? event.target.closest<HTMLElement>("li.inspect-list-item")
                  : null;
              setHeld(item?.querySelector<HTMLElement>("[data-entry-key]")?.dataset.entryKey ?? null);
            }}
            onBlur={(event) => {
              // Focus moving to another tile of the grid is the next tile's focus to say.
              if (!(event.relatedTarget instanceof Node && event.currentTarget.contains(event.relatedTarget)))
                setHeld(null);
            }}
          >
            {mounted.map((at) => {
              const entry = entries[at];
              if (entry === undefined) return null;
              const area = rows === null ? undefined : poolCell(at, rows.columns);
              return (
                <li key={entry.key} className="inspect-list-item">
                  {entry.face === null ? (
                    <span
                      className={
                        area === undefined
                          ? "inspect-list-face inspect-list-face--unknown"
                          : "inspect-list-face inspect-list-face--unknown inspect-list-placed"
                      }
                      style={area === undefined ? undefined : { gridArea: area }}
                      data-testid={INSPECT_LIST_CARD}
                      data-def-name=""
                      data-count={countOf(entry)}
                      data-unknown="true"
                      role="img"
                      aria-label={entryLabel(entry)}
                    >
                      <EntryFace entry={entry} />
                    </span>
                  ) : (
                    <FaceTile
                      entry={entry}
                      face={entry.face}
                      area={area}
                      onOpen={() => setOpen(entry.key)}
                      onClose={onClose}
                    />
                  )}
                </li>
              );
            })}
          </ul>
        ) : (
          <div className="inspect-list-detail" data-testid={INSPECT_LIST_DETAIL}>
            {/* R2098000: a pile's dialog allows controls, so the opened face's terms are tab stops that show their rule. */}
            <TermTips focusable>
              <div className="inspect-face inspect-face--list" data-testid={INSPECT_FACE}>
                <CardFace face={opened} layout="full" />
              </div>
              <Printed face={opened} />
            </TermTips>
            <Glossary entries={opened.glossary} chinese={opened.chinese} />
          </div>
        )}

        {/* The row of answers to a face opened large; the grid has none. */}
        {opened === undefined ? null : (
          <div className="inspect-list-actions">
            {openedPlay !== undefined && openedEntry !== undefined ? (
              <PlayButton entry={openedEntry} play={openedPlay} onClose={onClose} />
            ) : null}
            {openedReason === undefined ? null : <PlayReason reason={openedReason} />}
            <button
              ref={backButton}
              type="button"
              className="inspect-close inspect-list-back"
              data-testid={INSPECT_LIST_BACK}
              onClick={() => {
                returnTo.current = open;
                setOpen(null);
              }}
            >
              {t("All cards")}
            </button>
          </div>
        )}
        {/* R3221000: the one ✕ every dialog closes by, at the top right. */}
        <DialogClose buttonRef={closeButton} testid={INSPECT_CLOSE} {...modal.dismissProps} />
      </div>
    </div>,
    document.body,
  );
}

/**
 * #8626: the pile sheet over a lazy source: the window math (`usePoolWindow` + `mountedAt` +
 * `poolCell` + `POOL_OVERSCAN`) is the eager sheet's verbatim, but faces are built only for
 * mounted rows, through the log's keyed cache (#8178): a new view, lookup or locale empties
 * it, and a cached null (a back, R312) counts as cached. The key is the entry's stable key
 * (an instance id, a library group, `"unknown"`), never its position, so a window move never
 * shows a stale face. Faces build synchronously during render of mounted rows only;
 * scrolling only moves the window, never awaits a face.
 */
function CardListSheetLazy({
  title,
  source,
  order = DEFAULT_ORDER,
  onClose,
}: {
  title: string;
  source: CardListSource;
  order?: string;
  onClose: () => void;
}): ReactElement {
  const locale = useLocale();
  const closeButton = useRef<HTMLButtonElement>(null);
  const backButton = useRef<HTMLButtonElement>(null);
  const grid = useRef<HTMLUListElement>(null);
  const modal = useModalOverlay(onClose, closeButton);
  const { sheetRef, scrimRef, handlers: swipeHandlers } = useSheetSwipe(modal.close);
  const [open, setOpen] = useState<string | null>(null);
  const { descriptors, faceAt, view, lookup } = source;
  // #7222: the grid mounts only the rows near the view, like the pool's, as the eager sheet does.
  const poolView = usePoolWindow(grid, descriptors.length, SHEET_CARD);
  // The card that has focus stays mounted where the grid scrolls away from it, or the focus would
  // fall to the page; the Back button's return below finds its tile the same way.
  const [held, setHeld] = useState<string | null>(null);
  const rows = poolView === null || poolView === "all" ? null : poolView;
  const heldAt = held === null ? -1 : descriptors.findIndex((descriptor) => descriptor.key === held);
  const mounted = mountedAt(poolView, descriptors.length, heldAt, POOL_FIRST_CARDS);
  // A back opens nothing: it has no face to show large. Its index joins the fill below so the
  // opened face reads from the same cache as the grid's tiles.
  const openedAt = open === null ? -1 : descriptors.findIndex((descriptor) => descriptor.key === open);
  type FaceCache = { lookup: CardLookup | null; view: PlayerView; locale: Locale; map: ReadonlyMap<string, FaceModel | null> };
  const [faceCache, setFaceCache] = useState<FaceCache>(() => ({ lookup, view, locale, map: new Map() }));
  let latest = faceCache;
  if (faceCache.lookup !== lookup || faceCache.view !== view || faceCache.locale !== locale) {
    latest = { lookup, view, locale, map: new Map() };
  }
  const missing: { at: number; key: string }[] = [];
  const needed = openedAt < 0 ? mounted : [...mounted, openedAt];
  for (const at of needed) {
    const descriptor = descriptors[at];
    if (descriptor === undefined) continue;
    if (!latest.map.has(descriptor.key)) missing.push({ at, key: descriptor.key });
  }
  if (missing.length > 0) {
    const map = new Map(latest.map);
    for (const { at, key } of missing) map.set(key, faceAt(at));
    latest = { lookup, view, locale, map };
  }
  if (latest !== faceCache) setFaceCache(latest);
  const faceOf = (at: number): FaceModel | null => {
    const descriptor = descriptors[at];
    if (descriptor === undefined) return null;
    return latest.map.get(descriptor.key) ?? null;
  };
  const entryOf = (at: number): CardListEntry | undefined => {
    const descriptor = descriptors[at];
    if (descriptor === undefined) return undefined;
    return {
      key: descriptor.key,
      face: faceOf(at),
      ...(descriptor.count === undefined ? {} : { count: descriptor.count }),
      ...(descriptor.play === undefined ? {} : { play: descriptor.play }),
      ...(descriptor.back === undefined ? {} : { back: descriptor.back }),
    };
  };
  const openedEntry = openedAt < 0 ? undefined : entryOf(openedAt);
  const opened: FaceModel | undefined = openedEntry?.face ?? undefined;
  // B5 E11: the face opened large keeps its "Play" while it is listed.
  const openedPlay = opened === undefined ? undefined : openedEntry?.play;
  const openedReason = openedPlay === undefined ? opened?.playReason : undefined;
  const total = totalOf(descriptors);
  /** The face last opened, so Back refocuses it rather than dropping focus on <body>. */
  const returnTo = useRef<string | null>(null);

  // Changing views removes the focused button, so move focus to Back or its returning tile.
  useLayoutEffect(() => {
    if (opened !== undefined) {
      backButton.current?.focus({ preventScroll: true });
      return;
    }
    const key = returnTo.current;
    if (key === null) return;
    returnTo.current = null;
    const tile = [...(grid.current?.querySelectorAll<HTMLButtonElement>("[data-entry-key]") ?? [])].find(
      (element) => element.dataset.entryKey === key,
    );
    tile?.focus();
  }, [opened]);

  return createPortal(
    <div className="inspect-layer inspect-layer--list" {...modal.layerProps}>
      <div className="inspect-scrim" ref={scrimRef} data-testid={INSPECT_SCRIM} aria-hidden="true" {...modal.dismissProps} />
      <div
        className="inspect-list-sheet"
        ref={sheetRef}
        data-testid={INSPECT_LIST_SHEET}
        role="dialog"
        aria-modal="true"
        aria-label={t(title)}
        {...swipeHandlers}
      >
        <SheetGrip />
        <header className="inspect-list-head" {...SHEET_HANDLE_PROPS}>
          <h2 className="inspect-list-title">{t(title)}</h2>
          <span className="inspect-list-count" data-testid={INSPECT_LIST_COUNT} data-count={total}>
            {cardsWord(total)}
          </span>
          <span className="inspect-list-order">{t(order)}</span>
        </header>

        {opened === undefined ? (
          <ul
            ref={grid}
            className={
              rows === null
                ? "inspect-list-grid inspect-list-grid--sheet"
                : "inspect-list-grid inspect-list-grid--sheet inspect-list-grid--virtual"
            }
            style={rows === null ? undefined : { gridTemplateRows: sheetRowTracks(descriptors.length, rows) }}
            onFocus={(event) => {
              const item =
                event.target instanceof Element
                  ? event.target.closest<HTMLElement>("li.inspect-list-item")
                  : null;
              setHeld(item?.querySelector<HTMLElement>("[data-entry-key]")?.dataset.entryKey ?? null);
            }}
            onBlur={(event) => {
              // Focus moving to another tile of the grid is the next tile's focus to say.
              if (!(event.relatedTarget instanceof Node && event.currentTarget.contains(event.relatedTarget)))
                setHeld(null);
            }}
          >
            {mounted.map((at) => {
              const entry = entryOf(at);
              if (entry === undefined) return null;
              const area = rows === null ? undefined : poolCell(at, rows.columns);
              return (
                <li key={entry.key} className="inspect-list-item">
                  {entry.face === null ? (
                    <span
                      className={
                        area === undefined
                          ? "inspect-list-face inspect-list-face--unknown"
                          : "inspect-list-face inspect-list-face--unknown inspect-list-placed"
                      }
                      style={area === undefined ? undefined : { gridArea: area }}
                      data-testid={INSPECT_LIST_CARD}
                      data-def-name=""
                      data-count={countOf(entry)}
                      data-unknown="true"
                      role="img"
                      aria-label={entryLabel(entry)}
                    >
                      <EntryFace entry={entry} />
                    </span>
                  ) : (
                    <FaceTile
                      entry={entry}
                      face={entry.face}
                      area={area}
                      onOpen={() => setOpen(entry.key)}
                      onClose={onClose}
                    />
                  )}
                </li>
              );
            })}
          </ul>
        ) : (
          <div className="inspect-list-detail" data-testid={INSPECT_LIST_DETAIL}>
            {/* R2098000: a pile's dialog allows controls, so the opened face's terms are tab stops that show their rule. */}
            <TermTips focusable>
              <div className="inspect-face inspect-face--list" data-testid={INSPECT_FACE}>
                <CardFace face={opened} layout="full" />
              </div>
              <Printed face={opened} />
            </TermTips>
            <Glossary entries={opened.glossary} chinese={opened.chinese} />
          </div>
        )}

        {/* The row of answers to a face opened large; the grid has none. */}
        {opened === undefined ? null : (
          <div className="inspect-list-actions">
            {openedPlay !== undefined && openedEntry !== undefined ? (
              <PlayButton entry={openedEntry} play={openedPlay} onClose={onClose} />
            ) : null}
            {openedReason === undefined ? null : <PlayReason reason={openedReason} />}
            <button
              ref={backButton}
              type="button"
              className="inspect-close inspect-list-back"
              data-testid={INSPECT_LIST_BACK}
              onClick={() => {
                returnTo.current = open;
                setOpen(null);
              }}
            >
              {t("All cards")}
            </button>
          </div>
        )}
        {/* R3221000: the one ✕ every dialog closes by, at the top right. */}
        <DialogClose buttonRef={closeButton} testid={INSPECT_CLOSE} {...modal.dismissProps} />
      </div>
    </div>,
    document.body,
  );
}
