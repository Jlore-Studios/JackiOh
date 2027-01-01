// `/privacy`, `/terms` and `/copyright`, the footer that links them, the terms box
// on "Create account" (R757001), and the tab title and canonical link `App` keeps for every path.

import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { DEVICE_ACCOUNT_UNUSED_DAYS, MIN_ACCOUNT_AGE_YEARS, TERMS_VERSION } from "@jackioh/server-config";

import { PUBLIC_PAGES, sitemapXml } from "../../static-pages.ts";
import { consentTestid } from "../auth/testids.ts";
import { formatDay } from "../i18n/i18n.ts";
import { SITE_ORIGIN, paths } from "../net/navigate.ts";
import { at } from "../test/stubServer.ts";
import CopyrightRoute, { COPYRIGHT_LAST_UPDATED, copyrightTestid } from "./copyright.tsx";
import LandingRoute from "./landing.tsx";
import LoginRoute, { signUpPrivacyTestid } from "./login.tsx";
import PrivacyRoute, { PRIVACY_LAST_UPDATED, privacyTestid } from "./privacy.tsx";
import { CONTACT_EMAIL, CONTACT_URL, siteFooterTestid } from "./SiteFooter.tsx";
import TermsRoute, { TERMS_LAST_UPDATED, termsTestid } from "./terms.tsx";

const { App, canonicalUrlFor, documentTitleFor } = await import("../main.tsx");

const HERE = dirname(fileURLToPath(import.meta.url));

/** A lazily-imported route chunk can outrun the 1 s default when the whole suite runs at once. */
const SLOW = { timeout: 5_000 } as const;

/**
 * R970001: each `TERMS_VERSION` and the SHA-256 of the words it covers, both pages' English text as
 * `agreedText` reads it. A row is added for each new version and never edited: a change to either
 * page's words is a new version, so the test below fails until the version moves and its row is here.
 */
const AGREED_TEXT: Readonly<Record<string, string>> = {
  "2026-10-15b/2026-10-15b": "33b0dd18c38c52456ee05a0cfaa51d881cc168411edac71c1672a9254d997e13",
  "2026-10-15b/2026-10-17": "37fbbebe49f56312ba164323c624142fa3e88a5294677e1c654c6cfc86de2774",
  "2026-10-15b/2026-10-21": "df87894475e985f8f9915b94e155f6245a841e53969765cd96dbd6d2f90f2be4",
  "2026-10-31/2026-10-31": "5ac8a025c4405ca53208415c1aa5af89e7c6dceae143d442c3e36d5d5b3fc0a3",
  "2026-10-31/2026-11-01": "b21cb121e8ed21750bf3a141392ed8f0238f8cb657b05833d802e55094387dd2",
  // Re-hashed for #3230 (R3230000): BackLink uses ArrowIcon instead of a literal arrow; the legal words are unchanged.
  "2026-11-05/2026-11-05": "daf8cb7f19204c9efe9cff990b48b1eced1d26f81f577ca80fac279de82c4745",
  // #3727: the policy names the daily games' notification settings and each device's push subscription.
  "2026-11-05/2026-11-11": "8f47e1386a3ab0e16492d992ed53398a9f5134ee77ab24a3bdcd5e7d76dc4502",
  // #7865: the Bot API goes live: "Play fair" allows automation only through it, the Terms gain "Bots", and the
  // policy names what it keeps for a bot token, who sees a bot, and how long.
  "2026-12-20/2026-12-20": "d6bdfa7add33c977bb0bb16b2dfdac67be9239e79cd6d8c70301f91c0372bf59",
  // #8367: the Puzzles open: "AI opponents" names Rush battles beside ranked.
  "2026-12-24/2026-12-20": "aaa9b16cef4c9d826f27bf60393bfee698401e6ad9d711b542d92d5e6feeb723",
  // The contact address on both pages is support@jackioh.com, in place of an owner's own.
  "2026-12-27/2026-12-27": "aac97aa27208e8031ceb7d318431cdf14ddc5119728b930a238c196ebb32fe96",
  // R9600000: the policy says the country the connection comes from is used to suggest a language.
  "2026-12-27/2026-12-28": "36648bd090f148d04acdd0210129de3aa53f592402b952800cfed0793705fa7a",
  // R10449000: Battlegrounds opens in production: "AI opponents" says a ranked lobby may seat them.
  "2026-12-30/2026-12-28": "db999e36e6af0efc5728473adc871b728d70ac94fd87b337bcc198187121e986",
  // R10420007: play without an account: what a device's account keeps, Cloudflare's check, and the AI opponents of
  // Casual and of an unranked Battlegrounds lobby.
  "2026-12-31/2026-12-31": "b29474851831ed00b747079ec4d33e3d3e30922c8b5913dc2f357b97c1a7e45b",
  // R10423000: Cloudflare checks a new account too.
  "2026-12-31/2026-12-31b": "d416bc236374fa5d847a69dcd2a89dcf0b2aa2fd1ada72073493432015b6e408",
  // R10222000: players sign in with a Jlore Studios account, whose own terms and policy both pages name.
  "2027-01-01/2027-01-01": "ae7103ae2444424492206b6a45d4df5fe15b2f2cdd460546a4cdb4baf284e522",
  // R10638001: the hash of the IP address an account was last on, remembered for the card statistics.
  "2027-01-01/2027-01-01b": "3447676c69dd92e3a34be54e1251d9f70578b3bbf60a526ed64e119193a93357",
};

