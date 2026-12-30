// The legibility benchmark's pure half (issue #8518, part 2 of #8516): from a timeline of what a viewer
// could see, rebuild what caused what and score it against the engine's true tree. No DOM, clock or I/O:
// e2e/support/legibility.ts samples, this judges, and both the unit tests and the Cypress spec use it.

import { testid } from "../game/contract.ts";

/** A cause is read once its face or name has been visible this long in one unbroken run. */
export const READABLE_MS = 600;
/** A thing under this opacity, ancestors multiplied, is not seen. */
export const OPACITY_FLOOR = 0.5;
/** How far the page's clock moves between samples. */
export const SAMPLE_MS = 50;
/** A clip that is still animating after this many samples fails loudly. */
export const MAX_SAMPLES = 1200;
/** How many missed chains the markdown names per scenario; the JSON names every one. */
export const MISSED_SHOWN = 3;

/** A card or hero the true tree names: an instance, or a hero's side, with the card's printed name. */
export type Subject = { instance: string | null; side: "you" | "opponent" | null; name: string | null };

export type TrueEvent = {
  at: number;
  kind: string;
  depth: number;
  parent: number | null;
  /** It has a parent and is no marker: the events the score counts. */
  scored: boolean;
  cause: Subject | null;
  target: Subject | null;
};

/** What a recorded scenario holds (`jackioh legibility record`), less its replay steps. */
export type TrueClip = { name: string; seed: number; step: number; tree: TrueEvent[] };

/** Something on screen: the test id of the card or hero it is, or the name it prints, or both. */
export type Ref = { testid: string | null; name: string | null };
export type Mark = { testid: string; cue: string };
export type Link = { from: Ref; to: Ref };
export type Sample = { t: number; faces: Ref[]; marks: Mark[]; links: Link[] };
export type Timeline = Sample[];

/** One edge the reader rebuilt: a link drawn at `at` to a thing on screen, from a cause read by then. */
export type Edge = { from: Ref; to: Ref; at: number };

const CARD_PREFIXES = [testid.handCard(""), testid.card("")];

function instanceOf(id: string | null): string | null {
  const prefix = CARD_PREFIXES.find((head) => id?.startsWith(head) === true);
  return prefix === undefined || id === null ? null : id.slice(prefix.length);
}

/** Whether `ref` shows `subject`: by instance where the test id gives one, else by the name printed. */
export function refShows(ref: Ref, subject: Subject): boolean {
  if (subject.side !== null) return ref.testid === testid.hero(subject.side);
  const instance = instanceOf(ref.testid);
  if (instance !== null) return instance === subject.instance;
  return ref.name !== null && ref.name === subject.name;
}

/** Whether two things on screen are the same card: a name-only ref is matched by the name. */
function sameThing(a: Ref, b: Ref): boolean {
  const left = instanceOf(a.testid);
  const right = instanceOf(b.testid);
  if (left !== null && right !== null) return left === right;
  if (a.testid !== null && a.testid === b.testid) return true;
  return a.name !== null && a.name === b.name;
}

/**
 * Whether `sample` shows the end a link points at: its face or name, or a mark on it. An end with a test
 * id is that very card or hero, so a namesake elsewhere does not stand in for a covered one.
 */
function showsEnd(sample: Sample, end: Ref): boolean {
  if (end.testid === null) return sample.faces.some((face) => sameThing(face, end));
  const here = (ref: Ref): boolean => ref.testid !== null && sameThing(ref, end);
  return sample.faces.some(here) || sample.marks.some((mark) => here({ testid: mark.testid, name: null }));
}

/**
 * The first time a run of samples showing `shows` began that lasted `READABLE_MS`, or null. A run is
 * consecutive samples; its length is the time from its first to its last.
 */
export function readableFrom(timeline: Timeline, shows: (ref: Ref) => boolean): number | null {
  let start: number | null = null;
  for (const sample of timeline) {
    if (!sample.faces.some(shows)) {
      start = null;
      continue;
    }
    start ??= sample.t;
    if (sample.t - start >= READABLE_MS) return start;
  }
  return null;
}

/** The reader: the links drawn to a target then seen, whose source was readable by then. */
export function readTimeline(timeline: Timeline): Edge[] {
  return timeline.flatMap((sample) =>
    sample.links.flatMap((link) => {
      if (!showsEnd(sample, link.to)) return [];
      const read = readableFrom(timeline, (ref) => sameThing(ref, link.from));
      return read !== null && read <= sample.t ? [{ from: link.from, to: link.to, at: sample.t }] : [];
    }),
  );
}

export type Tally = { recovered: number; total: number };

export type ScenarioScore = {
  name: string;
  seed: number;
  step: number;
  total: Tally;
  byKind: Record<string, Tally>;
  byDepth: Record<string, Tally>;
  /** Distinct causes whose face or name was readable at all, link or none. */
  causes: Tally;
  /** The events not recovered, each with the chain of kinds that led to it. */
  missed: string[];
};

export function recallOf(tally: Tally): number {
  return tally.total === 0 ? 0 : tally.recovered / tally.total;
}

