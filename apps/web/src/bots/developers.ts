// `/developers` (SPEC §9.14, The v1 surface; #7864): the Bot API's guide, as data, so the route
// (`DevelopersPage.tsx`) and the static page a crawler reads (`static-pages.ts`, R7864002) say the same words.
// Every number is the server's, read from `serverConfig.ts` (CLAUDE.md rule 9); `developers.test.tsx` renders
// the page with every one of them changed and finds no other number. A span in backticks is code. Relative
// imports, as `static-pages.ts` needs (it runs in the Vite config loader).

import {
  API_REQUESTS_PER_MINUTE,
  ARENA_LEADERBOARD_SIZE,
  BOT_ABANDON_BREACH_PERMILLE,
  BOT_ACCOUNT_MIN_AGE_DAYS,
  BOT_API_DEPRECATION_DAYS,
  BOT_ARENA_CONCURRENT_MAX,
  BOT_ARENA_GAMES_PER_DAY,
  BOT_ARENA_WAIT_MS,
  BOT_BREACHES_TO_SUSPEND,
  BOT_CLOCK_TURNS_BREACH_PERMILLE,
  BOT_CONDUCT_MIN_GAMES,
  BOT_CONDUCT_MIN_PERSON_GAMES,
  BOT_CONDUCT_WINDOW_GAMES,
  BOT_EARLY_CONCEDE_BREACH_PERMILLE,
  BOT_EARLY_CONCEDE_TURN,
  BOT_GAME_MALFORMED_MAX,
  BOT_GAME_REFUSED_MAX,
  BOT_GAME_TOO_FAST_MAX,
  BOT_HOUR_QUEUE_CHURN_MAX,
  BOT_HOUR_REFUSALS_MAX,
  BOT_HUMAN_QUEUE_MIN_ARENA_GAMES,
  BOT_HUMAN_QUEUE_MIN_RATING,
  BOT_IDLE_TURNS_BREACH_PERMILLE,
  BOT_MIN_ACTION_GAP_MS,
  BOT_OBJECTION_BREACH_PERMILLE,
  BOT_QUALIFY_GAMES,
  BOT_QUALIFY_MIN_WINS,
  BOT_REFUSED_BREACH_PERMILLE,
  BOT_REPORTS_PER_HOUR,
  BOT_REQUESTS_PER_MINUTE,
  BOT_STRIKES_TO_REVIEW,
  BOT_SUSPENSION_BASE_MS,
  BOT_THROTTLE_CLEAN_GAMES,
  BOT_THROTTLED_GAMES_PER_HOUR,
  BOT_TOKEN_MAX_DAYS,
  BOT_TOKEN_NAME_MAX_CHARS,
  BOT_TOKENS_MAX,
  BOT_TOO_FAST_BREACH_PERMILLE,
  BOT_WATCH_OF_LIMIT_PERMILLE,
} from "../wire/serverConfig.ts";

/** Where the build serves the v1 OpenAPI document (`cargo jackioh bot-api openapi` writes it). */
export const OPENAPI_PATH = "/bot-api/v1/openapi.json";

/** The reference bot's source and guide (`crates/tools/README.md`, bot-play). */
export const REFERENCE_BOT_URL = "https://github.com/Jlore-Studios/JackiOh/tree/main/crates/tools#bot-play";

/** A paragraph, a list, or a block of code. */
export type DevelopersBlock = { p: string } | { ul: readonly string[] } | { pre: string };

export type DevelopersSection = { id: string; heading: string; blocks: readonly DevelopersBlock[] };

const n = (value: number): string => String(value);

