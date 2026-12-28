// The shop: the tavern on the enemy's side, the viewer's lanes and backrow, the hand, and what gold buys. Everything
// is dragged or tapped, and both ask through `moves.ts`; the crate answers, a refusal in words.

import { useEffect, useState, type ReactElement } from "react";

import type { BgAction, BgCardView, BgView } from "@jackioh/run";

import { readerComma } from "../cards/chinese.ts";
import LockIcon from "../game/LockIcon.tsx";
import { ZoneFrame } from "../game/ZoneFrame.tsx";
import { handPlace, zonePlace } from "../game/placeWords.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { PageTitle } from "../routes/PageTitle.tsx";
import { AugmentPick } from "./AugmentPick.tsx";
import { BgCard, InspectCardButton } from "./BgCard.tsx";
import BgDrag from "./BgDrag.tsx";
import { FindPick } from "./FindPick.tsx";
import { AugmentIcon, HeroPowerIcon, ownPowerShowing } from "./bgIcons.tsx";
import { powerPrice } from "./HeroPick.tsx";
import { HeroPortrait } from "./HeroPortrait.tsx";
import { OwnHero } from "./OwnHero.tsx";
import { ShopAlarm } from "./ShopAlarm.tsx";
import { ShopClock } from "./ShopClock.tsx";
import { Standings } from "./Standings.tsx";
import { WayOut } from "./WayOut.tsx";
import { FUSED_SHOWN_MS } from "./config.ts";
import { bgConstants, bgContent, bgEntry } from "./content.ts";
import { bgFace, entryName, isStarshipPiece } from "./face.ts";
import {
  aimedAction,
  castMove,
  fusedInto,
  isOpenTo,
  placeOf,
  placesOnto,
  planMove,
  powerMove,
  sourceOf,
  type BgAim,
  type BgMove,
  type BgPlace,
  type BgRow,
  type BgSource,
} from "./moves.ts";
import { useBattlegrounds, type BgRefusal } from "./store.ts";
import { bgTestid } from "./testids.ts";
import "../game/board.css";

/** What a drag calls the hero power. */
const POWER = "power";

/** A selected card, by where it was: once it has moved, nothing is selected. */
type Chosen = { uid: number; on: BgSource["on"] };

/** An aim is dropped with its round, its card, or the lane it was for. */
type Aiming = { aim: BgAim; round: number; powerUses: number };

/** The tier that opens a backrow slot. */
function slotTier(lane: number): number {
  return bgConstants().backrowSlots.findIndex((slots) => slots >= lane) + 1;
}

/** `data-bg-drop`'s words back into a place: a row and its lane, the side they are on, or the tavern or hand and the card under the pointer, if any. */
function dropPlace(where: string): BgPlace {
  const [on, number] = where.split("-");
  if (on === "units" || on === "backrow") return { on, lane: Number(number) };
  if (on !== "tavern" && on !== "hand") return { on: "side" };
  return { on, ...(number === undefined ? {} : { uid: Number(number) }) };
}

function stillAims(view: BgView, aiming: Aiming | null): BgAim | null {
  if (aiming === null || aiming.round !== view.round) return null;
  const { aim } = aiming;
  if (aim.on === "power") return aiming.powerUses === view.own.powerUses && view.own.powerRefusal === undefined ? aim : null;
  const held = view.own.hand.some((card) => card.uid === aim.uid);
  return held && (aim.lane === undefined || view.own.board[aim.lane - 1] === null) ? aim : null;
}

/** The cards `aim` may choose, wherever they are. */
function targetsOf(view: BgView, aim: BgAim): readonly number[] {
  if (aim.on === "power") return view.own.powerTargets ?? [];
  return view.own.hand.find((card) => card.uid === aim.uid)?.targets ?? [];
}

/** The Units a card chosen in hand goes onto: a spell's targets, or those an Equip card may join (R9252000). */
function joinedBy(card: BgCardView): readonly number[] {
  return (bgEntry(card.id ?? "")?.kind === "spell" ? card.targets : card.hosts) ?? [];
}

