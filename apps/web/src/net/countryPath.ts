// R9600000: the one route that names a visitor's country. The Worker answers it (`apps/edge/src/country.ts`) and the page
// asks it on its own origin (`net/languageOffer.ts`); the game server has no such route.

export const COUNTRY_PATH = "/api/country";
