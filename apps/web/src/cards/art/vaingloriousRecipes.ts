// R5865552: the held Vainglorious set's placeholder art, one scene recipe per entry, drawn through the procedural painter
// as Infinite Assault's (R4577009), Felinors vs Humans' (R5264000) and Stinkyscape++'s (#5689) are (ART.md): an arena's
// item shop and heroes in Classic's storybook look. An Item stands on the shop counter as its kind (`ITEM_DETAILS`), a
// unit holds a lane (a Heroic one has a scene of its own, `VAINGLORIOUS_HERO_SCENES`), a spell bursts over it, a field is the arena, a trap a ward in the brush; a Legendary or Mythic adds
// a set piece (`setPiece`) to clear its floor. Nothing turns and nothing is gold (Radiant's). Only `VAINGLORIOUS_PREFIX`
// ids are keys, so no shipped picture moves (R503). The table runs in card order, tokens after their card.

import { hashId, round2, seededRandom } from "./hash.ts";
import type { FigureRecipe, PaletteName, SceneLayer, ScenePlacement, SceneRecipe } from "./scene.ts";
import type { SceneryPartId } from "./sceneKit.ts";

export const VAINGLORIOUS_PREFIX = "vainglorious-";

/** The template an entry's scene is drawn from: an Item's shop counter, a hero's lane, a spell, the arena, a ward in the brush. */
export type VgTemplate = "shop" | "hero" | "spell" | "field" | "trap";

/** The set piece a scene draws over its template: none, a Legendary's or a Mythic's, by the rarity the card prints. */
export type VgRank = "plain" | "legendary" | "mythic";

/** An entry's own subject part, its paint, count and scale against the template's. */
export type VgDetail = {
  readonly prop?: SceneryPartId;
  readonly paint?: PaletteName;
  readonly count?: number;
  readonly size?: number;
};

/** The six Item tags the set prints, each an Item's kind (R5865552). */
export type ItemTag = "Item" | "Defense-Item" | "Power-Item" | "Crystal-Item" | "Utility-Item" | "Consumable-Item";

/** What an Item of each kind is on the counter, in its tag chip's colours (cards.css). */
export const ITEM_DETAILS: Readonly<Record<ItemTag, VgDetail>> = {
  Item: { prop: "chest", paint: "brass-500" },
  "Defense-Item": { prop: "shield", paint: "blue-600" },
  "Power-Item": { prop: "blade", paint: "red-500" },
  "Crystal-Item": { prop: "crystal", paint: "cyan-400", size: 1.2 },
  "Utility-Item": { prop: "map", paint: "slate-100" },
  "Consumable-Item": { prop: "flask", paint: "red-400", size: 1.2 },
};

