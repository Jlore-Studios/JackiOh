// From the tavern to its fight and back as one motion (#9952): the screen that leaves is drawn a moment longer over the
// one that comes, without a press or a word in it. What both have, the viewer's hero and cards, goes from its place in the
// one to its place in the other. The screen that comes is right at once, and nothing moves under Reduce Motion.

import { Component, createRef, type ReactElement, type ReactNode } from "react";

import { getFxSettings } from "../../fx/settings.ts";
import { scaleForSpeed } from "../../game/animations.ts";
import { testid } from "../../game/contract.ts";
import { PASSAGE_MS } from "../config.ts";
import { EASE, canMove, onto } from "../moving.ts";
import { bgTestid } from "../testids.ts";
import "./passage.css";

/** Where the lobby is. `wait` is a fight the host has yet to send. */
export type Whereabouts = "shop" | "fight" | "wait" | "other";
type End = "shop" | "fight";

const LANES = [1, 2, 3, 4, 5];
const ROWS = ["units", "backrow"] as const;
const OWN_HERO: Record<End, string> = { shop: ".bg-own", fight: ".seat-you > .hero" };
/** What goes out of the top of the window, and what out of its foot, as each screen leaves; and the same as it comes. */
const UP: Record<End, string> = { shop: ".bg-counter, .bg-tavern", fight: ".seat-opponent" };
const DOWN: Record<End, string> = { shop: ".bg-hand, .bg-bar", fight: "" };
/** What goes and comes where it is: the purse, which a phone has at its head, and a card's badges, which stand beside it. */
const FADES = ".bg-gold, .field-badges";
const THEIRS = ".zone[data-side='opponent'] .card";
const FAR = "130vh";

const all = (root: Element, selector: string): HTMLElement[] => (selector === "" ? [] : [...root.querySelectorAll<HTMLElement>(selector)]);
const zone = (at: End, row: (typeof ROWS)[number], lane: number): string => (at === "shop" ? bgTestid.zone(row, lane) : testid.zone("you", row, lane));
const cardIn = (root: Element, id: string): HTMLElement | null => root.querySelector<HTMLElement>(`[data-testid="${id}"] :is(.bg-card, .card)`);

/** The viewer's own things on a screen, by a name that both screens have for them. */
function ownOf(root: Element, at: End): Map<string, HTMLElement> {
  const hero = root.querySelector<HTMLElement>(OWN_HERO[at]);
  const found = new Map<string, HTMLElement>(hero === null ? [] : [["hero", hero]]);
  for (const row of ROWS) {
    for (const lane of LANES) {
      const card = cardIn(root, zone(at, row, lane));
      if (card !== null) found.set(`${row}-${String(lane)}`, card);
    }
  }
  return found;
}

/** `root` as it is drawn, with nothing in it that a test, a reader or a press could take for the screen. */
function pictureOf(root: HTMLElement): HTMLElement {
  const picture = root.cloneNode(true) as HTMLElement;
  for (const node of [picture, ...picture.querySelectorAll<HTMLElement>("[data-testid]")]) node.removeAttribute("data-testid");
  for (const node of picture.querySelectorAll("video, audio, canvas, [aria-live], .bg-bartender__says")) node.remove();
  return picture;
}

type Left = { at: End; when: number; picture: HTMLElement; stood: Map<string, DOMRect> };
type PassageProps = { at: Whereabouts; children: ReactNode };

export class Passage extends Component<PassageProps> {
  private readonly over = createRef<HTMLDivElement>();
  /** The screen that was left, until the one after it is there. */
  private left: Left | null = null;

  private screen(): HTMLElement | null {
    const before = this.over.current?.previousElementSibling;
    return before instanceof HTMLElement ? before : null;
  }

  override getSnapshotBeforeUpdate(before: PassageProps): null {
    const [root, at] = [this.screen(), before.at];
    if (at === this.props.at || (at !== "shop" && at !== "fight") || root === null || !canMove()) return null;
    const stood = new Map([...ownOf(root, at)].map(([name, part]) => [name, part.getBoundingClientRect()]));
    this.left = { at, when: performance.now(), picture: pictureOf(root), stood };
    return null;
  }

  override componentDidUpdate(before: PassageProps): void {
    const { at } = this.props;
    if (before.at === at || at === "wait") return;
    const [left, root, over] = [this.left, this.screen(), this.over.current];
    this.left = null;
    if (left === null || root === null || over === null || at === "other" || at === left.at || !canMove()) return;
    if (performance.now() - left.when > PASSAGE_MS.wait) return;
    // The board takes its size from an attribute it sets itself as it mounts (Game.tsx), so it is measured after that.
    queueMicrotask(() => {
      if (root.isConnected) pass(left, root, over, at);
    });
  }

  override render(): ReactElement {
    return (
      <>
        {this.props.children}
        <div ref={this.over} className="bg-passage" aria-hidden="true" inert />
      </>
    );
  }
}

function pass(left: Left, root: HTMLElement, over: HTMLElement, at: End): void {
  const ms = (wanted: number): number => scaleForSpeed(wanted, getFxSettings().speed);
  const { leave, carry, arrive, step } = PASSAGE_MS;

  over.replaceChildren(left.picture);
  over.dataset["from"] = left.at;
  const out = { duration: ms(leave), easing: EASE.in, fill: "forwards" } as const;
  for (const part of all(left.picture, UP[left.at])) part.animate([{ transform: "none" }, { transform: `translateY(-${FAR})` }], out);
  for (const part of all(left.picture, DOWN[left.at])) part.animate([{ transform: "none" }, { transform: `translateY(${FAR})` }], out);
  for (const card of all(left.picture, THEIRS)) card.animate([{ opacity: 1 }, { opacity: 0, transform: "translateY(-160%)" }], out);
  // These go before the board moves off under them.
  for (const words of all(left.picture, `.bg-told, ${FADES}`)) words.animate([{ opacity: 1 }, { opacity: 0 }], { ...out, duration: ms(leave) * 0.4 });
  const gone = (): void => {
    if (over.firstChild === left.picture) over.replaceChildren();
  };
  over.animate([{ opacity: 1 }, { opacity: 1, offset: 0.55 }, { opacity: 0 }], { duration: ms(leave), fill: "forwards" }).finished.then(gone, gone);

  const wait = ms(leave) * 0.45;
  const come = { duration: ms(arrive), delay: wait, easing: EASE.out, fill: "backwards" } as const;
  for (const part of all(root, UP[at])) part.animate([{ transform: `translateY(-${FAR})` }, { transform: "none" }], come);
  for (const part of all(root, DOWN[at])) part.animate([{ transform: "translateY(60vh)" }, { transform: "none" }], come);
  for (const part of all(root, FADES)) part.animate([{ opacity: 0 }, { opacity: 1 }], { ...come, delay: wait + ms(arrive) });
  all(root, THEIRS).forEach((card, index) => {
    card.animate([{ opacity: 0, transform: "translateY(-160%)" }, { opacity: 1, transform: "none" }], { ...come, delay: wait + ms(index * step) });
  });
  for (const [name, part] of ownOf(root, at)) {
    const from = left.stood.get(name);
    if (from === undefined) part.animate([{ opacity: 0, transform: "scale(0.8)" }, { opacity: 1, transform: "none" }], come);
    else part.animate([{ transform: onto(from, part.getBoundingClientRect()) }, { transform: "none" }], { duration: ms(carry), easing: EASE.out });
  }
}