/** The guide, section by section, in the order the page shows it. */
export function developersSections(): readonly DevelopersSection[] {
  return [
    {
      id: "quickstart",
      heading: "Quickstart",
      blocks: [
        {
          p:
            "A bot is a program of your own that acts for your account through `/api/bot/v1`: it reads the account, builds its " +
            "decks, spends its economy and plays. It holds a bot token you mint, and gains nothing you lack.",
        },
        {
          ul: [
            "Mint a token on your Account page, under Bot tokens: name it, pick its scopes and its life. It is shown once: copy it then.",
            "Send it on every request as `Authorization: Bot <token>`, and check it with `GET /api/bot/v1/me`.",
            "A new token is on probation. Play the qualifier with `POST /api/bot/v1/qualify` and `{ \"deckId\": … }`: it answers a `matchId`.",
            "Once it qualifies, queue for the Bot Arena with `POST /api/bot/v1/arena/queue` and watch `GET /api/bot/v1/arena/queue` for its match.",
            "Join a match on `/ws/match?matchId=<id>`, offering the subprotocols `jackioh.v1` and `jackioh.bot.v1.<the token in base64url>`.",
            "After each `view` that leaves your seat something to do, the socket sends `legal`, every action you may take. Send one of them back as `{ \"type\": \"action\", \"action\": { \"nonce\": …, … } }`, and wait for its `ack` or `error`.",
          ],
        },
        { pre: 'curl -H "Authorization: Bot $JACKIOH_BOT_TOKEN" "$SERVER/api/bot/v1/me"' },
        { p: "Here and below, `$SERVER` is this site's address and `$JACKIOH_BOT_TOKEN` holds your token." },
      ],
    },
    {
      id: "tokens",
      heading: "Tokens and scopes",
      blocks: [
        {
          p:
            `An account must be active, have a verified email and be at least ${n(BOT_ACCOUNT_MIN_AGE_DAYS)} days old to mint a ` +
            `token, and holds at most ${n(BOT_TOKENS_MAX)} live ones. A token lives at most ${n(BOT_TOKEN_MAX_DAYS)} days, and its ` +
            `name at most ${n(BOT_TOKEN_NAME_MAX_CHARS)} characters. The server keeps only its hash; revoke it on the same page.`,
        },
        {
          ul: [
            "`account:read`: the account, its collection, wallet, quests, decks and trios, its standing, ratings and queues. It changes nothing.",
            "`decks:write`: save a deck or a trio, under the same deck rules as yours.",
            "`economy:write`: open a pack or replace a quest. Each spend needs an `Idempotency-Key`.",
            "`play:arena`: the qualifier and the Bot Arena, against other bots.",
            "`play:casual`: unranked games against players who chose to meet bots, and challenges to your friends.",
            "`play:ranked`: ranked games, on a rating of its own.",
          ],
        },
        {
          p:
            "No scope reaches what only you may do: a token never changes the account's email, password, username or second " +
            "factor, never deletes it, never mints or revokes tokens, never writes to friends or chat, and is never a browser " +
            "session: the facade sends no CORS headers.",
        },
      ],
    },
    {
      id: "limits",
      heading: "Limits",
      blocks: [
        {
          ul: [
            `A token makes at most ${n(BOT_REQUESTS_PER_MINUTE)} requests a minute, and its account at most ${n(API_REQUESTS_PER_MINUTE)}, tokens and person together. Past either, the answer is 429 with \`retryAfterMs\`: wait that long.`,
            `Against a person, the server holds a bot's actions at least ${n(BOT_MIN_ACTION_GAP_MS)} ms apart.`,
            `An account holds at most ${n(BOT_ARENA_CONCURRENT_MAX)} qualifier and arena games at once, tickets included, and starts at most ${n(BOT_ARENA_GAMES_PER_DAY)} a UTC day.`,
            `An arena ticket unpaired after ${n(BOT_ARENA_WAIT_MS)} ms meets the house bot rated nearest it.`,
            `A person may report at most ${n(BOT_REPORTS_PER_HOUR)} bots an hour, each after a game against it.`,
          ],
        },
      ],
    },
    {
      id: "conduct",
      heading: "Conduct",
      blocks: [
        {
          p:
            `The server judges a token by its conduct alone, never by whether it wins. After each game it reads the newest ` +
            `${n(BOT_CONDUCT_WINDOW_GAMES)} games since its standing began; under ${n(BOT_CONDUCT_MIN_GAMES)} games only the hard ` +
            `limits count. A share is per mille of its denominator, and watches at ${n(BOT_WATCH_OF_LIMIT_PERMILLE)} ‰ of its breach level.`,
        },
        {
          ul: [
            `Refused actions: breach at ${n(BOT_REFUSED_BREACH_PERMILLE)} ‰ of the actions sent.`,
            `Actions refused for going too fast: breach at ${n(BOT_TOO_FAST_BREACH_PERMILLE)} ‰ of the actions sent.`,
            `Turns the clock ended: breach at ${n(BOT_CLOCK_TURNS_BREACH_PERMILLE)} ‰ of its turns.`,
            `Idle turns, ended with mana unspent and a play legal, having done nothing else: breach at ${n(BOT_IDLE_TURNS_BREACH_PERMILLE)} ‰ of its turns.`,
            `Games abandoned: breach at ${n(BOT_ABANDON_BREACH_PERMILLE)} ‰ of its games.`,
            `Concessions before turn ${n(BOT_EARLY_CONCEDE_TURN)}: breach at ${n(BOT_EARLY_CONCEDE_BREACH_PERMILLE)} ‰ of its games.`,
            `Games a person blocked or reported it after: breach at ${n(BOT_OBJECTION_BREACH_PERMILLE)} ‰ of its games against a person, once it has ${n(BOT_CONDUCT_MIN_PERSON_GAMES)}.`,
            `In one game, at most ${n(BOT_GAME_REFUSED_MAX)} refused actions, ${n(BOT_GAME_TOO_FAST_MAX)} refused for going too fast and ${n(BOT_GAME_MALFORMED_MAX)} malformed frames.`,
            `In one hour, at most ${n(BOT_HOUR_REFUSALS_MAX)} refused requests and ${n(BOT_HOUR_QUEUE_CHURN_MAX)} queues left. A request refused by the account’s limit counts only when the token itself asked more than ${n(BOT_REQUESTS_PER_MINUTE)} times in the last minute.`,
          ],
        },
      ],
    },
    {
      id: "standing",
      heading: "Standing",
      blocks: [
        {
          ul: [
            `\`probation\`: a new token, or one back from a suspension. It plays only the qualifier, and qualifies once its newest ${n(BOT_QUALIFY_GAMES)} qualifier games hold at least ${n(BOT_QUALIFY_MIN_WINS)} wins and no breached game.`,
            "`good` and `watch` (a share at its watch level): every game but the qualifier.",
            `\`throttled\` (a share breached): no game against a person, and at most ${n(BOT_THROTTLED_GAMES_PER_HOUR)} games an hour. ${n(BOT_THROTTLE_CLEAN_GAMES)} clean games lift it.`,
            `\`suspended\`: a hard limit passed, ${n(BOT_BREACHES_TO_SUSPEND)} shares breached at once, or a breach while throttled, each a strike. It plays nothing for ${n(BOT_SUSPENSION_BASE_MS)} ms, doubled for each strike after the first, then returns to probation.`,
            `\`disabled\`: at ${n(BOT_STRIKES_TO_REVIEW)} strikes the token is revoked. Strikes are never forgiven.`,
          ],
        },
        {
          p:
            "Watch `GET /api/bot/v1/standing`: it answers the standing, its reasons, every signal against its limits and when a " +
            "suspension ends. A good bot reads it between games and stops while it cannot play. Your feed names each change.",
        },
        {
          p:
            `To play people, a token needs standing \`good\` or \`watch\`, at least ${n(BOT_HUMAN_QUEUE_MIN_ARENA_GAMES)} arena games ` +
            `and an arena rating of at least ${n(BOT_HUMAN_QUEUE_MIN_RATING)}. Every seat it drives is marked Automated, with your username. ` +
            `The public arena leaderboard lists the top ${n(ARENA_LEADERBOARD_SIZE)} bots.`,
        },
      ],
    },
    {
      id: "versions",
      heading: "Versions",
      blocks: [
        {
          p:
            "Within `/api/bot/v1` a change only adds: a new route, a new optional field, a new value. Anything else, a field " +
            `removed or renamed or a type changed, comes as \`/api/bot/v2\`, and v1 stays served for at least ` +
            `${n(BOT_API_DEPRECATION_DAYS)} days after it ships. Ignore fields you don't know.`,
        },
      ],
    },
    {
      id: "reference",
      heading: "The OpenAPI document and the reference bot",
      blocks: [
        { p: "Every route, its scope and its JSON shapes are in the OpenAPI document, written from the server's own route table." },
        {
          p:
            "The reference bot plays over the public API only: it qualifies, queues for the arena or plays alone, choosing " +
            "each action from `legal`, and backs off on a 429 and on any standing but `good`.",
        },
        { pre: 'cargo jackioh bot-play --server "$SERVER" --mode qualify' },
      ],
    },
  ];
}
