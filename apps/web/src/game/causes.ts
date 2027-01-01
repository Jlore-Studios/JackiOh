// Issue #8519 (R8519000–R8519004): any effect chain presented as its cause, then its effects. Pure: from a
// batch's redacted events and their causes (R8517000, R8517001) it says which card each entry answers, where
// that card shows, how deep it nests, what it links to, and how long its cause beat holds. The runner
// (animations.ts) paces the beats; CauseMarks.tsx outlines them, the showcase holds the faces up and
// fx/motifs/causeLink.ts draws the links. No source is ever inferred: an event with no cause has none (rule 7).

import type { GameEvent, GameEventType, PlayerId, PlayerView } from "@jackioh/shared";

import { normalizeSpeed } from "../fx/settings.ts";
import { animationRow, animTestid, locateInstance, spanMs, type AnimationEntry } from "./animations.ts";
import { cardInView, HIDDEN_CARD } from "./cardInView.ts";
import { sideOf, testid } from "./contract.ts";
import { backrowShown, unitsShown } from "./twoMan.ts";

/** The engine's cause of one event (R8517000), as a view sends it. */
export type EventCause = NonNullable<PlayerView["causes"]>[number];

/** R8519000: how long a cause is shown before its first effect, at effects speed 1. */
export const CAUSE_BEAT_MS = 1_000;
/** R8519000: the least a cause beat lasts at any speed and in any chain: still readable once the showcase's fade is out of it. */
export const CAUSE_FLOOR_MS = 800;
/** R8519000: what the effects of one cause may take together, at speed 1, beside the beat (a cast's segment less its entry, #124). */
export const CAUSE_EFFECTS_MS = 1_400;
/** R8519002: the least a long chain leaves the effects of one cause, at speed 1. */
export const CAUSE_EFFECTS_MIN_MS = 240;
/** R8519002: a batch is a long chain past this many causes, or this many caused effects. */
export const CHAIN_LONG_CAUSES = 6;
export const CHAIN_LONG_EFFECTS = 8;
/** R8519002: how much shorter each beat past `CHAIN_LONG_CAUSES` is than the one before, and its effects' share. */
export const CHAIN_BEAT_STEP_MS = 50;
export const CHAIN_EFFECTS_STEP_MS = 100;
/** R8519002: the fewest repeats a long chain merges: two play as quickly as their count could be read. */
export const CHAIN_MERGE_MIN = 3;
/** R8519002: a run of repeats merged into one entry, long enough to read its count. */
export const MERGED_ENTRY_MS = 600;
/** R8519002: how much smaller each level of nesting is than the one above, and the smallest. */
export const CAUSE_NEST_STEP = 0.1;
export const CAUSE_SCALE_MIN = 0.7;

/**
 * The most cues that play at once: one entry, and a lunge going home under it (R10182000). The per-PR
 * legibility check holds the plan to it (legibility.rules.test.ts, #8520).
 */
export const CAUSE_OVERLAP_MAX = 2;

/** The element a link leaves or reaches when its card is held up by the showcase (its face, `showcaseTestid.face`). */
export const CAUSE_FACE_TESTID = "showcase-face";

/** A play's bookkeeping: it opens no beat, marks no target and draws no link. */
const BOOKKEEPING: ReadonlySet<GameEventType> = new Set<GameEventType>(["cardAnnounced", "cardResolved", "enteredGraveyard"]);

/** Which acting card answers for one event: `key` tells one run of that card's effects from another. */
export type CauseNode = {
  key: string;
  /** The acting card's instance or a hero's id; R97's sentinel only for a hidden cast, its own beat (R8519004). */
  actor: string;
  /** How many other causes lie above this one. */
  level: number;
};

/** One batch's causes, read once. */
export type CausePlan = {
  nodes: readonly (CauseNode | null)[];
  causes: readonly EventCause[];
  /** Past either threshold (R8519002). */
  long: boolean;
};

/** What an entry presents: the card that caused it, where that shows, and what it reaches. */
export type EntryCause = {
  key: string;
  level: number;
  /** 1 at the top of a chain, smaller at each level under it. */
  scale: number;
  /** Null for a card the view hides: it shows as a back, and nothing names it. */
  instanceId: string | null;
  defId: string | null;
  radiant: boolean;
  player: PlayerId;
  /** The board element that draws it, or null: then the showcase holds it up. */
  at: string | null;
  /** The elements marked as its targets: on a beat every one its cause reaches, on an effect its own. */
  targets: readonly string[];
  links: readonly CauseLink[];
};

