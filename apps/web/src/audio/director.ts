// The sound director (SPEC §10.11 "Timing"): turns the view stream (§10.8's sliding window) into cues,
// sending each owed event's cues only when the runner STARTS the entry animating it, so sound and motion
// land together; what never starts (reduced motion, `gameOver`'s zero-length entry) flushes at idle.
// R203: the first view, or one for another seat, voices nothing and drops all owed. New events come from
// the runner's `newEventsSince`; R97 may turn an older `drawn` from the sentinel to its real id between
// windows (`sameOccurrence`). Events match by object identity.
// PLAYS IN PROGRESS (R506): a cue reads the innermost open play (`playing`), as #21 Hinder's rider and
// #27's Radiant cards do; a sentinel play or draw matches nothing.
// SET PIECES (R2800000): a held entry sends its bed as it starts (setPieceBeds.ts); its wipe sounds once,
// condensed, after the hold. THE STARSHIP (R3334000–R3334003): fuse run, broadside or wreck entries send
// their own sounds (starshipSounds.ts), replacing their row's (`starshipSounded`) unless flushed unstarted.
// SIGNATURES (R3389000): a card's entrance entry sends its bed (signatureBeds.ts).
// RECURRING HOOKS (R5188000): turn, Whenever, Activate, `hurt` and `hit` lines speak on first fire, then
// at most once a turn per card by TRIGGER_LINE_CHANCE (`lineGate`); effects play once per entry. A
// `damage` whose Unit left the view plays no `hurt` (`leftField`).

import { FX_LUNGE_STRIKE_AT } from "../fx/constants.ts";
import type { GameEvent, PlayerId, PlayerView, UnitView } from "@jackioh/shared";

import { lastShuffleOf, newEventsSince, type AnimationEntry } from "../game/animations.ts";
import {
  FLUSH_GAP_MS,
  FLUSH_MAX_SFX,
  HIDDEN_DEF_ID,
  PAIR_OFFSET_MS,
  PLAY_STACK_MAX,
  RECURRING_HOOKS,
  RIFFLE_SOUND_DELAY_MS,
  TRIGGER_LINE_CHANCE,
} from "./constants.ts";
import { cuesFor, type CueCard, type CueContext, type PlayFrame } from "./cues.ts";
import { setPieceBed } from "./setPieceBeds.ts";
import { signatureBed } from "./signatureBeds.ts";
import { starshipSounds } from "./starshipSounds.ts";
import { soundTablesNow } from "./soundTablesLoader.ts";
import type { CardAudioTable, CardHook, SoundCue, SoundSink } from "./types.ts";

const EMPTY_CARD_AUDIO: CardAudioTable = { voices: {}, effects: {}, cards: {}, emotes: {} };

export type SoundDirector = {
  /** Feed every newest view (Game's props.view). */
  onView(view: PlayerView): void;
  onEntryStart(entry: AnimationEntry): void;
  /** The runner is idle (inFlight() === null). */
  onIdle(): void;
  /** Events seen but not yet voiced (tests). */
  owedCount(): number;
};

type Owed = { event: GameEvent; view: PlayerView };

function findUnit(view: PlayerView | null, instanceId: string): UnitView | null {
  if (view === null) return null;
  for (const side of [view.you, view.opponent]) {
    for (const u of side.units) if (u !== null && u.instanceId === instanceId) return u;
  }
  return null;
}

/** Events that may come between a card's `drawn` and its cast's `cardPlayed` (R506). */
function keepsDrawnCard(event: GameEvent, drawn: { instanceId: string; player: PlayerId }): boolean {
  switch (event.type) {
    case "cardAnnounced":
    case "radiantSet":
    case "costChanged":
      return event.instanceId === drawn.instanceId || drawn.instanceId === HIDDEN_DEF_ID;
    case "promptOpened":
    case "promptAnswered":
      return event.player === drawn.player;
    default:
      return false;
  }
}

function sideMana(view: PlayerView, player: PlayerId): number {
  if (view.you.player === player) return view.you.mana.current;
  if (view.opponent.player === player) return view.opponent.mana.current;
  return 0;
}

