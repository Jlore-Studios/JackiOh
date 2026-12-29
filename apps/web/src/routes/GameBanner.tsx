// The banner that tops a menu while the player has a game to go back to (R765): a saved practice
// game (#476) or a live online one, co-op included (R1566000, #478), one component so both read alike.
// Nothing here is a rule (CLAUDE.md rule 7): the practice banner shows what the device kept
// (`practice/resume.ts`), the online one what `GET /api/auth/me` said (`net/liveGame.ts`).
//
// R3729001: a pairing's reveal (`QueueFound`) names the opponent and their rank, as `GET /api/matches/:id/ranks`
// answered (`OpponentLine`); the read never holds the player back, and the plain line stands without it.
//
// R5381000: beside Rejoin, a live match or series offers Abandon, which asks first and then gives the game up
// (`net/abandon.ts`): the server ends it, and the banner goes once it has.

import { useEffect, useId, useState, type ReactElement, type ReactNode } from "react";

import { DISCONNECT_GRACE_SECONDS } from "@jackioh/server-config";
import { Dialog } from "../game/Dialog.tsx";
import { FormatBadge } from "../game/FormatPicker.tsx";
import { formatNumber, t } from "../i18n/i18n.ts";
import { ABANDON_REFUSED_REASON, ABANDON_TIMEOUT_REASON, abandonLiveGame, canAbandon, type AbandonableGame, type AbandonOutcome } from "../net/abandon.ts";
import { getMatchRanks, type VisibleRank } from "../net/api.ts";
import { announceAccountChange, withSession } from "../net/gate.ts";
import { MATCH_FOUND_STATUS, type BannerGame, type LiveGame } from "../net/liveGame.ts";
import { ProfileFace } from "../profile/ProfileFace.tsx";
import { rankCaption } from "../rank/rank.ts";
import { Named } from "../together/words.tsx";
import { followInApp } from "./nav.tsx";
import "./game-banner.css";

/** Chrome this component invented; `e2e/support/testids.ts` mirrors the strings. */
export const gameBannerTestid = {
  /** The practice game saved with Save and leave, on the practice menu (`data-difficulty`). */
  practice: "practice-resume-banner",
  /** In the practice banner: back into that game. */
  practiceResume: "practice-resume",
  /** The live online game (`data-kind="match|series|duos|battlegrounds"`), on the main and practice menus. */
  live: "live-game-banner",
  /** In the live banner: a link back to the board, or to the series screen between games. */
  rejoin: "live-game-rejoin",
  /** R5381000: in the live banner of a match or a series, beside Rejoin: give the game up. */
  abandon: "live-game-abandon",
  /** R5381000: the question Abandon asks first. */
  abandonDialog: "live-game-abandon-dialog",
  /** R5381000: in that question, the answer that gives the game up. */
  abandonConfirm: "live-game-abandon-confirm",
  /** R5381000: in that question, Stay, the default. */
  abandonCancel: "live-game-abandon-cancel",
  /** R5381000: the line the banner shows when the game could not be given up. */
  abandonFailed: "live-game-abandon-failed",
  /** R8982000: the line saying the player's bot is in an online game, with nothing to press. */
  bot: "bot-game-banner",
  /** R765: "Match found!", on any screen but `/play`, while a pairing takes the player to the game. */
  queueFound: "queue-found",
  /** R3729001: in the "Match found!" notice, the opponent's name and rank, once the server has answered. */
  queueFoundOpponent: "queue-found-opponent",
  /** R6371000: in the "Match found!" notice, the format badge of a pairing queued in a format. */
  queueFoundFormat: "queue-found-format",
} as const;

type BannerAction = { label: string; testId: string } & (
  | { href: string }
  | {
      onPress: () => void;
      /** As `BannerSecondary`'s. */
      busy?: boolean;
    }
);

/** R5381000: a quieter answer before the way back (Abandon). */
type BannerSecondary = {
  label: string;
  testId: string;
  onPress: () => void;
  /** Its request is out: drawn, not pressable, and marked `aria-busy`. */
  busy?: boolean;
};

export type GameBannerProps = {
  testId: string;
  title: string;
  /** One line under the title: what the game is, and what to know before going back. */
  children: ReactNode;
  action: BannerAction;
  secondary?: BannerSecondary;
  /** `data-*` attributes for a test to read the banner by. */
  data?: Readonly<Record<string, string>>;
};

