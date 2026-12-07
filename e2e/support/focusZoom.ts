// #5748: the browser-measured half of the iOS focus-zoom floor. Safari zooms the page into an input or select whose
// computed font size is under 16 px when it takes focus, and leaves it zoomed after the keyboard closes. jsdom draws
// no stylesheet and no layout, so a spec reads the computed size in a real browser: `expectNoFocusZoom` holds a
// field a phone focuses to the floor, and `expectFontPx` holds the same field on a desktop's fine pointer to the
// size it has always had, so the fix moves no desktop layout.

/** iOS Safari zooms focused inputs below 16px, so every field a phone focuses needs this floor. */
const IOS_NO_ZOOM_FONT_PX = 16;

/** The size the search fields keep on a fine pointer: typescale.css's `--type-md`, the wide shell's base (index.css). */
export const DESKTOP_FIELD_FONT_PX = 14;

function fontPxOf(field: HTMLElement): number {
  return Number.parseFloat(window.getComputedStyle(field).fontSize);
}

/** Every element `selector` matches takes at least the floor, retried until the layout has settled. */
export function expectNoFocusZoom(selector: string): void {
  cy.get(selector).should(($fields) => {
    for (const field of Array.from($fields)) {
      expect(fontPxOf(field), `${selector} font-size`).to.be.at.least(IOS_NO_ZOOM_FONT_PX);
    }
  });
}

/** Every element `selector` matches takes exactly `px`. */
export function expectFontPx(selector: string, px: number): void {
  cy.get(selector).should(($fields) => {
    for (const field of Array.from($fields)) {
      expect(fontPxOf(field), `${selector} font-size`).to.eq(px);
    }
  });
}
