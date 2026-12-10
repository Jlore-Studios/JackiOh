// Account tab (order 50): the Account, Holdings and Dev tools, and Rating
// sections as they are. Later self-refreshing parts take orders 1 to 49, so
// this fixed tab never moves for them.

import { useId, type ReactElement } from "react";

import { Holdings } from "../Holdings.tsx";
import { Rating } from "../Rating.tsx";
import type { Tab, TabPanelProps } from "../tabs.ts";
import { testids } from "../testids.ts";
import type { AdminMe } from "../types.ts";

function AccountSection({ me, onSignOut }: { me: AdminMe; onSignOut: () => void }): ReactElement {
  const ids = useId();
  return (
    <section data-testid={testids.account} aria-labelledby={`${ids}-heading`}>
      <h2 id={`${ids}-heading`}>Account</h2>
      <dl className="facts">
        <dt>Username</dt>
        <dd data-testid={testids.accountUsername}>{me.username}</dd>
        <dt>Profile</dt>
        <dd data-testid={testids.accountProfileId}>
          <code>{me.profileId}</code>
        </dd>
        <dt>Strict server</dt>
        <dd data-testid={testids.accountStrict}>
          {me.strict ? "Yes: two-step sign-in is required, and a hand-set rating is off the public ladder" : "No"}
        </dd>
        <dt>Two-step sign-in</dt>
        <dd data-testid={testids.accountSecondFactor}>{me.secondFactor ? "Yes" : "No"}</dd>
      </dl>
      <div className="row">
        <button type="button" data-testid={testids.signOut} onClick={onSignOut}>
          Sign out
        </button>
      </div>
    </section>
  );
}

function AccountTile(): ReactElement {
  return (
    <div className="card">
      <a href="#/account" data-testid={testids.overviewTile("account")}>
        Account
      </a>
      <p className="note">Who signed in, holdings, dev tools and ratings.</p>
    </div>
  );
}

function AccountPanel({ api, me, onSignOut, revision, working, run }: TabPanelProps): ReactElement {
  const section = { api, revision, working, run };
  return (
    <>
      <AccountSection me={me} onSignOut={onSignOut} />
      <Holdings {...section} />
      <Rating {...section} />
    </>
  );
}

export const tab: Tab = { id: "account", title: "Account", order: 50, Tile: AccountTile, Panel: AccountPanel };
