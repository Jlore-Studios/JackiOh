// `/account`'s other ways to sign in (R3025000): each OAuth provider this build names (R666), linked to
// this account or not. Linking leaves for the provider and comes back through `/login`; unlinking never
// takes the account's last way in.

import { useEffect, useState, type ReactElement } from "react";

import {
  AUTH_MESSAGES,
  OAUTH_PROVIDER_LABELS,
  authConfig,
  authMessageOf,
  linkableProviders,
  listIdentities,
  oauthProviders,
  startIdentityLink,
  unlinkIdentity,
  type LinkedIdentity,
  type OAuthProvider,
} from "../net/auth.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import { forgetLinkAfterSignIn, linkAfterSignIn } from "../net/session.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { usePageRestored } from "./pageRestored.ts";
import { takeLinkResult } from "./redirect.ts";

import "./two-step.css";

export const linkedTestid = {
  section: "account-linked",
  row: "account-linked-row",
  link: "account-linked-link",
  unlink: "account-linked-unlink",
  retry: "account-linked-retry",
  notice: "account-linked-notice",
  moving: "account-linked-moving",
  error: "account-linked-error",
  identity: "account-linked-identity",
  avatar: "account-linked-avatar",
} as const;

/** R3507000: the side, in pixels, of the linked Roblox account's headshot. */
const LINKED_ROBLOX_AVATAR_PX = 32;

/**
 * R3507000: which Roblox account is linked: `@username`, with the display name before it when that differs, and its
 * headshot before that (dropped once it fails to load). Display only, from `identity_data`; a proper noun, built
 * here and not translated. The image's empty `alt` is right because the username beside it names it, so a row with
 * no username shows neither.
 */
function RobloxIdentity({ username, displayName, avatarUrl }: { username: string; displayName?: string; avatarUrl?: string }): ReactElement {
  const [failed, setFailed] = useState(false);
  return (
    <p className="account-linked-identity" data-testid={linkedTestid.identity}>
      {avatarUrl !== undefined && !failed ? (
        <img
          src={avatarUrl}
          alt=""
          loading="lazy"
          width={LINKED_ROBLOX_AVATAR_PX}
          height={LINKED_ROBLOX_AVATAR_PX}
          data-testid={linkedTestid.avatar}
          draggable={false}
          onError={() => {
            setFailed(true);
          }}
        />
      ) : null}
      {displayName !== undefined && displayName !== username ? `${displayName} (@${username})` : `@${username}`}
    </p>
  );
}

type Phase = { kind: "loading" } | { kind: "ready"; identities: LinkedIdentity[] } | { kind: "unknown" };

export default function LinkedAccounts({ token }: { token: string }): ReactElement | null {
  const [providers] = useState(() => (authConfig() === null ? [] : oauthProviders()));
  return providers.length > 0 ? <LinkedPanel token={token} providers={providers} /> : null;
}

