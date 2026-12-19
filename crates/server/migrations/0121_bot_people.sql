-- ============================================================================
-- Migration 0121: Bots meeting people (SPEC §9.14, R7862000 to R7862009, issue #7862)
-- ============================================================================
-- What a bot token needs to meet people: the human-facing queues, its seats
-- there, its own place on the ranked ladders, friend challenges and Report bot.
--
-- 1. public.queue_ticket_terms: a queue ticket's terms beyond a person's
--    ranked one: `ranked` false for the unranked queue (R7862003), the token
--    that plays it (R7862000) and the queuing request's IP hash (R7862001). A
--    ticket with no row is a person's ranked ticket, as every ticket was.
-- 2. public.bot_people_seats: which token drives its account's seat in a
--    human-facing match, or in every game of a Conquest series (R7862009),
--    and of which kind (ranked, casual or a friend's challenge).
-- 3. public.bot_people_ratings: one token's Glicko-2 rating on one ranked
--    ladder, its own and never its owner's (R7862004).
-- 4. public.bot_people_ranks: one token's season row on one ladder (tally,
--    ladder slot, floor, streak, peaks), the shape of a season_ranks row kept
--    whole as jsonb (R7862004).
-- 5. public.bot_reports: one person's Report bot of one match (R7862007),
--    at most one per match and reporter.
-- 6. public.bot_challenges: the token that sent a friend's challenge
--    (R7862008).
-- All six are server-only: RLS on, no policy and no grant.
--
-- Apply order: 0001 (profiles) -> ... -> 0120 -> 0121 (this file).
-- Safe to re-apply: `if not exists` throughout.
-- ============================================================================

create table if not exists public.queue_ticket_terms (
  ticket_id uuid primary key references public.tickets(id) on delete cascade,
  ranked    boolean not null,
  token_id  uuid references public.bot_tokens(id) on delete cascade,
  ip_hash   text
);

comment on table public.queue_ticket_terms is
  $$SPEC §9.14, R7862000, R7862001, R7862003: a queue ticket's queue (ranked or not), the token that plays it
  and its request's IP hash. No row: a person's ranked ticket. Server-only.$$;

create index if not exists queue_ticket_terms_token_idx on public.queue_ticket_terms (token_id)
  where (token_id is not null);

alter table public.queue_ticket_terms enable row level security;

revoke all on public.queue_ticket_terms from public, anon, authenticated;

create table if not exists public.bot_people_seats (
  match_id   uuid references public.matches(id) on delete cascade,
  series_id  uuid references public.series(id) on delete cascade,
  profile_id uuid not null references public.profiles(id) on delete cascade,
  token_id   uuid not null references public.bot_tokens(id) on delete cascade,
  kind       text not null constraint bot_people_seats_kind_check check (kind in ('ranked', 'casual', 'challenge')),
  created_at bigint not null,
  constraint bot_people_seats_one_check check ((match_id is null) <> (series_id is null))
);

comment on table public.bot_people_seats is
  $$SPEC §9.14, R7862009: the token that drives its account's seat in a human-facing match, or in each game
  of a Conquest series. Server-only.$$;

create unique index if not exists bot_people_seats_match_key on public.bot_people_seats (match_id, profile_id)
  where (match_id is not null);
create unique index if not exists bot_people_seats_series_key on public.bot_people_seats (series_id, profile_id)
  where (series_id is not null);
create index if not exists bot_people_seats_profile_idx on public.bot_people_seats (profile_id);
create index if not exists bot_people_seats_token_idx on public.bot_people_seats (token_id);

alter table public.bot_people_seats enable row level security;

revoke all on public.bot_people_seats from public, anon, authenticated;

create table if not exists public.bot_people_ratings (
  token_id   uuid not null references public.bot_tokens(id) on delete cascade,
  ladder     text not null constraint bot_people_ratings_ladder_check check (ladder in ('constructed', 'random')),
  profile_id uuid not null references public.profiles(id) on delete cascade,
  rating     double precision not null,
  deviation  double precision not null constraint bot_people_ratings_deviation_check check (deviation > 0),
  volatility double precision not null constraint bot_people_ratings_volatility_check check (volatility > 0),
  games      integer not null default 0 constraint bot_people_ratings_games_check check (games >= 0),
  updated_at bigint not null,
  primary key (token_id, ladder)
);

comment on table public.bot_people_ratings is
  $$SPEC §9.14, R7862004: one bot token's hidden Glicko-2 rating on one ranked ladder, apart from its owner's
  (profiles) and the ladder bots' (bot_ratings). Server-only; no read carries it (R612).$$;

create index if not exists bot_people_ratings_profile_idx on public.bot_people_ratings (profile_id);

alter table public.bot_people_ratings enable row level security;

revoke all on public.bot_people_ratings from public, anon, authenticated;

create table if not exists public.bot_people_ranks (
  season_id  text not null,
  ladder     text not null constraint bot_people_ranks_ladder_check check (ladder in ('constructed', 'random')),
  token_id   uuid not null references public.bot_tokens(id) on delete cascade,
  profile_id uuid not null references public.profiles(id) on delete cascade,
  rank       jsonb not null,
  updated_at bigint not null,
  primary key (season_id, ladder, token_id)
);

comment on table public.bot_people_ranks is
  $$SPEC §9.14, R7862004: one bot token's season row on one ranked ladder, a season_ranks row's shape as
  jsonb. Server-only; the leaderboard is the server's answer.$$;

create index if not exists bot_people_ranks_token_idx on public.bot_people_ranks (token_id);
create index if not exists bot_people_ranks_profile_idx on public.bot_people_ranks (profile_id);

alter table public.bot_people_ranks enable row level security;

revoke all on public.bot_people_ranks from public, anon, authenticated;

create table if not exists public.bot_reports (
  match_id    uuid not null references public.matches(id) on delete cascade,
  reporter_id uuid not null references public.profiles(id) on delete cascade,
  token_id    uuid not null references public.bot_tokens(id) on delete cascade,
  created_at  bigint not null,
  primary key (match_id, reporter_id)
);

comment on table public.bot_reports is
  $$SPEC §9.14, R7862007: one person's Report bot of the token that played them in one match. Server-only.$$;

create index if not exists bot_reports_reporter_idx on public.bot_reports (reporter_id);
create index if not exists bot_reports_token_idx on public.bot_reports (token_id);

alter table public.bot_reports enable row level security;

revoke all on public.bot_reports from public, anon, authenticated;

create table if not exists public.bot_challenges (
  challenge_id uuid primary key references public.challenges(id) on delete cascade,
  token_id     uuid not null references public.bot_tokens(id) on delete cascade,
  created_at   bigint not null
);

comment on table public.bot_challenges is
  $$SPEC §9.14, R7862008: the bot token that sent a friend's challenge. Server-only.$$;

create index if not exists bot_challenges_token_idx on public.bot_challenges (token_id);

alter table public.bot_challenges enable row level security;

revoke all on public.bot_challenges from public, anon, authenticated;
