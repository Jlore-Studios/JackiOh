// The enlarged card a resting mouse or pen pointer opens (B22), fixed beside the anchor. It takes no
// pointer events and is aria-hidden, so it never covers what a click aims at; for the same reason
// nothing in it can be hovered, so the cards its text names get their own column (References.tsx,
// R279) and badge states are put in words (StateNotes.tsx: tuned R386, Brittle R385, enchantments
// E39, a Unit R383; SPEC §10.8, §10.10) above the printed text, glossary, flavour (R660) and lines
// of code (E36).
//
// #1017: a face that prints less than its whole text has it on its left (Extended.tsx), grouped so it
// stays there whichever side the preview opens on; a Summit adds its next Ascent line (R280).
// R2126000, R8685000: a trigger with a `keyHint` says under the face how to inspect by key (the key works from
// the hovered trigger and the focused one). R8685000: a touch hold's preview (`pinMs`) says under the face
// that holding on pins the card, a bar filling for as long as that takes. Without either the face stays the
// group's last child.

import { useLayoutEffect, useRef } from "react";
import type { CSSProperties, ReactElement } from "react";
import { createPortal } from "react-dom";
import { CardFace } from "../CardFace.tsx";
import { useFullArt, useOwnCopy } from "../fullArt.ts";
import type { FaceModel } from "../model.ts";
import { Extended, showsFullText, useAlwaysFullText } from "./Extended.tsx";
import { Glossary } from "./Glossary.tsx";
import { estimatedPreviewSize, placePreview, previewCardHeight, type PreviewPrefer, type Rect } from "./placement.ts";
import { Flavour, showsEasterEgg } from "./Flavour.tsx";
import { flavourFor, useFlavour } from "../flavour.ts";
import { InspectNote } from "./InspectNote.tsx";
import { Printed } from "./Printed.tsx";
import { LocLine, StateNotes, hasStateNotes } from "./StateNotes.tsx";
import { namedCards, References } from "./References.tsx";
import { useDefResolver } from "../refContext.tsx";
import { t } from "../../i18n/i18n.ts";
import { ShortcutHint } from "../../shortcuts/Kbd.tsx";
import type { Shortcut } from "../../shortcuts/shortcuts.ts";
import { OVERLAY_ROOT_PROPS } from "./store.ts";
import { INSPECT_FACE, INSPECT_HOVER, INSPECT_PIN } from "./testids.ts";
import "./inspect.css";

type HoverPreviewProps = {
  face: FaceModel;
  anchor: Rect;
  prefer?: PreviewPrefer;
  note?: string;
  noteDetail?: string;
  keyHint?: Shortcut;
  /** R8685000: a touch hold's preview, which pins the card as its sheet after this many ms more of the hold. */
  pinMs?: number;
};

/** R8685000: the line under a hold's preview, its bar filling over the `pinMs` the hold has left to pin. */
export function PinHint({ pinMs }: { pinMs: number }): ReactElement {
  return (
    <div className="inspect-pin" data-testid={INSPECT_PIN} style={{ "--pin-ms": `${String(pinMs)}ms` } as CSSProperties}>
      <span className="inspect-pin-words">{t("Keep holding to pin the card")}</span>
      <span className="inspect-pin-bar" />
    </div>
  );
}

function viewportSize(): { width: number; height: number } {
  return { width: window.innerWidth, height: window.innerHeight };
}

export function HoverPreview({ face, anchor, prefer = "beside", note, noteDetail, keyHint, pinMs }: HoverPreviewProps): ReactElement {
  const ref = useRef<HTMLDivElement>(null);
  const entries = face.glossary;
  const resolve = useDefResolver();
  const fullArtOn = useFullArt(face.defId);
  // R1655000: the viewer's own card's preview wears its cosmetics, as it prints its full art.
  const own = useOwnCopy();
  const named = resolve === null ? 0 : namedCards(face, resolve).length;
  const notes = hasStateNotes(face);
  const sidecar = useFlavour();
  const flavoured = face.known && (flavourFor(face.defId, sidecar ?? {}) !== null || showsEasterEgg(face));
  const side = notes || face.printed !== null || flavoured;
  const ascentLevel = face.ascent;
  // R3838001: below an `AlwaysFullText` the panel is there whenever the face has words.
  const extended = showsFullText(face, ascentLevel, fullArtOn, useAlwaysFullText());
  // #3602: on a phone the full text stacks across the card's width, so the estimate and the face
  // use the stacked geometry inspect.css draws there; off a phone both match what was there before.
  const viewport = viewportSize();
  const cardHeight = previewCardHeight(viewport, extended);
  const placed = placePreview(
    anchor,
    viewport,
    estimatedPreviewSize(viewport, { withGlossary: entries.length > 0 || side, withRefs: named > 0, withExtended: extended }),
    prefer,
  );

  // Once laid out, place it again by its real size. jsdom has no layout and keeps the estimate.
  useLayoutEffect(() => {
    const element = ref.current;
    if (element === null) return;
    const place = (): void => {
      const width = element.offsetWidth;
      const height = element.offsetHeight;
      if (width === 0 || height === 0) return;
      const measured = placePreview(anchor, viewportSize(), { width, height }, prefer);
      element.style.left = `${measured.left}px`;
      element.style.top = `${measured.top}px`;
      element.dataset.side = measured.side;
    };
    place();
    // #3602: images (Extended's watermark) load after the first layout and grow the preview; place
    // it again when they do, so it stays inside the viewport on a phone.
    element.addEventListener("load", place, true);
    return () => {
      element.removeEventListener("load", place, true);
    };
  });

  const faceBox = (
    <div className="inspect-face" data-testid={INSPECT_FACE} style={{ height: cardHeight }}>
      {/* R3344001: the pose is read against the anchor, where the pointer is, never over the face. */}
      <CardFace face={face} layout="full" ascentLevel={ascentLevel} worn={own} tilt="window" tiltAnchor={anchor} />
      <InspectNote note={note} detail={noteDetail} />
    </div>
  );

  return createPortal(
    <div
      ref={ref}
      className="inspect-hover"
      data-testid={INSPECT_HOVER}
      data-side={placed.side}
      aria-hidden="true"
      style={{ position: "fixed", left: placed.left, top: placed.top, pointerEvents: "none" }}
      {...OVERLAY_ROOT_PROPS}
    >
      <div className="inspect-facegroup">
        <Extended face={face} ascentLevel={ascentLevel} />
        {keyHint === undefined && pinMs === undefined ? (
          faceBox
        ) : (
          <div className="inspect-face-column">
            {faceBox}
            {pinMs === undefined ? null : <PinHint pinMs={pinMs} />}
            {keyHint === undefined ? null : <ShortcutHint keys={[keyHint]} words={t("Press {keys} to inspect")} />}
          </div>
        )}
      </div>
      {entries.length > 0 || side ? (
        <div className="inspect-side">
          {notes ? <StateNotes face={face} /> : null}
          <Printed face={face} />
          <Glossary entries={entries} chinese={face.chinese} />
          {flavoured ? <Flavour defId={face.defId} easter={face.flagged === true} /> : null}
          <LocLine face={face} />
        </div>
      ) : null}
      <References face={face} />
    </div>,
    document.body,
  );
}
