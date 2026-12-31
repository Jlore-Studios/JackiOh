// Everyone at the table, best first: a portrait, the Health left as a bar, and the tavern tier, the one the viewer fights
// next standing out. The rest is a hover, a hold or a tap away. All of it is public (`BgRivalView`).

import { useContext, type CSSProperties, type ReactElement } from "react";

import type { BgResult, BgRivalView, BgView } from "@jackioh/run";

import { readerComma } from "../cards/chinese.ts";
import { TierStar } from "./TierStar.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";
import { PowerBadge, powerWords } from "./bgIcons.tsx";
import { HeroPortrait } from "./HeroPortrait.tsx";
import { bgConstants, bgContent } from "./content.ts";
import { entryName, tribeWord } from "./face.ts";
import { SpectatorContext } from "./store.ts";
import { readHealth, seatState } from "./heroState.ts";
import { useNote } from "./shop/Note.tsx";
import { bgTestid } from "./testids.ts";
import "./standings.css";

/** A seat's name as the viewer reads it, whose own seat is the view's unless they watch it (`SpectatorContext`). */
export function seatName(view: BgView, seat: number, viewer: number | null): string {
  return seat === (viewer ?? view.seat) ? t("You") : (view.seats[seat]?.name ?? "");
}

/** Best first: those still in by what they have left, then the places taken. */
function ranked(seats: readonly BgRivalView[]): BgRivalView[] {
  const left = (seat: BgRivalView): number => seat.health + seat.armor;
  return [...seats].sort((a, b) => (a.place ?? 0) - (b.place ?? 0) || left(b) - left(a));
}

/** The newest round anyone has a result of, or null in a combat, whose own results are still to come. */
function lastRound(view: BgView): number | null {
  if (view.phase === "combat") return null;
  const rounds = view.seats.flatMap((seat) => seat.results.map((result) => result.round));
  return rounds.length === 0 ? null : Math.max(...rounds);
}

function resultWords({ outcome, damage }: BgResult): string {
  if (outcome === "won") return t("Won the last fight");
  return outcome === "lost" ? t("Lost the last fight and took {damage} damage", { damage: formatNumber(damage) }) : t("Tied the last fight");
}

/** The seat in words, whom it is and then a line for each thing to know of it. */
function seatWords(view: BgView, seat: BgRivalView, last: BgResult | undefined, viewer: number | null): { who: string[]; lines: string[] } {
  const hero = seat.hero === undefined ? undefined : bgContent().heroes[seat.hero];
  const who = [seatName(view, seat.seat, viewer)];
  if (seat.bot === true) who.push(t("Bot"));
  if (hero !== undefined) who.push(entryName(hero));
  const lines = last === undefined ? [] : [resultWords(last)];
  if (seat.place !== null) return { who, lines: [...lines, t("Place {place}", { place: formatNumber(seat.place) })] };
  lines.push(
    t("{health} Health, {armor} Armor", { health: readHealth(seat.health), armor: formatNumber(seat.armor) }),
    t("Tier {tier}", { tier: formatNumber(seat.tier) }),
  );
  if (seat.streak > 0) lines.push(t("Wins in a row: {streak}", { streak: formatNumber(seat.streak) }));
  if (seat.streak < 0) lines.push(t("Losses in a row: {streak}", { streak: formatNumber(-seat.streak) }));
  if (view.next?.seat === seat.seat && viewer !== null) {
    lines.push(t("{name} fights them next", { name: seatName(view, view.seat, viewer) }));
  } else if (view.next?.seat === seat.seat) lines.push(view.next.ghost ? t("You fight a copy of their warband next") : t("You fight them next"));
  return { who, lines };
}

/** The share of a full bar, in percent; what a hero gained past its first Health fills no more than the bar. */
const share = (amount: number): string => `${String(Math.min(100, Math.max(0, (amount / bgConstants().heroHealth) * 100)))}%`;

