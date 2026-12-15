// R2122000 (#2122, #7439): the hit-area measure itself (support/hitAreas.ts), which spec 47 and friends-screen.cy.tsx
// hold every menu to. A tap band (a link's ::before) that a scrolling region clips at its edge takes no tap past that
// edge, so it covers nothing there: /login's footer, at the foot of its region over a phone's tab bar, read as
// covering the tab bar until the measure clipped the band as the browser does.

import { hitAreaProblems } from "../../support/hitAreas.ts";

const LINK = "probe-link";
const BELOW = "probe-below";
/** The region's height, the link's line and the band past it each way: the band reaches this far under the region. */
const REGION_PX = 120;
const LINE_PX = 14;
const BAND_PX = 15;

const STYLE = `
  .probe-region { height: ${String(REGION_PX)}px; overflow-y: auto; }
  .probe-region[data-open] { overflow: visible; }
  .probe-spacer { height: ${String(REGION_PX - LINE_PX)}px; }
  .probe-link { position: relative; display: block; width: 120px; height: ${String(LINE_PX)}px; font-size: 12px; line-height: ${String(LINE_PX)}px; }
  .probe-link::before { content: ""; position: absolute; left: 0; right: 0; top: -${String(BAND_PX)}px; bottom: -${String(BAND_PX)}px; }
  .probe-below { display: block; width: 200px; height: 44px; margin: 0; }
`;

/** A region whose last line is a link with a tap band, and a button right under the region. */
function mountProbe(clips: boolean): void {
  cy.viewport(390, 844);
  cy.mount(
    <div>
      <style>{STYLE}</style>
      <div className="probe-region" {...(clips ? {} : { "data-open": "" })}>
        <div className="probe-spacer" />
        <a className="probe-link" data-testid={LINK} href="#probe">
          Footer link
        </a>
      </div>
      <button className="probe-below" data-testid={BELOW} type="button">
        Tab
      </button>
    </div>,
  );
  cy.get(`[data-testid="${LINK}"]`).should("be.visible");
}

const covers = (win: Window) => hitAreaProblems(win).filter((problem) => problem.startsWith(`${LINK}: its hit area covers`));

describe("the hit-area measure (R2122000)", () => {
  it("R2122000 a band its scrolling region clips covers nothing past the region's edge", () => {
    mountProbe(true);
    cy.window().then((win) => {
      expect(covers(win), "the clipped band's covers").to.deep.eq([]);
    });
  });

  it("R2122000 the same band, unclipped, covers the button under it", () => {
    mountProbe(false);
    cy.window().then((win) => {
      expect(covers(win), "the unclipped band's covers").to.deep.eq([`${LINK}: its hit area covers ${BELOW}`]);
    });
  });
});
