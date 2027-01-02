// The end of a fight, told on its own board (#9952, R9952001): the survivors' stars and the winner's tavern's gather into
// the damage, the round's cap holds it, and it flies into the hero it hits. `finale.ts` says what and when.

import { useContext, useEffect, useEffectEvent, useMemo, useRef, useState, type CSSProperties, type ReactElement } from "react";

import type { BgFightView } from "@jackioh/run";
import type { PlayerView } from "@jackioh/shared";

import { getFxSettings } from "../../fx/settings.ts";
import { testid, type Side } from "../../game/contract.ts";
import { defaultMonotonic } from "../../game/net.ts";
import { damageFeel } from "../../game/damageFeel.ts";
import { t, useLocale } from "../../i18n/i18n.ts";
import { PageTitle } from "../../routes/PageTitle.tsx";
import { Icon } from "../../icons/Icon.tsx";
import { DamageCount } from "../DamageCount.tsx";
import { capLine, damageLine, foeName, headline, hitWords, outcomeOf } from "../FightResult.tsx";
import { FINALE_LEAST_MS } from "../config.ts";
import { canMove } from "../moving.ts";
import { seatName } from "../Standings.tsx";
import { TierStar } from "../TierStar.tsx";
import { SpectatorContext, useBattlegrounds } from "../store.ts";
import { bgTestid } from "../testids.ts";
import { beatsOf, endingOf, marksOf, sideOfPlayer, starsOf, type Beats, type Mark, type Star } from "./finale.ts";
import { blast, dash, flyStars, knock, shake } from "./flight.ts";
import { useSpots, type Spot } from "./useSpots.ts";
import "./finale.css";

type FinaleProps = {
  fight: BgFightView;
  /** The board as the last blow left it. */
  last: PlayerView;
  /** The end at once: for one who skipped to it, or under Reduce Motion. So is one with no time left (R10353000). */
  whole: boolean;
  /** When all of it has to be told, on the monotonic clock. */
  ends: number;
  onHit: () => void;
  onTold: () => void;
};

const at = (spot: Spot | undefined): CSSProperties => (spot === undefined ? {} : { left: spot.x, top: spot.y });

/** The middle of the half of the board that `side` fought on, which a side that lost has left empty. */
function halfOf(spots: ReadonlyMap<string, Spot>): Spot | undefined {
  const [near, far] = [spots.get("near"), spots.get("far")];
  return near === undefined || far === undefined ? undefined : { ...near, y: (near.y + far.y) / 2 };
}

const zoneOf = (side: Side, { row, lane }: NonNullable<Mark["zone"]>): string => `[data-testid="${testid.zone(side, row, lane)}"]`;
const portraitOf = (side: Side): string => `[data-testid="${testid.hero(side)}"] .hero-portrait`;
/** The star the winner's hero wears their tavern's tier on (FightScreen.tsx). */
const tavernOf = (side: Side): string => `.${side === "you" ? "seat-you" : "seat-opponent"} .bg-seat-tier`;
const other = (side: Side): Side => (side === "you" ? "opponent" : "you");
const MIDDLE_LANE = 3;

/** `watched` is the name of the player watched, for one who did not fight (R9939000). */
const knockedOut = (outcome: ReturnType<typeof outcomeOf>, foe: string, watched: string | null): string =>
  outcome === "lost" && watched === null ? t("You're knocked out") : t("{name} is knocked out", { name: outcome === "lost" ? (watched ?? "") : foe });

type Reached = { shown: number; count: number; capped: boolean; hit: boolean };

