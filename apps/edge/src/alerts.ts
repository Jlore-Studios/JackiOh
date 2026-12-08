// #3618: the Worker's notice when it cannot reach the game server, matching `crates/server/src/alerts.rs`
// (title, labels, email, idempotency key): a server that cannot boot tells nobody itself. Operational, so no
// SPEC row, as #3595. One event, `server.unreachable`, told two optional ways:
// - An issue in `ALERT_REPO` (`CREATE_ISSUES_TOKEN`). The repo is public, so it never holds the alert's
//   fields. While open, the next notice comments; once closed, the next opens another.
// - An email via Resend to `ALERT_EMAILS` with every field, sent unless a comment carried the notice.
//   `emailKey` caps it at one per new issue or per site a day, sparing the sign-in mail's 100 a day.
// When to tell is `Server`'s call (index.ts). A failed notice is only logged, so it cannot loop.

import type { ServerSettings } from "./routing.ts";

/** `alerts.rs`' `alert.event`. */
export const UNREACHABLE_EVENT = "server.unreachable";

/** Restates crates/server/src/config.rs's `BUG_REPORT_REPO_DEFAULT` (the Worker cannot import it); the six below restate its same-named constants, and alerts.test.ts holds all seven equal. */
export const ALERT_REPO = "Jlore-Studios/JackiOh";

/** `BUG_REPORT_API_URL`. */
export const GITHUB_API_URL = "https://api.github.com";

export const ALERT_ISSUE_LABELS = ["architecture", "human"];

export const ALERT_EMAIL_API_URL = "https://api.resend.com/emails";

export const ALERT_EMAIL_FROM = "JackiOh alerts <no-reply@jackioh.com>";

/** Least time between two notices. */
export const ALERT_WINDOW_MS = 60 * 60 * 1000;

export const ALERT_TIMEOUT_MS = 10_000;

/** GitHub rejects a request with no `User-Agent`. */
export const ALERT_USER_AGENT = "jackioh-worker";

const UNNAMED_SITE = "an unnamed site";

/** Resend kept the key: already emailed. */
const RESEND_CONFLICT = 409;

/** `fields` go in the email, never the issue; `at` is epoch ms. */
export interface Alert {
  fields: Record<string, string>;
  at: number;
}

export type AlertSettings = Pick<
  ServerSettings,
  "PUBLIC_ORIGINS" | "DEPLOYED_COMMIT" | "CREATE_ISSUES_TOKEN" | "ALERT_RESEND_API_KEY" | "ALERT_EMAILS"
>;

/** `alerts.rs`' `Issue`. */
export type Issue =
  | { kind: "notFiled" }
  | { kind: "opened"; url: string }
  | { kind: "commented"; url: string }
  | { kind: "failed" };

/**
 * As `env.rs`' `parse_alert_emails`. A bad entry is dropped and only counted in the warning: the addresses
 * are a secret, since the repository is public.
 */
export function parseAlertEmails(value: string | undefined): string[] {
  const entries = (value ?? "")
    .split(",")
    .map((entry) => entry.trim())
    .filter((entry) => entry !== "");
  const addresses = entries.filter((entry) => {
    if (/\s/u.test(entry)) return false;
    const at = entry.indexOf("@");
    if (at <= 0) return false;
    const domain = entry.slice(at + 1);
    return domain.includes(".") && !domain.includes("@");
  });
  if (addresses.length < entries.length) {
    console.warn(
      `ALERT_EMAILS: ${entries.length - addresses.length} of ${entries.length} entries are not email addresses and were left out`,
    );
  }
  return addresses;
}

/** A token, or a Resend key and an address (either alone works, as the server's). */
export function canTell(settings: AlertSettings): boolean {
  if (nonEmpty(settings.CREATE_ISSUES_TOKEN) !== undefined) return true;
  return nonEmpty(settings.ALERT_RESEND_API_KEY) !== undefined && parseAlertEmails(settings.ALERT_EMAILS).length > 0;
}

function nonEmpty(value: string | undefined): string | undefined {
  const trimmed = value?.trim();
  return trimmed === "" ? undefined : trimmed;
}

/** #4009: `/\/+$/` scans super-linearly on a long slash run. */
function stripTrailingSlashes(host: string): string {
  let end = host.length;
  // Stryker disable next-line ConditionalExpression,EqualityOperator: charCodeAt(-1) is NaN, never a slash, so the loop stops at 0 either way; the bound stays so no slip in the slash test can spin the Worker.
  while (end > 0 && host.charCodeAt(end - 1) === 0x2f) end--;
  return host.slice(0, end);
}

