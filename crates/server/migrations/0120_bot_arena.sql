-- ============================================================================
-- Migration 0120: The qualifier and the Bot Arena (SPEC §9.14, R7861000 to R7861010, issue #7861)
-- ============================================================================
-- What the qualifier and the Bot Arena keep.
--
-- 1. public.bot_arena_matches: one row per qualifier or arena match, naming
--    the token that drives each seat and the account it acts for (null for a
--    house bot's seat), the house bot when one sits, and when its result
--    landed. The match is a foreign key with on delete cascade, as
--    bot_conduct's is (0118): only an open skeleton or a voided live match is
--    ever deleted. A token is no foreign key, so a revoked token's rows stay; an
--    account's are set null when it is deleted.
-- 2. public.bot_arena_tickets: one token's place in the arena queue, its deck
--    frozen as a Best-of-1 ticket's is (§9.4), the queuing request's IP hash,
--    and what became of it. A token holds at most one open ticket
--    (bot_arena_tickets_open_key).
-- 3. public.bot_arena_ratings: one token's Glicko-2 rating on the arena's own
--    ladder and its record. It is no column of profiles and no row of
--    season_ranks, rated_games or bot_ratings: the human ladders never read it.
-- All three are server-only: RLS on, no policy and no grant. The public
-- leaderboard is the server's answer, never a client's read.
--
-- Apply order: 0001 (profiles) -> ... -> 0119 -> 0120 (this file).
-- Safe to re-apply: `if not exists` throughout.
-- ============================================================================

create table if not exists public.bot_arena_matches (
  match_id     uuid primary key references public.matches(id) on delete cascade,
  kind         text not null constraint bot_arena_matches_kind_check check (kind in ('qualifier', 'arena')),
  p1_token_id  uuid,
  p1_owner_id  uuid references public.profiles(id) on delete set null,
  p2_token_id  uuid,
  p2_owner_id  uuid references public.profiles(id) on delete set null,
  house_bot_id uuid,
  created_at   bigint not null,
  finished_at  bigint,
  constraint bot_arena_matches_seat_check check (p1_token_id is not null or p2_token_id is not null)
);

comment on table public.bot_arena_matches is
  $$SPEC §9.14, R7861003, R7861010: one qualifier or arena match: the token and account behind each bot
  seat, the house bot when one sits, and when its result landed. Server-only.$$;

create index if not exists bot_arena_matches_p1_owner_idx on public.bot_arena_matches (p1_owner_id, created_at);
create index if not exists bot_arena_matches_p2_owner_idx on public.bot_arena_matches (p2_owner_id, created_at);

alter table public.bot_arena_matches enable row level security;

revoke all on public.bot_arena_matches from public, anon, authenticated;

create table if not exists public.bot_arena_tickets (
  id          uuid primary key,
  token_id    uuid not null references public.bot_tokens(id) on delete cascade,
  profile_id  uuid not null references public.profiles(id) on delete cascade,
  rating      double precision not null,
  deck        jsonb not null,
  ip_hash     text,
  enqueued_at bigint not null,
  status      text not null
                constraint bot_arena_tickets_status_check check (status in ('open', 'matched', 'cancelled')),
  match_id    uuid,
  closed_at   bigint,
  constraint bot_arena_tickets_matched_check check ((status = 'matched') = (match_id is not null))
);

comment on table public.bot_arena_tickets is
  $$SPEC §9.14, R7861004: one bot token's arena ticket, its deck frozen, and what became of it.
  Server-only.$$;

create unique index if not exists bot_arena_tickets_open_key on public.bot_arena_tickets (token_id)
  where status = 'open';
-- Whole, not partial on open tickets: it also leads the profile foreign key, which a cascade delete scans.
create index if not exists bot_arena_tickets_profile_idx on public.bot_arena_tickets (profile_id, status);
create index if not exists bot_arena_tickets_token_idx on public.bot_arena_tickets (token_id, enqueued_at desc);

alter table public.bot_arena_tickets enable row level security;

revoke all on public.bot_arena_tickets from public, anon, authenticated;

create table if not exists public.bot_arena_ratings (
  token_id   uuid primary key references public.bot_tokens(id) on delete cascade,
  profile_id uuid not null references public.profiles(id) on delete cascade,
  rating     double precision not null,
  deviation  double precision not null constraint bot_arena_ratings_deviation_check check (deviation > 0),
  volatility double precision not null constraint bot_arena_ratings_volatility_check check (volatility > 0),
  games      integer not null default 0 constraint bot_arena_ratings_games_check check (games >= 0),
  wins       integer not null default 0 constraint bot_arena_ratings_wins_check check (wins >= 0),
  losses     integer not null default 0 constraint bot_arena_ratings_losses_check check (losses >= 0),
  draws      integer not null default 0 constraint bot_arena_ratings_draws_check check (draws >= 0),
  updated_at bigint not null
);

comment on table public.bot_arena_ratings is
  $$SPEC §9.14, R7861007: one bot token's Glicko-2 rating on the Bot Arena's own ladder and its record.
  Server-only; the public leaderboard is the server's answer.$$;

create index if not exists bot_arena_ratings_board_idx on public.bot_arena_ratings (rating desc, token_id);
create index if not exists bot_arena_ratings_profile_idx on public.bot_arena_ratings (profile_id);

alter table public.bot_arena_ratings enable row level security;

revoke all on public.bot_arena_ratings from public, anon, authenticated;
