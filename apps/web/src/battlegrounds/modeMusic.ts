// Battlegrounds' music (R9953000): follows one game, from its store and from what a fight's screen has reached.

import type { BgFightView, BgView } from "@jackioh/run";

import { rotationForKey } from "../audio/musicDirector.ts";
import { enterModeMusic } from "../audio/musicScene.ts";
import { readAudioSettings, subscribeAudioSettings } from "../audio/settings.ts";
import { onSoundTablesLoaded, soundTablesNow } from "../audio/soundTablesLoader.ts";
import type { MusicManifest } from "../audio/types.ts";
import { TENSE_ALIVE } from "./config.ts";
import { combatTrack, modeRequest, tavernTrack, type ModeMoment, type Sting } from "./fightMusic.ts";
import { closenessOf, intensityOf } from "./intensity.ts";
import { playbackOf } from "./playback.ts";
import type { BgStore } from "./store.ts";
import { bgTestid } from "./testids.ts";

/** What a fight's screen shows: its board at a step, how it ended, or neither yet. */
type Shown = { at: "board"; step: number } | { at: "sum" } | null;

/** Read off the page, as the board's own `data-animating` is: the fight's screen says its step there and nowhere else. */
function shownFight(): Shown {
  if (document.querySelector(`[data-testid="${bgTestid.fight}"]`) !== null) return { at: "sum" };
  const board = document.querySelector<HTMLElement>(`[data-testid="${bgTestid.battle}"]`);
  return board === null ? null : { at: "board", step: Number(board.dataset["step"] ?? 0) };
}

const leftIn = (view: BgView): number => view.seats.filter(({ place }) => place === null).length;
/** Few are left of more, so a small lobby does not start tense. */
const isTense = (view: BgView): boolean => leftIn(view) <= TENSE_ALIVE && leftIn(view) < view.seats.length;

/** How the viewer's fight ended for them: it may be their last, or everyone else's. */
export function stingOf(view: BgView, { result, side, foe, parts }: BgFightView): Sting | null {
  if (result.winner === "draw") return null;
  const out = parts?.left !== undefined && parts.left.health <= 0;
  if (result.winner !== side) return out ? "bg-out" : "bg-lost";
  return out && !foe.ghost && leftIn(view) === 2 ? "bg-first" : "bg-won";
}

type Curve = { fight: BgFightView; intensity: number[]; closeness: number };

function curveOf(fight: BgFightView): Curve {
  const playback = playbackOf(fight);
  const views = playback.kind === "steps" ? playback.views : [];
  return { fight, intensity: intensityOf(views), closeness: closenessOf(views) };
}

/** Holds the music for the game in `store` until what it answers is called. */
export function followGame(store: BgStore): () => void {
  const music = enterModeMusic();
  const rotation = rotationForKey(store);
  music.resetResume();
  let curve: Curve | null = null;
  /** The round whose tavern tune plays, or would once the fight is over. */
  let tavern: number | null = null;
  /** The viewer's place, and whether a fight's sting has told them of it. */
  let placed: number | null | undefined;
  let told = false;

  function inFight(view: BgView, fight: BgFightView, tense: boolean): ModeMoment | null {
    const shown = shownFight();
    if (shown === null) return null;
    if (shown.at === "board") {
      // The board goes on past its last step while the damage is told on it.
      if (curve?.fight.input !== fight.input) curve = curveOf(fight);
      return { round: view.round, tense, fight: { intensity: curve.intensity[shown.step] ?? curve.intensity.at(-1) ?? 0, closeness: curve.closeness }, sting: null };
    }
    // One seen before a reload is only read again.
    const sting = view.own.ready ? null : stingOf(view, fight);
    told ||= sting === "bg-out" || sting === "bg-first";
    return { round: view.round + 1, tense, fight: null, sting };
  }

  function momentOf(): ModeMoment {
    const { view, fight } = store.table();
    const place = view.seats[view.seat]?.place ?? null;
    const before = placed;
    placed = place;
    if (place !== null || view.phase === "over") {
      // A place that no fight of theirs gave: they conceded, or the last of the others is gone.
      const news = before === null && place !== null && !told;
      return { round: (tavern ?? view.round) + (news ? 1 : 0), tense: false, fight: null, sting: news ? (place === 1 ? "bg-first" : "bg-out") : null };
    }
    const tense = isTense(view);
    const fought = view.phase === "combat" && fight !== null ? inFight(view, fight, tense) : null;
    return fought ?? { round: Math.max(1, view.round), tense, fight: null, sting: null };
  }

  /** What comes after `moment`, decoded before it is asked for. */
  function nextOf({ fight, round }: ModeMoment, manifest: MusicManifest): (string | null)[] {
    if (fight === null) return [combatTrack(manifest, rotation, round)];
    const table = store.table();
    return [table.fight === null ? null : stingOf(table.view, table.fight), tavernTrack(manifest, rotation, round + 1)];
  }

  let prepared = "";
  function follow(): void {
    const manifest = soundTablesNow()?.musicManifest;
    if (manifest === undefined) return;
    const moment = momentOf();
    tavern = moment.fight === null ? moment.round : moment.round + 1;
    music.request(modeRequest(moment, manifest, rotation, readAudioSettings().dynamicMusic));
    const next = nextOf(moment, manifest).filter((id) => id !== null);
    if (next.join() !== prepared) music.prepare(next);
    prepared = next.join();
  }

  let seen = "";
  const observer = new MutationObserver(() => {
    const { view } = store.table();
    if (view.phase !== "combat") return;
    const now = JSON.stringify([view.round, shownFight()]);
    if (now === seen) return;
    seen = now;
    follow();
  });
  observer.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["data-step"] });
  const stops = [store.subscribe(follow), subscribeAudioSettings(follow), onSoundTablesLoaded(follow)];
  follow();
  return () => {
    observer.disconnect();
    for (const stop of stops) stop();
    music.leave();
  };
}
