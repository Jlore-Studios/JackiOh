// The log of a game this page already holds whole, as a Battlegrounds fight's is (R10337000): told from the game's steps,
// so none is lost however far the log falls behind the board or how far the board jumps. A match's log, whose views come
// one at a time, is told from its window and its history (useLogHistory.ts).

import { createContext } from "react";

import type { PlayerView } from "@jackioh/shared";

import type { FaceModel } from "../cards/index.ts";
import type { Locale } from "../i18n/i18n.ts";
import type { BoardMode } from "./boardMode.ts";
import { withMatchDefs, type CardLookup } from "./catalog.ts";
import { namedFace } from "./faces.ts";
import { logLines, type LogLine } from "./logLines.ts";
import type { KeptLine } from "./useLogHistory.ts";

/** The steps in order, each view with its own step's events and no older ones, and the newest one the log may tell. */
export type LogSteps = { readonly views: readonly PlayerView[]; readonly at: number };

export const LogStepsContext = createContext<LogSteps | null>(null);

type Reader = { readonly locale: Locale; readonly mode: BoardMode; readonly catalog: CardLookup | null };
type Told = Reader & { readonly lines: readonly KeptLine[] };

/** What each step was told as, to its last reader: a step's lines never change, so an arrival tells its own step alone. */
const TOLD = new WeakMap<PlayerView, Told>();

/** `line`, with the face of the card it opens made when its row is first drawn: most rows never are (#8178). */
function keptLine(key: string, line: LogLine, view: PlayerView, catalog: CardLookup | null): KeptLine {
  let face: FaceModel | null | undefined;
  return {
    key,
    type: line.event,
    text: line.text,
    get face() {
      if (face === undefined) face = line.card === undefined ? null : namedFace(withMatchDefs(catalog, view.defs), view, line.card);
      return face;
    },
  };
}

function toldStep(view: PlayerView, step: number, { locale, mode, catalog }: Reader): readonly KeptLine[] {
  const before = TOLD.get(view);
  if (before?.locale === locale && before.mode === mode && before.catalog === catalog) return before.lines;
  const lines = logLines(view, locale, mode).flatMap((line, index) =>
    line === null ? [] : [keptLine(`${view.viewer}-step-${String(step)}-${String(index)}`, line, view, catalog)],
  );
  TOLD.set(view, { locale, mode, catalog, lines });
  return lines;
}

/** Every line of the game down to its step `at`, each in the words of its own step's view. */
export function toldSteps({ views, at }: LogSteps, reader: Reader): readonly KeptLine[] {
  return views.slice(0, at + 1).flatMap((view, step) => toldStep(view, step, reader));
}