/** Every entry, tokens included, in card order, with its template, rank and subject. */
export const VAINGLORIOUS_SCENE_CARDS: readonly (readonly [string, VgTemplate, VgRank, VgDetail?])[] = [
  ["vainglorious-001", "spell", "plain", { prop: "portal" }], // Cataclysm Black
  ["vainglorious-002", "spell", "plain", { prop: "cog" }], // Evil Engine
  ["vainglorious-003", "hero", "plain", { prop: "notebook" }], // 3-Mans Truther
  ["vainglorious-004", "spell", "legendary", { prop: "portal" }], // Mobile Losers
  ["vainglorious-004-1", "hero", "legendary", { prop: "controller" }], // Top Mobile Loser
  ["vainglorious-004-2", "hero", "legendary", { prop: "beast" }], // Jungle Mobile Loser
  ["vainglorious-004-3", "hero", "legendary", { prop: "beast" }], // Mid Mobile Loser
  ["vainglorious-004-4", "hero", "legendary", { prop: "beast" }], // Support Mobile Loser
  ["vainglorious-004-5", "hero", "legendary", { prop: "beast" }], // Bot Mobile Loser
  ["vainglorious-005", "shop", "plain", ITEM_DETAILS["Defense-Item"]], // Oakheart
  ["vainglorious-006", "shop", "plain", ITEM_DETAILS["Defense-Item"]], // Reflex Block
  ["vainglorious-007", "shop", "plain", { ...ITEM_DETAILS["Defense-Item"], prop: "helmet" }], // Metal Jacket
  ["vainglorious-008", "shop", "plain", ITEM_DETAILS["Defense-Item"]], // Aegis
  ["vainglorious-009", "shop", "plain", { ...ITEM_DETAILS["Defense-Item"], prop: "shield" }], // Slumbering Husk
  ["vainglorious-010", "shop", "plain", { ...ITEM_DETAILS["Defense-Item"], prop: "heal-fountain" }], // Lifespring
  ["vainglorious-011", "shop", "plain", { ...ITEM_DETAILS["Defense-Item"], prop: "heal-fountain" }], // Fountain of Renewal
  ["vainglorious-012", "shop", "plain", { ...ITEM_DETAILS["Defense-Item"], prop: "helmet" }], // Atlas Pauldron
  ["vainglorious-013", "hero", "plain", { prop: "beast" }], // Ishtar
  ["vainglorious-013-1", "hero", "plain", { prop: "blade" }], // Living Blade
  ["vainglorious-014", "shop", "plain", { ...ITEM_DETAILS["Utility-Item"], prop: "jelly-bean" }], // Teleport Beans
  ["vainglorious-015", "shop", "plain", { ...ITEM_DETAILS["Utility-Item"], prop: "boot-clamp" }], // Sprint Boots
  ["vainglorious-016", "hero", "plain", { prop: "soldier" }], // Lance
  ["vainglorious-017", "hero", "plain", { prop: "beast" }], // Krul
  ["vainglorious-018", "hero", "legendary", { prop: "soldier" }], // Celeste
  ["vainglorious-018-1", "hero", "legendary", { prop: "sand-glass" }], // Fallen Star
  ["vainglorious-019", "shop", "plain", ITEM_DETAILS["Power-Item"]], // Minion's Foot
  ["vainglorious-020", "shop", "plain", { ...ITEM_DETAILS["Power-Item"], prop: "closed-tome" }], // Book of Eulogies
  ["vainglorious-021", "shop", "plain", ITEM_DETAILS["Power-Item"]], // Blazing Salvo
  ["vainglorious-022", "shop", "plain", { ...ITEM_DETAILS["Power-Item"], prop: "blade" }], // Sorrow Blade
  ["vainglorious-023", "shop", "plain", ITEM_DETAILS["Power-Item"]], // Bonesaw
  ["vainglorious-024", "shop", "plain", ITEM_DETAILS["Power-Item"]], // Breaking Point
  ["vainglorious-025", "shop", "plain", ITEM_DETAILS["Power-Item"]], // Tornado Trigger
  ["vainglorious-026", "shop", "plain", { ...ITEM_DETAILS["Power-Item"], prop: "eye" }], // Tyrant's Monocle
  ["vainglorious-027", "shop", "plain", ITEM_DETAILS["Power-Item"]], // Lucky Strike
  ["vainglorious-028", "shop", "plain", { ...ITEM_DETAILS["Power-Item"], prop: "bow" }], // Tension Bow
  ["vainglorious-029", "shop", "plain", { ...ITEM_DETAILS["Power-Item"], prop: "mask" }], // Serpent Mask
  ["vainglorious-030", "shop", "plain", { ...ITEM_DETAILS["Utility-Item"], prop: "open-hand" }], // Thieves Gloves
  ["vainglorious-031", "shop", "plain", { ...ITEM_DETAILS["Consumable-Item"], prop: "lantern" }], // VG Flare
  ["vainglorious-032", "shop", "plain", { ...ITEM_DETAILS["Consumable-Item"], prop: "vial" }], // Halcyon Potion
  ["vainglorious-033", "hero", "plain", { prop: "house-cat" }], // Glaive
  ["vainglorious-034", "hero", "plain", { prop: "beast" }], // Taka
  ["vainglorious-035", "hero", "legendary", { prop: "beast" }], // Grumpjaw
  ["vainglorious-036", "hero", "legendary", { prop: "soldier" }], // Tanyay
  ["vainglorious-037", "hero", "plain", { prop: "soldier" }], // Ardan
  ["vainglorious-038", "hero", "mythic"], // Miho
  ["vainglorious-039", "hero", "plain", { prop: "lantern" }], // Coldlight Joracle
  ["vainglorious-040", "hero", "legendary", { prop: "dragon" }], // Alpha
  ["vainglorious-041", "shop", "plain", { ...ITEM_DETAILS["Utility-Item"], prop: "ray-gun" }], // Flare Gun
  ["vainglorious-042", "shop", "plain", { ...ITEM_DETAILS["Utility-Item"], prop: "crown" }], // Storm Crown
  ["vainglorious-043", "shop", "plain", { ...ITEM_DETAILS["Utility-Item"], prop: "ice-cube" }], // Shiversteel
  ["vainglorious-044", "hero", "legendary"], // Catherine
  ["vainglorious-045", "hero", "plain", { prop: "dragon" }], // Twilight Drake
  ["vainglorious-046", "hero", "plain", { prop: "dragon" }], // Midnight Drake
  ["vainglorious-047", "hero", "plain", { prop: "dragon" }], // Sunrise Drake
  ["vainglorious-048", "hero", "plain", { prop: "dragon" }], // Midday Drake
  ["vainglorious-049", "hero", "plain", { prop: "dragon" }], // Drake Breeder
  ["vainglorious-050", "spell", "plain", { prop: "dragon" }], // Conjure Drakes
  ["vainglorious-051", "hero", "plain", { prop: "dragon" }], // GIGA Drake
  ["vainglorious-052", "hero", "plain", { prop: "house-cat" }], // Koshka
  ["vainglorious-053", "shop", "plain", ITEM_DETAILS["Crystal-Item"]], // Crystal Bit
  ["vainglorious-054", "hero", "legendary", { prop: "soldier" }], // Viola
  ["vainglorious-054-1", "spell", "legendary", { prop: "bell" }], // Harmony Note
  ["vainglorious-054-2", "spell", "legendary", { prop: "bell" }], // Discord Note
  ["vainglorious-055", "shop", "plain", ITEM_DETAILS["Crystal-Item"]], // Shatterglass
  ["vainglorious-056", "shop", "plain", { ...ITEM_DETAILS["Consumable-Item"], prop: "flask" }], // Healing Flask
  ["vainglorious-057", "shop", "plain", { ...ITEM_DETAILS["Crystal-Item"], prop: "gem-ball" }], // Eclipse Prism
  ["vainglorious-058", "shop", "plain", { ...ITEM_DETAILS["Crystal-Item"], prop: "gem-ball" }], // Heavy Prism
  ["vainglorious-059", "shop", "plain", ITEM_DETAILS["Crystal-Item"]], // Frostburn
  ["vainglorious-060", "shop", "plain", ITEM_DETAILS["Crystal-Item"]], // Broken Myth
  ["vainglorious-061", "hero", "legendary", { prop: "beast" }], // Churnwalker
  ["vainglorious-062", "shop", "plain", { ...ITEM_DETAILS["Crystal-Item"], prop: "bulbs" }], // Alternating Current
  ["vainglorious-062-1", "spell", "plain", { prop: "bulbs" }], // Second Jolt
  ["vainglorious-063", "hero", "plain", { prop: "beast" }], // Kestrel
  ["vainglorious-064", "shop", "plain", { ...ITEM_DETAILS["Crystal-Item"], prop: "bulbs" }], // Void Battery
  ["vainglorious-065", "shop", "plain", { ...ITEM_DETAILS["Crystal-Item"], prop: "cog" }], // Clockwork
  ["vainglorious-066", "hero", "plain", { prop: "soldier" }], // Baron
  ["vainglorious-067", "hero", "plain", { prop: "soldier" }], // Vox
  ["vainglorious-068", "hero", "plain", { prop: "soldier" }], // Angry Alex
  ["vainglorious-069", "hero", "mythic"], // Yates
  ["vainglorious-070", "field", "plain", { prop: "cog" }], // Windmill
  ["vainglorious-071", "hero", "plain", { prop: "soldier" }], // Mr. Wide
  ["vainglorious-072", "hero", "plain", { prop: "soldier" }], // Ringo
  ["vainglorious-073", "hero", "plain", { prop: "soldier" }], // Baptiste
  ["vainglorious-074", "spell", "plain", { prop: "vial" }], // Unstable Potion
  ["vainglorious-075", "spell", "plain", { prop: "vial" }], // Stable Potion
  ["vainglorious-076", "hero", "plain", { prop: "vial" }], // Potion Launcher
  ["vainglorious-077", "spell", "plain", { prop: "vial" }], // Potion of Madness
  ["vainglorious-078", "spell", "plain", { prop: "vial" }], // Otherworldly Potions
  ["vainglorious-078-1", "spell", "plain", { prop: "vial" }], // Blastcrystal Potion
  ["vainglorious-078-2", "spell", "plain", { prop: "vial" }], // Volcanic Potion
  ["vainglorious-078-3", "spell", "plain", { prop: "vial" }], // Greater Healing Potion
  ["vainglorious-079", "hero", "plain", { prop: "telescope" }], // Arch Astrologist
  ["vainglorious-079-1", "hero", "plain", { prop: "telescope" }], // Arch Astrologist Prime
  ["vainglorious-080", "hero", "mythic", { prop: "cog" }], // Yile, Mechanical Anomaly
  ["vainglorious-080-1", "hero", "mythic", { prop: "cog" }], // Yile, Mechanical Anomaly Prime
  ["vainglorious-080-2", "hero", "mythic", { prop: "cog" }], // Yile, Mechanical Anomaly Prime Prime
  ["vainglorious-080-3", "spell", "mythic", { prop: "cog" }], // Mechanic Break mk1
  ["vainglorious-080-4", "spell", "mythic", { prop: "cog" }], // Mechanic Break mk2
  ["vainglorious-080-5", "spell", "mythic", { prop: "cog" }], // Mechanic Break mk3
  ["vainglorious-080-6", "hero", "mythic", { prop: "drone-core" }], // Fusatron-3000
  ["vainglorious-081", "spell", "mythic"], // The Mimicked Otherworld
  ["vainglorious-081-1", "field", "mythic", { prop: "ice-cube" }], // Mimicked Frost Lich
  ["vainglorious-081-2", "hero", "mythic", { prop: "wisp" }], // Mimicked Elemental
  ["vainglorious-081-3", "field", "mythic", { prop: "ghost-figure" }], // Mimicked Shadowreaper
  ["vainglorious-081-4", "field", "mythic", { prop: "ghost-figure" }], // Mimicked The Hollow
  ["vainglorious-081-5", "field", "mythic", { prop: "dagger" }], // Mimicked Bloodreaver
  ["vainglorious-082", "spell", "legendary", { prop: "hologram" }], // DC Glitch
  ["vainglorious-083", "hero", "plain", { prop: "gift" }], // Make-a-Wish Felinor
  ["vainglorious-084", "hero", "plain", { prop: "soldier" }], // SAW
  ["vainglorious-085", "hero", "plain", { prop: "beast" }], // TmackTrogg
  ["vainglorious-086", "hero", "plain", { prop: "beast" }], // TmackTroggasaur
  ["vainglorious-087", "spell", "plain", { prop: "sack" }], // Big Grab Bag
  ["vainglorious-087-1", "spell", "plain", { prop: "hammer" }], // Reforger
  ["vainglorious-088", "spell", "plain", { prop: "sack" }], // Small Grab Bag
  ["vainglorious-089", "field", "plain", { prop: "anvil" }], // Eternal Forge
  ["vainglorious-090", "spell", "plain", { prop: "dagger" }], // Armed and Dangerous
  ["vainglorious-091", "spell", "mythic", { prop: "crown" }], // Coronation
  ["vainglorious-092", "shop", "plain", ITEM_DETAILS["Consumable-Item"]], // Weapon Infusion
  ["vainglorious-093", "shop", "plain", ITEM_DETAILS["Consumable-Item"]], // Crystal Infusion
  ["vainglorious-094", "hero", "plain", { prop: "beast" }], // Phinn
  ["vainglorious-095", "spell", "mythic", { prop: "portal" }], // Craft an Item
  ["vainglorious-096", "field", "mythic", { prop: "cog" }], // Hero's Journey
  ["vainglorious-096-1", "hero", "mythic"], // The Last Hero
  ["vainglorious-096-2", "hero", "mythic"], // Heir of the Last Light
  ["vainglorious-097", "hero", "legendary", { prop: "beast" }], // Apex Predator Dario
  ["vainglorious-097-1", "hero", "legendary", { prop: "beast" }], // MOUSE
  ["vainglorious-097-2", "field", "mythic", { prop: "beast" }], // Mimicked Deathstalker
  ["vainglorious-098", "spell", "legendary", { prop: "portal" }], // ICE
  ["vainglorious-099", "spell", "plain", { prop: "portal" }], // Glory
  ["vainglorious-100", "hero", "plain", { prop: "soldier" }], // Street Magician
  ["vainglorious-101", "spell", "legendary", { prop: "portal" }], // VG Item Shop
  ["vainglorious-102", "spell", "legendary", { prop: "portal" }], // Jamazon Jrime
  ["vainglorious-103", "hero", "plain", { prop: "beast" }], // Crystal Hoarder
  ["vainglorious-104", "hero", "plain", { prop: "soldier" }], // Spell Casting Initiate
  ["vainglorious-105", "hero", "plain", { prop: "soldier" }], // High Rolling Initiate
  ["vainglorious-106", "hero", "legendary"], // Lyra
  ["vainglorious-107", "hero", "plain", { prop: "soldier" }], // Professor's Pet
  ["vainglorious-108", "shop", "plain", ITEM_DETAILS["Utility-Item"]], // War Treads
  ["vainglorious-109", "hero", "legendary", { prop: "beast" }], // Super Evil GIGAcorp
  ["vainglorious-110", "spell", "plain", { prop: "portal" }], // Baron's Power Play
  ["vainglorious-111", "hero", "plain", { prop: "soldier" }], // Jacobi Trash Plebian
  ["vainglorious-112", "shop", "plain", ITEM_DETAILS["Consumable-Item"]], // Level Juice
  ["vainglorious-113", "hero", "plain", { prop: "soldier" }], // Pound Packer
  ["vainglorious-114", "shop", "plain", ITEM_DETAILS["Consumable-Item"]], // Scout Trap
  ["vainglorious-115", "shop", "plain", ITEM_DETAILS["Consumable-Item"]], // Scout Mine
  ["vainglorious-116", "shop", "plain", ITEM_DETAILS["Utility-Item"]], // Contraption
  ["vainglorious-117", "shop", "plain", ITEM_DETAILS["Crystal-Item"]], // Aftershock
  ["vainglorious-118", "shop", "plain", ITEM_DETAILS["Crystal-Item"]], // Eve of Harvest
  ["vainglorious-119", "spell", "plain", { prop: "portal" }], // Soulfire
  ["vainglorious-120", "field", "legendary", { prop: "cog" }], // Rivershop
  ["vainglorious-121", "field", "plain", { prop: "cog" }], // Cull
  ["vainglorious-122", "hero", "plain", { prop: "soldier" }], // Questing Adventurer
  ["vainglorious-123", "hero", "plain", { prop: "soldier" }], // Commander of the Guard
  ["vainglorious-123-1", "hero", "plain", { prop: "soldier" }], // Guard Protector
  ["vainglorious-124", "hero", "plain", { prop: "soldier" }], // Songbird
  ["vainglorious-125", "hero", "plain", { prop: "soldier" }], // Blackfeather
  ["vainglorious-126", "field", "plain", { prop: "cog" }], // Entrench
  ["vainglorious-127", "hero", "plain", { prop: "soldier" }], // Silvernail
  ["vainglorious-128", "spell", "plain", { prop: "portal" }], // Ultimate Bravery
  ["vainglorious-129", "spell", "plain", { prop: "portal" }], // 5v5 ARAM
  ["vainglorious-130", "spell", "plain", { prop: "portal" }], // 3v3 ARAM
  ["vainglorious-131", "hero", "plain", { prop: "soldier" }], // Brazen Billy
  ["vainglorious-132", "hero", "plain", { prop: "beast" }], // Turret
  ["vainglorious-133", "spell", "legendary", { prop: "portal" }], // Disenchant Button
  ["vainglorious-134", "shop", "plain", ITEM_DETAILS["Utility-Item"]], // Travel Boots
  ["vainglorious-135", "shop", "plain", ITEM_DETAILS["Utility-Item"]], // Journey Boots
  ["vainglorious-136", "hero", "plain", { prop: "soldier" }], // Shoe Seller
  ["vainglorious-137", "hero", "plain", { prop: "soldier" }], // Small Shopper
  ["vainglorious-138", "spell", "plain", { prop: "portal" }], // Big Haul
  ["vainglorious-139", "spell", "plain", { prop: "portal" }], // Consumable Subscription
  ["vainglorious-140", "hero", "plain", { prop: "soldier" }], // Scrappy Inventor
  ["vainglorious-141", "hero", "plain", { prop: "beast" }], // Gold Treant
  ["vainglorious-142", "hero", "plain", { prop: "beast" }], // Healing Treant
  ["vainglorious-143", "hero", "plain", { prop: "beast" }], // Crystal Treant
  ["vainglorious-144", "hero", "plain", { prop: "beast" }], // Weapon Treant
  ["vainglorious-145", "spell", "plain", { prop: "portal" }], // Book of Treants
  ["vainglorious-146", "spell", "plain", { prop: "portal" }], // Living Forest
  ["vainglorious-147", "spell", "plain", { prop: "portal" }], // Treant Summoning
  ["vainglorious-148", "hero", "plain", { prop: "beast" }], // Gold Miner
  ["vainglorious-149", "hero", "plain", { prop: "beast" }], // The Kraken
  ["vainglorious-150", "field", "plain", { prop: "cog" }], // Munion Seed
  ["vainglorious-151", "hero", "plain", { prop: "beast" }], // Skaarf
  ["vainglorious-151-1", "hero", "plain", { prop: "cog" }], // Goo Puddle
  ["vainglorious-152", "hero", "plain", { prop: "beast" }], // Lorelai
  ["vainglorious-153", "hero", "plain", { prop: "soldier" }], // Rona
  ["vainglorious-153-1", "hero", "plain", { prop: "beast" }], // Ruptured Ground
  ["vainglorious-154", "hero", "plain", { prop: "beast" }], // Petal
  ["vainglorious-155", "spell", "plain", { prop: "portal" }], // Common Trace
  ["vainglorious-156", "spell", "plain", { prop: "portal" }], // Rare Trace
  ["vainglorious-157", "spell", "plain", { prop: "portal" }], // Epic Trace
  ["vainglorious-158", "spell", "legendary", { prop: "portal" }], // Legendary Trace
  ["vainglorious-159", "spell", "mythic", { prop: "portal" }], // Mythic Trace
  ["vainglorious-160", "spell", "plain", { prop: "portal" }], // Pair of Traces
  ["vainglorious-161", "hero", "plain", { prop: "soldier" }], // Ocean Tracenami
  ["vainglorious-162", "hero", "legendary", { prop: "soldier" }], // Joule
  ["vainglorious-163", "spell", "plain", { prop: "portal" }], // Roll Lock: Top
  ["vainglorious-164", "spell", "plain", { prop: "portal" }], // Roll Lock: Jungle
  ["vainglorious-165", "spell", "plain", { prop: "portal" }], // Roll Lock: Mid
  ["vainglorious-166", "spell", "plain", { prop: "portal" }], // Roll Lock: Support
  ["vainglorious-167", "spell", "plain", { prop: "portal" }], // Roll Lock: Bot
  ["vainglorious-168", "spell", "plain", { prop: "portal" }], // Roll Queue Enabled
  ["vainglorious-169", "spell", "plain", { prop: "portal" }], // Meta Plays
  ["vainglorious-170", "field", "plain", { prop: "cog" }], // Gachaholics Anonymous
  ["vainglorious-171", "spell", "plain", { prop: "portal" }], // Swear Roll
  ["vainglorious-172", "hero", "plain", { prop: "beast" }], // Crystal Miner
  ["vainglorious-173", "spell", "plain", { prop: "portal" }], // One Trick
  ["vainglorious-174", "spell", "plain", { prop: "portal" }], // Two Trick
  ["vainglorious-176", "spell", "plain", { prop: "portal" }], // Release a Beast
  ["vainglorious-177", "hero", "legendary"], // Malene
  ["vainglorious-178", "hero", "plain", { prop: "soldier" }], // Manor Attendant
  ["vainglorious-179", "hero", "legendary", { prop: "soldier" }], // Miho Main
  ["vainglorious-180", "hero", "plain", { prop: "beast" }], // Minion Miner
  ["vainglorious-180-1", "hero", "plain", { prop: "beast" }], // Stabby Minion
  ["vainglorious-180-2", "hero", "plain", { prop: "beast" }], // Shooty Minion
  ["vainglorious-180-3", "hero", "plain", { prop: "beast" }], // Big Minion
  ["vainglorious-180-4", "hero", "plain", { prop: "beast" }], // Minion Captain
  ["vainglorious-181", "spell", "plain", { prop: "portal" }], // Minion Trickle
  ["vainglorious-182", "spell", "plain", { prop: "portal" }], // Minion Wave
  ["vainglorious-183", "field", "plain", { prop: "cog" }], // Minion Cave
  ["vainglorious-184", "spell", "plain", { prop: "portal" }], // Minion Tower
  ["vainglorious-185", "hero", "plain", { prop: "beast" }], // Armory
  ["vainglorious-186", "spell", "plain", { prop: "portal" }], // Vain Protections
  ["vainglorious-187", "spell", "plain", { prop: "portal" }], // Halcyon Fold
  ["vainglorious-188", "hero", "plain", { prop: "beast" }], // Ghostwing
  ["vainglorious-189", "hero", "plain", { prop: "beast" }], // Blackclaw
  ["vainglorious-190", "spell", "mythic", { prop: "portal" }], // Deal with the Devil
  ["vainglorious-191", "hero", "legendary", { prop: "beast" }], // Vain Crystal
  ["vainglorious-191-1", "spell", "legendary", { prop: "portal" }], // Rupture Cascade
  ["vainglorious-191-2", "spell", "legendary", { prop: "portal" }], // Halcyon Missiles
  ["vainglorious-192", "spell", "legendary", { prop: "portal" }], // Call to Chaos (Vain Edition)
  ["vainglorious-192-1", "hero", "legendary", { prop: "beast" }], // Vain Golem
  ["vainglorious-192-2", "hero", "legendary", { prop: "beast" }], // Glory Golem
  ["vainglorious-193", "spell", "legendary", { prop: "portal" }], // Call to Chaos (Glorious Edition)
  ["vainglorious-194", "field", "plain", { prop: "cog" }], // Diamond Hands
  ["vainglorious-195", "trap", "plain", { prop: "eye" }], // Black Hands
  ["vainglorious-196", "field", "legendary", { prop: "cog" }], // Certified Throwcon
  ["vainglorious-197", "field", "plain", { prop: "cog" }], // Tempo Discard
  ["vainglorious-198", "hero", "plain", { prop: "soldier" }], // Stinky Coder
  ["vainglorious-199", "field", "plain", { prop: "cog" }], // A Dance with Fate
  ["vainglorious-200", "field", "plain", { prop: "cog" }], // In Pursuit of Arcane Dust
  ["vainglorious-201", "field", "plain", { prop: "cog" }], // Learning to Spell
  ["vainglorious-202", "field", "plain", { prop: "cog" }], // Paper Weights
  ["vainglorious-203", "spell", "plain", { prop: "portal" }], // Snom Bunny Water
  ["vainglorious-204", "spell", "plain", { prop: "portal" }], // Fireball
  ["vainglorious-205", "spell", "plain", { prop: "portal" }], // Pyro Blast
  ["vainglorious-206", "spell", "plain", { prop: "portal" }], // Crackle
  ["vainglorious-207", "spell", "plain", { prop: "portal" }], // Lightning Bolt
  ["vainglorious-208", "spell", "plain", { prop: "portal" }], // Rolling Fireball
  ["vainglorious-209", "field", "legendary", { prop: "cog" }], // Skill Based Match Making
  ["vainglorious-210", "field", "legendary", { prop: "cog" }], // Unit Mastery
  ["vainglorious-211", "field", "legendary", { prop: "cog" }], // Unbalanced 5-Stack
  ["vainglorious-212", "field", "legendary", { prop: "cog" }], // Boosting Session
  ["vainglorious-213", "field", "mythic", { prop: "cog" }], // Ranked Lobby
  ["vainglorious-214", "shop", "plain", { ...ITEM_DETAILS["Defense-Item"], prop: "shield" }], // Capacitor Plate
  ["vainglorious-215", "field", "legendary", { prop: "cog" }], // Frozen Through Time
  ["vainglorious-215-1", "spell", "legendary", { prop: "portal" }], // The First Winter
  ["vainglorious-215-2", "spell", "legendary", { prop: "portal" }], // The Second Winter
  ["vainglorious-215-3", "spell", "legendary", { prop: "portal" }], // The Third Winter
  ["vainglorious-215-4", "spell", "legendary", { prop: "portal" }], // Coldsnap
  ["vainglorious-215-5", "spell", "legendary", { prop: "portal" }], // Permafrost
  ["vainglorious-215-6", "hero", "legendary", { prop: "beast" }], // Hrimthurr
  ["vainglorious-215-7", "field", "legendary", { prop: "cog" }], // Fimbulwinter
  ["vainglorious-216", "shop", "plain", ITEM_DETAILS["Utility-Item"]], // Superscout 2000
  ["vainglorious-217", "spell", "plain", { prop: "portal" }], // KY's Archive
  ["vainglorious-218", "spell", "plain", { prop: "portal" }], // Weighted Trace
  ["vainglorious-219", "spell", "plain", { prop: "portal" }], // Sovereigns Rise
  ["vainglorious-220", "hero", "plain", { prop: "beast" }], // The Forgotten
  ["vainglorious-t-cheap-covenant", "shop", "plain", { prop: "scroll", paint: "slate-100" }], // Cheap Covenant
  ["vainglorious-t-professional-covenant", "shop", "plain", { prop: "scroll", paint: "blue-600" }], // Professional Covenant
  ["vainglorious-t-elite-covenant", "shop", "plain", { prop: "scroll", paint: "red-500", size: 1.2 }], // Elite Covenant
  ["vainglorious-t-supreme-covenant", "shop", "plain", { prop: "ink-seal", paint: "brass-500", size: 1.3 }], // Supreme Covenant

];

