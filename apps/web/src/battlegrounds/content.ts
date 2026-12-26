// The mode's content and numbers, read from the engine module once.

import type { BgBackrow, BgConstants, BgContent, BgSpell, BgUnit } from "@jackioh/run";

import { battlegrounds } from "../wasm/index.ts";

let content: BgContent | null = null;
let constants: BgConstants | null = null;

export function bgContent(): BgContent {
  if (content === null) {
    const answer = battlegrounds("content");
    if (answer.answer !== "content") throw new Error(`the content's answer was ${answer.answer}`);
    content = answer.content;
  }
  return content;
}

export function bgConstants(): BgConstants {
  if (constants === null) {
    const answer = battlegrounds("constants");
    if (answer.answer !== "constants") throw new Error(`the constants' answer was ${answer.answer}`);
    constants = answer.constants;
  }
  return constants;
}

export type BgCardEntry =
  | { kind: "unit"; entry: BgUnit }
  | { kind: "spell"; entry: BgSpell }
  | { kind: "backrow"; entry: BgBackrow };

/** The entry a card's id names: an id is one card's across the three kinds. */
export function bgEntry(id: string): BgCardEntry | null {
  const { units, spells, backrow } = bgContent();
  const unit = units[id];
  if (unit !== undefined) return { kind: "unit", entry: unit };
  const spell = spells[id];
  if (spell !== undefined) return { kind: "spell", entry: spell };
  const card = backrow[id];
  return card === undefined ? null : { kind: "backrow", entry: card };
}
