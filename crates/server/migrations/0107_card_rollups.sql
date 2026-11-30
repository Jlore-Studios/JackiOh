-- ============================================================================
-- Migration 0107: the card totals of the versions no reader shows per version,
-- rolled up into one row per play version (issue #5368, R5368000)
-- ============================================================================
-- Serves SPEC §9.11, R4965000, R5174000, R5366000, R5387000 and R5368000.
--
-- `card_tallies` (0106) and `card_totals` (0041) hold a row per card for
-- every shipped version, a few thousand a version, in both databases, and
-- grow with every ship (#5174). Only the versions the kept snapshot keeps as
-- filed (`api::stats::snapshot_filing`, R4965000) are read per version: an
-- older one is read only to be folded into one total per play version, for
-- the play versions' table (R4675001) and the Hall of Fame (R4681001), and
-- by a dev account's older patch.
--
-- Once a version falls before that run, the retention loop moves its rows,
-- in one transaction per version (`stats_totals_roll_up` in src/db/pg.rs):
--   * `card_rollups`: each card's row added into its play version's (R4675000)
--     under the play version's first version, keyed as `card_tallies`, with
--     its 53 tally columns in the same order and `card_totals`' `turns` and
--     `co`, `co` cut to CO_PLAYED_KEPT (R5387000). A token's row, and one of
--     a card with no play version there, goes to the thin table alone, as the
--     snapshot dropped it before (R4965000);
--   * `card_thin_tallies`: each row's fourteen breakdowns, per version, which
--     a dev account's older patch still reads (R5368000 names what it loses);
--   * then the version's `card_tallies` and `card_totals` rows are deleted.
-- An every-version read (`Reach::Folded`, the play rates) reads
-- `card_tallies` and `card_rollups`; a read that names its patches reads
-- `card_tallies` and `card_thin_tallies`. The migration rolls nothing up
-- itself: every migration runs on the server's boot, before it answers
-- (R5387000), and the loop rolls a few versions a pass.
--
-- Measured (2026-11-30) on postgres:16 in Docker, over 530,604 synthetic rows
-- of each table (staging held about 531,000 on 2026-11-30): 289 versions of
-- 612 cards under three keys, every row with ten breakdowns, 6% with a swing
-- tally, 1% with choices, each `turns` of 10 turns and each `co` of 64 cards
-- with their record ids, and each card's play versions opening every 60
-- versions (about 5 a card). The 259 oldest versions were then rolled up by a
-- stand-in in SQL (each play version's counts summed; its sums, choices and
-- drills one version's, a sum's size), and `vacuum full` run on all four:
--   before: card_tallies 530,604 rows, 235 MB; card_totals 530,604 rows,
--           2,286 MB (2,095 MB of it TOAST); 2,521 MB in all.
--   after:  card_tallies 55,080 rows, 25 MB; card_totals 55,080 rows,
--           237 MB; card_rollups 9,720 rows, 53 MB; card_thin_tallies
--           475,524 rows, 129 MB; 444 MB in all.
-- So card_totals keeps a tenth of its rows and bytes (the 30 kept versions),
-- and the thin rows, about 280 bytes each with their key, are what grows with
-- every version shipped. Not yet run on a copy of staging's own tables.
--
-- TRUST BOUNDARY: as the totals (0041, 0106). RLS on, no policy and no
-- grant: only service_role (BYPASSRLS) reads or writes either table. Neither
-- holds an account or a game.
--
-- Apply order: ... -> 0106 -> 0107 (this file).
-- Safe to re-apply: every statement is guarded.
-- ============================================================================

create table if not exists public.card_rollups (
  patch  text not null,
  source text not null,
  mode   text not null,
  pilot  text not null,
  card   text not null,
  in_deck_games                 integer not null default 0,
  in_deck_wins                  integer not null default 0,
  in_deck_draws                 integer not null default 0,
  opening_hand_games            integer not null default 0,
  opening_hand_wins             integer not null default 0,
  opening_hand_draws            integer not null default 0,
  going_first_games             integer not null default 0,
  going_first_wins              integer not null default 0,
  going_first_draws             integer not null default 0,
  going_second_games            integer not null default 0,
  going_second_wins             integer not null default 0,
  going_second_draws            integer not null default 0,
  played_games                  integer not null default 0,
  played_wins                   integer not null default 0,
  played_draws                  integer not null default 0,
  drawn_not_played_games        integer not null default 0,
  drawn_not_played_wins         integer not null default 0,
  drawn_not_played_draws        integer not null default 0,
  played_radiant_games          integer not null default 0,
  played_radiant_wins           integer not null default 0,
  played_radiant_draws          integer not null default 0,
  played_normal_games           integer not null default 0,
  played_normal_wins            integer not null default 0,
  played_normal_draws           integer not null default 0,
  seen_radiant_games            integer not null default 0,
  seen_radiant_wins             integer not null default 0,
  seen_radiant_draws            integer not null default 0,
  seen_normal_games             integer not null default 0,
  seen_normal_wins              integer not null default 0,
  seen_normal_draws             integer not null default 0,
  created_played_games          integer not null default 0,
  created_played_wins           integer not null default 0,
  created_played_draws          integer not null default 0,
  created_not_played_games      integer not null default 0,
  created_not_played_wins       integer not null default 0,
  created_not_played_draws      integer not null default 0,
  created_played_radiant_games  integer not null default 0,
  created_played_radiant_wins   integer not null default 0,
  created_played_radiant_draws  integer not null default 0,
  created_played_normal_games   integer not null default 0,
  created_played_normal_wins    integer not null default 0,
  created_played_normal_draws   integer not null default 0,
  swing_played          bigint[],
  swing_acting          bigint[],
  swing_facing          bigint[],
  swing_made            jsonb,
  swing_held            bigint not null default 0,
  created_swing_played  bigint[],
  created_swing_acting  bigint[],
  created_swing_facing  bigint[],
  created_swing_made    jsonb,
  created_swing_held    bigint not null default 0,
  choices               jsonb,
  turns                 jsonb not null default '{}'::jsonb,
  co                    jsonb not null default '{}'::jsonb,
  primary key (patch, source, mode, pilot, card),
  constraint card_rollups_source_check check (source in ('live', 'dev')),
  constraint card_rollups_mode_check   check (mode in ('bo1', 'bo3', 'random')),
  constraint card_rollups_pilot_check  check (pilot in ('human', 'ai')),
  -- CARD_TALLIES_SWING_SLOTS (src/config.rs), as card_tallies' (0106).
  constraint card_rollups_swing_played_check
    check (swing_played is null or cardinality(swing_played) = 44),
  constraint card_rollups_swing_acting_check
    check (swing_acting is null or cardinality(swing_acting) = 44),
  constraint card_rollups_swing_facing_check
    check (swing_facing is null or cardinality(swing_facing) = 44),
  constraint card_rollups_created_swing_played_check
    check (created_swing_played is null or cardinality(created_swing_played) = 44),
  constraint card_rollups_created_swing_acting_check
    check (created_swing_acting is null or cardinality(created_swing_acting) = 44),
  constraint card_rollups_created_swing_facing_check
    check (created_swing_facing is null or cardinality(created_swing_facing) = 44)
) with (fillfactor = 80);

comment on table public.card_rollups is
  $$R5368000: one card's totals over every version of one play version
  (R4675000) before the run the kept snapshot holds as filed, filed under its
  first version, for one source, mode and pilot: card_tallies' columns, in
  order, then card_totals' turns and co (co kept to CO_PLAYED_KEPT,
  R5387000). The retention loop adds a version's rows in and deletes them.
  Server-only.$$;

alter table public.card_rollups enable row level security;

-- TRUST BOUNDARY: RLS on, no policy, no grant, as the totals (0041).
revoke all on public.card_rollups from public, anon, authenticated;

create table if not exists public.card_thin_tallies (
  patch  text not null,
  source text not null,
  mode   text not null,
  pilot  text not null,
  card   text not null,
  in_deck_games                 integer not null default 0,
  in_deck_wins                  integer not null default 0,
  in_deck_draws                 integer not null default 0,
  opening_hand_games            integer not null default 0,
  opening_hand_wins             integer not null default 0,
  opening_hand_draws            integer not null default 0,
  going_first_games             integer not null default 0,
  going_first_wins              integer not null default 0,
  going_first_draws             integer not null default 0,
  going_second_games            integer not null default 0,
  going_second_wins             integer not null default 0,
  going_second_draws            integer not null default 0,
  played_games                  integer not null default 0,
  played_wins                   integer not null default 0,
  played_draws                  integer not null default 0,
  drawn_not_played_games        integer not null default 0,
  drawn_not_played_wins         integer not null default 0,
  drawn_not_played_draws        integer not null default 0,
  played_radiant_games          integer not null default 0,
  played_radiant_wins           integer not null default 0,
  played_radiant_draws          integer not null default 0,
  played_normal_games           integer not null default 0,
  played_normal_wins            integer not null default 0,
  played_normal_draws           integer not null default 0,
  seen_radiant_games            integer not null default 0,
  seen_radiant_wins             integer not null default 0,
  seen_radiant_draws            integer not null default 0,
  seen_normal_games             integer not null default 0,
  seen_normal_wins              integer not null default 0,
  seen_normal_draws             integer not null default 0,
  created_played_games          integer not null default 0,
  created_played_wins           integer not null default 0,
  created_played_draws          integer not null default 0,
  created_not_played_games      integer not null default 0,
  created_not_played_wins       integer not null default 0,
  created_not_played_draws      integer not null default 0,
  created_played_radiant_games  integer not null default 0,
  created_played_radiant_wins   integer not null default 0,
  created_played_radiant_draws  integer not null default 0,
  created_played_normal_games   integer not null default 0,
  created_played_normal_wins    integer not null default 0,
  created_played_normal_draws   integer not null default 0,
  primary key (patch, source, mode, pilot, card),
  constraint card_thin_tallies_source_check check (source in ('live', 'dev')),
  constraint card_thin_tallies_mode_check   check (mode in ('bo1', 'bo3', 'random')),
  constraint card_thin_tallies_pilot_check  check (pilot in ('human', 'ai'))
);

comment on table public.card_thin_tallies is
  $$R5368000: the fourteen breakdowns of one card's card_tallies row
  (<name>_games, _wins and _draws, in card_tallies' order) of a version the
  retention loop rolled up, keyed as card_tallies: what a read that names
  that version (a dev account's older patch) reads in its place. Its swing
  tallies, choices, turns and co-played counts are in card_rollups alone.
  Server-only.$$;

alter table public.card_thin_tallies enable row level security;

-- TRUST BOUNDARY: RLS on, no policy, no grant, as the totals (0041).
revoke all on public.card_thin_tallies from public, anon, authenticated;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon:          nothing.
-- authenticated: nothing on card_rollups or card_thin_tallies: no SELECT,
--                INSERT, UPDATE or DELETE, and no policy.
-- service_role:  BYPASSRLS covers every roll-up's upserts and deletes and
--                every load's read.
-- ============================================================================
