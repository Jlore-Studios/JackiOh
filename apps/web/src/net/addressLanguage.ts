// R9232000: what a Chinese twin's address (`/zh-cn/…`) does to the reader's language. The boot reads Chinese there whatever
// the device chose, and saves nothing; when the language becomes another one, or a move lands on such an address while it is,
// the address loses its prefix in place, so no English stands under a Chinese address. `main.tsx` calls `bootLocale`,
// which also tries again for a start's language that did not load (R9564000), at any address.

import { pageWake } from "../game/net.ts";
import {
  countLocaleVisit,
  getLocale,
  initLocale,
  isStartLocaleOwed,
  retryStartLocale,
  subscribeLocale,
  type Locale,
} from "../i18n/i18n.ts";
import { dropChinesePrefix, holdPrefixTo, isChineseAddress } from "./navigate.ts";

/** The language a prefixed address reads in. */
export const ADDRESS_LOCALE: Locale = "zh-CN";

/** Keeps a prefixed address to its language from now on. Returns the release. */
export function watchAddressLanguage(): () => void {
  const release = holdPrefixTo(() => getLocale() === ADDRESS_LOCALE);
  // A change alone drops the prefix: a dictionary that did not load at boot leaves it, for the later tries and a reload.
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

/**
 * R9564000: the waits before the timed tries of a start's language that did not load, each counted from the failure
 * before it. After the last, only a wake (`pageWake`) makes a try.
 */
export const START_RETRY_WAITS_MS: readonly number[] = [3_000, 10_000, 30_000];

/** Tries until the language is in or anything is chosen. A wake brings the waiting try forward; during a try it does nothing. */
function keepTrying(): void {
  let tried = 0;
  let trying = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const schedule = (): void => {
    const wait = START_RETRY_WAITS_MS[tried];
    if (wait !== undefined) timer = setTimeout(attempt, wait);
  };
  const attempt = (): void => {
    if (trying) return;
    clearTimeout(timer);
    trying = true;
    tried += 1;
    void retryStartLocale().then(() => {
      trying = false;
      if (isStartLocaleOwed()) schedule();
    });
  };
  const stopWake = pageWake(attempt);
  const unsubscribe = subscribeLocale(() => {
    if (isStartLocaleOwed()) return;
    clearTimeout(timer);
    stopWake();
    unsubscribe();
  });
  schedule();
}

/**
 * Once per boot, before the first render: resolves once the language's dictionary is in, or has failed to load. A
 * failed one is tried again behind the page (R9564000): nothing waits on it.
 */
export async function bootLocale(): Promise<Locale> {
  const addressed = isChineseAddress();
  watchAddressLanguage();
  // R1916000: a boot at a prefixed address is not one on the device's language, so it is not counted and the language button stays.
  if (!addressed) countLocaleVisit();
  const locale = await initLocale(addressed ? ADDRESS_LOCALE : undefined);
  if (isStartLocaleOwed()) keepTrying();
  return locale;
}
