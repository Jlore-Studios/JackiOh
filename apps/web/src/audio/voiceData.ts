// Card sound lookups (docs/polish/2-sound.md, "voiceData.ts"; R655, #4130); tables load lazily.
// Reads only a `PlayerView` or a defId (rule 7, R203): `HIDDEN_DEF_ID` is never in the table.

import { type PlayerView, type PortraitId, type VoiceEmoteId } from "@jackioh/shared";

import { lookIdOf } from "../cards/lookOf.ts";
import { CARD_HOOK_NAMES, HIDDEN_DEF_ID } from "./constants.ts";
import type {
  CardAudioEntry,
  CardAudioTable,
  CardEffect,
  CardHook,
  HookAssignment,
  Persona,
  PlayableLineKind,
  VoiceKey,
  VoiceLineKind,
} from "./types.ts";

/* Lookups */

/** The recording's key. R9249053: a Battlegrounds rewrite speaks its original's recordings. */
export function voiceKey(defId: string, line: PlayableLineKind): VoiceKey {
  return `${lookIdOf(defId)}-${line}`;
}

export function voiceUrl(key: VoiceKey, hash: string): string {
  return `${import.meta.env.BASE_URL}audio/voice/${key}.m4a?v=${hash}`;
}

/** The entry for a readable card (R203), or null for the sentinel (R97, R154) or no entry (R77's fused). */
export function entryFor(table: CardAudioTable, defId: string): CardAudioEntry | null {
  if (defId === HIDDEN_DEF_ID || !Object.hasOwn(table.cards, defId)) return null;
  return table.cards[defId] ?? null;
}

/** A readable card's assignment for a hook, or null. */
export function hookFor(table: CardAudioTable, defId: string, hook: CardHook): HookAssignment | null {
  return entryFor(table, defId)?.[hook] ?? null;
}

/** The hook's line and voice, or null. R644: emote defIds (`emote-vanilla`) resolve through the emotes table. */
export function lineFor(
  table: CardAudioTable,
  defId: string,
  line: PlayableLineKind,
): { text: string; persona: Persona } | null {
  // R1088: `trigger<n>` is the n-th line of the card's trigger list (1-based). R5188000: any other hook's
  // `<hook><n>`, n from 2, is the n-th line of its pool; its first is the bare hook's.
  const numbered = /^([A-Za-z]+?)(\d+)$/.exec(line);
  const hook = numbered?.[1] ?? line;
  if (!isCardHook(hook)) return emoteLineFor(table, emotePortraitOf(defId), line as VoiceEmoteId);
  const n = numbered === null ? null : Number(numbered[2]);
  // A bare `trigger` is not a playable line: only its numbered lines are; nor is a pool's `<hook>1`.
  if (hook === "trigger" ? n === null : n !== null && n < 2) return null;
  const assignment = hookFor(table, defId, hook);
  if (assignment?.voice === undefined) return null;
  let spoken: string | undefined;
  if ("lines" in assignment) spoken = assignment.lines[(n ?? 1) - 1];
  else if (n === null) spoken = assignment.text;
  const persona = table.voices[assignment.voice];
  return spoken === undefined || persona === undefined ? null : { text: spoken, persona };
}

function isCardHook(name: string): name is CardHook {
  return (CARD_HOOK_NAMES as readonly string[]).includes(name);
}

/** R1088, R5188000: every line a readable card's hook may speak, in file order; none without a voice. */
export function hookLines(table: CardAudioTable, defId: string, hook: CardHook): PlayableLineKind[] {
  const assignment = hookFor(table, defId, hook);
  if (assignment?.voice === undefined) return [];
  if (!("lines" in assignment)) return [hook];
  return assignment.lines.map((_, i): PlayableLineKind => (hook === "trigger" ? `trigger${i + 1}` : i === 0 ? hook : `${hook}${i + 1}`));
}

/** R1088, R5188000: this time's line, drawn by the cosmetic `random` (never the match's); a sole line draws nothing. */
export function pickLine(
  table: CardAudioTable,
  defId: string,
  hook: CardHook,
  random: () => number,
): PlayableLineKind | null {
  const lines = hookLines(table, defId, hook);
  const n = lines.length;
  if (n <= 1) return lines[0] ?? null;
  return lines[Math.min(n - 1, Math.floor(random() * n))] ?? null;
}

/** R655: the hook's effects with bank names, in play order (R5188000's list). */
export function effectsFor(
  table: CardAudioTable,
  defId: string,
  hook: CardHook,
): { name: string; effect: CardEffect }[] {
  const named = hookFor(table, defId, hook)?.effect;
  if (named === undefined) return [];
  const found: { name: string; effect: CardEffect }[] = [];
  for (const name of typeof named === "string" ? [named] : named) {
    const effect = table.effects[name];
    if (effect !== undefined) found.push({ name, effect });
  }
  return found;
}

/** `emote-vanilla` -> `vanilla`; anything else -> itself (only emote keys carry the prefix). */
function emotePortraitOf(defId: string): string {
  return defId.startsWith("emote-") ? defId.slice("emote-".length) : defId;
}

/** A portrait's bubble text and emote voice for one issue-§3 line, or null; `emote-<portrait>` also works. */
export function emoteLineFor(
  table: CardAudioTable,
  portrait: string,
  line: VoiceEmoteId,
): { text: string; persona: Persona } | null {
  const entry = table.emotes[emotePortraitOf(portrait)];
  if (entry === undefined) return null;
  const base = table.voices[entry.persona];
  if (base === undefined) return null;
  // A SAPI or Kokoro voice takes no per-entry overrides (R501, R5526000); a `say` one applies them.
  const persona: Persona =
    base.backend === "sapi" || base.backend === "kokoro"
      ? base
      : { ...base, rate: entry.rate ?? base.rate, pbas: entry.pbas ?? base.pbas, pmod: entry.pmod ?? base.pmod };
  return { text: entry[line], persona };
}

/** The `playVoice` defId that resolves a portrait's lines: `emote-vanilla` etc. */
export function emoteVoiceDef(portrait: PortraitId): string {
  return `emote-${portrait}`;
}

/** Preload keys for a view, deduped: hand, all units (death), own units (attack, R655), face-up traps (cast); pools per R5188000. */
export function voiceKeysForView(view: PlayerView, table: CardAudioTable): VoiceKey[] {
  const keys: VoiceKey[] = [];
  const seen = new Set<string>();
  const add = (defId: string, hook: VoiceLineKind): void => {
    for (const line of hookLines(table, defId, hook)) {
      const key = voiceKey(defId, line);
      if (seen.has(key) || lineFor(table, defId, line) === null) continue;
      seen.add(key);
      keys.push(key);
    }
  };

  const hand = view.you.hand;
  if (Array.isArray(hand)) {
    for (const card of hand) {
      const entry = entryFor(table, card.defId);
      if (entry?.kind === "unit") add(card.defId, "play");
      else if (entry?.kind === "spell") add(card.defId, "cast");
    }
  }

  for (const side of [view.you, view.opponent]) {
    for (const u of side.units) {
      if (u === null) continue;
      if (entryFor(table, u.defId)?.kind === "unit") add(u.defId, "death");
    }
  }

  for (const u of view.you.units) {
    if (u !== null && entryFor(table, u.defId)?.kind === "unit") add(u.defId, "attack");
  }

  for (const side of [view.you, view.opponent]) {
    for (const slot of side.backrow) {
      if (slot === null || slot.faceDown) continue;
      if (slot.controller !== view.viewer) continue;
      if (entryFor(table, slot.defId)?.kind === "trap") add(slot.defId, "cast");
    }
  }

  return keys;
}
