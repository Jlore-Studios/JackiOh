// Lookups the tests share: a tutorial lesson, the Core filler deck and a stored older version pick.

import { DECK_SIZE } from "@jackioh/engine/config";

import { CARD_PICKS_SETTINGS_KEY, resetCosmeticsForTests } from "../cards/cosmetics.ts";
import { TUTORIAL_LESSONS, type TutorialLesson } from "../tutorial/lessons.ts";
import { registeredCatalog } from "../wasm/index.ts";

export function lesson(number: number): TutorialLesson {
  const found = TUTORIAL_LESSONS.find((candidate) => candidate.number === number);
  if (found === undefined) throw new Error(`no lesson ${String(number)}`);
  return found;
}

export function fillerDeck(): string[] {
  return Object.values(registeredCatalog())
    .filter((def) => def.set === "Core" && !def.token && !def.tags.includes("Token"))
    .sort((a, b) => Number(a.index) - Number(b.index))
    .slice(0, DECK_SIZE)
    .map((def) => def.id);
}

export function storeOlderPick(id: string, fullArt: string, augments: readonly string[]): void {
  localStorage.setItem(CARD_PICKS_SETTINGS_KEY, JSON.stringify({ [id]: { fullArt, augments } }));
  resetCosmeticsForTests();
}

export function base64url(text: string): string {
  return btoa(text).replace(/\+/g, "-").replace(/\//g, "_").replace(/(?:==?)?$/, "");
}