function LinkedPanel({ token, providers }: { token: string; providers: OAuthProvider[] }): ReactElement {
  // R711000: a language switch redraws this panel, so the notice and the refusal are kept in English and worded when drawn.
  useLocale();
  const [phase, setPhase] = useState<Phase>({ kind: "loading" });
  // R9324006: a provider that can't be linked has a row only on an account it already signs in to.
  const [linkable] = useState(linkableProviders);
  const [attempt, setAttempt] = useState(0);
  const [busy, setBusy] = useState(false);
  const [result] = useState(takeLinkResult);
  // R3147002: the provider of the new account this device removed, to link here; said once.
  const [moving] = useState(() => providers.find((provider) => provider === linkAfterSignIn()) ?? null);
  useEffect(() => {
    forgetLinkAfterSignIn();
  }, []);
  const [notice, setNotice] = useState<string | null>(result === "linked" ? "Linked. You can sign in with it now." : null);
  const [error, setError] = useState<string | null>(result === "failed" ? AUTH_MESSAGES.linkRefused : null);

  // Leaving for a provider keeps `busy` set; Back can bring the page back still holding it.
  usePageRestored(() => {
    setBusy(false);
  });

  useEffect(() => {
    let canceled = false;
    listIdentities(token)
      .then((identities) => {
        if (!canceled) setPhase({ kind: "ready", identities });
      })
      .catch(() => {
        if (!canceled) setPhase({ kind: "unknown" });
      });
    return () => {
      canceled = true;
    };
  }, [token, attempt]);

  const link = (provider: OAuthProvider): void => {
    setBusy(true);
    setNotice(null);
    setError(null);
    startIdentityLink(provider, token).catch((cause: unknown) => {
      setError(authMessageOf(cause));
      setBusy(false);
    });
  };

  const unlink = (identity: LinkedIdentity): void => {
    setBusy(true);
    setNotice(null);
    setError(null);
    unlinkIdentity(token, identity.id)
      .then(() => {
        setNotice("Unlinked. It no longer signs in to this account.");
        setPhase({ kind: "loading" });
        setAttempt((before) => before + 1);
      })
      .catch((cause: unknown) => {
        setError(authMessageOf(cause));
      })
      .finally(() => {
        setBusy(false);
      });
  };

  return (
    <div className="account-two-step" data-testid={linkedTestid.section}>
      <h2 className="account-heading">{t("Other ways to sign in")}</h2>
      {moving !== null && phase.kind === "ready" && !phase.identities.some((entry) => entry.provider === moving) ? (
        <p className="notice" data-testid={linkedTestid.moving} role="status">
          {t("Link {provider} below to finish: from then on it signs in to this account.", {
            provider: OAUTH_PROVIDER_LABELS[moving],
          })}
        </p>
      ) : null}
      {phase.kind === "loading" ? <Skeleton variant="rows" label={t("Loading…")} /> : null}
      {phase.kind === "unknown" ? (
        <div className="account-actions">
          <p>{t("Your sign-in methods didn't load.")}</p>
          <button
            type="button"
            className="link-button"
            data-testid={linkedTestid.retry}
            onClick={() => {
              setPhase({ kind: "loading" });
              setAttempt((before) => before + 1);
            }}
          >
            {t("Try again")}
          </button>
        </div>
      ) : null}
      {phase.kind === "ready"
        ? providers.map((provider) => {
            const label = OAUTH_PROVIDER_LABELS[provider];
            const identity = phase.identities.find((entry) => entry.provider === provider);
            if (identity === undefined && !linkable.includes(provider)) return null;
            // The provider refuses the last way in too; this only never offers it.
            const removable = identity !== undefined && phase.identities.length > 1;
            return (
              <div
                key={provider}
                className="account-actions"
                data-testid={linkedTestid.row}
                data-provider={provider}
                data-linked={identity === undefined ? "false" : "true"}
              >
                <p>
                  {identity === undefined
                    ? t("{provider}: not linked.", { provider: label })
                    : t("{provider}: linked. You can sign in with it.", { provider: label })}
                </p>
                {identity?.provider === "custom:roblox" && identity.username !== undefined ? (
                  <RobloxIdentity username={identity.username} displayName={identity.displayName} avatarUrl={identity.avatarUrl} />
                ) : null}
                {identity === undefined ? (
                  <button
                    type="button"
                    data-testid={linkedTestid.link}
                    data-provider={provider}
                    disabled={busy}
                    onClick={() => {
                      link(provider);
                    }}
                  >
                    {t("Link {provider}", { provider: label })}
                  </button>
                ) : removable ? (
                  <button
                    type="button"
                    className="link-button"
                    data-testid={linkedTestid.unlink}
                    data-provider={provider}
                    disabled={busy}
                    onClick={() => {
                      unlink(identity);
                    }}
                  >
                    {t("Unlink {provider}", { provider: label })}
                  </button>
                ) : null}
              </div>
            );
          })
        : null}
      {notice !== null ? (
        <p className="notice" data-testid={linkedTestid.notice} role="status">
          {t(notice)}
        </p>
      ) : null}
      {error !== null ? (
        <p className="notice" data-testid={linkedTestid.error} role="alert">
          {t(error)}
        </p>
      ) : null}
    </div>
  );
}
