// The picked hand's store (picked.ts, R10041001) and what a game on this device brings (R10041000).

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { EMOTE_HAND_SIZE, EMOTE_HAND_VOICE, type EmoteId } from "@jackioh/shared";

import { lessonStartConfig } from "../tutorial/start.ts";
import { TUTORIAL_LESSONS } from "../tutorial/lessons.ts";
import {
  EMOTE_SLOTS,
  FIGHT_EMOTES_STORAGE_KEY,
  PICKED_EMOTES_STORAGE_KEY,
  emoteHandField,
  fightEmoteHand,
  handInSlots,
  pickedEmoteHand,
  readEmoteSlots,
  resetPickedEmotesForTests,
  slotsOf,
  subscribeEmoteSlots,
  writeEmoteSlots,
} from "./picked.ts";

/** As picked, slot by slot; `IN_POOL_ORDER` as a game brings it. */
const PICKED: readonly EmoteId[] = ["threaten", "greetings", "oops", "void-stare", "sob", "popcorn", "fire", "crown"];
const IN_POOL_ORDER: readonly EmoteId[] = ["greetings", "oops", "threaten", "sob", "fire", "popcorn", "crown", "void-stare"];
const OTHER: readonly EmoteId[] = ["thanks", "greetings", "oops", "sob", "yawn", "laugh", "angry", "wahWah"];

beforeEach(() => {
  window.localStorage.clear();
  resetPickedEmotesForTests();
});

afterEach(() => {
  vi.restoreAllMocks();
  window.localStorage.clear();
  resetPickedEmotesForTests();
});

describe("R10041001 the picked hand on the device", () => {
  it("R10041001 the slots are the server's: voice1 to voice3, then emoji1 to emoji5", () => {
    expect(EMOTE_SLOTS).toEqual(["voice1", "voice2", "voice3", "emoji1", "emoji2", "emoji3", "emoji4", "emoji5"]);
    expect(EMOTE_SLOTS).toHaveLength(EMOTE_HAND_SIZE);
    expect(EMOTE_SLOTS.filter((slot) => slot.startsWith("voice"))).toHaveLength(EMOTE_HAND_VOICE);
  });

  it("R10041001 starts with no pick, keeps one through a reload, and gives it back", () => {
    expect(readEmoteSlots()).toEqual({});
    expect(pickedEmoteHand()).toBeNull();
    writeEmoteSlots(slotsOf(PICKED));
    resetPickedEmotesForTests();
    expect(handInSlots(readEmoteSlots())).toEqual(PICKED);
    expect(pickedEmoteHand()).toEqual(IN_POOL_ORDER);
    writeEmoteSlots({});
    resetPickedEmotesForTests();
    expect(pickedEmoteHand()).toBeNull();
  });

  it("R10041001 keeps a newer client's emote as written, and reads that hand as no pick", () => {
    const slots = { ...slotsOf(PICKED), emoji1: "an-emote-from-a-newer-client" };
    writeEmoteSlots(slots);
    expect(readEmoteSlots()).toEqual(slots);
    expect(handInSlots(readEmoteSlots())).toBeNull();
    expect(pickedEmoteHand()).toBeNull();
  });

  it("R10041001 a stored hand holding an emote the account does not own is no pick", () => {
    const slots = slotsOf(PICKED);
    const owned = new Set(["emote-popcorn", "emote-crown", "emote-void-stare"]);
    expect(handInSlots(slots, (id) => owned.has(id))).toEqual(PICKED);
    owned.delete("emote-crown");
    expect(handInSlots(slots, (id) => owned.has(id))).toBeNull();
    expect(handInSlots(slotsOf(OTHER), () => false), "free emotes need no owning").toEqual(OTHER);
  });

  it("R10041001 another tab's pick reaches this one, and blocked storage still holds the pick for the page", () => {
    const listener = vi.fn();
    const stop = subscribeEmoteSlots(listener);
    window.localStorage.setItem(PICKED_EMOTES_STORAGE_KEY, JSON.stringify(slotsOf(PICKED)));
    window.dispatchEvent(new StorageEvent("storage", { key: PICKED_EMOTES_STORAGE_KEY, storageArea: window.localStorage }));
    expect(listener).toHaveBeenCalledTimes(1);
    expect(pickedEmoteHand()).toEqual(IN_POOL_ORDER);
    window.dispatchEvent(new StorageEvent("storage", { key: "another.key", storageArea: window.localStorage }));
    expect(listener).toHaveBeenCalledTimes(1);
    stop();

    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    writeEmoteSlots(slotsOf(OTHER));
    expect(handInSlots(readEmoteSlots())).toEqual(OTHER);
    expect(listener).toHaveBeenCalledTimes(1);
  });
});

describe("R10041000 the hand a game on this device brings", () => {
  it("R10041000 a fight keeps the hand it began with; another fight, or the other game, reads the pick of the day", () => {
    writeEmoteSlots(slotsOf(PICKED));
    expect(fightEmoteHand("tower", "seed-1")).toEqual(IN_POOL_ORDER);
    writeEmoteSlots(slotsOf(OTHER));
    expect(fightEmoteHand("tower", "seed-1")).toEqual(IN_POOL_ORDER);
    expect(fightEmoteHand("dungeon", "seed-1")).toEqual(pickedEmoteHand());
    expect(fightEmoteHand("tower", "seed-2")).toEqual(pickedEmoteHand());
  });

  it("R10041000 a fight begun with no pick stays dealt when one is picked during it", () => {
    expect(fightEmoteHand("dungeon", "seed-1")).toBeNull();
    writeEmoteSlots(slotsOf(PICKED));
    expect(fightEmoteHand("dungeon", "seed-1")).toBeNull();
    window.localStorage.setItem(`${FIGHT_EMOTES_STORAGE_KEY}.dungeon`, "{not json");
    expect(fightEmoteHand("dungeon", "seed-1")).toEqual(IN_POOL_ORDER);
  });

  it("R10041000 a lesson's setup carries the pick, and nothing without one", () => {
    const lesson = TUTORIAL_LESSONS[0];
    if (lesson === undefined) throw new Error("no lesson");
    expect(emoteHandField(null)).toEqual({});
    expect(lessonStartConfig(lesson)).not.toHaveProperty("emoteHand");
    writeEmoteSlots(slotsOf(PICKED));
    expect(lessonStartConfig(lesson).emoteHand).toEqual(IN_POOL_ORDER);
  });
});
