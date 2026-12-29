// The emotes an account collects (collected.ts, R10041002) against the registry the server reads.

import { describe, expect, it } from "vitest";

import { COLLECTED_EMOTE_IDS, DEALT_EMOJI_EMOTE_IDS, VOICE_EMOTE_IDS } from "@jackioh/shared";

import { COSMETICS } from "../wire/generated/cosmetics.ts";
import { chaseRarityOf, emoteCosmeticId, emoteOfCosmetic, ownsEmote } from "./collected.ts";
import { collectedName } from "./collectedName.ts";

describe("R10041002 the collected emotes are the registry's", () => {
  it("R10041002 one registry entry each, twelve Epic, eight Legendary and four Mythic, none owned from the start", () => {
    const entries = COSMETICS.filter((cosmetic) => cosmetic.kind === "emote");
    expect(entries.map((cosmetic) => cosmetic.id)).toEqual(COLLECTED_EMOTE_IDS.map(emoteCosmeticId));
    const counts = (rarity: string): number => entries.filter((cosmetic) => cosmetic.rarity === rarity).length;
    expect([counts("Epic"), counts("Legendary"), counts("Mythic")]).toEqual([12, 8, 4]);
    expect(entries.some((cosmetic) => cosmetic.default || cosmetic.starter)).toBe(false);
  });

  it("R10041002 an id reads back as its emote, and another kind's or an unknown one as none", () => {
    for (const emote of COLLECTED_EMOTE_IDS) expect(emoteOfCosmetic(emoteCosmeticId(emote))).toBe(emote);
    expect(emoteOfCosmetic("emote-sob")).toBeNull();
    expect(emoteOfCosmetic("portrait-gary")).toBeNull();
    expect(emoteOfCosmetic("emote-from-the-future")).toBeNull();
    expect(collectedName("yilegpt-think")).toBe("YileGPT's thought");
  });

  it("R10041002 the first twenty-four are everybody's; a collected one is its owner's", () => {
    for (const emote of [...VOICE_EMOTE_IDS, ...DEALT_EMOJI_EMOTE_IDS]) expect(ownsEmote(emote, () => false), emote).toBe(true);
    expect(ownsEmote("popcorn", () => false)).toBe(false);
    expect(ownsEmote("popcorn", (id) => id === "emote-popcorn")).toBe(true);
  });

  it("R10041003 the Legendary and Mythic ones are the chases", () => {
    expect(chaseRarityOf("popcorn")).toBeNull();
    expect(chaseRarityOf("crown")).toBe("Legendary");
    expect(chaseRarityOf("void-stare")).toBe("Mythic");
  });
});
