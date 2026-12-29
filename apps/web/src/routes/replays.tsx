// `/replays` (R768000, #768): the practice games this device kept (the last `PRACTICE_REPLAYS_KEPT`,
// R768, Infinite Assault fights among them, R5125000) and, signed in, the account's online matches the
// retention purge has not taken. It holds no log, seed or state (CLAUDE.md rule 7). NOT GATED, BUT ASKED
// (R970000): the practice half needs no account, so it renders outside `<Gated>`; an account owing the age
// check or the terms (R757000, R757001) meets the consent screen before its online half. A file the page wrote opens again, held to its caps and this
// build's catalog version, and is never uploaded or kept (#1160). FULL ART (R1313000): a replay's viewer
// owns no copy, so only a practice replay prints full art. `?match=<id>` opens that online game (R9056000).

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ChangeEvent, ReactElement } from "react";

import ConsentPrompt from "../auth/ConsentPrompt.tsx";
import { FULL_ART_GATED, FullArtOwned, NO_FULL_ART } from "../cards/fullArt.ts";
import { DuosReplayBack, DuosReplayPlayer } from "../duos/DuosReplay.tsx";
import type { DuosReplaySteps } from "../duos/DuosReplay.tsx";
import { DUOS_REPLAY_JSON_FORMAT, parseDuosReplayJson } from "../duos/download.ts";
import { EmptyState } from "../empty/EmptyState.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { CatalogContext, lookupFromDefs } from "../game/catalog.ts";
import { FormatBadge } from "../game/FormatPicker.tsx";
import type { CardLookup } from "../game/catalog.ts";
import { formatDateTime, formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { turnsWord } from "../game/countWords.ts";
import { getReplays } from "../net/api.ts";
import type { OnlineReplayListing } from "../net/api.ts";
import { BackLayer } from "../net/backLayers.ts";
import { readFailureOf, useAccount, type ReadFailure } from "../net/gate.ts";
import { navigate, paths, useSearch, wantedReplay } from "../net/navigate.ts";
import { createPracticeHost } from "../practice/host.ts";
import type { PracticeHost } from "../practice/host.ts";
import type { PracticeReplayListing } from "../practice/protocol.ts";
import { ProfileFace } from "../profile/ProfileFace.tsx";
import ReplayPlayer from "../replay/ReplayPlayer.tsx";
import { downloadFile, onlineGame, practiceGame, readReplayJsonFile, replayJsonFile, replayPortraitsOf, replayStepsOf } from "../replay/download.ts";
import type { ReplayJsonGame } from "../replay/download.ts";
import { memoryReplaySource, replayFailureOf, replayFailureText } from "../replay/source.ts";
import type { ReplayFailure, ReplaySource } from "../replay/source.ts";
import { useKeptScroll } from "../shell/useKeptScroll.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { WhenEngineReady } from "../wasm/WhenEngineReady.tsx";
import { onlineReplaySource, practiceReplaySource } from "../replay/sources.ts";
import { ShareWithFriend } from "../together/ShareReplay.tsx";
import { sharedWithMePath } from "../together/anchors.ts";
import { BackLink, followInApp } from "./nav.tsx";
import { ArrowIcon } from "./ArrowIcon.tsx";
import { MODE_WORDS, RESULT_WORDS, automatedSides, opponentName, unavailableText } from "./replayWords.ts";
import { AutomatedBadge } from "../bots/AutomatedBadge.tsx";
import { messageOf } from "../net/errors.ts";

import "./replays.css";

export const replaysTestid = {
  root: "replays",
  practice: (game: number): string => `replays-practice-${String(game)}`,
  online: (matchId: string): string => `replays-online-${matchId}`,
  /** R6371000: a row's format badge, for a game dealt in a format. */
  format: (matchId: string): string => `replays-format-${matchId}`,
  /** #1568: a failed device list offers Try again. */
  practiceError: "replays-error-practice",
  practiceRetry: "replays-retry-practice",
  /** #1568: a failed online list offers Try again. */
  onlineError: "replays-error-online",
  onlineRetry: "replays-retry-online",
  /** #1691: the account read behind the online games failed, and Try again reads it again. */
  accountError: "replays-account-error",
  accountRetry: "replays-retry-account",
  noPractice: "replays-no-practice",
  noOnline: "replays-no-online",
  signIn: "replays-sign-in",
  /** R7362001: the signed-out online half's Sign in button. */
  signInAction: "replays-sign-in-action",
  more: "replays-more",
  /** Why the last page of older games could not be had, beside the button that tries again. */
  moreFailed: "replays-more-failed",
  /** #936 B59: Play together's list of the replays friends shared. */
  sharedWithMe: "replays-shared-with-me",
  /** R970000: the account owes the consent screen before its online games. */
  consent: "replays-consent",
  /** R1141000: a row's Download JSON, and why its file could not be made. */
  download: (key: string): string => `replays-download-${key}`,
  downloadFailed: (key: string): string => `replays-download-failed-${key}`,
  /** R1141000: the file input that opens a downloaded replay, and why a file was refused. */
  openFile: "replays-open-file",
  /** R7362001: the page header's button that opens the input's file chooser. */
  openButton: "replays-open",
  openFailed: "replays-open-failed",
} as const;

/** `moreFailed`: why the last page of older games failed, shown by the button that retries it. */
type Listed<Row> =
  | { kind: "loading" }
  | ({ kind: "failed" } & ReadFailure)
  | { kind: "ready"; rows: Row[]; next: string | null; loadingMore: boolean; moreFailed: string | null };

/**
 * The replay on screen; `matchId` for an online match's, which can be shared with a friend (#936 B59),
 * and `practice` for a practice game's (R1313000).
 */
type Open = { key: string; source: ReplaySource; matchId?: string; practice?: true; opponentLabel?: string } | { key: string; duos: DuosReplaySteps };

/** The worker's card data and the games it kept, asked in turn (its answers arrive in order). */
async function readDevice(host: PracticeHost): Promise<{ lookup: CardLookup; replays: PracticeReplayListing[] }> {
  const catalog = await host.request({ type: "catalog" });
  if (catalog.type !== "catalog") throw new Error(catalog.type === "failed" ? catalog.message : "the practice worker sent no card data");
  const replays = await host.request({ type: "replays" });
  if (replays.type !== "replays") throw new Error(replays.type === "failed" ? replays.message : "the practice worker sent no list");
  return { lookup: lookupFromDefs(catalog.defs), replays: replays.replays };
}

/** R5125000: what a kept game was: practice, or an Infinite Assault level against its enemy. */
function practiceKind(row: PracticeReplayListing): string {
  if (row.assault === undefined) return t("Practice");
  return `${t("Infinite Assault")} · ${t("Level {level}", { level: formatNumber(row.assault.level) })} · ${t(row.assault.enemy)}`;
}

/** How long the game ran, in turns. */
function turnsText(turns: number): string {
  return turnsWord(turns);
}

/**
 * R1141000: a row's Download JSON. It reads every step through the source `open` makes, then saves
 * the file; a page that fails saves nothing and says why on the row.
 */
function DownloadJson({ testKey, game, open }: { testKey: string; game: ReplayJsonGame; open: () => ReplaySource | null }): ReactElement {
  const [saving, setSaving] = useState(false);
  // The failure is kept and worded when drawn, so a later language switch rewords it.
  const [failed, setFailed] = useState<ReplayFailure | null>(null);
  const save = (): void => {
    const source = open();
    if (source === null || saving) return;
    setSaving(true);
    setFailed(null);
    replayJsonFile(game, source, Date.now())
      .then(downloadFile, (cause: unknown) => {
        setFailed(replayFailureOf(cause));
      })
      .finally(() => {
        setSaving(false);
      });
  };
  return (
    <>
      {failed === null ? null : (
        <span role="alert" className="replays__why" data-testid={replaysTestid.downloadFailed(testKey)}>
          {replayFailureText(failed)}
        </span>
      )}
      <button type="button" className="link-button" data-testid={replaysTestid.download(testKey)} onClick={save} disabled={saving}>
        {saving ? t("Saving…") : t("Download JSON")}
      </button>
    </>
  );
}

/**
 * R1141000: Open replay JSON, a header button over a hidden file input (R7362001). A refused file says why at
 * the list's head and mounts nothing. The input is emptied after every choice so the same file can be chosen
 * again, and it waits for `ready`: the card data a replay's cards are named from.
 */
function OpenReplayJson({
  ready,
  onOpen,
  onFailed,
}: {
  ready: boolean;
  onOpen: (opened: Open) => void;
  onFailed: (failure: ReplayFailure | null) => void;
}): ReactElement {
  const [reading, setReading] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const choose = (event: ChangeEvent<HTMLInputElement>): void => {
    const field = event.currentTarget;
    const file = field.files?.[0];
    if (file === undefined) return;
    setReading(true);
    onFailed(null);
    readReplayJsonFile(file)
      .then((json): Open => {
        const key = `file-${file.name}`;
        // R1242000: a co-op replay's file is read as its own format; any other as a 1v1 replay's, its
        // steps checked first and drawn with the portraits it holds, if any (R3976000).
        return json.format === DUOS_REPLAY_JSON_FORMAT
          ? { key, duos: parseDuosReplayJson(json) }
          : { key, source: memoryReplaySource(replayStepsOf(json), replayPortraitsOf(json)) };
      })
      .then(onOpen, (cause: unknown) => {
        onFailed(replayFailureOf(cause));
      })
      .finally(() => {
        setReading(false);
        field.value = "";
      });
  };
  return (
    <>
      <button
        type="button"
        className="button-secondary replays__open"
        data-testid={replaysTestid.openButton}
        onClick={() => input.current?.click()}
        disabled={!ready || reading}
      >
        {reading ? t("Opening…") : t("Open replay JSON")}
      </button>
      <input
        ref={input}
        id="replays-open-file"
        type="file"
        hidden
        aria-label={t("Open replay JSON")}
        accept="application/json,.json,application/gzip,.gz"
        data-testid={replaysTestid.openFile}
        onChange={choose}
        disabled={!ready || reading}
      />
    </>
  );
}

export function ReplaysRoute({ hostFactory = createPracticeHost }: { hostFactory?: () => PracticeHost }): ReactElement {
  useLocale();
  const account = useAccount();
  /** R970000: the profile that answered the consent screen here, which the next read may not show yet. */
  const [answeredBy, setAnsweredBy] = useState<string | null>(null);
  const [agreeing, setAgreeing] = useState(false);
  const consentOwed =
    account.kind === "ready" &&
    (account.me.ageCheckOwed === true || account.me.termsOwed === true) &&
    answeredBy !== account.me.profile.id;
  const token = account.kind === "ready" && !consentOwed ? account.token : null;
  // R8984000: who runs the bot on the player's own side of a listed game.
  const ownName = account.kind === "ready" ? account.me.username?.name : undefined;
  const [practice, setPractice] = useState<Listed<PracticeReplayListing>>({ kind: "loading" });
  const [online, setOnline] = useState<Listed<OnlineReplayListing>>({ kind: "loading" });
  const [practiceRound, setPracticeRound] = useState(0);
  const [onlineRound, setOnlineRound] = useState(0);
  const [lookup, setLookup] = useState<CardLookup | null>(null);
  const [open, setOpen] = useState<Open | null>(null);
  // R1141000: why the last file chosen was refused, kept and worded when drawn, so a later language switch rewords it.
  const [fileFailed, setFileFailed] = useState<ReplayFailure | null>(null);
  /** The worker that kept the practice games: one for this mount, which a practice source asks pages of. */
  const host = useRef<PracticeHost | null>(null);
  /**
   * R768000: which first read of the online list the screen shows, counted up each time the token changes
   * (a renewal, another account) or Try again reads it again. A page of older games asked under an earlier
   * read is dropped when it lands, so it never puts back the rows of a list read since (#6533).
   */
  const onlineRead = useRef(0);
  /** R768000: the list's place, taken as a replay opens. */
  const { box, remember } = useKeptScroll(open !== null);
  /** R9056000: the online game the address names, and the one already answered. */
  const wanted = wantedReplay(useSearch());
  const answeredLink = useRef<string | null>(null);

  useEffect(() => {
    const made = hostFactory();
    host.current = made;
    let canceled = false;
    readDevice(made).then(
      (read) => {
        if (canceled) return;
        setLookup(() => read.lookup);
        setPractice({ kind: "ready", rows: read.replays, next: null, loadingMore: false, moreFailed: null });
      },
      (cause: unknown) => {
        if (!canceled) setPractice({ kind: "failed", ...readFailureOf(cause) });
      },
    );
    return () => {
      canceled = true;
      host.current = null;
      made.dispose();
    };
  }, [hostFactory, practiceRound]);

  useEffect(() => {
    if (token === null) return;
    onlineRead.current += 1;
    let canceled = false;
    getReplays(token).then(
      (list) => {
        if (!canceled) setOnline({ kind: "ready", rows: list.replays, next: list.nextBefore, loadingMore: false, moreFailed: null });
      },
      (cause: unknown) => {
        if (!canceled) setOnline({ kind: "failed", ...readFailureOf(cause) });
      },
    );
    return () => {
      canceled = true;
    };
  }, [token, onlineRound]);

  const loadMore = (): void => {
    if (token === null || online.kind !== "ready" || online.next === null || online.loadingMore) return;
    const shown = online;
    const read = onlineRead.current;
    setOnline({ ...shown, loadingMore: true, moreFailed: null });
    getReplays(token, shown.next).then(
      (list) => {
        if (read !== onlineRead.current) return;
        setOnline({ kind: "ready", rows: [...shown.rows, ...list.replays], next: list.nextBefore, loadingMore: false, moreFailed: null });
      },
      (cause: unknown) => {
        if (read !== onlineRead.current) return;
        setOnline({ ...shown, loadingMore: false, moreFailed: messageOf(cause) });
      },
    );
  };

  const show = (opened: Open): void => {
    // R9056000: a replay the player opened first is not replaced when the link's list lands.
    answeredLink.current = wanted;
    remember();
    setOpen(opened);
  };
  const openPractice = (row: PracticeReplayListing): void => {
    // R5125000: an Infinite Assault fight names its enemy on the enemy's hero.
    const opponentLabel = row.assault === undefined ? t("AI") : t(row.assault.enemy);
    if (host.current !== null) show({ key: `practice-${String(row.game)}`, source: practiceReplaySource(host.current, row), practice: true, opponentLabel });
  };
  const openOnline = (row: OnlineReplayListing): void => {
    if (token !== null) show({ key: `online-${row.matchId}`, source: onlineReplaySource(row), matchId: row.matchId, opponentLabel: opponentName(row) });
  };
  const leave = (): void => {
    setOpen(null);
    // R9056000: the link is done with, so following it again opens the game again.
    if (wanted !== null) navigate(paths.replays, { replace: true, force: true });
  };

  // R9056000: the first list read answers the link, found or not, so Show older games starts nothing.
  const watch = useRef(openOnline);
  useLayoutEffect(() => {
    watch.current = openOnline;
  });
  useEffect(() => {
    if (wanted === null) {
      answeredLink.current = null;
      return;
    }
    if (token === null || online.kind !== "ready" || answeredLink.current === wanted) return;
    answeredLink.current = wanted;
    const row = online.rows.find((entry) => entry.matchId === wanted);
    if (row !== undefined && unavailableText(row.unavailable) === null) watch.current(row);
  }, [wanted, token, online]);

  if (agreeing && consentOwed) {
    return (
      <ConsentPrompt
        token={account.token}
        me={account.me}
        onAnswered={() => {
          setAnsweredBy(account.me.profile.id);
          setAgreeing(false);
        }}
      />
    );
  }

  if (open !== null) {
    const practice = "source" in open && open.practice === true;
    return (
      <CatalogContext.Provider value={lookup}>
        <FullArtOwned owned={FULL_ART_GATED && !practice ? NO_FULL_ART : "every"}>
          {/* R4619000: Back means the replay's corner arrow; first, so what the replay opens is a layer above it. */}
          <BackLayer onClose={leave} />
          {/* This screen does not wait for the module (#778), and the board's cards are faces it works out. */}
          <WhenEngineReady fallback={<Skeleton variant="panel" label={t("Loading the replay…")} />}>
            {() =>
              "duos" in open ? (
                <DuosReplayPlayer key={open.key} steps={open.duos} back={<DuosReplayBack onLeave={leave} />} />
              ) : (
                <ReplayPlayer
                  key={open.key}
                  source={open.source}
                  onLeave={leave}
                  {...(open.opponentLabel === undefined ? {} : { opponentLabel: open.opponentLabel })}
                  {...(open.matchId === undefined ? {} : { actions: <ShareWithFriend matchId={open.matchId} /> })}
                />
              )
            }
          </WhenEngineReady>
        </FullArtOwned>
      </CatalogContext.Provider>
    );
  }

  return (
    // R7362001
    <div className="app-shell tavern replays one-screen" data-testid={replaysTestid.root}>
      <BackLink title={t("Replays")}>
        <OpenReplayJson ready={lookup !== null} onOpen={show} onFailed={setFileFailed} />
      </BackLink>
      <div ref={box} className="one-screen__body one-screen__stack replays__body">
        {fileFailed === null ? null : (
          <p role="alert" className="notice replays__file-failed" data-testid={replaysTestid.openFailed}>
            {replayFailureText(fileFailed)}
          </p>
        )}

        <section className="replays__section" aria-labelledby="replays-practice-heading">
          <h2 id="replays-practice-heading" className="section-heading">{t("Practice games on this device")}</h2>
          {practice.kind === "loading" ? (
            <Skeleton variant="rows" label={t("Loading the games kept on this device…")} />
          ) : null}
          {practice.kind === "failed" ? (
            <LoadFailed
              what={t("The games on this device didn't load.")}
              failure={practice}
              testId={replaysTestid.practiceError}
              retryTestId={replaysTestid.practiceRetry}
              onRetry={() => {
                setPractice({ kind: "loading" });
                setPracticeRound((before) => before + 1);
              }}
            />
          ) : null}
          {practice.kind === "ready" && practice.rows.length === 0 ? (
            <EmptyState
              text={t("Finish a practice game and it is kept here.")}
              testId={replaysTestid.noPractice}
              action={{ label: t("Play against the AI"), to: paths.practice }}
            />
          ) : null}
          {practice.kind === "ready" && practice.rows.length > 0 ? (
            <ul className="replays__list">
              {practice.rows.map((row) => {
                const why = unavailableText(row.unavailable);
                return (
                  <li key={row.game} className="replays__row" data-testid={replaysTestid.practice(row.game)}>
                    <span className="replays__what">
                      <strong>{t(RESULT_WORDS[row.result])}</strong> · {practiceKind(row)} ·{" "}
                      {turnsText(row.turns)} ·{" "}
                      <span className="replays__when">{formatDateTime(row.endedAt, { dateStyle: "medium", timeStyle: "short" })}</span>
                      {why === null ? null : <span className="replays__why"> · {why}</span>}
                    </span>
                    {/* R7362001: Watch last, R1141000's Download JSON just before it. */}
                    <div className="replays__actions">
                      {why === null ? (
                        <DownloadJson
                          testKey={`practice-${String(row.game)}`}
                          game={practiceGame(row)}
                          open={() => (host.current === null ? null : practiceReplaySource(host.current, row))}
                        />
                      ) : null}
                      <button type="button" onClick={() => openPractice(row)} disabled={why !== null}>
                        {t("Watch")}
                      </button>
                    </div>
                  </li>
                );
              })}
            </ul>
          ) : null}
        </section>

        <section className="replays__section" aria-labelledby="replays-online-heading">
          <h2 id="replays-online-heading" className="section-heading">{t("Online games")}</h2>
          {account.kind === "loading" ? <Skeleton variant="panel" label={t("Checking your account…")} /> : null}
          {account.kind === "anonymous" ? (
            // R7362001
            <EmptyState
              text={t("Sign in to watch your online games again.")}
              testId={replaysTestid.signIn}
              action={{ label: t("Sign in"), to: paths.login, testId: replaysTestid.signInAction }}
            />
          ) : null}
          {account.kind === "error" ? (
            <LoadFailed
              what={t("Your account didn't load.")}
              failure={account}
              onRetry={() => {
                account.retry?.();
              }}
              testId={replaysTestid.accountError}
              retryTestId={replaysTestid.accountRetry}
            />
          ) : null}
          {consentOwed ? (
            <p data-testid={replaysTestid.consent}>
              {t("Agree to the Terms of service and the Privacy policy to see your online games.")}{" "}
              <button type="button" onClick={() => setAgreeing(true)}>
                {t("Continue")}
              </button>
            </p>
          ) : null}
          {token === null ? null : (
            // #936 B59: the replays friends shared with this account are listed on Play together.
            <p>
              <a href={sharedWithMePath()} data-testid={replaysTestid.sharedWithMe} onClick={followInApp(sharedWithMePath())}>
                {t("Shared with me")}
                <ArrowIcon direction="forward" />
              </a>
            </p>
          )}
          {token !== null && online.kind === "loading" ? (
            <Skeleton variant="rows" label={t("Loading your online games…")} />
          ) : null}
          {token !== null && online.kind === "failed" ? (
            <LoadFailed
              what={t("Your online games didn't load.")}
              failure={online}
              testId={replaysTestid.onlineError}
              retryTestId={replaysTestid.onlineRetry}
              onRetry={() => {
                setOnline({ kind: "loading" });
                setOnlineRound((before) => before + 1);
              }}
            />
          ) : null}
          {token !== null && online.kind === "ready" && online.rows.length === 0 ? (
            <EmptyState
              text={t("No online game of yours is kept. A game is kept for a while after it ends.")}
              testId={replaysTestid.noOnline}
              action={{ label: t("Find a match"), to: paths.play }}
            />
          ) : null}
          {token !== null && online.kind === "ready" && online.rows.length > 0 ? (
            <>
              <ul className="replays__list">
                {online.rows.map((row) => {
                  const why = unavailableText(row.unavailable);
                  const opponent = opponentName(row);
                  const sides = automatedSides(row);
                  return (
                    <li key={row.matchId} className="replays__row" data-testid={replaysTestid.online(row.matchId)}>
                      <span className="replays__what">
                        <strong>{t(RESULT_WORDS[row.result])}</strong>
                        <AutomatedBadge automated={sides.own} owner={ownName} /> · <ProfileFace face={row.opponent.face} size="list" />{" "}
                        {t("vs {opponent}", { opponent })}
                        <AutomatedBadge automated={sides.other} owner={row.opponent.username} />
                        {row.mode === null ? null : <> · {t(MODE_WORDS[row.mode])}</>}
                        {row.format === undefined ? null : (
                          <>
                            {" "}
                            <FormatBadge format={row.format} testid={replaysTestid.format(row.matchId)} />
                          </>
                        )}{" "}
                        · {turnsText(row.turns)} ·{" "}
                        <span className="replays__when">{formatDateTime(row.endedAt, { dateStyle: "medium", timeStyle: "short" })}</span>
                        {why === null ? null : <span className="replays__why"> · {why}</span>}
                      </span>
                      <div className="replays__actions">
                        {/* #936 B59: a game that can be watched can be shared with a friend. */}
                        {why === null ? <ShareWithFriend matchId={row.matchId} /> : null}
                        {why === null ? (
                          <DownloadJson
                            testKey={`online-${row.matchId}`}
                            game={onlineGame(row)}
                            open={() => (token === null ? null : onlineReplaySource(row))}
                          />
                        ) : null}
                        <button type="button" onClick={() => openOnline(row)} disabled={why !== null}>
                          {t("Watch")}
                        </button>
                      </div>
                    </li>
                  );
                })}
              </ul>
              {online.next === null ? null : (
                <>
                  <button type="button" data-testid={replaysTestid.more} onClick={loadMore} disabled={online.loadingMore}>
                    {online.loadingMore ? t("Loading…") : t("Show older games")}
                  </button>
                  {online.moreFailed === null ? null : (
                    <span role="alert" className="replays__why" data-testid={replaysTestid.moreFailed}>
                      {" "}
                      {t(online.moreFailed)}
                    </span>
                  )}
                </>
              )}
            </>
          ) : null}
        </section>
      </div>
    </div>
  );
}

export default ReplaysRoute;
