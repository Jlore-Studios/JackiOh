// R6080000: find a player by username, then list the chosen account's matches, newest first. Every read
// is sent from a dev's own submit or click, never from an effect or a `revision` move: each answered
// lookup writes an audit row on the server, and StrictMode runs an effect twice in development builds.
// An answer a newer search or choice has overtaken is dropped, as the Audit's Older is. A kept match's Open
// shows its replay in place of the tab's body (R6024000, the replay read is the dev's own click too); Back
// shows the body again as it was, with the same state, and reads nothing.

import { useId, useRef, useState, type FormEvent, type ReactElement } from "react";

import { messageOf, type AdminApi } from "./api.ts";
import { useAuthLoss } from "./authLoss.ts";
import { Game, type Opened } from "./Game.tsx";
import { shown, when } from "./section.ts";
import { testids } from "./testids.ts";
import type { AdminPlayer, AdminPlayerMatch, MatchOpponent, PlayersResponse } from "./types.ts";
import { USERNAME_MIN_LENGTH } from "./wire.ts";

function opponentName(opponent: MatchOpponent): string {
  if (opponent.username === "") return "an account that is gone";
  return opponent.kind === "bot" ? `${opponent.username} (bot)` : opponent.username;
}

const graphemes = new Intl.Segmenter(undefined, { granularity: "grapheme" });

/** R6080000's short-base refusal, read the way `name_search` reads it: the trimmed input, NFKC, the base
 * before the last `#`, counted in grapheme clusters. The longer refusals stay the server's alone. */
function baseLongEnough(name: string): boolean {
  const read = name.trim().normalize("NFKC");
  const hash = read.lastIndexOf("#");
  const base = hash === -1 ? read : read.slice(0, hash);
  return [...graphemes.segment(base)].length >= USERNAME_MIN_LENGTH;
}