const PLACEHOLDER_SALT = 0x58655520;
const OFFSET = 6;
const EMBLEM_LEFT = 18;
const EMBLEM_RIGHT = 82;
const EMBLEM_TOP = 28;
const EMBLEM_SIZE = 5;
const PROP_SPREAD: readonly [number, number] = [12, 4];
/** Where a set piece's stars and sparks go on a Heroic scene (#10012): above and below the hero's face. */
const HERO_STARS_Y = 9;
const HERO_SPARKS_Y = 78;

type Vary = { move(at: number): number; flip(): 1 | -1 };

function varyFor(id: string): Vary {
  const rng = seededRandom((hashId(id) ^ PLACEHOLDER_SALT) >>> 0);
  return {
    move: (at) => round2(at + (rng() * 2 - 1) * OFFSET),
    flip: () => (rng() < 0.5 ? 1 : -1),
  };
}

function placed(v: Vary, detail: VgDetail, fallback: SceneryPartId, x: number, y: number, scale: number): ScenePlacement {
  const base: ScenePlacement = { part: detail.prop ?? fallback, x: v.move(x), y: v.move(y), scale: round2(scale * (detail.size ?? 1)), flip: v.flip() };
  const painted = detail.paint === undefined ? base : { ...base, paint: detail.paint };
  return detail.count === undefined ? painted : { ...painted, count: detail.count, spread: PROP_SPREAD };
}