/** Both ends are test ids. */
export type CauseLink = { from: string; to: string };

/** A cause beat's length, and what its cause's effects may take after it. */
export type CauseBeat = { ms: number; effectsMs: number };

/** What the runner is given beside a batch's events. */
export type CauseContext = {
  /** Index for index with the events, each `parent` an index into them (`freshCauses`). */
  causes: readonly EventCause[] | undefined;
  /** The view the batch leads to, which names a card the older one does not hold. */
  latest?: PlayerView;
};

/**
 * The causes of `fresh`, the events at the end of `view.events`: `view.causes` counts its parents from the
 * window's start, so each is moved, and one before `fresh` is dropped.
 */
export function freshCauses(view: PlayerView, fresh: readonly GameEvent[]): EventCause[] | undefined {
  const causes = view.causes;
  if (causes === undefined) return undefined;
  const from = view.events.length - fresh.length;
  return fresh.map((_, i) => {
    const { parent, ...rest } = causes[from + i] ?? {};
    return parent === undefined || parent < from ? rest : { ...rest, parent: parent - from };
  });
}

/** The card an event says acted, when it names one: what its children with no source of their own answer. */
function actsOf(event: GameEvent | undefined): string | null {
  switch (event?.type) {
    case "attackDeclared":
      return event.attackerId;
    case "damage":
      return event.sourceId;
    case "cardPlayed":
    case "trapFired":
    case "activated":
      return event.instanceId;
    default:
      return null;
  }
}

const TARGET_KEYS = ["targetId", "instanceId", "resultInstanceId", "attackerId", "toId"] as const;

function targetIdOf(event: GameEvent | undefined): string | null {
  const named = event as Readonly<Record<string, unknown>> | undefined;
  for (const key of TARGET_KEYS) {
    const id = named?.[key];
    if (typeof id === "string") return id;
  }
  return null;
}

/** Whether `event` is an effect a player sees: its row takes time, and it is no bookkeeping of a play. */
function isEffect(event: GameEvent): boolean {
  return !BOOKKEEPING.has(event.type) && (animationRow(event.type)?.durationMs ?? 0) > 0;
}

/** The cause a cast is of the effects after it: its own card, under the event that cast it. */
function castNode(event: Extract<GameEvent, { type: "cardPlayed" }>, at: number, nodes: readonly (CauseNode | null)[]): CauseNode {
  const above = nodes[at] ?? null;
  return { key: `${event.instanceId}@${String(at)}`, actor: event.instanceId, level: above === null ? 0 : above.level + 1 };
}

/**
 * Reads a batch's causes, or null when none says anything: an old state's, a planner's with none. A cause's
 * key is its card and the nearest event above that another card did, so a bomb's hits and the deaths they
 * cause are one chain, and coming back to a caster between two casts opens nothing new. An event with no
 * source is its parent's doer's: the engine names every other card that did something (R8519005).
 */
export function causePlan(events: readonly GameEvent[], causes: readonly EventCause[] | undefined): CausePlan | null {
  if (causes === undefined || !causes.some((cause) => cause.sourceId !== undefined || cause.parent !== undefined)) return null;
  const actors: (string | null)[] = [];
  const nodes: (CauseNode | null)[] = [];
  events.forEach((_, i) => {
    const { sourceId, parent } = causes[i] ?? {};
    const actor =
      sourceId ?? (parent === undefined ? null : (actsOf(events[parent]) ?? actors[parent] ?? targetIdOf(events[parent])));
    actors.push(actor);
    // R8519004: an event under a hidden card's hit keeps its parent (R8517001), and has no cause to show for it.
    if (actor === null || actor === HIDDEN_CARD) {
      nodes.push(null);
      return;
    }
    let above = parent;
    while (above !== undefined && actors[above] === actor) above = causes[above]?.parent;
    const enclosing = above === undefined ? null : (nodes[above] ?? null);
    nodes.push({
      key: `${actor}@${above === undefined ? "" : String(above)}`,
      actor,
      level: enclosing === null ? 0 : enclosing.level + 1,
    });
  });
  const keys = new Set<string>();
  let effects = 0;
  events.forEach((event, i) => {
    const node = nodes[i] ?? null;
    if (node === null || !isEffect(event)) return;
    keys.add(node.key);
    if (event.type === "cardPlayed") keys.add(castNode(event, i, nodes).key);
    else effects += 1;
  });
  return { nodes, causes, long: keys.size > CHAIN_LONG_CAUSES || effects > CHAIN_LONG_EFFECTS };
}

