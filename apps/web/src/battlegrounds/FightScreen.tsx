// A round's fight (R9261000), all of it on one board: played again a step at a time by this browser's engine, then its
// damage told where it stands (fight/Finale.tsx). Mounted once for each fight (`BattlegroundsScreen`'s key).

import { useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactElement } from "react";

import type { BgFightView, PerkFiring } from "@jackioh/run";
import type { ActionBody, PlayerView } from "@jackioh/shared";

import { useFxSettings } from "../fx/settings.ts";
import { defaultMonotonic } from "../game/net.ts";
import { BoardModeContext } from "../game/boardMode.ts";
import { LogStepsContext } from "../game/logSteps.ts";
import { CatalogContext } from "../game/catalog.ts";
import type { SeatFace } from "../game/contract.ts";
import Game from "../game/Game.tsx";
import { useOsReducedMotion } from "../game/useOsReducedMotion.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { reportClientError } from "../net/clientErrors.ts";
import { useSetting } from "../settings/index.ts";
import { FightResult, foeName } from "./FightResult.tsx";
import { HeroPortrait } from "./HeroPortrait.tsx";
import { Standings, seatName } from "./Standings.tsx";
import { TierStar } from "./TierStar.tsx";
import { WayOut } from "./WayOut.tsx";
import { COMBAT_SEEN_MS, FINALE_READ_MS } from "./config.ts";
import { bgLookup } from "./face.ts";
import { FightStrip, shownStep } from "./fight/FightStrip.tsx";
import { Finale } from "./fight/Finale.tsx";
import { Moments } from "./fight/Moments.tsx";
import { withHeld } from "./fight/held.tsx";
import { momentsOf } from "./fight/moments.ts";
import { paceOf } from "./fight/pace.ts";
import { intensityOf } from "./intensity.ts";
import { combatEnds, playbackEnds, playbackOf, slotOf, type Playback } from "./playback.ts";
import type { HeroState } from "./portraits/ink.ts";
import { HERO_ART } from "./portraits/index.ts";
import { Backdrop } from "./shop/Backdrop.tsx";
import { BattlegroundsContext, PuzzleTableContext, SpectatorContext, useBattlegrounds } from "./store.ts";
import { bgTestid } from "./testids.ts";
import { fightLoadouts } from "./wear.ts";
import "./fight/fight.css";
import "./puzzle.css";

const NOTHING_LEGAL: readonly ActionBody[] = [];
const IGNORE = (): void => undefined;

/** Constant, so it is reported once a visit and says nothing of the fight. */
const MISMATCH = "A Battlegrounds fight played again came to another end than the host's";

/** The board plays, its damage is told, all of it has been, or the viewer went straight to that. */
type Stage = "board" | "sum" | "told" | "skipped";

/** A hero's portrait, for its oval on the board. */
function faceOf(hero: string | undefined, state: HeroState): SeatFace | null {
  return hero === undefined || HERO_ART[hero] === undefined ? null : { art: <HeroPortrait hero={hero} state={state} /> };
}

type Stats = { health: number; armor: number };
type Side = PlayerView["you"];

/** `side` with the hero as the host has it: the engine is given Armor as Health, which its result ignores. */
const withHero = (side: Side, { health, armor }: Stats): Side => ({ ...side, hero: { ...side.hero, health, armor } });

type FightBoardProps = {
  fight: BgFightView;
  views: readonly PlayerView[];
  firings: readonly PerkFiring[];
  stage: Stage;
  setStage: (next: (now: Stage) => Stage) => void;
  sent: boolean;
  onSeen: () => void;
};

