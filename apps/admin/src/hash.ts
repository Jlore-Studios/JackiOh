// The URL hash the dashboard keeps its open tab in: `#/<id>`, and for the Players tab an optional
// `?name=` the Live tab's seat links fill (#6080). A name in the hash only fills the search box:
// the Players tab sends a lookup on the dev's own submit alone (R6080000).

const PLAYERS_TAB = "players";
const NAME_PARAM = "name";

function parts(hash: string): { id: string; query: string } {
  const rest = hash.replace(/^#\/?/u, "");
  const mark = rest.indexOf("?");
  return mark === -1 ? { id: rest, query: "" } : { id: rest.slice(0, mark), query: rest.slice(mark + 1) };
}

/** The tab id a hash names, its `?…` left off. */
export function tabIdOfHash(hash: string): string {
  return parts(hash).id;
}

/** The Players tab with `name` in its search box. */
export function playersHref(name: string): string {
  return `#/${PLAYERS_TAB}?${new URLSearchParams({ [NAME_PARAM]: name }).toString()}`;
}

/** The name a Players hash carries, or "" when it carries none or names another tab. */
export function playersNameOfHash(hash: string): string {
  const { id, query } = parts(hash);
  if (id !== PLAYERS_TAB) return "";
  return new URLSearchParams(query).get(NAME_PARAM) ?? "";
}
