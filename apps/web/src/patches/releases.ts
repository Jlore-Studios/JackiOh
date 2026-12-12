// R724000: the Patch notes page groups patches by release line, from the major that brought a set (a Z)
// up to the next major; each patch's own note (R724001) reads under fixed headings. R3944001: a major or
// a patch that rolls micros up (`includes`: the daily patch, or a major shipped after them) holds them as
// its snapshots, and the micros no entry has rolled up yet wait apart, for the next daily patch.
// Presentation only, over public data (CLAUDE.md rule 7). A version is compared for equality and never
// parsed or ordered (R105): a line starts at its major (R1369000), in patches.json's own order.

import type { Patch, PatchChange, PlayerNote, TechnicalEntry } from "./source.ts";

/** One release line: a set and the patches that came with it. Its first patch is the line's major. */
export type Release = {
  readonly id: string;
  readonly name: string;
  readonly summary: string;
  /** What players noticed in the line's major version that shipped no card data, one line each. */
  readonly technical: readonly string[];
};

export type ReleaseGroup = { readonly release: Release; readonly patches: readonly Patch[] };

export type NoteSection = Exclude<keyof PlayerNote, "title">;

/** R724000: a player note's headings, in the order the page shows them. */
export const NOTE_SECTIONS: readonly { readonly key: NoteSection; readonly heading: string }[] = [
  { key: "new", heading: "New" },
  { key: "balance", heading: "Balance" },
  { key: "changes", heading: "Changes" },
  { key: "text", heading: "Card text" },
  { key: "fixes", heading: "Fixes" },
];

/** R724000: the patches before every major, should there be any. */
export const EARLIER_RELEASE: Release = { id: "earlier", name: "Earlier patches", summary: "", technical: [] };

/**
 * R724000, R1369000: the release lines, oldest first, the n-th opened by the n-th major. A major
 * version that brings a set adds its line here; a set the owner wraps into a line (R2204000) renames
 * the line it joins instead.
 */
