// R8656000: the Almanac's Easter eggs button and its list, for a dev account only. The server decides (CLAUDE.md rule
// 7): the button shows only when `/api/auth/me` says `isDev`, so a signed-out reader or a player never sees it. Each
// entry (`easterEggs.ts`) names its cards, each opening its Almanac detail, how it comes into play, its chance from the
// engine's constants, and its rulings. Escape, Back, the scrim and the ✕ close the dialog (Dialog.tsx), and the
// focus goes back to the button.

import { useCallback, useId, useRef, useState, type ReactElement } from "react";
import { createPortal } from "react-dom";

import type { CardDef } from "@jackioh/shared";

import { chineseName, drawnInChinese } from "../cards/chinese.ts";
import { Dialog } from "../game/Dialog.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import type { Account } from "../net/gate.ts";
import { EASTER_EGGS, type EasterEgg, type EggOdds } from "./easterEggs.ts";

import "./easter-eggs.css";

export const easterEggsTestid = {
  button: "almanac-easter-eggs",
  panel: "almanac-easter-eggs-panel",
  close: "almanac-easter-eggs-close",
  /** One entry, by its key. */
  entry: (key: string) => `almanac-easter-egg-${key}`,
  /** One entry's card, by the entry's key and the card's id. */
  card: (key: string, defId: string) => `almanac-easter-egg-${key}-${defId}`,
} as const;

/** Whether the account is a dev's, as the server says (rule 7). */
export function isDevAccount(account: Account): boolean {
  return account.kind === "ready" && account.me.isDev === true;
}

/** A chance as the list prints it, "1 in 1,000", in the reader's digits; "Always" for a card a rule always makes. */
export function eggOddsWords(odds: EggOdds | null): string {
  if (odds === null) return t("Always, by its rule");
  return t("{chances} in {outOf}", { chances: formatNumber(odds.chances), outOf: formatNumber(odds.outOf) });
}

function readerName(def: CardDef): string {
  return drawnInChinese(false) ? chineseName(def.id, def.name, def) : def.name;
}

function EggEntry({
  egg,
  cards,
  onOpenCard,
}: {
  egg: EasterEgg;
  cards: Readonly<Record<string, CardDef>>;
  onOpenCard: (defId: string) => void;
}): ReactElement {
  return (
    <li className="easter-egg" data-testid={easterEggsTestid.entry(egg.key)}>
      <div className="easter-egg__cards">
        {egg.defIds.map((defId) => {
          const def = cards[defId];
          return (
            <button
              key={defId}
              type="button"
              className="button-secondary easter-egg__card"
              data-testid={easterEggsTestid.card(egg.key, defId)}
              disabled={def === undefined}
              onClick={() => {
                onOpenCard(defId);
              }}
            >
              {def === undefined ? defId : readerName(def)}
            </button>
          );
        })}
      </div>
      <p className="easter-egg__how">{egg.how()}</p>
      <dl className="easter-egg__facts">
        <dt>{t("Chance")}</dt>
        <dd>{eggOddsWords(egg.odds)}</dd>
        <dt>{t("Rulings")}</dt>
        <dd>{egg.rulings.join(", ")}</dd>
      </dl>
    </li>
  );
}

/**
 * R8656000: the header button and, while it is open, the dialog. `cards` is the catalog the page shows; a card opens
 * the Almanac's detail through `onOpenCard`, closing the dialog first.
 */
export function EasterEggsButton({
  account,
  cards,
  onOpenCard,
}: {
  account: Account;
  cards: Readonly<Record<string, CardDef>>;
  onOpenCard: (defId: string) => void;
}): ReactElement | null {
  useLocale();
  const button = useRef<HTMLButtonElement>(null);
  const panelId = useId();
  const [open, setOpen] = useState(false);

  const close = useCallback((): void => {
    setOpen(false);
    const element = button.current;
    if (element !== null && element.isConnected) element.focus({ preventScroll: true });
  }, []);

  if (!isDevAccount(account)) return null;

  return (
    <>
      <div className="segmented">
        <button
          ref={button}
          type="button"
          className="segmented__item"
          data-testid={easterEggsTestid.button}
          aria-haspopup="dialog"
          aria-expanded={open}
          aria-controls={open ? panelId : undefined}
          onClick={() => {
            setOpen(true);
          }}
        >
          {t("Easter eggs")}
        </button>
      </div>
      {open
        ? createPortal(
            <div className="tavern app-shell easter-eggs-layer">
              <Dialog
                role="dialog"
                id={panelId}
                testid={easterEggsTestid.panel}
                closeTestid={easterEggsTestid.close}
                className="easter-eggs"
                title={t("Easter eggs")}
                description={t("The cards only a rule or a rare roll brings into play. Only a dev account sees this list.")}
                onClose={close}
                actions={[]}
              >
                <ul className="easter-eggs__list">
                  {EASTER_EGGS.map((egg) => (
                    <EggEntry
                      key={egg.key}
                      egg={egg}
                      cards={cards}
                      onOpenCard={(defId) => {
                        setOpen(false);
                        onOpenCard(defId);
                      }}
                    />
                  ))}
                </ul>
              </Dialog>
            </div>,
            document.body,
          )
        : null}
    </>
  );
}
