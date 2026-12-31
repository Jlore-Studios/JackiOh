// The lesson suites' check on the AI's plays (R2533000). Test-only. Outside `scripts/`, whose every string is
// read as a lesson's line (R366): the engine's event names are not.

import { TUTORIAL_BARRED_RARITIES, TUTORIAL_CARD_SET } from "@jackioh/engine/config";
import { registeredCatalog, type GameState } from "@jackioh/engine";
import type { Action, GameEvent, PlayerId } from "@jackioh/shared";

const catalog = registeredCatalog();

/** One accepted action and everything it emitted, unredacted, with the states around it. */
export type Step = { action: Action; events: GameEvent[]; before: GameState; after: GameState };

/** R2533000: the tutorial opponent may play Training Grounds cards, neither Legendary nor Mythic, a token by its printed rarity. */
function isTutorialCard(defId: string): boolean {
  const def = catalog[defId];
  if (def === undefined) return false;
  const rarity = def.rarity === "Token" ? def.printedRarity : def.rarity;
  return def.set === TUTORIAL_CARD_SET && !TUTORIAL_BARRED_RARITIES.some((barred) => barred === rarity);
}

/**
 * R2533000: the barred cards the AI seat played, or an effect cast out of its hand, in `steps`. A `cardPlayed`
 * naming the seat is judged by where its card came from: its hand, its graveyard by a permitted play, or its
 * discard (Cast on Discard). A cast from anywhere else (a new copy, a deck cast, a card replaced as it is
 * played) is an effect's, which the ruling leaves alone whoever's effect it is.
 */
export function barredPlaysIn(steps: readonly Step[], ai: PlayerId): string[] {
  const barred: string[] = [];
  // Kept across steps: a play or cast that asks emits its `cardPlayed` in a later one.
  let held = new Set<string>();
  let discarded = new Set<string>();
  for (const { events, before, after } of steps) {
    for (const card of before.players[ai].hand) held.add(card.id);
    for (const event of events) {
      switch (event.type) {
        case "drawn":
        case "addedToHand":
          if (event.player === ai) held.add(event.instanceId);
          break;
        case "bounced":
          if (event.owner === ai) held.add(event.instanceId);
          break;
        case "stolen":
          if (event.to === ai) held.add(event.instanceId);
          else held.delete(event.instanceId);
          break;
        case "discarded":
          held.delete(event.instanceId);
          if (event.owner === ai) discarded.add(event.instanceId);
          break;
        case "enteredGraveyard":
        case "burned":
          held.delete(event.instanceId);
          break;
        case "exiled":
        case "shuffledIn":
        case "summoned":
          held.delete(event.instanceId);
          discarded.delete(event.instanceId);
          break;
        case "cardPlayed": {
          // R227: a card set face-down has a fresh id.
          const id = event.formerId ?? event.instanceId;
          const own = held.delete(id) || event.from === "graveyard" || (event.onDraw === true && discarded.has(id));
          discarded.delete(id);
          if (own && event.player === ai && !isTutorialCard(event.defId)) barred.push(event.defId);
          break;
        }
        default:
          break;
      }
    }
    const resolving = new Set(Object.values(after.players).flatMap((player) => player.resolving.map((card) => card.id)));
    const graveyard = new Set(after.players[ai].graveyard.map((card) => card.id));
    held = new Set([...held].filter((id) => resolving.has(id)));
    discarded = new Set([...discarded].filter((id) => resolving.has(id) || graveyard.has(id)));
  }
  return barred;
}
