// R5264500: the cat ears a granted Felinor tag puts on a card (Felinors vs Humans #64 Fiender Artist's discovered
// Unit, #68 Closeted Commentator's Evolve, #79 Post Human Aesthetist's Human): the scene kit's own "cat-ears" part
// (art/sceneKitInkCharacters.ts), standing on the card's top edge, wholly inside it since the card clips what leaves
// its box (R5691030), on the board and in a hand alike. It holds still, takes no pointer and says nothing: the tags
// line already names the tag. Presentation only (CLAUDE.md rule 7): it reads the view's tags and the definition's
// printed ones, never a rule.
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
import { memo, useMemo, type ReactElement } from "react";
import type { Tag } from "@jackioh/shared";
import { drawKitPart, type PartPlace } from "./art/scene.ts";

/** The tag whose grant draws the ears. */
export const CAT_EARS_TAG: Tag = stryMutAct_9fa48("0") ? "" : (stryCov_9fa48("0"), "Felinor");

/** The ears drawn about their own anchor: the part is about 16 wide and 8 tall at scale 1. */
const EARS_PLACE: PartPlace = stryMutAct_9fa48("1") ? {} : (stryCov_9fa48("1"), {
  x: 0,
  y: 0,
  s: 1,
  flip: 1
});
const EARS_VIEW_BOX = stryMutAct_9fa48("2") ? "" : (stryCov_9fa48("2"), "-9 -8.4 18 9");
/** The outline the kit's inked shapes take, as a scene's ink line is drawn. */
const EARS_INK = stryMutAct_9fa48("3") ? "" : (stryCov_9fa48("3"), "#0b0d12");
const EARS_INK_WIDTH = 0.35;

/**
 * Whether a card wears granted cat ears: the view lists the Felinor tag for it (`tags`, given only where they
 * differ from its definition's, R923) and the definition it is drawn from does not print it. With no
 * definition to read, it wears none.
 */
export function wearsCatEars(viewTags: readonly Tag[] | undefined, printedTags: readonly Tag[] | undefined): boolean {
  if (stryMutAct_9fa48("4")) {
    {}
  } else {
    stryCov_9fa48("4");
    return stryMutAct_9fa48("7") ? viewTags?.includes(CAT_EARS_TAG) === true && printedTags !== undefined || !printedTags.includes(CAT_EARS_TAG) : stryMutAct_9fa48("6") ? false : stryMutAct_9fa48("5") ? true : (stryCov_9fa48("5", "6", "7"), (stryMutAct_9fa48("9") ? viewTags?.includes(CAT_EARS_TAG) === true || printedTags !== undefined : stryMutAct_9fa48("8") ? true : (stryCov_9fa48("8", "9"), (stryMutAct_9fa48("11") ? viewTags?.includes(CAT_EARS_TAG) !== true : stryMutAct_9fa48("10") ? true : (stryCov_9fa48("10", "11"), (stryMutAct_9fa48("12") ? viewTags.includes(CAT_EARS_TAG) : (stryCov_9fa48("12"), viewTags?.includes(CAT_EARS_TAG))) === (stryMutAct_9fa48("13") ? false : (stryCov_9fa48("13"), true)))) && (stryMutAct_9fa48("15") ? printedTags === undefined : stryMutAct_9fa48("14") ? true : (stryCov_9fa48("14", "15"), printedTags !== undefined)))) && (stryMutAct_9fa48("16") ? printedTags.includes(CAT_EARS_TAG) : (stryCov_9fa48("16"), !printedTags.includes(CAT_EARS_TAG))));
  }
}

/** The ears, drawn from `seed`'s own stream (the card's instance), so one card's twitch is the same on every render. */
export const CatEars = memo(function CatEars({
  seed
}: {
  seed: string;
}): ReactElement | null {
  if (stryMutAct_9fa48("17")) {
    {}
  } else {
    stryCov_9fa48("17");
    const shapes = useMemo(stryMutAct_9fa48("18") ? () => undefined : (stryCov_9fa48("18"), () => drawKitPart(stryMutAct_9fa48("19") ? "" : (stryCov_9fa48("19"), "cat-ears"), EARS_PLACE, seed)), stryMutAct_9fa48("20") ? [] : (stryCov_9fa48("20"), [seed]));
    if (stryMutAct_9fa48("23") ? shapes.length !== 0 : stryMutAct_9fa48("22") ? false : stryMutAct_9fa48("21") ? true : (stryCov_9fa48("21", "22", "23"), shapes.length === 0)) return null;
    return <span className="cf-cat-ears" data-granted-tag={CAT_EARS_TAG} aria-hidden="true">
      <svg viewBox={EARS_VIEW_BOX} preserveAspectRatio="xMidYMax meet" aria-hidden="true" focusable="false">
        {shapes.map(stryMutAct_9fa48("24") ? () => undefined : (stryCov_9fa48("24"), shape => shape.inked ? <path key={shape.d} d={shape.d} fill={shape.fill} fillOpacity={shape.opacity} stroke={EARS_INK} strokeWidth={EARS_INK_WIDTH} strokeLinejoin="round" /> : <path key={shape.d} d={shape.d} fill={shape.fill} fillOpacity={shape.opacity} />))}
      </svg>
    </span>;
  }
});