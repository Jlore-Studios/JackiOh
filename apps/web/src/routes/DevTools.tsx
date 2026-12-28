// The Dev tools panel (SPEC §14.10, R1300000): a dev account moves its own economy by hand, to try
// each part on staging and production. The quest tools (§14.9, #1304) give or complete a quest; the
// bar tools (§14.5, R1310003) fill a token bar so it pays its token at once.
// R3156000: the Dev button (`DevButton.tsx`) opens it in a dialog; and
// R3156001's Unlock all cosmetics grants every cosmetic the fill does, and nothing else.
// R7327000: the tools in headed sections, each with its own answer line; the Danger zone's clears ask once,
// inline, before they run (R3221000).
// R9898000: the Accounts section marks another account, by username, as synthetic or clears the mark.
// The server decides (CLAUDE.md rule 7): the button shows only when `/api/auth/me` says `isDev`;
// every button sends its request as typed (a non-empty amount as `Number(text)`), and each dev route
// checks `DEV_PROFILE_IDS` itself.

import { useEffect, useId, useRef, useState, type ReactElement, type ReactNode } from "react";

import { SHIPPED_SETS, type SetName } from "@jackioh/shared";
import { announceWallet } from "../economy/wallet.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { t } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";
import {
  devClear,
  devCompleteQuest,
  devFill,
  devFillBar,
  devUnlockCosmetics,
  devGiveJlore,
  devGiveQuest,
  devGiveXp,
  devStatsRefresh,
  devSynthetic,
  getQuests,
  type DevBar,
  type DevClearPart,
  type QuestView,
} from "../net/api.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { clearReadCache } from "../net/readCache.ts";

/** R7327000: the panel's sections, in order. */
export const DEV_SECTIONS = ["economy", "bars", "quests", "stats", "accounts", "danger"] as const;
export type DevSection = (typeof DEV_SECTIONS)[number];

export const devToolsTestid = {
  panel: "dev-tools",
  set: "dev-tools-set",
  xp: "dev-tools-xp",
  giveXp: "dev-tools-give-xp",
  jlore: "dev-tools-jlore",
  giveJlore: "dev-tools-give-jlore",
  fill: "dev-tools-fill",
  /** R3156001: every cosmetic, nothing else. */
  unlockCosmetics: "dev-tools-unlock-cosmetics",
  fillCardBar: "dev-tools-fill-card-bar",
  fillCosmeticBar: "dev-tools-fill-cosmetic-bar",
  giveQuest: "dev-tools-give-quest",
  quest: "dev-tools-quest",
  completeQuest: "dev-tools-complete-quest",
  questsFailed: "dev-tools-quests-failed",
  /** R5274000's request. */
  fetchLive: "dev-tools-fetch-live",
  /** R9898000. */
  username: "dev-tools-username",
  markSynthetic: "dev-tools-mark-synthetic",
  clearSynthetic: "dev-tools-clear-synthetic",
  clearQuestion: "dev-tools-clear-question",
  clearCancel: "dev-tools-clear-cancel",
  clearConfirm: "dev-tools-clear-confirm",
} as const;

export function devSectionTestid(section: DevSection): string {
  return `dev-tools-section-${section}`;
}

/** A section's answer line: "Done." or the server's words. */
export function devStatusTestid(section: DevSection): string {
  return `dev-tools-status-${section}`;
}

/** The clears, each its own button (`dev-tools-clear-<part>`), in the order §14.10 lists them. */
export const DEV_CLEAR_PARTS: readonly DevClearPart[] = ["cards", "cosmetics", "jlore", "counters", "tracks", "everything"];

/** A clear's button, in a player's words. */
function clearLabel(part: DevClearPart): string {
  switch (part) {
    case "cards":
      return t("Clear cards");
    case "cosmetics":
      return t("Clear cosmetics");
    case "jlore":
      return t("Clear Jlore");
    case "counters":
      return t("Clear bars and pity");
    case "tracks":
      return t("Clear track progress");
    case "everything":
      return t("Clear everything");
  }
}

function clearQuestion(part: DevClearPart): string {
  switch (part) {
    case "cards":
      return t("Clear all your cards? This can't be undone.");
    case "cosmetics":
      return t("Clear all your cosmetics? This can't be undone.");
    case "jlore":
      return t("Clear all your Jlore? This can't be undone.");
    case "counters":
      return t("Clear your token bars and pity counters? This can't be undone.");
    case "tracks":
      return t("Clear your progress on every set track? This can't be undone.");
    case "everything":
      return t("Clear your cards, cosmetics, Jlore, bars, pity and track progress? This can't be undone.");
  }
}

