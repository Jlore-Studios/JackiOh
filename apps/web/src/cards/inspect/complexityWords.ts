// R5558000: a card's complexity level, in the inspect overlays' meta and state notes ("Simple").
// The level comes from the face model, never recomputed here (CLAUDE.md rule 9).

import { t } from "../../i18n/i18n.ts";
import type { Complexity } from "../../wire/generated/Complexity.ts";

export function complexityWords(level: Complexity): string {
  switch (level) {
    case "Simple":
      return t("Simple");
    case "Standard":
      return t("Standard");
    case "Involved":
      return t("Involved");
    case "Complicated":
      return t("Complicated");
    case "Busted":
      return t("Busted");
  }
}
