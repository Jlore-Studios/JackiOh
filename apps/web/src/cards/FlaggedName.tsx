// R9598000: words outside a face that print the name of a card flagged Chinese (R1301).

import type { ReactElement } from "react";

import { flaggedLang } from "./model.ts";

/** `text` with the flagged card's `name` in it marked Simplified Chinese; the rest keeps the reader's language. `null` when no name in it is flagged. */
export function FlaggedName({ text, name }: { text: string; name: string | null }): ReactElement {
  const at = name === null || name === "" ? -1 : text.indexOf(name);
  if (name === null || at === -1) return <>{text}</>;
  return (
    <>
      {text.slice(0, at)}
      <span lang={flaggedLang(true)}>{name}</span>
      {text.slice(at + name.length)}
    </>
  );
}
