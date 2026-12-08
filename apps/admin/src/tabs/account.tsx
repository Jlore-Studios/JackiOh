// The Account tab: who the account is and Sign out, then Holdings and Dev tools, then Rating.

import { useId, type ReactElement } from "react";

import { Holdings } from "../Holdings.tsx";
import { Rating } from "../Rating.tsx";
import type { Tab, TabProps } from "../tabs.ts";
import { testids } from "../testids.ts";

function Account({ me, onSignOut }: TabProps): ReactElement {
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

function View(props: TabProps): ReactElement {
  return (
    <>
      <Account {...props} />
      <Holdings {...props} />
      <Rating {...props} />
    </>
  );
}

/** What `GET /api/admin/me` said, so it reads nothing. */
function Tile({ me }: TabProps): ReactElement {
  return (
    <>
      <h3>Account</h3>
      <p>{`${me.username}: ${me.strict ? "strict server" : "server not strict"}, two-step sign-in ${me.secondFactor ? "on" : "off"}`}</p>
    </>
  );
}

export const tab: Tab = { id: "account", label: "Account", order: 50, View, Tile };
