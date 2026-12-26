// Everyone at the table, best first: hero, Health, Armor, tier and streak, and who the viewer fights next. All of it is
// public (`BgRivalView`).

import type { ReactElement } from "react";

import { CATALOG } from "@jackioh/cards";
import type { BgRivalView, BgView } from "@jackioh/run";

import { CardArt } from "../cards/art/CardArt.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";
import { bgContent } from "./content.ts";
import { entryName } from "./face.ts";
import { bgTestid } from "./testids.ts";

/** The hero's portrait: its card's art in an oval. */
export function HeroPortrait({ hero }: { hero: string | undefined }): ReactElement {
  const def = CATALOG[hero === undefined ? "" : (bgContent().heroes[hero]?.def ?? "")];
  return (
    <span className="bg-portrait" aria-hidden="true">
      {def !== undefined && <CardArt defId={def.id} radiant={false} tags={def.tags} type={def.type} shape="oval" name={def.name} />}
    </span>
  );
}

/** A seat's name as the viewer reads it. */
export function seatName(view: BgView, seat: number): string {
  return seat === view.seat ? t("You") : (view.seats[seat]?.name ?? "");
}

/** Best first: those still in by what they have left, then the places taken. */
function ranked(seats: readonly BgRivalView[]): BgRivalView[] {
  const left = (seat: BgRivalView): number => seat.health + seat.armor;
  return [...seats].sort((a, b) => (a.place ?? 0) - (b.place ?? 0) || left(b) - left(a));
}

/** The seat in words, for a reader who cannot see the strip. */
function seatWords(view: BgView, seat: BgRivalView): string[] {
  const hero = seat.hero === undefined ? undefined : bgContent().heroes[seat.hero];
  const words = [seatName(view, seat.seat)];
  if (hero !== undefined) words.push(entryName(hero));
  if (seat.place !== null) return [...words, t("Place {place}", { place: formatNumber(seat.place) })];
  words.push(
    t("{health} Health, {armor} Armor", { health: formatNumber(seat.health), armor: formatNumber(seat.armor) }),
    t("Tier {tier}", { tier: formatNumber(seat.tier) }),
  );
  if (seat.streak > 0) words.push(t("Wins in a row: {streak}", { streak: formatNumber(seat.streak) }));
  if (seat.streak < 0) words.push(t("Losses in a row: {streak}", { streak: formatNumber(-seat.streak) }));
  if (view.next?.seat === seat.seat) words.push(view.next.ghost ? t("You fight a copy of their warband next") : t("You fight them next"));
  return words;
}

export function Standings({ view }: { view: BgView }): ReactElement {
  useLocale();
  return (
    <ol className="bg-standings" data-testid={bgTestid.standings} aria-label={t("Standings")}>
      {ranked(view.seats).map((seat) => {
        const next = view.next?.seat === seat.seat;
        return (
          <li
            key={seat.seat}
            className="bg-standing"
            data-testid={bgTestid.standing(seat.seat)}
            data-self={seat.seat === view.seat ? "true" : undefined}
            data-next={next ? "true" : undefined}
            data-out={seat.place === null ? undefined : "true"}
          >
            <span className="bg-heard">{seatWords(view, seat).join(". ")}</span>
            <HeroPortrait hero={seat.hero} />
            <span className="bg-standing__name" aria-hidden="true">
              {seatName(view, seat.seat)}
            </span>
            {seat.place !== null ? (
              <span className="bg-standing__place" aria-hidden="true">
                {t("Place {place}", { place: formatNumber(seat.place) })}
              </span>
            ) : (
              <>
                <span className="bg-standing__health" aria-hidden="true">
                  {formatNumber(seat.health)}
                  {seat.armor > 0 && <span className="bg-standing__armor">+{formatNumber(seat.armor)}</span>}
                </span>
                <span className="bg-standing__more" aria-hidden="true">
                  <span className="bg-standing__tier">
                    <Icon name="star" size="xs" />
                    {formatNumber(seat.tier)}
                  </span>
                  {seat.streak !== 0 && (
                    <span className="bg-standing__streak" data-losing={seat.streak < 0 ? "true" : undefined}>
                      {seat.streak > 0 ? "▲" : "▼"}
                      {formatNumber(Math.abs(seat.streak))}
                    </span>
                  )}
                </span>
              </>
            )}
            {next && (
              <span className="bg-standing__next">
                <Icon name="swords" size="sm" />
              </span>
            )}
          </li>
        );
      })}
    </ol>
  );
}