export const RELEASES: readonly Release[] = [
  {
    id: "core",
    name: "Core",
    summary: "The first set: 100 cards and 9 tokens, joined by The Coin in v0.1.0c and the Ghoul Token in v0.1.1.",
    technical: [
      "Hearthstone-style mana, combat and keywords on five lanes, with a backrow where Traps wait face-down.",
      "Online play in Best of 1, Conquest (three decks, with a sealed deck pick before each game) and All random.",
      "Practice against an AI with three difficulties, with no account, and a four-lesson tutorial with a coach.",
      "Procedural sound effects and a voice line for every card.",
    ],
  },
  {
    id: "classic",
    name: "Classic & Classic+",
    summary:
      "Two new sets, Classic and Classic+, then their first balance patch and the Heroic Power rework. From v0.2.5f to v0.2.7b, cards of the earlier sets were reworded and Nerf and Buff could tune more.",
    technical: [
      "A ranked ladder with Grape tiers and a global leaderboard.",
      "The Card Almanac: browse every card, tokens included, with no account.",
      "Patch notes and card history: this page, and a History section in every card's detail view.",
      "A public stats page with card win rates.",
      "Background music and a main menu theme.",
      "Emotes, Units that land with a slam, and rematch and double-or-nothing offers after a game.",
      "Settings in Gameplay, Visuals and Audio tabs, kept with your account.",
    ],
  },
  {
    id: "meditative",
    name: "Meditative",
    summary: "The Meditative set, 102 cards and 30 tokens, shipped in v0.3.0.",
    technical: [
      "The Rust rewrite (v0.3.0): the rules engine, the cards, the AI and the server were rewritten in Rust, and your browser runs the same engine as WebAssembly. Games play as they did before.",
      "The practice AI kept training: no Core, Classic or Classic+ card is barred from its decks any more, and it plays most Meditative cards too.",
      "Usernames: every player has one, shown wherever a player is named, and you can sign in with it.",
      "Leaving a practice game can save it, to resume later from the practice menu.",
      "24 emotes, 8 of them dealt to each player each game.",
      "Every Legendary and Mythic opens its play with a few bars of music of its own, and every Unit has a line to speak as it attacks.",
      "The music no longer switches to a theme when a Legendary or Mythic is played: its own few bars play, then the station carries on.",
      "Replays: watch your finished games again, step by step, share a turn as a GIF, and download a game as a file to attach to a bug report.",
      "Play together: friends, chat, challenges, watching and shared replays, and Duos co-op against an AI team.",
      "Every token says so: its type line reads Token Unit or Token Spell, and on the board and on small cards it wears a Token mark.",
    ],
  },
  {
    id: "meditativeplus",
    name: "Meditative+",
    summary: "The Meditative+ set, 26 cards and 4 tokens, shipped in v0.4.0, with a new tag, Potion.",
    technical: [
      "The economy is live: a new account starts with the 39 cards of the three practice decks and earns the rest from games, quests, set tracks, packs and tokens. Every card you own stays yours; the six full-art faces are earned like any Epic cosmetic.",
    ],
  },
  {
    id: "stinkyscape",
    name: "Stinkyscape & Training Grounds",
    summary:
      "The Stinkyscape set, 176 cards and 52 tokens, with four new tags: Drone Core, Weapon, War Doctrine and Swarm. Then the Training Grounds set, 40 cards, a token and 20 Core cards made again as cards of its own, joined the line as a patch.",
    technical: [
      "Dormant cards wait on the field, out of reach, until they awaken.",
      "The Starship: each Starship Piece that dies fuses into your Dormant Starship, and you launch it for (3).",
      "An economy inside the match: Resources to mine and trade, Credits to spend, and the Marketplace to spend them at, with its own table of ten AI cards.",
      "Anomalies swap your board for a preset one, and Alteran Reach opens a map of the starscape.",
      "Every Stinkyscape card wears the set's mark, a ringed green planet, and every Legendary and Mythic of the set opens its play with a few bars of its own.",
      "A deck holds a Core card or its Training Grounds copy, never both, and the deck builder says which one it holds.",
      "Every Training Grounds card wears the set's mark, a straw archery target over crossed practice swords, and its Legendaries and its Mythic open their play with a few bars of their own.",
      "Custom cards and the card creator are gone, and the cards you made are deleted.",
    ],
  },
  {
    id: "stinkyscapeplus",
    name: "Stinkyscape+",
    summary:
      "The Stinkyscape+ set, 166 cards and 38 tokens, shipped in v0.6.0, with nine new tags: Mindustrial, Mineral, Automa-α to -Ω and -ζ, and Paperclip. Twelve earlier cards were patched with it.",
    technical: [
      "Every random card an effect makes is different from the others it makes until its pool runs out.",
      "New board rules: GIGA permanents fill two lanes in both rows, a Black Hole can open in the middle lane, and the board can be slashed in two.",
      "Every Stinkyscape+ card wears the set's mark, Stinkyscape's planet with a plus, and every Legendary and Mythic of the set opens its play with a few bars of its own.",
      "The practice AI answers every Stinkyscape+ card you play, but does not deal itself any yet.",
      "The Infinite Assault, a daily 20-level solo gauntlet against AI-made bosses, opens from the Play hub, with the Infinite Assault set of 240 cards its enemies play.",
      "Low graphics, in Settings under Visuals, turns off the particles, board shake, moving card art and big moments for a slow device, and cards still move.",
    ],
  },
  {
    id: "felinorsvshumans",
    name: "Felinors vs Humans",
    summary:
      "The Felinors vs Humans set, 197 cards and 35 tokens, shipped in v0.7.0, Felinors against Humans with 82 Plagiarized reprints of Infinite Assault cards among them, three new keywords, Durability, Fragile and Unlucky, and three new tags: Plagiarized, Roblox-Tool and Golem. Eleven earlier cards were patched with it.",
    technical: [
      "Every Plagiarized reprint is drawn as a photocopy of its Infinite Assault original, and every Legendary and Mythic of the set opens its play with a few bars of its own.",
      "New voices for every card's and every hero's spoken lines: computer-generated text-to-speech from Kokoro, an openly licensed voice model.",
    ],
  },
  {
    id: "stinkyscapeplusplus",
    name: "Stinkyscape++",
    summary:
      "The Stinkyscape++ set, 43 cards and 2 tokens, Water and Heavy Water, shipped in v0.8.0, with Starship Pieces, launchers, Jelly Beans and six new Miners among them, and a new tag, Miner, on every Miner of the game.",
    technical: [
      "Every Legendary and Mythic of the set opens its play with a few bars of its own.",
      "A card's statistics show its AI competence: how well the AI can be expected to play it, 100% for a plain unit and lower for a long script or one the AI's own checks found it misplays.",
    ],
  },
];

