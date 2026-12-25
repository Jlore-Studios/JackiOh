// e2e/support's selectors hold no copy and no dead export (#5269): a test id one of the web's
// `testids.ts` files or `game/contract.ts`'s `testid` exports is imported from there, never written
// out again in e2e/support, and every export e2e/support makes is read by some file under e2e/. Spec 36's reading
// of an inspect view (`noteProblems`) is held here too, since that spec runs in the daily super run only (#8727).

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "../../../..");

/** The tracked files under `dir` (repository-relative) whose names match `pattern`, with their text. */
function tracked(dir: string, pattern: RegExp): Map<string, string> {
  const out = execFileSync("git", ["ls-files", dir], { cwd: ROOT, encoding: "utf8" });
  const files = out.split("\n").filter((file) => pattern.test(file));
  return new Map(files.map((file) => [file, readFileSync(join(ROOT, file), "utf8")]));
}

/** Every string a module's exports hold, at any depth of a plain object. */
function strings(value: unknown, into: Set<string>): Set<string> {
  if (typeof value === "string") into.add(value);
  else if (value !== null && typeof value === "object" && !Array.isArray(value)) {
    for (const inner of Object.values(value)) strings(inner, into);
  }
  return into;
}

/** `export const NAME = "value";` declarations in `text` whose value `exported` holds. */
export function copiedTestids(text: string, exported: ReadonlySet<string>): string[] {
  return [...text.matchAll(/^export const (\w+) = "([^"]*)";$/gm)]
    .filter(([, , value]) => exported.has(value ?? ""))
    .map(([, name, value]) => `${name} = "${value}"`);
}

/** #6539: an engine or server number under the name a spec used to retype it (CLAUDE.md rule 9). */
const RESTATED_ALIASES: Readonly<Record<string, string>> = {
  DISCOVER_OPTION_LIMIT: "PROMPT_CARD_OPTION_LIMIT",
  LANE_COUNT: "UNIT_ZONES",
  ZONES: "UNIT_ZONES",
  HAND_SIZE: "HAND_CAP",
};

/** Every `export const NAME = <number>;` of the generated engine and server configs. */
export function engineNumbers(...texts: readonly string[]): Map<string, number> {
  const values = new Map<string, number>();
  for (const text of texts) {
    for (const [, name, digits] of text.matchAll(/^export const ([A-Za-z_$][\w$]*) = (\d[\d_]*);$/gm)) {
      if (name !== undefined && digits !== undefined) values.set(name, Number(digits.replace(/_/g, "")));
    }
  }
  return values;
}

/**
 * #6539: each `const NAME = <number>;` line of `text` whose name is an engine or server number
 * (or one of `RESTATED_ALIASES`) carrying that number's own value, as `file: line` hits. The value
 * comparison keeps deliberate stand-ins out: a same-name declaration with another value is no restatement.
 */
export function restatedEngineNumbers(file: string, text: string, values: ReadonlyMap<string, number>): string[] {
  const hits: string[] = [];
  text.split("\n").forEach((line, index) => {
    const found = line.match(/^\s*(?:export\s+)?const\s+([A-Za-z_$][\w$]*)\s*(?::[^=]*)?=\s*(\d[\d_]*)\s*(?:as\s+const)?;/);
    if (found === null) return;
    const [, name, digits] = found;
    if (name === undefined || digits === undefined) return;
    const canonical = values.has(name) ? name : RESTATED_ALIASES[name];
    if (canonical !== undefined && values.get(canonical) === Number(digits.replace(/_/g, ""))) {
      hits.push(`${file}:${String(index + 1)}: ${name} = ${digits}`);
    }
  });
  return hits;
}

/** The `export const` and `export function` names of each `support` file that no file of `all` names but its declaration. */
export function unreadExports(support: ReadonlyMap<string, string>, all: ReadonlyMap<string, string>): string[] {
  const counts = new Map<string, number>();
  for (const text of all.values()) {
    for (const [word] of text.matchAll(/[A-Za-z_$][\w$]*/g)) counts.set(word, (counts.get(word) ?? 0) + 1);
  }
  const unread: string[] = [];
  for (const [file, text] of support) {
    for (const [, name] of text.matchAll(/^export (?:async )?(?:const|let|function) ([A-Za-z_$][\w$]*)/gm)) {
      if (name !== undefined && (counts.get(name) ?? 0) <= 1) unread.push(`${file}: ${name}`);
    }
  }
  return unread;
}

