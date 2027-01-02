// `/privacy`: the privacy policy. Public, like the landing page, and linked from the site footer
// and from under the sign-up button. It is the owner's short text (R3110000), by category: what the
// code collects stays the same, and the words leave out how it works inside. The minimum age is
// `MIN_ACCOUNT_AGE_YEARS`, the owner's to choose. Change the date on the page whenever the text changes:
// with the terms' date it makes up `TERMS_VERSION`, so every account is asked to agree again (a second
// change on one day gives the version a letter, R970001; `privacy.test.tsx` fails on any change to the
// words until it moves).

import type { ReactElement } from "react";

import { DEVICE_ACCOUNT_UNUSED_DAYS, MIN_ACCOUNT_AGE_YEARS } from "@jackioh/server-config";

import { DEFAULT_LOCALE, formatDay, t, useLocale } from "../i18n/i18n.ts";
import { CONTACT_EMAIL, CONTACT_URL } from "./SiteFooter.tsx";
import { BackLink } from "./nav.tsx";
import { Wordmark } from "./Wordmark.tsx";

import "../auth/tavern.css";
import "./privacy.css";

export const privacyTestid = {
  screen: "privacy-screen",
  updated: "privacy-updated",
} as const;

/** The Jlore Studios login's own privacy policy (R10222000). */
const JLORE_PRIVACY_URL = "https://account.jlorestudios.com/privacy";

/** The date the text below last changed, as the page shows it. */
export const PRIVACY_LAST_UPDATED = "2027-01-01";

