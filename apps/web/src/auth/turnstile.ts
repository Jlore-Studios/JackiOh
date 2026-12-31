// Cloudflare Turnstile, the check a visitor passes before they play as a guest (R10420001) and a new account before it
// becomes active (R10423000). Only those two screens use it, through `Turnstile.tsx`, and only once it draws the widget:
// the script is added on first use, never by `index.html`. The page learns nothing but a token, which our server checks
// with Cloudflare.

/** Explicit rendering: the script draws nothing until it is asked. */
export const TURNSTILE_SCRIPT_URL = "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit";

export type TurnstileOptions = {
  sitekey: string;
  callback: (token: unknown) => void;
  /** Answering true says the page handled it. */
  "error-callback": () => boolean;
  "expired-callback": () => void;
  "timeout-callback": () => void;
  "unsupported-callback": () => void;
  /** Never by itself: a person presses Try again. */
  retry: "never";
  "refresh-expired": "manual";
  "refresh-timeout": "manual";
  theme: "dark";
  language: string;
};

export type TurnstileApi = {
  render(parent: HTMLElement, options: TurnstileOptions): string | null | undefined;
  remove(widgetId: string): void;
};

/** `turnstile` once the script has loaded, read as untrusted: null unless it has both calls. */
export function turnstileApi(): TurnstileApi | null {
  const api = (globalThis as { turnstile?: unknown }).turnstile;
  if (typeof api !== "object" || api === null) return null;
  const { render, remove } = api as Record<string, unknown>;
  return typeof render === "function" && typeof remove === "function" ? (api as TurnstileApi) : null;
}

/** The load in flight, shared by every caller; null once it has settled, so a failed load is tried again. */
let loading: Promise<TurnstileApi> | null = null;

/** The one script; rejects when it does not load, or loads without its API. */
export function loadTurnstile(): Promise<TurnstileApi> {
  const ready = turnstileApi();
  if (ready !== null) return Promise.resolve(ready);
  loading ??= new Promise<TurnstileApi>((resolve, reject) => {
    const script = document.createElement("script");
    script.src = TURNSTILE_SCRIPT_URL;
    script.async = true;
    const fail = (why: string): void => {
      loading = null;
      script.remove();
      reject(new Error(why));
    };
    script.addEventListener("load", () => {
      const api = turnstileApi();
      if (api === null) {
        fail("Turnstile loaded without its API");
        return;
      }
      loading = null;
      resolve(api);
    });
    script.addEventListener("error", () => {
      fail("Turnstile did not load");
    });
    document.head.append(script);
  });
  return loading;
}
