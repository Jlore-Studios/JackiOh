// R6823000, R7324001: a card's AI competence as the WebAssembly module reads it (`jackioh_ai::ai_competence`), kept
// per card for the page's life: the figure is the module's, read off the card's script and the sweep's tables, so it
// never changes while the page is open, and the Cards and Tokens tables read it for every row and every sort. No
// server figure (rule 7): it shows while the server's figures load or fail.

import { aiCompetence, type AiCompetence } from "../wasm/index.ts";

const read = new Map<string, AiCompetence | null>();

/** R6823000: `cardId`'s AI competence, or null for a definition with no figure (a fused or crafted one). */
export function competenceOf(cardId: string): AiCompetence | null {
  const kept = read.get(cardId);
  if (kept !== undefined) return kept;
  const competence = aiCompetence(cardId);
  read.set(cardId, competence);
  return competence;
}

/** R7324001: the percentage a sort by AI competence compares; null for none, which sorts last either way. */
export function competencePercent(cardId: string): number | null {
  return competenceOf(cardId)?.percent ?? null;
}
