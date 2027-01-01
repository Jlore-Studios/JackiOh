# Launch compliance: the owner's runbook (issue #757)

What the code does for the five items of the pre-launch checklist in #757, and what is left to a
person; and, since #970, how to read the chat reports players file (section 6). None of this is legal advice: have a lawyer read `/terms`, `/privacy`, `/copyright` and the
age screen's wording before launch, and remove each page's `DRAFT — needs owner and legal review`
line only after that review. The owner approved `/terms` and `/privacy` as they read with the Bot API
(#7865) and took their lines out; `/copyright` keeps its line (`privacy.test.tsx` holds both).

## 1. DMCA agent and `/copyright`

- Register a designated agent with the U.S. Copyright Office's DMCA directory
  (copyright.gov/dmca-directory, $6). The contact is public. The agent needs a street address (a post
  office box only with the Office's waiver) and a telephone number, as well as the email.
- The site's contact email, for legal notices, data requests and questions, is `CONTACT_EMAIL` in
  `apps/web/src/routes/SiteFooter.tsx`. The footer, `/terms`, `/privacy`, `/copyright`
  and `apps/web/public/.well-known/security.txt` name it. It is `support@jackioh.com`, which Cloudflare Email
  Routing forwards to an owner's inbox (`infra/cloudflare.json`, `email_routing`). Register the agent with
  the same email, or change all of them together. Changing it changes the Terms' and the Privacy
  Policy's text, so follow section 4.
- The registration lapses after three years. Put a renewal reminder in the calendar for a month
  before it does.
- Put the registered name, postal address and telephone number into `/copyright`, in place of the
  paragraph marked `data-owner-slot="dmca-agent"` in `apps/web/src/routes/copyright.tsx` (the email
  is already there).
  Change `COPYRIGHT_LAST_UPDATED` in the same file, and re-quote the page's text in
  `apps/web/static-pages.ts` (`PAGE_TEXT`; `src/static-pages.test.ts` fails until they match).
- The page is linked from the footer (`SiteFooter.tsx`) and from `/terms`.

## 2. The minimum age (R757000)

- `MIN_ACCOUNT_AGE_YEARS` in `crates/server/src/config.rs` is 13 (COPPA). Make it 16 if players in
  the EU are expected. Run `cargo test -p jackioh-server --test export_config` to rewrite
  `apps/web/src/wire/serverConfig.ts`, and commit both. `/terms` and `/privacy` read the constant,
  so their text follows; the change is a change to both pages, so change their dates and
  `TERMS_VERSION` too (section 4).
- Changing the minimum asks no existing account again. Each age check records the minimum it was
  checked against (`age_checks.min_age`).
- What is kept: that the check passed, when, and the minimum. Never the birth month or year, and the
  request is never logged.

### A user found to be under the minimum

1. Find the account in the Supabase dashboard (Authentication → Users) by its address.
2. If the player is in a live match, a live co-op game, a live Battlegrounds game or an unfinished Conquest series, wait for
   it to end: the deletion is refused until then (migrations 0012 and 0051).
3. Delete the user in the dashboard. That deletes from `auth.users`, which fires
   `on_auth_user_deleted` and removes the profile and every row that is only theirs, as "Delete my
   account" does (migration 0012). There is no parental-consent route.
4. Answer whoever reported it from a role address, without saying more about the account than that
   it was removed.

## 3. Accessibility

- `e2e/cypress/e2e/38-accessibility.cy.ts` runs axe-core over every route and both boards in the
  daily run, at 1280x720 and again at a phone's 390x844 (#1561), and fails on any serious or
  critical WCAG 2.2 A/AA violation not listed with its reason in `e2e/support/axe-exceptions.ts`.
  An exception that no longer fires fails it too, so the list only holds what is still true.
- Lighthouse is run by hand: Chrome's DevTools, Lighthouse, Accessibility only, on the deployed
  site; file what it finds as an issue.
- No page claims conformance; keep it that way until a person has audited the site with assistive technology.

## 4. Changing the Terms or the Privacy Policy (R757001)

1. Edit the page. Set its `TERMS_LAST_UPDATED` (`apps/web/src/routes/terms.tsx`) or
   `PRIVACY_LAST_UPDATED` (`privacy.tsx`) to the day.
2. Set `TERMS_VERSION` in `crates/server/src/config.rs` to the terms' date, then the privacy
   policy's (`YYYY-MM-DD/YYYY-MM-DD`); `src/routes/privacy.test.tsx` fails until it matches. A page
   that already changed today keeps its date, and its half of the version takes a letter instead:
   `b` for the second change that day, then `c` (`2026-10-15b/2026-10-15`, R970001). Run the
   export test above and commit `serverConfig.ts`.
   The same test file's `AGREED_TEXT` holds a row per version, the SHA-256 of both pages' English
   text, and fails on any change to the words (`MIN_ACCOUNT_AGE_YEARS`, the one number the pages read
   from the configuration, included) until the version moves. Add the new version's row with the
   digest the failure prints; never edit an old row.
3. Re-quote the changed text in `apps/web/static-pages.ts`.
4. Every account is asked to agree again, on its next gated screen (never on `/account` and never in
   a match). Staging gets the change on merge and production with the next promotion, the site
   and its server together (`docs/deploy-cloudflare.md` §2). Ship a terms change to production
   sooner: `/promote` on the `production merge` issue, which merges once its super run passes.
5. Each agreement is a row of `terms_acceptances` (account, version, source, time). Accounts made
   before migration 0034 hold a `baseline` row at their creation time.

## 5. Canceling

JackiOh has no payments or subscriptions, so there is nothing to cancel; "Delete my account" on
`/account` removes an account. A paid feature must bring a cancel button in settings, renewal
reminders and a notice before charging.

## 6. Reviewing chat reports (B53, #970)

A player can report a message a friend sent them, with a reason (harassment, spam or other). Nothing
alerts anyone (each report writes one `chat.reported` line to the server's log): the reports wait in
`chat_reports` and are deleted with their message `CHAT_RETENTION_DAYS` (30) after it was sent, so
read them at least weekly.

1. From a checkout with the production environment (`DATABASE_URL` and the rest that `moderate`
   reads, `crates/server/README.md`), run
   `cargo run --release -p jackioh-server -- moderate chat-reports`. It changes nothing, and prints
   every report held, oldest first: when it was made and its reason, the reporter's and the
   sender's profile ids, and the message as stored (the word filter has already masked what it
   catches).
2. Judge each against the Terms' "Play fair" section. Abuse is grounds for a ban:
   `moderate ban <sender-profile-id>` (each report prints the line). A ban lands at once: the
   account's next request, chat included, answers `account_banned`.
3. Nothing marks a report done: the next run lists it again until its message is purged.

## 7. What the card statistics keep (R1044000, R1044001)

Each finished match leaves a game record (`game_records`, R376), which names no account: both
decklists, opening hands, draws and plays, and the result. As it is written it is added into the
card statistics' totals (`record_totals`, `card_tallies`, `card_totals`, `decklist_totals`, and, once a version is
rolled up, `card_rollups` and `card_thin_tallies`, R5368000), counts with no single
game in them. The retention loop empties a record's detail `GAME_RECORD_RAW_RETENTION_DAYS` (7) after
it was written and keeps only its id, source, mode, patch and time, so the same game is not counted
twice; the totals are kept as long as the statistics are. The Privacy Policy's "Card statistics that
don't identify you may be kept indefinitely" covers both, so this changed none of its words.

## 8. What the Terms say about AI opponents (R2614000, R3110000)

The ladder bots (SPEC §9.12) pass as people: nothing in the game marks one. The Terms' "AI opponents"
section (`apps/web/src/routes/terms.tsx`) is how players learn of them, as Hearthstone's patch notes
and Fortnite's support page are for theirs. It says only that ranked or a Rush battle (R8367000) may match a player with an AI
opponent when no one near their rank is available, and that nothing in the game marks which opponents
are AI. The owner dropped what one looks like and does, and that a friend's challenge is always that
friend (#3110); the bots themselves did not change (R1452).

- Keep it true. A change to when ranked may seat one (its modes, its ranks, or a new way to seat one)
  or to whether any seat is marked changes the section in the same pull request, and the Terms'
  version with it (section 4).
- Tuning a number changes none of its words: it says only "near your rank".
- Say what changed for players in the pull request's `## Player note` too, so the patch notes carry it,
  as Hearthstone's did.
- Whether this is enough under the EU AI Act's rule that people be told when they deal with an AI
  (Article 50, applying since 2 August 2026) is the lawyer's call; marking a bot's seat would be the
  change if it is not.

## 9. What the Terms and the Privacy Policy say about the Bot API (#7865, SPEC §9.14)

The Bot API lets a player's own program act for their account. The Terms' "Play fair" bans bots and
other automation except through it, and their "Bots" section sets what a bot's player answers for. A
player's bot is marked Automated wherever it plays; the ladder bots of section 8 are not, and their
section did not change.

What is kept for a bot token, and for how long (the Privacy Policy says it by category, as R3110000
asks; the numbers are here):

| What | Where | Kept |
| --- | --- | --- |
| The token's SHA-256 (never the token), name, scopes, times (made, expires, last used, revoked), last IP hash, standing, its reasons and strikes | `bot_tokens` | until the account is deleted, revoked or expired; a token lives at most `BOT_TOKEN_MAX_DAYS` (90) |
| Its ratings, ranked rows, seats, challenges and the reports against it | `bot_arena_ratings`, `bot_people_*`, `bot_reports`, `bot_challenges` | with the token's row (`on delete cascade`) |
| Its arena tickets, each with its deck and its caller's address hash | `bot_arena_tickets` | a closed one until the first purge `QUEUE_TICKET_CANCELLED_KEEP_SECONDS` (1 hour) after it closed, the token's newest staying with the token's row without the hash (R8776000) |
| A queue ticket's terms (a token's, or a person's unranked one) | `queue_ticket_terms` | with its ticket, and a token's with its row; the address hash until the first purge that finds the ticket no longer waiting and enqueued `QUEUE_TICKET_CANCELLED_KEEP_SECONDS` ago (R8776000) |
| What it did in each game | `bot_conduct` | `BOT_CONDUCT_RETENTION_DAYS` (90), and at the next purge once its token's row is gone (R7865001) |
| Its refused requests and queue churn per hour | `bot_hour_counts` | `BOT_HOUR_COUNTS_RETENTION_DAYS` (1), and at the next purge once its token's row is gone (R7865001) |
| Each change of its standing, in the owner's feed | `notifications` | `NOTIFICATIONS_KEEP` (100) rows an account, at most `NOTIFICATIONS_KEEP_DAYS` (30) |

All six constants are in `crates/server/src/config.rs`; the purge runs every
`RETENTION_PURGE_INTERVAL_SECONDS` (`api::retention::purge_bot_records`). An arena match's own row
(`bot_arena_matches`) names each seat's token and stays when an account goes, its owner set null, as
a match's does.

- Keep it true. A new table that names a token either cascades from `bot_tokens` or joins the purge,
  and a change to what is kept changes the policy's words and `TERMS_VERSION` with them (section 4).

## 10. What a Battlegrounds game keeps (R9256002, R9256005, R9257001, R9259004)

A game's row holds its whole lobby, sealed, only while it runs; the end drops it. What stays, for `GAME_RECORD_RAW_RETENTION_DAYS` (R9259005), is one row per seat:
the account, its hero, its place and whether the seat was dealt to a bot. It holds no name, card or time but the
game's, which is a match result's content under the Privacy Policy, so this changed none of its words. An account's
deletion waits for a live game and then empties its finished seats, the others' places staying. The mode is closed in
production; the Terms' "AI opponents" (section 8) must name it before it opens there, since a lobby seats bots and marks none
but a custom lobby's (R9258002), and a scan holds production's switch to that
(`r9257005_the_terms_name_battlegrounds_before_it_opens`).

A custom lobby (`battlegrounds_lobbies`, `battlegrounds_lobby_seats`; R9258000) holds, for each person in it, their account and
whether they are Ready, and no name. It goes with its time out (`BG_LOBBY_TTL_MS` after the last change), its last person, or, a
seat of it, the account. Its games leave what any other does, above.

Ranked (issue #9257) keeps three more things. The Privacy Policy covers each with "matches and how you play", kept to
"rank players", so its words stand:

| What | Where | Kept |
| --- | --- | --- |
| The account's rating, its games and top 4 places this season, and when it last played | `battlegrounds_ratings` | until the account is deleted (`on delete cascade`) |
| Its place in the queue: its rating and when it joined | `battlegrounds_tickets` | until the game starts, it leaves or it goes silent; or until the account is deleted |
| The rating before and after a ranked game | `battlegrounds_seats` | with the seat's row, naming nobody once the account is deleted |

Which ladder bot held a seat (`battlegrounds_seats.bot_profile_id`) is on the server alone, and no answer to a player has it.

Its statistics (issue #9259) keep three more, under the policy's same words:

| What | Where | Kept |
| --- | --- | --- |
| A person's ranked games: when, the place, the hero, the last warband and augments, the rating before and after | `battlegrounds_histories` | until the account is deleted (`on delete cascade`); only its owner reads it |
| The same games added up by hero | `battlegrounds_player_heroes` | as above |
| Counts by patch for each hero, card, augment and tribe | `battlegrounds_card_totals`, and what is public of them in `battlegrounds_published_stats` | for good, an account's deletion included: they name nobody and cannot be traced to an account |

## 11. The visitor's country (R9600000)

A first-time visitor whose browser reads English, or a language the game lacks, is offered the language of the country
their connection comes from. The Privacy Policy says so under "Why".

- Cloudflare works the country out for every request (`request.cf.country`). The Worker answers it at `GET /api/country`
  (`apps/edge/src/country.ts`), two letters or nothing: no IP address leaves it, no server wakes, and our code stores and
  logs nothing. Cloudflare's own traffic analytics count requests by country, as before.
- No third party looks anything up, and the browser is not fingerprinted.
- The page asks once, and only where an offer could be made. The one thing kept is on the device:
  `jackioh.locale.offerAnswered`, set by Yes or No thanks.
- Keep it true. Storing or logging the country, or using it for anything but the offer, changes the policy's words and
  `TERMS_VERSION` with them (section 4).

## 12. What is kept for a device account (#10417, SPEC §9.4)

A device account (guest play, on for staging, off in production; R10417000) is a profile, that its age check passed, its agreement to
the terms and, in `device_accounts`, its key's SHA-256 and the times it was made and last used, deleted together
`DEVICE_ACCOUNT_UNUSED_DAYS` (30) after its last use (R10417004). The check sends Cloudflare the token and no
address. While a visitor (a device account, or a signed-up account not active yet) is in a game, `guest_places` keeps a
keyed hash of their network and when they sat down, never the address, deleted within a reaper tick of the game's end
(R10639000). The Privacy Policy says all of this (its "What we collect", "Who sees it" and "How long"); keep it true.

For every account, one that signed up included, the server remembers the keyed hash of the network it was last heard
from, to leave games between two players on one network out of the card statistics (R10638001, `networks.rs`). It is in
memory only, never written to the database or a log, and dropped once the account is in no game and was last heard from
10 minutes ago. `uncounted_games` keeps which matches were left out and why, and names no account. Storing the hash, or
using it for anything else, changes the policy's words and `TERMS_VERSION` with them (section 4).

## 13. Cloudflare's check on a new account (R10423001)

An account becomes active only once Cloudflare Turnstile says its owner is not a program. The Privacy Policy says that
Cloudflare runs the check and sees the visitor's IP address and browser details.

- Cloudflare's script loads on two screens alone: `/activate`, before the account is active, and a visitor's guest
  screen (section 12). An active player never meets it again.
- The server sends Cloudflare the token and no address, and keeps neither the token nor the answer.
- `account_activations` keeps which account became active, its address as a hash and when, for
  `ACTIVATION_RETENTION_DAYS` (30): the address limits and `invite-clusters` read it (R10423002).
- Keep it true. Loading the script on another screen, or sending Cloudflare more, changes the policy's words and
  `TERMS_VERSION` with them (section 4).