export function GameBanner({ testId, title, children, action, secondary, data = {} }: GameBannerProps): ReactElement {
  const titleId = useId();
  const attributes = Object.fromEntries(Object.entries(data).map(([key, value]) => [`data-${key}`, value]));
  return (
    <section className="notice game-banner" data-testid={testId} aria-labelledby={titleId} {...attributes}>
      <div className="game-banner__text">
        <h2 className="game-banner__title" id={titleId}>
          {t(title)}
        </h2>
        <p className="game-banner__body">{children}</p>
      </div>
      {secondary === undefined ? null : (
        <button
          type="button"
          className="game-banner__action button-secondary"
          data-testid={secondary.testId}
          disabled={secondary.busy === true}
          aria-busy={secondary.busy === true ? true : undefined}
          onClick={secondary.onPress}
        >
          {t(secondary.label)}
        </button>
      )}
      {"href" in action ? (
        <a
          className="game-banner__action button-primary"
          href={action.href}
          data-testid={action.testId}
          onClick={followInApp(action.href)}
        >
          {t(action.label)}
        </a>
      ) : (
        <button
          type="button"
          className="game-banner__action button-primary"
          data-testid={action.testId}
          disabled={action.busy === true}
          aria-busy={action.busy === true ? true : undefined}
          onClick={action.onPress}
        >
          {t(action.label)}
        </button>
      )}
    </section>
  );
}

/** What the live banner says, by the kind of game; `{seconds}` is the disconnect grace. */
const LIVE_WORDS: Readonly<Record<LiveGame["kind"], { title: string; body: string }>> = {
  match: {
    title: "You're in a game",
    body: "Your online match is still on. If you stay away from it for {seconds} seconds, you lose it.",
  },
  series: {
    title: "You're in a Conquest series",
    body: "Your series is still on, and its next game is waiting for you.",
  },
  duos: {
    title: "You're in a co-op game",
    body: "Your co-op game is still on. If you stay away from it for {seconds} seconds, the AI plays your seat until you come back.",
  },
  battlegrounds: {
    title: "You're in a Battlegrounds game",
    body: "Your game is still on. If you stay away from it for {seconds} seconds, a bot plays your seat until you come back.",
  },
};

/** R5381000: where Abandon stands for the banner's game. */
type AbandonStage = "idle" | "asking" | "sending" | "failed" | "gone";

/** What Abandon calls once the player confirms. */
type Abandon = (game: AbandonableGame) => Promise<AbandonOutcome>;

export type LiveGameBannerProps = {
  game: BannerGame | null;
  /** Test seam: what Abandon calls once the player confirms. */
  abandon?: Abandon;
};

/** R765: the player's live online game and the way back to it, if any; R5381000: with Abandon for a match or a series; R8982000: or that their bot is playing. */
export function LiveGameBanner({ game, abandon = abandonLiveGame }: LiveGameBannerProps): ReactElement | null {
  if (game === null) return null;
  if (game.kind === "bot") return <BotGameNotice name={game.name} />;
  // Keyed by the game, so a new one (a series' next game, say) starts with Abandon unpressed.
  return <LiveBanner key={game.path} game={game} abandon={abandon} />;
}

/** R8982000: one line and no action, since the server lets only the bot into its game (R7859004). */
function BotGameNotice({ name }: { name: string }): ReactElement {
  return (
    <section className="notice game-banner" data-testid={gameBannerTestid.bot}>
      <p className="game-banner__body">{t("Your bot {name} is playing online. You can queue when its game ends.", { name })}</p>
    </section>
  );
}

/**
 * R5381000: the failure's reason in the player's words when the client composed it (the socket's refusal, the
 * timeout); a server-sent one, an unknown one or none stays out, so the banner keeps its generic line alone.
 * Literal `t()` calls, so the dictionary scan (`i18n.test.ts`) holds both.
 */
function failureReason(message: string | null): string | null {
  if (message === ABANDON_REFUSED_REASON) return t("The server didn't let this tab into the match.");
  if (message === ABANDON_TIMEOUT_REASON) return t("The server didn't end the match in time.");
  return null;
}

function LiveBanner({ game, abandon }: { game: LiveGame; abandon: Abandon }): ReactElement | null {
  const [stage, setStage] = useState<AbandonStage>("idle");
  // The message Abandon last failed with; read only while the stage is "failed".
  const [failure, setFailure] = useState<string | null>(null);
  // The server has ended it; the account read that follows takes the banner away for good.
  if (stage === "gone") return null;
  const words = LIVE_WORDS[game.kind];
  const abandonable = canAbandon(game) ? game : null;
  const reason = stage === "failed" ? failureReason(failure) : null;

  const confirm = (): void => {
    if (abandonable === null) return;
    setStage("sending");
    setFailure(null);
    abandon(abandonable).then(
      (outcome) => {
        // A voided Conquest game is started again under the same id (R679), so the account's next read says
        // whether the banner goes (R765).
        setStage(outcome === "voided" ? "idle" : "gone");
        announceAccountChange();
      },
      (error: unknown) => {
        setFailure(error instanceof Error ? error.message : null);
        setStage("failed");
      },
    );
  };

  return (
    <>
      <GameBanner
        testId={gameBannerTestid.live}
        title={words.title}
        action={{ label: "Rejoin", testId: gameBannerTestid.rejoin, href: game.path }}
        {...(abandonable === null
          ? {}
          : {
              secondary: {
                label: stage === "sending" ? "Abandoning…" : "Abandon",
                testId: gameBannerTestid.abandon,
                onPress: () => {
                  setStage("asking");
                },
                busy: stage === "sending",
              },
            })}
        data={{ kind: game.kind }}
      >
        {t(words.body, { seconds: formatNumber(DISCONNECT_GRACE_SECONDS) })}
        {stage === "failed" ? (
          <>
            {" "}
            <span className="game-banner__failed" data-testid={gameBannerTestid.abandonFailed} role="alert">
              {t("It couldn't be abandoned, and it's still on.")}
              {reason === null ? null : ` ${reason}`}
            </span>
          </>
        ) : null}
      </GameBanner>
      {abandonable !== null && stage === "asking" ? (
        <Dialog
          role="alertdialog"
          testid={gameBannerTestid.abandonDialog}
          title={t(abandonable.kind === "series" ? "Abandon this series?" : "Abandon this game?")}
          description={t(
            abandonable.kind === "series" ? "You forfeit it, and your opponent wins it." : "You concede it, and your opponent wins.",
          )}
          // The dialog gives the focus back to Abandon, its opener, as it closes (R3220000).
          onClose={() => {
            setStage("idle");
          }}
          cancel={{ label: t("Stay"), kind: "primary", testid: gameBannerTestid.abandonCancel }}
          actions={[{ label: t("Abandon"), kind: "danger", onClick: confirm, testid: gameBannerTestid.abandonConfirm }]}
        />
      ) : null}
    </>
  );
}

