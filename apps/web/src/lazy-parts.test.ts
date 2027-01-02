// #9582: a lazy part whose code does not arrive throws where it is drawn, and with no error boundary above it
// React removes the whole app. Every `<Suspense>`, `lazy()` part and `routeChunk` `Screen` drawn in a non-test
// source therefore has `PanelErrorBoundary` or `RouteErrorBoundary` above it in the same file, or a row in
// COVERED_ELSEWHERE that says why it is safe.

import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import ts from "typescript";
import { describe, expect, it } from "vitest";

const SRC = dirname(fileURLToPath(import.meta.url));

const BOUNDARIES: ReadonlySet<string> = new Set(["PanelErrorBoundary", "RouteErrorBoundary"]);

/** `draws` names what the file draws with no boundary of its own: the tag as written. */
const COVERED_ELSEWHERE: readonly { file: string; draws: readonly string[]; why: string }[] = [
  {
    file: "inbox/InboxBell.tsx",
    draws: ["Suspense", "inboxPanelChunk.Screen"],
    why: "the bell is mounted by a screen (the top bar and the front screen), so the route's boundary takes it (#9059)",
  },
  {
    file: "battlegrounds/BattlegroundsRoutes.tsx",
    draws: ["game.Screen", "leaderboard.Screen"],
    why: "drawn by the app's `/battlegrounds` routes alone, inside the route's boundary",
  },
  {
    file: "jlards/JlardsRoutes.tsx",
    draws: ["practice.Screen"],
    why: "drawn by the app's `/jlards` routes alone, inside the route's boundary",
  },
  {
    file: "routes/statsRoute.tsx",
    draws: ["battlegrounds.Screen", "dungeon.Screen"],
    why: "each is the whole of `/stats` while its tab is shown, a route",
  },
  {
    file: "routes/DevButton.tsx",
    draws: ["Suspense", "DevTools"],
    why: "the shell makes the button but a screen's top bar mounts it, never over a board, so the route's boundary takes it",
  },
  {
    file: "routes/landing.tsx",
    draws: ["Suspense", "CardDetailDialog"],
    why: "the front screen is a route",
  },
  {
    file: "stats/PlayerStatsCard.tsx",
    draws: ["Suspense", "TableShowcase"],
    why: "drawn by the front screen alone, a route",
  },
  {
    file: "game/LeanSetPickerLazy.tsx",
    draws: ["Suspense", "Picker"],
    why: "its import cannot reject: a failure draws nothing",
  },
  {
    file: "puzzles/InfiniteScreen.tsx",
    draws: ["source.Screen"],
    why: "a source's screen is no lazy part: each game's waits for its board in `LazyPuzzleBoard.tsx` and draws the failure",
  },
  {
    file: "puzzles/DailyScreen.tsx",
    draws: ["source.Screen"],
    why: "as Infinite's",
  },
  {
    file: "puzzles/HallScreen.tsx",
    draws: ["source.Screen"],
    why: "as Infinite's",
  },
  {
    file: "puzzles/boardChunk.ts",
    draws: ["chunk.Screen"],
    why: "a board is drawn only once its code has arrived (`BoardPart.arrived`)",
  },
  {
    file: "main.tsx",
    draws: ["ConsentPrompt", "GlitchPath", "GuestGate", "NotFoundPlay", "UsernamePrompt"],
    why: "the 404's parts, the gate's consent screen, its name's and its guests': `NotFound` and `Gated` are drawn only among `route`'s screens, inside the route's boundary",
  },
];

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "test" || name === "pkg" ? [] : sources(path);
    return /\.tsx?$/u.test(name) && !/\.test\./u.test(name) && !name.endsWith(".d.ts") ? [path] : [];
  });
}

function parse(file: string, text: string): ts.SourceFile {
  return ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, file.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
}

function walk(node: ts.Node, visit: (node: ts.Node) => void): void {
  visit(node);
  ts.forEachChild(node, (child) => {
    walk(child, visit);
  });
}

function some(node: ts.Node, test: (node: ts.Node) => boolean): boolean {
  let found = false;
  walk(node, (child) => {
    found ||= test(child);
  });
  return found;
}

const isScreen = (node: ts.Node): boolean => ts.isPropertyAccessExpression(node) && node.name.text === "Screen";
const isLazyCall = (node: ts.Node): boolean =>
  ts.isCallExpression(node) && (node.expression.getText() === "lazy" || node.expression.getText() === "React.lazy");

/** The names a file binds to a lazy part: `lazy(…)`, or a chunk's `.Screen`; and those of them it exports. */
function lazyNames(source: ts.SourceFile): { local: Set<string>; exported: Set<string> } {
  const local = new Set<string>();
  const exported = new Set<string>();
  walk(source, (node) => {
    if (!ts.isVariableDeclaration(node) || node.initializer === undefined || !ts.isIdentifier(node.name)) return;
    const value = node.initializer;
    // A function that draws a `.Screen` is not itself the lazy part: the draw inside it is found on its own.
    if (ts.isArrowFunction(value) || ts.isFunctionExpression(value)) return;
    if (!isLazyCall(value) && !some(value, isScreen)) return;
    // `const route = (() => …)()` draws its parts as JSX, and holds no component.
    if (ts.isCallExpression(value) && !isLazyCall(value)) return;
    local.add(node.name.text);
    const statement = node.parent.parent;
    if (ts.isVariableStatement(statement) && statement.modifiers?.some((modifier) => modifier.kind === ts.SyntaxKind.ExportKeyword)) {
      exported.add(node.name.text);
    }
  });
  return { local, exported };
}

