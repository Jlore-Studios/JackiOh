// E36: a card's lines of code, in the inspect overlays' meta and state notes ("27 lines of code").

import { codeLinesWord } from "../../game/countWords.ts";

export function locWords(loc: number): string {
  return codeLinesWord(loc);
}