/** #9246: what puts a fixture account in a game, a lobby or the queue: the two POSTs, `enqueue` and a seat's socket. */
const TAKES_A_SEAT = /apiUrl\("\/api\/(?:rooms|queue)"\)|\benqueue\(|\bwsPlayer\(\{\s*action: "connect"/;
/** What frees it first: `cy.freeAccount`, or R144's reseed, which wipes every row. */
const FREES_ACCOUNTS = /\bcy\.freeAccount\(|apiUrl\(E2E_RESEED_PATH\)/;

/** #9246: the specs that take a seat and never free one, so they meet whatever game the specs before them left. */
export function unfreedSpecs(specs: ReadonlyMap<string, string>): string[] {
  return [...specs].filter(([, text]) => TAKES_A_SEAT.test(text) && !FREES_ACCOUNTS.test(text)).map(([file]) => file);
}

describe("#5269 e2e/support holds no copy of a web test id", () => {
  it("#5269 the scan finds a constant whose value the web exports, and only that one", () => {
    const text = 'export const LOBBY_LEAVE = "lobby-leave";\nexport const LOSS_POP = ".loss-pop";\n';
    expect(copiedTestids(text, new Set(["lobby-leave"]))).toEqual(['LOBBY_LEAVE = "lobby-leave"']);
  });

  it("#5269 no e2e/support constant restates a value the web's testids.ts files or contract.ts's testid export", async () => {
    const modules = tracked("apps/web/src", /\/testids\.ts$/);
    const exported = new Set<string>();
    for (const file of modules.keys()) {
      strings(await import(/* @vite-ignore */ join(ROOT, file)), exported);
    }
    const { testid } = await import("../game/contract.ts");
    strings(testid, exported);
    expect(exported.size).toBeGreaterThan(500);
    const copies = [...tracked("e2e/support", /\.ts$/)].flatMap(([file, text]) =>
      copiedTestids(text, exported).map((copy) => `${file}: ${copy}`),
    );
    expect(copies, "import these from the web's own testids.ts (or contract.ts's testid) instead").toEqual([]);
  });
});

describe("#9246 a networked spec starts from accounts in no game", () => {
  it("#9246 the scan finds a networked spec that frees no account", () => {
    const room = 'cy.request({ method: "POST", url: apiUrl("/api/rooms") });\n';
    const specs = new Map([
      ["room.cy.ts", room],
      ["queue.cy.ts", "enqueue(accounts.p1(), {});\n"],
      ["socket.cy.ts", 'cy.wsPlayer({\n  action: "connect",\n});\n'],
      ["freed.cy.ts", `cy.freeAccount(accounts.p1());\n${room}`],
      ["reseeded.cy.ts", `cy.request({ method: "POST", url: apiUrl(E2E_RESEED_PATH) });\n${room}`],
      ["hotseat.cy.ts", "cy.endTurn();\n"],
    ]);
    expect(unfreedSpecs(specs)).toEqual(["room.cy.ts", "queue.cy.ts", "socket.cy.ts"]);
  });

  it("#9246 every spec that opens a lobby, queues or connects a seat frees its accounts or reseeds first", () => {
    const specs = tracked("e2e/cypress/e2e", /\.cy\.ts$/);
    expect([...specs.values()].filter((text) => TAKES_A_SEAT.test(text)).length).toBeGreaterThan(10);
    expect(unfreedSpecs(specs), "call cy.freeAccount for each account in a beforeEach").toEqual([]);
  });
});

describe("#6539 no e2e spec restates an engine or server number", () => {
  it("#6539 the scan finds a planted same-name restatement", () => {
    const values = engineNumbers("export const HAND_CAP = 10;\nexport const UNIT_ZONES = 5;\n");
    const text = 'const READY = true;\nconst HAND_CAP = 10;\nconst ZONES = 5;\n';
    expect(restatedEngineNumbers("e2e/cypress/e2e/planted.cy.ts", text, values)).toEqual([
      "e2e/cypress/e2e/planted.cy.ts:2: HAND_CAP = 10",
      "e2e/cypress/e2e/planted.cy.ts:3: ZONES = 5",
    ]);
  });

  it("#6539 the scan passes an imported constant and a deliberate stand-in", () => {
    const values = engineNumbers(
      "export const HAND_CAP = 10;\nexport const HERO_HEALTH = 30;\nexport const PROMPT_CARD_OPTION_LIMIT = 4;\n",
    );
    const text = "const HAND_CAP = constants.HAND_CAP;\nconst HERO_HEALTH = 999;\nconst TESLA_DAMAGE = 4;\n";
    expect(restatedEngineNumbers("e2e/cypress/e2e/planted.cy.ts", text, values)).toEqual([]);
  });

  it("#6539 no spec restates an engine or server number", () => {
    const values = engineNumbers(
      readFileSync(join(ROOT, "apps/web/src/wire/engineConfig.ts"), "utf8"),
      readFileSync(join(ROOT, "apps/web/src/wire/serverConfig.ts"), "utf8"),
    );
    expect(values.size).toBeGreaterThan(100);
    const hits = [...tracked("e2e/cypress", /\.(ts|tsx)$/), ...tracked("e2e/support", /\.(ts|tsx)$/)].flatMap(
      ([file, text]) => restatedEngineNumbers(file, text, values),
    );
    expect(hits, "read the engine's constant instead of retyping its number").toEqual([]);
  });
});

describe("#8727 noteProblems tells a computed value from an unfilled placeholder", async () => {
  // Loaded by path: a static import brings e2e/support/types.ts's `Window` into the web's typecheck, against the web's own.
  const load = (file: string): Promise<unknown> => import(/* @vite-ignore */ join(ROOT, "e2e/support", file));
  const { noteProblems } = (await load("playthrough.ts")) as { noteProblems: (view: Element, where: string) => string[] };
  const { CARD_VALUE } = (await load("testids.ts")) as { CARD_VALUE: string };

  /** An inspect view printing `before`, then `value` as the face draws a computed value (RulesText.tsx). */
  function view(before: string, value?: string): HTMLElement {
    const root = document.createElement("div");
    root.append(before);
    if (value !== undefined) {
      const span = document.createElement("span");
      span.className = CARD_VALUE.slice(1);
      span.textContent = value;
      root.append(" ", span, " into both decks.");
    }
    return root;
  }
  const UNFILLED = ["here: the inspect view prints an unfilled value"];

  it.each(["{The Coin}", "{Radiant Warhero Token}", "{iKwzki}", "{7}", "{—}"])("#8727 passes the value %s", (value) => {
    expect(noteProblems(view("Shuffle the printed card", value), "here")).toEqual([]);
  });

  it.each(["{chance}", "{cards|card|cards}"])("#8727 reports the placeholder %s outside a value", (placeholder) => {
    expect(noteProblems(view(`Draw ${placeholder}.`), "here")).toEqual(UNFILLED);
    expect(noteProblems(view(`Draw ${placeholder}.`, "{The Coin}"), "here")).toEqual(UNFILLED);
  });

  it.each(["{undefined}", "{NaN}", "{{chance}}"])("#8727 reports the fault inside the value %s", (value) => {
    expect(noteProblems(view("Shuffle the printed card", value), "here")).toEqual(UNFILLED);
  });

  it("#8727 reports a card id inside a value", () => {
    expect(noteProblems(view("Shuffle the printed card", "{core-t-coin}"), "here")).toEqual([
      "here: the inspect view prints a card id",
    ]);
  });

  it("#8727 reports an empty view, and leaves the view it reads as it was", () => {
    expect(noteProblems(view(" "), "here")).toEqual(["here: the inspect view is empty"]);
    const read = view("Shuffle the printed card", "{The Coin}");
    const before = read.innerHTML;
    noteProblems(read, "here");
    expect(read.innerHTML).toBe(before);
  });
});

describe("#5269 every e2e/support export is read", () => {
  it("#5269 the scan finds an export no file names but its declaration", () => {
    const support = new Map([["e2e/support/x.ts", 'export const READ = "a";\nexport function unread(): void {}\n']]);
    const all = new Map([...support, ["e2e/cypress/e2e/01.cy.ts", "cy.get(READ);\n"]]);
    expect(unreadExports(support, all)).toEqual(["e2e/support/x.ts: unread"]);
  });

  it("#5269 no export of e2e/support/*.ts goes unread under e2e/", () => {
    const all = tracked("e2e", /\.(ts|tsx|js|mjs)$/);
    const support = new Map([...all].filter(([file]) => /^e2e\/support\/[^/]+\.ts$/.test(file)));
    expect(support.size).toBeGreaterThan(10);
    expect(unreadExports(support, all), "delete these, or use them").toEqual([]);
  });
});