// Counted parts: `stars` draws 8 to 12 shapes a copy, `motes` 3 to 6, `sparks` 3 to 5, `halo` 3.
const stars = (v: Vary): ScenePlacement => ({ part: "stars", x: v.move(50), y: v.move(18), scale: 1.4, count: 2, spread: [26, 8] });
const halo = (v: Vary, paint: PaletteName): ScenePlacement => ({ part: "halo", x: v.move(50), y: v.move(56), scale: 2, paint });
const motes = (v: Vary, paint: PaletteName): ScenePlacement => ({ part: "motes", x: v.move(50), y: v.move(44), scale: 1.2, count: 3, spread: [20, 16], paint });
const sparks = (v: Vary, paint: PaletteName): ScenePlacement => ({ part: "sparks", x: v.move(50), y: v.move(58), scale: 1.3, count: 2, spread: [16, 12], paint });

type Layers = Readonly<Record<SceneLayer, readonly ScenePlacement[]>>;

type Drawn = Pick<SceneRecipe, "sky" | "light"> & { readonly layers: Layers };

const TEMPLATES: Readonly<Record<VgTemplate, (v: Vary, detail: VgDetail) => Drawn>> = {
  // The item shop: the item on its counter, its wares behind.
  shop: (v, d) => ({
    sky: ["wood-900", "brass-800"],
    light: { x: 50, y: 60, r: 36, paint: "orange-400", opacity: 0.32 },
    layers: {
      sky: [
        { part: "chandelier", x: v.move(50), y: 10, scale: 1 },
        { part: "bunting", x: 50, y: 6, scale: 1.2, paint: "red-600" },
      ],
      far: [
        { part: "shelf", x: v.move(20), y: v.move(46), scale: 1.1 },
        { part: "weapon-rack", x: v.move(82), y: v.move(52), scale: 1, flip: -1 },
      ],
      mid: [
        { part: "counter", x: 50, y: v.move(86), scale: 1.3 },
        { part: "coin-stack", x: v.move(28), y: v.move(78), scale: 0.8 },
      ],
      subject: [placed(v, d, "chest", 52, 68, 1.3), { part: "coins", x: v.move(72), y: v.move(78), scale: 0.7 }],
      near: [
        { part: "crate", x: v.move(10), y: 100, scale: 1.2 },
        { part: "sack", x: v.move(90), y: 100, scale: 1.1, flip: -1 },
      ],
      light: [halo(v, "orange-400"), { part: "light-shaft", x: v.move(70), y: 14, scale: 1, paint: "white" }],
      particles: [motes(v, "orange-400"), sparks(v, "white")],
    },
  }),
  // A hero on a lane at sunset, the towers behind.
  hero: (v, d) => ({
    sky: ["blue-800", "orange-400"],
    light: { x: 50, y: 52, r: 36, paint: "orange-400", opacity: 0.3 },
    layers: {
      sky: [
        { part: "cloud", x: v.move(28), y: v.move(18), scale: 1.2, paint: "slate-100" },
        { part: "sun-disc", x: v.move(78), y: v.move(22), scale: 0.8 },
      ],
      far: [
        { part: "tower", x: v.move(16), y: v.move(56), scale: 1, paint: "blue-700" },
        { part: "tower", x: v.move(84), y: v.move(58), scale: 0.9, flip: -1, paint: "red-600" },
      ],
      mid: [
        { part: "lanes", x: 50, y: v.move(84) },
        { part: "tall-grass", x: v.move(78), y: v.move(86), scale: 1 },
      ],
      subject: [placed(v, d, "soldier", 50, 76, 1.5), { part: "banner", x: v.move(30), y: v.move(80), scale: 0.9, paint: "blue-700" }],
      near: [
        { part: "bush", x: v.move(10), y: 100, scale: 1.2 },
        { part: "crystal", x: v.move(90), y: 98, scale: 1, paint: "cyan-400" },
      ],
      light: [halo(v, "orange-400"), { part: "god-rays", x: v.move(50), y: 8, scale: 0.9, paint: "white" }],
      particles: [motes(v, "white"), { part: "leaves", x: v.move(50), y: v.move(60), scale: 1 }],
    },
  }),
  // An ability's burst over the lanes, a rune ring under it.
  spell: (v, d) => ({
    sky: ["violet-700", "blue-900"],
    light: { x: 50, y: 50, r: 38, paint: "cyan-400", opacity: 0.32 },
    layers: {
      sky: [stars(v), { part: "moon", x: v.move(78), y: v.move(20), scale: 0.7 }],
      far: [
        { part: "hills", x: 50, y: v.move(70), paint: "green-700" },
        { part: "tower", x: v.move(80), y: v.move(62), scale: 0.8, fade: 0.8, paint: "red-600" },
      ],
      mid: [
        { part: "lanes", x: 50, y: v.move(86) },
        { part: "rune-circle", x: v.move(50), y: v.move(80), scale: 1, paint: "cyan-400" },
      ],
      subject: [placed(v, d, "orb", 50, 54, 1.5), { part: "crystal", x: v.move(26), y: v.move(70), scale: 0.9, paint: "violet-300" }],
      near: [
        { part: "boulder", x: v.move(12), y: 98, scale: 1.1 },
        { part: "tall-grass", x: v.move(88), y: 98, scale: 1.1, flip: -1 },
      ],
      light: [halo(v, "cyan-400"), { part: "light-shaft", x: v.move(50), y: 12, scale: 1, paint: "violet-300" }],
      particles: [sparks(v, "cyan-400"), motes(v, "violet-300")],
    },
  }),
  // The arena from its edge.
  field: (v, d) => ({
    sky: ["green-900", "blue-800"],
    light: { x: 50, y: 56, r: 38, paint: "jade-400", opacity: 0.3 },
    layers: {
      sky: [stars(v), { part: "cloud", x: v.move(70), y: v.move(22), scale: 1, paint: "slate-400" }],
      far: [
        { part: "fortress", x: v.move(80), y: v.move(56), scale: 0.9, paint: "red-600" },
        { part: "fortress", x: v.move(20), y: v.move(60), scale: 0.9, flip: -1, paint: "blue-700" },
      ],
      mid: [
        { part: "lanes", x: 50, y: v.move(82) },
        { part: "tree", x: v.move(36), y: v.move(76), scale: 0.8, count: 2, spread: [8, 3] },
      ],
      subject: [placed(v, d, "crystal", 50, 72, 1.3), { part: "ring-stone", x: v.move(70), y: v.move(86), scale: 0.8 }],
      near: [
        { part: "bush", x: v.move(10), y: 100, scale: 1.2 },
        { part: "pine", x: v.move(90), y: 98, scale: 1, flip: -1 },
      ],
      light: [halo(v, "jade-400"), { part: "god-rays", x: v.move(50), y: 8, scale: 0.9, paint: "white" }],
      particles: [motes(v, "white"), { part: "leaves", x: v.move(50), y: v.move(64), scale: 1 }],
    },
  }),
  // A ward in the brush at night.
  trap: (v, d) => ({
    sky: ["slate-900", "green-900"],
    light: { x: 50, y: 66, r: 34, paint: "violet-300", opacity: 0.3 },
    layers: {
      sky: [stars(v), { part: "moon", x: v.move(80), y: v.move(18), scale: 0.7 }],
      far: [
        { part: "pine", x: v.move(24), y: v.move(56), scale: 0.9, count: 3, spread: [10, 4] },
        { part: "tower", x: v.move(80), y: v.move(58), scale: 0.8, fade: 0.7, paint: "red-600" },
      ],
      mid: [
        { part: "tall-grass", x: v.move(30), y: v.move(84), scale: 1.2, count: 2, spread: [10, 2] },
        { part: "bush", x: v.move(76), y: v.move(84), scale: 1.1 },
      ],
      subject: [placed(v, d, "eye", 50, 70, 1.2), { part: "snare", x: v.move(30), y: v.move(88), scale: 1 }],
      near: [
        { part: "fern", x: v.move(10), y: 100, scale: 1.2 },
        { part: "mossy-boulder", x: v.move(90), y: 98, scale: 1, flip: -1 },
      ],
      light: [halo(v, "violet-300"), { part: "light-cone", x: v.move(50), y: v.move(40), scale: 0.9, paint: "violet-300" }],
      particles: [motes(v, "violet-300"), { part: "spore-motes", x: v.move(50), y: v.move(70), scale: 1 }],
    },
  }),
};

