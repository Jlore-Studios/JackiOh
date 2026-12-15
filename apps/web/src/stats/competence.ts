// R6823000, R7324001: a card's AI competence from the WebAssembly module (`jackioh_ai::ai_competence`), kept per
// card: it never changes while the page is open, and every row and sort reads it.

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

/** R7324001: the percentage a sort compares; null sorts last either way. */
export function competencePercent(cardId: string): number | null {
  return competenceOf(cardId)?.percent ?? null;
}
