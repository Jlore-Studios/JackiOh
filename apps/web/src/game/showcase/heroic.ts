// R10019000: what a Heroic ability's pop-up says, read off the redacted view and the catalog (CLAUDE.md
// rule 7). The words are the face model's (`FaceModel.heroicOptions`), so they are the card's own, with
// its tuned numbers, in the reader's language (R711000).

import type { GameEvent, PlayerView } from "@jackioh/shared";

import type { HeroicOption } from "../../wire/generated/HeroicOption.ts";
import { heroicAbilityOf, IRON_MANDATE_CARD, ROTATE_PILE_ABILITY, type HeroicAbility } from "../animations.ts";
import type { CardLookup } from "../catalog.ts";
import { cardInView, faceModelIn, infoFor } from "../faces.ts";
import type { Locale } from "../../i18n/i18n.ts";

/** A pop-up's card as it stood: the face it is read on. */
export type HeroicCue = HeroicAbility & {
  radiant: boolean;
  params?: Readonly<Record<string, number>>;
  /** R5865992: a pile rotated by a card Iron Mandate marked, which may not be Yates. */
  rotor: boolean;
};

/**
 * The cue of `event`, planned on `planned`; `newest` is the view the board is moving to and `batch` the
 * events it brought. Null when the event begins no Heroic ability the viewer can read.
 */
export function heroicCueOf(
  event: GameEvent,
  planned: PlayerView,
  newest: PlayerView,
  batch: readonly GameEvent[] = newest.events,
): HeroicCue | null {
  const ability = heroicAbilityOf(event, planned);
  if (ability === null) return null;
  const listed = [newest, planned]
    .map((view) => cardInView(view, ability.instanceId))
    .find((card) => card?.defId === ability.defId);
  // The event names no face: the card as a view shows it, else the face the batch says it resolved on.
  const resolved = batch.find(
    (seen): seen is Extract<GameEvent, { type: "cardResolved" }> =>
      seen.type === "cardResolved" && seen.instanceId === ability.instanceId,
  );
  return {
    ...ability,
    radiant: listed?.radiant ?? resolved?.radiant ?? false,
    ...(listed?.params === undefined ? {} : { params: listed.params }),
    rotor: event.type === "activated" && event.ability === ROTATE_PILE_ABILITY,
  };
}

export type HeroicWords = { cardName: string; abilityName: string; words: string; mighty: boolean };

/**
 * What the pop-up says, or null when no face of the card (or of a Fused card's ingredients) prints the
 * option: a raw key is never shown.
 */
export function heroicWordsOf(lookup: CardLookup | null, view: PlayerView, cue: HeroicCue, locale: Locale): HeroicWords | null {
  const faceOf = (defId: string, radiant: boolean, params: HeroicCue["params"]) => {
    const info = infoFor(lookup, view, defId, radiant);
    return {
      info,
      face: faceModelIn(
        {
          defId,
          def: info.def,
          name: info.name,
          type: info.type,
          radiant,
          inPlay: params === undefined ? {} : { params: { ...params } },
        },
        locale,
      ),
    };
  };
  const own = faceOf(cue.defId, cue.radiant, cue.params);
  const pick = (options: readonly HeroicOption[] | undefined): HeroicOption | undefined =>
    options?.find((option) => option.key === cue.option);
  let found: HeroicOption | undefined;
  if (cue.rotor && cue.defId !== IRON_MANDATE_CARD) {
    found = pick(faceOf(IRON_MANDATE_CARD, false, undefined).face.heroicOptions);
  } else {
    found = pick(own.face.heroicOptions);
    for (const ingredient of own.info.def?.ingredients ?? []) {
      if (found !== undefined) break;
      found = pick(faceOf(ingredient.defId, cue.radiant || ingredient.radiant === true, cue.params).face.heroicOptions);
    }
  }
  if (found === undefined) return null;
  return { cardName: own.face.name, abilityName: found.name, words: found.words, mighty: cue.mighty };
}