/** The other seat of a match: its name, its picture (R10039002, as the answer holds it), and its rank when the match is ranked. */
type Opponent = { name: string; rank: VisibleRank | null; face: unknown };

/**
 * The seat across from the player in a `GET /api/matches/:id/ranks` answer, never the player's own (`you`), or
 * null when the answer is no ranks body or the seat has no name. An unranked match (a room's) has no rank to say.
 */
function opponentOf(answer: unknown): Opponent | null {
  if (typeof answer !== "object" || answer === null) return null;
  const { ranked, seats } = answer as { ranked?: unknown; seats?: unknown };
  if (typeof seats !== "object" || seats === null) return null;
  const { p1, p2 } = seats as { p1?: unknown; p2?: unknown };
  for (const seat of [p1, p2]) {
    if (typeof seat !== "object" || seat === null) continue;
    const { you, username, rank, face } = seat as { you?: unknown; username?: unknown; rank?: unknown; face?: unknown };
    if (you !== false) continue;
    if (typeof username !== "string" || username === "") return null;
    const ranks = ranked === true && typeof rank === "object" && rank !== null && typeof (rank as { tier?: unknown }).tier === "string";
    return { name: username, rank: ranks ? (rank as VisibleRank) : null, face };
  }
  return null;
}

/**
 * R3729001: "You face Max, Normal Grape II." for the match `matchId`, an inline span for the sentence it
 * stands in (the found notice). It is nothing until the read answers, and stays nothing when the read fails or
 * names no opponent, so it never holds the screen: whoever draws it goes on to the game regardless.
 */
export function OpponentLine({ matchId }: { matchId: string }): ReactElement | null {
  const [read, setRead] = useState<{ matchId: string; opponent: Opponent | null } | null>(null);
  useEffect(() => {
    let canceled = false;
    withSession((token) => getMatchRanks(token, matchId)).then(
      (answer) => {
        if (!canceled) setRead({ matchId, opponent: opponentOf(answer) });
      },
      () => undefined,
    );
    return () => {
      canceled = true;
    };
  }, [matchId]);
  const opponent = read !== null && read.matchId === matchId ? read.opponent : null;
  if (opponent === null) return null;
  // `{name}` stays in the sentence for `Named` to draw the username in its place (R1436).
  const sentence = opponent.rank === null ? t("You face {name}.") : t("You face {name}, {rank}.", { rank: rankCaption(opponent.rank) });
  return (
    <span data-testid={gameBannerTestid.queueFoundOpponent}>
      <ProfileFace face={opponent.face} size="row" /><Named text={sentence} name={opponent.name} />
    </span>
  );
}

/** R765: a pairing on its way, announced on whatever screen the player is on, in `/play`'s words; R3729001: with the opponent, once known. */
export function QueueFound({ game }: { game: LiveGame | null }): ReactElement | null {
  if (game === null) return null;
  return (
    <div className="queue-found tavern">
      <p className="notice queue-found__notice" data-testid={gameBannerTestid.queueFound} data-kind={game.kind} role="status">
        {t(MATCH_FOUND_STATUS)}
        {game.kind === "match" ? (
          <>
            {" "}
            <OpponentLine matchId={game.id} />
          </>
        ) : null}
        {/* R6371000: a Random pick's draw is on the board; here only a format this tab picked. */}
        {game.format === undefined || game.format === "random" ? null : (
          <>
            {" "}
            <FormatBadge format={game.format} testid={gameBannerTestid.queueFoundFormat} />
          </>
        )}
      </p>
    </div>
  );
}