export function playerTitle(patch: Patch): string {
  return patch.player?.title ?? patch.title;
}

function idSet(id: string): string {
  const dash = id.indexOf("-");
  return dash === -1 ? id : id.slice(0, dash);
}

/** R1369000, R3012000: a patch's tier, as patches.json records it: a major opens a line, a micro is a letter after a version. */
export type Tier = "major" | "patch" | "micro";

/**
 * R1369000: each patch's tier: its recorded `tier`, and for one with none, a major when it adds a card of
 * a set no earlier patch held and a patch otherwise (an untiered patch keeps an entry of its own).
 */
export function tiers(patches: readonly Patch[]): Tier[] {
  const seen = new Set<string>();
  return patches.map((patch) => {
    const fresh = patch.changes.some((change) => change.kind === "added" && !seen.has(idSet(change.id)));
    for (const change of patch.changes) seen.add(idSet(change.id));
    return patch.tier ?? (fresh ? "major" : "patch");
  });
}

/** R1369000: which patches are majors, a Z's first version (`tiers`). */
export function majors(patches: readonly Patch[]): boolean[] {
  return tiers(patches).map((tier) => tier === "major");
}

/** R3012000, R3944001: a major or a patch, with the micro patches it holds in patches.json's order. */
export type PatchNest = { readonly patch: Patch; readonly tier: Tier; readonly micros: readonly Patch[] };

/** R3944001: each micro an entry's `includes` names, by the version of the entry that rolls it up. */
export function includedBy(patches: readonly Patch[]): Map<string, string> {
  const by = new Map<string, string>();
  for (const patch of patches) for (const micro of patch.includes ?? []) by.set(micro, patch.version);
  return by;
}

/**
 * R3944001: the micros no entry has rolled up yet, oldest first: those after the newest major or patch
 * in patches.json's order, which the next daily patch rolls up. A history with no major or patch has none.
 */
export function pendingMicros(patches: readonly Patch[], tierList: readonly Tier[] = tiers(patches)): Patch[] {
  const last = tierList.findLastIndex((tier) => tier !== "micro");
  if (last === -1) return [];
  const by = includedBy(patches);
  return patches.slice(last + 1).filter((patch) => !by.has(patch.version));
}

/**
 * R3012000, R3944001: a release line's patches as the page nests them. A micro an entry's `includes` names
 * sits under that entry, as one of its snapshots; any other micro sits under the nearest major or patch
 * before it in patches.json's order (R105), as micros shipped before the daily patch did, and one with
 * none before it in its line is an entry of its own. A micro in `pending` (`pendingMicros`) is in no nest:
 * the page shows it apart. Each nest's micros are oldest first. `group` is `releaseGroups`'s
 * newest-first list; the nests come newest first.
 */
export function nestMicros(group: readonly Patch[], tierOf: ReadonlyMap<string, Tier>, pending: ReadonlySet<string> = new Set()): PatchNest[] {
  const nests: { patch: Patch; tier: Tier; micros: Patch[] }[] = [];
  const oldestFirst = [...group].reverse();
  const position = new Map(oldestFirst.map((patch, at) => [patch.version, at]));
  const by = includedBy(group);
  const rolledUp = new Map<string, Patch[]>();
  let host: { patch: Patch; tier: Tier; micros: Patch[] } | undefined;
  for (const [at, patch] of oldestFirst.entries()) {
    const tier = tierOf.get(patch.version) ?? "patch";
    if (tier === "micro") {
      if (pending.has(patch.version)) continue;
      const includer = by.get(patch.version);
      // Only an entry of this line after the micro takes it; any other leaves it as an older micro.
      if (includer !== undefined && (position.get(includer) ?? -1) > at && tierOf.get(includer) !== "micro") {
        rolledUp.set(includer, [...(rolledUp.get(includer) ?? []), patch]);
        continue;
      }
      if (host !== undefined) {
        host.micros.push(patch);
        continue;
      }
    }
    // An entry's own micros come before it in patches.json's order, so they are oldest among its nest.
    const nest = { patch, tier, micros: tier === "micro" ? [] : (rolledUp.get(patch.version) ?? []) };
    nests.push(nest);
    if (tier !== "micro") host = nest;
  }
  return nests.reverse();
}

/** R3944002: whether an entry is a daily patch: a patch that rolls micros up, whose cards are theirs, since its own snapshot is its last micro's. */
export function rollsUp(patch: Patch): boolean {
  return patch.tier === "patch" && (patch.includes?.length ?? 0) > 0;
}