/** R1310003: the token bars, each filled by its own button, in the order §14.5 lists them. */
const DEV_BARS: readonly DevBar[] = ["card", "cosmetic"];

/** R1310003: a bar's button: its testid and its words. */
function barButton(bar: DevBar): { testid: string; label: string } {
  switch (bar) {
    case "card":
      return { testid: devToolsTestid.fillCardBar, label: t("Fill the card token bar") };
    case "cosmetic":
      return { testid: devToolsTestid.fillCosmeticBar, label: t("Fill the cosmetic token bar") };
  }
}

/** After a tool that may have paid Jlore (a level, a quest) or cleared it: the pill reads the wallet again. */
const announce = (): void => {
  announceWallet();
};

/** Where a request stands: one out, answered, or refused with the server's words. */
type Answer = { kind: "working" } | { kind: "done" } | { kind: "failed"; message: string };

/** The last request and the section that sent it; nothing before the first. */
type Status = { section: DevSection; answer: Answer } | null;

/** Empty until its section sends the last request. */
function AnswerLine({ section, status }: { section: DevSection; status: Status }): ReactElement {
  const answer = status?.section === section ? status.answer : null;
  return (
    <p className="dev-tools__answer" data-testid={devStatusTestid(section)} data-answer={answer?.kind ?? "none"} role="status">
      {answer === null ? null : answer.kind === "working" ? (
        t("Working…")
      ) : answer.kind === "done" ? (
        <>
          <Icon name="check" size="sm" className="dev-tools__answer-icon" />
          {t("Done.")}
        </>
      ) : (
        <>
          <Icon name="close" size="sm" className="dev-tools__answer-icon" />
          {t(answer.message)}
        </>
      )}
    </p>
  );
}

function Section({
  section,
  title,
  status,
  children,
}: {
  section: DevSection;
  title: string;
  status: Status;
  children: ReactNode;
}): ReactElement {
  const headingId = useId();
  return (
    <section
      className={`dev-tools__section dev-tools__section--${section}`}
      aria-labelledby={headingId}
      data-testid={devSectionTestid(section)}
    >
      <h3 className="dev-tools__heading" id={headingId}>
        {title}
      </h3>
      {children}
      <AnswerLine section={section} status={status} />
    </section>
  );
}

