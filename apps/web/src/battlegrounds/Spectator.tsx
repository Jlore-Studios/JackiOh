// Out of a game that goes on (R9939000): a living player's screen as they see it, and beside it, never over it, the
// viewer's place, the way round the living players and the ways out. The server says whom it shows and moves on from
// one who dies; this asks for the next or the one before, and sends nothing else (CLAUDE.md rule 7). One who watches a
// friend has the same screen without a place of their own (R9939001, `BattlegroundsWatch.tsx`).

import { useContext, useEffect, useMemo, useRef, type ReactElement, type RefObject } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";
import { FightScreen } from "./FightScreen.tsx";
import { Ways, viewPlaceWords, type FinalScreenProps } from "./FinalScreen.tsx";
import { WatchedShop } from "./WatchedShop.tsx";
import { BattlegroundsContext, NO_SEAT, SpectatorContext, useBattlegrounds, watchedStore, type BgStore } from "./store.ts";
import { bgTestid } from "./testids.ts";
import "./spectator.css";

/**
 * Tab goes round the players while the focus is on the board, where it starts, and Enter takes it to the buttons, among
 * which Tab is the browser's own: the pop-up says so, or the keyboard would have no way there (WCAG 2.1.2).
 */
function useWatchKeys(watch: BgStore["watch"]): { stage: RefObject<HTMLDivElement | null>; panel: RefObject<HTMLElement | null> } {
  const stage = useRef<HTMLDivElement>(null);
  const panel = useRef<HTMLElement>(null);
  useEffect(() => {
    stage.current?.focus({ preventScroll: true });
  }, []);
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent): void {
      if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey) return;
      const { activeElement } = document;
      // A card read whole, or any dialog, has the keyboard while it is open.
      if (document.querySelector('[aria-modal="true"]') !== null) return;
      if (panel.current?.contains(activeElement) === true) {
        // Held, it would press the button it has just come to over and over.
        if (event.key === "Enter" && event.repeat) event.preventDefault();
        return;
      }
      if (event.key === "Tab") {
        event.preventDefault();
        // A held key is one press.
        if (event.repeat) return;
        stage.current?.focus({ preventScroll: true });
        watch?.(event.shiftKey ? "previous" : "next");
      } else if (event.key === "Enter" && (activeElement === stage.current || activeElement === document.body)) {
        event.preventDefault();
        panel.current?.querySelector("button")?.focus();
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [watch]);
  return { stage, panel };
}

type SpectatorProps = FinalScreenProps & {
  /** The viewer has no seat in the game. */
  seatless?: boolean;
};

export function Spectator({ result, seatless = false, ...ways }: SpectatorProps): ReactElement | null {
  useLocale();
  const { view, watching } = useBattlegrounds();
  const host = useContext(BattlegroundsContext);
  const store = useMemo(() => (host === null ? null : watchedStore(host)), [host]);
  const watch = host?.watch;
  const { stage, panel } = useWatchKeys(watch);
  if (!watching) return null;
  const { view: theirs, fight } = watching;
  const name = theirs.seats[theirs.seat]?.name ?? "";
  return (
    <div className="bg-spectator" data-testid={bgTestid.spectator} data-watching={theirs.seat}>
      <div ref={stage} className="bg-spectator__stage" role="region" tabIndex={-1} aria-label={t("The board, seen from {name}'s side", { name })}>
        <SpectatorContext.Provider value={seatless ? NO_SEAT : view.seat}>
          <BattlegroundsContext.Provider value={store}>
            {theirs.phase === "combat" ? (
              <FightScreen key={`${String(theirs.seat)}-${String(theirs.round)}-${fight === null ? "none" : "fight"}`} />
            ) : (
              <WatchedShop />
            )}
          </BattlegroundsContext.Provider>
        </SpectatorContext.Provider>
      </div>
      <section ref={panel} className="bg-watch" aria-label={seatless ? t("Watching") : t("You're out")} data-testid={bgTestid.watchPanel}>
        <div className="bg-watch__place">
          {seatless ? null : <h2>{viewPlaceWords(view)}</h2>}
          {result}
        </div>
        <div className="bg-watch__who">
          <button type="button" className="button-secondary" data-testid={bgTestid.watchPrevious} aria-label={t("Previous player")} onClick={() => watch?.("previous")}>
            <Icon name="stepBack" />
          </button>
          <p role="status" data-testid={bgTestid.watchName}>
            {t("Watching {name}", { name })}
          </p>
          <button type="button" className="button-secondary" data-testid={bgTestid.watchNext} aria-label={t("Next player")} onClick={() => watch?.("next")}>
            <Icon name="stepForward" />
          </button>
        </div>
        <Ways {...ways} />
        <p className="bg-watch__keys">{t("Tab: next player. Enter: these buttons.")}</p>
      </section>
    </div>
  );
}