/**
 * Both pages' English text, the Terms then the Privacy Policy, as rendered, but each date by its `dateTime` value: how
 * a date is written follows the reader's region, and writing it another way changes no word anyone agreed to (R970001).
 */
function agreedText(): string {
  const text = (Page: () => ReactElement): string => {
    const { container, unmount } = render(<Page />);
    const page = container.cloneNode(true) as HTMLElement;
    for (const time of page.querySelectorAll("time")) time.textContent = time.getAttribute("datetime");
    const words = page.textContent ?? "";
    unmount();
    return words;
  };
  return `${text(TermsRoute)}\n${text(PrivacyRoute)}`;
}

function canonical(): string | null {
  return document.head.querySelector<HTMLLinkElement>('link[rel="canonical"]')?.href ?? null;
}

/** A rendered page's section by its heading, which the page names as its region. */
const region = (name: string): HTMLElement => screen.getByRole("region", { name });

/** The headings of the rendered page's sections, in order. */
const headings = (): string[] => [...document.querySelectorAll("h2")].map((heading) => heading.textContent ?? "");

beforeEach(() => {
  window.localStorage.clear();
  at("/");
  // Nothing on these screens needs the server; an account read that never answers is enough.
  vi.stubGlobal("fetch", vi.fn(() => new Promise<Response>(() => {})));
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  document.head.querySelector('link[rel="canonical"]')?.remove();
});

/** The line a page keeps until the owner approves its text (docs/compliance.md). */
const DRAFT_LINE = "// DRAFT — needs owner and legal review";

