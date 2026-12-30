// The table's motion: it looks at where the cards stand just before the view's change is drawn, and plays what happened
// (`events.ts`) from there to where they stand after it. The table itself is right at once: what moves is a copy drawn
// over it that takes no press. Nothing moves under Reduce Motion or on a hidden page.

import { Component, createRef, type ReactElement, type ReactNode } from "react";

import type { BgCardView, BgView } from "@jackioh/run";

import { getFxSettings } from "../../fx/settings.ts";
import { scaleForSpeed } from "../../game/animations.ts";
import { SHOP_MOTION_MS } from "../config.ts";
import { EASE, afterwards, animate, canMove, middle, onto } from "../moving.ts";
import { bgTestid } from "../testids.ts";
import { offeredIn, shopEvents, tellShopEvents, type ShopEvent } from "./events.ts";
import "./motion.css";

type Area = "tavern" | "field" | "hand";
/** A card as it stood; `ghost` is its picture, kept for one that is about to leave the table. */
type Stood = { rect: DOMRect; area: Area; ghost: HTMLElement | null };
type Before = { cards: Map<number, Stood>; seat: DOMRect | null };

/** Less than this and a card has not moved. */
const STILL_PX = 2;
/** The Radiant copy's height as it shows itself, in the window's. */
const SHOWN_HEIGHT = 0.52;
/** A card's width in its height. */
const CARD_RATIO = 5 / 7;

const ms = (wanted: number): number => scaleForSpeed(wanted, getFxSettings().speed);

function areaOf(card: Element): Area {
  if (card.closest(".bg-tavern") !== null) return "tavern";
  return card.closest(".bg-hand") === null ? "field" : "hand";
}

/** The card's face alone, with nothing in it a test, a reader or a press could take for the card. */
function copyOf(card: HTMLElement): HTMLElement {
  const copy = card.cloneNode(true) as HTMLElement;
  for (const node of copy.querySelectorAll(".bg-card__press, .bg-kept")) node.remove();
  // #10444: the phone portrait badge's "+n" is a live button on the card; its flight copy draws
  // inside the `aria-hidden` stage, which must hold no button (axe `aria-hidden-focus`). Keep the
  // count as the face's plain mark, as the ghost does (`TableBadges foldOpens={false}`).
  for (const node of copy.querySelectorAll("button.cf-kw-more")) {
    const mark = document.createElement("span");
    mark.className = node.className;
    mark.textContent = node.textContent;
    const words = node.getAttribute("aria-label") ?? node.getAttribute("title");
    if (words !== null) {
      mark.setAttribute("role", "img");
      mark.setAttribute("aria-label", words);
      mark.setAttribute("title", words);
    }
    node.replaceWith(mark);
  }
  for (const node of [copy, ...copy.querySelectorAll<HTMLElement>("[data-testid]")]) node.removeAttribute("data-testid");
  for (const name of ["data-uid", "data-bg-drag", "data-legal", "data-selected", "data-completes", "data-fused"]) copy.removeAttribute(name);
  return copy;
}

const cardsIn = (root: HTMLElement): HTMLElement[] => [...root.querySelectorAll<HTMLElement>(".bg-card[data-uid]")];
const seatOf = (root: HTMLElement): HTMLElement | null => root.querySelector<HTMLElement>(".bg-seat");
const uidOf = (card: HTMLElement): number => Number(card.dataset["uid"]);

function uidsOf(view: BgView): Set<number> {
  const { shop, hand, board, backrow } = view.own;
  const cards = [...offeredIn(shop), ...hand, ...board, ...backrow].filter((card) => card !== null);
  return new Set(cards.map((card) => card.uid));
}

class Stage {
  constructor(
    private readonly root: HTMLElement,
    private readonly stage: HTMLElement,
  ) {}

  /** `what` drawn over the table at `rect` until its frames are through. */
  show(what: Element, rect: DOMRect, frames: Keyframe[], timing: KeyframeAnimationOptions): void {
    const holder = document.createElement("div");
    holder.className = "bg-flight";
    Object.assign(holder.style, { left: `${String(rect.left)}px`, top: `${String(rect.top)}px`, width: `${String(rect.width)}px`, height: `${String(rect.height)}px` });
    holder.append(what);
    this.stage.append(holder);
    afterwards(() => {
      holder.remove();
    }, animate(holder, frames, { fill: "both", ...timing }));
  }

  /** The card stands where it is, unseen, while its copy is on the way to it. */
  unseen(card: HTMLElement, duration: number): void {
    animate(card, [{ opacity: 0 }, { opacity: 0 }], { duration });
  }

