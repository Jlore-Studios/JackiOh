-- A bot token's seat is the AI's in the play telemetry already stored (migration 0128, R8803000, issue
-- #8803). Runs after 75_rush_battles.sql, with every migration applied.
\set ON_ERROR_STOP on

-- Same rules as 01-75: every check raises on failure (`raise exception 'FAIL (R8803000): …'`), each check
-- that could pass vacuously carries a guard, and every block that writes runs inside a transaction that
-- is rolled back.

\echo '### R8803000: 0128 re-marks the rows of an automated seat, leaves every other row, and re-applies ###'
begin;
-- Match 1 is automated at p2 only, 2 at both seats, 3 at neither, 4 froze no loadouts, 5 spells p1's mark
-- `false`.
insert into public.matches (id, status, seed, p1_profile_id, p2_profile_id, p1_deck, p2_deck,
                            catalog_version, ceiling_at, started_at, ended_at, loadouts)
values
  ('f8803000-0000-4000-8000-000000000001', 'over', 'seed-8803-1',
   '11111111-1111-1111-1111-111111111111', '22222222-2222-2222-2222-222222222222', '[]', '[]',
   'core-1', now(), now(), now(), '[{}, {"automated": true}]'),
  ('f8803000-0000-4000-8000-000000000002', 'over', 'seed-8803-2',
   '11111111-1111-1111-1111-111111111111', '22222222-2222-2222-2222-222222222222', '[]', '[]',
   'core-1', now(), now(), now(), '[{"automated": true}, {"automated": true}]'),
  ('f8803000-0000-4000-8000-000000000003', 'over', 'seed-8803-3',
   '11111111-1111-1111-1111-111111111111', '22222222-2222-2222-2222-222222222222', '[]', '[]',
   'core-1', now(), now(), now(), '[{}, {}]'),
  ('f8803000-0000-4000-8000-000000000004', 'over', 'seed-8803-4',
   '11111111-1111-1111-1111-111111111111', '22222222-2222-2222-2222-222222222222', '[]', '[]',
   'core-1', now(), now(), now(), null),
  ('f8803000-0000-4000-8000-000000000005', 'over', 'seed-8803-5',
   '11111111-1111-1111-1111-111111111111', '22222222-2222-2222-2222-222222222222', '[]', '[]',
   'core-1', now(), now(), now(), '[{"automated": false}, {}]');
-- A row per seat of each match in each table; match 3's p2 seat is a ladder bot's, filed 'ai' already.
insert into public.action_timings (match_id, seq, seat, action_kind, legal_count, turn, think_ms,
                                   first_in_turn, pilot)
select m.id, s.n, s.seat, 'endTurn', 3, 1, 50, true,
       case when m.seed = 'seed-8803-3' and s.seat = 'p2' then 'ai' else 'human' end
  from public.matches m cross join (values (1, 'p1'), (2, 'p2')) as s(n, seat)
 where m.seed like 'seed-8803-%';
insert into public.emote_events (match_id, ordinal, seat, emote_id, turn, pilot)
select match_id, seq, seat, 'greetings', 1, pilot from public.action_timings where match_id::text like 'f8803000-%';
insert into public.match_signals (match_id, seat, pilot)
select match_id, seat, pilot from public.action_timings where match_id::text like 'f8803000-%';

-- Every telemetry row, whole but for its pilot, and each table's pilots as `<match><seat>` lists.
create temporary table before_0128 as
select 'timings' as t, match_id, seat, to_jsonb(a) - 'pilot' as rest from public.action_timings a
union all select 'emotes', match_id, seat, to_jsonb(e) - 'pilot' from public.emote_events e
union all select 'signals', match_id, seat, to_jsonb(s) - 'pilot' from public.match_signals s;

create function pg_temp.ai_seats(tbl text) returns text language plpgsql as $$
declare
  answer text;
begin
  execute format(
    $q$select string_agg(right(match_id::text, 1) || seat, ' ' order by match_id, seat)
         from public.%I where pilot = 'ai' and match_id::text like 'f8803000-%%'$q$, tbl) into answer;
  return answer;
end $$;

do $$
declare
  t text;
begin
  foreach t in array array['action_timings', 'emote_events', 'match_signals'] loop
    if pg_temp.ai_seats(t) is distinct from '3p2' then
      raise exception 'FAIL (R8803000): % began with ai seats "%", not "3p2"; the check proves nothing', t, pg_temp.ai_seats(t);
    end if;
  end loop;
end $$;

\i /tmp/0128_token_seats_ai.sql
-- Safe to re-apply.
\i /tmp/0128_token_seats_ai.sql

do $$
declare
  t text;
begin
  foreach t in array array['action_timings', 'emote_events', 'match_signals'] loop
    if pg_temp.ai_seats(t) is distinct from '1p2 2p1 2p2 3p2' then
      raise exception 'FAIL (R8803000): 0128 left % with ai seats "%", not "1p2 2p1 2p2 3p2"', t, pg_temp.ai_seats(t);
    end if;
  end loop;
  if exists (
    (select * from before_0128)
    except all
    (select 'timings', match_id, seat, to_jsonb(a) - 'pilot' from public.action_timings a
     union all select 'emotes', match_id, seat, to_jsonb(e) - 'pilot' from public.emote_events e
     union all select 'signals', match_id, seat, to_jsonb(s) - 'pilot' from public.match_signals s)
  ) then
    raise exception 'FAIL (R8803000): 0128 changed more than a row''s pilot';
  end if;
  raise notice 'OK (R8803000): 0128 re-marks the rows of an automated seat, leaves every other row, and re-applies';
end $$;
rollback;