describe("the privacy policy", () => {
  it("is no longer a draft: the owner approved it, so no source line says so", () => {
    const source = readFileSync(join(HERE, "privacy.tsx"), "utf8");
    expect(source).not.toContain(DRAFT_LINE);
  });

  it("shows the date it was last updated", () => {
    render(<PrivacyRoute />);
    const updated = screen.getByTestId(privacyTestid.updated);
    expect(updated).toHaveTextContent(`Last updated ${formatDay(PRIVACY_LAST_UPDATED)}`);
    expect(updated.querySelector("time")).toHaveAttribute("datetime", PRIVACY_LAST_UPDATED);
    expect(PRIVACY_LAST_UPDATED).toBe("2027-01-01");
  });

  it("R757000 R3110000 both pages name the minimum age, and the policy keeps only confirmation of it", () => {
    const age = String(MIN_ACCOUNT_AGE_YEARS);
    render(<TermsRoute />);
    expect(screen.getByTestId(termsTestid.screen)).toHaveTextContent(`You must be ${age} or older.`);
    cleanup();
    render(<PrivacyRoute />);
    const page = screen.getByTestId(privacyTestid.screen);
    expect(page.querySelector("[data-owner-slot]"), "no slot left for the owner").toBeNull();
    expect(region("What we collect")).toHaveTextContent(`confirmation that you’re ${age} or older`);
    expect(region("Children")).toHaveTextContent(`You must be ${age} or older to have an account.`);
    expect(page.textContent).not.toMatch(/date of birth|month and year/);
  });

  it("R10222009 the policy says what is kept of a banned player who leaves, and for how long", () => {
    render(<PrivacyRoute />);
    expect(region("How long")).toHaveTextContent("we keep a fingerprint of your account number and email address for up to five years");
  });

  it("R10222000 R10222004 both pages lead to the Jlore Studios login's own, and the policy says what each deletion takes", () => {
    render(<TermsRoute />);
    const terms = screen.getByRole("link", { name: "its terms" });
    expect(terms).toHaveAttribute("href", "https://account.jlorestudios.com/terms");
    cleanup();
    render(<PrivacyRoute />);
    const policy = within(region("What we collect")).getByRole("link", { name: "privacy policy" });
    expect(policy).toHaveAttribute("href", "https://account.jlorestudios.com/privacy");
    expect(region("How long")).toHaveTextContent("is kept free for you until December 31, 2027");
    expect(region("Your choices")).toHaveTextContent("deletes that account and your data on all our sites, two weeks later");
  });

  it("R757001 R970001 TERMS_VERSION is the terms' date, then the privacy policy's, each with a letter for a second change that day", () => {
    // A change to either page's text changes its date, so every account is asked to agree again.
    const [terms, privacy] = TERMS_VERSION.split("/");
    expect(terms).toMatch(new RegExp(`^${TERMS_LAST_UPDATED}[b-z]?$`, "u"));
    expect(privacy).toMatch(new RegExp(`^${PRIVACY_LAST_UPDATED}[b-z]?$`, "u"));
  });

  it("R970001 a change to either page's words is a new TERMS_VERSION, even on a day the page already changed", () => {
    const digest = createHash("sha256").update(agreedText()).digest("hex");
    expect(
      AGREED_TEXT[TERMS_VERSION],
      "the Terms or the Privacy Policy changed: move TERMS_VERSION (docs/compliance.md §4) and add its row to AGREED_TEXT",
    ).toBe(digest);
  });

  it("R3110000 the policy names what it collects, why, who sees it, the browser, how long and the choices", () => {
    render(<PrivacyRoute />);
    const page = screen.getByTestId(privacyTestid.screen);
    expect(headings()).toEqual([
      "Who we are",
      "What we collect",
      "Why",
      "Who sees it",
      "Your browser",
      "How long",
      "Your choices",
      "Children",
      "Changes",
    ]);
    expect(region("What we collect")).toHaveTextContent("technical info like your IP address and browser");
    expect(region("Your browser")).toHaveTextContent("We store your settings and sign-in in your browser.");
    expect(region("How long")).toHaveTextContent("We keep your data while you have an account.");
    expect(region("How long")).toHaveTextContent("Card statistics that don’t identify you may be kept indefinitely.");
    expect(region("Your choices")).toHaveTextContent("“Delete my account” on the Account page here deletes your JackiOh data, at any time, and your Jlore Studios account stays.");
    expect(region("Your choices")).toHaveTextContent("Email us for a copy of your data.");
    expect(region("Changes")).toHaveTextContent("we’ll update the date and ask you to agree again");
    // The owner left the providers, the retention periods and how it works inside out of the words, but for who checks
    // that nobody is a program (R10423000), and how long the account of a visitor's device lasts (R10420007).
    expect(page.textContent).not.toMatch(/Supabase|Render|Vercel/);
    expect(page.textContent?.match(/Cloudflare/g)).toHaveLength(1);
    expect(page.textContent?.match(/\b\d{1,4} days/g)).toEqual([`${String(DEVICE_ACCOUNT_UNUSED_DAYS)} days`]);
    expect(within(region("Who we are")).getByRole("link", { name: CONTACT_EMAIL })).toHaveAttribute("href", CONTACT_URL);
  });

  it("R10420007 the policy says what a device's account keeps, for how long, and that Cloudflare runs the check", () => {
    render(<PrivacyRoute />);
    expect(region("What we collect")).toHaveTextContent(
      `If you play online without an account, we make one for your device: a random name like Guest#12, a hash of the key your browser keeps (never the key itself), confirmation that you’re ${String(MIN_ACCOUNT_AGE_YEARS)} or older, the Terms you agreed to, when it was made and last used, and your matches and how you play. We don’t ask for your name or email. During a game we also keep a hash of the IP address you play from, so that one network can’t take every place, and delete it soon after the game. We do the same for an account that isn’t active yet.`,
    );
    expect(region("Who sees it")).toHaveTextContent(
      "When you make an account, or before you first play online without one, Cloudflare checks that you’re not a program. To do that, it sees your IP address and details of your browser.",
    );
    expect(region("Your browser")).toHaveTextContent("If you play online without an account, it keeps your device’s key too.");
    expect(region("How long")).toHaveTextContent(
      `A device’s account is deleted ${String(DEVICE_ACCOUNT_UNUSED_DAYS)} days after it was last used. The matches it played stay, without its name.`,
    );
    expect(region("Children")).toHaveTextContent("The same goes for playing online without one.");
  });

  it("R10638001 the policy says why a hash of the last IP address is remembered, and for how long", () => {
    render(<PrivacyRoute />);
    expect(region("What we collect")).toHaveTextContent(
      "While you use JackiOh we also remember a hash of the IP address you were last on, to keep games between two players on one network out of the card statistics. It is never saved, and is forgotten about ten minutes after you stop playing.",
    );
  });

  it("R3110000 the policy does not sell, show ads or track, and says what Do Not Track does", () => {
    render(<PrivacyRoute />);
    const sees = region("Who sees it");
    expect(sees).toHaveTextContent("We don’t sell your data, show ads or use third-party trackers.");
    expect(sees).toHaveTextContent(
      "We don’t track you across sites, so a browser’s “Do Not Track” setting changes nothing here.",
    );
  });

  it("R10423000 the policy says Cloudflare checks a new account, and what it sees", () => {
    render(<PrivacyRoute />);
    expect(region("Who sees it")).toHaveTextContent(
      "When you make an account, or before you first play online without one, Cloudflare checks that you’re not a program. To do that, it sees your IP address and details of your browser.",
    );
  });

  it("R9600000 the policy says the country suggests a language", () => {
    render(<PrivacyRoute />);
    expect(region("Why")).toHaveTextContent("We use the country your connection comes from to suggest a language.");
  });

  it("R1442 the policy says it collects how you play and uses it to improve the AI opponents", () => {
    render(<PrivacyRoute />);
    expect(region("What we collect")).toHaveTextContent(/how you play/);
    expect(region("Why")).toHaveTextContent(/improve our AI opponents/);
  });

  it("R2615000 the policy says friends, and the opponent’s friends, can watch, and removing or blocking stops it", () => {
    render(<PrivacyRoute />);
    expect(region("Who sees it")).toHaveTextContent(
      "Your friends, and your opponent’s friends, can watch your online games, remove or block someone to stop that.",
    );
  });

  it("#3727 the policy names the daily games' notification settings and push subscriptions, and how long a subscription is kept", () => {
    render(<PrivacyRoute />);
    expect(region("What we collect")).toHaveTextContent(
      "For daily games, your notification settings (email on or off, and when we last emailed you or sent a push)",
    );
    expect(region("What we collect")).toHaveTextContent("its push subscription: its push service’s address and keys.");
    expect(region("How long")).toHaveTextContent(
      "A device’s push subscription is kept until you turn its notifications off, sign out on it, or its push service tells us it’s gone.",
    );
  });

  it("#7865 the policy names what it keeps for a bot token, who sees a bot, and that the account's deletion takes it all", () => {
    render(<PrivacyRoute />);
    expect(region("What we collect")).toHaveTextContent(
      "For each bot token you make: a hash of it (never the token itself), its name, scopes and times (made, expires, last used, revoked), a hash of the IP address it was last used from, what it did in each game and hour",
    );
    expect(region("What we collect")).toHaveTextContent("its ratings, and its standing and the changes to it.");
    expect(region("Who sees it")).toHaveTextContent(
      "Your bot is shown as a bot, with its name and yours, to the players it meets and on the leaderboards, and the Bot Arena’s leaderboard shows its rating to anyone.",
    );
    expect(region("How long")).toHaveTextContent(
      "A bot token, revoked or expired, is kept with its ratings and standing until you delete your account, which deletes them.",
    );
    expect(region("How long")).toHaveTextContent("What it did in each game and hour is deleted sooner, and with your account at the latest.");
  });

  it("R2615001 the policy says the player stats are public", () => {
    render(<PrivacyRoute />);
    expect(region("Who sees it")).toHaveTextContent("Your player stats are public.");
  });

  it("is served at /privacy, with no account needed", async () => {
    at(paths.privacy);
    render(<App />);
    expect(await screen.findByTestId(privacyTestid.screen, undefined, SLOW)).toBeInTheDocument();
  });
});

