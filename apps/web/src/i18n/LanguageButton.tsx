// The language button (#711, R711000): the top bar's control beside the settings gear. One click
// switches to the next of LOCALES, live. It stays only until the device has settled on its language
// (R1916000); settings' Language row is always there, and is the board's only one (R7329000). The tap always
// answers (R7681000): busy while the dictionary loads, and a notice when the switch did not happen.

import type { ReactElement } from "react";

import {
  isLocaleUnsaved,
  LOCALES,
  nextLocale,
  retryLocalePersist,
  setLocale,
  subscribeLocale,
  t,
  useLocale,
  useLocaleSettled,
  useLocaleSwitch,
} from "./i18n.ts";
import { useKeptNotice } from "../settings/StorageNotice.tsx";
import "../routes/top-bar.css";
import "./language.css";

export type LanguageButtonProps = {
  /** The top bar's, BackLink's and the landing's corner: the board draws none (R7329000). */
  placement: "nav";
};

export default function LanguageButton({ placement }: LanguageButtonProps): ReactElement | null {
  const locale = useLocale();
  const settled = useLocaleSettled();
  const { switching } = useLocaleSwitch();
  // R6984000: the notice when the device refused to keep this button's switch, with Try again.
  // The hook runs before the settled return, so the notice's subscription is already up while shown.
  const kept = useKeptNotice({
    subscribe: subscribeLocale,
    isUnsaved: isLocaleUnsaved,
    retryPersist: retryLocalePersist,
    testId: `storage-notice-language-${placement}`,
    retryTestId: `storage-retry-language-${placement}`,
  });
  if (settled) return null;
  const next = nextLocale(locale);
  return (
    <>
      <button
        type="button"
        // The top bar's control wears routes/top-bar.css.
        className={`language-button language-button--${placement} top-bar-button`}
        data-testid={`language-${placement}`}
        data-locale={locale}
        // WCAG 2.5.3 (#757): the name starts with the shown short name, so a voice user can say what they see.
        aria-label={`${LOCALES[locale].short}. ${t("Language: {name}. Switch to {next}.", { name: LOCALES[locale].name, next: LOCALES[next].name })}`}
        title={t("Language")}
        // R7681000: held while the dictionary loads, so a second tap is not a blind retry.
        disabled={switching !== null}
        aria-busy={switching !== null ? true : undefined}
        data-switching={switching ?? undefined}
        onClick={() => {
          // The write lands after the dictionary loads; the flag read then is that write's. A switch that did not happen wrote nothing.
          void setLocale(next).then((now) => {
            if (now === next) kept.afterWrite();
          });
        }}
      >
        <span lang={locale} aria-hidden="true">
          {LOCALES[locale].short}
        </span>
      </button>
      <LanguageSwitchStatus testIdSuffix={placement} />
      {kept.notice}
    </>
  );
}

/** R7681000: the switching status while the dictionary loads and the notice when the switch did not happen, worded when drawn. */
export function LanguageSwitchStatus({ testIdSuffix }: { testIdSuffix: string }): ReactElement | null {
  const locale = useLocale();
  const { switching, failed } = useLocaleSwitch();
  if (switching !== null) {
    return (
      <span className="language-switching" role="status" data-testid={`language-switching-${testIdSuffix}`}>
        {t("Switching to {name}…", { name: LOCALES[switching].name })}
      </span>
    );
  }
  if (failed === null) return null;
  return (
    <p className="notice language-switch-failed" role="status" data-testid={`language-switch-failed-${testIdSuffix}`}>
      {t("Could not switch to {name}, so the screens stay in {current}. Try again.", { name: LOCALES[failed].name, current: LOCALES[locale].name })}
    </p>
  );
}