function cardName(card: BgCardView): string {
  return bgFace(card)?.name ?? t("Trap");
}

/** What opens the next combat (R9254000), by its entry ids. */
export function spellNames(ids: readonly string[]): string {
  const entries = ids.map((id) => bgEntry(id)?.entry).filter((entry) => entry !== undefined);
  return entries.map(entryName).join(readerComma());
}

/** Whether the viewer's hero starts each combat with a Starship, which needs no more pieces (R9264002). */
function startsWithShip(view: BgView): boolean {
  const hero = view.seats[view.seat]?.hero;
  const passives = hero === undefined ? undefined : bgContent().heroes[hero]?.power.passives;
  return passives?.some(({ type }) => type === "starship") === true;
}

/** The one line that says what a press does now. */
function hintOf(view: BgView, source: BgSource | null, aim: BgAim | null): string {
  const { shop, opening } = view.own;
  if (aim !== null) {
    const inShop = targetsOf(view, aim).some((uid) => shop.units.some((card) => card.uid === uid));
    return inShop ? t("Choose a Unit in the shop.") : t("Choose a Unit.");
  }
  if (source === null || source.on === "power") {
    if (opening !== undefined) return t("Your next combat starts with {names}.", { names: spellNames(opening) });
    const pieces = view.own.board.filter((card) => card !== null && isStarshipPiece(card)).length;
    if (!shop.closed && pieces > 0 && !startsWithShip(view)) {
      return t("Starship Pieces on your board: {count}. Your Starship needs {least} to launch.", {
        count: formatNumber(pieces),
        least: formatNumber(bgConstants().starshipPieces),
      });
    }
    return shop.closed ? t("The tavern is closed this round.") : t("Drag a card, or tap it to see what you can do.");
  }
  const name = cardName(source.card);
  if (source.on === "shop") return name;
  if (source.on !== "hand") return t("{name}: tap another lane to move it.", { name });
  const kind = source.card.id === undefined ? undefined : bgEntry(source.card.id)?.kind;
  if (kind === "spell") return name;
  if ((source.card.hosts?.length ?? 0) > 0) return t("{name}: tap a lane to play it, or a Unit to Equip it to.", { name });
  return kind === "unit" ? t("{name}: tap a lane to play it.", { name }) : t("{name}: tap a backrow lane to set it.", { name });
}

