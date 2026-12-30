// The viewer's hero power and augments beside their hero on the fight's board: an augment lights while its perk acts.

import type { ReactElement } from "react";

import type { BgFightView, PerkFiring } from "@jackioh/run";
import type { PlayerView } from "@jackioh/shared";

import { formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import { AugmentIcon, HeroPowerIcon, augmentForPerk, ownPowerShowing } from "../bgIcons.tsx";
import { useBattlegrounds } from "../store.ts";
import { bgTestid } from "../testids.ts";

/** The replay's step that `board` stands on: each event says its own (playback.ts). */
export function shownStep(board: PlayerView | undefined): number {
  return Math.max(-1, ...(board?.events ?? []).map((event) => ("playbackStep" in event && typeof event.playbackStep === "number" ? event.playbackStep : 0)));
}

/** `shown` is null once the last blow has landed, when nothing acts any more. */
export function FightStrip({ fight, firings, shown }: { fight: BgFightView; firings: readonly PerkFiring[]; shown: number | null }): ReactElement | null {
  useLocale();
  const { view } = useBattlegrounds();
  const hero = view.seats[view.seat]?.hero;
  if (view.own.augments.length === 0 && hero === undefined) return null;
  const lit = (id: string): boolean => firings.some(({ side, step, perk }) => side === fight.side && step === shown && augmentForPerk(perk) === id);
  const showing = ownPowerShowing(view);
  const left = showing?.usesLeft ?? null;
  const rounds = showing?.roundsLeft ?? 0;
  return (
    <div className="bg-fight-augments" data-testid={bgTestid.fightAugments}>
      {hero !== undefined && (
        <HeroPowerIcon hero={hero} showing={showing ?? undefined}>
          {(rounds > 0 || left !== null) && (
            <span className="bg-power__left" aria-hidden="true">
              {rounds === 0
                ? t("{count} left", { count: formatNumber(left ?? 0) })
                : rounds === 1
                  ? t("Next round")
                  : t("Round {round}", { round: formatNumber(view.own.powerRound) })}
            </span>
          )}
        </HeroPowerIcon>
      )}
      {view.own.augments.map((id, index) => (
        <AugmentIcon key={`${id}-${String(index)}`} id={id} lit={lit(id)} numbers={view.own.augmentNumbers} />
      ))}
    </div>
  );
}
