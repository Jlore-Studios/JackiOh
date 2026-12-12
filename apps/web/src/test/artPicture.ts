// R3344000 (#3344): the picture a card face draws, however it is cut. A face with depth draws it as four planes
// (art/pictures.ts `ART_PLANES`), each holding some of its layers (depth.test.tsx's partition test); one without
// depth draws it whole in one window. `facePicture` is the picture either way, so a Common's one window and an
// Epic's four compare alike.
//
// R3350000 (#3350): a Mythic's diorama cuts its picture in slices (art/dioramas/), each a window of its own
// (`data-art-slice`), whose subject group may hold only some of the subject's elements and whose loop wraps its
// pieces in `<g class="dio">`. So `facePicture` and `wholePicture` compare flattened layers (`flatLayers`), a
// loop's style left out. `layersOf` stays the picture's own top-level layers.
//
// #3674: a board face's lifted slice draws its still picture on its innermost lift layer (art/dioramas/lift.ts).

/** Decoded to the SVG document it holds (or what is there). #3674: a lifted slice (CardArt `liftChain`) draws on its innermost lift layer. */
function decoded(art: HTMLElement | null | undefined): string {
  let drawn = art;
  let lift = art?.querySelector<HTMLElement>(":scope > .cf-art-lift") ?? null;
  while (lift !== null) {
    drawn = lift;
    lift = lift.querySelector<HTMLElement>(":scope > .cf-art-lift");
  }
  return decodeURIComponent(drawn?.style.backgroundImage ?? "");
}

/** Null when there is none. */
function documentOf(background: string): string | null {
  const from = background.indexOf("<svg");
  const to = background.lastIndexOf("</svg>");
  return from < 0 || to < 0 ? null : background.slice(from, to + "</svg>".length);
}

/** Each drawn element's markup, in draw order, and its definitions and style apart. */
export function layersOf(svg: string): { defs: string; style: string; layers: string[] } {
  const root = new DOMParser().parseFromString(svg, "image/svg+xml").documentElement;
  const serializer = new XMLSerializer();
  const layers: string[] = [];
  let defs = "";
  let style = "";
  for (const child of Array.from(root.children)) {
    const markup = serializer.serializeToString(child);
    if (child.localName === "defs") defs = markup;
    else if (child.localName === "style") style = markup;
    else layers.push(markup);
  }
  return { defs, style, layers };
}

/** Its depth planes' after its base window, or the base window alone. R3350000: a board face's slices (`.cf-art-slice`) too. */
export function pictureWindows(cf: HTMLElement): HTMLElement[] {
  const base = cf.querySelector<HTMLElement>(".cf-art");
  if (base === null) return [];
  return [base, ...base.querySelectorAll<HTMLElement>(":scope > .cf-art-slice"), ...cf.querySelectorAll<HTMLElement>(".cf-planes .cf-art")];
}

/** And what its style's rule starts with (art/dioramas/index.ts). */
const DIORAMA_LOOP = "dio";
const DIORAMA_LOOP_RULE = `.${DIORAMA_LOOP}{`;

/** Each leaf below `node`, written inside every group it stands in (tag and attributes); `open` is those so far. */
function leaves(node: Element, serializer: XMLSerializer, open: string, close: string, out: string[]): void {
  if (node.localName !== "g") {
    out.push(`${open}${serializer.serializeToString(node)}${close}`);
    return;
  }
  const tag = serializer.serializeToString(node.cloneNode(false)).replace(/\/>$/, ">");
  for (const child of Array.from(node.children)) leaves(child, serializer, `${open}${tag}`, `</g>${close}`, out);
}

/**
 * R3350000: each loop's wrapper replaced by what it holds, every leaf a layer inside every group it stands in,
 * and a loop's style left out (its slices' pieces are the picture whatever loop moves them).
 */
function flatLayers(svg: string): { defs: string; style: string; layers: string[] } {
  const root = new DOMParser().parseFromString(svg, "image/svg+xml").documentElement;
  // Only a diorama slice's loop has one (and jsdom's selector engine is slow on an SVG document).
  if (svg.includes(`class="${DIORAMA_LOOP}"`)) {
    for (const loop of Array.from(root.getElementsByTagName("g")).filter((g) => g.getAttribute("class") === DIORAMA_LOOP)) {
      loop.replaceWith(...Array.from(loop.childNodes));
    }
  }
  const serializer = new XMLSerializer();
  const layers: string[] = [];
  let defs = "";
  let style = "";
  for (const child of Array.from(root.children)) {
    if (child.localName === "defs") defs = serializer.serializeToString(child);
    else if (child.localName === "style") {
      if (!(child.textContent ?? "").includes(DIORAMA_LOOP_RULE)) style = serializer.serializeToString(child);
    } else leaves(child, serializer, "", "", layers);
  }
  return { defs, style, layers };
}

/**
 * Written as `wholePicture` writes one, layers sorted. A face with depth gives its planes' layers together, which
 * equals the card drawn whole exactly when the planes hold every layer once. A window with no SVG (a lazy face's
 * gradient before its picture draws) is returned as its CSS background reads.
 */
export function facePicture(cf: HTMLElement): string {
  const windows = pictureWindows(cf);
  const documents = windows.map((art) => documentOf(decoded(art)));
  if (windows.length === 0) return "";
  if (documents.some((svg) => svg === null)) return windows.map((art) => decoded(art)).join("");
  const planes = documents.map((svg) => flatLayers(svg ?? ""));
  return canonical(planes[0]?.defs ?? "", planes[0]?.style ?? "", planes.flatMap((plane) => plane.layers));
}

function canonical(defs: string, style: string, layers: readonly string[]): string {
  return `${defs}${style}${[...layers].sort().join("")}`;
}

/** From a decoded CSS background (`proceduralArtUri`), in `facePicture`'s form. */
export function wholePicture(background: string): string {
  const svg = documentOf(background);
  if (svg === null) return background;
  const { defs, style, layers } = flatLayers(svg);
  return canonical(defs, style, layers);
}
