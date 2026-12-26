// R9232000: what a Chinese twin's address (`/zh-cn/…`) does to the reader's language. The boot reads Chinese there whatever
// the device chose, and saves nothing; when the language becomes another one, or a move lands on such an address while it is,
// the address loses its prefix in place, so no English stands under a Chinese address. `main.tsx` calls `bootLocale`.

import { countLocaleVisit, getLocale, initLocale, subscribeLocale, type Locale } from "../i18n/i18n.ts";
import { dropChinesePrefix, holdPrefixTo, isChineseAddress } from "./navigate.ts";

/** The language a prefixed address reads in. */
export const ADDRESS_LOCALE: Locale = "zh-CN";

/** Keeps a prefixed address to its language from now on. Returns the release. */
export function watchAddressLanguage(): () => void {
  const release = holdPrefixTo(() => getLocale() === ADDRESS_LOCALE);
  // A change alone drops the prefix: a dictionary that did not load at boot leaves it, so a reload tries Chinese again.
  let last = getLocale();
  const unsubscribe = subscribeLocale(() => {
    const now = getLocale();
    if (now === last) return;
    last = now;
    if (now !== ADDRESS_LOCALE) dropChinesePrefix();
  });
  return () => {
    release();
    unsubscribe();
  };
}

/** Once per boot, before the first render: resolves once the language's dictionary is in. */
export function bootLocale(): Promise<Locale> {
  const addressed = isChineseAddress();
  watchAddressLanguage();
  if (addressed) {
    // R1916000: not a boot on the device's language, so it is not counted and the language button stays.
    return initLocale(ADDRESS_LOCALE);
  }
  countLocaleVisit();
  return initLocale();
}
