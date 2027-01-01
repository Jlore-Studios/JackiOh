// The Online cards' one panel (#3729, R3729000): the rank of the mode's ladder, the deck or trio, its verdict and Find
// a match, in a dialog over the hub, where three numbered steps stood. Verdicts are UX only (CLAUDE.md rule 7): the
// server validates and matches. It decides nothing: `routes/play.tsx` owns the picks and the queue.

import type { ReactElement, ReactNode } from "react";

import { DECK_SIZE } from "@jackioh/engine/config";
import type { LoadoutResult } from "@jackioh/validator";
import type { FormatPick, LeanPick } from "@jackioh/shared";

import { EmptyState } from "../empty/EmptyState.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { Dialog } from "../game/Dialog.tsx";
import { FormatPicker } from "../game/FormatPicker.tsx";
import { LeanSetPicker } from "../game/LeanNewest.tsx";
import { formatNumber, t } from "../i18n/i18n.ts";
import { ladderPath, type Ladder, type OwnRankResponse, type QueueMode, type SavedDeck, type SavedTrio } from "../net/api.ts";
import type { ReadFailure } from "../net/gate.ts";
import { MODE_LABEL } from "../net/liveGame.ts";
import { paths } from "../net/navigate.ts";
import { pickedMode } from "../net/queueModes.ts";
import { rankCaption } from "../rank/rank.ts";
import RankCrest from "../rank/RankCrest.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { Icon } from "../icons/Icon.tsx";
import { ArrowIcon } from "./ArrowIcon.tsx";
import { followInApp } from "./nav.tsx";
import { playTestid } from "./playTestids.ts";

export function Verdict({ result }: { result: LoadoutResult | null }): ReactElement | null {
  if (result === null) return null;
  if (result.ok) {
    return (
      <p className="lobby-verdict" data-testid={playTestid.verdict} data-ready="true">
        <span className="lobby-verdict__mark" aria-hidden="true">
          <Icon name="check" />
        </span>
        {t("Ready to queue")}
      </p>
    );
  }
  return (
    <div className="lobby-verdict" data-testid={playTestid.verdict} data-ready="false">
      <p className="lobby-verdict__lead">{t("Not ready yet. The server checks again when you queue:")}</p>
      <ul>
        {result.errors.map((error, index) => (
          // The same message can repeat for two cards; the index keeps the keys apart.
          <li key={`${String(index)}-${error.message}`}>{t(error.message)}</li>
        ))}
      </ul>
    </div>
  );
}

function DeckSummary({ deck }: { deck: SavedDeck }): ReactElement {
  const full = deck.cards.length === DECK_SIZE;
  return (
    <p className="play-pick-summary" data-full={full ? "true" : "false"}>
      {t("{count}/{size} cards", { count: formatNumber(deck.cards.length), size: formatNumber(DECK_SIZE) })}
    </p>
  );
}

function TrioSummary({ trio, decks }: { trio: SavedTrio; decks: readonly SavedDeck[] }): ReactElement {
  return (
    <ul className="play-trio-decks" aria-label={t("Decks in {name}", { name: trio.name })}>
      {trio.deckIds.map((id, slot) => {
        const deck = id === null ? undefined : decks.find((saved) => saved.id === id);
        return (
          // Slot identity distinguishes duplicate empty entries.
          <li key={`${String(slot)}-${id ?? "empty"}`} className="play-trio-deck" data-empty={deck === undefined}>
            {deck === undefined ? t("Empty slot") : deck.name}
          </li>
        );
      })}
    </ul>
  );
}

/** R2778000: the rank of the ladder the mode plays for, and a link to that ladder's board. */
function RankPanel({ rank, ladder }: { rank: OwnRankResponse | null; ladder: Ladder }): ReactElement {
  const board = ladderPath(paths.leaderboard, ladder);
  return (
    <section className="play-panel play-panel--rank" aria-labelledby="play-rank-heading">
      <h2 id="play-rank-heading" className="play-panel__heading">
        {t("Your rank")}
      </h2>
      {rank === null ? null : (
        <p data-testid={playTestid.rank} data-ladder={ladder}>
          {t(ladder === "random" ? "All random" : "Constructed")} · <RankCrest rank={rank.rank} size="large" />{" "}
          {t("{rank} · Season {season}", { rank: rankCaption(rank.rank), season: rank.season })}
        </p>
      )}
      <a href={board} data-testid={playTestid.leaderboard} onClick={followInApp(board)}>
        {t("Leaderboard")}
        <ArrowIcon direction="forward" />
      </a>
    </section>
  );
}

/** In the rank's place: what Casual leaves alone, and the mode to play it in. */
function CasualPanel({
  mode,
  modes,
  locked,
  onMode,
}: {
  mode: QueueMode;
  modes: readonly QueueMode[];
  locked: boolean;
  onMode: (mode: QueueMode) => void;
}): ReactElement {
  return (
    <div className="play-pick">
      <p className="lobby-note">{t("No rank is at stake, win or lose.")}</p>
      <label htmlFor="play-casual-mode">{t("Mode")}</label>
      <select
        id="play-casual-mode"
        className="lobby-select"
        data-testid={playTestid.casualMode}
        value={mode}
        disabled={locked}
        onChange={(event) => {
          const picked = pickedMode(event.target.value);
          if (picked !== null) onMode(picked);
        }}
      >
        {modes.map((each) => (
          <option key={each} value={each}>
            {t(MODE_LABEL[each])}
          </option>
        ))}
      </select>
    </div>
  );
}