/**
 * R3944002: the cards a daily patch stands for, from its micros' records alone: each card any of them
 * names, once, in the order they first name it, with what happened to it over the day: added when it was
 * new at its first mention and is still there at its last, removed when it was there before and gone
 * after, changed when it was there both times; a card added and removed the same day is no change.
 */
export function rolledUpChanges(patch: Patch, patches: readonly Patch[]): PatchChange[] {
  const byVersion = new Map(patches.map((entry) => [entry.version, entry]));
  const seen = new Map<string, { first: PatchChange; last: PatchChange }>();
  for (const version of patch.includes ?? []) {
    for (const change of byVersion.get(version)?.changes ?? []) {
      const known = seen.get(change.id);
      if (known === undefined) seen.set(change.id, { first: change, last: change });
      else known.last = change;
    }
  }
  const out: PatchChange[] = [];
  for (const [id, { first, last }] of seen) {
    const before = first.kind !== "added";
    const after = last.kind !== "removed";
    if (!before && !after) continue;
    out.push({ id, name: last.name, kind: before ? (after ? "changed" : "removed") : "added" });
  }
  return out;
}

/** R3944002: what an entry's cards read from: the entry as its cards count it, and the version whose snapshot they are compared with (null for the first). */
export type CardsBasis = { readonly patch: Patch; readonly before: string | null };

/**
 * R3944002: a daily patch's cards are its micros' (`rolledUpChanges`), against the snapshot before the
 * first of them; every other entry's are its own record's, against the snapshot before it.
 */
export function cardsBasis(patches: readonly Patch[], patch: Patch): CardsBasis {
  const first = rollsUp(patch) ? patch.includes?.[0] : undefined;
  const from = first ?? patch.version;
  const at = patches.findIndex((entry) => entry.version === from);
  const before = at <= 0 ? null : (patches[at - 1]?.version ?? null);
  return first === undefined ? { patch, before } : { patch: { ...patch, changes: rolledUpChanges(patch, patches) }, before };
}

/** A line for a major whose line `RELEASES` does not write yet, named by its note. */
function unwrittenRelease(patch: Patch): Release {
  return { id: patch.version, name: playerTitle(patch), summary: "", technical: [] };
}

/**
 * R724000, R1369000: the patches by release line, newest line first, each line's patches newest first.
 * Patches before every major form Earlier patches; every other patch joins the line open before it, but
 * a micro an entry's `includes` names joins that entry's line (R3944001): a major shipped after micros
 * holds them in its own line, though they came before it.
 */
export function releaseGroups(patches: readonly Patch[], releases: readonly Release[]): ReleaseGroup[] {
  const groups: { release: Release; patches: Patch[] }[] = [];
  const major = majors(patches);
  const by = includedBy(patches);
  const position = new Map(patches.map((patch, at) => [patch.version, at]));
  const waiting = new Map<string, Patch[]>();
  let opened = 0;
  patches.forEach((patch, at) => {
    const includer = by.get(patch.version);
    // Only an entry after the micro takes it; one that names a micro it does not follow leaves it in place.
    if (includer !== undefined && major[at] !== true && (position.get(includer) ?? -1) > at) {
      waiting.set(includer, [...(waiting.get(includer) ?? []), patch]);
      return;
    }
    let open = groups.at(-1);
    if (major[at] === true || open === undefined) {
      const release = major[at] === true ? (releases[opened] ?? unwrittenRelease(patch)) : EARLIER_RELEASE;
      if (major[at] === true) opened += 1;
      open = { release, patches: [] };
      groups.push(open);
    }
    open.patches.push(...(waiting.get(patch.version) ?? []), patch);
    waiting.delete(patch.version);
  });
  return groups.reverse().map((group) => ({ release: group.release, patches: group.patches.reverse() }));
}

/**
 * R1369000: the technical log's lines players read, by the version of the X they were logged on:
 * App and AI entries that have a player line, in the log's order. Internal entries are the record's.
 */
export function technicalLines(entries: readonly TechnicalEntry[]): ReadonlyMap<string, readonly string[]> {
  const lines = new Map<string, string[]>();
  for (const entry of entries) {
    if (entry.kind === "internal" || entry.player === undefined || entry.player.trim() === "") continue;
    const list = lines.get(entry.version) ?? [];
    list.push(entry.player);
    lines.set(entry.version, list);
  }
  return lines;
}
