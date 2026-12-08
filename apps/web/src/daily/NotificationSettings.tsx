// The notification settings (#3727): email on or off, and push on this device. `/daily` shows them under its
// games; `/account` has them as its Notifications section (#3733). R4039001: desktop notifications while JackiOh is
// open (`inbox/desktop.ts`), this browser's own setting; and a server with no mailer (`emailAvailable` false)
// offers no email, saying where JackiOh tells the player instead.

import { useCallback, useEffect, useRef, useState, type ReactElement } from "react";

import { t } from "../i18n/i18n.ts";
import { desktopOn, desktopSupported, disableDesktop, enableDesktop } from "../inbox/desktop.ts";
import { getDailySettings, putDailySettings, type DailySettings } from "../net/daily.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { disablePush, enablePush, needsHomeScreen, pushOnHere, pushSupported } from "./push.ts";
import { dailyTestid } from "./testids.ts";
import { useAct } from "./useAct.ts";

import "./daily.css";

/** Email on or off, and push on this device. */
export function NotificationSettings(): ReactElement {
  const [settings, setSettings] = useState<DailySettings | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [reloading, setReloading] = useState(false);
  /** #5925: a read already out when Try again is pressed sends no second one. */
  const readOut = useRef(false);
  const [pushOn, setPushOn] = useState(false);
  const { busy, error, act } = useAct();
  const [homeScreen] = useState(needsHomeScreen);
  const [supported] = useState(pushSupported);
  const [desktopHere] = useState(desktopSupported);
  const [desktop, setDesktop] = useState(desktopOn);
  /** The browser said no when asked for its permission. */
  const [desktopRefused, setDesktopRefused] = useState(false);

  /** #5925: re-reads just the settings; a success shows the toggles and drops the alert. */
  const reload = useCallback((): void => {
    if (readOut.current) return;
    readOut.current = true;
    setReloading(true);
    attempt(getDailySettings).then(
      (answer) => {
        setSettings(answer);
        setLoadError(null);
      },
      (cause: unknown) => {
        setLoadError(messageOf(cause));
      },
    ).finally(() => {
      readOut.current = false;
      setReloading(false);
    });
  }, []);

  useEffect(() => {
    let canceled = false;
    reload();
    pushOnHere().then(
      (on) => {
        if (!canceled) setPushOn(on);
      },
      () => undefined,
    );
    return () => {
      canceled = true;
    };
  }, [reload]);

  const toggleEmail = (on: boolean): void => {
    act(async () => {
      setSettings(await putDailySettings(on));
    });
  };
  const togglePush = (on: boolean, key: string): void => {
    act(async () => {
      if (on) await enablePush(key);
      else await disablePush();
      setPushOn(on);
    });
  };

  const toggleDesktop = (on: boolean): void => {
    setDesktopRefused(false);
    if (!on) {
      disableDesktop();
      setDesktop(false);
      return;
    }
    act(async () => {
      const granted = await enableDesktop();
      setDesktop(granted);
      setDesktopRefused(!granted);
    });
  };

  const key = settings?.vapidPublicKey ?? null;
  return (
    <section className="lobby-card daily-panel" aria-labelledby="daily-settings-heading" data-testid={dailyTestid.settings}>
      <h2 id="daily-settings-heading" className="daily-panel__heading">
        {t("Notifications")}
      </h2>
      {settings === null && loadError === null ? <Skeleton variant="rows" label={t("Loading your notification settings…")} /> : null}
      {loadError === null ? null : (
        <>
          <p className="notice" role="alert">
            {t(loadError)}
          </p>
          <div className="row">
            <button
              type="button"
              className="button-primary"
              data-testid={dailyTestid.settingsRetry}
              disabled={reloading}
              onClick={reload}
            >
              {t("Try again")}
            </button>
          </div>
        </>
      )}
      {settings === null ? null : (
        <div className="daily-settings">
          {settings.emailAvailable === false ? (
            <p className="lobby-note" data-testid={dailyTestid.emailUnavailable}>
              {t("JackiOh tells you here: in the bell, with a toast, and on this computer if you turn that on.")}
            </p>
          ) : (
            <>
              <label className="daily-toggle">
                <input
                  type="checkbox"
                  data-testid={dailyTestid.email}
                  checked={settings.emailOn && settings.hasEmail}
                  disabled={busy || !settings.hasEmail}
                  onChange={(event) => {
                    toggleEmail(event.target.checked);
                  }}
                />
                {t("Email me when it's my move")}
              </label>
              {settings.hasEmail ? null : (
                <p className="lobby-note" data-testid={dailyTestid.noEmail}>
                  {t("Your account has no email address to send to.")}
                </p>
              )}
            </>
          )}
          {desktopHere ? (
            <label className="daily-toggle">
              <input
                type="checkbox"
                data-testid={dailyTestid.desktop}
                checked={desktop}
                disabled={busy}
                onChange={(event) => {
                  toggleDesktop(event.target.checked);
                }}
              />
              {t("Show notifications on this computer while JackiOh is open")}
            </label>
          ) : null}
          {desktopRefused ? (
            <p className="lobby-note" data-testid={dailyTestid.desktopRefused}>
              {t("This browser said no to notifications.")}
            </p>
          ) : null}
          {homeScreen ? (
            <p className="lobby-note" data-testid={dailyTestid.homeScreenNote}>
              {t(
                "On iPhone and iPad, notifications work only from the Home Screen. Tap Share, then Add to Home Screen, and open JackiOh from there.",
              )}
            </p>
          ) : null}
          {!homeScreen && supported && key !== null ? (
            <label className="daily-toggle">
              <input
                type="checkbox"
                data-testid={dailyTestid.push}
                checked={pushOn}
                disabled={busy}
                onChange={(event) => {
                  togglePush(event.target.checked, key);
                }}
              />
              {t("Notify me on this device")}
            </label>
          ) : null}
          {/* R4039001: a browser that shows desktop notifications can show notifications, push or not. */}
          {!homeScreen && !supported && !desktopHere ? (
            <p className="lobby-note" data-testid={dailyTestid.pushNote}>
              {t("This browser can't show notifications.")}
            </p>
          ) : null}
          {!homeScreen && supported && key === null ? (
            <p className="lobby-note" data-testid={dailyTestid.pushNote}>
              {t("Notifications on this device aren't available right now.")}
            </p>
          ) : null}
        </div>
      )}
      {error === null ? null : (
        <p className="notice" role="alert">
          {t(error)}
        </p>
      )}
    </section>
  );
}
