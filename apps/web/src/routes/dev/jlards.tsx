// `/dev/jlards?seed=<seed>&turn=<n>` (#10376): a game of Jlore Jlards as it stands on player turn `n`, both seats
// played to it by the fixed script below, so one address is always one board. The engine runs in the page and one
// person holds both seats, as on `/dev/hotseat`. Dev and e2e builds only.

import { useCallback, useEffect, useMemo, useState, useSyncExternalStore, type ReactElement } from "react";

import { JLARDS_EDITION } from "@jackioh/engine/config";
import type { ActionBody, CardDefs, PileView, PlayerView } from "@jackioh/shared";

import Game from "../../game/Game.tsx";
import { CatalogContext, lookupFromDefs } from "../../game/catalog.ts";
import { testid } from "../../game/contract.ts";
import { loadEnginePort, type EnginePort } from "../../game/engine.ts";
import { createHotseat, otherSeat, type HotseatSession } from "../../game/hotseat.ts";
import { messageOf } from "../../net/errors.ts";
import { navigate, paths } from "../../net/navigate.ts";
import { navTestid } from "../nav.tsx";

export const JLARDS_DEV_SEED = "42";
/** Far enough in that both sides have bought, scored and put Units down. */
export const JLARDS_DEV_TURN = 9;
/** The script gives up here: a turn is a handful of actions. */
const SCRIPT_ACTION_CAP = 2000;

/** What the script buys on a player's `n`th purchase, by pile kind. */
const SCRIPT_BUYS: readonly PileView["kind"][] = ["resource", "draft", "valor", "draft"];

export type JlardsDevParams = { seed: string; turn: number };

export function readParams(search: string): JlardsDevParams {
  const params = new URLSearchParams(search);
  const turn = Number.parseInt(params.get("turn") ?? "", 10);
  const seed = params.get("seed");
  return { seed: seed === null || seed === "" ? JLARDS_DEV_SEED : seed, turn: Number.isNaN(turn) || turn < 1 ? JLARDS_DEV_TURN : turn };
}

/** The dearest copy `legal` offers of the kind this purchase is due, or of any kind. */
function buyOf(view: PlayerView, legal: readonly ActionBody[]): ActionBody | undefined {
  const jlards = view.jlards;
  if (jlards === undefined) return undefined;
  const due = SCRIPT_BUYS[jlards.you.bought.length % SCRIPT_BUYS.length];
  const offers = legal.flatMap((body) => {
    if (body.type !== "buy" || body.radiant === true) return [];
    const pile = jlards.piles.find((entry) => entry.id === body.pile);
    return pile === undefined ? [] : [{ body, pile }];
  });
  const ofKind = offers.filter(({ pile }) => pile.kind === due);
  const best = (ofKind.length > 0 ? ofKind : offers).toSorted((a, b) => b.pile.price - a.pile.price)[0];
  return best?.body;
}

/** The script's next action: answer, buy, play, attack, end the turn. */
export function scriptedMove(view: PlayerView, legal: readonly ActionBody[]): ActionBody | undefined {
  if (view.pending !== null) return legal.find((body) => body.type === "answer");
  return (
    buyOf(view, legal) ??
    legal.find((body) => body.type === "play") ??
    legal.find((body) => body.type === "attack") ??
    legal.find((body) => body.type === "endTurn")
  );
}

export function sessionAt(port: EnginePort, params: JlardsDevParams): HotseatSession {
  const session = createHotseat({ seed: params.seed, decks: [[], []], engine: port, jlards: { edition: JLARDS_EDITION } });
  for (let actions = 0; actions < SCRIPT_ACTION_CAP; actions += 1) {
    const view = session.view();
    if (view.result !== null || (view.turn >= params.turn && view.pending === null)) break;
    if (view.pending === null && view.active !== session.seat) {
      session.setSeat(view.active);
      continue;
    }
    const move = scriptedMove(view, session.legal());
    if (move === undefined) throw new Error(`the script has no move on turn ${String(view.turn)}`);
    const { error } = session.dispatch(move);
    if (error !== undefined) throw new Error(`the script's ${move.type} was refused: ${error}`);
  }
  const view = session.view();
  if (view.pending === null) session.setSeat(view.active);
  return session;
}

function Table({ session, defs }: { session: HotseatSession; defs: CardDefs }): ReactElement {
  const store = useMemo(() => {
    let version = 0;
    return {
      subscribe: (onChange: () => void) =>
        session.subscribe(() => {
          version += 1;
          onChange();
        }),
      snapshot: () => version,
    };
  }, [session]);
  useSyncExternalStore(store.subscribe, store.snapshot);
  const [error, setError] = useState<string | null>(null);
  const lookup = useMemo(() => lookupFromDefs(defs), [defs]);
  const act = useCallback(
    (body: ActionBody) => {
      setError(session.dispatch(body).error ?? null);
    },
    [session],
  );
  const view = session.view();
  const next = otherSeat(session.seat);
  return (
    <div className="app-shell app-shell--wide">
      <header className="hotseat-bar">
        <button type="button" className="link-button" data-testid={navTestid.back} onClick={() => navigate(paths.landing)}>
          ← Back
        </button>
        <span>
          seed <code>{session.seed}</code> · seat <code>{session.seat}</code> · turn {view.turn} · active <code>{view.active}</code>
        </span>
        <button
          type="button"
          data-testid={testid.seatSwitch}
          onClick={() => {
            setError(null);
            session.setSeat(next);
          }}
        >
          Hand over to {next}
        </button>
      </header>
      <CatalogContext.Provider value={lookup}>
        <Game view={view} legal={session.legal()} onAction={act} heading="Jlore Jlards" error={error} wearCosmetics />
      </CatalogContext.Provider>
    </div>
  );
}

type Status = { kind: "loading" } | { kind: "failed"; message: string } | { kind: "ready"; session: HotseatSession; defs: CardDefs };

export default function JlardsDevRoute(): ReactElement {
  const params = useMemo(() => readParams(window.location.search), []);
  const [status, setStatus] = useState<Status>({ kind: "loading" });
  useEffect(() => {
    let canceled = false;
    loadEnginePort()
      .then((port) => {
        if (!canceled) setStatus({ kind: "ready", session: sessionAt(port, params), defs: port.catalog?.() ?? {} });
      })
      .catch((cause: unknown) => {
        if (!canceled) setStatus({ kind: "failed", message: messageOf(cause) });
      });
    return () => {
      canceled = true;
    };
  }, [params]);
  if (status.kind === "ready") return <Table session={status.session} defs={status.defs} />;
  return (
    <div className="app-shell">
      <h1>Jlore Jlards</h1>
      <p className="notice">{status.kind === "loading" ? "Loading the engine…" : status.message}</p>
    </div>
  );
}