export default function DevTools({ token }: { token: string }): ReactElement {
  const ids = useId();
  const [set, setSet] = useState<SetName>(SHIPPED_SETS[0]);
  const [xp, setXp] = useState("");
  const [jlore, setJlore] = useState("");
  const [username, setUsername] = useState("");
  const [status, setStatus] = useState<Status>(null);
  const working = status?.answer.kind === "working";
  const xpReady = xp.trim() !== "";
  const jloreReady = jlore.trim() !== "";
  const usernameReady = username.trim() !== "";
  const [held, setHeld] = useState<QuestView[]>([]);
  // R7364000: never "None held" over a failed read.
  const [heldFailure, setHeldFailure] = useState<ReadFailure | null>(null);
  const [heldAttempt, setHeldAttempt] = useState(0);
  const [questId, setQuestId] = useState("");
  const chosen = held.some((quest) => quest.questId === questId) ? questId : (held[0]?.questId ?? "");
  // The clear asking, and the clear that takes the focus back once answered.
  const [asking, setAsking] = useState<DevClearPart | null>(null);
  const refocus = useRef<DevClearPart | null>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const clearButtons = useRef(new Map<DevClearPart, HTMLButtonElement>());

  // The held quests, listed again each time a request ends, so the pick follows a give or a complete.
  useEffect(() => {
    if (working) return;
    let canceled = false;
    getQuests(token)
      .then((answer) => {
        if (canceled) return;
        setHeld(answer.quests);
        setHeldFailure(null);
      })
      .catch((cause: unknown) => {
        if (!canceled) setHeldFailure(readFailureOf(cause));
      });
    return () => {
      canceled = true;
    };
  }, [token, working, heldAttempt]);

  // R3221000: the question focuses its safe choice; answered, the focus goes back to its clear once enabled.
  useEffect(() => {
    if (asking !== null) {
      cancel.current?.focus();
      return;
    }
    const part = refocus.current;
    if (part === null || working) return;
    refocus.current = null;
    clearButtons.current.get(part)?.focus();
  }, [asking, working]);

  const run = (section: DevSection, request: () => Promise<unknown>): void => {
    if (working) return;
    setStatus({ section, answer: { kind: "working" } });
    attempt(request).then(
      () => {
        // R3206000: a tool changes cards, cosmetics, tracks, quests and Jlore, which no answer carries
        // into what is kept, so nothing kept stays fresh: the quests read below must reach the server.
        clearReadCache();
        setStatus({ section, answer: { kind: "done" } });
      },
      (cause: unknown) => {
        setStatus({ section, answer: { kind: "failed", message: messageOf(cause) } });
      },
    );
  };

  return (
    <div className="form-card dev-tools" data-testid={devToolsTestid.panel}>
      <p>{t("These change this account's own cards, cosmetics, Jlore, tracks and quests.")}</p>

      <div className="dev-tools__sections">
        <Section section="economy" title={t("Economy")} status={status}>
          <div className="dev-tools__row">
            <div className="dev-tools__field">
              <label htmlFor={`${ids}-set`}>{t("Set track")}</label>
              <select
                id={`${ids}-set`}
                data-testid={devToolsTestid.set}
                value={set}
                disabled={working}
                onChange={(event) => {
                  setSet(event.target.value as SetName);
                }}
              >
                {SHIPPED_SETS.map((name) => (
                  <option key={name} value={name}>
                    {t(name)}
                  </option>
                ))}
              </select>
            </div>
            <div className="dev-tools__field">
              <label htmlFor={`${ids}-xp`}>{t("XP")}</label>
              <input
                id={`${ids}-xp`}
                data-testid={devToolsTestid.xp}
                type="number"
                inputMode="numeric"
                value={xp}
                disabled={working}
                onChange={(event) => {
                  setXp(event.target.value);
                }}
              />
            </div>
            <button
              type="button"
              data-testid={devToolsTestid.giveXp}
              disabled={working || !xpReady}
              onClick={() => {
                if (!xpReady) return;
                run("economy", () => devGiveXp(token, set, Number(xp)).then(announce));
              }}
            >
              {t("Give XP")}
            </button>
          </div>

          <div className="dev-tools__row">
            <div className="dev-tools__field">
              <label htmlFor={`${ids}-jlore`}>{t("Jlore")}</label>
              <input
                id={`${ids}-jlore`}
                data-testid={devToolsTestid.jlore}
                type="number"
                inputMode="numeric"
                value={jlore}
                disabled={working}
                onChange={(event) => {
                  setJlore(event.target.value);
                }}
              />
            </div>
            <button
              type="button"
              data-testid={devToolsTestid.giveJlore}
              disabled={working || !jloreReady}
              onClick={() => {
                if (!jloreReady) return;
                run("economy", () =>
                  devGiveJlore(token, Number(jlore)).then((answer) => {
                    announceWallet(answer.jlore);
                  }),
                );
              }}
            >
              {t("Give Jlore")}
            </button>
          </div>

          <div className="dev-tools__row dev-tools__row--across">
            <button
              type="button"
              data-testid={devToolsTestid.fill}
              disabled={working}
              onClick={() => {
                run("economy", () => devFill(token));
              }}
            >
              {t("Fill collection")}
            </button>
            <button
              type="button"
              data-testid={devToolsTestid.unlockCosmetics}
              disabled={working}
              onClick={() => {
                run("economy", () => devUnlockCosmetics(token));
              }}
            >
              {t("Unlock all cosmetics")}
            </button>
          </div>
        </Section>

        <Section section="bars" title={t("Token bars")} status={status}>
          <div className="dev-tools__row">
            {DEV_BARS.map((bar) => {
              const { testid, label } = barButton(bar);
              return (
                <button
                  key={bar}
                  type="button"
                  data-testid={testid}
                  disabled={working}
                  onClick={() => {
                    run("bars", () => devFillBar(token, bar));
                  }}
                >
                  {label}
                </button>
              );
            })}
          </div>
        </Section>

        <Section section="quests" title={t("Quests")} status={status}>
          <div className="dev-tools__row">
            <button
              type="button"
              data-testid={devToolsTestid.giveQuest}
              disabled={working}
              onClick={() => {
                run("quests", () => devGiveQuest(token).then(announce));
              }}
            >
              {t("Give a quest")}
            </button>
          </div>
          <div className="dev-tools__row">
            <div className="dev-tools__field">
              <label htmlFor={`${ids}-quest`}>{t("Held quest")}</label>
              <select
                id={`${ids}-quest`}
                data-testid={devToolsTestid.quest}
                value={chosen}
                disabled={working || held.length === 0}
                onChange={(event) => {
                  setQuestId(event.target.value);
                }}
              >
                {held.length === 0 ? <option value="">{heldFailure === null ? t("None held") : t("Not loaded")}</option> : null}
                {held.map((quest) => (
                  <option key={quest.questId} value={quest.questId}>
                    {t(quest.title)}
                  </option>
                ))}
              </select>
            </div>
            <button
              type="button"
              data-testid={devToolsTestid.completeQuest}
              disabled={working || chosen === ""}
              onClick={() => {
                run("quests", () => devCompleteQuest(token, chosen).then(announce));
              }}
            >
              {t("Complete quest")}
            </button>
          </div>
          {heldFailure === null ? null : (
            <LoadFailed
              compact
              alert
              what={t("Your held quests didn't load.")}
              failure={heldFailure}
              testId={devToolsTestid.questsFailed}
              onRetry={() => {
                setHeldAttempt((before) => before + 1);
              }}
            />
          )}
        </Section>

        <Section section="stats" title={t("Statistics")} status={status}>
          <p className="dev-tools__note">{t("The card statistics load fresh on their next read, not from the copy the server keeps.")}</p>
          <div className="dev-tools__row">
            <button
              type="button"
              data-testid={devToolsTestid.fetchLive}
              disabled={working}
              onClick={() => {
                run("stats", () => devStatsRefresh(token));
              }}
            >
              {t("Fetch live")}
            </button>
          </div>
        </Section>

        <Section section="accounts" title={t("Accounts")} status={status}>
          <p className="dev-tools__note">{t("Marks an account made for testing. Only the staff see the mark.")}</p>
          <div className="dev-tools__row">
            <div className="dev-tools__field">
              <label htmlFor={`${ids}-username`}>{t("Username")}</label>
              <input
                id={`${ids}-username`}
                data-testid={devToolsTestid.username}
                type="text"
                autoComplete="off"
                autoCapitalize="none"
                spellCheck={false}
                value={username}
                disabled={working}
                onChange={(event) => {
                  setUsername(event.target.value);
                }}
              />
            </div>
            <button
              type="button"
              data-testid={devToolsTestid.markSynthetic}
              disabled={working || !usernameReady}
              onClick={() => {
                run("accounts", () => devSynthetic(token, username, true));
              }}
            >
              {t("Mark as synthetic")}
            </button>
            <button
              type="button"
              data-testid={devToolsTestid.clearSynthetic}
              disabled={working || !usernameReady}
              onClick={() => {
                run("accounts", () => devSynthetic(token, username, false));
              }}
            >
              {t("Clear the mark")}
            </button>
          </div>
        </Section>

        <Section section="danger" title={t("Danger zone")} status={status}>
          {asking === null ? (
            <div className="dev-tools__row">
              {DEV_CLEAR_PARTS.map((part) => (
                <button
                  key={part}
                  ref={(element) => {
                    if (element === null) clearButtons.current.delete(part);
                    else clearButtons.current.set(part, element);
                  }}
                  type="button"
                  className="button-danger"
                  data-testid={`dev-tools-clear-${part}`}
                  disabled={working}
                  onClick={() => {
                    setAsking(part);
                  }}
                >
                  {clearLabel(part)}
                </button>
              ))}
            </div>
          ) : (
            <div
              className="dev-tools__row dev-tools__question"
              role="alertdialog"
              aria-label={clearQuestion(asking)}
              data-testid={devToolsTestid.clearQuestion}
            >
              <p>{clearQuestion(asking)}</p>
              {/* R3221000: the safe choice first, the act last. */}
              <button
                ref={cancel}
                type="button"
                className="link-button"
                data-testid={devToolsTestid.clearCancel}
                onClick={() => {
                  refocus.current = asking;
                  setAsking(null);
                }}
              >
                {t("Cancel")}
              </button>
              <button
                type="button"
                className="button-danger"
                data-testid={devToolsTestid.clearConfirm}
                disabled={working}
                onClick={() => {
                  const part = asking;
                  refocus.current = part;
                  setAsking(null);
                  run("danger", () => devClear(token, part).then(announce));
                }}
              >
                {clearLabel(asking)}
              </button>
            </div>
          )}
        </Section>
      </div>
    </div>
  );
}
