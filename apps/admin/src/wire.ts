// All the dashboard takes from apps/web, data only, from modules that import nothing: the server's numbers
// (serverConfig.ts, so none is restated, CLAUDE.md rule 9) and catalog.ts's SHIPPED_SETS.

export {
  API_REQUEST_TIMEOUT_SECONDS,
  AUTH_PROVIDER_TIMEOUT_SECONDS,
  AUTH_SESSION_REFRESH_MARGIN_SECONDS,
  AUTH_SESSION_RENEWAL_FLOOR_SECONDS,
} from "../../web/src/wire/serverConfig.ts";
export { SHIPPED_SETS, type SetName } from "../../web/src/wire/catalog.ts";

/** Unit conversion, not configuration. */
export const MS_PER_SECOND = 1000;
