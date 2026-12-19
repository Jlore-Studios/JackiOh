-- ============================================================================
-- Migration 0119: Bot standing (SPEC §9.14, Conduct, R7860000 to R7860021, issue #7860)
-- ============================================================================
-- What a bot token's conduct standing reads and keeps.
--
-- 1. public.bot_conduct (0118) gains the rest of one game's conduct: actions
--    sent, its turns, its turns the clock ended, its idle turns, how the game
--    ended for its seat and on which turn, whether the other seat was a person,
--    and whether that person objected (blocked it after). `ending` is null only
--    on a row written before this migration, which no judgement reads.
-- 2. public.bot_tokens gains its strikes, when its suspension ends, when its
--    standing began (the window starts there) and the reasons in figures, and
--    a check holding standing to the six standings. None of the new columns
--    joins the owner's column grant: the owner reads them through the server.
-- 3. public.bot_hour_counts: one token's refused requests and queue churn per
--    hour, added to by the server's once-a-minute flush. Server-only: RLS on,
--    no policy and no grant.
-- 4. public.notifications' kind check gains 'botStanding' (R7860019).
--
-- Apply order: 0001 (profiles) -> ... -> 0118 -> 0119 (this file).
-- Safe to re-apply: `if not exists` and drop-then-add throughout.
-- ============================================================================

alter table public.bot_conduct
  add column if not exists actions_sent integer not null default 0
    constraint bot_conduct_actions_sent_check check (actions_sent >= 0),
  add column if not exists turns integer not null default 0
    constraint bot_conduct_turns_check check (turns >= 0),
  add column if not exists clock_turns integer not null default 0
    constraint bot_conduct_clock_turns_check check (clock_turns >= 0),
  add column if not exists idle_turns integer not null default 0
    constraint bot_conduct_idle_turns_check check (idle_turns >= 0),
  add column if not exists ending text
    constraint bot_conduct_ending_check check (ending in ('win', 'loss', 'draw', 'concede', 'abandon')),
  add column if not exists ended_turn integer
    constraint bot_conduct_ended_turn_check check (ended_turn >= 0),
  add column if not exists vs_person boolean not null default false,
  add column if not exists objected boolean not null default false;

alter table public.bot_tokens
  add column if not exists strikes integer not null default 0
    constraint bot_tokens_strikes_check check (strikes >= 0),
  add column if not exists suspended_until bigint,
  add column if not exists standing_since bigint,
  add column if not exists standing_reasons jsonb not null default '[]'::jsonb;

alter table public.bot_tokens drop constraint if exists bot_tokens_standing_check;
alter table public.bot_tokens add constraint bot_tokens_standing_check
  check (standing in ('probation', 'good', 'watch', 'throttled', 'suspended', 'disabled'));

create index if not exists bot_tokens_disabled_idx on public.bot_tokens (standing_since desc)
  where standing = 'disabled';

create table if not exists public.bot_hour_counts (
  token_id    uuid not null,
  hour_start  bigint not null,
  refusals    integer not null default 0 constraint bot_hour_counts_refusals_check check (refusals >= 0),
  queue_churn integer not null default 0 constraint bot_hour_counts_queue_churn_check check (queue_churn >= 0),
  primary key (token_id, hour_start)
);

comment on table public.bot_hour_counts is
  $$SPEC §9.14, R7860010: one bot token's refused requests and queue churn in one hour (hour_start, epoch
  ms), added to by the server's flush. Server-only: no client reads or writes a row.$$;

alter table public.bot_hour_counts enable row level security;

revoke all on public.bot_hour_counts from public, anon, authenticated;

alter table public.notifications drop constraint if exists notifications_kind_check;
alter table public.notifications add constraint notifications_kind_check check (kind in (
  'dailyMove', 'dailyEnded', 'dailyChallenge', 'dailyAnswered',
  'friendRequest', 'friendAccepted', 'lobbyInvite', 'replayShared', 'botStanding'));
