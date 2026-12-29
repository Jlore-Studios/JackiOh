// A round's fight (R9261000): the board as this browser's engine plays it again, a step at a time and in the time the
// host gives it, then what its damage adds up from. Mounted once for each fight (`BattlegroundsScreen`'s key).

import { useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactElement } from "react";

import type { BgFightView, PerkFiring } from "@jackioh/run";
import type { ActionBody, PlayerView } from "@jackioh/shared";

import { useFxSettings } from "../fx/settings.ts";
import { scaleForSpeed } from "../game/animations.ts";
import type { SeatFace } from "../game/contract.ts";
import Game from "../game/Game.tsx";
import { useOsReducedMotion } from "../game/useOsReducedMotion.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import { reportClientError } from "../net/clientErrors.ts";
import { useBoardBusy } from "../replay/ReplayPlayer.tsx";
import { useSetting } from "../settings/index.ts";
import { AugmentIcon, HeroPowerIcon, augmentForPerk } from "./bgIcons.tsx";
import { FightResult, foeName } from "./FightResult.tsx";
import { seatName } from "./Standings.tsx";
import { HeroPortrait } from "./HeroPortrait.tsx";
import { WayOut } from "./WayOut.tsx";
import { COMBAT_GAP_MS, COMBAT_SEEN_MS, COMBAT_STILL_MS } from "./config.ts";
import { HERO_ART } from "./portraits/index.ts";
import { playbackEnds, playbackOf, slotOf, type Playback } from "./playback.ts";
import { BattlegroundsContext, SpectatorContext, useBattlegrounds } from "./store.ts";
import { bgTestid } from "./testids.ts";
import { fightLoadouts } from "./wear.ts";

const NOTHING_LEGAL: readonly ActionBody[] = [];
const IGNORE = (): void => undefined;

/** Constant, so it is reported once a visit and says nothing of the fight. */
const MISMATCH = "A Battlegrounds fight played again came to another end than the host's";

/** A hero's portrait, for its oval on the board. */
function faceOf(hero: string | undefined): SeatFace | null {
  return hero === undefined || HERO_ART[hero] === undefined ? null : { art: <HeroPortrait hero={hero} /> };
}

type FightBoardProps = { fight: BgFightView; views: readonly PlayerView[]; firings: readonly PerkFiring[]; onEnd: () => void; onSkip: () => void };

/** The replay step the board on screen stands on: each event carries it (playback.ts). */
function shownStep(board: PlayerView | undefined): number {
  if (board === undefined) return -1;
  let step = 0;
  for (const event of board.events) {
    const at = (event as { playbackStep?: unknown }).playbackStep;
    if (typeof at === "number" && at > step) step = at;
  }
  return step;
}

/** The viewer's augments and hero power over the fight: an augment lights while its perk's step plays. */
function FightStrip({ fight, firings, shown }: { fight: BgFightView; firings: readonly PerkFiring[]; shown: number }): ReactElement {
  const { view } = useBattlegrounds();
  const heroId = view.seats[view.seat]?.hero;
  const lit = (id: string): boolean =>
    firings.some((firing) => firing.side === fight.side && firing.step === shown && augmentForPerk(firing.perk) === id);
  if (view.own.augments.length === 0 && heroId === undefined) return <></>;
  return (
    <div className="bg-fight-augments" data-testid={bgTestid.fightAugments}>
      {heroId !== undefined && <HeroPowerIcon hero={heroId} size="sm" />}
      {view.own.augments.map((id, index) => (
        <AugmentIcon key={`${id}-${String(index)}`} id={id} size="sm" lit={lit(id)} />
      ))}
    </div>
  );
}