  carry(card: HTMLElement, from: DOMRect, wait = 0): void {
    const to = card.getBoundingClientRect();
    const duration = ms(SHOP_MOTION_MS.carry);
    this.unseen(card, duration + wait);
    this.show(copyOf(card), to, [{ transform: onto(from, to) }, { transform: "none" }], { duration, delay: wait, easing: EASE.out });
  }

  /** Within one row a card slides itself: the hand's own edge cuts it as it cuts the others. */
  slide(card: HTMLElement, from: DOMRect): void {
    const to = card.getBoundingClientRect();
    if (Math.hypot(to.left - from.left, to.top - from.top) <= STILL_PX) return;
    animate(card, [{ transform: onto(from, to) }, { transform: "none" }], { duration: ms(SHOP_MOTION_MS.carry), easing: EASE.out });
  }

  deal(cards: readonly HTMLElement[], wait = 0): void {
    cards.forEach((card, index) => {
      animate(
        card,
        [
          { opacity: 0, transform: "translateY(-45%) scale(0.86) rotate(-3deg)" },
          { opacity: 1, transform: "none" },
        ],
        { duration: ms(SHOP_MOTION_MS.deal), delay: ms(wait + index * SHOP_MOTION_MS.dealStep), easing: EASE.out, fill: "backwards" },
      );
    });
  }

  clear(ghost: HTMLElement, rect: DOMRect): void {
    this.show(ghost, rect, [{ opacity: 1 }, { opacity: 0, transform: "translateY(-30%) scale(0.9)" }], { duration: ms(SHOP_MOTION_MS.clear), easing: EASE.in });
  }

  sell(ghost: HTMLElement, rect: DOMRect, gold: number): void {
    const keeper = this.root.querySelector(".bg-keeper")?.getBoundingClientRect();
    const purse = this.root.querySelector(".bg-gold")?.getBoundingClientRect();
    if (keeper === undefined || purse === undefined) return;
    const [from, to] = [middle(rect), middle(keeper)];
    const duration = ms(SHOP_MOTION_MS.sell);
    this.show(
      ghost,
      rect,
      [{ opacity: 1 }, { opacity: 0.9, offset: 0.7 }, { opacity: 0, transform: `translate(${String(to.x - from.x)}px, ${String(to.y - from.y)}px) scale(0.25)` }],
      { duration, easing: EASE.in },
    );
    const coin = this.root.querySelector(".bg-gold .bg-coin");
    if (coin === null || gold <= 0) return;
    const size = Math.max(coin.getBoundingClientRect().height, 1);
    const end = middle(purse);
    for (let index = 0; index < gold; index++) {
      const at = new DOMRect(end.x - size / 2, end.y - size / 2, size, size);
      this.show(
        coin.cloneNode(true) as Element,
        at,
        [
          { opacity: 0, transform: `translate(${String(to.x - end.x)}px, ${String(to.y - end.y)}px) scale(1.6)` },
          { opacity: 1, transform: `translate(${String((to.x - end.x) * 0.9)}px, ${String((to.y - end.y) * 0.9)}px) scale(1.6)`, offset: 0.15 },
          { opacity: 1, transform: "none" },
        ],
        { duration: ms(SHOP_MOTION_MS.coin), delay: duration * 0.7 + ms(index * SHOP_MOTION_MS.dealStep), easing: EASE.in },
      );
    }
  }

  /** Into the Unit that ate it. */
  eat(ghost: HTMLElement, rect: DOMRect, eater: HTMLElement): void {
    const [from, to] = [middle(rect), middle(eater.getBoundingClientRect())];
    const duration = ms(SHOP_MOTION_MS.carry);
    const there = `translate(${String(to.x - from.x)}px, ${String(to.y - from.y)}px)`;
    this.show(ghost, rect, [{ transform: "none" }, { opacity: 1, transform: `${there} scale(0.7)`, offset: 0.8 }, { opacity: 0, transform: `${there} scale(0.2)` }], { duration, easing: EASE.in });
    animate(eater, [{ transform: "none" }, { transform: "scale(1.12)", offset: 0.4 }, { transform: "none" }], { duration, delay: duration * 0.8, easing: EASE.out });
  }

  cast(ghost: HTMLElement, rect: DOMRect): void {
    ghost.dataset["cast"] = "true";
    this.show(
      ghost,
      rect,
      [{ opacity: 1 }, { opacity: 1, transform: "translateY(-55%) scale(1.15)", offset: 0.55 }, { opacity: 0, transform: "translateY(-70%) scale(1.35)" }],
      { duration: ms(SHOP_MOTION_MS.cast), easing: EASE.out },
    );
  }