export default function PrivacyRoute(): ReactElement {
  const locale = useLocale();
  return (
    <div className="app-shell tavern privacy-screen" data-testid={privacyTestid.screen}>
      <BackLink title={t("Privacy policy")} />

      <article className="panel panel--auth privacy-policy">
        <Wordmark />
        {/* A translation says the English text governs; the English needs no such line. */}
        {locale === DEFAULT_LOCALE ? null : <p className="privacy-policy__governing">{t("The English text governs.")}</p>}
        <p className="privacy-policy__updated" data-testid={privacyTestid.updated}>
          {t("Last updated")} <time dateTime={PRIVACY_LAST_UPDATED}>{formatDay(PRIVACY_LAST_UPDATED)}</time>
        </p>

        <section aria-labelledby="privacy-who">
          <h2 className="section-heading" id="privacy-who">Who we are</h2>
          <p>
            JackiOh is made by a small team of developers. Contact: <a href={CONTACT_URL}>{CONTACT_EMAIL}</a>.
          </p>
        </section>

        <section aria-labelledby="privacy-collect">
          <h2 className="section-heading" id="privacy-collect">What we collect</h2>
          <p>
            You sign in with a Jlore Studios account. It holds your email, your Google or Roblox account if you use
            one to sign in, your handle and name, and that you&rsquo;re old enough. Its own{" "}
            <a href={JLORE_PRIVACY_URL}>privacy policy</a> says how. If you had an account here before, we passed
            on your handle and name, your confirmed email or your Roblox account, and that you&rsquo;re old enough,
            but not your password.
          </p>
          <p>
            Here we keep your handle and name, confirmation that you&rsquo;re {MIN_ACCOUNT_AGE_YEARS} or older, your decks,
            cards, matches and how you play, your friends, chats and shared replays, and technical info like your
            IP address and browser.
          </p>
          <p>
            While you use JackiOh we also remember a hash of the IP address you were last on, to keep games between
            two players on one network out of the card statistics. It is never saved, and is forgotten about ten
            minutes after you stop playing.
          </p>
          <p>
            If you play online without an account, we make one for your device: a random name like Guest#12, a hash
            of the key your browser keeps (never the key itself), confirmation that you&rsquo;re{" "}
            {MIN_ACCOUNT_AGE_YEARS} or older, the Terms you agreed to, when it was made and last used, and your
            matches and how you play. We don&rsquo;t ask for your name or email. During a game we also keep a hash
            of the IP address you play from, so that one network can&rsquo;t take every place, and delete it soon
            after the game. We do the same for an account that isn&rsquo;t active yet.
          </p>
          <p>
            For daily games, your notification settings (email on or off, and when we last emailed you or sent a
            push) and, for each device you turn notifications on for, its push subscription: its push
            service&rsquo;s address and keys.
          </p>
          <p>
            For each bot token you make: a hash of it (never the token itself), its name, scopes and times (made,
            expires, last used, revoked), a hash of the IP address it was last used from, what it did in each game
            and hour (such as moves refused, turns timed out, requests refused and how each game ended), its
            ratings, and its standing and the changes to it.
          </p>
        </section>

        <section aria-labelledby="privacy-why">
          <h2 className="section-heading" id="privacy-why">Why</h2>
          <p>
            To run your account and online games, rank players, balance cards, improve our AI opponents and
            prevent abuse. We use the country your connection comes from to suggest a language.
          </p>
        </section>

        <section aria-labelledby="privacy-sees">
          <h2 className="section-heading" id="privacy-sees">Who sees it</h2>
          <p>
            Our hosting and sign-in providers process it for us. Other players see your handle and name, rank and moves.
            Your friends, and your opponent&rsquo;s friends, can watch your online games, remove or block someone
            to stop that. Your player stats are public. Your bot is shown as a bot, with its name and
            yours, to the players it meets and on the leaderboards, and the Bot Arena&rsquo;s leaderboard
            shows its rating to anyone.
          </p>
          <p>
            When you make an account, or before you first play online without one, Cloudflare checks that you&rsquo;re
            not a program. To do that, it sees your IP address and details of your browser.
          </p>
          <p>
            We don&rsquo;t sell your data, show ads or use third-party trackers. We don&rsquo;t track you across
            sites, so a browser&rsquo;s &ldquo;Do Not Track&rdquo; setting changes nothing here.
          </p>
        </section>

        <section aria-labelledby="privacy-browser">
          <h2 className="section-heading" id="privacy-browser">Your browser</h2>
          <p>
            We store your settings and sign-in in your browser. If you play online without an account, it keeps your
            device&rsquo;s key too.
          </p>
        </section>

        <section aria-labelledby="privacy-keep">
          <h2 className="section-heading" id="privacy-keep">How long</h2>
          <p>
            We keep your data while you have an account. Card statistics that don&rsquo;t identify you may be kept
            indefinitely.
          </p>
          <p>
            A device&rsquo;s account is deleted {DEVICE_ACCOUNT_UNUSED_DAYS} days after it was last used. The matches
            it played stay, without its name. If you clear this site&rsquo;s data in your browser, nobody can get back into it, and
            it&rsquo;s deleted the same way.
          </p>
          <p>
            If you had an account here before it became a Jlore Studios account, your username from then, if it can
            be a handle, is kept free for you until December 31, 2027, or until you delete your Jlore Studios account.
          </p>
          <p>
            If you&rsquo;re banned from JackiOh and delete your account, we keep a fingerprint of your account number
            and email address for up to five years, so that the ban still holds if you come back. Nobody can read
            either of them from it.
          </p>
          <p>
            A device&rsquo;s push subscription is kept until you turn its notifications off, sign out on it, or its
            push service tells us it&rsquo;s gone.
          </p>
          <p>
            A bot token, revoked or expired, is kept with its ratings and standing until you delete your account,
            which deletes them. What it did in each game and hour is deleted sooner, and with your account at the
            latest.
          </p>
        </section>

        <section aria-labelledby="privacy-choices">
          <h2 className="section-heading" id="privacy-choices">Your choices</h2>
          <p>
            &ldquo;Delete my account&rdquo; on the Account page here deletes your JackiOh data, at any time, and your
            Jlore Studios account stays. &ldquo;Delete account&rdquo; on your Jlore Studios account page deletes that
            account and your data on all our sites, two weeks later unless you change your mind. Email us for a copy of
            your data.
          </p>
        </section>

        <section aria-labelledby="privacy-children">
          <h2 className="section-heading" id="privacy-children">Children</h2>
          <p>
            You must be {MIN_ACCOUNT_AGE_YEARS} or older to have an account. The same goes for playing online without
            one. We delete any account we learn belongs to someone younger.
          </p>
        </section>

        <section aria-labelledby="privacy-changes">
          <h2 className="section-heading" id="privacy-changes">Changes</h2>
          <p>When this policy changes, we&rsquo;ll update the date and ask you to agree again.</p>
        </section>
      </article>
    </div>
  );
}
