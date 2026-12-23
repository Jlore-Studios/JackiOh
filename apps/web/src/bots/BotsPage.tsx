// `/account/bots` (SPEC §9.14, What a person sees; #7863): a person's bot tokens. Mint one (its name, its
// scopes and its life), shown once; the list with Revoke behind a confirmation; and each token's standing,
// reasons and signals, qualifier progress and arena rating, read through the person's own session
// (R7863000). The page decides nothing (CLAUDE.md rule 7): what may be minted, revoked or played is the
// server's, and every number it names is the server's (`serverConfig.ts`, rule 9). Absent while the Bot API
// is off (`main.tsx` draws the 404 there).

import { useEffect, useId, useState, type ReactElement } from "react";

import { BOT_TOKEN_MAX_DAYS, BOT_TOKEN_NAME_MAX_CHARS, BOT_TOKENS_MAX } from "@jackioh/server-config";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { formatDateTime, formatNumber, t } from "../i18n/i18n.ts";
import { messageOf } from "../net/errors.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { paths } from "../net/navigate.ts";
import { useCopied } from "../net/useCopied.ts";
import { BackLink, followInApp } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import type { BotScope } from "../wire/generated/BotScope.ts";
import type { BotStanding } from "../wire/generated/BotStanding.ts";
import type { BotTokenHealth } from "../wire/generated/BotTokenHealth.ts";
import type { ConductReading } from "../wire/generated/ConductReading.ts";
import type { ConductSignal } from "../wire/generated/ConductSignal.ts";
import { botApiLive, getBotHealth, getBots, mintBot, revokeBot, type BotToken, type Minted } from "./api.ts";
import { botsTestid } from "./testids.ts";

import "../auth/tavern.css";
import "./bots.css";

/** Every scope a token may hold, in the order the form lists them: the generated `BotScope`'s values. */
export const BOT_SCOPES: readonly BotScope[] = ["account:read", "decks:write", "economy:write", "play:arena", "play:casual", "play:ranked"];

/** One line for each scope: what a token holding it may do. */
export function scopeLine(scope: BotScope): string {
  switch (scope) {
    case "account:read":
      return t("Read the account: its collection, wallet, quests, decks, standing and ratings.");
    case "decks:write":
      return t("Save decks and trios, under the same deck rules as yours.");
    case "economy:write":
      return t("Open packs and replace quests.");
    case "play:arena":
      return t("Play the qualifier and the Bot Arena against other bots.");
    case "play:casual":
      return t("Play unranked against players who chose to meet bots, and challenge your friends.");
    case "play:ranked":
      return t("Play ranked, on a rating of its own.");
  }
}

/** A standing in words. */
export function standingWords(standing: BotStanding): string {
  switch (standing) {
    case "probation":
      return t("On probation: it must qualify first");
    case "good":
      return t("In good standing");
    case "watch":
      return t("On watch");
    case "throttled":
      return t("Throttled");
    case "suspended":
      return t("Suspended");
    case "disabled":
      return t("Disabled");
  }
}

/** A conduct signal in words. */
export function signalWords(signal: ConductSignal): string {
  switch (signal) {
    case "refused":
      return t("Refused actions");
    case "tooFast":
      return t("Actions sent too fast");
    case "clockTurns":
      return t("Turns the clock ended");
    case "idleTurns":
      return t("Idle turns");
    case "abandons":
      return t("Games abandoned");
    case "earlyConcedes":
      return t("Early concessions");
    case "objections":
      return t("Games players objected to");
    case "gameRefused":
      return t("Refused actions in one game");
    case "gameTooFast":
      return t("Too-fast actions in one game");
    case "gameMalformed":
      return t("Malformed frames in one game");
    case "hourRefusals":
      return t("Refused requests this hour");
    case "hourQueueChurn":
      return t("Queues left this hour");
  }
}