/** `card`: the public catalog (absent: plain sounds). `observe` hears each event with its cues (R631's music director). */
export function createSoundDirector(
  sink: SoundSink,
  lines?: CardAudioTable,
  card?: (defId: string) => CueCard | undefined,
  observe?: (event: GameEvent, view: PlayerView) => void,
  // R1088: the client's own cosmetic rng for trigger lines, defaulting to `Math.random`.
  rng: () => number = Math.random,
  attackLine?: CueContext["attackLine"],
): SoundDirector {
  let seen: PlayerView | null = null;
  let owed: Owed[] = [];
  const voiced = new WeakSet<GameEvent>();
  /** Every event object of every view fed in: one the director did not owe is old news. */
  const known = new WeakSet<GameEvent>();
  /** #3347: the last shuffle of each action's events, after which the decks riffle: one riffle per action. */
  const riffleAfter = new WeakSet<GameEvent>();
  const lastMana = new Map<PlayerId, number>();
  /** Instances whose `cardPlayed` has sounded, so their `summoned` does not speak again (R204). */
  const played = new Set<string>();
  /** R506: the plays in progress, innermost last. */
  let plays: PlayFrame[] = [];
  /** R506: the card the last event drew, until anything else happens; a sentinel draw counts (fx/castOnDraw.ts). */
  let drawnLast: { instanceId: string; player: PlayerId } | null = null;
  /** R3334002, R3334003: the events whose Starship sound has been sent in place of their row's. */
  const starshipSent = new WeakSet<GameEvent>();
  /** R5188000: every `<card>|<hook>` that has fired, for its first line; kept across a hand-over. */
  const heardHooks = new Set<string>();
  /** R5188000: the cards whose recurring line has spoken this turn. */
  const spokeThisTurn = new Set<string>();
  /** R5188000: the defId this seat's events last named each instance by this turn, never the sentinel (`CueContext.named`). */
  const named = new Map<string, string>();
  /** R5188000: the `damage` events whose Unit is gone from the view their action ends in. */
  const leftField = new WeakSet<GameEvent>();

  /** R5188000: whether `card`'s recurring `hook` speaks its line now (`CueContext.lineGate`). */
  function lineGate(card: string, hook: CardHook): boolean {
    const key = `${card}|${hook}`;
    if (!heardHooks.has(key)) {
      heardHooks.add(key);
      spokeThisTurn.add(card);
      return true;
    }
    if (spokeThisTurn.has(card) || rng() >= TRIGGER_LINE_CHANCE) return false;
    spokeThisTurn.add(card);
    return true;
  }

  /** R5188000: what this seat's event names its card as, kept for a later `hit` (R203: the sentinel forgets it). */
  function remember(event: GameEvent): void {
    let instanceId: string;
    switch (event.type) {
      case "cardPlayed":
      case "summoned":
      case "trapFired":
        instanceId = event.instanceId;
        break;
      case "hookResolving":
        instanceId = event.sourceId;
        break;
      default:
        return;
    }
    if (instanceId === "" || instanceId === HIDDEN_DEF_ID) return;
    if (event.defId === HIDDEN_DEF_ID) named.delete(instanceId);
    else named.set(instanceId, event.defId);
  }

  function ctx(view: PlayerView, castOnDraw: string | null): CueContext {
    return {
      view,
      lines: lines ?? soundTablesNow()?.cardAudio ?? EMPTY_CARD_AUDIO,
      manaBefore: (player) => lastMana.get(player) ?? sideMana(view, player),
      wasPlayed: (instanceId) => played.has(instanceId),
      unitNow: (instanceId) => findUnit(seen, instanceId) ?? findUnit(view, instanceId),
      newestView: () => seen,
      playing: () => plays[plays.length - 1] ?? null,
      castOnDraw: (instanceId) => castOnDraw !== null && instanceId === castOnDraw,
      random: rng,
      starshipSounded: (event) => starshipSent.has(event),
      lineGate,
      survives: (event) => !leftField.has(event),
      named: (instanceId) => named.get(instanceId),
      ...(card === undefined ? {} : { card }),
      ...(attackLine === undefined ? {} : { attackLine }),
    };
  }

  /** R506: a `cardPlayed` of the card a readable `drawn` has just drawn, by the same player. */
  function castAsDrawn(event: GameEvent): string | null {
    if (event.type !== "cardPlayed" || drawnLast === null) return null;
    const same = event.instanceId === drawnLast.instanceId || drawnLast.instanceId === HIDDEN_DEF_ID;
    return same && event.player === drawnLast.player ? event.instanceId : null;
  }

  /** R506: the plays in progress and the card just drawn, moved on past `event`. */
  function follow(event: GameEvent, castOnDraw: boolean): void {
    switch (event.type) {
      case "turnStarted":
        plays = [];
        drawnLast = null;
        spokeThisTurn.clear();
        named.clear();
        return;
      case "drawn":
        drawnLast = { instanceId: event.instanceId, player: event.player };
        return;
      case "cardPlayed":
        drawnLast = null;
        plays.push({ defId: event.defId, instanceId: event.instanceId, player: event.player, castOnDraw });
        if (plays.length > PLAY_STACK_MAX) plays = plays.slice(plays.length - PLAY_STACK_MAX);
        return;
      case "cardResolved": {
        drawnLast = null;
        let at = -1;
        plays.forEach((frame, i) => {
          if (frame.instanceId === event.instanceId) at = i;
        });
        if (at >= 0) plays.splice(at, 1);
        return;
      }
      default:
        if (drawnLast !== null && !keepsDrawnCard(event, drawnLast)) drawnLast = null;
    }
  }

  /** The event's cues against `view`, then the mana baseline, the played set and the plays move on (B22). */
  function resolve(event: GameEvent, view: PlayerView): readonly SoundCue[] {
    const cast = castAsDrawn(event);
    const cues = cuesFor(event, ctx(view, cast));
    remember(event);
    if (event.type === "manaChanged") lastMana.set(event.player, event.current);
    if (event.type === "cardPlayed" && event.instanceId !== HIDDEN_DEF_ID) played.add(event.instanceId);
    follow(event, cast !== null);
    observe?.(event, view);
    if (riffleAfter.has(event)) return [...cues, { kind: "sfx", id: "riffle", delayMs: RIFFLE_SOUND_DELAY_MS }];
    return cues;
  }

  /** `bed`: a set-piece bed's step, whose repeats of one id are guarded when each sounds. */
  function send(cue: SoundCue, delayMs: number, bed = false): void {
    if (cue.kind === "sfx") {
      if (bed) sink.playSfx(cue.id, cue.params, delayMs, { guardWhenSounding: true });
      else sink.playSfx(cue.id, cue.params, delayMs);
    } else if (cue.kind === "effect") sink.playEffect(cue.defId, cue.hook, delayMs);
    else sink.playVoice(cue.defId, cue.line, delayMs, cue.priority);
  }

  function isOwed(event: GameEvent): boolean {
    return owed.some((item) => item.event === event);
  }

  /** Voices `items` as one burst; `offsetMs` (a set piece's hold) delays all of it, and without `speaks` no line is said. */
  function flush(items: readonly Owed[], offsetMs = 0, speaks = true): void {
    const effects: SoundCue[] = [];
    let endCue: SoundCue | null = null;
    // R3497000: the viewer's own turn-start cue, kept like the game-over sting.
    let turnCue: Extract<SoundCue, { kind: "sfx" }> | null = null;
    let line: Extract<SoundCue, { kind: "voice" }> | null = null;
    let cardEffect: Extract<SoundCue, { kind: "effect" }> | null = null;

    for (const item of items) {
      voiced.add(item.event);
      for (const cue of resolve(item.event, item.view)) {
        if (cue.kind === "voice") {
          // The most important line of the burst, the first of those on a tie.
          if (line === null || cue.priority > line.priority) line = cue;
        } else if (cue.kind === "effect") {
          // R655: a card's effect is chosen as its line is: the burst's most important, the first on a tie.
          if (cardEffect === null || cue.priority > cardEffect.priority) cardEffect = cue;
        } else if (item.event.type === "gameOver") {
          if (endCue === null) endCue = cue;
        } else if (
          cue.kind === "sfx" &&
          cue.id === "turnStart" &&
          item.event.type === "turnStarted" &&
          item.event.player === item.view.viewer
        ) {
          // The last viewer-own turn start wins: the cue that matters when your clock runs.
          turnCue = cue;
        } else {
          effects.push(cue);
        }
      }
    }

    // First cue of each SfxId; the game-over stinger and turn-start cue are reserved, so earlier same-id cues yield.
    const ids = new Set<string>();
    if (endCue !== null && endCue.kind === "sfx") ids.add(endCue.id);
    if (turnCue !== null) ids.add(turnCue.id);
    const unique: SoundCue[] = [];
    for (const cue of effects) {
      if (cue.kind !== "sfx" || ids.has(cue.id)) continue;
      ids.add(cue.id);
      unique.push(cue);
    }
    const kept = unique.slice(0, endCue === null ? FLUSH_MAX_SFX : FLUSH_MAX_SFX - 1);
    if (turnCue !== null && !kept.includes(turnCue)) kept.push(turnCue);
    if (endCue !== null) kept.push(endCue);
    kept.forEach((cue, j) => {
      send(cue, offsetMs + j * FLUSH_GAP_MS);
    });

    if (cardEffect !== null) send(cardEffect, offsetMs + cardEffect.delayMs);
    if (line !== null && speaks) send(line, offsetMs + line.delayMs);
  }

  return {
    onView(view) {
      if (view === seen) return;
      if (seen === null || seen.viewer !== view.viewer) {
        owed = [];
        lastMana.clear();
        played.clear();
        plays = [];
        drawnLast = null;
        spokeThisTurn.clear();
        named.clear();
        for (const event of view.events) known.add(event);
        seen = view;
        return;
      }
      const planned = seen;
      const batch = newEventsSince(planned.events, view.events);
      const shuffle = lastShuffleOf(batch);
      if (shuffle !== null) riffleAfter.add(shuffle);
      for (const event of batch) {
        if (event.type === "damage" && event.amount > 0 && findUnit(view, event.targetId) === null) leftField.add(event);
        if (voiced.has(event) || isOwed(event)) continue;
        owed.push({ event, view: planned });
      }
      for (const event of view.events) known.add(event);
      seen = view;
    },

    onEntryStart(entry) {
      const first = entry.events[0];
      if (first === undefined) return;
      const at = owed.findIndex((item) => item.event === first);
      if (at > 0) flush(owed.splice(0, at));
      // R2800000: a set piece's bed, laid across its hold.
      for (const cue of setPieceBed(entry)) send(cue, cue.delayMs, true);
      // R3389000: a signature's bed, laid across the entry its card makes its entrance in.
      for (const cue of signatureBed(entry)) send(cue, cue.delayMs);
      // R3334000–R3334003: the Starship's own sounds, each at its beat of what the board draws.
      const ship = starshipSounds(entry, entry.view);
      for (const cue of ship.cues) send(cue, cue.delayMs);
      for (const event of ship.standsFor) starshipSent.add(event);

      // #124: a sweep (and R8519002: a merged run) stands for many events; condense to one of each sfx and the top line. So too
      // R2800000's wipe after its hold, R2801000's fuse run (its launch roars as the hold ends) and
      // R3338000's Terminus run after its hold.
      if (
        entry.sweep !== undefined ||
        entry.deal !== undefined ||
        entry.merged !== undefined ||
        entry.wave !== undefined ||
        entry.zone !== undefined ||
        entry.wipe !== undefined ||
        entry.fuse !== undefined ||
        entry.launch !== undefined ||
        entry.signature !== undefined
      ) {
        const items: Owed[] = [];
        for (const event of entry.events) {
          const index = owed.findIndex((item) => item.event === event);
          const item = index >= 0 ? owed.splice(index, 1)[0] : undefined;
          if (voiced.has(event)) continue;
          if (item === undefined && known.has(event)) continue;
          voiced.add(event);
          const view = item?.view ?? seen;
          if (view === null) continue;
          items.push({ event, view });
        }
        // R10186000: a wave is one thud, and its card's line was said with the first copy, an entry before.
        flush(items, entry.setPiece?.holdMs ?? 0, entry.wave === undefined);
        return;
      }

      // R5188000: a recurring hook's effect plays once per entry.
      const effectsSent = new Set<string>();
      entry.events.forEach((event, k) => {
        const index = owed.findIndex((item) => item.event === event);
        const item = index >= 0 ? owed[index] : undefined;
        if (index >= 0) owed.splice(index, 1);
        if (voiced.has(event)) return;
        if (item === undefined && known.has(event)) return;
        voiced.add(event);
        const view = item?.view ?? seen;
        if (view === null) return;
        // R10183000: a played Unit's thud waits for its charge, landing with it; the play's
        // whoosh, impact and voice stay at the start.
        const offset = k > 0 ? PAIR_OFFSET_MS + (entry.charge?.ms ?? 0) : 0;
        for (const cue of resolve(event, view)) {
          if (cue.kind === "effect" && RECURRING_HOOKS.has(cue.hook)) {
            const sent = `${cue.defId}|${cue.hook}`;
            if (effectsSent.has(sent)) continue;
            effectsSent.add(sent);
          }
          // R10182000: the swing sounds as the strike starts; with no entry (reduced motion) it sounds at once.
          const strike = event.type === "attackDeclared" && cue.kind === "sfx" && cue.id === "attack" ? Math.round(FX_LUNGE_STRIKE_AT * entry.durationMs) : 0;
          send(cue, cue.delayMs + offset + strike);
        }
      });
    },

    onIdle() {
      if (owed.length === 0) return;
      flush(owed.splice(0, owed.length));
    },

    owedCount() {
      return owed.length;
    },
  };
}
