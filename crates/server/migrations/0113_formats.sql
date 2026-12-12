-- ============================================================================
-- Migration 0113: All Random is queued, paired, dealt and recorded by format
-- (SPEC §9.5, §9.9, R6368000, R6369000, R6370000)
-- ============================================================================
-- An All Random player picks a format to be paired on (R6368000): 'all'
-- (every shipped set, as before), 'random' (any format), or one format by its
-- id. Two picks pair only when `formats_pair` says so, and the match deals
-- both seats in the format `resolve_format` gives on the match seed. So:
--
--   * public.tickets.format_pick       a queue ticket's pick;
--   * public.matches.room_format_pick  on an `open` row, an All Random room's
--                                      host's pick, beside room_lean_set
--                                      (0036), which the room plays whatever
--                                      its joiner asks;
--   * public.matches.format            the format a match was dealt in, never
--                                      'random', frozen so every fold of it
--                                      (rebuild, replay, reaper, record)
--                                      generates the cards the game did
--                                      (R6369000).
--
-- Each is `text not null default 'all'`: a row stored before this migration
-- reads 'all', and a server from before it, still serving while a deploy
-- replaces it, keeps inserting rows that read 'all', which is what it plays.
--
-- The server is the only writer (no client role may insert a ticket or a
-- match row, 0004), and it writes only 'all', 'random' or the id of a format
-- (`FormatPick`). The checks below hold each column to that shape without
-- naming a format, as 0036's hold a lean without naming a set, so a format
-- added later needs no migration of its own: the server refuses an id it does
-- not know, and reading a stored one it does not know is an error, never
-- 'all'. `matches.format` also refuses 'random': a match plays one format or
-- every set.
--
-- TRUST BOUNDARY: unchanged. `tickets` keeps 0022's column whitelist for
-- `authenticated` (own rows only, RLS); the player's own pick is theirs to
-- read, so `format_pick` joins it beside `lean_set`. `matches` stays
-- unreachable to client roles (0004). A daily seek's pick rides in its
-- `daily_invites.choice` (0089), which no client role may read.
--
-- Apply order: ... -> 0111 -> 0112 -> 0113.
-- Safe to re-apply: the columns are added if missing, and the constraints,
-- comments and grant are idempotent.
-- ============================================================================

alter table public.tickets add column if not exists format_pick text not null default 'all';

alter table public.tickets drop constraint if exists tickets_format_pick_check;
alter table public.tickets add constraint tickets_format_pick_check
  check (format_pick ~ '^[a-z][a-z0-9-]{0,31}$');

alter table public.matches add column if not exists room_format_pick text not null default 'all';

alter table public.matches drop constraint if exists matches_room_format_pick_check;
alter table public.matches add constraint matches_room_format_pick_check
  check (room_format_pick ~ '^[a-z][a-z0-9-]{0,31}$');

alter table public.matches add column if not exists format text not null default 'all';

alter table public.matches drop constraint if exists matches_format_check;
alter table public.matches add constraint matches_format_check
  check (format ~ '^[a-z][a-z0-9-]{0,31}$' and format <> 'random');

comment on column public.tickets.format_pick is
  $$R6370000: an All Random ticket's format pick (R6368000): 'all' (every
  shipped set), 'random' (any format) or a format's id. It pairs only with a
  ticket whose pick `formats_pair` admits. 'all' in the other two modes, and on
  every ticket stored before 0113.$$;

comment on column public.matches.room_format_pick is
  $$R6370000: on an `open` row, an All Random room's host's format pick, which
  the room plays whatever its joiner asks; 'all' in other modes and before
  0113. Meaningless once the row is a match: `format` holds what it plays.$$;

comment on column public.matches.format is
  $$R6370000: the format a match's random decks were dealt in and its random
  pools prefer (R6369000), resolved on its seed: a format's id, or 'all' for
  every shipped set (every match before 0113, and every Best of 1 and
  Conquest game). Never 'random'. A rematch plays it again.$$;

grant select (format_pick) on public.tickets to authenticated;
