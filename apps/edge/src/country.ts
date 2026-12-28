// R9600000: the country a visitor's connection comes from, which Cloudflare works out for each request, for the page's
// one language offer. Answered here, so no server wakes. Nothing is stored or logged, and no third party is asked.

import { SECURITY_HEADERS } from "./routing.ts";

function answer(body: unknown, status: number): Response {
  return Response.json(body, { status, headers: { ...SECURITY_HEADERS, "Cache-Control": "no-store" } });
}

/** `{ "country": "BR" }`, or null where Cloudflare named none. */
export function countryAnswer(request: Request): Response {
  if (request.method !== "GET") {
    const refusal = answer({ error: "method_not_allowed" }, 405);
    refusal.headers.set("Allow", "GET");
    return refusal;
  }
  const country = (request as { cf?: { country?: unknown } }).cf?.country;
  return answer({ country: typeof country === "string" ? country : null }, 200);
}
