// #4714: the Alt Art and Full Art offers.

import type { installCosmeticOffers } from "../../cards/versions.ts";
import { COSMETIC_OFFERS } from "../../wire/generated/cosmeticOffers.ts";

export function install(installOffers: typeof installCosmeticOffers): void {
  installOffers(COSMETIC_OFFERS);
}