  star(): void {
    const newest = this.root.querySelector(".bg-keeper .bg-star[data-newest]");
    if (newest !== null) {
      animate(newest, [{ opacity: 0, transform: "scale(4) rotate(-140deg)" }, { opacity: 1, transform: "scale(0.8)", offset: 0.6 }, { transform: "none" }], {
        duration: ms(SHOP_MOTION_MS.star),
        easing: EASE.out,
      });
    }
    const keeper = this.root.querySelector(".bg-keeper")?.getBoundingClientRect();
    if (keeper === undefined) return;
    this.burst(new DOMRect(keeper.left + keeper.width / 2 - keeper.height, keeper.top - keeper.height / 2, keeper.height * 2, keeper.height * 2), SHOP_MOTION_MS.star, 0);
  }

  burst(rect: DOMRect, duration: number, delay: number): void {
    const rays = document.createElement("div");
    rays.className = "bg-rays";
    rays.append(raysPicture());
    this.show(
      rays,
      rect,
      [{ opacity: 0, transform: "scale(0.3)" }, { opacity: 1, transform: "scale(1) rotate(12deg)", offset: 0.35 }, { opacity: 0, transform: "scale(1.5) rotate(34deg)" }],
      { duration: ms(duration), delay: ms(delay), easing: "linear" },
    );
  }

  /** The biggest moment of the shop: the copies fly together, the Radiant card shows itself large, and goes to the hand. */
  triple(made: HTMLElement, copies: readonly Stood[]): void {
    const height = Math.min(window.innerHeight * SHOWN_HEIGHT, (window.innerWidth * SHOWN_HEIGHT) / CARD_RATIO);
    const at = middle(this.root.getBoundingClientRect());
    const shown = new DOMRect(at.x - (height * CARD_RATIO) / 2, at.y - height / 2, height * CARD_RATIO, height);
    const { gather, shine, land } = SHOP_MOTION_MS;
    for (const { ghost, rect } of copies) {
      if (ghost === null) continue;
      const from = middle(rect);
      this.show(
        ghost,
        rect,
        [{ opacity: 1 }, { opacity: 1, transform: `translate(${String(at.x - from.x)}px, ${String(at.y - from.y)}px) scale(1.2)`, offset: 0.9 }, { opacity: 0, transform: `translate(${String(at.x - from.x)}px, ${String(at.y - from.y)}px) scale(0.6)` }],
        { duration: ms(gather), easing: EASE.in },
      );
    }
    const side = height * 1.7;
    this.burst(new DOMRect(at.x - side / 2, at.y - side / 2, side, side), shine + land, gather * 0.8);
    const whole = gather + shine + land;
    this.unseen(made, ms(whole));
    const end = onto(made.getBoundingClientRect(), shown);
    const [came, left] = [gather / whole, (gather + shine) / whole];
    this.show(
      copyOf(made),
      shown,
      [
        { opacity: 0, transform: "scale(0.2)", offset: 0 },
        { opacity: 0, transform: "scale(0.2)", offset: came * 0.85, easing: EASE.over },
        { opacity: 1, transform: "scale(1)", offset: came + (left - came) * 0.35 },
        { opacity: 1, transform: "scale(1.03)", offset: left, easing: EASE.out },
        { opacity: 1, transform: end, offset: 1 },
      ],
      { duration: ms(whole) },
    );
  }
}

const RAY_COUNT = 12;
/** Longer and shorter by turns. */
const RAY_ENDS = [-49, -38];

function svgPart(name: string, attributes: Readonly<Record<string, string>>): SVGElement {
  const part = document.createElementNS("http://www.w3.org/2000/svg", name);
  for (const [key, value] of Object.entries(attributes)) part.setAttribute(key, value);
  return part;
}

function raysPicture(): SVGElement {
  const picture = svgPart("svg", { viewBox: "-50 -50 100 100" });
  picture.append(svgPart("circle", { class: "bg-rays__glow", r: "26" }));
  for (let index = 0; index < RAY_COUNT; index++) {
    const turn = `rotate(${String((index * 360) / RAY_COUNT)})`;
    picture.append(svgPart("path", { class: "bg-rays__ray", transform: turn, d: `M-2.4 -20L0 ${String(RAY_ENDS[index % 2])}L2.4 -20Z` }));
  }
  return picture;
}

type ShopMotionProps = { view: BgView; children: ReactNode };

