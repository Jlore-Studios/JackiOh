// R1379000: a socket's sign-in travels as an offered WebSocket subprotocol, never in its address: every
// socket offers `jackioh.v1` and `jackioh.bearer.<base64url of the token's UTF-8, no padding>`, which keeps
// any token a valid protocol name. Must match `crates/server/src/actor/ws_server.rs` (`WS_SUBPROTOCOL`,
// `WS_BEARER_PROTOCOL_PREFIX`, `bearer_protocol`). A guest's device key goes under a prefix of its own (R10418003,
// `WS_DEVICE_PROTOCOL_PREFIX` in `crates/server/src/device_accounts/mod.rs`), which `/ws/match` alone reads.

import { isDeviceKey } from "./guest.ts";

/** The one subprotocol the server echoes; a browser fails a handshake whose offer gets no name back. */
export const WS_SUBPROTOCOL = "jackioh.v1";

/** The offered subprotocol that carries the token, read by the server and never echoed. */
export const WS_BEARER_PROTOCOL_PREFIX = "jackioh.bearer.";

/** R10418003: the same for a guest's device key. */
export const WS_DEVICE_PROTOCOL_PREFIX = "jackioh.device.v1.";

function base64url(text: string): string {
  let binary = "";
  for (const byte of new TextEncoder().encode(text)) binary += String.fromCharCode(byte);
  // btoa pads with at most two `=`, so one bounded match strips them all (#4009: `/=+$/` scans
  // super-linearly on a long `=` run).
  return btoa(binary).replace(/\+/gu, "-").replace(/\//gu, "_").replace(/(?:==?)?$/u, "");
}

/** `jackioh.v1` first, then the credential. */
export function socketProtocols(token: string): string[] {
  const prefix = isDeviceKey(token) ? WS_DEVICE_PROTOCOL_PREFIX : WS_BEARER_PROTOCOL_PREFIX;
  return [WS_SUBPROTOCOL, prefix + base64url(token)];
}

/** The token `protocols` carry, as the server's `upgrade_token` reads it: the first credential, or null. */
export function tokenFromProtocols(protocols: readonly string[]): string | null {
  const offered = protocols.find((protocol) => protocol.startsWith(WS_BEARER_PROTOCOL_PREFIX));
  if (offered === undefined) return null;
  const encoded = offered.slice(WS_BEARER_PROTOCOL_PREFIX.length).replace(/-/gu, "+").replace(/_/gu, "/");
  try {
    const bytes = Uint8Array.from(atob(encoded), (char) => char.charCodeAt(0));
    const token = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
    return token.length > 0 ? token : null;
  } catch {
    return null;
  }
}