/** What has been told so far. A hidden page tells it by the same timers. */
function useTold(beats: Beats, marks: number, stars: readonly Star[], whole: boolean, onHit: () => void, onTold: () => void): Reached {
  const counted = stars.filter(({ spent }) => !spent).length;
  const [reached, setReached] = useState<Reached>({ shown: 0, count: 0, capped: false, hit: false });
  useEffect(() => {
    if (whole) {
      onHit();
      onTold();
      return undefined;
    }
    const timers: number[] = [];
    const after = (ms: number, then: () => void): void => {
      timers.push(window.setTimeout(then, ms));
    };
    for (let mark = 0; mark < marks; mark += 1) {
      after(beats.marks + mark * beats.mark, () => {
        setReached((now) => ({ ...now, shown: mark + 1 }));
      });
    }
    for (let star = 0; star < counted; star += 1) {
      after(beats.gather + beats.fly + star * beats.star, () => {
        setReached((now) => ({ ...now, count: star + 1 }));
      });
    }
    if (beats.cap !== null) {
      after(beats.cap, () => {
        setReached((now) => ({ ...now, capped: true }));
      });
    }
    after(beats.hit, () => {
      setReached((now) => ({ ...now, hit: true }));
      onHit();
    });
    after(beats.done, onTold);
    return () => {
      timers.forEach((timer) => {
        window.clearTimeout(timer);
      });
    };
  }, [beats, marks, counted, whole, onHit, onTold]);
  return whole ? { shown: marks, count: counted, capped: beats.cap !== null, hit: true } : reached;
}

/** The number grows with what it holds. */
const sizeOf = (count: number): number => 0.9 + Math.min(1, count / 20) * 0.7;

