// R9600000: the country the page's one language offer asks for (country.ts).

import { afterEach, describe, expect, it, vi } from "vitest";

import { countryAnswer } from "./country.ts";
import { COUNTRY_PATH } from "../../web/src/net/countryPath.ts";
import { SECURITY_HEADERS } from "./routing.ts";
import { SERVER_ROUTE_TABLE } from "./serverRoutes.ts";

function ask(cf: unknown, method = "GET"): Response {
  const request = new Request(`https://jackioh.example.test${COUNTRY_PATH}`, { method });
  if (cf !== undefined) Object.defineProperty(request, "cf", { value: cf });
  return countryAnswer(request);
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe("R9600000 the visitor's country", () => {
  it("R9600000 names the country Cloudflare saw, for no cache to keep", async () => {
    const answer = ask({ country: "BR", city: "Recife" });
    expect(answer.status).toBe(200);
    expect(await answer.json()).toEqual({ country: "BR" });
    expect(answer.headers.get("Cache-Control")).toBe("no-store");
    for (const [name, value] of Object.entries(SECURITY_HEADERS)) expect(answer.headers.get(name)).toBe(value);
  });

  it("R9600000 answers null with no country, refuses other methods, and logs nothing", async () => {
    const logs = (["log", "info", "warn", "error", "debug"] as const).map((level) => vi.spyOn(console, level));
    for (const cf of [undefined, {}, { country: 7 }]) expect(await ask(cf).json()).toEqual({ country: null });
    for (const method of ["POST", "HEAD", "OPTIONS"]) {
      const refusal = ask({ country: "BR" }, method);
      expect(refusal.status).toBe(405);
      expect(refusal.headers.get("Allow")).toBe("GET");
    }
    for (const spy of logs) expect(spy).not.toHaveBeenCalled();
  });

  it("R9600000 is no route of the game server's", () => {
    expect(SERVER_ROUTE_TABLE.map(([, pattern]) => pattern)).not.toContain(COUNTRY_PATH);
  });
});