/** The seat's fight of the round just over: nothing while a combat has results still to come. */
export function lastOf(view: BgView, seat: BgRivalView): BgResult | undefined {
  const round = lastRound(view);
  return seat.results.findLast((result) => result.round === round);
}

function Seat({ view, seat, last }: { view: BgView; seat: BgRivalView; last: BgResult | undefined }): ReactElement {
  const { ref, handlers, read, draw } = useNote<HTMLButtonElement>({ beside: true });
  const next = view.next?.seat === seat.seat;
  const { who, lines } = seatWords(view, seat, last, useContext(SpectatorContext));
  // Past starting Health the fill stays full, and a cap marks the bar over-full (#10558).
  const over = seat.health > bgConstants().heroHealth;
  const hero = seat.hero === undefined ? undefined : bgContent().heroes[seat.hero];
  const words = [...who, ...lines].join(". ");
  return (
    <li
      className="bg-standing"
      data-testid={bgTestid.standing(seat.seat)}
      data-self={seat.seat === view.seat ? "true" : undefined}
      data-next={next ? "true" : undefined}
      data-out={seat.place === null ? undefined : "true"}
    >
      <button type="button" className="button-secondary bg-standing__press" ref={ref} {...handlers} onClick={read}>
        <span className="bg-heard">{words}</span>
        {/* The one to prepare for; the others' powers would drown the list. */}
        {next && hero !== undefined && <span className="bg-heard">{`. ${powerWords(hero.id)}. ${t(hero.power.text)}`}</span>}
        <span className="bg-standing__face" aria-hidden="true">
          <HeroPortrait hero={seat.hero} state={seatState(seat, last)} />
          {seat.place === null && <TierStar tier={seat.tier} className="bg-standing__tier" />}
          {seat.place === null && seat.armor > 0 && <span className="bg-standing__shield">{formatNumber(seat.armor)}</span>}
          {next && (
            <span className="bg-standing__next">
              <Icon name="swords" size="sm" />
            </span>
          )}
        </span>
        {seat.place === null ? (
          <span
            className="bg-standing__bar"
            aria-hidden="true"
            data-over={over ? "true" : undefined}
            style={{ "--health": share(seat.health), "--armor": share(seat.armor) } as CSSProperties}
          >
            <span className="bg-standing__fill" />
            {seat.armor > 0 && <span className="bg-standing__armor" />}
            {over && <span className="bg-standing__over" />}
            <span className="bg-standing__health">
              {readHealth(seat.health)}
              {seat.armor > 0 && <span className="bg-standing__plus">+{formatNumber(seat.armor)}</span>}
            </span>
          </span>
        ) : (
          <span className="bg-standing__place" aria-hidden="true">
            {t("Place {place}", { place: formatNumber(seat.place) })}
          </span>
        )}
      </button>
      {draw(
        <>
          <strong>{who.join(readerComma())}</strong>
          {seat.tribe != null && seat.place === null && <span className="bg-note__dim">{t("Fields most: {tribe}", { tribe: tribeWord(seat.tribe) })}</span>}
          {lines.map((line) => (
            <span key={line} className="bg-note__line">
              {line}
            </span>
          ))}
          {hero !== undefined && (
            <span className="bg-note__power" data-testid={bgTestid.powerIcon(hero.id)}>
              <PowerBadge icon={hero.power.icon} price={hero.power.price} state={hero.power.price === undefined ? "passive" : "usable"} />
              <span>
                <strong>{t(hero.power.name)}</strong>
                <span className="bg-note__line">{t(hero.power.text)}</span>
              </span>
            </span>
          )}
        </>,
      )}
    </li>
  );
}

export function Standings({ view }: { view: BgView }): ReactElement {
  useLocale();
  return (
    <ol className="bg-standings" data-testid={bgTestid.standings} aria-label={t("Standings")}>
      {ranked(view.seats).map((seat) => (
        <Seat key={seat.seat} view={view} seat={seat} last={lastOf(view, seat)} />
      ))}
    </ol>
  );
}
