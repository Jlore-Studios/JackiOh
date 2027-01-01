-- ============================================================================
-- Migration 0155: the complexity level of a Jlore Jlards game
-- (SPEC §9.5, §19.9; R10807000, R10807001; issue #10807)
-- ============================================================================
-- Whoever makes a Jlore Jlards game picks one of four levels (R10807000), and
-- every fold of it deals the level it was played at. So:
--
--   * public.matches.room_jlards_complexity  on an `open` row, the room's
--                                            host's level, beside
--                                            room_format_pick (0113), which
--                                            the room plays;
--   * public.matches.jlards_complexity       the level a match was dealt at,
--                                            frozen beside jlards_edition
--                                            (0147), which a rebuild, a
--                                            replay, the reaper and a rematch
--                                            read.
--
-- Both are nullable, and null is level 4, the whole mode: a row stored before
-- this migration reads as it was played, and a server from before it, still
-- serving while a deploy replaces it, keeps writing rows that read as what it
-- plays. Two columns and not one, because such a server may join a room made
-- after the deploy: it plays level 4 and leaves `jlards_complexity` null.
--
-- TRUST BOUNDARY: unchanged. `matches` stays unreachable to client roles
-- (0004); no grant and no policy moves.
--
-- Apply order: ... -> 0153 -> 0154 -> 0155 (this file). Safe to re-apply: the
-- columns are added if missing, and the checks and comments are idempotent.
-- ============================================================================

alter table public.matches add column if not exists room_jlards_complexity smallint;

alter table public.matches drop constraint if exists matches_room_jlards_complexity_check;
alter table public.matches add constraint matches_room_jlards_complexity_check
  check (room_jlards_complexity between 1 and 4);

alter table public.matches add column if not exists jlards_complexity smallint;

alter table public.matches drop constraint if exists matches_jlards_complexity_check;
alter table public.matches add constraint matches_jlards_complexity_check
  check (jlards_complexity between 1 and 4);

comment on column public.matches.room_jlards_complexity is
  $$R10807001: on an `open` row, a Jlore Jlards room's host's complexity level,
  1 to 4, which the room plays. Null is the whole mode (4), and a room of any
  other mode. Meaningless once the row is a match: `jlards_complexity` holds
  what it plays.$$;

comment on column public.matches.jlards_complexity is
  $$R10807001: the complexity level a Jlore Jlards match was dealt at, 1 to 4.
  Null is the whole mode (4, every match before 0155), and a match of any
  other mode. A rematch plays it again.$$;