/** `initialName` only fills the search box (a Live seat's link, #6080): nothing is sent until a submit. */
export function Players({ api, initialName = "" }: { api: AdminApi; initialName?: string }): ReactElement {
  const ids = useId();
  const [name, setName] = useState(initialName);
  const [found, setFound] = useState<PlayersResponse | null>(null);
  const [chosen, setChosen] = useState<AdminPlayer | null>(null);
  const [matches, setMatches] = useState<AdminPlayerMatch[] | null>(null);
  const [next, setNext] = useState<string | null>(null);
  const [listing, setListing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [opened, setOpened] = useState<Opened | null>(null);
  // Each search and each choice of account starts a generation; an answer from an older one is dropped.
  const searchGeneration = useRef(0);
  const matchesGeneration = useRef(0);
  const reportAuthLoss = useAuthLoss();

  const ready = baseLongEnough(name);

  const search = (event: FormEvent<HTMLFormElement>): void => {
    event.preventDefault();
    if (!ready) return;
    searchGeneration.current += 1;
    matchesGeneration.current += 1;
    const my = searchGeneration.current;
    setChosen(null);
    setMatches(null);
    setNext(null);
    setListing(false);
    api.players(name).then(
      (answer) => {
        if (searchGeneration.current !== my) return;
        setFound(answer);
        setError(null);
      },
      (cause: unknown) => {
        if (searchGeneration.current !== my || reportAuthLoss(cause)) return;
        setFound(null);
        setError(messageOf(cause));
      },
    );
  };

  const list = (player: AdminPlayer, before?: string): void => {
    if (before === undefined) matchesGeneration.current += 1;
    const my = matchesGeneration.current;
    if (before === undefined) {
      setChosen(player);
      setMatches(null);
      setNext(null);
    }
    setListing(true);
    api.playerMatches(player.profileId, before).then(
      (page) => {
        if (matchesGeneration.current !== my) return;
        setListing(false);
        setMatches((previous) => (before === undefined ? page.matches : [...(previous ?? []), ...page.matches]));
        setNext(page.nextBefore);
        setError(null);
      },
      (cause: unknown) => {
        if (matchesGeneration.current !== my || reportAuthLoss(cause)) return;
        setListing(false);
        setError(messageOf(cause));
      },
    );
  };

  // The tab stays mounted while a replay shows, so Back finds its pages, cursor and chosen account as left.
  if (opened !== null) {
    return (
      <section data-testid={testids.players} aria-labelledby={`${ids}-heading`}>
        <h2 id={`${ids}-heading`}>Players</h2>
        <Game
          api={api}
          opened={opened}
          back={() => {
            setOpened(null);
          }}
        />
      </section>
    );
  }

  return (
    <section data-testid={testids.players} aria-labelledby={`${ids}-heading`}>
      <h2 id={`${ids}-heading`}>Players</h2>
      <form className="row" onSubmit={search}>
        <label htmlFor={`${ids}-name`}>Username</label>
        <input
          id={`${ids}-name`}
          data-testid={testids.playersName}
          value={name}
          onChange={(event) => {
            setName(event.target.value);
          }}
        />
        <button type="submit" data-testid={testids.playersSearch} disabled={!ready}>
          Search
        </button>
      </form>
      <p className="note">
        The start of a username, case ignored, or a whole one with its tag (Max#2). Each search is audited.
        {ready ? null : <span>{` Type at least ${USERNAME_MIN_LENGTH} characters of the username.`}</span>}
      </p>
      {error === null ? null : (
        <p className="error" data-testid={testids.playersError}>
          {error}
        </p>
      )}
      {found === null ? null : found.players.length === 0 ? (
        <p>No account has a username starting with that.</p>
      ) : (
        <div className="scroll">
          <table>
            <thead>
              <tr>
                <th scope="col">Username</th>
                <th scope="col">Profile id</th>
                <th scope="col">Created</th>
                <th scope="col">Last seen</th>
                <th scope="col">Constructed</th>
                <th scope="col">Random</th>
                <th scope="col">Banned</th>
              </tr>
            </thead>
            <tbody>
              {found.players.map((player) => (
                <tr
                  key={player.profileId}
                  data-testid={testids.playerRow}
                  data-profile-id={player.profileId}
                  data-banned={String(player.banned)}
                  aria-selected={chosen?.profileId === player.profileId}
                >
                  <td>
                    <button
                      type="button"
                      data-testid={testids.playerChoose}
                      onClick={() => {
                        list(player);
                      }}
                    >
                      {player.username}
                    </button>
                  </td>
                  <td>
                    <code>{player.profileId}</code>
                  </td>
                  <td>{when(player.createdAt)}</td>
                  <td>{player.lastSeenAt === null ? "Never" : when(player.lastSeenAt)}</td>
                  <td>{shown(player.rating.constructed.rating)}</td>
                  <td>{shown(player.rating.random.rating)}</td>
                  <td>{player.banned ? "Banned" : "No"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {found?.more === true ? (
        <p className="note" data-testid={testids.playersMore}>
          More accounts match: type more of the name.
        </p>
      ) : null}
      {chosen === null ? null : (
        <div data-testid={testids.playerMatches}>
          <h3>{chosen.username}&apos;s matches</h3>
          {matches === null ? (
            <p>…</p>
          ) : matches.length === 0 ? (
            <p>No finished matches.</p>
          ) : (
            <div className="scroll">
              <table>
                <thead>
                  <tr>
                    <th scope="col">Match id</th>
                    <th scope="col">Mode</th>
                    <th scope="col">Against</th>
                    <th scope="col">Result</th>
                    <th scope="col">Ended</th>
                    <th scope="col">Turns</th>
                    <th scope="col">Log</th>
                    <th scope="col">Replay</th>
                  </tr>
                </thead>
                <tbody>
                  {matches.map((match) => (
                    <tr
                      key={match.matchId}
                      data-testid={testids.playerMatchRow}
                      data-match-id={match.matchId}
                      data-log-kept={String(match.logKept)}
                    >
                      <td>
                        <code>{match.matchId}</code>
                      </td>
                      <td>{match.mode ?? "—"}</td>
                      <td>{opponentName(match.opponent)}</td>
                      <td>{match.result}</td>
                      <td>{when(match.endedAt)}</td>
                      <td>{match.turns}</td>
                      <td>{match.logKept ? "Kept" : "Purged"}</td>
                      <td>
                        {match.logKept ? (
                          <button
                            type="button"
                            data-testid={testids.playerMatchOpen}
                            onClick={() => {
                              setOpened({ kind: "replay", matchId: match.matchId, names: [] });
                            }}
                          >
                            Open
                          </button>
                        ) : null}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          {next === null ? null : (
            <div className="row">
              <button
                type="button"
                data-testid={testids.playerMatchesOlder}
                disabled={listing}
                onClick={() => {
                  list(chosen, next);
                }}
              >
                Older
              </button>
            </div>
          )}
        </div>
      )}
    </section>
  );
}
