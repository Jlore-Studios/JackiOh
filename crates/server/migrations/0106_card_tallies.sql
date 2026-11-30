-- ============================================================================
-- Migration 0106: the card totals' tallies, as integer columns a fold adds to
-- (issue #5366, R5366000)
-- ============================================================================
-- Serves SPEC §9.11, R1044000, R3067000, R5174000 and R5366000.
--
-- 0041's `card_totals.stats` held a card's tallies as one jsonb per row, its
-- key names repeated on every row: R377's breakdowns and every newer tally
-- (`seenRadiant`, the Created ones, `swing`, `createdSwing`, `choices`). The
-- kept snapshot read and parsed the whole value of every row (about 120 MiB a
-- load on staging, #5174, #5274), and every fold selected the rows it touched
-- back to the server, added in Rust and wrote each jsonb whole again (about
-- 16 MiB a gather batch, 45.7 GiB dirtied in three weeks).
--
-- `card_tallies` is keyed as `card_totals` is and holds every count a figure
-- cut from the snapshot reads:
--   * the fourteen `Tally` breakdowns of a `CardStats`, each as `<name>_games`,
--     `<name>_wins` and `<name>_draws`, plain integers;
--   * each of the two swing tallies (R4552001, R4552002; `swing_*` and
--     `created_swing_*`): its played, acting and facing sums as an int8[] of
--     44 slots, `[turns, Σq]` for each bucket from -10 to 10 but 0 and then
--     the three moments and the cluster, null when the sums hold no bucket;
--     its made-acting map as jsonb, null when empty; its held-acting turns;
--   * the card's choices (R4672003, R4707001) as jsonb, null when empty: the
--     drill-down cuts them from the snapshot's window.
-- A fold adds its delta with one upsert and reads none of these rows back
-- (`stats_totals_add` in db/pg.rs): the integers by `+`, the sums by
-- `app.card_tallies_sums_add` and the two jsonb by `app.card_tallies_jsonb_add`,
-- below. Its updates change no key column, so with room left on each page
-- (`fillfactor`) they stay on it (HOT). `card_totals` keeps the drill-down's
-- `turns` and `co` alone, which a fold still reads, adds to and writes back.
--
-- The back-fill moves every row's `stats` in one statement, under an ACCESS
-- EXCLUSIVE lock on `card_totals`, and then drops the column. A binary from
-- before this migration (a gather run in flight, or the old instance during a
-- deploy) waits on the lock, then fails on the missing column: its fold rolls
-- back whole, a live record is filed again by R1596000's sweep, and a gather
-- batch stays unclaimed until it is run again. Its snapshot load fails too,
-- and it keeps answering with what it holds (R5245000) until it is replaced.
-- The dropped column's bytes stay in the table's files until it is rewritten
-- (`vacuum full public.card_totals`, a person's call).
--
-- Measured (2026-11-30) on postgres:16 in Docker, 4 cores, fsync on, over
-- 400,000 synthetic rows of 0041's table (staging held 329,000 on
-- 2026-11-25): every row with ten breakdowns, 6% with a swing tally in all 20
-- buckets of its played, acting and facing sums, and 1% with choices; 345 MB
-- of `stats` in a 425 MB table. The whole file applied in 9.8 s and 10.6 s
-- (two runs), and `card_tallies` took 188 MB, 161 MB of it the rows the
-- snapshot reads. Not yet timed on a copy of staging's own table.
--
-- TRUST BOUNDARY: as the totals (0041). RLS on, no policy and no grant: only
-- service_role (BYPASSRLS) reads or writes the table. It holds no account and
-- no game. The two functions are pure arithmetic over their arguments.
--
-- Apply order: ... -> 0105 -> 0106 (this file).
-- Safe to re-apply: every statement is guarded, and the back-fill runs only
-- while `card_totals.stats` is there.
-- ============================================================================

create table if not exists public.card_tallies (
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
  primary key (patch, source, mode, pilot, card),
  constraint card_tallies_source_check check (source in ('live', 'dev')),
  constraint card_tallies_mode_check   check (mode in ('bo1', 'bo3', 'random')),
  constraint card_tallies_pilot_check  check (pilot in ('human', 'ai')),
  -- CARD_TALLIES_SWING_SLOTS (src/config.rs): 2 per bucket of -10..10 but 0, 3 moments, 1 cluster.
  constraint card_tallies_swing_played_check
    check (swing_played is null or cardinality(swing_played) = 44),
  constraint card_tallies_swing_acting_check
    check (swing_acting is null or cardinality(swing_acting) = 44),
  constraint card_tallies_swing_facing_check
    check (swing_facing is null or cardinality(swing_facing) = 44),
  constraint card_tallies_created_swing_played_check
    check (created_swing_played is null or cardinality(created_swing_played) = 44),
  constraint card_tallies_created_swing_acting_check
    check (created_swing_acting is null or cardinality(created_swing_acting) = 44),
  constraint card_tallies_created_swing_facing_check
    check (created_swing_facing is null or cardinality(created_swing_facing) = 44)
) with (fillfactor = 80);

comment on table public.card_tallies is
  $$R5366000: one card's counts over the seats of one patch, source, mode and
  pilot that held it, keyed as card_totals: the fourteen breakdowns of a
  CardStats as <name>_games, _wins and _draws; each swing tally's played,
  acting and facing sums as 44 slots ([turns, sum] per bucket -10..10 but 0,
  then three moments and the cluster), its made-acting map and held-acting
  turns; and the card's choices. A fold adds to them in SQL and reads none
  back. Server-only.$$;

alter table public.card_tallies enable row level security;

-- TRUST BOUNDARY: RLS on, no policy, no grant, as the totals (0041).
revoke all on public.card_tallies from public, anon, authenticated;

-- ----------------------------------------------------------------------------
-- The fold's two additions.
-- ----------------------------------------------------------------------------

create or replace function app.card_tallies_sums_add(a bigint[], b bigint[])
returns bigint[]
language sql
immutable
parallel safe
set search_path = ''
as $$
  select case
    when a is null then b
    when b is null then a
    else array(
      select least(greatest(u.x::numeric + u.y::numeric, -9223372036854775808::numeric),
                   9223372036854775807::numeric)::bigint
        from unnest(a, b) with ordinality as u(x, y, i)
       order by u.i)
  end
$$;

comment on function app.card_tallies_sums_add(bigint[], bigint[]) is
  'Migration 0106 (R5366000): two card_tallies swing sums added slot by slot, '
  'saturating at the bigint bounds as SwingSums::add saturates its moments; '
  'either null is no sums. Called by the fold (src/db/pg.rs stats_totals_add).';

revoke execute on function app.card_tallies_sums_add(bigint[], bigint[]) from public;
grant execute on function app.card_tallies_sums_add(bigint[], bigint[]) to postgres, service_role;

create or replace function app.card_tallies_jsonb_add(a jsonb, b jsonb)
returns jsonb
language plpgsql
immutable
parallel safe
set search_path = ''
as $$
begin
  if a is null then
    return b;
  elsif b is null then
    return a;
  elsif jsonb_typeof(a) = 'object' and jsonb_typeof(b) = 'object' then
    return (select coalesce(jsonb_object_agg(k.key, app.card_tallies_jsonb_add(a -> k.key, b -> k.key)),
                            '{}'::jsonb)
              from (select jsonb_object_keys(a) as key union select jsonb_object_keys(b)) k);
  elsif jsonb_typeof(a) = 'number' and jsonb_typeof(b) = 'number' then
    return to_jsonb(least(greatest(a::numeric + b::numeric, -9223372036854775808::numeric),
                          9223372036854775807::numeric));
  else
    -- R4707001: a rolled outcome's words are the newest folded roll's (RolledTally::add).
    return b;
  end if;
end;
$$;

comment on function app.card_tallies_jsonb_add(jsonb, jsonb) is
  'Migration 0106 (R5366000): b added into a, key by key: two objects by the '
  'union of their keys, two numbers summed (saturating at the bigint bounds), '
  'and anything else b, so a rolled outcome keeps the newest label; either '
  'null is the other. Called by the fold (src/db/pg.rs stats_totals_add).';

revoke execute on function app.card_tallies_jsonb_add(jsonb, jsonb) from public;
grant execute on function app.card_tallies_jsonb_add(jsonb, jsonb) to postgres, service_role;

-- ----------------------------------------------------------------------------
-- The back-fill: every row's `stats`, then the column dropped.
-- ----------------------------------------------------------------------------

-- One swing tally's sums as their 44 slots, null when they hold no bucket. A
-- bucket outside -10..10 (none was ever counted: SWING_TURN_BUCKETS has been 10
-- since R4552001) stops the migration rather than lose its turns.
create or replace function pg_temp.card_tallies_sums_of(sums jsonb)
returns bigint[]
language plpgsql
immutable
strict
as $$
declare
  slots bigint[];
begin
  if coalesce(sums -> 'buckets', '{}'::jsonb) = '{}'::jsonb then
    return null;
  end if;
  if exists (select 1 from jsonb_object_keys(sums -> 'buckets') k(bucket)
              where k.bucket not in (select g::text from generate_series(-10, 10) g where g <> 0)) then
    raise exception 'migration 0106: swing sums with a bucket outside -10..10: %', sums;
  end if;
  select array_agg(coalesce((sums -> 'buckets' -> b.bucket::text ->> p.part)::bigint, 0)
                   order by b.bucket, p.part)
    into slots
    from generate_series(-10, 10) b(bucket)
   cross join generate_series(0, 1) p(part)
   where b.bucket <> 0;
  return slots || array[coalesce((sums #>> '{moments,0}')::bigint, 0),
                        coalesce((sums #>> '{moments,1}')::bigint, 0),
                        coalesce((sums #>> '{moments,2}')::bigint, 0),
                        coalesce((sums ->> 'cluster')::bigint, 0)];
end;
$$;

do $$
begin
  if exists (select 1 from pg_attribute
              where attrelid = 'public.card_totals'::regclass and attname = 'stats' and not attisdropped) then
    -- No fold of an older binary writes `stats` between the read and the drop.
    lock table public.card_totals in access exclusive mode;

    -- Each row's `stats` is read once (`|| '{}'` holds it detoasted, `offset 0`
    -- keeps the subquery from being folded into every expression), and every
    -- tally is written inline: a function a row ran five times slower.
    insert into public.card_tallies (
      patch, source, mode, pilot, card,
      in_deck_games, in_deck_wins, in_deck_draws,
      opening_hand_games, opening_hand_wins, opening_hand_draws,
      going_first_games, going_first_wins, going_first_draws,
      going_second_games, going_second_wins, going_second_draws,
      played_games, played_wins, played_draws,
      drawn_not_played_games, drawn_not_played_wins, drawn_not_played_draws,
      played_radiant_games, played_radiant_wins, played_radiant_draws,
      played_normal_games, played_normal_wins, played_normal_draws,
      seen_radiant_games, seen_radiant_wins, seen_radiant_draws,
      seen_normal_games, seen_normal_wins, seen_normal_draws,
      created_played_games, created_played_wins, created_played_draws,
      created_not_played_games, created_not_played_wins, created_not_played_draws,
      created_played_radiant_games, created_played_radiant_wins, created_played_radiant_draws,
      created_played_normal_games, created_played_normal_wins, created_played_normal_draws,
      swing_played, swing_acting, swing_facing, swing_made, swing_held,
      created_swing_played, created_swing_acting, created_swing_facing, created_swing_made,
      created_swing_held,
      choices)
    select c.patch, c.source, c.mode, c.pilot, c.card,
           coalesce((d.s #>> '{inDeck,games}')::integer, 0),
           coalesce((d.s #>> '{inDeck,wins}')::integer, 0),
           coalesce((d.s #>> '{inDeck,draws}')::integer, 0),
           coalesce((d.s #>> '{openingHand,games}')::integer, 0),
           coalesce((d.s #>> '{openingHand,wins}')::integer, 0),
           coalesce((d.s #>> '{openingHand,draws}')::integer, 0),
           coalesce((d.s #>> '{goingFirst,games}')::integer, 0),
           coalesce((d.s #>> '{goingFirst,wins}')::integer, 0),
           coalesce((d.s #>> '{goingFirst,draws}')::integer, 0),
           coalesce((d.s #>> '{goingSecond,games}')::integer, 0),
           coalesce((d.s #>> '{goingSecond,wins}')::integer, 0),
           coalesce((d.s #>> '{goingSecond,draws}')::integer, 0),
           coalesce((d.s #>> '{played,games}')::integer, 0),
           coalesce((d.s #>> '{played,wins}')::integer, 0),
           coalesce((d.s #>> '{played,draws}')::integer, 0),
           coalesce((d.s #>> '{drawnNotPlayed,games}')::integer, 0),
           coalesce((d.s #>> '{drawnNotPlayed,wins}')::integer, 0),
           coalesce((d.s #>> '{drawnNotPlayed,draws}')::integer, 0),
           coalesce((d.s #>> '{playedRadiant,games}')::integer, 0),
           coalesce((d.s #>> '{playedRadiant,wins}')::integer, 0),
           coalesce((d.s #>> '{playedRadiant,draws}')::integer, 0),
           coalesce((d.s #>> '{playedNormal,games}')::integer, 0),
           coalesce((d.s #>> '{playedNormal,wins}')::integer, 0),
           coalesce((d.s #>> '{playedNormal,draws}')::integer, 0),
           coalesce((d.s #>> '{seenRadiant,games}')::integer, 0),
           coalesce((d.s #>> '{seenRadiant,wins}')::integer, 0),
           coalesce((d.s #>> '{seenRadiant,draws}')::integer, 0),
           coalesce((d.s #>> '{seenNormal,games}')::integer, 0),
           coalesce((d.s #>> '{seenNormal,wins}')::integer, 0),
           coalesce((d.s #>> '{seenNormal,draws}')::integer, 0),
           coalesce((d.s #>> '{createdPlayed,games}')::integer, 0),
           coalesce((d.s #>> '{createdPlayed,wins}')::integer, 0),
           coalesce((d.s #>> '{createdPlayed,draws}')::integer, 0),
           coalesce((d.s #>> '{createdNotPlayed,games}')::integer, 0),
           coalesce((d.s #>> '{createdNotPlayed,wins}')::integer, 0),
           coalesce((d.s #>> '{createdNotPlayed,draws}')::integer, 0),
           coalesce((d.s #>> '{createdPlayedRadiant,games}')::integer, 0),
           coalesce((d.s #>> '{createdPlayedRadiant,wins}')::integer, 0),
           coalesce((d.s #>> '{createdPlayedRadiant,draws}')::integer, 0),
           coalesce((d.s #>> '{createdPlayedNormal,games}')::integer, 0),
           coalesce((d.s #>> '{createdPlayedNormal,wins}')::integer, 0),
           coalesce((d.s #>> '{createdPlayedNormal,draws}')::integer, 0),
           pg_temp.card_tallies_sums_of(d.s #> '{swing,played}'),
           pg_temp.card_tallies_sums_of(d.s #> '{swing,acting}'),
           pg_temp.card_tallies_sums_of(d.s #> '{swing,facing}'),
           nullif(d.s #> '{swing,madeActing}', '{}'::jsonb),
           coalesce((d.s #>> '{swing,heldActing}')::bigint, 0),
           pg_temp.card_tallies_sums_of(d.s #> '{createdSwing,played}'),
           pg_temp.card_tallies_sums_of(d.s #> '{createdSwing,acting}'),
           pg_temp.card_tallies_sums_of(d.s #> '{createdSwing,facing}'),
           nullif(d.s #> '{createdSwing,madeActing}', '{}'::jsonb),
           coalesce((d.s #>> '{createdSwing,heldActing}')::bigint, 0),
           nullif(d.s -> 'choices', '{}'::jsonb)
      from public.card_totals c
     cross join lateral (select c.stats || '{}'::jsonb as s offset 0) d
        on conflict (patch, source, mode, pilot, card) do nothing;

    alter table public.card_totals drop column stats;
  end if;
end $$;

drop function if exists pg_temp.card_tallies_sums_of(jsonb);

comment on table public.card_totals is
  $$R1044000, R5366000: the drill-down's counts of one card over the seats of
  one patch, source, mode and pilot that held it; its tallies are card_tallies'
  row of the same key (0106). `turns` maps a turn to [games, wins] of the games
  the card was played on it; `co` maps each other card that shared its deck to
  [games, wins, record, seat, index], the last three where the two were first
  met in id order; R4673001: each followed by each face's [games, wins].
  Server-only.$$;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon:          nothing.
-- authenticated: nothing on card_tallies: no SELECT, INSERT, UPDATE or DELETE,
--                and no policy; no EXECUTE on either function.
-- service_role:  BYPASSRLS covers every fold's upsert and every load's read,
--                and the EXECUTE grants above are the fold's two additions.
-- ============================================================================
