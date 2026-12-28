// What the component specs that measure a layout share: a lookup that fails by name, the boxes of a face's parts, whether
// two boxes overlap, the checks that a page neither scrolls nor overflows at a viewport, and that a button is in view
// under the menu shell. Each was kept once per spec that needed it and is kept here instead (#8493).

/** A viewport as the screens' specs list them: its size, in CSS pixels. */
type Viewport = { readonly width: number; readonly height: number };

/** A width a card face is measured at, and whether a rules box there may be cut short. */
export type FitBox = { width: number; clampAllowed: boolean };

/** B15's two widths. At 270 px nothing may clamp; at 170 px only a face that prints less may (R1017000). */
export const FIT_BOXES: readonly FitBox[] = [
  { width: 270, clampAllowed: false },
  { width: 170, clampAllowed: true },
];

/** How long a fit check retries, to cover `useFitText`'s binary search and the ResizeObserver passes behind it. */
export const FIT_SETTLE_TIMEOUT_MS = 15_000;

export function must<T>(found: T | null | undefined, what: string): T {
  if (found === null || found === undefined) throw new Error(`no ${what}`);
  return found;
}

export function rectOf(element: Element): DOMRect {
  return element.getBoundingClientRect();
}

/** The boxes of `cf`'s parts matching `selector` that draw. */
export function boxes(cf: HTMLElement, selector: string): DOMRect[] {
  return [...cf.querySelectorAll<HTMLElement>(selector)]
    .filter((element) => getComputedStyle(element).display !== "none" && element.getBoundingClientRect().width > 0)
    .map((element) => element.getBoundingClientRect());
}

export function overlaps(a: DOMRect, b: DOMRect): boolean {
  const SLACK = 0.5;
  return a.left < b.right - SLACK && b.left < a.right - SLACK && a.top < b.bottom - SLACK && b.top < a.bottom - SLACK;
}

/** Whether anything under `root` runs an animation. */
export function running(root: Element): boolean {
  return root.getAnimations({ subtree: true }).some((animation) => animation.playState === "running");
}

/** How many elements `pastTheEdge` names, so a failure's message stays one readable line. */
const PAST_THE_EDGE_LIMIT = 8;

function clips(style: CSSStyleDeclaration): boolean {
  return style.overflowX !== "visible";
}

function nameOf(element: Element, right: number): string {
  const testid = element.getAttribute("data-testid");
  const classes = [...element.classList].slice(0, 3).join(".");
  const name = `${element.tagName.toLowerCase()}${classes === "" ? "" : `.${classes}`}`;
  const position = getComputedStyle(element).position;
  return `${name}${testid === null ? "" : `[data-testid=${testid}]`} (${position}, right ${String(Math.ceil(right))})`;
}

/**
 * What draws past `width` in `doc`, outermost first, as a failure message names it (#8662): every element whose box ends
 * right of `width` with no clipping ancestor (an `overflow-x` other than `visible`) ending inside it, leaving out one
 * whose ancestor is listed already.
 */
export function pastTheEdge(doc: Document, width: number): string {
  const listed = new Set<Element>();
  const found: string[] = [];
  for (const element of doc.body.querySelectorAll("*")) {
    const right = element.getBoundingClientRect().right;
    if (right <= width) continue;
    let clipped = false;
    let underListed = false;
    for (let up = element.parentElement; up !== null && up !== doc.body; up = up.parentElement) {
      if (listed.has(up)) {
        underListed = true;
        break;
      }
      if (clips(getComputedStyle(up)) && up.getBoundingClientRect().right <= width) {
        clipped = true;
        break;
      }
    }
    if (clipped || underListed) continue;
    listed.add(element);
    if (found.length < PAST_THE_EDGE_LIMIT) found.push(nameOf(element, right));
  }
  const more = listed.size - found.length;
  return found.length === 0 ? "nothing past the edge" : `${found.join("; ")}${more > 0 ? `; and ${String(more)} more` : ""}`;
}

export function expectNoHorizontalOverflow(viewport: Viewport): void {
  cy.window({ log: false }).should((win) => {
    const where = `${String(viewport.width)}x${String(viewport.height)}`;
    expect(win.innerWidth, "the viewport is the one asked for").to.eq(viewport.width);
    expect(win.document.documentElement.scrollWidth, `the document fits ${where}`).to.be.at.most(win.innerWidth);
    expect(win.document.body.scrollWidth, `the body fits ${where}`).to.be.at.most(win.innerWidth);
  });
}

export function expectNoPageScroll(viewport: Viewport): void {
  cy.window({ log: false }).should((win) => {
    const where = `${String(viewport.width)}x${String(viewport.height)}`;
    expect(win.document.documentElement.scrollHeight, `the page does not scroll at ${where}`).to.be.at.most(win.innerHeight);
  });
}

/** Subpixel rounding between two boxes that start on the same line. */
export const EDGE_SLACK_PX = 0.5;

/** The element `selector` names in `doc`, which must be there. */
export function one(doc: Document, selector: string): HTMLElement {
  return must(doc.querySelector<HTMLElement>(selector), selector);
}

/** That the whole of `element` lies inside `frame`'s box. */
export function expectInside(element: HTMLElement, frame: { top: number; right: number; bottom: number; left: number }, name: string): void {
  const box = element.getBoundingClientRect();
  expect(box.height, `${name} is drawn`).to.be.greaterThan(0);
  expect(box.top, `${name}'s top`).to.be.at.least(frame.top - EDGE_SLACK_PX);
  expect(box.left, `${name}'s left edge`).to.be.at.least(frame.left - EDGE_SLACK_PX);
  expect(box.right, `${name}'s right edge`).to.be.at.most(frame.right + EDGE_SLACK_PX);
  expect(box.bottom, `${name}'s foot`).to.be.at.most(frame.bottom + EDGE_SLACK_PX);
}

/** The window's usable foot under the menu shell: the top of a phone's tab bar, else the window's own. */
export function footOf(doc: Document): number {
  const height = doc.documentElement.clientHeight;
  const bar = one(doc, ".menu-shell__nav").getBoundingClientRect();
  return bar.top > 0 && bar.width >= doc.documentElement.clientWidth - EDGE_SLACK_PX ? bar.top : height;
}

/** That `element` is inside the window, above any tab bar, and nothing covers its middle. */
export function expectInView(doc: Document, element: HTMLElement, name: string): void {
  expectInside(element, { top: 0, left: 0, right: doc.documentElement.clientWidth, bottom: footOf(doc) }, name);
  const box = element.getBoundingClientRect();
  const hit = doc.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
  expect(element.contains(hit), `${name} is not covered`).to.eq(true);
}
