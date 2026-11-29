-- ============================================================================
-- Migration 0104: the card statistics' kept answers and the totals' generation
-- (issue #5364, R5364000)
-- ============================================================================
-- Serves SPEC §9.11, R3067000, R5174000 and R5364000.
--
-- The server kept the card statistics' figures in memory alone, so every boot
-- (a deploy, or the container waking from its sleep) loaded the totals again
-- before `/stats` could answer: 75 s cold on staging on 2026-11-28 (#5293).
-- These two tables let a server that boots answer at once.
--
-- `stats_totals_generation` is one row, the totals' generation: every fold
-- into the totals (0041's `stats_totals_add`, which the records' writes, the
-- development batches and `stats-import`/`stats-fold` all go through) bumps
-- it by one as its last statement, in its own transaction, so the row is held
-- from the bump to the commit alone. A fold of nothing bumps nothing.
--
-- `stats_answers` is one row per public answer the server keeps: `key` is
-- the route and the query it answers (`cards?mode=all&face=all`,
-- `games?mode=all`, `versions?mode=all&scope=all`,
-- `versions?mode=all&scope=major`, `play-rates`), `generation` the totals'
-- generation read before the load it was built from, `catalog_version` and
-- `build` the server that built it, `built_at` when (epoch ms), and `body` the
-- bytes the route sends, compressed at rest by TOAST as any `bytea` over its
-- threshold is. Only anyone's answers are kept: a dev account's never are
-- (R4677000).
--
-- TRUST BOUNDARY: as the totals (0041). RLS on, no policy and no grant: only
-- service_role (BYPASSRLS) reads or writes either table. Neither holds an
-- account or a game.
--
-- Apply order: ... -> 0103 -> 0104 (this file).
-- Safe to re-apply: every statement is guarded.
-- ============================================================================

create table if not exists public.stats_totals_generation (
  singleton  boolean primary key default true,
  generation bigint  not null default 0,
  constraint stats_totals_generation_singleton_check check (singleton)
);

insert into public.stats_totals_generation (singleton, generation) values (true, 0)
  on conflict (singleton) do nothing;

create table if not exists public.stats_answers (
  key             text   primary key,
  generation      bigint not null,
  catalog_version text   not null,
  build           text,
  built_at        bigint not null,
  body            bytea  not null
);

comment on table public.stats_totals_generation is
  $$R5364000: the card statistics' totals' generation, one row. Every fold
  into the totals bumps it by one in its own transaction, so a kept answer
  built at an older generation is known to miss folds. Server-only.$$;

comment on table public.stats_answers is
  $$R5364000: the card statistics' public answers a load built, one row per
  route and query (`key`), with the totals' generation, catalog version and
  build they were built from and the bytes the route sends (`body`). A server
  holding no figures answers from here at once. Server-only.$$;

alter table public.stats_totals_generation enable row level security;
alter table public.stats_answers enable row level security;

-- TRUST BOUNDARY: RLS on, no policy, no grant, as the totals (0041).
revoke all on public.stats_totals_generation from public, anon, authenticated;
revoke all on public.stats_answers from public, anon, authenticated;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon:          nothing.
-- authenticated: nothing on stats_totals_generation or stats_answers: no
--                SELECT, INSERT, UPDATE or DELETE, and no policy.
-- service_role:  BYPASSRLS covers every fold's bump, every write and every read.
-- ============================================================================
