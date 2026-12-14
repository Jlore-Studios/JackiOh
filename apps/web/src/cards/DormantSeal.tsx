// A Dormant card's binding seal (#2435, R1839000), drawn on a minion the view says is Dormant
// (`FaceModel.dormant`, faces.ts). MinionFace mounts this right before the state rail, so the veil's
// `backdrop-filter` greys only what is painted before it and the rail stays in color on top.
// Each part is an aria-hidden SVG with no <text> or <title> (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md B12); a looping
// part carries `cf-dormant-anim`, which dormant.css never runs under reduced motion. A card beneath
// a Stack (R1839003) is not drawn. The release is animations.css's and game/awakening.ts's: on
// `awakened` (R1839002) the ribbons burst, and `data-awakening` holds the seal gone through a
// Starship's launch (R1852003).
function stryNS_9fa48() {
  var g = typeof globalThis === 'object' && globalThis && globalThis.Math === Math && globalThis || new Function("return this")();
  var ns = g.__stryker__ || (g.__stryker__ = {});
  if (ns.activeMutant === undefined && g.process && g.process.env && g.process.env.__STRYKER_ACTIVE_MUTANT__) {
    ns.activeMutant = g.process.env.__STRYKER_ACTIVE_MUTANT__;
  }
  function retrieveNS() {
    return ns;
  }
  stryNS_9fa48 = retrieveNS;
  return retrieveNS();
}
stryNS_9fa48();
function stryCov_9fa48() {
  var ns = stryNS_9fa48();
  var cov = ns.mutantCoverage || (ns.mutantCoverage = {
    static: {},
    perTest: {}
  });
  function cover() {
    var c = cov.static;
    if (ns.currentTestId) {
      c = cov.perTest[ns.currentTestId] = cov.perTest[ns.currentTestId] || {};
    }
    var a = arguments;
    for (var i = 0; i < a.length; i++) {
      c[a[i]] = (c[a[i]] || 0) + 1;
    }
  }
  stryCov_9fa48 = cover;
  cover.apply(null, arguments);
}
function stryMutAct_9fa48(id) {
  var ns = stryNS_9fa48();
  function isActive(id) {
    if (ns.activeMutant === id) {
      if (ns.hitCount !== void 0 && ++ns.hitCount > ns.hitLimit) {
        throw new Error('Stryker: Hit count limit reached (' + ns.hitCount + ')');
      }
      return true;
    }
    return false;
  }
  stryMutAct_9fa48 = isActive;
  return isActive(id);
}
import type { CSSProperties, ReactElement } from "react";
import { DORMANT_DIM, DORMANT_GREY, DORMANT_PULSE_MS } from "./constants.ts";
import type { FaceModel } from "./model.ts";
import "./dormant.css";

/** The custom properties dormant.css reads; the numbers are constants.ts's (CLAUDE.md rule 9). */
export const DORMANT_STYLE = {
  "--cf-dormant-grey": String(DORMANT_GREY),
  "--cf-dormant-dim": String(DORMANT_DIM),
  "--cf-dormant-pulse": `${String(DORMANT_PULSE_MS)}ms`
} as CSSProperties;

/** A minion's `data-dormant`: "true" when no countdown wakes it, else the turns left; undefined while awake. */
export function dormantAttr(dormant: FaceModel["dormant"]): string | undefined {
  if (stryMutAct_9fa48("25")) {
    {}
  } else {
    stryCov_9fa48("25");
    if (stryMutAct_9fa48("28") ? dormant === undefined && dormant === null : stryMutAct_9fa48("27") ? false : stryMutAct_9fa48("26") ? true : (stryCov_9fa48("26", "27", "28"), (stryMutAct_9fa48("30") ? dormant !== undefined : stryMutAct_9fa48("29") ? false : (stryCov_9fa48("29", "30"), dormant === undefined)) || (stryMutAct_9fa48("32") ? dormant !== null : stryMutAct_9fa48("31") ? false : (stryCov_9fa48("31", "32"), dormant === null)))) return undefined;
    return (stryMutAct_9fa48("35") ? dormant.turns !== null : stryMutAct_9fa48("34") ? false : stryMutAct_9fa48("33") ? true : (stryCov_9fa48("33", "34", "35"), dormant.turns === null)) ? stryMutAct_9fa48("36") ? "" : (stryCov_9fa48("36"), "true") : String(dormant.turns);
  }
}

/** The two ribbons, crossing at (50, 36): over the portrait's middle, clear of the rail above the name plate. */
const RIBBONS = ["M-6 14 L106 58", "M-6 58 L106 14"] as const;
export function DormantSeal(): ReactElement {
  if (stryMutAct_9fa48("37")) {
    {}
  } else {
    stryCov_9fa48("37");
    return <span className="cf-dormant" style={DORMANT_STYLE} aria-hidden="true">
      <span className="cf-dormant-veil" />
      <span className="cf-dormant-bands">
        <span className="cf-dormant-part cf-dormant-ribbons">
          <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
            {RIBBONS.map(stryMutAct_9fa48("38") ? () => undefined : (stryCov_9fa48("38"), d => <g key={d}>
                <path d={d} fill="none" stroke="#0b0d12" strokeWidth="14" strokeOpacity="0.55" />
                <path d={d} fill="none" stroke="#261b5c" strokeWidth="11" />
                <path d={d} fill="none" stroke="#8a7bd8" strokeWidth="7" />
              </g>))}
          </svg>
        </span>
        <span className="cf-dormant-part cf-dormant-runes cf-dormant-anim">
          <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
            {RIBBONS.map(stryMutAct_9fa48("39") ? () => undefined : (stryCov_9fa48("39"), d => <path key={d} d={d} fill="none" stroke="#e6e0ff" strokeWidth="2.2" strokeDasharray="1.6 6" strokeLinecap="round" />))}
          </svg>
        </span>
        <span className="cf-dormant-part cf-dormant-moon cf-dormant-anim">
          <svg viewBox="0 0 100 100" preserveAspectRatio="xMidYMid meet" aria-hidden="true" focusable="false">
            <circle cx="50" cy="50" r="42" fill="#261b5c" stroke="#0b0d12" strokeWidth="6" />
            <circle cx="50" cy="50" r="42" fill="none" stroke="#8a7bd8" strokeWidth="4" />
            <path d="M65 24 A30 30 0 1 0 65 76 A28 28 0 0 1 65 24 Z" fill="#e6e0ff" />
          </svg>
        </span>
      </span>
    </span>;
  }
}