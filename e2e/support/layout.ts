// What the component specs that measure a layout share: a lookup that fails by name, the boxes of a face's parts, whether
// two boxes overlap, and the checks that a page neither scrolls nor overflows at a viewport. Each was kept once per spec
// that needed it and is kept here instead (#8493).

/** A viewport as the screens' specs list them: its size, in CSS pixels. */
type Viewport = { readonly width: number; readonly height: number };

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
