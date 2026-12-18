// All the dashboard takes from apps/web: import-free modules only (README's one
// rule), so no number is restated (CLAUDE.md rule 9). R3576000 R4691001.

export {
  ADMIN_DAILY_RANGES_DAYS,
  API_REQUEST_TIMEOUT_SECONDS,
  AUTH_PROVIDER_TIMEOUT_SECONDS,
  AUTH_SESSION_REFRESH_MARGIN_SECONDS,
  AUTH_SESSION_RENEWAL_FLOOR_SECONDS,
  SPECTATE_DELAY_MS,
  USERNAME_MIN_LENGTH,
} from "../../web/src/wire/serverConfig.ts";
export { SHIPPED_SETS, type SetName } from "../../web/src/wire/catalog.ts";
export { HIDDEN_QUIET_MS, IDLE_QUIET_MS } from "../../web/src/together/quiet.ts";
export { stripTrailingSlashes } from "../../web/src/wire/trailingSlashes.ts";

export const MS_PER_SECOND = 1000;
