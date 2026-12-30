// The player as an opponent sees them (R10043002): the profile picture in its frame and the name, the hero, the side of the
// board, the card back, and the emotes, each playing when pressed. It draws the account's own picks with the pieces a match
// draws them with, and a deck may bring its own. With several favorites of a kind it shows one of them and says how many
// there are: which one a match brings is the server's to draw (R10043000), so it names none (CLAUDE.md rule 7).

import { useState, type ReactElement } from "react";

import { DEFAULT_PORTRAIT, isVoiceEmote } from "@jackioh/shared";

import { CardBack } from "../cards/index.ts";
import { cosmeticName } from "../cards/cosmeticNames.ts";
import { DEFAULT_CARD_COSMETICS, resolveCosmetic, useOwnsAccountCosmetic, type DeckSlotKind } from "../cards/cosmetics.ts";
import { FAVORITE_KINDS, type FavoriteKind } from "../cards/favorites.ts";
import { EmojiArt, EMOJI_LABEL } from "../emotes/EmojiArt.tsx";
import { DEFAULT_EMOTE_HAND } from "../emotes/hand.ts";
import { HeroDressing } from "../emotes/heroes/HeroDressing.tsx";
import { handInSlots, useEmoteSlots } from "../emotes/picked.ts";
import { portraitOfCosmetic } from "../emotes/portraitCosmetic.ts";
import { PortraitArt } from "../emotes/PortraitArt.tsx";
import { EmoteShow, VOICE_LABEL } from "../emotes/ui.tsx";
import { usePlayedEmote } from "../emotes/usePlayedEmote.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import { keptAccount } from "../net/gate.ts";
import type { FacePicks } from "../profile/face.ts";
import { ProfileFace } from "../profile/ProfileFace.tsx";
import { collectionTestid as T, cosmeticKindWords } from "./collection.ts";
import { MiniBoard } from "./CosmeticLook.tsx";

import "../game/table.css";
import "./wardrobe.css";

export default function WardrobePreview({
  face,
  worn,
}: {
  /** The profile's own picks, null until they are read: nothing is said of them before. */
  face: FacePicks | null;
  worn: (kind: FavoriteKind) => readonly string[];
}): ReactElement {
  const owns = useOwnsAccountCosmetic();
  const hand = handInSlots(useEmoteSlots(), owns);
  const { show, play } = usePlayedEmote();
  /** Each press of the button shows the next of every kind with several. */
  const [turn, setTurn] = useState(0);
  const shown = (kind: FavoriteKind): string | undefined => {
    const ids = worn(kind);
    return ids[turn % Math.max(1, ids.length)];
  };
  const slot = (kind: DeckSlotKind): (typeof DEFAULT_CARD_COSMETICS)[DeckSlotKind] => resolveCosmetic(kind, shown(kind));
  const hero = portraitOfCosmetic(shown("portrait") ?? "") ?? DEFAULT_PORTRAIT;
  const several = FAVORITE_KINDS.filter((kind) => worn(kind).length > 1);
  const back = slot("cardBack");
  return (
    <section className="wardrobe-preview" data-testid={T.wardrobePreview} aria-label={t("What your opponent sees")}>
      <h3 className="collection-tiles__title">{t("What your opponent sees")}</h3>
      <div className="wardrobe-preview__who">
        {face === null ? null : <ProfileFace face={{ picture: face.picture ?? undefined, frame: face.frame ?? undefined }} size="tile" />}
        <span className="wardrobe-preview__name" data-testid={T.previewName}>
          {keptAccount()?.username?.name ?? t("You")}
        </span>
      </div>
      <div className="wardrobe-preview__scene">
        <div className="wardrobe-preview__board" data-testid={T.previewBoard} data-table={slot("table")} data-field={slot("field")}>
          <MiniBoard table={slot("table")} field={slot("field")} />
        </div>
        <span className="wardrobe-preview__hero" data-testid={T.previewHero} data-hero={hero}>
          <HeroDressing portrait={hero} mood="idle" />
          <PortraitArt portrait={hero} />
          {show === null ? null : (
            <span className="wardrobe-preview__said">
              <EmoteShow key={show.key} show={show} />
            </span>
          )}
        </span>
        <span className="wardrobe-preview__back" data-testid={T.previewBack} data-back={back} role="img" aria-label={cosmeticName(back)}>
          <CardBack back={back} />
        </span>
      </div>
      {several.length === 0 ? null : (
        <div className="wardrobe-preview__random" data-testid={T.previewRandom}>
          <ul>
            {several.map((kind) => (
              <li key={kind}>
                {t("{kind}: 1 of {count} at random", { kind: cosmeticKindWords(kind), count: formatNumber(worn(kind).length) })}
              </li>
            ))}
          </ul>
          <button
            type="button"
            className="button-secondary"
            data-testid={T.previewNext}
            onClick={() => {
              setTurn((count) => count + 1);
            }}
          >
            {t("Show another")}
          </button>
        </div>
      )}
      <div className="wardrobe-preview__emotes" role="group" aria-label={t("Your emotes")}>
        {(hand ?? DEFAULT_EMOTE_HAND).map((emote) => {
          const name = t(isVoiceEmote(emote) ? VOICE_LABEL[emote] : EMOJI_LABEL[emote]);
          return (
            <button
              key={emote}
              type="button"
              className="button-secondary wardrobe-preview__emote"
              data-testid={T.previewEmote(emote)}
              data-kind={isVoiceEmote(emote) ? "voice" : "emoji"}
              aria-label={t("Play {name}", { name })}
              onClick={() => {
                play(hero, emote);
              }}
            >
              {isVoiceEmote(emote) ? name : <EmojiArt emoji={emote} />}
            </button>
          );
        })}
      </div>
      {hand === null ? <p className="settings-hint">{t("You get eight random emotes each game. These are some you can get.")}</p> : null}
    </section>
  );
}