/** Over its template, a Legendary adds 20 counted shapes at the least and a Mythic 57, to clear their floors (90, 140). */
function setPiece(layers: Layers, rank: VgRank, accent: PaletteName, hero: boolean): Layers {
  if (rank === "plain") return layers;
  if (rank === "legendary") {
    return {
      ...layers,
      sky: [...layers.sky, { part: "stars", x: 50, y: hero ? HERO_STARS_Y : 30, scale: 1.8 }],
      particles: [...layers.particles, { part: "motes", x: 50, y: 52, scale: 1, count: 4, spread: [30, 30], paint: accent }],
    };
  }
  return {
    ...layers,
    sky: [...layers.sky, { part: "stars", x: 50, y: hero ? HERO_STARS_Y : 28, scale: hero ? 1.4 : 2, count: 3, spread: [30, hero ? 4 : 14] }],
    light: [...layers.light, { part: "halo", x: 50, y: 50, scale: 2.6, paint: accent }],
    particles: [
      ...layers.particles,
      { part: "motes", x: 50, y: 50, scale: 1, count: 6, spread: [34, 36], paint: accent },
      { part: "sparks", x: 50, y: hero ? HERO_SPARKS_Y : 46, scale: 1.2, count: 3, spread: [24, hero ? 10 : 20], paint: "white" },
    ],
  };
}

