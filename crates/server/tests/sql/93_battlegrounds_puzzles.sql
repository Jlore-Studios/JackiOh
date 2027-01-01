-- Battlegrounds puzzles, their attempts and their rating (migration 0154, SPEC §18.15; R9973000 to R9973002; issue
-- #9973). Runs after 89_device_accounts.sql. Each table's checks, the day's slot, the one rated and one counted
-- attempt per account and puzzle, and the cascades. The client's refusal on all three is 02_rls_as_client.sql's CHECK
-- 3; their RLS is 01's.
\set ON_ERROR_STOP on

-- Every expected refusal is matched on its sqlstate, and the block that writes is rolled back.
\echo '### R9973000: a Battlegrounds puzzle holds what it may, one to a day and tier ###'
\echo '### R9973002: its attempts and its player hold what they may, one rated and one counted ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('b9973000-0000-4000-8000-000000000001', 'bg-puzzles@example.test', now());

do $$
declare
  who    constant uuid := 'b9973000-0000-4000-8000-000000000001';
  pooled constant uuid := 'a9973000-0000-4000-8000-000000000001';
  daily  constant uuid := 'a9973000-0000-4000-8000-000000000002';
  puzzle constant text :=
    $q$insert into public.battlegrounds_puzzles (id, tier, seed, catalog_version, content_version, position, goal,
         seeds, solution, lessons, why, rating, deviation, volatility, created_at, day)
       values (%L, %L, 's', 'v1', 'c1', '{}', '{"kind":"win"}', '["1"]', '[]', '[]', 'why', 700, 350, 0.06, 1, %L)$q$;
  attempt constant text :=
    $q$insert into public.battlegrounds_puzzle_attempts (id, profile_id, puzzle_id, rated, solved, counted, log,
         client_ms, at)
       values (gen_random_uuid(), %L, %L, %L, %L, %L, '[]', 5000, 10)$q$;
  statement text;
begin
  -- Vacuity guard: one of each is taken.
  execute format(puzzle, pooled, 'easy', null);
  execute format(puzzle, daily, 'medium', '2026-12-20');
  execute format(attempt, who, pooled, true, true, true);
  insert into public.battlegrounds_puzzle_profiles (profile_id, rating, deviation, volatility, updated_at)
  values (who, 1000, 350, 0.06, 10);

  foreach statement in array array[
    format(puzzle, gen_random_uuid(), 'hallOfFame', null),
    $q$update public.battlegrounds_puzzles set deviation = 0$q$,
    $q$update public.battlegrounds_puzzles set solves = attempts + 1$q$,
    $q$update public.battlegrounds_puzzles set position = '[]'$q$,
    $q$update public.battlegrounds_puzzles set solution = '{}'$q$,
    $q$update public.battlegrounds_puzzles set retired_at = 5$q$,
    $q$update public.battlegrounds_puzzles set retired_at = 5, retired_reason = 'boredom'$q$,
    format(attempt, who, daily, false, false, true),
    $q$update public.battlegrounds_puzzle_attempts set client_ms = -1$q$,
    $q$update public.battlegrounds_puzzle_profiles set solved_easy = -1$q$,
    $q$update public.battlegrounds_puzzle_profiles set streak = -1$q$
  ] loop
    begin
      execute statement;
      raise exception 'FAIL (R9973000): the tables took: %', statement;
    exception when check_violation then
      raise notice 'OK (R9973000): refused (%)', sqlstate;
    end;
  end loop;

  foreach statement in array array[
    format(puzzle, gen_random_uuid(), 'medium', '2026-12-20'),
    format(attempt, who, pooled, true, false, false),
    format(attempt, who, pooled, false, true, true)
  ] loop
    begin
      execute statement;
      raise exception 'FAIL (R9973002): the tables took a second: %', statement;
    exception when unique_violation then
      raise notice 'OK (R9973002): refused a second (%)', sqlstate;
    end;
  end loop;

  -- A retired daily leaves its slot, and any number of pooled puzzles share a tier.
  update public.battlegrounds_puzzles set retired_at = 5, retired_reason = 'rules_changed' where id = daily;
  execute format(puzzle, gen_random_uuid(), 'medium', '2026-12-20');
  execute format(puzzle, gen_random_uuid(), 'easy', null);

  delete from auth.users where id = who;
  if exists (select 1 from public.battlegrounds_puzzle_attempts where profile_id = who)
     or exists (select 1 from public.battlegrounds_puzzle_profiles where profile_id = who) then
    raise exception 'FAIL (R9973002): a deleted profile''s attempts or row stayed';
  end if;
  if not exists (select 1 from public.battlegrounds_puzzles where id = pooled) then
    raise exception 'FAIL (R9973002): the puzzle went with a player';
  end if;
  raise notice 'OK (R9973000-R9973002): Battlegrounds puzzles hold what they may';
end $$;
rollback;
