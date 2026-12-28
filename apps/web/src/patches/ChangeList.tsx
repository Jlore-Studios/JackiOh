// What one patch did to one card (R388, R507), a value in R432's cost style. New words are bold and
// underlined as R277 marks a Radiant face (not color alone), but teal with a double underline, never R277's
// gold nor R279's dotted line. A screen reader hears "new:" and "removed:" (patches.css), since not every
// one announces `<ins>` and `<del>`.

import type { ReactElement, ReactNode } from "react";

import { readerComma, readerKeyword, readerName, readerNameOf, readerTerms } from "../cards/chinese.ts";
import type { Utf16Range as TextRange } from "../wire/generated/Utf16Range.ts";
import { DEFAULT_LOCALE, getLocale, t } from "../i18n/i18n.ts";
import { NONE, NOT_RECORDED, type CardDelta, type FieldChange, type NamedCard, type TextChange, type ValueChange } from "./diff.ts";
import { patchTestid } from "./testids.ts";

export function MarkedText({
  text,
  ranges,
  kind,
}: {
  text: string;
  ranges: readonly TextRange[];
  kind: "added" | "removed";
}): ReactElement {
  const out: ReactNode[] = [];
  let at = 0;
  ranges.forEach((range, n) => {
    if (range.start > at) out.push(text.slice(at, range.start));
    const words = text.slice(range.start, range.end);
    out.push(
      kind === "added" ? (
        <ins key={n} className="patch-mark" data-mark="patch">
          {words}
        </ins>
      ) : (
        <del key={n} className="patch-cut" data-mark="patch-removed">
          {words}
        </del>
      ),
    );
    at = range.end;
  });
  if (at < text.length) out.push(text.slice(at));
  return <>{out}</>;
}

export function TextChangeView({ change }: { change: TextChange }): ReactElement {
  return (
    <span className="patch-text">
      {change.after === "" ? (
        <span className="patch-text__now patch-text__none">{t("No text")}</span>
      ) : (
        <span className="patch-text__now">
          <MarkedText text={change.after} ranges={change.added} kind="added" />
        </span>
      )}
      {change.removed.length === 0 ? null : (
        <span className="patch-text__was">
          <span className="patch-text__tag">{t("Was")}</span>{" "}
          <MarkedText text={change.before} ranges={change.removed} kind="removed" />
        </span>
      )}
    </span>
  );
}

/** The arrow is spoken as "becomes". */
export function ValueFlow({ before, after }: { before: string; after: string }): ReactElement {
  return (
    <span className="patch-values">
      <span className="patch-values__was">{before}</span>
      <span className="patch-values__arrow" aria-hidden="true">
        {" → "}
      </span>
      <span className="patch-sr"> {t("becomes")} </span>
      <span className="patch-values__now">{after}</span>
    </span>
  );
}

/** The plain words a value change can hold (diff.ts), which the reader's language has entries for. */
const VALUE_WORDS: ReadonlySet<string> = new Set([NONE, NOT_RECORDED, "yes", "no", "printed", "the base face, doubled"]);

function pick(table: Readonly<Record<string, string>> | undefined, word: string): string {
  return table !== undefined && Object.hasOwn(table, word) ? (table[word] ?? word) : word;
}

function listOf(text: string, word: (item: string) => string): string {
  if (text === NONE) return t(text);
  return text
    .split(", ")
    .map(word)
    .join(readerComma());
}

/** The frame's words in the reader's language, the data as it is. */
function valueOf(field: string, text: string): string {
  const terms = readerTerms();
  switch (field) {
    case "name":
      return text;
    case "cost":
    case "set":
      return t(text);
    case "type":
    case "base.type":
    case "radiant.type":
      return pick(terms?.types, text);
    case "rarity":
    case "printedRarity":
      return text === NONE ? t(text) : pick(terms?.rarities, text);
    case "tags":
      return listOf(text, (item) => pick(terms?.tags, item));
    case "base.keywords":
    case "radiant.keywords":
      return listOf(text, readerKeyword);
    default:
      return VALUE_WORDS.has(text) ? t(text) : text;
  }
}

/** R711000: the named cards as a reader of another language reads them; an empty side keeps its word for none. */
function cardNames(cards: readonly NamedCard[], english: string): string {
  if (cards.length === 0) return t(english);
  return cards.map((card) => (card.def === undefined ? readerNameOf(card.id, card.id) : readerName(card.def))).join(readerComma());
}

/** A value change's two sides as the reader reads them. */
function sidesOf(change: ValueChange): { before: string; after: string } {
  if (change.cards === undefined || getLocale() === DEFAULT_LOCALE) {
    return { before: valueOf(change.field, change.before), after: valueOf(change.field, change.after) };
  }
  const before = cardNames(change.cards.before, change.before);
  const after = cardNames(change.cards.after, change.after);
  // A card renamed in English alone reads the same in that language: the English names show what changed.
  return before === after ? { before: change.before, after: change.after } : { before, after };
}

export function changeSummary(change: FieldChange): string {
  if (change.kind === "text") return t("{label} changed", { label: t(change.label) });
  const { before, after } = sidesOf(change);
  return `${t(change.label)}${t(": ")}${before} → ${after}`;
}

function ChangeLine({ change }: { change: FieldChange }): ReactElement {
  return (
    <li className="patch-change" data-testid={patchTestid.change} data-field={change.field} data-kind={change.kind}>
      <span className="patch-change__label">{t(change.label)}</span>
      {change.kind === "text" ? <TextChangeView change={change} /> : <ValueFlow {...sidesOf(change)} />}
    </li>
  );
}

export function ChangeList({ delta }: { delta: CardDelta }): ReactElement {
  if (delta.kind === "added") return <p className="patch-change-note">{t("Added in this patch.")}</p>;
  if (delta.kind === "removed") return <p className="patch-change-note">{t("Removed in this patch.")}</p>;
  return (
    <ul className="patch-changes">
      {delta.changes.map((change) => (
        <ChangeLine key={change.field} change={change} />
      ))}
    </ul>
  );
}
