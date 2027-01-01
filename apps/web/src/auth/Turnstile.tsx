// Cloudflare's widget (R10420001, R10423000), drawn once for as long as it is mounted; a new `key` is a new check. A token works
// once and is handed up once; everything that ends the check without one is `onFailed` (R10420002, R10423001).

import { useEffect, useEffectEvent, useRef, type ReactElement } from "react";

import { getLocale } from "../i18n/i18n.ts";
import { activateTestid } from "./testids.ts";
import { loadTurnstile, type TurnstileApi } from "./turnstile.ts";

export type TurnstileProps = {
  siteKey: string;
  onToken: (token: string) => void;
  onFailed: () => void;
};

export default function Turnstile({ siteKey, onToken, onFailed }: TurnstileProps): ReactElement {
  const host = useRef<HTMLDivElement>(null);
  const passed = useEffectEvent(onToken);
  const failed = useEffectEvent(onFailed);

  useEffect(() => {
    let live = true;
    let drawn: { api: TurnstileApi; id: string } | null = null;
    const end = (token: string | null): void => {
      if (!live) return;
      live = false;
      if (token === null) failed();
      else passed(token);
    };
    const fail = (): void => {
      end(null);
    };
    loadTurnstile()
      .then((api) => {
        const parent = host.current;
        // StrictMode mounts twice: the first mount is gone by now and draws nothing.
        if (!live || parent === null) return;
        const id = api.render(parent, {
          sitekey: siteKey,
          callback: (token) => {
            end(typeof token === "string" && token !== "" ? token : null);
          },
          "error-callback": () => {
            fail();
            return true;
          },
          "expired-callback": fail,
          "timeout-callback": fail,
          "unsupported-callback": fail,
          retry: "never",
          "refresh-expired": "manual",
          "refresh-timeout": "manual",
          theme: "dark",
          language: getLocale().toLowerCase(),
        });
        if (typeof id === "string") drawn = { api, id };
        else fail();
      })
      .catch(fail);
    return () => {
      live = false;
      drawn?.api.remove(drawn.id);
    };
  }, [siteKey]);

  return <div className="activate-screen__check" data-testid={activateTestid.widget} ref={host} />;
}