/** The first origin's host (`alerts.rs`' `site_of`). */
export function siteOf(origins: string | undefined): string {
  const entries = (origins ?? "").split(",");
  // Stryker disable next-line OptionalChaining,StringLiteral: split answers one item at least, so [0] is a string; the ?. and the ?? "" are there for noUncheckedIndexedAccess.
  const first = entries[0]?.trim() ?? "";
  if (first === "") return UNNAMED_SITE;
  const at = first.indexOf("://");
  const host = at === -1 ? first : first.slice(at + 3);
  return stripTrailingSlashes(host);
}

/** The next notice searches for it: one open issue per site. */
export function issueTitle(site: string): string {
  return `Patch: alert ${UNREACHABLE_EVENT} on ${site}`;
}

const MEANING =
  "The Worker could not start the game server or got no answer from it: a boot that failed (`release` exits on a " +
  "failed migration or catalog seed), a boot slower than the Worker's wait (`START_WAIT_MS`), or the daily " +
  "`/readyz` check failing. Nobody can play until it is fixed (docs/deploy-cloudflare.md, \"The server will not start\").";

function when(build: string | undefined, alert: Alert): string {
  return `${new Date(alert.at).toISOString()} on build \`${build ?? "unknown"}\``;
}

/** Public: names no field of the alert. */
export function issueBody(site: string, build: string | undefined, alert: Alert): string {
  return (
    `The Worker for \`${site}\` raised the alert \`${UNREACHABLE_EVENT}\` at ${when(build, alert)}.\n\n${MEANING}\n\n` +
    `Its details went by email to the owners (\`ALERT_EMAILS\`) and are in the Worker's logs ` +
    `(Workers & Pages, the site's Worker, Logs, \`${UNREACHABLE_EVENT}\`). The repository is public, so ` +
    `this issue holds none of them.\n\n` +
    `While this issue is open, the alert recurring adds a comment here, at most once an hour, and sends no email. ` +
    `Close it once it is handled: the next one opens a new issue and emails again (\`apps/edge/src/alerts.ts\`, #3618).`
  );
}

/** Public, as the issue is. */
export function commentOf(build: string | undefined, alert: Alert): string {
  return `Seen again at ${when(build, alert)}.`;
}

function issueLineOf(issue: Issue): string {
  switch (issue.kind) {
    case "opened":
      return `Issue: ${issue.url}`;
    case "commented":
      return `Issue (open already): ${issue.url}`;
    case "notFiled":
      return "Issue: none (no CREATE_ISSUES_TOKEN)";
    case "failed":
      return "Issue: GitHub failed, see `alert.issue.failed` in the Worker's logs";
  }
}

/** Private, so it holds every field. */
export function emailOf(
  site: string,
  build: string | undefined,
  alert: Alert,
  issue: Issue,
): { subject: string; text: string } {
  const subject = `JackiOh alert on ${site}: ${UNREACHABLE_EVENT}`;
  const issueLine = issueLineOf(issue);
  const entries = Object.entries(alert.fields);
  const details = entries.length === 0 ? "  (none)\n" : entries.map(([name, value]) => `  ${name}: ${value}\n`).join("");
  const text =
    `The Worker for ${site} raised the alert ${UNREACHABLE_EVENT} at ${when(build, alert)}.\n\n${MEANING}\n\n` +
    `${issueLine}\n\nDetails:\n${details}\n` +
    `The Worker's logs hold every line: Workers & Pages, the site's Worker, Logs, ${UNREACHABLE_EVENT}.\n`;
  return { subject, text };
}

/**
 * Resend keeps it a day: one email per new issue, else per site per UTC day (`alerts.rs`' `email_key`).
 * Without it a boot loop GitHub cannot record would spend the sign-in mail's 100 a day.
 */
export function emailKey(site: string, alert: Alert, issue: Issue): string {
  if (issue.kind === "opened") return `jackioh-alert/${site}/${UNREACHABLE_EVENT}/${issue.url}`;
  return `jackioh-alert/${site}/${UNREACHABLE_EVENT}/${new Date(alert.at).toISOString().slice(0, 10)}`;
}

