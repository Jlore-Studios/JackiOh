// The wardrobe (R10043002, issue #10043): everything the account wears on one screen, the Collection's Cosmetics tab. A tab
// a kind, by `?kind=`, each with how many of its kind are owned; every cosmetic there is, owned or not; and beside them the
// player as an opponent sees them. A hero, playmat, backdrop or card back may have several favorites, one drawn for each game
// by the server (R10043000). Nothing is pressable until the account's ownership and its favorites are read: an unread ledger
// is not an empty one, and a press would write over what is stored. This decides nothing (CLAUDE.md rule 7).

import { useMemo, useState, type ReactElement, type ReactNode } from "react";

import { useCosmetics, useOwnsAccountCosmetic } from "../cards/cosmetics.ts";
import { useFavorites, wornFavorites, type FavoriteKind, type Favorites } from "../cards/favorites.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { UNTITLED_DECK } from "../game/deckbuilder/sync.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import { getDecks, getProfile, keptPaths, type DecksResponse, type ProfileResponse, type SavedDeck } from "../net/api.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { deckPath } from "../net/navigate.ts";
import { cachedRead } from "../net/readCache.ts";
import type { FacePicks } from "../profile/face.ts";
import { followInApp } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { Tabs } from "../tabs/Tabs.tsx";
import AccountCosmeticTiles from "./AccountCosmeticTiles.tsx";
import { AccountCosmeticsRead } from "./AccountCosmeticsRead.tsx";
import { WARDROBE_KINDS, collectionTestid as T, wardrobeTiles, type WardrobeKind } from "./collection.ts";
import type { CosmeticsBrowse } from "./cosmeticsBrowse.ts";
import FaceTiles from "./FaceTiles.tsx";
import HeroTiles from "./HeroTiles.tsx";
import { clearSeenOnAccount, unseenOnAccount, useNewLevels } from "./newLevels.ts";
import StarshipLooks from "./StarshipLooks.tsx";
import { useRead } from "./useRead.ts";
import WardrobeEmotes from "./WardrobeEmotes.tsx";
import WardrobePreview from "./WardrobePreview.tsx";
import { WardrobeContext, type WardrobeWear } from "./wardrobeWear.ts";

import "./wardrobe.css";

/** Each text is its own literal, so the translation guard sees it. */
function tabLabel(kind: WardrobeKind): string {
  switch (kind) {
    case "profilePicture":
      return t("Picture");
    case "profileFrame":
      return t("Frame");
    case "portrait":
      return t("Hero");
    case "emote":
      return t("Emotes");
    case "table":
      return t("Playmat");
    case "field":
      return t("Backdrop");
    case "cardBack":
      return t("Card back");
    case "starship":
      return t("Starship");
  }
}

/** Whether `deck` brings its own of `kind` (R1297000, R10040000): its word is final over the account's. */
function overrides(deck: SavedDeck, kind: FavoriteKind): boolean {
  const own = { portrait: deck.portrait, table: deck.tableCosmetic, field: deck.fieldCosmetic, cardBack: deck.cardBackCosmetic }[kind];
  return own !== null && own !== undefined;
}

/** The decks a pick here does not reach. A read that failed says nothing: none is not what it found. */
function OverridingDecks({ kind, decks }: { kind: FavoriteKind; decks: readonly SavedDeck[] }): ReactElement | null {
  const own = decks.filter((deck) => overrides(deck, kind));
  if (own.length === 0) return null;
  return (
    <div className="wardrobe-decks" data-testid={T.wardrobeDecks}>
      <p>{t("These decks bring their own, which wins over your pick here:")}</p>
      <ul>
        {own.map((deck) => (
          <li key={deck.id}>
            <a href={deckPath(deck.id)} onClick={followInApp(deckPath(deck.id))}>
              {deck.name.trim() === "" ? t(UNTITLED_DECK) : deck.name}
            </a>
          </li>
        ))}
      </ul>
    </div>
  );
}

function Failed({ what, failure, retry }: { what: string; failure: ReadFailure; retry: () => void }): ReactElement {
  return <LoadFailed what={what} failure={failure} onRetry={retry} testId={T.wardrobeFailed} retryTestId={T.wardrobeRetry} />;
}

const loading = (): ReactElement => <Skeleton variant="panel" label={t("Loading your cosmetics…")} testId={T.wardrobeLoading} />;

const keptDecks = (token: string): DecksResponse | undefined => cachedRead<DecksResponse>(token, keptPaths.decks);
/** The profile is read afresh: no kept answer follows a pick made on another device. */
const noKeptProfile = (): ProfileResponse | undefined => undefined;

type WardrobeProps = {
  token: string;
  browse: CosmeticsBrowse;
  kind: WardrobeKind;
  onKind: (kind: WardrobeKind) => void;
};

export default function Wardrobe(props: WardrobeProps): ReactElement {
  return (
    <AccountCosmeticsRead
      token={props.token}
      loading={loading()}
      failed={(cause, retry) => <Failed what={t("Your cosmetics didn't load.")} failure={readFailureOf(cause)} retry={retry} />}
    >
      <Worn {...props} />
    </AccountCosmeticsRead>
  );
}