/** Every step in order: one that is skipped would take its events with it. */
function FightBoard({ fight, views, firings, stage, setStage, sent, onSeen }: FightBoardProps): ReactElement {
  const locale = useLocale();
  const cards = useMemo(() => withHeld(bgLookup(locale), views), [locale, views]);
  const store = useContext(BattlegroundsContext);
  const viewer = useContext(SpectatorContext);
  const puzzle = useContext(PuzzleTableContext) !== null;
  const { view, deadline, loadouts } = useBattlegrounds();
  const [fx] = useFxSettings();
  const osReduces = useOsReducedMotion();
  const still = useSetting("reduceMotion") || osReduces || fx.motion === "reduce";
  // Both on the monotonic clock with `deadline`, so a wall-clock step moves no step's slot.
  const [started] = useState(() => defaultMonotonic());
  const ends = playbackEnds(started, deadline);
  const moments = useMemo(() => momentsOf(views), [views]);
  const plan = useMemo(
    () => paceOf({ curve: intensityOf(views), moments, given: playbackEnds(0, deadline === null ? null : deadline - started), speed: fx.speed, still }),
    [views, moments, deadline, started, fx.speed, still],
  );
  const [step, setStep] = useState(() => ({ at: 0, slot: slotOf(started, ends, plan, 0) }));
  const { at, slot } = step;
  const last = views.length - 1;
  const [hit, setHit] = useState(false);
  const playing = stage === "board";
  const over = stage === "told" || stage === "skipped";

  useEffect(() => {
    if (!playing) return undefined;
    const timer = window.setTimeout(() => {
      if (at >= last) setStage((now) => (now === "board" ? "sum" : now));
      else setStep({ at: at + 1, slot: slotOf(defaultMonotonic(), ends, plan, at + 1) });
    }, slot);
    return () => {
      window.clearTimeout(timer);
    };
  }, [playing, at, slot, last, ends, plan, setStage]);

  const go = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (over) go.current?.focus({ preventScroll: true });
  }, [over]);
  const onHit = useCallback((): void => {
    setHit(true);
  }, []);
  const onTold = useCallback((): void => {
    setStage((now) => (now === "sum" ? "told" : now));
  }, [setStage]);

  const lost = fight.result.winner === "draw" ? null : fight.result.winner === fight.side ? "opponent" : "you";
  const left = fight.parts?.left;
  const seats = useMemo(() => ({ you: view.seats[view.seat], opponent: view.seats[fight.foe.seat] }), [view.seats, view.seat, fight.foe.seat]);
  const board = useMemo((): PlayerView | undefined => {
    const shown = views[at];
    const end = views[last];
    if (shown === undefined || end === undefined) return undefined;
    // Skipped to, the last board comes with no events of its own, so that none of it plays.
    const base = playing || shown === end ? shown : { ...end, events: shown.events, causes: shown.causes };
    const stats = (side: "you" | "opponent"): Stats => (hit && lost === side ? left : undefined) ?? seats[side] ?? base[side].hero;
    return { ...base, you: withHero(base.you, stats("you")), opponent: withHero(base.opponent, stats("opponent")) };
  }, [views, at, last, playing, hit, lost, left, seats]);

  // R10337000: the log's own steps, since a skipped fight's board is given nothing to play.
  const logged = useMemo(() => ({ views, at: playing ? at : last }), [views, playing, at, last]);
  const loser = lost === null ? undefined : seats[lost]?.seat;
  // The table's own numbers come when the next round does.
  const standing = useMemo(
    () => (!hit || left === undefined ? view : { ...view, seats: view.seats.map((seat) => (seat.seat === loser ? { ...seat, ...left } : seat)) }),
    [view, hit, left, loser],
  );
  const portraits = useMemo(() => {
    const state = (side: "you" | "opponent"): HeroState => (hit && lost === side && left !== undefined ? (left.health <= 0 ? "out" : "hurt") : "idle");
    const own = faceOf(seats.you?.hero, state("you"));
    const theirs = faceOf(seats.opponent?.hero, state("opponent"));
    return own === null || theirs === null ? null : fight.side === "p1" ? { p1: own, p2: theirs } : { p1: theirs, p2: own };
  }, [seats, hit, lost, left, fight.side]);
  const aside = useMemo(() => {
    const tier = (seat: typeof seats.you): ReactElement | undefined =>
      seat === undefined ? undefined : (
        <span className="bg-seat-spot">
          <TierStar tier={seat.tier} className="bg-seat-tier" />
        </span>
      );
    const own = (
      <>
        {tier(seats.you)}
        <FightStrip fight={fight} firings={firings} shown={playing ? shownStep(views[at]) : null} />
      </>
    );
    return { own, enemy: tier(seats.opponent) };
  }, [seats, fight, firings, playing, views, at]);
  const foe = foeName(view, fight.foe, viewer);
  const watched = viewer === null ? undefined : seatName(view, view.seat, viewer);
  const worn = useMemo(() => fightLoadouts(loadouts, fight, view.seat), [loadouts, fight, view.seat]);
  return (
    <div
      className="bg-battle"
      data-testid={bgTestid.battle}
      data-step={playing ? at : views.length}
      data-steps={views.length}
      data-puzzle={puzzle ? "true" : undefined}
      data-stage={stage}
      data-ghost={fight.foe.ghost ? "true" : undefined}
      data-hit={hit && left !== undefined ? (lost ?? undefined) : undefined}
      data-out={hit && left !== undefined && left.health <= 0 ? (lost ?? undefined) : undefined}
    >
      <Backdrop seat={null} />
      {!puzzle && <Standings view={standing} />}
      <div className="app-shell app-shell--wide bg-arena">
        {board !== undefined && (
          <BoardModeContext.Provider value="battlegrounds">
            <LogStepsContext.Provider value={logged}>
              <CatalogContext.Provider value={cards}>
                <Game
                  view={board}
                  legal={NOTHING_LEGAL}
                  onAction={IGNORE}
                  replay
                  drainWhenHidden
                  showOfferDraw={false}
                  maxViewMs={slot}
                  heading={watched === undefined ? t("The fight against {name}", { name: foe }) : t("{name} against {foe}", { name: watched, foe })}
                  enemyLabel={foe}
                  {...(watched === undefined ? {} : { ownLabel: watched })}
                  portraits={portraits}
                  loadouts={worn}
                  heroAside={aside}
                  musicKey={store ?? undefined}
                  boardRail={
                    <>
                      <p className="bg-battle__round">{t("Round {round}", { round: formatNumber(view.round) })}</p>
                      {over && watched !== undefined ? null : over && sent ? (
                        <p className="bg-battle__wait" role="status">
                          {t("Waiting for the others")}
                        </p>
                      ) : (
                        <button
                          ref={go}
                          type="button"
                          className={over ? "button-primary bg-battle__go" : "button-secondary bg-battle__go"}
                          data-testid={over ? bgTestid.next : bgTestid.skip}
                          onClick={
                            over
                              ? onSeen
                              : () => {
                                  setStage(() => "skipped");
                                }
                          }
                        >
                          {over ? t("Continue") : t("Skip")}
                        </button>
                      )}
                      <WayOut />
                    </>
                  }
                />
              </CatalogContext.Provider>
            </LogStepsContext.Provider>
          </BoardModeContext.Provider>
        )}
      </div>
      {playing && !still && <Moments key={at} moments={moments[at] ?? []} you={fight.side} slot={slot} />}
      {!playing && (
        <Finale
          key={stage === "skipped" ? "whole" : "told"}
          fight={fight}
          last={views[last] as PlayerView}
          whole={stage === "skipped" || still}
          ends={combatEnds(started, deadline) - FINALE_READ_MS}
          onHit={onHit}
          onTold={onTold}
        />
      )}
    </div>
  );
}