/** A reading in figures: a share in per mille of its denominator against its limit, or a count against its most allowed. */
export function readingWords(reading: ConductReading): string {
  if (reading.of === null) {
    return t("{value} of at most {limit}", { value: formatNumber(reading.value), limit: formatNumber(reading.limit) });
  }
  return t("{value} ‰ of {of}, limit {limit} ‰", {
    value: formatNumber(reading.value),
    of: formatNumber(reading.of),
    limit: formatNumber(reading.limit),
  });
}

function when(at: number | null): string {
  return at === null ? t("Never") : formatDateTime(at, { dateStyle: "medium", timeStyle: "short" });
}

function Health({ health }: { health: BotTokenHealth }): ReactElement {
  const { standing, qualifier, arena } = health;
  return (
    <div data-testid={botsTestid.health} data-standing={standing.standing}>
      <p>
        {standingWords(standing.standing)}
        {standing.suspendedUntil === null ? "" : ` · ${t("until {at}", { at: when(standing.suspendedUntil) })}`}
      </p>
      {standing.reasons.length === 0 ? null : (
        <ul className="bots-signals" data-testid={botsTestid.reasons}>
          {standing.reasons.map((reason) => (
            <li key={reason.signal} data-level={reason.level}>
              {signalWords(reason.signal)}: {readingWords(reason)}
            </li>
          ))}
        </ul>
      )}
      <details>
        <summary>{t("Every signal")}</summary>
        <ul className="bots-signals">
          {standing.signals.map((reading) => (
            <li key={reading.signal} data-testid={botsTestid.signal} data-signal={reading.signal} data-level={reading.level}>
              {signalWords(reading.signal)}: {reading.judged ? readingWords(reading) : t("not judged yet")}
            </li>
          ))}
        </ul>
      </details>
      <p data-testid={botsTestid.qualifier} data-qualified={qualifier.qualified ? "true" : "false"}>
        {qualifier.qualified
          ? t("Qualified")
          : t("Qualifier: won {wins} of the {needed} needed; played {games} of the last {window}", {
              wins: formatNumber(qualifier.wins),
              needed: formatNumber(qualifier.winsNeeded),
              games: formatNumber(qualifier.games),
              window: formatNumber(qualifier.window),
            })}
      </p>
      <p data-testid={botsTestid.arena}>
        {t("Arena rating {rating}; arena games played: {games}", { rating: formatNumber(arena.rating), games: formatNumber(arena.games) })}
      </p>
    </div>
  );
}

function TokenRow({ bot, token, onRevoked }: { bot: BotToken; token: string; onRevoked: () => void }): ReactElement {
  const [health, setHealth] = useState<BotTokenHealth | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const revoked = bot.revokedAt !== null;

  useEffect(() => {
    if (revoked) return;
    let canceled = false;
    getBotHealth(token, bot.id)
      .then((next) => {
        if (!canceled) setHealth(next);
      })
      .catch(() => {
        // The standing is extra: the row still lists the token without it.
      });
    return () => {
      canceled = true;
    };
  }, [token, bot.id, revoked]);

  const revoke = (): void => {
    setBusy(true);
    setError(null);
    revokeBot(token, bot.id)
      .then(onRevoked)
      .catch((cause: unknown) => {
        setError(messageOf(cause));
      })
      .finally(() => {
        setBusy(false);
        setConfirming(false);
      });
  };

  return (
    <li className="bots-row" data-testid={botsTestid.row} data-bot={bot.id} data-revoked={revoked ? "true" : undefined}>
      <div className="bots-row__head">
        <strong>{bot.name}</strong>
        {revoked ? (
          <span className="bots-row__meta">{t("Revoked {at}", { at: when(bot.revokedAt) })}</span>
        ) : confirming ? (
          <span role="group" aria-label={t("Revoke {name}?", { name: bot.name })}>
            <span className="bots-hint">{t("It stops working at once, even mid-game.")} </span>
            <button type="button" className="button-danger" data-testid={botsTestid.revokeConfirm} disabled={busy} onClick={revoke}>
              {t("Revoke")}
            </button>{" "}
            <button
              type="button"
              data-testid={botsTestid.revokeCancel}
              disabled={busy}
              onClick={() => {
                setConfirming(false);
              }}
            >
              {t("Keep it")}
            </button>
          </span>
        ) : (
          <button
            type="button"
            data-testid={botsTestid.revoke}
            onClick={() => {
              setConfirming(true);
            }}
          >
            {t("Revoke")}
          </button>
        )}
      </div>
      <p className="bots-row__meta">{bot.scopes.join(", ")}</p>
      <p className="bots-row__meta">
        {t("Made {created} · last used {used} · expires {expires}", {
          created: when(bot.createdAt),
          used: when(bot.lastUsedAt),
          expires: when(bot.expiresAt),
        })}
      </p>
      {error === null ? null : <p role="alert">{t(error)}</p>}
      {revoked || health === null ? null : <Health health={health} />}
    </li>
  );
}