/* Merging (R8519002) */

/** The effects a long chain may merge, each with the fields that must agree: what one count can say of all of them. */
const MERGES: Partial<Record<GameEventType, readonly string[]>> = {
  damage: ["amount", "combat", "crit", "absorbed", "via", "sourceId"],
  damageAbsorbed: ["amount", "combat", "sourceId"],
  healed: ["amount", "via"],
  destroyed: [],
  exiled: [],
  discarded: [],
  buffed: ["attack", "health"],
  degraded: ["change"],
  upgraded: ["change"],
  keywordGranted: ["keyword", "lost"],
  counterChanged: ["counter", "placed", "value"],
  costChanged: ["cost"],
  numberChanged: ["key", "value"],
  radiantSet: [],
  addedToHand: ["player"],
  shuffledIn: ["player"],
};

/** A run of repeats played once: `count` of them, each of `amount` (null when the event has no number). */
export type MergedRun = { count: number; amount: number | null; tone: "damage" | "heal" | null };

/**
 * The repeats at `at`, in a long chain: adjacent events of one cause and one type with the same numbers and
 * each a target of its own, so every element keeps its one true number. `CHAIN_MERGE_MIN` or more, or null.
 */
export function mergeRunAt(events: readonly GameEvent[], at: number, plan: CausePlan | null): { merged: MergedRun; length: number } | null {
  const first = events[at];
  const key = plan?.nodes[at]?.key;
  if (plan === null || !plan.long || first === undefined || key === undefined) return null;
  const fields = MERGES[first.type];
  if (fields === undefined) return null;
  const said = (event: GameEvent): string =>
    JSON.stringify(fields.map((field) => (event as Readonly<Record<string, unknown>>)[field] ?? null));
  const reached = new Set<string>();
  let i = at;
  for (; i < events.length; i += 1) {
    const event = events[i];
    if (event === undefined || event.type !== first.type || plan.nodes[i]?.key !== key || said(event) !== said(first)) break;
    const target = targetIdOf(event);
    if (target !== null && target !== HIDDEN_CARD) {
      if (reached.has(target)) break;
      reached.add(target);
    }
  }
  const count = i - at;
  if (count < CHAIN_MERGE_MIN) return null;
  const tone = first.type === "damage" ? "damage" : first.type === "healed" ? "heal" : null;
  const amount = first.type === "damage" || first.type === "healed" ? first.amount : null;
  return { merged: { count, amount, tone }, length: count };
}

/* The counter (R8519002) */

/** Whether the batch stops on a question nobody has answered: its casts are not all made. */
export function endsOnPrompt(events: readonly GameEvent[]): boolean {
  const last = events.findLast((event) => event.type === "promptOpened" || event.type === "promptAnswered");
  return last?.type === "promptOpened";
}

/**
 * How many casts each cast's caster makes in all, or null while a prompt is open. `casts` are the batch's in
 * order, each `ordinal` counted by its caster from 1, hidden ones included; a caster seen again from 1 is a new play.
 */
export function castTotals(casts: readonly { by: string; ordinal: number }[], events: readonly GameEvent[]): (number | null)[] {
  if (endsOnPrompt(events)) return casts.map(() => null);
  const runs: { last: number }[] = [];
  const open = new Map<string, { last: number }>();
  for (const { by, ordinal } of casts) {
    let run = open.get(by);
    if (run === undefined || ordinal <= run.last) {
      run = { last: ordinal };
      open.set(by, run);
    }
    run.last = ordinal;
    runs.push(run);
  }
  return runs.map((run) => run.last);
}

/* Beats (R8519000) */

/** The beat of the `rank`-th cause of a batch (0 on): the speed divides it, a long chain shortens it, neither below the floor. */
export function causeBeat(rank: number, speed: number, long: boolean): CauseBeat {
  const over = long ? Math.max(0, rank + 1 - CHAIN_LONG_CAUSES) : 0;
  const s = normalizeSpeed(speed);
  return {
    ms: Math.max(CAUSE_FLOOR_MS, Math.round((CAUSE_BEAT_MS - over * CHAIN_BEAT_STEP_MS) / s)),
    effectsMs: Math.round(Math.max(CAUSE_EFFECTS_MIN_MS, CAUSE_EFFECTS_MS - over * CHAIN_EFFECTS_STEP_MS) / s),
  };
}

export function causeScale(level: number): number {
  return Math.max(CAUSE_SCALE_MIN, 1 - level * CAUSE_NEST_STEP);
}