export class ShopMotion extends Component<ShopMotionProps> {
  private readonly root = createRef<HTMLDivElement>();
  private readonly stage = createRef<HTMLDivElement>();

  override componentDidMount(): void {
    const { view } = this.props;
    tellShopEvents(shopEvents(null, view), view);
    const [root, stage] = [this.root.current, this.stage.current];
    if (root === null || stage === null || !canMove()) return;
    new Stage(root, stage).deal(cardsIn(root).filter((card) => areaOf(card) === "tavern"));
  }

  override getSnapshotBeforeUpdate(before: ShopMotionProps): Before | null {
    const root = this.root.current;
    const { view } = this.props;
    if (before.view === view || root === null || !canMove()) return null;
    const staying = uidsOf(view);
    const cards = cardsIn(root).map((card): [number, Stood] => {
      const uid = uidOf(card);
      return [uid, { rect: card.getBoundingClientRect(), area: areaOf(card), ghost: staying.has(uid) ? null : copyOf(card) }];
    });
    return { cards: new Map(cards), seat: seatOf(root)?.getBoundingClientRect() ?? null };
  }

  override componentDidUpdate(before: ShopMotionProps, _state: unknown, stood: Before | null): void {
    const { view } = this.props;
    if (before.view === view) return;
    const events = shopEvents(before.view, view);
    tellShopEvents(events, view);
    const [root, stage] = [this.root.current, this.stage.current];
    if (stood !== null && root !== null && stage !== null) {
      const table = new Stage(root, stage);
      play(table, cardsIn(root), events, stood.cards);
      // The hero stands beside the hand, and makes room as it grows.
      const seat = seatOf(root);
      if (seat !== null && stood.seat !== null) table.slide(seat, stood.seat);
    }
  }

  override render(): ReactElement {
    const { view, children } = this.props;
    return (
      <div ref={this.root} className="bg-shop" data-testid={bgTestid.shop} data-frozen={view.own.shop.frozen ? "true" : undefined} data-hand={view.own.hand.length === 0 ? "empty" : undefined}>
        {children}
        <div ref={this.stage} className="bg-stage" aria-hidden="true" />
      </div>
    );
  }
}

function play(stage: Stage, cards: readonly HTMLElement[], events: readonly ShopEvent[], stood: Map<number, Stood>): void {
  const of = <T extends ShopEvent["type"]>(type: T): Extract<ShopEvent, { type: T }>[] => events.filter((event): event is Extract<ShopEvent, { type: T }> => event.type === type);
  const made = of("triple").map(({ card }) => card.uid);
  const fused = new Set(of("triple").map(({ card }) => card.id));
  const refreshed = of("refresh").length > 0 || of("open").length > 0;

  const dealt: HTMLElement[] = [];
  for (const card of cards) {
    const uid = uidOf(card);
    const was = stood.get(uid);
    if (was === undefined) {
      if (!made.includes(uid)) dealt.push(card);
      continue;
    }
    if (areaOf(card) === was.area) stage.slide(card, was.rect);
    else stage.carry(card, was.rect);
  }
  stage.deal(dealt, refreshed ? SHOP_MOTION_MS.clear * 0.6 : 0);

  const ghostOf = (card: BgCardView): (Stood & { ghost: HTMLElement }) | null => {
    const was = stood.get(card.uid);
    if (was?.ghost == null) return null;
    stood.delete(card.uid);
    return { ...was, ghost: was.ghost };
  };
  for (const { card, gold } of of("sell")) {
    const was = ghostOf(card);
    if (was !== null) stage.sell(was.ghost, was.rect, gold);
  }
  for (const { card, uid } of of("play")) {
    const was = uid === undefined ? ghostOf(card) : null;
    if (was !== null) stage.cast(was.ghost, was.rect);
  }
  for (const { card, by } of of("eat")) {
    const eater = cards.find((other) => uidOf(other) === by);
    const was = eater === undefined ? null : ghostOf(card);
    if (eater !== undefined && was !== null) stage.eat(was.ghost, was.rect, eater);
  }
  const copies: Stood[] = [];
  for (const was of stood.values()) {
    if (was.ghost === null) continue;
    if (fused.has(was.ghost.dataset["card"]) && was.ghost.dataset["radiant"] === undefined) copies.push(was);
    else stage.clear(was.ghost, was.rect);
  }
  const radiant = cards.find((card) => uidOf(card) === made[0]);
  if (radiant !== undefined) stage.triple(radiant, copies);
  if (of("tierUp").length > 0) stage.star();
}
