-- ============================================================================
-- Migration 0108: friends' dungeon runs (SPEC §15.14; R6063300-R6063302;
-- issue #6063)
-- ============================================================================
-- Serves R6063300. A dungeon run plays wholly in the browser (§15.1); a
-- signed-in player's client now also sends each run to the server while its
-- social socket is open, so the player's friends can open it on Play
-- together's Runs tab and fold it in their own browser. The server folds
-- nothing: it keeps what the owner sent and hands it to a friend.
--
--   * public.run_shares -- one row per run: `profile_id` is whose it is,
--     `run_id` the id the owner's client minted for it, `seed`, `daily` and
--     `catalog` (the catalog version it started on, §15.2) what a friend's
--     list shows and folds under, `started_at` and `updated_at` epoch ms (the
--     owner's start, the server's last write), `finished` whether it is won or
--     lost, `summary` the few numbers the list shows (the row reached, HP,
--     score, the enemy faced), as the owner's own fold read them, and `file`
--     the run file (§15.2's `RunFile`: the setup, the starting unlocks, the
--     action log).
--   * public.run_share_fights -- one row per finished fight of a kept run:
--     `fight` its number in the run, from 0, and `replay` the practice game's
--     replay input (its setup and log), which a friend's browser folds into
--     the steps the owner saw.
--
-- KEPT SMALL: an upload keeps its owner's newest unfinished run and newest
-- RUN_SHARE_KEPT finished ones and deletes the rest; the retention purge
-- deletes a run RUN_SHARE_RETENTION_DAYS after its last upload; turning
-- "Friends can see my dungeon runs" off deletes them all
-- (crates/server/src/config.rs, src/runs/).
--
-- TRUST BOUNDARY: as public.notifications (0093), RLS on, no policy and no
-- grant: only service_role (BYPASSRLS) reads or writes either table, and a
-- friend reads a run through GET /api/runs/:profileId/:runId, which checks
-- the friendship. A profile's deletion takes its runs, and a run's deletion
-- its fights (on delete cascade).
-- No data is changed or lost: this file only ADDS two tables.
--
-- Apply order: ... -> 0106 (card tallies) -> 0107 (card rollups) -> 0108 (this
-- file).
-- Safe to re-apply: create-if-not-exists, comment-on, revoke.
-- ============================================================================

create table if not exists public.run_shares (
  profile_id uuid not null references public.profiles(id) on delete cascade,
  run_id     text not null constraint run_shares_run_id_check check (char_length(run_id) between 1 and 64),
  seed       text not null constraint run_shares_seed_check check (char_length(seed) <= 64),
  daily      boolean not null,
  catalog    text constraint run_shares_catalog_check check (char_length(catalog) <= 64),
  started_at bigint not null,
  updated_at bigint not null,
  finished   boolean not null,
  summary    jsonb not null,
  file       jsonb not null,
  primary key (profile_id, run_id)
);

create table if not exists public.run_share_fights (
  profile_id uuid not null,
  run_id     text not null,
  fight      integer not null constraint run_share_fights_fight_check check (fight >= 0),
  replay     jsonb not null,
  primary key (profile_id, run_id, fight),
  constraint run_share_fights_run_fkey foreign key (profile_id, run_id)
    references public.run_shares (profile_id, run_id) on delete cascade
);

comment on table public.run_shares is
  $$R6063300 (SPEC §15.14, #6063): a signed-in player's dungeon runs, kept for their
  friends: the run file and the list's summary, at most one unfinished and
  RUN_SHARE_KEPT finished runs a player, each RUN_SHARE_RETENTION_DAYS after its last
  upload. The server's alone: RLS on, no policy, no grant.$$;

comment on table public.run_share_fights is
  $$R6063300 (SPEC §15.14, #6063): each finished fight's replay input of a kept run,
  numbered from 0, going with its run. The server's alone: RLS on, no policy, no grant.$$;

-- A friend's list reads the newest uploads of many owners; the retention purge reads by age.
create index if not exists run_shares_updated_at_idx on public.run_shares (updated_at);

alter table public.run_shares enable row level security;
alter table public.run_share_fights enable row level security;

revoke all on public.run_shares from public, anon, authenticated;
revoke all on public.run_share_fights from public, anon, authenticated;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon:          nothing.
-- authenticated: nothing on public.run_shares or public.run_share_fights -- no
--                SELECT, INSERT, UPDATE or DELETE, and no policy.
-- service_role:  BYPASSRLS covers the server's writes, reads, prune and purge.
-- ============================================================================
