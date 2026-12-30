// A Stack pile's wheel while it is open (R10178000): the faces of the cards beneath the top, built here so
// that a closed pile builds none (#8073). Each entry the view lists is a card this seat may read or a bare
// back; nothing is worked out here (CLAUDE.md rule 7).

import { useContext, useMemo, type ReactElement } from "react";

import type { BackrowView } from "@jackioh/shared";

import { CatalogContext, MatchCardsContext, unknownCard, withMatchDefs, type CardLookup } from "../../game/catalog.ts";
import { liveFace } from "../../game/faces.ts";
import { t, useLocale, type Locale } from "../../i18n/i18n.ts";
import { REVEAL_AT_LABEL, REVEAL_AT_SHEET, UNREVEALED_NOTE } from "../faceDown.ts";
import StackSheet, { type BeneathCard, type StackSheetProps } from "./StackSheet.tsx";

/** A card beneath as the view says it stands: its live numbers, its tuning, its counters. */
function beneathCard(lookup: CardLookup | null, entry: NonNullable<BackrowView>, locale: Locale): BeneathCard | null {
  if (entry.faceDown) return null;
  const infoOf = (defId: string, radiant: boolean) => lookup?.(defId, radiant) ?? unknownCard(defId);
  const copies = entry.copies;
  const copied = copies === undefined ? undefined : infoOf(copies.defId, copies.radiant).def;
  const facts = { type: entry.type, ...(copied === undefined ? {} : { copied }) };
  const face = liveFace(infoOf(entry.defId, entry.radiant), entry.unit ?? entry, facts, locale);
  return {
    id: entry.instanceId,
    // B2.7: drawn as the type the view names, as the board draws a backrow card.
    face: { ...face, type: entry.type },
    // R371, R1046: your own face-down card says so, and when it reveals, as it does on top of a pile.
    ...(entry.unrevealed === true ? { note: t(UNREVEALED_NOTE) } : {}),
    ...(entry.unrevealed === true && entry.revealAt !== undefined
      ? { noteDetail: t(REVEAL_AT_SHEET, { when: t(REVEAL_AT_LABEL[entry.revealAt] ?? "") }) }
      : {}),
  };
}

export type PileWheelProps = Omit<StackSheetProps, "beneath"> & { beneath?: readonly BackrowView[] };

export default function PileWheel({ beneath, ...sheet }: PileWheelProps): ReactElement {
  const catalog = useContext(CatalogContext);
  const match = useContext(MatchCardsContext);
  const locale = useLocale();
  const cards = useMemo(() => {
    const lookup = withMatchDefs(catalog, match.defs);
    return beneath?.map((entry) => (entry === null ? null : beneathCard(lookup, entry, locale)));
  }, [beneath, catalog, match.defs, locale]);
  return <StackSheet {...sheet} beneath={cards} />;
}