function MintForm({ token, onMinted }: { token: string; onMinted: (minted: Minted) => void }): ReactElement {
  const nameId = useId();
  const daysId = useId();
  const [name, setName] = useState("");
  const [scopes, setScopes] = useState<readonly BotScope[]>(["account:read"]);
  const [days, setDays] = useState(BOT_TOKEN_MAX_DAYS);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  return (
    <form
      data-testid={botsTestid.mintForm}
      onSubmit={(event) => {
        event.preventDefault();
        setBusy(true);
        setError(null);
        mintBot(token, { name, scopes: [...scopes], expiresInDays: days })
          .then((minted) => {
            setName("");
            onMinted(minted);
          })
          .catch((cause: unknown) => {
            setError(messageOf(cause));
          })
          .finally(() => {
            setBusy(false);
          });
      }}
    >
      <h2 className="section-heading">{t("Make a token")}</h2>
      <p className="bots-hint">{t("An account holds at most {count} live tokens.", { count: formatNumber(BOT_TOKENS_MAX) })}</p>
      <label htmlFor={nameId}>{t("Name")}</label>
      <input
        id={nameId}
        className="bots-field"
        data-testid={botsTestid.mintName}
        value={name}
        maxLength={BOT_TOKEN_NAME_MAX_CHARS}
        required
        onChange={(event) => {
          setName(event.currentTarget.value);
          setError(null);
        }}
      />
      <fieldset className="bots-scopes">
        <legend>{t("What it may do")}</legend>
        {BOT_SCOPES.map((scope) => (
          <label key={scope}>
            <input
              type="checkbox"
              data-testid={botsTestid.mintScope}
              data-scope={scope}
              checked={scopes.includes(scope)}
              onChange={(event) => {
                const on = event.currentTarget.checked;
                setScopes((before) => (on ? [...before, scope] : before.filter((held) => held !== scope)));
                setError(null);
              }}
            />{" "}
            <code>{scope}</code> {scopeLine(scope)}
          </label>
        ))}
      </fieldset>
      <label htmlFor={daysId}>{t("Expires after (days, at most {days})", { days: formatNumber(BOT_TOKEN_MAX_DAYS) })}</label>
      <input
        id={daysId}
        className="bots-field"
        type="number"
        data-testid={botsTestid.mintDays}
        min={1}
        max={BOT_TOKEN_MAX_DAYS}
        value={days}
        onChange={(event) => {
          setDays(Number(event.currentTarget.value));
          setError(null);
        }}
      />
      <p>
        <button type="submit" className="button-primary" data-testid={botsTestid.mintSubmit} disabled={busy}>
          {t("Make the token")}
        </button>
      </p>
      {error === null ? null : (
        <p role="alert" data-testid={botsTestid.mintError}>
          {t(error)}
        </p>
      )}
    </form>
  );
}

