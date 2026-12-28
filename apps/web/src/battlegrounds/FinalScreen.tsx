// The viewer's place: once they are out, with the others still playing, and at the end of the game, when everyone's
// place, hero, last warband and augments are shown (R9261002).

import { useEffect, useRef, type ReactElement, type ReactNode } from "react";

import type { BgFinishCard, BgRivalView, BgView } from "@jackioh/run";

import { CardFace } from "../cards/index.ts";
import { useInspectTrigger } from "../cards/inspect/index.ts";
import { rowGroup } from "../game/placeWords.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { PageTitle } from "../routes/PageTitle.tsx";
import { faceWords } from "./BgCard.tsx";
import { HeroPortrait } from "./HeroPortrait.tsx";
import { Standings, seatName } from "./Standings.tsx";
import { bgContent } from "./content.ts";
import { bgFace, entryName } from "./face.ts";
import { useBattlegrounds } from "./store.ts";
import { bgTestid } from "./testids.ts";

export type FinalScreenProps = {
  /** Absent where there is no other game to start. */
  onAgain?: () => void;
  onLeave?: () => void;
  /** What `onAgain` is called where it is no new game of the same kind. */
  againLabel?: string;
  /** What the game's host says of its end: a rating and its change. */
  result?: ReactNode;
};

function placeWords(view: BgView): string {
  const place = view.seats[view.seat]?.place ?? 1;
  return t("Place {place} of {count}", { place: formatNumber(place), count: formatNumber(view.seats.length) });
}

function Ways({ onAgain, onLeave, againLabel }: FinalScreenProps): ReactElement {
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

function PlacedCard({ card, name }: { card: BgFinishCard; name: string }): ReactElement | null {
  const locale = useLocale();
  const face = bgFace(card, locale);
  const inspect = useInspectTrigger(face === null ? null : { key: name, face }, { touchSheet: true });
  if (face === null) return null;
  return (
    <li>
      <span className="bg-card" role="img" aria-label={faceWords(face)} data-card={card.id} {...inspect.handlers}>
        <span className="bg-card__face" aria-hidden="true">
          <CardFace face={face} defaultLooks />
        </span>
      </span>
      {inspect.overlay}
    </li>
  );
}

function Row({ name, cards, of }: { name: string; cards: readonly BgFinishCard[]; of: string }): ReactElement | null {
  if (cards.length === 0) return null;
  return (
    <ul className="bg-placed__row" aria-label={name}>
      {cards.map((card, index) => (
        <PlacedCard key={index} card={card} name={`${of}-${String(index)}`} />
      ))}
    </ul>
  );
}

function Placed({ view, seat }: { view: BgView; seat: BgRivalView }): ReactElement {
  const { heroes, augments } = bgContent();
  const hero = seat.hero === undefined ? undefined : heroes[seat.hero];
  const { finish } = seat;
  const key = bgTestid.placed(seat.seat);
  const side = seat.seat === view.seat ? "you" : "opponent";
  const picked = (finish?.augments ?? []).flatMap((id) => (augments[id] === undefined ? [] : [t(augments[id].name)]));
  return (
    <li className="bg-placed" data-testid={key} data-self={seat.seat === view.seat ? "true" : undefined}>
      <span className="bg-placed__place">
        <span className="bg-heard">{t("Place {place}", { place: formatNumber(seat.place ?? 1) })}</span>
        <span aria-hidden="true">{formatNumber(seat.place ?? 1)}</span>
      </span>
      <HeroPortrait hero={seat.hero} />
      <div className="bg-placed__who">
        <h2>{seatName(view, seat.seat)}</h2>
        <p>{[...(seat.bot === true ? [t("Bot")] : []), ...(hero === undefined ? [] : [entryName(hero)])].join(" · ")}</p>
      </div>
      <div className="bg-placed__band">
        <Row name={rowGroup(side, "units")} cards={finish?.units ?? []} of={`${key}-units`} />
        <Row name={rowGroup(side, "backrow")} cards={finish?.backrow ?? []} of={`${key}-backrow`} />
        {(finish?.units.length ?? 0) + (finish?.backrow.length ?? 0) === 0 && <p className="bg-placed__none">{t("No warband")}</p>}
      </div>
      {picked.length > 0 && (
        <ul className="bg-placed__augments" aria-label={t("Augments")}>
          {picked.map((name, index) => (
            <li key={index}>{name}</li>
          ))}
        </ul>
      )}
    </li>
  );
}

/** Every place, best first. */
function Places({ result, ...ways }: FinalScreenProps): ReactElement {
  const { view } = useBattlegrounds();
  const list = useRef<HTMLDivElement>(null);
  // The list scrolls inside the screen, so the arrow keys have to reach it.
  useEffect(() => {
    list.current?.focus({ preventScroll: true });
  }, []);
  const seats = [...view.seats].sort((a, b) => (a.place ?? 0) - (b.place ?? 0));
  return (
    <div className="bg-final" data-testid={bgTestid.place}>
      <header className="bg-final__head">
        <PageTitle>{placeWords(view)}</PageTitle>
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
  return (
    <div className="bg-between" data-testid={bgTestid.place}>
      <Standings view={view} />
      <div className="bg-between__card">
        <HeroPortrait hero={view.seats[view.seat]?.hero} />
        <PageTitle>{placeWords(view)}</PageTitle>
        <p>{t("You're out. Stay to watch the standings, or leave.")}</p>
        {props.result}
        <Ways {...props} />
      </div>
    </div>
  );
}