/** The definition, face and seat of a card a cause names by its instance alone: from the events, then either view. */
function namedCard(id: string, events: readonly GameEvent[], before: PlayerView, after: PlayerView | undefined): Pick<EntryCause, "defId" | "radiant" | "player"> {
  const held = cardInView(before, id) ?? (after === undefined ? null : cardInView(after, id));
  let defId: string | null = null;
  let player: PlayerId | null = null;
  let radiant = held?.radiant ?? false;
  for (const event of events) {
    const said = event as Readonly<Record<string, unknown>>;
    if (said["instanceId"] !== id && !(event.type === "hookResolving" && event.sourceId === id)) continue;
    const def = said["defId"];
    if (defId === null && typeof def === "string" && def !== HIDDEN_CARD) defId = def;
    const seat = said["player"] ?? said["controller"] ?? said["owner"];
    if (player === null && (seat === "p1" || seat === "p2")) player = seat;
    if (event.type === "cardResolved" && event.radiant !== undefined) radiant = event.radiant;
  }
  const seatOf = (view: PlayerView | undefined): PlayerId | null => {
    for (const seat of view === undefined ? [] : [view.you, view.opponent]) {
      if ([...unitsShown(seat), ...backrowShown(seat)].some((card) => card !== null && "instanceId" in card && card.instanceId === id)) return seat.player;
    }
    return null;
  };
  return { defId: defId ?? held?.defId ?? null, radiant, player: player ?? seatOf(before) ?? seatOf(after) ?? before.active };
}

/** The card an event takes off the place the board draws it in. */
function leaving(event: GameEvent): readonly string[] {
  switch (event.type) {
    case "destroyed":
    case "exiled":
    case "bounced":
    case "crumbled":
    case "discarded":
    case "disenchanted":
    case "held":
    case "stolen":
    case "transformed":
      return [event.instanceId];
    case "fused":
      return event.instanceIds;
    default:
      return [];
  }
}

const HERO = /^hero-(p1|p2)$/;

/** Where the board of `view` draws the card, unless the batch has taken it away. */
function placeOf(id: string, { view, landed }: AnimationEntry, gone: ReadonlySet<string>): string | null {
  const hero = HERO.exec(id)?.[1];
  if (hero !== undefined) return testid.hero(sideOf(view, hero as PlayerId));
  // Issue #8515: a Unit that landed in this batch stands in on the board.
  if (landed?.some((unit) => unit.instanceId === id) === true) return testid.card(id);
  return gone.has(id) ? null : locateInstance(view, id);
}

/** False for an element too large or too loose to be marked as one thing an effect reached. */
export function isMarked(id: string): boolean {
  switch (id) {
    case testid.board:
    case testid.banner:
    case testid.endTurn:
    case testid.result:
    case animTestid.prompt:
    case animTestid.drawToast:
      return false;
    default:
      return true;
  }
}

/** The beat an entry needs before it, an entry of its own: its cause's, or a cast's caster's (the cast is its own card's beat). */
type Opening = { beat: CauseBeat; cause: EntryCause };
export type CausedEntry = AnimationEntry & { opens?: Opening };

/**
 * R8519000: gives each planned entry its cause, and the first entry of each cause the beat it opens. A cast's
 * entry is its own beat: it holds the cast's face up, however little the spell then does. `beats` false (a
 * fight played against a clock) marks and links with no beat.
 */