describe("the legal pages", () => {
  it("serves terms with its updated date", () => {
    render(<TermsRoute />);
    const updated = screen.getByTestId(termsTestid.updated);
    expect(updated).toHaveTextContent(`Last updated ${formatDay(TERMS_LAST_UPDATED)}`);
    expect(updated.querySelector("time")).toHaveAttribute("datetime", TERMS_LAST_UPDATED);
    expect(TERMS_LAST_UPDATED).toBe("2027-01-01");
  });

  it("R640001 R2614000 R3110000 R8367000 the terms say ranked or a Rush battle may match an AI opponent, and that nothing marks it", () => {
    render(<TermsRoute />);
    const ai = region("AI opponents");
    expect(ai).toHaveTextContent(
      "When no one near your rank is available, ranked or a Rush battle may match you against an AI opponent.",
    );
    // R10420007
    expect(ai).toHaveTextContent("So may Casual, when no one else is waiting.");
    // R9257005
    expect(ai).toHaveTextContent("A Battlegrounds lobby, ranked or not, may fill its empty seats with AI opponents.");
    expect(ai).toHaveTextContent("Nothing in the game marks which opponents are AI.");
    // The owner dropped what it looks like, how it plays and the friend challenge (R3110000).
    expect(ai.textContent).not.toMatch(/portrait|cosmetic|leaderboard|pace|friend|Jlorious/);
    expect(screen.queryByRole("region", { name: "Ranked play" })).toBeNull();
  });

  it("are drafts only where the owner has not approved them: /copyright is, /terms is not", () => {
    expect(readFileSync(join(HERE, "copyright.tsx"), "utf8").split("\n")[0]).toBe(DRAFT_LINE);
    expect(readFileSync(join(HERE, "terms.tsx"), "utf8")).not.toContain(DRAFT_LINE);
  });

  it("are in the sitemap", () => {
    const sitemap = sitemapXml(PUBLIC_PAGES);
    expect(sitemap).toContain(`<loc>${SITE_ORIGIN}/terms</loc>`);
    expect(sitemap).toContain(`<loc>${SITE_ORIGIN}/copyright</loc>`);
  });

  it("#7865 the terms allow a bot only through the Bot API, linked, and say what a bot's player answers for", () => {
    render(<TermsRoute />);
    const fair = region("Play fair");
    expect(fair).toHaveTextContent("use bots or other automation, except through the Bot API within its rules,");
    expect(within(fair).getByRole("link", { name: "Bot API" })).toHaveAttribute("href", paths.developers);
    const bots = region("Bots");
    expect(bots).toHaveTextContent("You’re responsible for what your bot does.");
    expect(bots).toHaveTextContent("A bot must use the Bot API, and is marked as a bot to other players.");
    expect(bots).toHaveTextContent("Bots may play ranked, on ratings of their own, and are marked there too.");
    expect(bots).toHaveTextContent(
      "We may throttle, suspend or revoke a bot automatically, and suspend or ban the account for repeated abuse.",
    );
    // The ladder bots stay as R2614000 left them: the section on them names no mark.
    expect(region("AI opponents")).toHaveTextContent("Nothing in the game marks which opponents are AI.");
  });

  it("R3110000 the terms license what a player submits and link Privacy Policy and Copyright", () => {
    render(<TermsRoute />);
    const content = region("Your content");
    expect(content).toHaveTextContent("You let us store it and show it to the players it’s meant for.");
    expect(within(content).getByRole("link", { name: "Copyright" })).toHaveAttribute("href", paths.copyright);
    expect(screen.getByRole("link", { name: "Privacy Policy" })).toHaveAttribute("href", paths.privacy);
  });

  it("R3110000 the terms' sections are the owner's, in order", () => {
    render(<TermsRoute />);
    expect(headings()).toEqual(["Play fair", "Bots", "Your content", "AI opponents", "No guarantees", "Changes", "Contact"]);
    expect(region("Play fair")).toHaveTextContent("use bots");
    expect(region("No guarantees")).toHaveTextContent("provided “as is.”");
    expect(region("Changes")).toHaveTextContent("we’ll ask you to agree again");
  });

  it("#970 the copyright page names a username as something a notice can be about", () => {
    render(<CopyrightRoute />);
    expect(screen.getByRole("region", { name: /reporting content that infringes your copyright/i })).toHaveTextContent(
      /such as a username,/,
    );
  });

  it("the copyright page says how to send a notice, leaves the agent to the owner, and shows its date", () => {
    render(<CopyrightRoute />);
    const page = screen.getByTestId(copyrightTestid.screen);
    const updated = screen.getByTestId(copyrightTestid.updated);
    expect(updated).toHaveTextContent(`Last updated ${formatDay(COPYRIGHT_LAST_UPDATED)}`);
    expect(updated.querySelector("time")).toHaveAttribute("datetime", COPYRIGHT_LAST_UPDATED);
    const report = screen.getByRole("region", { name: /reporting content that infringes your copyright/i });
    // 17 U.S.C. § 512(c)(3)'s six elements.
    expect(within(report).getAllByRole("listitem")).toHaveLength(6);
    expect(page.querySelector('[data-owner-slot="dmca-agent"]')).not.toBeNull();
    expect(screen.getByRole("region", { name: /if your content was removed/i })).toHaveTextContent(/counter-notice/);
    expect(screen.getByRole("region", { name: /repeat infringers/i })).toHaveTextContent(/close the accounts/);
  });

  it("name the contact email, and no GitHub issue tracker, on every page", () => {
    for (const [Page, name] of [
      [TermsRoute, "Contact"],
      [PrivacyRoute, "Who we are"],
      [CopyrightRoute, "Contact"],
    ] as const) {
      render(<Page />);
      const section = screen.getByRole("region", { name });
      expect(within(section).getByRole("link", { name: CONTACT_EMAIL })).toHaveAttribute("href", CONTACT_URL);
      expect(document.body.innerHTML).not.toMatch(/github\.com\/[^"]*\/issues/);
      cleanup();
    }
    expect(CONTACT_URL).toBe(`mailto:${CONTACT_EMAIL}`);
    expect(CONTACT_EMAIL, "the site's own address, never a person's").toMatch(/^[a-z]+@jackioh\.com$/u);
    const security = readFileSync(join(HERE, "../../public/.well-known/security.txt"), "utf8");
    expect(security).toContain(`Contact: ${CONTACT_URL}`);
  });

  it("serves /terms and /copyright with no account needed", async () => {
    at(paths.terms);
    render(<App />);
    expect(await screen.findByTestId(termsTestid.screen, undefined, SLOW)).toBeInTheDocument();
    cleanup();
    at(paths.copyright);
    render(<App />);
    expect(await screen.findByTestId(copyrightTestid.screen, undefined, SLOW)).toBeInTheDocument();
  });
});

describe("the site footer", () => {
  it("is on the landing page, with the privacy policy and a contact", () => {
    render(<LandingRoute />);
    const footer = screen.getByTestId(siteFooterTestid.root);
    expect(within(footer).getByTestId(siteFooterTestid.privacy)).toHaveAttribute("href", paths.privacy);
    expect(within(footer).getByTestId(siteFooterTestid.terms)).toHaveAttribute("href", paths.terms);
    expect(within(footer).getByTestId(siteFooterTestid.copyright)).toHaveAttribute("href", paths.copyright);
    expect(within(footer).getByTestId(siteFooterTestid.contact)).toHaveAttribute("href", CONTACT_URL);
  });

  it("is on the sign-in screen, in both of its modes", async () => {
    render(<LoginRoute />);
    expect(screen.getByTestId(siteFooterTestid.root)).toBeInTheDocument();
    await userEvent.click(screen.getByTestId("login-mode"));
    expect(screen.getByTestId(siteFooterTestid.root)).toBeInTheDocument();
  });

  it("opens the privacy policy in place", async () => {
    at(paths.landing);
    render(<App />);
    await userEvent.click(screen.getByTestId(siteFooterTestid.privacy));
    expect(window.location.pathname).toBe(paths.privacy);
    expect(await screen.findByTestId(privacyTestid.screen, undefined, SLOW)).toBeInTheDocument();
  });
});

describe("under Create account", () => {
  it("R757001 an unticked box agrees to the Terms and the Privacy Policy, and only on the sign-up form", async () => {
    render(<LoginRoute />);
    expect(screen.queryByTestId(signUpPrivacyTestid)).toBeNull();
    await userEvent.click(screen.getByTestId("login-mode"));
    const line = screen.getByTestId(signUpPrivacyTestid);
    const box = within(line).getByRole("checkbox", { name: "I agree to the Terms of service and the Privacy policy." });
    expect(box).toBe(screen.getByTestId(consentTestid.agree));
    expect(box).not.toBeChecked();
    // Each link opens its page in a new tab, so reading it loses nothing typed.
    for (const [name, href] of [
      ["Terms of service", paths.terms],
      ["Privacy policy", paths.privacy],
    ] as const) {
      const link = within(line).getByRole("link", { name });
      expect(link).toHaveAttribute("href", href);
      expect(link).toHaveAttribute("target", "_blank");
      expect(link).toHaveAttribute("rel", "noopener noreferrer");
    }
  });
});

describe("the tab title and the canonical link", () => {
  it("names each screen in the tab", () => {
    expect(documentTitleFor(paths.landing)).toBe("JackiOh: 1v1 card game in your browser");
    expect(documentTitleFor(paths.login)).toBe("Sign in · JackiOh");
    expect(documentTitleFor(paths.practice)).toBe("Practice · JackiOh");
    expect(documentTitleFor(paths.decks)).toBe("Decks · JackiOh");
    expect(documentTitleFor(paths.play)).toBe("Play · JackiOh");
    expect(documentTitleFor(paths.account)).toBe("Account · JackiOh");
    expect(documentTitleFor(paths.activate)).toBe("Finish signing up · JackiOh");
    expect(documentTitleFor(paths.privacy)).toBe("Privacy policy · JackiOh");
    expect(documentTitleFor(paths.terms)).toBe("Terms of service · JackiOh");
    expect(documentTitleFor(paths.copyright)).toBe("Copyright · JackiOh");
    expect(documentTitleFor(paths.match("m-1"))).toBe("Match · JackiOh");
    expect(documentTitleFor("/nope")).toBe("Page not found · JackiOh");
  });

  it("points the canonical link at the site's own address for the path, and at nothing for a 404", () => {
    expect(canonicalUrlFor(paths.landing)).toBe(`${SITE_ORIGIN}/`);
    expect(canonicalUrlFor(paths.practice)).toBe(`${SITE_ORIGIN}/practice`);
    expect(canonicalUrlFor(paths.terms)).toBe(`${SITE_ORIGIN}/terms`);
    expect(canonicalUrlFor("/nope")).toBeNull();
  });

  it("follows the path as the player moves", async () => {
    at(paths.privacy);
    render(<App />);
    await waitFor(() => {
      expect(document.title).toBe("Privacy policy · JackiOh");
    });
    expect(canonical()).toBe(`${SITE_ORIGIN}/privacy`);
    expect(document.head.querySelectorAll('link[rel="canonical"]')).toHaveLength(1);

    cleanup();
    at("/nope");
    render(<App />);
    await waitFor(() => {
      expect(document.title).toBe("Page not found · JackiOh");
    });
    expect(canonical()).toBeNull();
  });
});
