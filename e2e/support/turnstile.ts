// Cloudflare's check in a spec (R10423000): only spec 71 reaches Cloudflare, so its script is answered with a stand-in that
// draws a box of the widget's size and, unless `never`, hands out the one token the `E2E=1` server passes.

import { TURNSTILE_SCRIPT_URL } from "../../apps/web/src/auth/turnstile.ts";
import { TURNSTILE_PASS, TURNSTILE_SITE_KEY, apiUrl, bearerHeaders, type E2EAccount } from "./config.ts";

export { TURNSTILE_PASS, TURNSTILE_SITE_KEY };

/** The stand-in's script. It refuses a site key that is not the server's fixture, as Cloudflare would. */
function script(answer: "pass" | "never"): string {
  return `window.turnstile = {
    render(parent, options) {
      const box = document.createElement("div");
      box.dataset.turnstile = options.sitekey;
      box.style.cssText = "width:300px;height:65px;max-width:100%";
      parent.append(box);
      if (options.sitekey !== ${JSON.stringify(TURNSTILE_SITE_KEY)}) setTimeout(() => options["error-callback"](), 0);
      else if (${JSON.stringify(answer)} === "pass") setTimeout(() => options.callback(${JSON.stringify(TURNSTILE_PASS)}), 0);
      return "widget";
    },
    remove() {},
  };`;
}

/** Answers Cloudflare's script, as `@turnstile`. `never` leaves the check running, for a spec about the screen. */
export function stubTurnstile(answer: "pass" | "never" = "pass"): void {
  cy.intercept("GET", TURNSTILE_SCRIPT_URL, {
    headers: { "content-type": "text/javascript" },
    body: script(answer),
  }).as("turnstile");
}

/** Finishes a pending account's sign-up over HTTP, as `/activate` does. */
export function activate(account: E2EAccount): Cypress.Chainable<Cypress.Response<{ status: string }>> {
  return cy.request<{ status: string }>({
    method: "POST",
    url: apiUrl("/api/account/activate"),
    headers: bearerHeaders(account.token),
    body: { turnstileToken: TURNSTILE_PASS },
  });
}