function Worn({ token, browse, kind: shownKind, onKind }: WardrobeProps): ReactElement {
  const picks = useCosmetics();
  const owns = useOwnsAccountCosmetic();
  const favorites = useFavorites(token);
  const profile = useRead(token, getProfile, noKeptProfile);
  const decks = useRead(token, getDecks, keptDecks);
  /** The face as the last pick here left it, over the one read. */
  const [picked, setPicked] = useState<{ token: string; face: FacePicks } | null>(null);
  const face: FacePicks | null =
    picked !== null && picked.token === token
      ? picked.face
      : profile.kind === "ready"
        ? (profile.value.face ?? { picture: null, frame: null })
        : null;
  useNewLevels();
  const unseen = unseenOnAccount(token);
  const { lists, wear } = favorites;
  const wardrobe = useMemo<Pick<WardrobeWear, "worn" | "wear" | "seen">>(
    () => ({
      worn: (kind) => wornFavorites(kind, lists ?? {}, picks, owns),
      wear: (kind, ids) => {
        wear(kind, ids, picks);
      },
      seen: (id) => {
        clearSeenOnAccount(token, id);
      },
    }),
    [lists, wear, picks, owns, token],
  );

  const panelOf = (kind: WardrobeKind): ReactNode => {
    switch (kind) {
      case "profilePicture":
      case "profileFrame":
        if (face !== null) {
          return (
            <FaceTiles
              key={kind}
              token={token}
              kind={kind}
              picks={face}
              browse={browse}
              onPicked={(next) => {
                setPicked({ token, face: next });
              }}
            />
          );
        }
        return profile.kind === "error" ? <Failed what={t("Your picture didn't load.")} failure={profile} retry={profile.retry} /> : loading();
      case "emote":
        return <WardrobeEmotes browse={browse} />;
      case "starship":
        return (
          <>
            <p>{t("Every Starship you launch wears these in every game. A Dormant Starship keeps its shipyard.")}</p>
            <StarshipLooks browse={browse} />
          </>
        );
      case "portrait":
      case "table":
      case "field":
      case "cardBack":
        return (
          <FavoritePanel kind={kind} favorites={favorites} decks={decks.kind === "ready" ? decks.value.decks : []}>
            {kind === "portrait" ? (
              <HeroTiles token={token} browse={browse} />
            ) : (
              <AccountCosmeticTiles token={token} browse={browse} kinds={[kind]} />
            )}
          </FavoritePanel>
        );
    }
  };

  return (
    <WardrobeContext.Provider value={{ ...wardrobe, isNew: (id) => unseen.has(id) }}>
      <div className="wardrobe">
        <WardrobePreview face={face} worn={wardrobe.worn} />
        <Tabs
          label={t("Cosmetics")}
          idPrefix="collection-cosmetics"
          className="wardrobe-tabs"
          value={shownKind}
          onChange={onKind}
          items={WARDROBE_KINDS.map((kind) => {
            const tiles = wardrobeTiles(kind, owns);
            return {
              id: kind,
              label: (
                <>
                  {tabLabel(kind)}{" "}
                  <span className="wardrobe-count" data-testid={T.wardrobeCount(kind)}>
                    {t("{owned}/{total}", {
                      owned: formatNumber(tiles.filter(({ owned }) => owned).length),
                      total: formatNumber(tiles.length),
                    })}
                  </span>
                  {tiles.some(({ cosmetic }) => unseen.has(cosmetic.id)) ? (
                    <span className="wardrobe-new" data-testid={T.wardrobeNew(kind)}>
                      {t("New")}
                    </span>
                  ) : null}
                </>
              ),
              testId: T.cosmeticsTab(kind),
              panel: kind === shownKind ? panelOf(kind) : <></>,
            };
          })}
        />
      </div>
    </WardrobeContext.Provider>
  );
}

/** A kind with favorites: how they work, the decks that bring their own, a refused save, and its tiles once the favorites are read. */
function FavoritePanel({
  kind,
  favorites: { lists, failure, retry, refusal },
  decks,
  children,
}: {
  kind: FavoriteKind;
  favorites: Favorites;
  decks: readonly SavedDeck[];
  children: ReactElement;
}): ReactElement {
  if (lists === null) {
    return failure === null ? loading() : <Failed what={t("Your favorites didn't load.")} failure={failure} retry={retry} />;
  }
  return (
    <>
      <p>
        {kind === "portrait"
          ? t("Your favorite hero plays every deck with no hero picked. Star several to bring a random one of them to each game against other players.")
          : t("Press one to wear it every game. Star several to wear a random one of them in each game against other players.")}
      </p>
      <OverridingDecks kind={kind} decks={decks} />
      {refusal === null ? null : (
        <p className="notice" role="alert" data-testid={T.wardrobeError}>
          {t(refusal)}
        </p>
      )}
      {children}
    </>
  );
}