function MintedToken({ minted, onDone }: { minted: Minted; onDone: () => void }): ReactElement {
  // #8814: Done drops the token for good, so a refused copy is said here.
  const { copied, refused, copy } = useCopied();
  return (
    // Not atomic: the button's change back to Copy must not read the whole panel again, token included.
    <section data-testid={botsTestid.minted} role="status" aria-atomic={false}>
      <h2 className="section-heading">{t("Your new token")}</h2>
      <p>
        <strong>{t("Copy it now: it won't be shown again.")}</strong> {t("Anyone who holds it can act for your account within its scopes.")}
      </p>
      <code className="bots-token" data-testid={botsTestid.mintedToken}>
        {minted.token}
      </code>
      <p>
        <button
          type="button"
          data-testid={botsTestid.mintedCopy}
          onClick={() => {
            copy(minted.token);
          }}
        >
          {copied ? t("Copied") : t("Copy")}
        </button>{" "}
        <button type="button" data-testid={botsTestid.mintedDone} onClick={onDone}>
          {t("Done")}
        </button>
      </p>
      {refused ? <p data-testid={botsTestid.mintedCopyFailed}>{t("The copy failed. Select the token and copy it yourself.")}</p> : null}
    </section>
  );
}

export type BotsPageProps = {
  token: string;
  /** The server's switch; a test passes it. */
  live?: boolean;
};

export default function BotsPage({ token, live = botApiLive }: BotsPageProps): ReactElement | null {
  const [bots, setBots] = useState<BotToken[] | null>(null);
  const [error, setError] = useState<ReadFailure | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [minted, setMinted] = useState<Minted | null>(null);

  useEffect(() => {
    if (!live) return;
    let canceled = false;
    getBots(token)
      .then((next) => {
        if (canceled) return;
        setBots(next);
        setError(null);
      })
      .catch((cause: unknown) => {
        if (!canceled) setError(readFailureOf(cause));
      });
    return () => {
      canceled = true;
    };
  }, [token, attempt, live]);

  if (!live) return null;
  const reload = (): void => {
    setAttempt((before) => before + 1);
  };

  return (
    <div className="app-shell tavern one-screen" data-testid={botsTestid.screen}>
      <BackLink to={paths.account} title={t("Bots")} />
      <section className="panel panel--auth one-screen__frame">
        <div className="one-screen__body one-screen__stack" tabIndex={0}>
          <p>
            {t("Let a program of your own play and manage your account through the Bot API.")}{" "}
            <a href={paths.developers} data-testid={botsTestid.developers} onClick={followInApp(paths.developers)}>
              {t("How it works")}
            </a>
          </p>
          {minted === null ? (
            <MintForm
              token={token}
              onMinted={(next) => {
                setMinted(next);
                reload();
              }}
            />
          ) : (
            <MintedToken
              minted={minted}
              onDone={() => {
                setMinted(null);
              }}
            />
          )}
          <h2 className="section-heading">{t("Your tokens")}</h2>
          {error !== null ? (
            <LoadFailed
              what={t("Your bot tokens didn't load.")}
              failure={error}
              testId={botsTestid.error}
              retryTestId={botsTestid.retry}
              onRetry={() => {
                setError(null);
                reload();
              }}
            />
          ) : null}
          {bots === null && error === null ? <Skeleton variant="rows" label={t("Loading your bot tokens…")} testId={botsTestid.loading} /> : null}
          {bots !== null && bots.length === 0 ? <p data-testid={botsTestid.empty}>{t("You have no bot tokens yet.")}</p> : null}
          {bots !== null && bots.length > 0 ? (
            <ul className="bots-list" data-testid={botsTestid.list}>
              {bots.map((bot) => (
                <TokenRow key={bot.id} bot={bot} token={token} onRevoked={reload} />
              ))}
            </ul>
          ) : null}
        </div>
      </section>
    </div>
  );
}