/** The board, every step in order: one that is skipped would take its events with it. */
function FightBoard({ fight, views, firings, onEnd, onSkip }: FightBoardProps): ReactElement {
  useLocale();
  const store = useContext(BattlegroundsContext);
  const viewer = useContext(SpectatorContext);
  const { view, deadline, loadouts } = useBattlegrounds();
  const [root, setRoot] = useState<HTMLDivElement | null>(null);
  const busy = useBoardBusy(root);
  const [fx] = useFxSettings();
  const osReduces = useOsReducedMotion();
  const still = useSetting("reduceMotion") || osReduces || fx.motion === "reduce";
  const [started] = useState(() => Date.now());
  const ends = playbackEnds(started, deadline);
  const [step, setStep] = useState(() => ({ at: 0, slot: slotOf(started, ends, views.length) }));
  const { at, slot } = step;
  const last = views.length - 1;

  const leave = useCallback(
    (from: number): void => {
      if (from >= last) {
        onEnd();
        return;
      }
      // Two timers may end one step: the second finds it left already.
      setStep((now) => (now.at === from ? { at: from + 1, slot: slotOf(Date.now(), ends, views.length - from - 1) } : now));
    },
    [ends, last, onEnd, views.length],
  );

  // The step's time is up, however much of it is left to see.
  useEffect(() => {
    const timer = window.setTimeout(() => {
      leave(at);
    }, slot);
    return () => {
      window.clearTimeout(timer);
    };
  }, [at, slot, leave]);

  // Or it has been seen: a moment after the board settles, longer where nothing in it moves.
  const rest = scaleForSpeed(still || at === 0 || at === last ? COMBAT_STILL_MS : COMBAT_GAP_MS, fx.speed);
  useEffect(() => {
    if (busy) return undefined;
    const timer = window.setTimeout(() => {
      leave(at);
    }, rest);
    return () => {
      window.clearTimeout(timer);
    };
  }, [at, busy, rest, leave]);

  const board = views[at];
  const foe = foeName(view, fight.foe, viewer);
  const watched = viewer === null ? undefined : seatName(view, view.seat, viewer);
  const portraits = useMemo(() => {
    const own = faceOf(view.seats[view.seat]?.hero);
    const theirs = faceOf(view.seats[fight.foe.seat]?.hero);
    return own === null || theirs === null ? null : fight.side === "p1" ? { p1: own, p2: theirs } : { p1: theirs, p2: own };
  }, [view, fight]);
  const worn = useMemo(() => fightLoadouts(loadouts, fight, view.seat), [loadouts, fight, view.seat]);
  return (
    <div className="app-shell app-shell--wide bg-battle" ref={setRoot} data-testid={bgTestid.battle} data-step={at} data-steps={views.length}>
      <FightStrip fight={fight} firings={firings} shown={shownStep(board)} />
      {board !== undefined && (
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
          musicKey={store ?? undefined}
          phoneRailTop
          boardRail={
            <>
              <button type="button" className="button-secondary bg-skip" data-testid={bgTestid.skip} onClick={onSkip}>
                {t("Skip")}
              </button>
              <WayOut />
            </>
          }
        />
      )}
    </div>
  );
}

export function FightScreen(): ReactElement {
  const { view, fight, next } = useBattlegrounds();
  // The table's `fight` is a new object at each change of the table, and the fight is one.
  const [playback] = useState<Playback | null>(() => (fight === null ? null : playbackOf(fight)));
  // R9939000: a watched player may be Ready before the one who watches has seen a thing.
  const watching = useContext(SpectatorContext) !== null;
  const seenBefore = view.own.ready && !watching;
  const [stage, setStage] = useState<"board" | "sum" | "skipped">(playback?.kind === "steps" && !seenBefore ? "board" : "sum");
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

  const onEnd = useCallback((): void => {
    setStage((now) => (now === "board" ? "sum" : now));
  }, []);
  const onSkip = useCallback((): void => {
    setStage("skipped");
  }, []);

  if (stage === "board" && fight !== null && playback?.kind === "steps") {
    return <FightBoard fight={fight} views={playback.views} firings={playback.firings} onEnd={onEnd} onSkip={onSkip} />;
  }
  return (
    <div className="bg-screen" data-testid={bgTestid.screen}>
      <FightResult whole={stage === "skipped" || seenBefore} sent={sent} onSeen={seen} />
    </div>
  );
}
