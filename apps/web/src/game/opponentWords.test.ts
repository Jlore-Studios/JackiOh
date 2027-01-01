// The one opponent-owes-a-pick line (#10676): every waiting notice reads it off the
// helper, so the prompt scrims and the series picker never read two ways at once.

import { readFileSync } from "node:fs";
import { dirname, relative } from "node:path";
import { fileURLToPath } from "node:url";

import ts from "typescript";
import { afterEach, describe, expect, it } from "vitest";

import { resetLocaleForTests, setLocale, t } from "../i18n/i18n.ts";
import { opponentChoosingWords } from "./opponentWords.ts";

afterEach(resetLocaleForTests);

const CHOOSING = "Your opponent is choosing…";
const WAITING = "Waiting for your opponent…";

describe("opponentWords (#10676)", () => {
  it("returns the choosing line", () => {
    expect(opponentChoosingWords()).toBe(CHOOSING);
  });

  it("reads the locale at call time", async () => {
    await setLocale("zh-CN");
    expect(opponentChoosingWords()).toBe(t(CHOOSING));
    expect(t(CHOOSING)).toBe("对手正在选择…");
  });
});

// The hold on the rule above: neither wording lives as a `t()` literal outside the
// helper. The sources are parsed with the TypeScript compiler, as `placeWords.test.ts`
// parses, and the match is on the exact literal, never a substring, so the Rematch
// screen's combined offer sentences keep their words.

const SRC = dirname(dirname(fileURLToPath(import.meta.url)));

/** A `t()` literal of one of the two wordings, and where it sits. */
type Site = {
  file: string;
  line: number;
  text: string;
};

/** The string literals a `t()` call's first argument holds, through parentheses and `?:`/`??`/`||`. */
function literals(node: ts.Expression): (ts.StringLiteral | ts.NoSubstitutionTemplateLiteral)[] {
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return [node];
  if (ts.isParenthesizedExpression(node)) return literals(node.expression);
  if (ts.isConditionalExpression(node)) return [...literals(node.whenTrue), ...literals(node.whenFalse)];
  if (
    ts.isBinaryExpression(node) &&
    (node.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken || node.operatorToken.kind === ts.SyntaxKind.BarBarToken)
  ) {
    return [...literals(node.left), ...literals(node.right)];
  }
  return [];
}

/** Every `t()` literal of `text` that is exactly one of the two wordings. */
function sitesIn(file: string, text: string): Site[] {
  const options = { languageVersion: ts.ScriptTarget.Latest, jsDocParsingMode: ts.JSDocParsingMode.ParseNone };
  const parsed = ts.createSourceFile(file, text, options, false, file.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  const out: Site[] = [];
  const visit = (node: ts.Node): void => {
    if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) return;
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && node.expression.text === "t") {
      const first = node.arguments[0];
      for (const literal of first === undefined ? [] : literals(first)) {
        if (literal.text !== CHOOSING && literal.text !== WAITING) continue;
        const line = parsed.getLineAndCharacterOfPosition(literal.getStart(parsed)).line + 1;
        out.push({ file, line, text: literal.text });
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(parsed);
  return out;
}

const HELPER = "game/opponentWords.ts";
const CALLERS = ["game/Prompt.tsx", "game/OpponentChoice.tsx", "routes/SeriesPicker.tsx"] as const;

function allSites(): Site[] {
  return [HELPER, ...CALLERS].flatMap((file) => {
    const text = readFileSync(`${SRC}/${file}`, "utf8");
    return sitesIn(relative(SRC, `${SRC}/${file}`), text);
  });
}

describe("the opponent-words scan (#10676)", () => {
  it("keeps both literals in the helper alone", () => {
    const sites = allSites();
    const waiting = sites.filter((site) => site.text === WAITING);
    expect(waiting.map((site) => `${site.file}:${String(site.line)}`)).toEqual([]);
    const choosing = sites.filter((site) => site.text === CHOOSING);
    expect(choosing.map((site) => `${site.file}:${String(site.line)}`)).toEqual(
      choosing.map((site) => `${HELPER}:${String(site.line)}`),
    );
    expect(choosing).toHaveLength(1);
  });

  // Text outside the client that quotes the notice: the app's contract, the browser spec of the
  // mulligan wait (which runs daily, after a merge) and R338's note on the series pick.
  it.each(["apps/web/README.md", "e2e/cypress/e2e/20-mulligan-concede-draw.cy.ts", "spec/rulings/R0338.md"])(
    "%s quotes the helper's line, not the old one",
    (file) => {
      const text = readFileSync(`${SRC}/../../../${file}`, "utf8");
      expect(text).toContain(`"${CHOOSING}"`);
      expect(text).not.toContain(`"${WAITING}"`);
    },
  );
});