export function causeEntries(
  entries: readonly AnimationEntry[],
  events: readonly GameEvent[],
  plan: CausePlan,
  opts: { speed: number; beats: boolean; latest?: PlayerView },
): CausedEntry[] {
  type Read = { node: CauseNode; own: boolean; by: CauseNode | null };
  const reads: (Read | null)[] = [];
  let offset = 0;
  for (const entry of entries) {
    const from = offset;
    offset += entry.events.length;
    // The end-of-turn draw of Jlore Jlards is its own motion: no card of it is held up as a cause.
    if (entry.deal !== undefined) {
      reads.push(null);
      continue;
    }
    if (entry.cast !== undefined) {
      const at = entry.events.findIndex((event) => event.type === "cardPlayed");
      const played = entry.events[at];
      reads.push(
        played?.type === "cardPlayed"
          ? { node: castNode(played, from + at, plan.nodes), own: true, by: plan.nodes[from + at] ?? null }
          : null,
      );
      continue;
    }
    const first = entry.events.findIndex((event, i) => isEffect(event) && (plan.nodes[from + i] ?? null) !== null);
    const node = first === -1 ? null : (plan.nodes[from + first] ?? null);
    reads.push(node === null ? null : { node, own: false, by: null });
  }

  const reached = new Map<string, Set<string>>();
  entries.forEach((entry, i) => {
    const read = reads[i] ?? null;
    if (read === null) return;
    const targets = reached.get(read.node.key) ?? new Set<string>();
    reached.set(read.node.key, targets);
    for (const id of entry.frames.keys()) if (isMarked(id)) targets.add(id);
  });

  const casts = entries.flatMap((entry) => (entry.cast === undefined ? [] : [entry.cast]));
  const totals = castTotals(casts, events);
  const named = new Map<string, Pick<EntryCause, "defId" | "radiant" | "player">>();
  const opened = new Set<string>();
  const gone = new Set<string>();
  let castAt = 0;
  return entries.map((entry, i): CausedEntry => {
    const read = reads[i] ?? null;
    const total = entry.cast === undefined ? null : (totals[castAt++] ?? null);
    const cast = entry.cast === undefined || total === null ? {} : { cast: { ...entry.cast, total } };
    // A played card has left the hand by the time anything it does plays.
    for (const event of entry.events) if (event.type === "cardPlayed") gone.add(event.formerId ?? event.instanceId).add(event.instanceId);
    const present = (node: CauseNode): Omit<EntryCause, "targets" | "links"> => {
      const hidden = node.actor === HIDDEN_CARD;
      let card = named.get(node.actor);
      if (card === undefined) {
        card = hidden ? { defId: null, radiant: false, player: seatOfHidden(entry) } : namedCard(node.actor, events, entry.view, opts.latest);
        if (!hidden) named.set(node.actor, card);
      }
      return {
        key: node.key,
        level: node.level,
        scale: causeScale(node.level),
        instanceId: hidden ? null : node.actor,
        ...card,
        at: hidden ? null : placeOf(node.actor, entry, gone),
      };
    };
    const reachedBy = (node: CauseNode, at: string | null): string[] => [...(reached.get(node.key) ?? [])].filter((id) => id !== at);
    const nextBeat = (node: CauseNode): CauseBeat | null => {
      if (!opts.beats || opened.has(node.key)) return null;
      const beat = causeBeat(opened.size, opts.speed, plan.long);
      opened.add(node.key);
      return beat;
    };
    let caused: Partial<CausedEntry> = {};
    if (read !== null) {
      const { node, own, by } = read;
      // The caster comes first: its own beat, before the first card it casts.
      const opener = own ? by : node;
      const first = opener === null ? null : nextBeat(opener);
      const shown = present(node);
      const targets = own ? reachedBy(node, shown.at) : [...entry.frames.keys()].filter((id) => id !== shown.at && isMarked(id));
      caused = { cause: { ...shown, targets, links: linksOf(entry, by, shown, targets, own, gone) } };
      if (opener !== null && first !== null) {
        const above = present(opener);
        caused.opens = { beat: first, cause: { ...above, targets: reachedBy(opener, above.at), links: [] } };
      }
      const beat = own ? nextBeat(node) : null;
      if (beat !== null) caused.beat = beat;
    }
    for (const event of entry.events) for (const id of leaving(event)) gone.add(id);
    return { ...entry, ...cast, ...caused };
  });
}

/** The seat a hidden card's play or firing names (R97 keeps it), for its card back. */
function seatOfHidden(entry: AnimationEntry): PlayerId {
  const played = entry.events.find((event) => event.type === "cardPlayed");
  return played?.type === "cardPlayed" ? played.player : entry.view.active;
}

/**
 * R8519001: the links an entry draws: from its cause to each element it reaches, or for a cast from the caster
 * the board draws to the face held up. None from a card the view hides or nobody can name.
 */
function linksOf(
  entry: AnimationEntry,
  by: CauseNode | null,
  cause: Pick<EntryCause, "at" | "instanceId" | "defId">,
  targets: readonly string[],
  cast: boolean,
  gone: ReadonlySet<string>,
): CauseLink[] {
  if (cause.instanceId === null) return [];
  if (cast) {
    const caster = by === null ? null : placeOf(by.actor, entry, gone);
    return caster === null ? [] : [{ from: caster, to: CAUSE_FACE_TESTID }];
  }
  if (cause.at === null && cause.defId === null) return [];
  return targets.map((to) => ({ from: cause.at ?? CAUSE_FACE_TESTID, to }));
}

