-- ============================================================================
-- Migration 0139: what ranked Battlegrounds games add up to
-- (SPEC §18.14; R9259000, R9259001, R9259003, R9259004; issue #9259)
-- ============================================================================
-- 1. public.battlegrounds_card_totals: people's games added up, one row a
--    patch, kind and id. They name nobody, so an account's deletion leaves
--    them. No answer reads them: a row that moves as a game ends would say
--    which of its seats were people.
-- 2. public.battlegrounds_published_stats: the copy of a patch's totals that
--    is read, written again only after enough games (R9259003).
-- 3. public.battlegrounds_histories: a person's own ranked games. Its key is
--    what keeps a game from being counted or paid twice.
-- 4. public.battlegrounds_player_heroes: the same games added up by hero, so
--    no read scans them. '' is no hero: they left before a game dealt one.
-- 5. An index for the purge of finished games (R9259005).
-- 6. Server-only: RLS on, no policy and no grant.
--
-- A game's end takes its patch's row of `public.battlegrounds_published_stats`
-- before it adds to the totals, last in its transaction, so two games ending
-- at once add one after the other and never deadlock.
--
-- Apply order: 0001 (profiles) -> ... -> 0132 (games) -> 0137 -> 0139 (this file).
-- Safe to re-apply: `if not exists` throughout.
-- ============================================================================

create table if not exists public.battlegrounds_card_totals (
  patch      text   not null,
  kind       text   not null constraint battlegrounds_card_totals_kind_check
                      check (kind in ('hero', 'unit', 'backrow', 'spell', 'augment', 'tribe')),
  id         text   not null,
  games      bigint not null default 0,
  places     bigint not null default 0,
  top_places bigint not null default 0,
  firsts     bigint not null default 0,
  offers     bigint not null default 0,
  picks      bigint not null default 0,
  primary key (patch, kind, id),
  constraint battlegrounds_card_totals_games_check check (
    games >= 0 and places >= games and firsts >= 0 and top_places between firsts and games),
  constraint battlegrounds_card_totals_picks_check check (picks between 0 and offers)
);

comment on table public.battlegrounds_card_totals is
  $$SPEC §18.14, R9259001: people's ranked Battlegrounds games by patch, for each hero, card, augment and tribe.
  It names nobody. Server-only: RLS on, no policy, no grant.$$;

create table if not exists public.battlegrounds_published_stats (
  patch     text   primary key,
  counted   bigint not null default 0,
  published bigint not null default 0,
  rows      jsonb  not null default '[]',
  constraint battlegrounds_published_stats_counted_check check (published between 0 and counted)
);

comment on table public.battlegrounds_published_stats is
  $$SPEC §18.14, R9259003: what the public statistics show of a patch. counted is its ranked games, published how many
  it had when rows was written. Server-only: RLS on, no policy, no grant, and no answer holds either count.$$;

create table if not exists public.battlegrounds_histories (
  profile_id    uuid        not null references public.profiles(id) on delete cascade,
  game_id       uuid        not null,
  ended_at      timestamptz not null,
  patch         text        not null,
  place         smallint    not null constraint battlegrounds_histories_place_check check (place >= 1),
  hero          text,
  finish        jsonb       not null,
  rating_before double precision,
  rating_after  double precision,
  primary key (profile_id, game_id),
  constraint battlegrounds_histories_rated_check check ((rating_before is null) = (rating_after is null))
);

comment on table public.battlegrounds_histories is
  $$SPEC §18.14, R9259004: a person's ranked Battlegrounds games. game_id references nothing: the game's own row
  goes first (R9259005). Server-only: RLS on, no policy, no grant; its owner reads the server's answer.$$;

create index if not exists battlegrounds_histories_newest_idx
  on public.battlegrounds_histories (profile_id, ended_at desc, game_id desc);

create table if not exists public.battlegrounds_player_heroes (
  profile_id uuid   not null references public.profiles(id) on delete cascade,
  hero       text   not null,
  games      bigint not null default 0,
  places     bigint not null default 0,
  top_places bigint not null default 0,
  firsts     bigint not null default 0,
  primary key (profile_id, hero),
  constraint battlegrounds_player_heroes_games_check check (
    games >= 0 and places >= games and firsts >= 0 and top_places between firsts and games)
);

comment on table public.battlegrounds_player_heroes is
  $$SPEC §18.14, R9259004: battlegrounds_histories added up by hero. Server-only: RLS on, no policy, no grant.$$;

create index if not exists battlegrounds_games_ended_idx on public.battlegrounds_games (ended_at)
  where ended_at is not null;

alter table public.battlegrounds_card_totals enable row level security;
alter table public.battlegrounds_published_stats enable row level security;
alter table public.battlegrounds_histories enable row level security;
alter table public.battlegrounds_player_heroes enable row level security;

revoke all on public.battlegrounds_card_totals from public, anon, authenticated;
revoke all on public.battlegrounds_published_stats from public, anon, authenticated;
revoke all on public.battlegrounds_histories from public, anon, authenticated;
revoke all on public.battlegrounds_player_heroes from public, anon, authenticated;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon:          nothing.
-- authenticated: nothing on any of the four tables -- no SELECT, INSERT,
--                UPDATE or DELETE, and no policy.
-- service_role:  BYPASSRLS covers the server's reads and writes.
-- ============================================================================