/** Whether a boundary is above `node`: as a JSX ancestor, or around every use of the variable that holds it. */
function covered(node: ts.Node, source: ts.SourceFile, seen: ReadonlySet<string> = new Set()): boolean {
  for (let at: ts.Node | undefined = node.parent; at !== undefined; at = at.parent) {
    if (ts.isJsxElement(at) && BOUNDARIES.has(at.openingElement.tagName.getText(source))) return true;
    // `main.tsx`: the screens are `route`'s value, and `{route}` sits inside the boundary.
    if (ts.isVariableDeclaration(at) && ts.isIdentifier(at.name) && !seen.has(at.name.text)) {
      const name = at.name.text;
      const uses: ts.Node[] = [];
      walk(source, (child) => {
        if (ts.isJsxExpression(child) && child.expression !== undefined && ts.isIdentifier(child.expression) && child.expression.text === name) {
          uses.push(child);
        }
      });
      if (uses.length > 0 && uses.every((use) => covered(use, source, new Set([...seen, name])))) return true;
    }
  }
  return false;
}

type Draw = { file: string; at: string; name: string };

/** Every lazy part one file draws with no boundary above it. `imported` are lazy parts it takes from other files. */
function bareDraws(file: string, source: ts.SourceFile, imported: ReadonlySet<string> = new Set()): Draw[] {
  const names = new Set([...lazyNames(source).local, ...imported]);
  const out: Draw[] = [];
  const isLazyPart = (name: string): boolean => name === "Suspense" || name.endsWith(".Screen") || names.has(name);
  const note = (node: ts.Node, name: string): void => {
    if (covered(node, source)) return;
    const line = source.getLineAndCharacterOfPosition(node.getStart(source)).line + 1;
    out.push({ file, at: `${file}:${String(line)}`, name });
  };
  walk(source, (node) => {
    if (ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node)) {
      const name = node.tagName.getText(source);
      if (isLazyPart(name)) note(node, name);
    } else if (ts.isCallExpression(node) && node.expression.getText(source).endsWith("createElement")) {
      const name = node.arguments[0]?.getText(source) ?? "";
      if (isLazyPart(name)) note(node, name);
    }
  });
  return out;
}

/** Only a file with one of these words can bind or draw a lazy part of its own, so the rest are not parsed. */
const OWN_LAZY = /\blazy\b|\.Screen\b|Suspense/u;

function scan(): Draw[] {
  const texts = new Map(sources(SRC).map((path) => [path, readFileSync(path, "utf8")]));
  const own = new Map(
    [...texts].filter(([, text]) => OWN_LAZY.test(text)).map(([path, text]) => [path, parse(path, text)]),
  );
  const exported = new Map([...own].map(([path, source]) => [path, lazyNames(source).exported]));
  const shared = [...exported.values()].flatMap((names) => [...names]);
  return [...texts].flatMap(([path, text]) => {
    // A file with none of the words still draws a lazy part when it imports one by name.
    const source = own.get(path) ?? (shared.some((name) => text.includes(name)) ? parse(path, text) : undefined);
    if (source === undefined) return [];
    const imported = new Set<string>();
    for (const statement of source.statements) {
      if (!ts.isImportDeclaration(statement) || !ts.isStringLiteral(statement.moduleSpecifier)) continue;
      const bindings = statement.importClause?.namedBindings;
      if (bindings === undefined || !ts.isNamedImports(bindings)) continue;
      const from = exported.get(resolve(dirname(path), statement.moduleSpecifier.text));
      for (const element of bindings.elements) {
        if (from?.has((element.propertyName ?? element.name).text)) imported.add(element.name.text);
      }
    }
    return bareDraws(relative(SRC, path).replaceAll("\\", "/"), source, imported);
  });
}

const rows = (draws: readonly Draw[]): string[] => draws.map((draw) => `${draw.at} <${draw.name}>`);

describe("#9582 lazy parts", () => {
  it("#9582 every lazy part is drawn inside an error boundary", () => {
    const draws = scan();
    const listed = (draw: Draw): boolean => COVERED_ELSEWHERE.some((row) => row.file === draw.file && row.draws.includes(draw.name));
    expect(rows(draws.filter((draw) => !listed(draw)))).toEqual([]);
    // A row that matches nothing is stale.
    const stale = COVERED_ELSEWHERE.flatMap((row) =>
      row.draws.filter((name) => !draws.some((draw) => draw.file === row.file && draw.name === name)).map((name) => `${row.file} <${name}>`),
    );
    expect(stale).toEqual([]);
  });

  it("#9582 the check reports a lazy part with no boundary, and passes one with it", () => {
    const check = (text: string): string[] => bareDraws("a.tsx", parse("a.tsx", text)).map((draw) => draw.name);
    const parts = `const Panel = lazy(() => import("./Panel.tsx"));
      const Screen = chunk.Screen;`;

    expect(check(`${parts} export const A = () => <Suspense fallback={null}><Panel /><Screen /><other.Screen /></Suspense>;`)).toEqual([
      "Suspense",
      "Panel",
      "Screen",
      "other.Screen",
    ]);
    expect(check(`${parts} export const A = () => createElement(chunk.Screen, {});`)).toEqual(["chunk.Screen"]);
    expect(check(`${parts} export const A = () => <PanelErrorBoundary><Suspense><Panel /></Suspense></PanelErrorBoundary>;`)).toEqual([]);
    expect(check(`${parts} const route = pick(<Panel />); export const A = () => <RouteErrorBoundary>{route}</RouteErrorBoundary>;`)).toEqual([]);
    // One use outside the boundary is one too many.
    expect(
      check(`${parts} const route = pick(<Panel />); export const A = () => <><RouteErrorBoundary>{route}</RouteErrorBoundary>{route}</>;`),
    ).toEqual(["Panel"]);
  });
});
