// `/terms`: the owner's short text (R3110000). `TERMS_LAST_UPDATED` and the privacy policy's date make up
// `TERMS_VERSION` (crates/server/src/config.rs), the version each account agrees to (R757001), so a change
// to the text changes the date, and every account is asked to agree again; a second change on one day gives
// the version a letter (R970001). `privacy.test.tsx` fails on any change to the words until it moves.
// "AI opponents" is R2614000's disclosure of the ladder bots (SPEC §9.12), cut down by R3110000. "Bots" is
// the Bot API's (SPEC §9.14, #7865): a player's own program, which "Play fair" allows only through it.

import type { ReactElement } from "react";

import { MIN_ACCOUNT_AGE_YEARS } from "@jackioh/server-config";

import { DEFAULT_LOCALE, formatDay, t, useLocale } from "../i18n/i18n.ts";
import { paths } from "../net/navigate.ts";
import { CONTACT_EMAIL, CONTACT_URL } from "./SiteFooter.tsx";
import { BackLink, followInApp } from "./nav.tsx";
import { Wordmark } from "./Wordmark.tsx";

import "../auth/tavern.css";
import "./privacy.css";

export const termsTestid = {
  screen: "terms-screen",
  updated: "terms-updated",
} as const;

/** The Jlore Studios login's own terms (R10222000). */
const JLORE_TERMS_URL = "https://account.jlorestudios.com/terms";

export const TERMS_LAST_UPDATED = "2027-01-01";

export default function TermsRoute(): ReactElement {
  const locale = useLocale();
  return (
    <div className="app-shell tavern privacy-screen" data-testid={termsTestid.screen}>
      <BackLink title={t("Terms of service")} />

      <article className="panel panel--auth privacy-policy">
        <Wordmark />
        {/* A translation says the English text governs; the English needs no such line. */}
        {locale === DEFAULT_LOCALE ? null : <p className="privacy-policy__governing">{t("The English text governs.")}</p>}
        <p className="privacy-policy__updated" data-testid={termsTestid.updated}>
          {t("Last updated")} <time dateTime={TERMS_LAST_UPDATED}>{formatDay(TERMS_LAST_UPDATED)}</time>
        </p>

        <p>
          By creating an account, or playing online without one, you agree to these Terms and the{" "}
          <a href={paths.privacy} onClick={followInApp(paths.privacy)}>
            Privacy Policy
          </a>
          . You must be {MIN_ACCOUNT_AGE_YEARS} or older.
        </p>
        <p>
          Your account is a Jlore Studios account, and <a href={JLORE_TERMS_URL}>its terms</a> are part of these.
        </p>
        <section aria-labelledby="terms-fair">
          <h2 className="section-heading" id="terms-fair">Play fair</h2>
          <p>
            Don&rsquo;t cheat, exploit bugs, use bots or other automation, except through the{" "}
            <a href={paths.developers} onClick={followInApp(paths.developers)}>
              Bot API
            </a>{" "}
            within its rules, or try to break the service or get into anything that isn&rsquo;t yours.
            Don&rsquo;t harass, threaten, spam or share anyone&rsquo;s personal info. We may moderate content and
            suspend or ban accounts that break these rules.
          </p>
        </section>
        <section aria-labelledby="terms-bots">
          <h2 className="section-heading" id="terms-bots">Bots</h2>
          <p>
            You&rsquo;re responsible for what your bot does. A bot must use the Bot API, and is marked as a bot to
            other players. Bots may play ranked, on ratings of their own, and are marked there too. We may
            throttle, suspend or revoke a bot automatically, and suspend or ban the account for repeated abuse.
          </p>
        </section>
        <section aria-labelledby="terms-content">
          <h2 className="section-heading" id="terms-content">Your content</h2>
          <p>
            You keep the rights to what you create or post. You let us store it and show it to the players
            it&rsquo;s meant for. Don&rsquo;t post what you don&rsquo;t have the rights to. We remove infringing
            content and ban repeat infringers (see{" "}
            <a href={paths.copyright} onClick={followInApp(paths.copyright)}>
              Copyright
            </a>
            ).
          </p>
        </section>
        <section aria-labelledby="terms-ai">
          <h2 className="section-heading" id="terms-ai">AI opponents</h2>
          <p>
            When no one near your rank is available, ranked or a Rush battle may match you against an AI opponent. So
            may Casual, when no one else is waiting. A Battlegrounds lobby, ranked or not, may fill its empty seats
            with AI opponents. Nothing in the game marks which opponents are AI.
          </p>
        </section>
        <section aria-labelledby="terms-guarantees">
          <h2 className="section-heading" id="terms-guarantees">No guarantees</h2>
          <p>
            JackiOh is free and provided &ldquo;as is.&rdquo; We may change or end it at any time. As far as the
            law allows, we aren&rsquo;t liable for damages from using it.
          </p>
        </section>
        <section aria-labelledby="terms-changes">
          <h2 className="section-heading" id="terms-changes">Changes</h2>
          <p>When these Terms change, we&rsquo;ll ask you to agree again.</p>
        </section>
        <section aria-labelledby="terms-contact">
          <h2 className="section-heading" id="terms-contact">Contact</h2>
          <p>
            <a href={CONTACT_URL}>{CONTACT_EMAIL}</a>
          </p>
        </section>
      </article>
    </div>
  );
}