/** Puts each beat an entry opens before it, as an entry of its own with no events, still of no length (`timeBeats`). */
export function withBeats(entries: readonly CausedEntry[]): AnimationEntry[] {
  return entries.flatMap(({ opens, ...entry }): AnimationEntry[] => {
    if (opens === undefined) return [entry];
    const beat: AnimationEntry = {
      events: [],
      type: "hookResolving",
      durationMs: 0,
      frames: new Map(),
      view: entry.view,
      ...(entry.landed === undefined ? {} : { landed: entry.landed }),
      cause: opens.cause,
      beat: opens.beat,
    };
    return [beat, entry];
  });
}

/** Whether `entry` is a cause beat alone: it holds the runner and plays no event. */
export function isCauseBeat(entry: Pick<AnimationEntry, "beat" | "events">): boolean {
  return entry.beat !== undefined && entry.events.length === 0;
}

/** Whether `entry` only keeps a play's books, or marks a moment: a cause held up stays up through it. */
export function isBookkeeping(entry: Pick<AnimationEntry, "events">): boolean {
  return entry.events.every((event) => BOOKKEEPING.has(event.type) || (animationRow(event.type)?.durationMs ?? 0) === 0);
}

/** The cards an entry's events bring into view as doing something: what their time on show is counted from. */
function introduced(event: GameEvent): readonly string[] {
  switch (event.type) {
    case "cardAnnounced":
    case "cardPlayed":
    case "trapFired":
    case "activated":
      return [event.instanceId];
    case "attackDeclared":
      return [event.attackerId, event.targetId];
    default:
      return [];
  }
}

/**
 * R10182000: adds `beat`, which the next entry's plan did not count on: a lunge that handed over to that entry hands
 * over to the beat, or plays whole when the beat is shorter than its way home. Answers the attackers that entry loses.
 */
function addBeat(out: AnimationEntry[], beat: AnimationEntry): readonly string[] {
  const at = out.findLastIndex((entry) => entry.durationMs > 0);
  const lunge = out[at];
  const homing = lunge?.handover;
  if (lunge === undefined || homing === undefined) {
    out.push(beat);
    return [];
  }
  const fits = beat.durationMs >= lunge.durationMs - spanMs(lunge);
  if (!fits) {
    const { handover: _, ...whole } = lunge;
    out[at] = whole;
  }
  out.push(fits ? { ...beat, frames: new Map(homing.map((id) => [id, "attackDeclared"] as const)) } : beat);
  return homing;
}

function withoutFrames(entry: AnimationEntry, ids: readonly string[]): AnimationEntry {
  return ids.length === 0 ? entry : { ...entry, frames: new Map([...entry.frames].filter(([id]) => !ids.includes(id))) };
}

/**
 * R8519000: the beats' lengths, once every other entry of the batch has its own (the speed, the set pieces and
 * the burst budget are in them). A card already on show since its play, its firing or its attack owes only
 * the rest of its beat, and one owing nothing opens none; it owes the whole beat again once it has left the board or another
 * cause has had one. A set piece's hold on the first effect counts too. A lunge that hands over counts up to its
 * contact (R10182000).
 */
export function timeBeats(entries: readonly AnimationEntry[]): AnimationEntry[] {
  const out: AnimationEntry[] = [];
  /** The attackers a beat took over from the next timed entry. */
  let taken: readonly string[] = [];
  const shown = new Map<string, number>();
  entries.forEach((entry, i) => {
    if (entry.beat !== undefined && entry.cause !== undefined) {
      const id = entry.cause.instanceId ?? HIDDEN_CARD;
      const had = shown.get(id) ?? 0;
      shown.clear();
      shown.set(id, had);
      if (isCauseBeat(entry)) {
        const next = entries[i + 1];
        const left = entry.beat.ms - had - (next?.cause?.key === entry.cause.key ? (next.setPiece?.holdMs ?? 0) : 0);
        if (left > 0) {
          taken = addBeat(out, { ...entry, durationMs: left });
          shown.set(id, had + left);
        }
        return;
      }
    }
    // An announce and its play are one showing: the play does not start the count again.
    for (const event of entry.events) for (const id of introduced(event)) if (!shown.has(id) || event.type !== "cardPlayed") shown.set(id, 0);
    for (const [id, ms] of shown) shown.set(id, ms + spanMs(entry));
    for (const event of entry.events) for (const id of leaving(event)) shown.delete(id);
    out.push(withoutFrames(entry, taken));
    if (entry.durationMs > 0) taken = [];
  });
  return out;
}
