// Touch for the specs that hold a screen to it: a coarse pointer, and a finger's tap as the browser takes one, since
// Cypress's own events are synthetic and never set `:hover`.

/** An iPad's `navigator.maxTouchPoints`. */
const TOUCH_POINTS = 5;

/** A coarse pointer (and no hover) for every page until turned off. */
export function emulateTouch(enabled: boolean): void {
  cy.then(() => Cypress.automation("remote:debugger:protocol", { command: "Emulation.setTouchEmulationEnabled", params: { enabled, maxTouchPoints: TOUCH_POINTS } }));
}

type Touch = { x: number; y: number };

/** One finger event over DevTools, whose coordinates are the top window's. */
function finger(type: "touchStart" | "touchEnd", touchPoints: Touch[]): void {
  cy.then(() => Cypress.automation("remote:debugger:protocol", { command: "Input.dispatchTouchEvent", params: { type, touchPoints } }));
}

/** A finger's tap on the middle of `selector`, which must match. */
export function tapFinger(selector: string): void {
  cy.get(selector).then(($el) => {
    const el = $el[0];
    const frame = window.top?.document.querySelector<HTMLIFrameElement>("iframe.aut-iframe");
    if (el === undefined || frame === null || frame === undefined) throw new Error("no element in the app's frame to tap");
    // Cypress draws the app's frame scaled, somewhere in the top window.
    const outer = frame.getBoundingClientRect();
    const scale = outer.width / frame.offsetWidth;
    const box = el.getBoundingClientRect();
    finger("touchStart", [{ x: outer.left + (box.left + box.width / 2) * scale, y: outer.top + (box.top + box.height / 2) * scale }]);
    finger("touchEnd", []);
  });
}
