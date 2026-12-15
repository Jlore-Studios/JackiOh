// R2097000: a deck holding a card the newest patch changed says so, until it is saved under it.
// The badge sits on the deck's row and in its open editor, and opens exactly the deck's changed
// cards, each with its change. Presentation only (CLAUDE.md rule 7).

import { useId, useState, type ReactElement } from "react";

import { readerName } from "../../cards/chinese.ts";
import { formatNumber, t } from "../../i18n/i18n.ts";
import { ChangeList } from "../../patches/ChangeList.tsx";
import { useLoaded, usePatchSource, type Loaded } from "../../patches/context.tsx";
import { deckChanges, loadNewestChanges, type ChangedCard, type DeckRef, type NewestChanges } from "../../patches/deckChanges.ts";
import { DECK_PATCH_BADGE, DECK_PATCH_CARDS, DECK_PATCH_ERROR, DECK_PATCH_RETRY, deckPatchCardId } from "./testids.ts";

import "../../patches/patches.css";

/** The newest patch's changes while it is the catalog the builder shows: ready with null when it is not, loading, or failed with its retry. */
export function useNewestChanges(catalogVersion: string): Loaded<NewestChanges | null> {
  const source = usePatchSource();
  return useLoaded(`newest-changes:${catalogVersion}`, () => loadNewestChanges(source, catalogVersion));
}

/** A deck's badge from the patch-history read: nothing while it loads, the notice with Try again when it failed. */
export function DeckPatchSlot({ deck, patch }: { deck: DeckRef & { id: string }; patch: Loaded<NewestChanges | null> }): ReactElement | null {
  if (patch.status === "loading") return null;
  if (patch.status === "error") {
    return (
      <div className="patch-status">
        <p role="alert" data-testid={DECK_PATCH_ERROR} data-deck={deck.id}>
          {t("The newest patch's changes didn't load.")}
        </p>
        <button type="button" className="patch-retry" data-testid={DECK_PATCH_RETRY} data-deck={deck.id} onClick={patch.retry}>
          {t("Try again")}
        </button>
      </div>
    );
  }
  if (patch.value === null) return null;
  return <DeckPatchBadge deckId={deck.id} cards={deckChanges(deck, patch.value)} version={patch.value.version} />;
}

export default function DeckPatchBadge({
  deckId,
  cards,
  version,
}: {
  deckId: string;
  cards: readonly ChangedCard[];
  version: string;
}): ReactElement | null {
  const [open, setOpen] = useState(false);
  const listId = useId();
  if (cards.length === 0) return null;
  const count = cards.length;
  return (
    <div className="ws-patch">
      <button
        type="button"
        className="ws-patch-badge"
        data-testid={DECK_PATCH_BADGE}
        data-deck={deckId}
        data-count={String(count)}
        data-version={version}
        aria-expanded={open}
        aria-controls={listId}
        onClick={() => {
          setOpen((was) => !was);
        }}
      >
        {count === 1 ? t("{count} card changed in {version}", { count: formatNumber(count), version }) : t("{count} cards changed in {version}", { count: formatNumber(count), version })}
      </button>
      <div id={listId} className="ws-patch-panel" hidden={!open}>
        {open ? (
          <ul className="ws-patch-cards" data-testid={DECK_PATCH_CARDS} aria-label={t("Cards {version} changed in this deck", { version })}>
            {cards.map((delta) => (
              <li key={delta.id} className="ws-patch-card" data-testid={deckPatchCardId(delta.id)} data-card={delta.id}>
                <span className="ws-patch-name">{readerName(delta.def)}</span>
                <ChangeList delta={delta} />
              </li>
            ))}
          </ul>
        ) : null}
      </div>
    </div>
  );
}

