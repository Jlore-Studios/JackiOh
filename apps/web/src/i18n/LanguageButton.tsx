// The language button (#711, R711000): the top bar's control beside the settings gear. It opens a list of the languages
// that are on, each in its own words (R9598000), and a pick switches live. It stays only until the device has settled on
// its language (R1916000); settings' Language row is always there, and is the board's only one (R7329000). The pick
// always answers (R7681000): busy while the dictionary loads, and a notice when the switch did not happen.

import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactElement,
  type RefObject,
} from "react";
import { createPortal } from "react-dom";

import {
  isLocaleUnsaved,
  LOCALES,
  retryLocalePersist,
  setLocale,
  SHOWN_LOCALES,
  subscribeLocale,
  t,
  useLocale,
  useLocaleSettled,
  useLocaleSwitch,
  type Locale,
} from "./i18n.ts";
import { useKeptNotice } from "../settings/StorageNotice.tsx";
import { useModalKeys } from "../together/modalKeys.ts";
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
  const button = useRef<HTMLButtonElement>(null);
  const menuId = useId();
  const [open, setOpen] = useState(false);
  // Counts the button's own switches that have ended, so the focus the busy button lost comes back to it.
  const [ended, setEnded] = useState(0);
  // R6984000: the notice when the device refused to keep this button's switch, with Try again.
  // The hook runs before the settled return, so the notice's subscription is already up while shown.
  const kept = useKeptNotice({
    subscribe: subscribeLocale,
    isUnsaved: isLocaleUnsaved,
    retryPersist: retryLocalePersist,
    testId: `storage-notice-language-${placement}`,
    retryTestId: `storage-retry-language-${placement}`,
  });
  const close = useCallback((): void => {
    setOpen(false);
  }, []);
  useEffect(() => {
    const active = document.activeElement;
    if (ended > 0 && (active === null || active === document.body)) button.current?.focus({ preventScroll: true });
  }, [ended]);
  if (settled) return null;
  return (
    <>
      <button
        ref={button}
        type="button"
        // The top bar's control wears routes/top-bar.css.
        className={`language-button language-button--${placement} top-bar-button`}
        data-testid={`language-${placement}`}
        data-locale={locale}
        // WCAG 2.5.3 (#757): the name starts with the shown short name, so a voice user can say what they see.
        aria-label={`${LOCALES[locale].short}. ${t("Language: {name}", { name: LOCALES[locale].name })}`}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        title={t("Language")}
        // R7681000: held while the dictionary loads, so a second tap is not a blind retry.
        disabled={switching !== null}
        aria-busy={switching !== null ? true : undefined}
        data-switching={switching ?? undefined}
        onClick={() => {
          setOpen((was) => !was);
        }}
      >
        <span lang={locale} aria-hidden="true">
          {LOCALES[locale].short}
        </span>
      </button>
      {open && switching === null
        ? createPortal(
            <LanguageMenu
              id={menuId}
              locale={locale}
              opener={button}
              testId={`language-menu-${placement}`}
              onClose={close}
              onPick={(next) => {
                close();
                if (next === locale) return;
                // The write lands after the dictionary loads; the flag read then is that write's. A switch that did not happen wrote nothing.
                void setLocale(next).then((now) => {
                  if (now === next) kept.afterWrite();
                  setEnded((count) => count + 1);
                });
              }}
            />,
            document.body,
          )
        : null}
      <LanguageSwitchStatus testIdSuffix={placement} />
      {kept.notice}
    </>
  );
}

type LanguageMenuProps = {
  id: string;
  locale: Locale;
  opener: RefObject<HTMLButtonElement | null>;
  testId: string;
  onClose: () => void;
  onPick: (locale: Locale) => void;
};

/**
 * R9598000: the languages that are on, in a layer of its own under the button, portalled so that the bar's layout neither
 * clips nor counts it. Escape, Back and a press outside close it; `useModalKeys` moves the focus in and gives it back.
 */
function LanguageMenu({ id, locale, opener, testId, onClose, onPick }: LanguageMenuProps): ReactElement {
  const menu = useRef<HTMLUListElement>(null);
  const current = useRef<HTMLButtonElement>(null);
  useModalKeys(menu, onClose, current);

  useLayoutEffect(() => {
    const place = (): void => {
      const list = menu.current;
      const from = opener.current?.getBoundingClientRect();
      if (list === null || from === undefined) return;
      list.style.setProperty("--language-menu-top", `${from.bottom}px`);
      list.style.setProperty("--language-menu-right", `${document.documentElement.clientWidth - from.right}px`);
    };
    place();
    window.addEventListener("resize", place);
    window.addEventListener("scroll", place, true);
    return () => {
      window.removeEventListener("resize", place);
      window.removeEventListener("scroll", place, true);
    };
  }, [opener]);

  useEffect(() => {
    const onPress = (event: PointerEvent): void => {
      const target = event.target;
      if (target instanceof Node && (menu.current?.contains(target) === true || opener.current?.contains(target) === true)) return;
      onClose();
    };
    document.addEventListener("pointerdown", onPress, true);
    return () => {
      document.removeEventListener("pointerdown", onPress, true);
    };
  }, [opener, onClose]);

  const onKeyDown = (event: ReactKeyboardEvent<HTMLUListElement>): void => {
    const rows = [...(menu.current?.querySelectorAll<HTMLButtonElement>('[role="menuitemradio"]') ?? [])];
    const at = rows.findIndex((row) => row === document.activeElement);
    let to: number;
    if (event.key === "ArrowDown") to = at === rows.length - 1 ? 0 : at + 1;
    else if (event.key === "ArrowUp") to = at <= 0 ? rows.length - 1 : at - 1;
    else if (event.key === "Home") to = 0;
    else if (event.key === "End") to = rows.length - 1;
    else return;
    event.preventDefault();
    rows[to]?.focus();
  };

  return (
    <ul ref={menu} id={id} className="language-menu" role="menu" aria-label={t("Language")} data-testid={testId} onKeyDown={onKeyDown}>
      {SHOWN_LOCALES.map((tag) => (
        <li key={tag} role="none">
          <button
            ref={tag === locale ? current : undefined}
            type="button"
            role="menuitemradio"
            aria-checked={tag === locale}
            className="language-menu__item"
            lang={tag}
            data-testid={`language-option-${tag}`}
            onClick={() => {
              onPick(tag);
            }}
          >
            {LOCALES[tag].name}
          </button>
        </li>
      ))}
    </ul>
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
      {t("Couldn't switch to {name}, so the screens stay in {current}. Try again.", { name: LOCALES[failed].name, current: LOCALES[locale].name })}
    </p>
  );
}
