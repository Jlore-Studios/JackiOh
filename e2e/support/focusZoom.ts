// #5748: the browser-measured half of the iOS focus-zoom floor. Safari zooms the page into an input or select whose
// computed font size is under 16 px when it takes focus, and leaves it zoomed after the keyboard closes. jsdom draws
// no stylesheet and no layout, so a spec reads the computed size in a real browser: `expectNoFocusZoom` holds a
// field a phone focuses to the floor, and `expectFontPx` holds the same field on a desktop's fine pointer to the
// size it has always had, so the fix moves no desktop layout.

/** iOS Safari zooms focused inputs below 16px, so every field a phone focuses needs this floor. */
const IOS_NO_ZOOM_FONT_PX = 16;

/** The size the search fields keep on a fine pointer: typescale.css's `--type-md`, the wide shell's base (index.css). */
export const DESKTOP_FIELD_FONT_PX = 14;

/**
 * The size an input or a select takes where no rule sets its font: the browser's own form-control size, 13.3333 px
 * in Chromium (#5759). The fields no stylesheet sized keep it on a fine pointer, so the fix moves no desktop layout.
 */
export const UA_FIELD_FONT_PX = 40 / 3;

/** A computed size is a decimal string: 13.3333 px is read back to four places, so a size is held to within this. */
const FONT_PX_TOLERANCE = 0.01;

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

/** Every element `selector` matches takes `px`, to within the rounding of a computed size (`FONT_PX_TOLERANCE`). */
export function expectFontPx(selector: string, px: number): void {
  cy.get(selector).should(($fields) => {
    for (const field of Array.from($fields)) {
      expect(fontPxOf(field), `${selector} font-size`).to.be.closeTo(px, FONT_PX_TOLERANCE);
    }
  });
}
