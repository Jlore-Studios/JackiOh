// What flies as a fight's damage is told (#9952): copies drawn over the board that say nothing and take no press.

import { FINALE_MS } from "../config.ts";
import { afterwards, animate } from "../moving.ts";
import { STAR_PATH } from "../star.ts";
import type { Beats } from "./finale.ts";
import type { Spot } from "./useSpots.ts";

const SVG = "http://www.w3.org/2000/svg";
/** Each star leaves another way than the last, never two the same. */
const GOLDEN = 2.39996;
const FULL_TURN = Math.PI * 2;

type Point = Pick<Spot, "x" | "y">;

const move = ({ x, y }: Point, more = ""): string => `translate(${String(Math.round(x))}px, ${String(Math.round(y))}px) ${more}`;

function star(over: HTMLElement, spent = false): SVGElement {
  const svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", "-1 -1 2 2");
  svg.setAttribute("class", "bg-star-fly");
  if (spent) svg.dataset["spent"] = "true";
  const path = document.createElementNS(SVG, "path");
  path.setAttribute("d", STAR_PATH);
  svg.append(path);
  over.append(svg);
  return svg;
}

/** Counted from now and not from its first frame, which comes late on a busy page: the timers that count do not wait. */
function start(what: Element, frames: Keyframe[], timing: KeyframeAnimationOptions): Animation | null {
  const animation = animate(what, frames, timing);
  if (animation !== null) animation.startTime = document.timeline.currentTime;
  return animation;
}

function play(what: Element, frames: Keyframe[], timing: KeyframeAnimationOptions): void {
  afterwards(() => {
    what.remove();
  }, start(what, frames, { fill: "both", ...timing }));
}

/** Each star bursts off its mark, then falls into the count; one the cap keeps out glances off it. */
export function flyStars(over: HTMLElement, stars: readonly { from: Spot; spent: boolean }[], to: Point, { gather, star: step, fly }: Beats): void {
  stars.forEach(({ from, spent }, index) => {
    const turn = index * GOLDEN;
    const reach = Math.min(64, from.width * 0.42);
    const out = { x: from.x + Math.cos(turn) * reach, y: from.y + Math.sin(turn) * reach };
    const off = { x: to.x + Math.cos(turn) * 150, y: to.y + 60 + Math.abs(Math.sin(turn)) * 90 };
    const burst: Keyframe[] = [
      { transform: move(from, "scale(0.3)"), opacity: 0, easing: "cubic-bezier(0.1, 0.8, 0.3, 1)" },
      { transform: move(out, "scale(1.15) rotate(70deg)"), opacity: 1, offset: 0.36, easing: "cubic-bezier(0.6, 0, 0.9, 0.6)" },
    ];
    if (spent) {
      const whole = fly * 2;
      play(
        star(over, true),
        [
          { ...burst[0] },
          { ...burst[1], offset: 0.18 },
          { transform: move(to, "scale(0.9) rotate(200deg)"), opacity: 1, offset: 0.5, easing: "cubic-bezier(0.1, 0.7, 0.5, 1)" },
          { transform: move(off, "scale(0.5) rotate(420deg)"), opacity: 0 },
        ],
        { duration: whole, delay: gather + index * step },
      );
      return;
    }
    play(star(over), [...burst, { transform: move(to, "scale(0.7) rotate(220deg)"), opacity: 1 }], { duration: fly, delay: gather + index * step });
  });
}

/** The share of the number's way that it draws back in: a plan with no time at all has none of its own to work it out from. */
const DRAWN = FINALE_MS.draw / (FINALE_MS.draw + FINALE_MS.throw);

/** The count, as large as `size`, draws back from the one it is meant for, then flies at them. */
export function dash(number: HTMLElement, size: number, from: Point, to: Point, { draw, hit }: Beats): void {
  const [x, y] = [to.x - from.x, to.y - from.y];
  const length = Math.max(1, Math.hypot(x, y));
  const back = Math.min(60, length * 0.22);
  start(
    number,
    [
      { transform: `translate(-50%, -50%) scale(${String(size)})`, easing: "cubic-bezier(0.3, 0, 0.3, 1)" },
      { transform: `translate(calc(-50% - ${String((x / length) * back)}px), calc(-50% - ${String((y / length) * back)}px)) scale(${String(size * 1.35)})`, offset: DRAWN, easing: "cubic-bezier(0.7, 0, 1, 0.7)" },
      { transform: `translate(calc(-50% + ${String(x)}px), calc(-50% + ${String(y)}px)) scale(1)` },
    ],
    { duration: hit - draw, delay: draw },
  );
}

/** Stars thrown out all around `from`. */
export function blast(over: HTMLElement, from: Point, { stars, reach }: { stars: number; reach: number }): void {
  const ring = document.createElement("span");
  ring.className = "bg-ring";
  over.append(ring);
  const width = reach * 2.2;
  Object.assign(ring.style, { width: `${String(width)}px`, height: `${String(width)}px`, left: `${String(from.x - width / 2)}px`, top: `${String(from.y - width / 2)}px` });
  play(ring, [{ transform: "scale(0.2)", opacity: 1 }, { transform: "scale(1)", opacity: 0 }], { duration: 520, easing: "cubic-bezier(0.1, 0.7, 0.3, 1)" });
  for (let index = 0; index < stars; index += 1) {
    const turn = (index / stars) * FULL_TURN + (index % 2) * 0.2;
    const far = reach * (0.7 + ((index * GOLDEN) % 1) * 0.6);
    const to = { x: from.x + Math.cos(turn) * far, y: from.y + Math.sin(turn) * far };
    play(
      star(over),
      [
        { transform: move(from, "scale(0.5)"), opacity: 1 },
        { transform: move(to, `scale(${String(0.5 + (index % 3) * 0.25)}) rotate(260deg)`), opacity: 0 },
      ],
      { duration: 620 + (index % 4) * 90, easing: "cubic-bezier(0.1, 0.8, 0.4, 1)" },
    );
  }
}

/** `px` either way, dying down. */
export function shake(what: Element | null | undefined, px: number, duration: number): void {
  if (what == null || px <= 0) return;
  const steps = Math.max(6, Math.round(duration / 45));
  const frames = Array.from({ length: steps + 1 }, (_, index): Keyframe => {
    const left = px * (1 - index / steps) ** 1.4;
    return { transform: `translate(${String(Math.cos(index * GOLDEN) * left)}px, ${String(Math.sin(index * GOLDEN * 1.3) * left)}px) rotate(${String(Math.sin(index * 2.1) * left * 0.25)}deg)` };
  });
  frames[steps] = { transform: "none" };
  animate(what, frames, { duration });
}

/** Towards `to` and back, as one who ran into another. */
export function knock(what: Element | null | undefined, from: Point | undefined, to: Point): void {
  if (what == null || from === undefined) return;
  const [x, y] = [(to.x - from.x) * 0.16, (to.y - from.y) * 0.16];
  animate(what, [{ transform: `translate(${String(x)}px, ${String(y)}px)` }, { transform: "none" }], { duration: 420, easing: "cubic-bezier(0.2, 1.4, 0.4, 1)" });
}
