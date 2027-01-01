// R9600000: a first-time visitor whose browser reads English is offered the language of the country their connection
// comes from, in one line of Home's status row. The country only suggests: nothing switches without a press.
// `main.tsx` starts it once the first screen is drawn, and the row and its table arrive only with something to offer.

import { useSyncExternalStore, type ComponentType } from "react";

import { isLocaleChosenHere, isLocaleOfferDue, setLocale, SHOWN_LOCALES, subscribeLocale, type Locale } from "../i18n/i18n.ts";
import type { OfferedLocale } from "../i18n/offerTable.ts";
import { afterPageLoad, afterPaintAndIdle } from "../wasm/engineStart.ts";
import { COUNTRY_PATH } from "./countryPath.ts";
import { fetchWithTimeout } from "./fetchWithTimeout.ts";
import { currentPath, onNavigated, paths } from "./navigate.ts";
import { getStored, setStored } from "./storage.ts";

/** The longest the country is waited for: a later answer would put a line into a page that has long settled. */
export const COUNTRY_TIMEOUT_MS = 3_000;

/** Set once the offer is answered, either way, and then it never comes back. Settings' reset leaves it. */
export const OFFER_ANSWERED_KEY = "jackioh.locale.offerAnswered";

export type LanguageOffer = { tag: OfferedLocale; Row: ComponentType<{ tag: OfferedLocale }> };

let offer: LanguageOffer | null = null;
/** One request a page load. */
let asked = false;
/** An answer storage would not keep still holds for this page. */
let answered = false;
const listeners = new Set<() => void>();

function notify(): void {
  for (const listener of [...listeners]) listener();
}

function isAnswered(): boolean {
  return answered || getStored(OFFER_ANSWERED_KEY) !== null;
}

function rememberAnswer(): void {
  answered = true;
  setStored(OFFER_ANSWERED_KEY, "1");
}

/** The connection's country, or null: a failed, slow or unreadable answer is no country, with no retry and no report. */
async function readCountry(): Promise<string | null> {
  try {
    const { body } = await fetchWithTimeout(
      COUNTRY_PATH,
      { headers: { Accept: "application/json" } },
      COUNTRY_TIMEOUT_MS,
      async (response): Promise<unknown> => (response.ok ? await response.json() : null),
    );
    const country = (body as { country?: unknown } | null)?.country;
    return typeof country === "string" ? country : null;
  } catch {
    return null;
  }
}

/** Asks for the country where an offer is due (`isLocaleOfferDue`), and holds the offer it suggests, if any. */
export async function askForLanguageOffer(offered: readonly Locale[] = SHOWN_LOCALES): Promise<void> {
  if (asked || isAnswered() || !isLocaleOfferDue(offered)) return;
  asked = true;
  const country = await readCountry();
  if (country === null) return;
  try {
    const [{ default: Row }, { languageOfCountry }] = await Promise.all([
      import("../i18n/LanguageOffer.tsx"),
      import("../i18n/offerTable.ts"),
    ]);
    const tag = languageOfCountry(country, offered);
    // A language chosen while this was out has the last word.
    if (tag === null || !isLocaleOfferDue(offered)) return;
    offer = { tag, Row };
  } catch {
    // The row's chunk did not arrive: no offer.
    return;
  }
  notify();
}

/** Only Home draws the offer, so any other first screen sends no request: it waits for the first move Home. */
function askAtHome(): void {
  if (currentPath() === paths.landing) {
    void askForLanguageOffer();
    return;
  }
  const stop = onNavigated(() => {
    if (currentPath() !== paths.landing) return;
    stop();
    void askForLanguageOffer();
  });
}

/** Once per boot: `drawn` settles once the first screen is being drawn, and the ask waits for its paint and an idle moment. */
export function startLanguageOffer(drawn: Promise<unknown>): void {
  void drawn.then(() => {
    afterPageLoad(() => {
      afterPaintAndIdle(askAtHome);
    });
  });
}

/** Yes: switches, and is remembered once the switch happened; one that did not leaves the offer up. */
export async function acceptLanguageOffer(tag: Locale): Promise<void> {
  if ((await setLocale(tag)) === tag) rememberAnswer();
}

/** The ✕. */
export function declineLanguageOffer(): void {
  rememberAnswer();
  offer = null;
  notify();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  const unsubscribe = subscribeLocale(listener);
  // Another tab choosing the language already shown changes nothing there to hear of; added after `i18n.ts`'s own listener.
  window.addEventListener("storage", listener);
  return () => {
    listeners.delete(listener);
    unsubscribe();
    window.removeEventListener("storage", listener);
  };
}

/** The offer to draw: none once any language has been chosen, from whatever control. */
function shownOffer(): LanguageOffer | null {
  return isLocaleChosenHere() ? null : offer;
}

export function useLanguageOffer(): LanguageOffer | null {
  return useSyncExternalStore(subscribe, shownOffer, shownOffer);
}

export function resetLanguageOfferForTests(): void {
  offer = null;
  asked = false;
  answered = false;
  listeners.clear();
}