function count(into: Record<string, Tally>, key: string, hit: boolean): void {
  const tally = (into[key] ??= { recovered: 0, total: 0 });
  tally.total += 1;
  if (hit) tally.recovered += 1;
}

function chainOf(tree: TrueEvent[], event: TrueEvent): string {
  const kinds: string[] = [];
  for (let next: TrueEvent | undefined = event; next !== undefined; next = next.parent === null ? undefined : tree[next.parent]) {
    kinds.unshift(next.kind);
  }
  return kinds.join(" > ");
}

const subjectKey = (subject: Subject): string => subject.instance ?? subject.side ?? subject.name ?? "";

/** Scores one clip's timeline against its true tree. A tree with nothing to score is an error, never 1. */
export function scoreClip(clip: TrueClip, timeline: Timeline): ScenarioScore {
  const scored = clip.tree.filter((event) => event.scored);
  if (scored.length === 0) throw new Error(`${clip.name}: the true tree holds no caused event to score`);
  const edges = readTimeline(timeline);
  const total: Tally = { recovered: 0, total: 0 };
  const byKind: Record<string, Tally> = {};
  const byDepth: Record<string, Tally> = {};
  const causes = new Map<string, boolean>();
  const missed: string[] = [];
  for (const event of scored) {
    const { cause, target } = event;
    const hit =
      cause !== null && target !== null && edges.some((edge) => refShows(edge.from, cause) && refShows(edge.to, target));
    total.total += 1;
    if (hit) total.recovered += 1;
    else missed.push(`seed ${String(clip.seed)} step ${String(clip.step)}, event ${String(event.at)}: ${chainOf(clip.tree, event)}`);
    count(byKind, event.kind, hit);
    count(byDepth, String(event.depth), hit);
    if (cause !== null && !causes.has(subjectKey(cause))) {
      causes.set(subjectKey(cause), readableFrom(timeline, (ref) => refShows(ref, cause)) !== null);
    }
  }
  return {
    name: clip.name,
    seed: clip.seed,
    step: clip.step,
    total,
    byKind,
    byDepth,
    causes: { recovered: [...causes.values()].filter(Boolean).length, total: causes.size },
    missed,
  };
}

/**
 * Each scenario's recall floor: what the client measured, rounded down to two decimals (2026-12-29). A
 * floor only goes up: #9800 stamped the damage splats' cause-to-target edges (`data-link-from`/
 * `data-link-to`); #10110 gave each card a board wipe takes a plate naming its cause (R10110000) and
 * links a played card's damage to its close-up rather than its caster's hero; #8519 gave each cause its
 * beat and each effect its link (R8519000, R8519001). The reader matches a cause by name and a target
 * hero by side, so a link to a hero also credits other effects of that card on that hero. What is still
 * missed has no link to read: a card that affects itself, one inside a closed pile, and a draw, which the
 * tree lays to the hero and the board to the hand. A scenario recorded again is a new one, with its floor
 * measured anew.
 */
export const LEGIBILITY_FLOORS: Readonly<Record<string, number>> = {
  "plain-turn": 1,
  "trap-chain": 0.62,
  "board-wipe": 0.75,
  "death-chain": 1,
  "joggs-box": 0.69,
  "worst-1": 1,
  "worst-2": 0.5,
  "worst-3": 0.13,
};

/** Why `score` fails its floor, or null when it holds it. */
export function floorFailure(score: ScenarioScore, floors: Readonly<Record<string, number>> = LEGIBILITY_FLOORS): string | null {
  const floor = floors[score.name];
  if (floor === undefined) return `${score.name} has no floor in LEGIBILITY_FLOORS`;
  const recall = recallOf(score.total);
  if (recall >= floor) return null;
  return `${score.name}: recall ${recall.toFixed(4)} (${String(score.total.recovered)} of ${String(score.total.total)}) is under its floor ${String(floor)}`;
}

function tallyText(tally: Tally): string {
  return `${String(tally.recovered)}/${String(tally.total)}`;
}

/** The report's short table, with the deepest and the missed chains' first names. */
export function markdownReport(scores: readonly ScenarioScore[]): string {
  const rows = scores.map((score) => {
    const depths = Object.entries(score.byDepth)
      .sort(([a], [b]) => Number(a) - Number(b))
      .map(([depth, tally]) => `${depth}: ${tallyText(tally)}`)
      .join(", ");
    return `| ${score.name} | ${String(score.seed)} | ${String(score.step)} | ${recallOf(score.total).toFixed(2)} | ${tallyText(score.total)} | ${tallyText(score.causes)} | ${depths} |`;
  });
  const missed = scores.flatMap((score) => score.missed.slice(0, MISSED_SHOWN).map((line) => `- ${score.name}: ${line}`));
  return [
    "| Scenario | Seed | Step | Recall | Events | Causes read | By depth |",
    "| --- | --- | --- | --- | --- | --- | --- |",
    ...rows,
    "",
    "First missed chains of each:",
    ...missed,
    "",
  ].join("\n");
}