export function Finale({ fight, last, whole: atOnce, ends, onHit, onTold }: FinaleProps): ReactElement {
  useLocale();
  const { view } = useBattlegrounds();
  const { parts, damage, result } = fight;
  const [root, setRoot] = useState<HTMLDivElement | null>(null);
  const sky = useRef<HTMLDivElement>(null);
  const count = useRef<HTMLParagraphElement>(null);

  const marks = useMemo(() => marksOf(fight, last), [fight, last]);
  const stars = useMemo(() => starsOf(marks, damage), [marks, damage]);
  const ending = endingOf(fight, parts?.left);
  // `ends` is on the monotonic clock with the phase's deadline, so this is too.
  const [given] = useState(() => ends - defaultMonotonic());
  const [beats] = useState(() => beatsOf({ ending, marks: marks.length, stars }, given, getFxSettings().speed));
  const whole = atOnce || given < FINALE_LEAST_MS;
  const { shown, count: counted, capped, hit } = useTold(beats, marks.length, stars, whole, onHit, onTold);

  const winner = result.winner === "draw" ? undefined : sideOfPlayer(last, result.winner);
  const loser = winner === undefined ? undefined : other(winner);
  const spots = useSpots(root, {
    ...Object.fromEntries(marks.map(({ zone }, index) => [String(index), winner === undefined ? "" : zone === undefined ? tavernOf(winner) : zoneOf(winner, zone)])),
    loser: portraitOf(loser ?? "opponent"),
    winner: portraitOf(winner ?? "you"),
    near: zoneOf(loser ?? "opponent", { row: "units", lane: MIDDLE_LANE }),
    far: zoneOf(loser ?? "you", { row: loser === undefined ? "units" : "backrow", lane: MIDDLE_LANE }),
  });
  const middle = halfOf(spots);
  const target = spots.get("loser");
  const force = damageFeel(damage);

  // The flights, over what the timers above tell: with none of them the end is the same.
  const play = useEffectEvent((): (() => void) | undefined => {
    const [over, number] = [sky.current, count.current];
    if (whole || !canMove() || over === null || root === null || middle === undefined || target === undefined) return undefined;
    const board = root.parentElement;
    const timers: number[] = [];
    if (ending === "ghost") return undefined;
    if (ending === "tie") {
      const away = spots.get("winner");
      timers.push(window.setTimeout(() => {
        blast(over, middle, { stars: 8, reach: 120 });
        shake(board?.querySelector(".board"), 5, 300);
        for (const [side, from] of [["opponent", target], ["you", away]] as const) knock(board?.querySelector(`.seat-${side}`), from, middle);
      }, beats.hit));
    } else {
      flyStars(over, stars.map(({ mark, spent }) => ({ from: spots.get(String(mark)) ?? middle, spent })), middle, beats);
      if (number !== null) dash(number, sizeOf(damage), middle, target, beats);
      timers.push(window.setTimeout(() => {
        const out = ending === "out";
        blast(over, target, { stars: Math.min(28, 6 + damage) + (out ? 12 : 0), reach: 90 + Math.min(20, damage) * 8 + (out ? 90 : 0) });
        shake(board?.querySelector(portraitOf(loser ?? "you")), 5 + Math.min(20, damage), out ? 900 : 420 + damage * 12);
        shake(board?.querySelector(".board"), out ? Math.max(9, force.shakePx) : force.shakePx, out ? 700 : force.shakeMs);
      }, beats.hit));
    }
    return () => {
      timers.forEach((timer) => {
        window.clearTimeout(timer);
      });
      over.replaceChildren();
    };
  });
  // Once, when the spots are there: a window that changes its size later takes nothing back.
  const measured = root !== null && middle !== undefined && target !== undefined;
  useEffect(() => (measured && !whole ? play() : undefined), [measured, whole]);

  const outcome = outcomeOf(fight);
  const viewer = useContext(SpectatorContext);
  const watched = viewer === null ? null : seatName(view, view.seat, viewer);
  const foe = foeName(view, fight.foe, viewer);
  return (
    <div
      ref={setRoot}
      className="bg-finale"
      data-ending={ending}
      data-hit={hit ? "true" : undefined}
      data-whole={whole ? "true" : undefined}
      data-loser={loser}
      style={{ "--hit-ms": `${String(Math.round(beats.done - beats.hit))}ms`, "--size": sizeOf(counted) } as CSSProperties}
    >
      {ending === "out" && hit && !whole && <span className="bg-finale__flash" style={at(target)} />}
      {parts !== undefined && ending !== "ghost" && (
        <div data-testid={bgTestid.sum}>
          {marks.map(({ tier, zone }, index) => (
            <span key={index} className="bg-tally" data-part={tier} data-of={zone === undefined ? "tavern" : "unit"} data-shown={index < shown ? "true" : undefined} style={at(spots.get(String(index)))}>
              <TierStar tier={tier} className="bg-tally__star" />
            </span>
          ))}
          <p ref={count} className="bg-count" data-counting={counted > 0 ? "true" : undefined} style={at(hit ? target : middle)}>
            <DamageCount key={counted} count={whole || hit ? damage : counted} landed={hit} />
          </p>
          {parts.cap !== undefined && capped && !hit && (
            <p className="bg-cap" style={at(middle)}>
              <span>{capLine(parts.cap)}</span>
            </p>
          )}
        </div>
      )}
      <div ref={sky} className="bg-finale__sky" aria-hidden="true" />
      {hit && (
        <div className="bg-told" data-testid={bgTestid.fight} data-outcome={outcome} data-whole={whole ? "true" : undefined} style={at(middle)}>
          {ending === "tie" && (
            <span className="bg-told__clash">
              <Icon name="swords" />
            </span>
          )}
          <PageTitle>{ending === "out" ? knockedOut(outcome, foe, watched) : headline(outcome, watched)}</PageTitle>
          <p className="bg-heard">{t("Against {name}", { name: foe })}</p>
          {parts?.left !== undefined && loser !== undefined && (
            <p className="bg-heard" data-testid={bgTestid.hit} data-out={ending === "out" ? "true" : undefined}>
              {hitWords(view, loser === "you" ? view.seat : fight.foe.seat, viewer, parts.left)}
            </p>
          )}
          <p>{damageLine(fight, outcome, watched)}</p>
          {parts?.cap !== undefined && ending !== "ghost" && <p className="bg-told__cap">{capLine(parts.cap)}</p>}
        </div>
      )}
    </div>
  );
}
