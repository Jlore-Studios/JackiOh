// The bottom sheet a touch long-press opens (B24, B25) over a scrim: focus moves to its ✕ (R3221000) on
// open and back on close; Escape, the scrim, the ✕ and a swipe down (#2121, R2121000) all close it. Here a
// reference in the text is a control (R279). Beside the face: its states in words (StateNotes.tsx:
// tuned R386, Brittle R385, enchantments E39, a Unit R383; SPEC §10.8), its printed text where it
// differs (§10.10), the glossary, flavour (R660) and lines of code (E36). #1017: a face that prints
// less than its whole text has it under it, and a Summit its next Ascent line (R280).

import { useRef } from "react";
import type { ReactElement } from "react";
import { createPortal } from "react-dom";
import { useLocale } from "../../i18n/i18n.ts";
import { DialogClose } from "../../game/Dialog.tsx";
import { CardFace } from "../CardFace.tsx";
import { useOwnCopy } from "../fullArt.ts";
import type { FaceModel } from "../model.ts";
import { Extended } from "./Extended.tsx";
import { Flavour } from "./Flavour.tsx";
import { Glossary } from "./Glossary.tsx";
import { InspectNote } from "./InspectNote.tsx";
import { Printed } from "./Printed.tsx";
import { LocLine, StateNotes } from "./StateNotes.tsx";
import { RefsInteractive } from "../refContext.tsx";
import { FullScreenButton } from "../FullScreenArt.tsx";
import { useFullScreenTrigger } from "../fullscreen.ts";
import { useModalOverlay } from "./store.ts";
import { SheetGrip, useSheetSwipe } from "./useSheetSwipe.tsx";
import { INSPECT_CLOSE, INSPECT_FACE, INSPECT_SCRIM, INSPECT_SHEET } from "./testids.ts";
import "./inspect.css";

type InspectSheetProps = { face: FaceModel; onClose: () => void; note?: string; noteDetail?: string };

export function InspectSheet({ face, onClose, note, noteDetail }: InspectSheetProps): ReactElement {
  useLocale();
  const closeButton = useRef<HTMLButtonElement>(null);
  const modal = useModalOverlay(onClose, closeButton);
  const { sheetRef, scrimRef, handlers: swipeHandlers } = useSheetSwipe(modal.close);
  const ascentLevel = face.ascent;
  // R1655000: the viewer's own card's sheet wears its cosmetics, as it prints its full art.
  const own = useOwnCopy();
  const fs = useFullScreenTrigger(face, { worn: own });

  return createPortal(
    <div className="inspect-layer inspect-layer--sheet" {...modal.layerProps}>
      <div className="inspect-scrim" ref={scrimRef} data-testid={INSPECT_SCRIM} aria-hidden="true" {...modal.dismissProps} />
      <div
        className="inspect-sheet"
        ref={sheetRef}
        data-testid={INSPECT_SHEET}
        role="dialog"
        aria-modal="true"
        aria-label={face.name}
        {...swipeHandlers}
      >
        <SheetGrip />
        <div className="inspect-sheet-body">
          <RefsInteractive>
            <div className="inspect-face inspect-face--sheet" data-testid={INSPECT_FACE} {...fs.handlers}>
              <CardFace face={face} layout="full" ascentLevel={ascentLevel} worn={own} tilt="drag" />
              <InspectNote note={note} detail={noteDetail} />
            </div>
            <FullScreenButton card={face} worn={own} />
            <Extended face={face} ascentLevel={ascentLevel} />
            <StateNotes face={face} sheet />
            <Printed face={face} />
          </RefsInteractive>
          <Glossary entries={face.glossary} chinese={face.chinese} />
          {face.known ? <Flavour defId={face.defId} easter={face.flagged === true} /> : null}
          <LocLine face={face} />
        </div>
        {/* R3221000: the one ✕ every dialog closes by, at the top right. */}
        <DialogClose buttonRef={closeButton} testid={INSPECT_CLOSE} {...modal.dismissProps} />
      </div>
    </div>,
    document.body,
  );
}
