// What the seats of `/dev/battlegrounds?cosmetics=1` wear: a look of every kind (R9962002), one for the viewer's seat and
// another for everyone else's, so both sides of a fight can be looked at with no account.

import type { CardPicks } from "../cards/cosmetics.ts";
import type { SeatLoadout } from "../cards/loadouts.ts";
import { pickIdOf } from "../cards/lookOf.ts";
import { bgContent } from "./content.ts";

const OWN = {
  seat: {
    table: "table-felt",
    field: "field-fireflies",
    cardBack: "card-back-tarot",
    foil: "foil-none",
    finish: "finish-plain",
    border: "border-standard",
    starshipHull: "starship-hull-corsair",
    starshipLivery: "starship-livery-nebula",
    starshipTrail: "starship-trail-comet",
    starshipPieceSkin: "starship-piece-skin-neon",
  },
  card: { foil: "foil-galaxy", finish: "finish-gilded-edge", border: "border-filigree", fullArt: "version-full-art-animated" },
} as const satisfies Outfit;

const RIVAL = {
  seat: {
    table: "table-marble",
    field: "field-snow",
    cardBack: "card-back-clockwork",
    foil: "foil-none",
    finish: "finish-plain",
    border: "border-standard",
    starshipHull: "starship-hull-cathedral",
    starshipLivery: "starship-livery-arctic",
    starshipTrail: "starship-trail-aurora",
    starshipPieceSkin: "starship-piece-skin-verdigris",
  },
  card: { foil: "foil-rainbow", finish: "finish-stained-glass", border: "border-runes", fullArt: "version-comic" },
} as const satisfies Outfit;

type Outfit = { seat: SeatLoadout["seat"]; card: CardPicks };

/** In seat order, the viewer's first. */
export function devLoadouts(seats: number): SeatLoadout[] {
  const { units, spells, backrow } = bgContent();
  const ids = [units, spells, backrow].flatMap((entries) => Object.values(entries).map((entry) => pickIdOf(entry.def)));
  const wearing = ({ seat, card }: Outfit): SeatLoadout => ({ seat, cards: Object.fromEntries(ids.map((id) => [id, card])) });
  const [own, rival] = [wearing(OWN), wearing(RIVAL)];
  return Array.from({ length: seats }, (_, seat) => (seat === 0 ? own : rival));
}
