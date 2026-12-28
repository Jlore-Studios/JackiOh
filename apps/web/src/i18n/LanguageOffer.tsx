// R9600000: the one line a first-time visitor is offered their country's language in, written in that language, with
// Yes and No thanks. It sits in the menus' status row, in the page's flow, so it covers nothing, and takes no focus.
// Drawn as the status row's other notices are (routes/game-banner.css); its chunk loads only with an offer to make.

import type { ReactElement } from "react";

import { acceptLanguageOffer, declineLanguageOffer } from "../net/languageOffer.ts";
import { LanguageSwitchStatus } from "./LanguageButton.tsx";
import { useLocaleSettled, useLocaleSwitch } from "./i18n.ts";
import { OFFERS, type OfferedLocale } from "./offerTable.ts";
import "../routes/game-banner.css";
import "./language.css";

export const languageOfferTestid = {
  row: "language-offer",
  yes: "language-offer-yes",
  no: "language-offer-no",
} as const;

export default function LanguageOfferRow({ tag }: { tag: OfferedLocale }): ReactElement {
  const settled = useLocaleSettled();
  const switching = useLocaleSwitch().switching !== null;
  const words = OFFERS[tag];
  return (
    <>
      <section className="notice game-banner language-offer" data-testid={languageOfferTestid.row} data-locale={tag} lang={tag} aria-label={words.line}>
        <p className="game-banner__text language-offer__line">{words.line}</p>
        <button
          type="button"
          className="game-banner__action button-secondary"
          data-testid={languageOfferTestid.no}
          disabled={switching}
          onClick={declineLanguageOffer}
        >
          {words.no}
        </button>
        <button
          type="button"
          className="game-banner__action button-primary"
          data-testid={languageOfferTestid.yes}
          disabled={switching}
          aria-busy={switching ? true : undefined}
          onClick={() => {
            void acceptLanguageOffer(tag);
          }}
        >
          {words.yes}
        </button>
      </section>
      {/* R7681000: until the device settles, the language button says a switch did not happen. */}
      {settled ? <LanguageSwitchStatus testIdSuffix="offer" /> : null}
    </>
  );
}
