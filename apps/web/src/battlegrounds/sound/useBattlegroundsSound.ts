// The mode's spoken lines and the shop's sounds (R9967000 to R9967004), mounted once above every phase
// (`BattlegroundsScreen`). Returns what the fight's board asks about its lines.

import { useEffect, useLayoutEffect, useRef, useState } from "react";

import type { BgCardView, BgView } from "@jackioh/run";

import type { BoardLines } from "../../audio/boardLines.ts";
import { VOICE_DELAY_MS } from "../../audio/constants.ts";
import { getAudioEngine } from "../../audio/engine.ts";
import { soundTablesNow, useSoundTables } from "../../audio/soundTablesLoader.ts";
import type { AudioScope, VoiceKey } from "../../audio/types.ts";
import { createVoiceFloor, type VoiceFloor } from "../../audio/voiceFloor.ts";
import { hookLines, pickLine, voiceKey } from "../../audio/voiceData.ts";
import { bgConstants, bgEntry } from "../content.ts";
import { FLOOR, PLAY_LINE_CHANCE, PLAY_LINE_WAIT_MS } from "./config.ts";
import { createFightLines } from "./fightLines.ts";
import { createLineDice, type LineDice } from "./lineDice.ts";
import { shopEvents } from "./shopEvents.ts";
import { soundsFor } from "./shopSounds.ts";

type Said = { floor: VoiceFloor; dice: LineDice; fight: BoardLines };

/** What a card says as it is played, and as whom; null for one its own player cannot name (§18.10). */
function playLineOf(card: BgCardView): { defId: string; hook: "play" | "cast"; top: boolean } | null {
  const found = card.id === undefined ? null : bgEntry(card.id);
  if (found === null) return null;
  const unit = found.kind === "unit";
  return { defId: found.entry.def, hook: unit ? "play" : "cast", top: unit && found.entry.tier >= bgConstants().tierMax };
}

function sayPlayed(card: BgCardView, { floor, dice }: Said, out: AudioScope): void {
  const table = soundTablesNow()?.cardAudio;
  const played = playLineOf(card);
  if (table === undefined || played === null) return;
  const { defId, hook, top } = played;
  if (!dice.wants(defId, PLAY_LINE_CHANCE, card.radiant ? "always" : top ? "usually" : undefined)) return;
  const line = pickLine(table, defId, hook, dice.random);
  if (line === null) return;
  floor.ask({
    priority: FLOOR.card,
    waitMs: PLAY_LINE_WAIT_MS,
    speak: () => {
      const spoke = out.playVoice(defId, line, VOICE_DELAY_MS, FLOOR.card);
      if (spoke) dice.said(defId);
      return spoke;
    },
  });
}

/** Fetches what the viewer's own cards may say next (R9967003): never a card on offer, or anyone else's. */
function fetchLines(view: BgView): void {
  const engine = getAudioEngine();
  const { hand, board, backrow } = view.own;
  const defs = (cards: readonly (BgCardView | null)[]): string[] =>
    cards.flatMap((card) => (card?.id === undefined ? [] : (bgEntry(card.id)?.entry.def ?? [])));
  engine.showCards({ shown: defs([...hand, ...board, ...backrow]), next: [], sets: [], unseen: false });
  const table = soundTablesNow()?.cardAudio;
  if (table === undefined || engine.state() !== "running") return;
  const keys = hand.flatMap((card): VoiceKey[] => {
    const played = playLineOf(card);
    return played === null ? [] : hookLines(table, played.defId, played.hook).map((line) => voiceKey(played.defId, line));
  });
  engine.preloadVoices(keys);
}

/** The screen's one floor, for as long as it is up. */
function useSaid(seed?: number): Said {
  const [said] = useState<Said>(() => {
    // Through the page's engine of the moment, which a test may swap.
    const floor = createVoiceFloor({
      speaking: () => getAudioEngine().speaking(),
      subscribeSpeaking: (listener) => getAudioEngine().subscribeSpeaking(listener),
    });
    const dice = createLineDice(seed ?? crypto.getRandomValues(new Uint32Array(1))[0] ?? 0);
    return { floor, dice, fight: createFightLines(floor, dice) };
  });
  useEffect(
    () => () => {
      said.floor.clear();
    },
    [said],
  );
  return said;
}

/** The fight's lines alone, for a screen with no shop of the viewer's own (R9939001). */
export const useFightLines = (): BoardLines => useSaid().fight;

export function useBattlegroundsSound(view: BgView, seed?: number): BoardLines {
  const said = useSaid(seed);
  const tables = useSoundTables();
  const inShop = view.phase === "shop";

  // The shop's own lines stop as it closes; the fight's are its board's.
  const outRef = useRef<AudioScope | null>(null);
  useLayoutEffect(() => {
    if (!inShop) return undefined;
    const out = getAudioEngine().scope();
    outRef.current = out;
    return () => {
      outRef.current = null;
      out.close();
    };
  }, [inShop]);

  const seen = useRef<BgView | null>(null);
  useLayoutEffect(() => {
    const before = seen.current;
    seen.current = view;
    const out = outRef.current;
    if (before === null || out === null) return;
    for (const event of shopEvents(before, view)) {
      for (const { id, params, delayMs } of soundsFor(event)) out.playSfx(id, params, delayMs);
      if (event.type === "play") sayPlayed(event.card, said, out);
    }
  }, [view, said]);

  useEffect(() => {
    if (inShop) fetchLines(view);
  }, [view, inShop, tables]);

  return said.fight;
}