/**
 * A Heroic card's own scene (#10012): its hero as a figure, and a sky, light and backdrop no other hero has, so the
 * seven differ by more than colour. It stands in the hero template's place and keeps its rank's set piece. The light
 * layer keeps off the face. The designs follow the cards' briefs (docs/art-direction/).
 */
export type VgHeroScene = Drawn & { readonly figure: FigureRecipe };

export const VAINGLORIOUS_HERO_SCENES: Readonly<Record<string, VgHeroScene>> = {
  // Miho: a swordswoman kneels in a ruined moon gate, a pair of dice stopped badly by her knee.
  "vainglorious-038": {
    sky: ["slate-900", "blue-800"],
    light: { x: 50, y: 42, r: 40, paint: "sky-300", opacity: 0.34 },
    figure: { x: 40, y: 90, scale: 1.4, pose: "pose-kneel", look: { head: "head-human", hair: "hair-long", outfit: "outfit-tunic", item: "item-longsword", skin: "red-300", cloth: "blue-800" } },
    layers: {
      sky: [
        { part: "stars", x: 24, y: 18, scale: 1.2, count: 2, spread: [18, 8] },
        { part: "moon", x: 50, y: 26, scale: 1.8 },
      ],
      far: [
        { part: "ruin-wall", x: 14, y: 76, scale: 1.1 },
        { part: "ruin-wall", x: 88, y: 78, scale: 0.9, flip: -1 },
        { part: "moon-gate", x: 50, y: 82, scale: 2.3, paint: "stone-500" },
      ],
      mid: [
        { part: "cobbles", x: 50, y: 88, paint: "slate-700" },
        { part: "fallen-column", x: 80, y: 86, scale: 1 },
      ],
      subject: [{ part: "shards", x: 24, y: 82, scale: 0.9, paint: "slate-400" }],
      near: [
        { part: "dice", x: 73, y: 90, scale: 1.7, paint: "slate-100" },
        { part: "tall-grass", x: 10, y: 100, scale: 1.2 },
        { part: "pebbles", x: 90, y: 96, scale: 1.6 },
      ],
      light: [{ part: "light-shaft", x: 26, y: 10, scale: 0.9, paint: "sky-300" }],
      particles: [{ part: "petals", x: 50, y: 40, scale: 0.9 }],
    },
  },
  // The three Legendaries (Catherine, Lyra, Malene) stand low, their feet past the picture's foot: in hand their face is
  // Extended art, which shows the picture from a third of the way down and lays the name banner just past its middle.
  // Catherine: the captain of the guard swings her frost mace under the fortress wall's crimson banners.
  "vainglorious-044": {
    sky: ["blue-900", "slate-700"],
    light: { x: 66, y: 34, r: 30, paint: "cyan-400", opacity: 0.34 },
    figure: { x: 43, y: 103, scale: 1.2, pose: "pose-strike", look: { head: "head-human", hair: "hair-silver", outfit: "outfit-layered-plate", item: "item-mace", skin: "red-300", cloth: "slate-400" } },
    layers: {
      sky: [{ part: "cloud", x: 70, y: 14, scale: 1.4, paint: "slate-700" }],
      far: [
        { part: "battlement", x: 50, y: 66, scale: 2.2 },
        { part: "banner", x: 16, y: 56, scale: 1.7, paint: "red-600" },
        { part: "banner", x: 87, y: 58, scale: 1.5, flip: -1, paint: "red-600" },
      ],
      mid: [{ part: "snowfield", x: 50, y: 86 }],
      subject: [{ part: "flag", x: 30, y: 62, scale: 1.3, flip: -1, paint: "red-600" }],
      near: [
        { part: "ice-shard", x: 80, y: 94, scale: 1.8 },
        { part: "ice-shard", x: 92, y: 98, scale: 1.3, flip: -1 },
        { part: "ice-block", x: 11, y: 98, scale: 1.1 },
      ],
      light: [{ part: "burst", x: 80, y: 62, scale: 0.8, paint: "sky-300" }],
      particles: [{ part: "snow", x: 50, y: 40, scale: 1 }],
    },
  },
  // Yates: the lion-maned giant in black plate, arms wide, the three-headed flail swinging over a shattered lane.
  "vainglorious-069": {
    sky: ["slate-900", "red-900"],
    light: { x: 50, y: 46, r: 40, paint: "orange-400", opacity: 0.55 },
    figure: { x: 46, y: 95, scale: 1.35, pose: "pose-spread", look: { head: "head-human", hair: "hair-mane", outfit: "outfit-plate", item: "item-flail", skin: "red-300", cloth: "slate-800" } },
    layers: {
      sky: [
        { part: "cloud", x: 26, y: 14, scale: 1.8, paint: "slate-700" },
        { part: "lightning", x: 82, y: 18, scale: 1.3 },
      ],
      far: [
        { part: "ruin-wall", x: 16, y: 68, scale: 1.3, paint: "stone-500" },
        { part: "ruin-wall", x: 85, y: 70, scale: 1.2, flip: -1, paint: "stone-500" },
        { part: "flames", x: 14, y: 70, scale: 1.3 },
        { part: "flames", x: 88, y: 72, scale: 1.1 },
      ],
      mid: [
        { part: "lanes", x: 50, y: 88 },
        { part: "cracked-earth", x: 50, y: 93 },
      ],
      subject: [{ part: "shards", x: 20, y: 80, scale: 1.1, paint: "stone-500" }],
      near: [
        { part: "debris", x: 12, y: 97, scale: 1.3 },
        { part: "splinters", x: 90, y: 94, scale: 1.6, paint: "stone-500" },
      ],
      light: [{ part: "streaks", x: 80, y: 78, scale: 0.8, paint: "orange-400" }],
      particles: [{ part: "embers", x: 50, y: 60, scale: 1.2 }],
    },
  },
  // The Last Hero: a gray singer in broken plate stands on the world's last page, his sword planted.
  "vainglorious-096-1": {
    sky: ["slate-100", "white"],
    light: { x: 50, y: 30, r: 34, paint: "violet-300", opacity: 0.3 },
    figure: { x: 47, y: 90, scale: 1.3, pose: "pose-hold", look: { head: "head-human", hair: "hair-silver", outfit: "outfit-armor", item: "item-planted-sword", skin: "red-300", cloth: "slate-700" } },
    layers: {
      sky: [
        { part: "paper-sheet", x: 14, y: 22, scale: 1.1, flip: -1 },
        { part: "paper-sheet", x: 85, y: 34, scale: 0.8 },
      ],
      far: [{ part: "pages", x: 50, y: 44, scale: 2.2 }],
      mid: [
        { part: "rock-floor", x: 50, y: 88, paint: "slate-400" },
        { part: "paper-sheet", x: 80, y: 78, scale: 1.2, flip: -1 },
      ],
      subject: [{ part: "echo-rings", x: 52, y: 37, scale: 1.1, paint: "violet-700" }],
      near: [
        { part: "splinters", x: 18, y: 92, scale: 1.5, paint: "slate-400" },
        { part: "shards", x: 84, y: 92, scale: 1.3, paint: "slate-700" },
      ],
      light: [{ part: "light-shaft", x: 16, y: 12, scale: 0.8, paint: "violet-300" }],
      particles: [{ part: "petals", x: 74, y: 56, scale: 1, paint: "slate-400" }],
    },
  },
  // Heir of the Last Light: a hooded child walks an empty black plain, a small lantern the only light.
  "vainglorious-096-2": {
    sky: ["black", "black"],
    light: { x: 62, y: 68, r: 34, paint: "orange-400", opacity: 0.62 },
    figure: { x: 46, y: 90, scale: 1.1, pose: "pose-stride", look: { head: "head-human", hair: "hood", outfit: "outfit-robe", item: "item-lantern", skin: "red-300", cloth: "green-700" } },
    layers: {
      sky: [{ part: "stars", x: 50, y: 12, scale: 0.6 }],
      far: [{ part: "sand", x: 50, y: 74, paint: "slate-900" }],
      mid: [
        { part: "cracked-earth", x: 50, y: 88 },
        { part: "grass-tuft", x: 70, y: 90, scale: 1.4 },
        { part: "flower", x: 76, y: 88, scale: 1.4, paint: "red-400" },
      ],
      subject: [{ part: "halo", x: 60, y: 72, scale: 1.4, paint: "orange-400" }],
      near: [
        { part: "flower", x: 30, y: 94, scale: 1.2, paint: "cyan-400" },
        { part: "pebbles", x: 62, y: 96, scale: 1.2 },
      ],
      light: [{ part: "glow-chute", x: 62, y: 92, scale: 0.5, paint: "orange-400" }],
      particles: [{ part: "motes", x: 62, y: 66, scale: 0.8, count: 2, spread: [10, 10], paint: "orange-400" }],
    },
  },
  // Lyra: a silver-haired teacher hovers over a rune diagram in a marble observatory, her books in orbit.
  "vainglorious-106": {
    sky: ["blue-900", "violet-700"],
    light: { x: 68, y: 42, r: 30, paint: "cyan-400", opacity: 0.36 },
    figure: { x: 45, y: 104, scale: 1.2, pose: "pose-point", look: { head: "head-human", hair: "hair-silver", outfit: "outfit-academic", item: "item-pointer", skin: "red-300", cloth: "violet-700" } },
    layers: {
      sky: [
        { part: "stars", x: 30, y: 20, scale: 1.3, count: 3, spread: [24, 12] },
        { part: "planet", x: 84, y: 18, scale: 0.8 },
      ],
      far: [
        { part: "dome", x: 50, y: 74, scale: 2, paint: "slate-100" },
        { part: "column", x: 11, y: 80, scale: 1.3, paint: "slate-100" },
        { part: "column", x: 90, y: 80, scale: 1.3, paint: "slate-100" },
      ],
      mid: [
        { part: "tile-floor", x: 50, y: 88, paint: "slate-400" },
        { part: "telescope", x: 80, y: 80, scale: 1.2 },
        { part: "rune-circle", x: 46, y: 90, scale: 1.5, paint: "cyan-400" },
      ],
      subject: [{ part: "orbit-trace", x: 46, y: 52, scale: 2.2, paint: "cyan-400" }],
      near: [
        { part: "tome", x: 29, y: 62, scale: 1.2, paint: "red-600" },
        { part: "tome", x: 70, y: 60, scale: 1.2, paint: "green-700" },
        { part: "tome", x: 70, y: 92, scale: 1.3, flip: -1, paint: "blue-600" },
      ],
      light: [{ part: "light-diagram", x: 68, y: 42, scale: 1.1, paint: "cyan-400" }],
      particles: [{ part: "sparks", x: 68, y: 42, scale: 1, paint: "cyan-400" }],
    },
  },
  // Malene: a young queen sits on her throne between two lights that disagree, ribbon on one side and shadow on the other.
  "vainglorious-177": {
    sky: ["slate-100", "violet-700"],
    light: { x: 24, y: 36, r: 40, paint: "white", opacity: 0.55 },
    figure: { x: 46, y: 102, scale: 1.45, pose: "pose-sit", look: { head: "head-human", hair: "king-crown", outfit: "outfit-split-gown", item: "item-orb", skin: "red-300", cloth: "white" } },
    layers: {
      sky: [{ part: "eclipse", x: 82, y: 20, scale: 1.1 }],
      far: [
        { part: "drapes", x: 50, y: 30, scale: 1.5, paint: "violet-700" },
        { part: "throne", x: 48, y: 94, scale: 3, paint: "red-900" },
      ],
      mid: [{ part: "checker-floor", x: 50, y: 88 }],
      subject: [{ part: "shadow-tendril", x: 80, y: 74, scale: 1.8, count: 2, spread: [6, 6], paint: "black" }],
      near: [
        { part: "light-ribbon", x: 18, y: 62, scale: 1.5, paint: "sky-300" },
        { part: "shadow-tendril", x: 90, y: 92, scale: 1.4, flip: -1, paint: "slate-900" },
        { part: "crown", x: 16, y: 92, scale: 1, paint: "slate-400" },
      ],
      light: [{ part: "light-shaft", x: 18, y: 14, scale: 1.1, paint: "white" }],
      particles: [{ part: "motes", x: 76, y: 44, scale: 1, count: 3, spread: [16, 20], paint: "violet-500" }],
    },
  },
};

function emblemOf(id: string): NonNullable<SceneRecipe["emblem"]> {
  return { x: hashId(id) % 2 === 0 ? EMBLEM_LEFT : EMBLEM_RIGHT, y: EMBLEM_TOP, size: EMBLEM_SIZE, rotate: 0 };
}

export function vaingloriousRecipe(id: string, template: VgTemplate, rank: VgRank, detail: VgDetail = {}): SceneRecipe {
  const hero = Object.hasOwn(VAINGLORIOUS_HERO_SCENES, id) ? VAINGLORIOUS_HERO_SCENES[id] : undefined;
  const drawn = hero ?? TEMPLATES[template](varyFor(id), detail);
  const scene: SceneRecipe = { family: "classic", sky: drawn.sky, light: drawn.light, emblem: emblemOf(id), layers: setPiece(drawn.layers, rank, drawn.light.paint, hero !== undefined) };
  return hero === undefined ? scene : { ...scene, figure: hero.figure };
}

export const VAINGLORIOUS_RECIPES: Readonly<Record<string, SceneRecipe>> = Object.fromEntries(
  VAINGLORIOUS_SCENE_CARDS.map(([id, template, rank, detail]) => [id, vaingloriousRecipe(id, template, rank, detail)] as const),
);
