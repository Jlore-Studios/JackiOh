// #7860: the accounts whose bot token the server disabled for its conduct, for a moderator to review. Every
// figure is the server's.

import { useCallback, useId, type ReactElement } from "react";

import { count } from "./count.ts";
import { LoadError } from "./LoadError.tsx";
import { useRead, when, type SectionProps } from "./section.ts";
import { testids } from "./testids.ts";
import type { ConductReading } from "./types.ts";

/** A share's levels arrive in per mille; shown as a percent. */
const PER_MILLE_PER_PERCENT = 10;
const PERCENT = 100;
/** A share's percent keeps one decimal. */
const PERCENT_DECIMALS = 1;

function percentOf(perMille: number): string {
  return `${count(perMille / PER_MILLE_PER_PERCENT)}%`;
}

function shareOf(value: number, of: number): string {
  if (of === 0) return "0%";
  return `${count(Number(((value * PERCENT) / of).toFixed(PERCENT_DECIMALS)))}%`;
}

/**
 * One reading in figures: a hard limit as "refused 60 / max 50", a share as "clockTurns 45% ≥ 40%" against
 * the level it reached (its watch level marked), with its count of its denominator.
 */
export function readingText(reading: ConductReading): string {
  const { signal, value, of, watch, limit, judged, level } = reading;
  if (of === null) return `${signal} ${count(value)} / max ${count(limit)}`;
  const share = `${signal} ${shareOf(value, of)} (${count(value)} of ${count(of)})`;
  const against =
    level === "breach"
      ? `≥ ${percentOf(limit)}`
      : level === "watch" && watch !== null
        ? `≥ ${percentOf(watch)} (watch)`
        : `< ${percentOf(watch ?? limit)}`;
  return `${share} ${against}${judged ? "" : ", not judged yet"}`;
}

export function Moderation({ api, revision }: SectionProps): ReactElement {
  const ids = useId();
  const read = useRead(
    useCallback(() => api.moderation(), [api]),
    revision,
  );
  const accounts = read.value?.accounts ?? null;

  return (
    <section data-testid={testids.moderation} aria-labelledby={`${ids}-heading`}>
      <h2 id={`${ids}-heading`}>Moderation</h2>
      <LoadError error={read.error} retry={read.retry} />
      {accounts === null ? (
        <p>…</p>
      ) : accounts.length === 0 ? (
        <p data-testid={testids.moderationEmpty}>No account is waiting for review.</p>
      ) : (
        <div className="scroll">
          <table>
            <thead>
              <tr>
                <th scope="col">Username</th>
                <th scope="col">Token</th>
                <th scope="col">Strikes</th>
                <th scope="col">Disabled at</th>
                <th scope="col">Reasons</th>
              </tr>
            </thead>
            <tbody>
              {accounts.map((account) => (
                <tr
                  key={account.tokenId}
                  data-testid={testids.moderationRow}
                  data-profile-id={account.profileId}
                  data-token-id={account.tokenId}
                >
                  <td>{account.username}</td>
                  <td>{account.tokenName}</td>
                  <td>{count(account.strikes)}</td>
                  <td>{when(account.disabledAt)}</td>
                  <td>
                    <ul>
                      {account.reasons.map((reason) => (
                        <li
                          key={reason.signal}
                          data-testid={testids.moderationReason}
                          data-signal={reason.signal}
                          data-level={reason.level}
                        >
                          {readingText(reason)}
                        </li>
                      ))}
                    </ul>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
