# Writing for players

The client's voice guide. Every word the client shows a player follows it (buttons, headings,
labels, tooltips, accessible names, notices, errors, the coach, the log), in one voice: a friendly
host at the table. `src/writing.test.ts` checks what a machine can.

It covers the client's own words. The cards' text, the engine's and the server's sentences (shown
as they come, only translated), the legal pages (`src/routes/privacy.tsx`, `terms.tsx`,
`copyright.tsx`) and a crash's technical detail under a plain heading (kept for a bug report) are
not the client's to reword.

## Warm

- Talk to the player: "you" and "your". JackiOh is "we": "We couldn't send an email just now."
- Never blame. Say what happened, then what to do: "That code didn't work. Check the newest email
  we sent, or ask for a new code."
- An exclamation mark only for a cheer: "Quest complete!"

## Plain

- The words a player uses at the table. A word that needs a developer or a statistician to explain
  it gives way to what it means. No rule letters (Rule L4), sections (§2.1) or ruling numbers.

| Not this | This |
|---|---|
| standard error | the margin: about how far luck alone can move a rate |
| sample, sample size, artifact | games, "too few games" |
| Δ, delta | vs ("Played vs held") |
| Elo | rating |
| drill-down | details |
| SFX | sound effects |
| validate, re-validate | check, check again |
| seed, replay, "the server's" | what it means: "we couldn't check how it was played" |
| Failed to load …, Couldn't load …, Reading … | … didn't load; Loading … |

## Short

- One idea to a sentence. A button is a verb and what it acts on: "Copy code".
- As you'd say it aloud: can't, couldn't, isn't, you're, you'll (R8857000). "You are here" keeps its words.
- Say a thing once: "Your decks: 1 of 3 have won a game", not "1 of 3 decks have won".

## Consistent

- Sentence case: "Find a match", "Patch notes". Capitals only on the first word, on proper names (JackiOh,
  Jlore, a card, a set) and on the game's terms as the cards print them (Unit, Spell, Trap, Tribute,
  Radiant). Mode, feature and page names follow sentence case ("All random", "Dungeon run", "Almanac").
  `src/wording.test.ts` and `src/writing.test.ts` hold the words.
- A full stop ends a sentence; a button, a heading or a label has none.
- A count that can be 1 reads in the singular: "1 game", not "1 games".
- The straight apostrophe: can't, you're, as the cards, the engine and the server print it.
- Curly double quotes around a name or a phrase the player typed or will see: Delete “Aggro”?
- A day reads Dec 24, 2026 (`formatDay`), and a moment adds hours and minutes (`formatDateTime`, medium date and
  short time). Never 2026-12-24, never seconds.
- One character for the ellipsis, for something under way: "Loading your decks…".
- — for an aside, – for a range or a score (A–Z, You 1 – 1 Opponent), · between parts of a dense line.
- When something fails, say what didn't happen and what to do: "The card statistics didn't load."
- A player taps a card or the board, and presses a button or a key. Nobody clicks (R8857000).
- A unit of time stands off its number: "4 h left", "2 d 3 h left". A count comes first: "3 × Core pack"
  (R8857000).
- American spelling: color, behavior, center, favorite, canceled, labeled. A card's flavour line too,
  since a player reads it (#8005); the `flavour` field keeps its name.

## Translations

Every sentence has an entry in `src/i18n/zh-CN.json`. Reword the English and you rename its key,
reword the Chinese as plainly, and drop the old key.

## Glossary

The client follows shared conventions for names, actions, and directional controls.

### Case and names

Sentence case governs every label, heading, button, page and mode name. Only the first word is capitalized, except:
- A card's or keyword's catalog spelling (e.g. `Taunt`, `Charge`, card names).
- The game's terms as cards print them (e.g. `Unit`, `Spell`, `Field Spell`, `Trap`, `Tribute`, `Radiant`, `Health`, `Attack`, `Defense`, `Cost`, `Plague Counters`). A place keeps its small letter: a unit zone.
- Currencies and tickets (`Credits`, `Tickets`, `Coins`, `Embers`).
- Proper nouns (`JackiOh`, `Jlore`), sets (`Classic`, `Core`, `Meditative`, `Stinkyscape`, `Training Grounds`), and acronyms (`2FA`, `AI`).

Each page has exactly one name, shared across its heading (`PageTitle`), the command menu, the footer, and `<title>`:

| Page | One name |
|---|---|
| `/almanac` | Almanac |
| `/stats` | Statistics |
| `/privacy` | Privacy policy |
| `/terms` | Terms of service |
| `/account` | Account |
| `/dungeon` | Dungeon run |
| `/play` | Play |
| `/daily` | Daily games |
| `/together` | Friends |

One thing has one name in a sentence too (R8857000):

| Say | Not |
|---|---|
| the Almanac, the Collection, the Shop | in Almanac, in Collection, the shop |
| a lobby, a lobby code | a room, a room code |
| against the AI | vs AI |
| Unopened packs | Held packs |
| Win rate | Win % |
| Health | HP |
| statistics | stats (a card's Attack and Health alone are its stats) |
| your opponent | opponent |

### Verbs and actions

One verb names each action across all dialogs and screens:

| Verb | Action |
|---|---|
| Back | Leave an inner screen or return to the previous view. |
| Close | The name of a dialog's or sheet's ✕ (never a text label on a button: R3221000). |
| Dismiss | Take an inline notice or panel away: the practice game's earning notice, the Conquest explainer. |
| Cancel | Dismiss a modal confirmation without taking the action. |
| Leave | Abandon or exit an ongoing match, practice game, lesson, or dungeon fight. Never "Exit". |
| Stay | Remain in the game when prompted to leave or concede. |
| Create account | Submit the account registration form. |
| Done | Complete card selection or multi-step picker flow. |
| Try again | Ask again for what failed, or play again what was lost. Never "Retry". |
| Got it | Acknowledge a tutorial tip or discovery banner. |

"Leave without saving" is kept where Save and leave sits beside it or when abandoning a saved practice session.

### Navigation and back

Top bar navigation displays "Back" with `ArrowIcon`. When naming a destination explicitly, use "Back to <place>":

| Destination | Label |
|---|---|
| Top bar default | Back |
| Friends | Back to Friends |
| Lobby | Back to the lobby |
| Lessons | Back to lessons |
| Sign-in screen | Back to sign in |
| Decks / Workshop | Back to decks |

Directional arrow characters (`←`, `→`, `↑`, `↓`) must never start or end translated strings; arrows are rendered using `ArrowIcon` (`ArrowIcon direction="back"` or `direction="forward"`).