/** What the picks read: the decks while they load, a failed read, or the saved decks and the ones shown. */
export type QueuePicks =
  | { kind: "loading" }
  | { kind: "failed"; failure: ReadFailure; retry: () => void }
  | { kind: "ready"; decks: readonly SavedDeck[]; trios: readonly SavedTrio[]; deck: SavedDeck | null; trio: SavedTrio | null };

export type QueuePanelProps = {
  mode: QueueMode;
  /** R10418000: the unranked queue, which picks its mode here; null for a ranked mode's own panel. */
  casual: { modes: readonly QueueMode[]; onMode(mode: QueueMode): void } | null;
  ladder: Ladder;
  rank: OwnRankResponse | null;
  picks: QueuePicks;
  lean: LeanPick | null;
  /** R6371000: the Format pick, under All random. */
  format: FormatPick;
  verdict: LoadoutResult | null;
  /** A wait or a pairing in hand: nothing here can change. */
  locked: boolean;
  /** Find a match is out. */
  busy: boolean;
  /** The mode's required pick is missing. */
  noChoice: boolean;
  /** The server's refusal, drawn above the picks. */
  notice: ReactNode;
  /** The mode's picture and its words, at the head of the dialog. */
  art: ReactNode;
  /** R9987000: what the mode is, on a window with no panel beside the hub to say it; null where there is one. */
  about: ReactNode;
  onDeck(id: string): void;
  onTrio(id: string): void;
  onLean(pick: LeanPick | null): void;
  onFormat(pick: FormatPick): void;
  onFind(): void;
  onClose(): void;
};

export function QueuePanel({
  mode,
  casual,
  ladder,
  rank,
  picks,
  lean,
  format,
  verdict,
  locked,
  busy,
  noChoice,
  notice,
  art,
  about,
  onDeck,
  onTrio,
  onLean,
  onFormat,
  onFind,
  onClose,
}: QueuePanelProps): ReactElement {
  const ready = picks.kind === "ready" ? picks : null;
  return (
    <Dialog
      role="dialog"
      sheet
      title={casual === null ? t(MODE_LABEL[mode]) : t("Casual")}
      testid={playTestid.queuePanel}
      className="play-queue-panel"
      data={{ "data-mode": mode }}
      header={art}
      onClose={onClose}
      actions={[
        {
          label: t("Find a match"),
          kind: "primary",
          testid: playTestid.queue,
          onClick: onFind,
          disabled: busy || noChoice || locked,
          busy,
        },
      ]}
    >
      {about}
      {casual === null ? <RankPanel rank={rank} ladder={ladder} /> : <CasualPanel mode={mode} modes={casual.modes} locked={locked} onMode={casual.onMode} />}
      <h3 className="play-panel__heading play-panel__heading--sub">
        {mode === "bo3" ? t("Bring a trio") : mode === "bo1" ? t("Bring a deck") : t("No deck to bring")}
      </h3>

      {picks.kind === "loading" && mode !== "random" ? <Skeleton variant="panel" label={t("Loading your decks…")} /> : null}
      {picks.kind === "failed" && mode !== "random" ? (
        <LoadFailed
          compact
          alert
          what={t("Your decks didn't load.")}
          failure={picks.failure}
          retryTestId={playTestid.decksRetry}
          onRetry={picks.retry}
        />
      ) : null}

      {ready !== null && mode === "bo1" ? (
        ready.decks.length === 0 ? (
          <EmptyState
            text={t("You have no saved decks yet.")}
            action={{ label: t("Build one in Decks"), to: paths.decks, testId: playTestid.decksLink }}
          />
        ) : (
          <div className="play-pick">
            <label htmlFor="play-deck">{t("Your deck")}</label>
            <select
              id="play-deck"
              className="lobby-select"
              data-testid={playTestid.deckSelect}
              value={ready.deck?.id ?? ""}
              disabled={locked}
              onChange={(event) => {
                onDeck(event.target.value);
              }}
            >
              {ready.decks.map((saved) => (
                <option key={saved.id} value={saved.id}>
                  {saved.name}
                </option>
              ))}
            </select>
            {ready.deck === null ? null : <DeckSummary deck={ready.deck} />}
          </div>
        )
      ) : null}

      {ready !== null && mode === "bo3" ? (
        ready.trios.length === 0 ? (
          <EmptyState
            text={t("You have no saved trios yet.")}
            action={{ label: t("Build one in Decks"), to: paths.decks, testId: playTestid.decksLink }}
          />
        ) : (
          <div className="play-pick">
            <label htmlFor="play-trio">{t("Your trio")}</label>
            <select
              id="play-trio"
              className="lobby-select"
              data-testid={playTestid.trioSelect}
              value={ready.trio?.id ?? ""}
              disabled={locked}
              onChange={(event) => {
                onTrio(event.target.value);
              }}
            >
              {ready.trios.map((saved) => (
                <option key={saved.id} value={saved.id}>
                  {saved.name}
                </option>
              ))}
            </select>
            {ready.trio === null ? null : <TrioSummary trio={ready.trio} decks={ready.decks} />}
          </div>
        )
      ) : null}

      {mode === "random" ? (
        <>
          <p className="lobby-note">{t("No deck needed: the server deals both of you one when the game starts.")}</p>
          <FormatPicker value={format} disabled={locked} testid={playTestid.format} onChange={onFormat} />
          <LeanSetPicker value={lean} format={format} disabled={locked} testid={playTestid.leanNewest} onChange={onLean} />
        </>
      ) : null}

      <Verdict result={verdict} />
      {notice}
    </Dialog>
  );
}
