// The viewer's place: once they are out, with the others still playing, and at the end of the game, when everyone's
// place, hero, last warband and augments are shown (R9261002).

import { useContext, useEffect, useLayoutEffect, useRef, type ReactElement, type ReactNode } from "react";

import type { BgRivalView, BgView } from "@jackioh/run";

import { TheirCopy } from "../cards/loadouts.ts";
import { EmptyState } from "../empty/EmptyState.tsx";
import { rowGroup } from "../game/placeWords.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { PageTitle } from "../routes/PageTitle.tsx";
import { HeroPortrait } from "./HeroPortrait.tsx";
import { Standings, seatName } from "./Standings.tsx";
import { AugmentIcon } from "./bgIcons.tsx";
import { WarbandRow, rowsOf } from "./Warband.tsx";
import { Bartender } from "./bartender/Bartender.tsx";
import { bgContent } from "./content.ts";
import { entryName } from "./face.ts";
import { seatState } from "./heroState.ts";
import { SpectatorContext, useBattlegrounds } from "./store.ts";
import { bgTestid } from "./testids.ts";
import { useSeatLoadout } from "./wear.ts";

export type FinalScreenProps = {
  /** Absent where there is no other game to start. */
  onAgain?: () => void;
  onLeave?: () => void;
  /** What `onAgain` is called where it is no new game of the same kind. */
  againLabel?: string;
  /** What the game's host says of its end: a rating and its change. */
  result?: ReactNode;
};

export function placeWords(view: BgView): string {
  const place = view.seats[view.seat]?.place ?? 1;
  return t("Place {place} of {count}", { place: formatNumber(place), count: formatNumber(view.seats.length) });
}

export function Ways({ onAgain, onLeave, againLabel }: FinalScreenProps): ReactElement {
  return (
    <div className="bg-ways">
      {onLeave !== undefined && (
        <button type="button" className="button-secondary" data-testid={bgTestid.leave} onClick={onLeave}>
          {t("Leave")}
        </button>
      )}
      {onAgain !== undefined && (
        <button type="button" className="button-primary" data-testid={bgTestid.again} onClick={onAgain}>
          {againLabel ?? t("New game")}
        </button>
      )}
    </div>
  );
}

function Placed({ view, seat }: { view: BgView; seat: BgRivalView }): ReactElement {
  const viewer = useContext(SpectatorContext);
  const { heroes, augments } = bgContent();
  const hero = seat.hero === undefined ? undefined : heroes[seat.hero];
  const { finish } = seat;
  const rows = rowsOf(finish ?? { units: [], backrow: [] });
  const wear = useSeatLoadout(seat.seat);
  const key = bgTestid.placed(seat.seat);
  const side = viewer === null && seat.seat === view.seat ? "you" : "opponent";
  const picked = (finish?.augments ?? []).flatMap((id) => (augments[id] === undefined ? [] : [{ id, name: t(augments[id].name) }]));
  return (
    <li className="bg-placed" data-testid={key} data-self={seat.seat === view.seat ? "true" : undefined}>
      <span className="bg-placed__place">
        <span className="bg-heard">{t("Place {place}", { place: formatNumber(seat.place ?? 1) })}</span>
        <span aria-hidden="true">{formatNumber(seat.place ?? 1)}</span>
      </span>
      <HeroPortrait hero={seat.hero} state={seatState(seat)} />
      <div className="bg-placed__who">
        <h2>{seatName(view, seat.seat, viewer)}</h2>
        <p>{[...(seat.bot === true ? [t("Bot")] : []), ...(hero === undefined ? [] : [entryName(hero)])].join(" · ")}</p>
      </div>
      <div className="bg-placed__band">
          <TheirCopy loadout={wear}>
            <WarbandRow name={rowGroup(side, "units")} cards={rows.units} of={`${key}-units`} />
            <WarbandRow name={rowGroup(side, "backrow")} cards={rows.backrow} of={`${key}-backrow`} />
          </TheirCopy>
        {(finish?.units.length ?? 0) + (finish?.backrow.length ?? 0) === 0 && <EmptyState text={t("No warband")} testId={bgTestid.placedNone(seat.seat)} />}
      </div>
      {picked.length > 0 && (
        <ul className="bg-placed__augments" aria-label={t("Augments")}>
          {picked.map(({ id, name }, index) => (
            <li key={index}>
              <AugmentIcon id={id} size="sm" numbers={seat.seat === view.seat ? view.own.augmentNumbers : undefined} />
              <span>{name}</span>
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

/** Every place, best first. */
function Places({ result, ...ways }: FinalScreenProps): ReactElement {
  const { view } = useBattlegrounds();
  // The place in the title is the viewer's own, and one who watched a friend has none (R9939001).
  const seated = useContext(SpectatorContext) === null;
  const list = useRef<HTMLDivElement>(null);
  // The list scrolls inside the screen, so the arrow keys have to reach it.
  useEffect(() => {
    list.current?.focus({ preventScroll: true });
  }, []);
  // Its lowest places are under the window's foot: it opens as far down as the viewer's own reaches, and stays so while
  // the header grows over it (the bartender's line), until the viewer takes the list in hand.
  useLayoutEffect(() => {
    const box = list.current;
    const own = box?.querySelector<HTMLElement>('[data-self="true"]') ?? null;
    if (box === null || own === null || !seated) return;
    const reach = (): void => {
      const under = own.getBoundingClientRect().bottom - box.getBoundingClientRect().bottom;
      if (under > 0) box.scrollTop += under;
    };
    reach();
    if (typeof ResizeObserver === "undefined") return;
    const sized = new ResizeObserver(reach);
    sized.observe(box);
    const taken = new AbortController();
    for (const kind of ["wheel", "pointerdown", "keydown"]) {
      box.addEventListener(kind, () => sized.disconnect(), { passive: true, signal: taken.signal });
    }
    return () => {
      sized.disconnect();
      taken.abort();
    };
  }, [seated]);
  const seats = [...view.seats].sort((a, b) => (a.place ?? 0) - (b.place ?? 0));
  return (
    <div className="bg-final" data-testid={bgTestid.place}>
      <header className="bg-final__head">
        <PageTitle>{seated ? placeWords(view) : t("Final places")}</PageTitle>
        <Bartender />
        {result}
        <Ways {...ways} />
      </header>
      <div ref={list} className="bg-places" role="region" tabIndex={0} aria-label={t("Final places")} data-testid={bgTestid.places}>
        <ol>
          {seats.map((seat) => (
            <Placed key={seat.seat} view={view} seat={seat} />
          ))}
        </ol>
      </div>
    </div>
  );
}

export function FinalScreen(props: FinalScreenProps): ReactElement {
  useLocale();
  const { view } = useBattlegrounds();
  if (view.phase === "over") return <Places {...props} />;
  const own = view.seats[view.seat];
  return (
    <div className="bg-between" data-testid={bgTestid.place}>
      <Standings view={view} />
      <div className="bg-between__card">
        <HeroPortrait hero={own?.hero} state={own === undefined ? "idle" : seatState(own)} />
        <PageTitle>{placeWords(view)}</PageTitle>
        <p>{t("You're out. Stay to watch the standings, or leave.")}</p>
        {props.result}
        <Bartender />
        <Ways {...props} />
      </div>
    </div>
  );
}