/** A thrown `Error` names the status, never the token. */
async function github(token: string, path: string, body?: unknown): Promise<unknown> {
  const response = await fetch(`${GITHUB_API_URL}${path}`, {
    method: body === undefined ? "GET" : "POST",
    headers: {
      authorization: `Bearer ${token}`,
      accept: "application/vnd.github+json",
      "user-agent": ALERT_USER_AGENT,
      "x-github-api-version": "2022-11-28",
      ...(body === undefined ? {} : { "content-type": "application/json" }),
    },
    // Stryker disable next-line ConditionalExpression: JSON.stringify(undefined) is undefined, and fetch takes an undefined body as none.
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    signal: AbortSignal.timeout(ALERT_TIMEOUT_MS),
  });
  if (!response.ok) throw new Error(`GitHub answered ${response.status}`);
  return await response.json();
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function urlOf(answer: unknown): string {
  return isRecord(answer) && typeof answer.html_url === "string" ? answer.html_url : "";
}

/** Never raises: a failure is logged. */
async function fileIssue(token: string, site: string, build: string | undefined, alert: Alert): Promise<Issue> {
  try {
    const title = issueTitle(site);
    const query = new URLSearchParams({
      q: `repo:${ALERT_REPO} is:issue is:open in:title "${title}"`,
      per_page: "10",
    });
    const found = await github(token, `/search/issues?${query.toString()}`);
    // Stryker disable next-line ArrayDeclaration: an item that is no record is never the open issue, so a fallback holding a string finds none, as [] does.
    const items = isRecord(found) && Array.isArray(found.items) ? (found.items as unknown[]) : [];
    // The search matches words, not exact titles.
    const open = items.find((item) => isRecord(item) && item.title === title);
    let issue: Issue;
    if (isRecord(open)) {
      if (typeof open.number !== "number") throw new Error("GitHub answered an issue with no number");
      await github(token, `/repos/${ALERT_REPO}/issues/${open.number}/comments`, { body: commentOf(build, alert) });
      issue = { kind: "commented", url: typeof open.html_url === "string" ? open.html_url : "" };
    } else {
      const created = await github(token, `/repos/${ALERT_REPO}/issues`, {
        title,
        body: issueBody(site, build, alert),
        labels: ALERT_ISSUE_LABELS,
      });
      issue = { kind: "opened", url: urlOf(created) };
    }
    console.info("alert.filed", issue);
    return issue;
  } catch (error) {
    console.error("alert.issue.failed", error instanceof Error ? error.message : String(error));
    return { kind: "failed" };
  }
}

/** Never raises: a failure is logged. */
async function sendEmail(
  key: string,
  to: string[],
  site: string,
  build: string | undefined,
  alert: Alert,
  issue: Issue,
): Promise<void> {
  try {
    const { subject, text } = emailOf(site, build, alert, issue);
    const response = await fetch(ALERT_EMAIL_API_URL, {
      method: "POST",
      headers: {
        authorization: `Bearer ${key}`,
        "user-agent": ALERT_USER_AGENT,
        "content-type": "application/json",
        "idempotency-key": emailKey(site, alert, issue),
      },
      body: JSON.stringify({ from: ALERT_EMAIL_FROM, to, subject, text }),
      signal: AbortSignal.timeout(ALERT_TIMEOUT_MS),
    });
    if (response.ok) console.info("alert.emailed", to.length);
    else if (response.status === RESEND_CONFLICT) console.info("alert.email.repeat");
    else console.error("alert.email.failed", response.status);
  } catch (error) {
    console.error("alert.email.failed", error instanceof Error ? error.message : String(error));
  }
}

/** The fields go to the log first, which the issue points to. Never rejects. */
export async function tell(settings: AlertSettings, alert: Alert): Promise<void> {
  console.error(UNREACHABLE_EVENT, alert.fields);
  const site = siteOf(settings.PUBLIC_ORIGINS);
  const build = nonEmpty(settings.DEPLOYED_COMMIT);
  const token = nonEmpty(settings.CREATE_ISSUES_TOKEN);
  const issue: Issue = token === undefined ? { kind: "notFiled" } : await fileIssue(token, site, build, alert);
  if (issue.kind === "commented") return;
  const key = nonEmpty(settings.ALERT_RESEND_API_KEY);
  const to = parseAlertEmails(settings.ALERT_EMAILS);
  if (key !== undefined && to.length > 0) await sendEmail(key, to, site, build, alert, issue);
}