export function ShopScreen(): ReactElement {
  useLocale();
  const { view, act, deadline, refusal } = useBattlegrounds();
  const { own } = view;
  const [chosen, setChosen] = useState<Chosen | null>(null);
  const [aiming, setAiming] = useState<Aiming | null>(null);
  const [heroOpen, setHeroOpen] = useState(false);
  /** The refusal already read: choosing anything else puts it away. */
  const [heard, setHeard] = useState<BgRefusal | null>(null);
  /** The find the viewer stepped away from, by its first option. */
  const [waiting, setWaiting] = useState<number | null>(null);
  const [seen, setSeen] = useState(view);
  const [fused, setFused] = useState<readonly BgCardView[]>([]);

  // R9260002: plain copies leave and a Radiant one comes, seen by the two views, whatever made it happen.
  if (seen !== view) {
    setSeen(view);
    const made = fusedInto(seen, view);
    if (made.length > 0) setFused(made);
  }
  useEffect(() => {
    if (fused.length === 0) return undefined;
    const timer = setTimeout(() => {
      setFused([]);
    }, FUSED_SHOWN_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [fused]);

  const aim = stillAims(view, aiming);
  const found = chosen === null || aim !== null ? null : sourceOf(view, chosen.uid);
  const source = found !== null && found.on === chosen?.on ? found : null;
  const targets = aim !== null ? targetsOf(view, aim) : source?.on === "hand" ? joinedBy(source.card) : [];
  const me = view.seats[view.seat];
  const hero = me?.hero === undefined ? undefined : bgContent().heroes[me.hero];
  const showing = hero === undefined ? undefined : ownPowerShowing(view);
  const [find] = own.finds;
  const findKey = find?.options[0]?.uid ?? null;

  function put(): void {
    setChosen(null);
    setAiming(null);
    setHeard(refusal);
  }
  function send(action: BgAction): void {
    setAiming(null);
    act(action);
  }
  function make(move: BgMove | null): void {
    if (move === null) return;
    if (move.do === "act") {
      send(move.action);
      return;
    }
    put();
    setAiming({ aim: move.aim, round: view.round, powerUses: own.powerUses });
  }
  function choose(next: BgSource): void {
    if (next.on === "power") return;
    const again = source !== null && source.on !== "power" && source.card.uid === next.card.uid;
    put();
    if (!again) setChosen({ uid: next.card.uid, on: next.on });
  }

  /** A press on a card: the target being chosen, the place the chosen one goes, or the next one chosen. */
  function press(card: BgCardView): void {
    const on = sourceOf(view, card.uid);
    if (on === null || on.on === "power") return;
    if (aim !== null && (on.on === "units" || targets.includes(card.uid))) {
      send(aimedAction(view, aim, card.uid));
      return;
    }
    if (source !== null && placesOnto(source, on)) {
      make(planMove(view, source, placeOf(on)));
      return;
    }
    choose(on);
  }

  function drop(what: string, where: string): void {
    const carried: BgSource | null = what === POWER ? { on: "power" } : sourceOf(view, Number(what));
    if (carried !== null) make(planMove(view, carried, dropPlace(where)));
  }

  function row(on: BgRow, cards: readonly (BgCardView | null)[]): ReactElement {
    return (
      <div className="bg-row" data-area={on} data-bg-drop="side">
        {cards.map((card, index) => {
          const lane = index + 1;
          const locked = on === "backrow" && lane > own.slots;
          const place = zonePlace("you", on, lane);
          const tier = locked ? t("Tier {tier}", { tier: formatNumber(slotTier(lane)) }) : "";
          return (
            <div key={lane} className="bg-place" data-bg-drop={`${on}-${String(lane)}`}>
              <ZoneFrame
                testId={bgTestid.zone(on, lane)}
                side="you"
                row={on}
                lane={lane}
                label={locked ? t("{place}, opens at {tier}", { place, tier }) : place}
                locked={locked}
                legal={source !== null && isOpenTo(view, source, { on, lane })}
                pickable={source !== null && card === null}
                occupied={card !== null}
                onPick={() => {
                  if (source !== null) make(planMove(view, source, { on, lane }));
                }}
              >
                {locked && (
                  <>
                    <LockIcon />
                    <span className="bg-lock-note" aria-hidden="true">
                      {tier}
                    </span>
                  </>
                )}
                {card !== null && (
                  <BgCard
                    card={card}
                    selected={source?.on === on && source.card.uid === card.uid}
                    legal={targets.includes(card.uid)}
                    onPick={() => {
                      press(card);
                    }}
                  />
                )}
              </ZoneFrame>
            </div>
          );
        })}
      </div>
    );
  }

  const offered = [...own.shop.units, own.shop.spell, own.shop.backrow].filter((card) => card !== null);
  const [justFused] = fused;
  const refused = refusal !== null && refusal !== heard ? refusal : null;
  const message =
    refused !== null
      ? t(refused.text)
      : justFused !== undefined && aim === null
        ? t("Your copies became a Radiant {name}.", { name: cardName(justFused) })
        : hintOf(view, source, aim);
  const carried = source === null || source.on === "power" ? null : source;

  return (
    <div className="bg-shop" data-testid={bgTestid.shop} data-frozen={own.shop.frozen ? "true" : undefined}>
      <Standings view={view} />
      <header className="bg-head">
        <PageTitle>{t("Round {round}", { round: formatNumber(view.round) })}</PageTitle>
        <ShopClock deadline={deadline} />
        {/* Keyed: a view missed while the socket was down can go from one shop to the next, which warns afresh. */}
        <ShopAlarm key={view.round} deadline={deadline} />
        <span className="bg-gold" data-testid={bgTestid.gold}>
          {t("{amount} gold", { amount: formatNumber(own.gold) })}
        </span>
        <span className="bg-tier" data-testid={bgTestid.tier}>
          {t("Tier {tier}", { tier: formatNumber(me?.tier ?? 1) })}
        </span>
        <button
          type="button"
          className="button-primary"
          data-testid={bgTestid.ready}
          disabled={own.ready}
          onClick={() => {
            send({ type: "ready", round: view.round, phase: view.phase });
          }}
        >
          {own.ready ? t("Waiting") : t("Ready")}
        </button>
        <WayOut />
      </header>

      <section className="bg-tavern" aria-label={t("Tavern")} data-testid={bgTestid.tavern} data-bg-drop="tavern">
        {offered.map((card) => (
          <div key={card.uid} className="bg-cell" data-bg-drop={`tavern-${String(card.uid)}`}>
            <BgCard
              card={card}
              sold
              selected={carried?.on === "shop" && carried.card.uid === card.uid}
              legal={targets.includes(card.uid)}
              onPick={() => {
                press(card);
              }}
            />
          </div>
        ))}
        {offered.length === 0 && <p className="bg-empty">{own.shop.closed ? t("The tavern is closed this round.") : t("You bought everything here.")}</p>}
      </section>

      <div className="bg-actions">
        <button
          type="button"
          className="button-secondary"
          data-testid={bgTestid.refresh}
          onClick={() => {
            send({ type: "refresh", round: view.round });
          }}
        >
          <span>{t("Refresh")}</span> <small>{t("{amount} gold", { amount: formatNumber(own.shop.refreshPrice) })}</small>
        </button>
        <button
          type="button"
          className="button-secondary button-toggle"
          data-testid={bgTestid.freeze}
          aria-pressed={own.shop.frozen}
          onClick={() => {
            send({ type: "freeze", on: !own.shop.frozen });
          }}
        >
          <span>{t("Freeze")}</span> <small>{t("Keep for next round")}</small>
        </button>
        <button
          type="button"
          className="button-secondary"
          data-testid={bgTestid.tierUp}
          disabled={own.shop.tierUpPrice === undefined}
          onClick={() => {
            send({ type: "tierUp", tier: (me?.tier ?? 1) + 1 });
          }}
        >
          <span>{own.shop.tierUpPrice === undefined ? t("Top tier") : t("To tier {tier}", { tier: formatNumber((me?.tier ?? 1) + 1) })}</span>{" "}
          <small>{own.shop.tierUpPrice === undefined ? "" : t("{amount} gold", { amount: formatNumber(own.shop.tierUpPrice) })}</small>
        </button>
        {hero !== undefined && me?.hero !== undefined && (
          <HeroPowerIcon
            hero={me.hero}
            size="sm"
            showing={showing ?? undefined}
            onUse={() => {
              make(powerMove(view));
            }}
            drag={own.powerTargets !== undefined && own.powerRefusal === undefined ? POWER : undefined}
            spent={own.powerRefusal !== undefined}
            testId={bgTestid.power}
          >
            <span>{t(hero.power.name)}</span>{" "}
            <small>{powerPrice(hero)}</small>
            {showing?.usesLeft !== null && showing?.usesLeft !== undefined && (
              <small>{t("{count} left", { count: formatNumber(showing.usesLeft) })}</small>
            )}
            {(showing?.roundsLeft ?? 0) > 0 && (
              <small>
                {showing?.roundsLeft === 1 ? t("Next round") : t("Round {round}", { round: formatNumber(own.powerRound) })}
              </small>
            )}
          </HeroPowerIcon>
        )}
        <button
          type="button"
          className="button-secondary bg-own"
          data-testid={bgTestid.heroInfo}
          onClick={() => {
            setHeroOpen(true);
          }}
        >
          <HeroPortrait hero={me?.hero} />
          <span>{t("Your hero")}</span>{" "}
          <small>{t("Augments: {count}", { count: formatNumber(own.augments.length) })}</small>
        </button>
        {own.augments.length > 0 && (
          <span className="bg-held" data-testid={bgTestid.heldAugments} role="list" aria-label={t("Augments")}>
            {own.augments.map((id, index) => (
              <span key={`${id}-${String(index)}`} role="listitem">
                <AugmentIcon id={id} size="sm" />
              </span>
            ))}
          </span>
        )}
      </div>

      {row("units", own.board)}
      {row("backrow", own.backrow)}

      <ul className="bg-hand" aria-label={handPlace("you")} data-testid={bgTestid.hand} data-bg-drop="hand" data-bg-scrolls="">
        {own.hand.map((card) => (
          <li key={card.uid} data-bg-drop={`hand-${String(card.uid)}`}>
            <BgCard
              card={card}
              selected={carried?.on === "hand" && carried.card.uid === card.uid}
              legal={targets.includes(card.uid)}
              fused={fused.some((made) => made.uid === card.uid)}
              onPick={() => {
                press(card);
              }}
            />
          </li>
        ))}
        {own.hand.length === 0 && <li className="bg-empty">{t("Your hand is empty.")}</li>}
      </ul>

      <div className="bg-bar">
        <p className="bg-hint" role="status" data-testid={refused === null ? bgTestid.hint : bgTestid.refusal} data-refused={refused === null ? undefined : "true"}>
          {/* A new node each time, so the same refusal twice is read twice. */}
          <span key={refused?.count ?? 0}>{message}</span>
        </p>
        {carried?.on === "shop" && (
          <button
            type="button"
            className="button-primary"
            data-testid={bgTestid.buy}
            onClick={() => {
              send({ type: "buy", uid: carried.card.uid });
            }}
          >
            {t("Buy ({price})", { price: formatNumber(carried.card.gold) })}
          </button>
        )}
        {carried?.on === "hand" && bgEntry(carried.card.id ?? "")?.kind === "spell" && (
          <button
            type="button"
            className="button-primary"
            data-testid={bgTestid.cast}
            onClick={() => {
              make(castMove(carried.card));
            }}
          >
            {t("Cast")}
          </button>
        )}
        {carried !== null && carried.on !== "shop" && bgEntry(carried.card.id ?? "")?.kind === "unit" && (
          <button
            type="button"
            className="button-secondary"
            data-testid={bgTestid.sell}
            onClick={() => {
              send({ type: "sell", uid: carried.card.uid });
            }}
          >
            {t("Sell ({price})", { price: formatNumber(carried.card.gold) })}
          </button>
        )}
        {carried !== null && <InspectCardButton key={carried.card.uid} card={carried.card} />}
        {aim !== null && (
          <button type="button" className="button-secondary" data-testid={bgTestid.cancel} onClick={put}>
            {t("Cancel")}
          </button>
        )}
        {find !== undefined && waiting === findKey && (
          <button
            type="button"
            className="button-primary"
            data-testid={bgTestid.findOpen}
            onClick={() => {
              setWaiting(null);
            }}
          >
            {t("Pick a card")}
          </button>
        )}
      </div>

      <BgDrag onDrop={drop} nameOf={(what) => (what === POWER ? t(hero?.power.name ?? "") : heldName(view, Number(what)))} />
      {heroOpen && hero !== undefined && (
        <OwnHero
          hero={hero}
          name={entryName(hero)}
          onClose={() => {
            setHeroOpen(false);
          }}
        />
      )}
      {own.offer !== null ? (
        <AugmentPick offer={own.offer} />
      ) : (
        find !== undefined &&
        waiting !== findKey && (
          <FindPick
            key={findKey}
            finds={own.finds}
            onClose={() => {
              setWaiting(findKey);
              setHeard(refusal);
            }}
          />
        )
      )}
    </div>
  );
}

function heldName(view: BgView, uid: number): string {
  const source = sourceOf(view, uid);
  return source === null || source.on === "power" ? "" : cardName(source.card);
}