export function FightScreen(): ReactElement {
  const { view, fight, next } = useBattlegrounds();
  // The table's `fight` is a new object at each change of the table, and the fight is one.
  const [played] = useState<{ fight: BgFightView; playback: Playback } | null>(() => (fight === null ? null : { fight, playback: playbackOf(fight) }));
  const playback = played?.playback;
  // R9939000: a watched player may be Ready before the one who watches has seen a thing.
  const watching = useContext(SpectatorContext) !== null;
  const seenBefore = view.own.ready && !watching;
  const [shown] = useState(playback?.kind === "steps" && !seenBefore);
  const [stage, setStage] = useState<Stage>("board");
  const [sent, setSent] = useState(seenBefore);
  const sentOnce = useRef(seenBefore);

  const mismatch = playback?.kind === "mismatch";
  useEffect(() => {
    if (mismatch) reportClientError("error", new Error(MISMATCH));
  }, [mismatch]);

  const seen = useCallback((): void => {
    if (sentOnce.current) return;
    sentOnce.current = true;
    setSent(true);
    next();
  }, [next]);
  useEffect(() => {
    if (stage !== "skipped") return undefined;
    const timer = window.setTimeout(seen, COMBAT_SEEN_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [stage, seen]);

  if (shown && played?.playback.kind === "steps") {
    return <FightBoard fight={played.fight} views={played.playback.views} firings={played.playback.firings} stage={stage} setStage={setStage} sent={sent} onSeen={seen} />;
  }
  return (
    <div className="bg-screen" data-testid={bgTestid.screen}>
      <FightResult whole={seenBefore} sent={sent} onSeen={seen} />
    </div>
  );
}
