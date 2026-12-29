-- Puzzles, verified attempts and the puzzle rating (migration 0124, SPEC §17.8, §17.9; R8356000, R8356001;
-- issue #8356). Runs after 71_bot_arena_ticket_catalog.sql; profile 2 (22222222-…) exists by then.
-- Each table's checks, the one rated and one counted attempt per account and puzzle, and the cascades. The
-- client's refusal on all three tables is 02_rls_as_client.sql's CHECK 3; their RLS is 01's.
\set ON_ERROR_STOP on

-- Same rules as 01-70: every check raises on failure, every expected refusal is matched on its sqlstate,
-- each check that could pass vacuously carries a guard, and every block that writes is rolled back.

\echo '### R8356000: a puzzle row checks its kind, tier, ratings, retirement and daily key ###'
begin;
do $$
begin
  -- Vacuity guard: a generated puzzle and a daily one are taken.
  insert into public.puzzles (id, kind, tier, goal, seed, rating, deviation, volatility, catalog_version,
                              generator_version, policy_version, position, solution, final_hash, created_at)
  values ('puzzle-r8356-a', 'generated', 'easy', '{"kind":"lethal"}', 's-a', 600, 350, 0.06, 'v1', 1, 'v1',
          '{"seed":"s"}', '[]', 'h', 1);
  insert into public.puzzles (id, kind, tier, goal, seed, rating, deviation, volatility, catalog_version,
                              generator_version, policy_version, position, created_at, day, daily_tier)
  values ('puzzle-r8356-d', 'daily', 'medium', '{"kind":"win"}', 's-d', 1200, 350, 0.06, 'v1', 1, 'v1',
          '{"seed":"s"}', 1, '2026-12-20', 'medium');
  begin
    update public.puzzles set kind = 'rush' where id = 'puzzle-r8356-a';
    raise exception 'FAIL (R8356000): a puzzle took the kind "rush"';
  exception when check_violation then
    raise notice 'OK (R8356000): a kind outside generated, daily and hall is refused (%)', sqlstate;
  end;
  begin
    update public.puzzles set tier = 'extreme' where id = 'puzzle-r8356-a';
    raise exception 'FAIL (R8356000): a puzzle took the tier "extreme"';
  exception when check_violation then
    raise notice 'OK (R8356000): a tier outside the four is refused (%)', sqlstate;
  end;
  begin
    update public.puzzles set deviation = 0 where id = 'puzzle-r8356-a';
    raise exception 'FAIL (R8356000): a puzzle took a deviation of 0';
  exception when check_violation then
    raise notice 'OK (R8356000): a deviation of 0 is refused (%)', sqlstate;
  end;
  begin
    update public.puzzles set solves = 1 where id = 'puzzle-r8356-a';
    raise exception 'FAIL (R8356000): a puzzle took more solves than attempts';
  exception when check_violation then
    raise notice 'OK (R8356000): more solves than attempts is refused (%)', sqlstate;
  end;
  begin
    update public.puzzles set retired_at = 5 where id = 'puzzle-r8356-a';
    raise exception 'FAIL (R8356000): a puzzle was retired with no reason';
  exception when check_violation then
    raise notice 'OK (R8356000): a retirement names its reason (%)', sqlstate;
  end;
  begin
    update public.puzzles set retired_at = 5, retired_reason = 'boredom' where id = 'puzzle-r8356-a';
    raise exception 'FAIL (R8356000): a puzzle was retired as "boredom"';
  exception when check_violation then
    raise notice 'OK (R8356000): a reason outside the serve check''s two is refused (%)', sqlstate;
  end;
  begin
    update public.puzzles set final_hash = null where id = 'puzzle-r8356-a';
    raise exception 'FAIL (R8356000): a solution was kept without its hash';
  exception when check_violation then
    raise notice 'OK (R8356000): a solution keeps its hash (%)', sqlstate;
  end;
  begin
    update public.puzzles set day = '2026-12-20', daily_tier = 'easy' where id = 'puzzle-r8356-a';
    raise exception 'FAIL (R8356000): a generated puzzle took a day';
  exception when check_violation then
    raise notice 'OK (R8356000): only a daily puzzle has a day (%)', sqlstate;
  end;
  begin
    insert into public.puzzles (id, kind, tier, goal, seed, rating, deviation, volatility, catalog_version,
                                generator_version, policy_version, position, created_at, day, daily_tier)
    values ('puzzle-r8356-d2', 'daily', 'medium', '{"kind":"win"}', 's-d2', 1200, 350, 0.06, 'v1', 1, 'v1',
            '{"seed":"s"}', 1, '2026-12-20', 'medium');
    raise exception 'FAIL (R8356000): a day took a second puzzle of one tier';
  exception when unique_violation then
    raise notice 'OK (R8356000): one daily puzzle per day and tier (%)', sqlstate;
  end;
  raise notice 'OK (R8356000): the puzzles'' checks hold';
end $$;
rollback;

\echo '### R8356001: one rated and one counted attempt per account and puzzle, and the rows go with their profile ###'
begin;
-- A fresh account (its profile made by 0001's trigger), so the cascade below leaves profiles 1 and 2 alone.
insert into auth.users (id, email, email_confirmed_at)
values ('b8356000-0000-4000-8000-000000000001', 'puzzles@example.test', now());
insert into public.puzzles (id, kind, tier, goal, seed, rating, deviation, volatility, catalog_version,
                            generator_version, policy_version, position, solution, final_hash, created_at)
values ('puzzle-r8356-b', 'generated', 'easy', '{"kind":"lethal"}', 's-b', 600, 350, 0.06, 'v1', 1, 'v1',
        '{"seed":"s"}', '[]', 'h', 1);

do $$
begin
  -- Vacuity guard: a rated, counted attempt and the player's row are taken.
  insert into public.puzzle_attempts (id, profile_id, puzzle_id, mode, rated, solved, counted, log, client_ms, at)
  values ('a8356000-0000-4000-8000-000000000001', 'b8356000-0000-4000-8000-000000000001', 'puzzle-r8356-b',
          'infinite', true, true, true, '[]', 5000, 10);
  insert into public.puzzle_profiles (profile_id, puzzle_rating, puzzle_deviation, puzzle_volatility,
                                      battle_rating, battle_deviation, battle_volatility, updated_at)
  values ('b8356000-0000-4000-8000-000000000001', 1000, 350, 0.06, 1000, 350, 0.06, 10);
  begin
    insert into public.puzzle_attempts (id, profile_id, puzzle_id, mode, rated, solved, counted, log, client_ms, at)
    values ('a8356000-0000-4000-8000-000000000002', 'b8356000-0000-4000-8000-000000000001', 'puzzle-r8356-b',
            'infinite', true, false, false, '[]', 5000, 11);
    raise exception 'FAIL (R8356001): an account took a second rated attempt on one puzzle';
  exception when unique_violation then
    raise notice 'OK (R8356001): one rated attempt per account and puzzle (%)', sqlstate;
  end;
  begin
    insert into public.puzzle_attempts (id, profile_id, puzzle_id, mode, rated, solved, counted, log, client_ms, at)
    values ('a8356000-0000-4000-8000-000000000003', 'b8356000-0000-4000-8000-000000000001', 'puzzle-r8356-b',
            'infinite', false, true, true, '[]', 5000, 12);
    raise exception 'FAIL (R8356001): an account took a second counted solve of one puzzle';
  exception when unique_violation then
    raise notice 'OK (R8356001): one counted solve per account and puzzle (%)', sqlstate;
  end;
  begin
    insert into public.puzzle_attempts (id, profile_id, puzzle_id, mode, rated, solved, counted, log, client_ms, at)
    values ('a8356000-0000-4000-8000-000000000004', '22222222-2222-2222-2222-222222222222', 'puzzle-r8356-b',
            'infinite', false, false, true, '[]', 5000, 12);
    raise exception 'FAIL (R8356001): an unsolved attempt was counted';
  exception when check_violation then
    raise notice 'OK (R8356001): only a solve counts (%)', sqlstate;
  end;
  begin
    insert into public.puzzle_attempts (id, profile_id, puzzle_id, mode, rated, solved, counted, log, client_ms, at)
    values ('a8356000-0000-4000-8000-000000000005', '22222222-2222-2222-2222-222222222222', 'puzzle-r8356-b',
            'practice', false, false, false, '[]', 5000, 12);
    raise exception 'FAIL (R8356001): an attempt took the mode "practice"';
  exception when check_violation then
    raise notice 'OK (R8356001): a mode outside the four is refused (%)', sqlstate;
  end;
  begin
    update public.puzzle_profiles set solved_easy = -1 where profile_id = 'b8356000-0000-4000-8000-000000000001';
    raise exception 'FAIL (R8356001): a player''s row took a negative count';
  exception when check_violation then
    raise notice 'OK (R8356001): a negative count is refused (%)', sqlstate;
  end;
  -- A seen solution marks a counted row too.
  update public.puzzle_attempts set solution_seen = true where puzzle_id = 'puzzle-r8356-b';
  -- The profile going takes its attempts and its row with it.
  delete from auth.users where id = 'b8356000-0000-4000-8000-000000000001';
  if exists (select 1 from public.puzzle_attempts where profile_id = 'b8356000-0000-4000-8000-000000000001')
     or exists (select 1 from public.puzzle_profiles where profile_id = 'b8356000-0000-4000-8000-000000000001') then
    raise exception 'FAIL (R8356001): a deleted profile''s attempts or row stayed';
  end if;
  if not exists (select 1 from public.puzzles where id = 'puzzle-r8356-b') then
    raise exception 'FAIL (R8356001): the puzzle went with a player';
  end if;
  raise notice 'OK (R8356001): the attempts'' and players'' checks hold';
end $$;
rollback;

-- 0131 is a data migration, so it is applied again here over rows of each kind.
\echo '### R9269005: 0131 retires the generated Hard puzzles older than version 6 and nothing else ###'
begin;
insert into public.puzzles (id, kind, tier, goal, seed, rating, deviation, volatility, catalog_version,
                            generator_version, policy_version, position, created_at, day, daily_tier)
values
  ('r9269-old', 'generated', 'hard', '{"kind":"mirror"}', 's1', 1800, 350, 0.06, 'v1', 5, 'v1', '{"seed":"s"}', 1, null, null),
  ('r9269-new', 'generated', 'hard', '{"kind":"lethal"}', 's2', 1800, 350, 0.06, 'v1', 6, 'v1', '{"seed":"s"}', 1, null, null),
  ('r9269-medium', 'generated', 'medium', '{"kind":"mirror"}', 's3', 1200, 350, 0.06, 'v1', 4, 'v1', '{"seed":"s"}', 1, null, null),
  ('r9269-daily', 'daily', 'hard', '{"kind":"mirror"}', 's4', 1800, 350, 0.06, 'v1', 4, 'v1', '{"seed":"s"}', 1, '2026-12-20', 'hard'),
  ('r9269-gone', 'generated', 'hard', '{"kind":"mirror"}', 's5', 1800, 350, 0.06, 'v1', 4, 'v1', '{"seed":"s"}', 1, null, null);
update public.puzzles set retired_at = 7, retired_reason = 'earlier_patch' where id = 'r9269-gone';
\i /tmp/0131_retire_old_hard_puzzles.sql
\i /tmp/0131_retire_old_hard_puzzles.sql
do $$
declare
  got text;
begin
  select string_agg(id || ' ' || coalesce(retired_reason, 'served'), ', ' order by id) into got
    from public.puzzles where id like 'r9269-%';
  if got is distinct from 'r9269-daily served, r9269-gone earlier_patch, r9269-medium served, r9269-new served, r9269-old rules_changed' then
    raise exception 'FAIL (R9269005): 0131 left [%]', got;
  end if;
  if (select retired_at from public.puzzles where id = 'r9269-gone') <> 7 then
    raise exception 'FAIL (R9269005): 0131 retired a retired puzzle again';
  end if;
  raise notice 'OK (R9269005): 0131 retires the generated Hard puzzles older than version 6, once, and leaves the rest';
end $$;
rollback;

-- 0138 the same.
\echo '### R9689006: 0138 retires the generated puzzles older than version 8, of every tier, and nothing else ###'
begin;
insert into public.puzzles (id, kind, tier, goal, seed, rating, deviation, volatility, catalog_version,
                            generator_version, policy_version, position, created_at, day, daily_tier)
values
  ('r9689-easy', 'generated', 'easy', '{"kind":"lethal"}', 't1', 700, 350, 0.06, 'v1', 7, 'v1', '{"seed":"s"}', 1, null, null),
  ('r9689-medium', 'generated', 'medium', '{"kind":"mirror"}', 't2', 1200, 350, 0.06, 'v1', 7, 'v1', '{"seed":"s"}', 1, null, null),
  ('r9689-hard', 'generated', 'hard', '{"kind":"lethal"}', 't3', 1800, 350, 0.06, 'v1', 6, 'v1', '{"seed":"s"}', 1, null, null),
  ('r9689-new', 'generated', 'hard', '{"kind":"clearAll"}', 't4', 1800, 350, 0.06, 'v1', 8, 'v1', '{"seed":"s"}', 1, null, null),
  ('r9689-daily', 'daily', 'hard', '{"kind":"lethal"}', 't5', 1800, 350, 0.06, 'v1', 7, 'v1', '{"seed":"s"}', 1, '2026-12-21', 'hard'),
  ('r9689-gone', 'generated', 'easy', '{"kind":"mirror"}', 't6', 700, 350, 0.06, 'v1', 4, 'v1', '{"seed":"s"}', 1, null, null);
update public.puzzles set retired_at = 7, retired_reason = 'earlier_patch' where id = 'r9689-gone';
\i /tmp/0138_retire_short_puzzles.sql
\i /tmp/0138_retire_short_puzzles.sql
do $$
declare
  got text;
begin
  select string_agg(id || ' ' || coalesce(retired_reason, 'served'), ', ' order by id) into got
    from public.puzzles where id like 'r9689-%';
  if got is distinct from 'r9689-daily served, r9689-easy rules_changed, r9689-gone earlier_patch, r9689-hard rules_changed, r9689-medium rules_changed, r9689-new served' then
    raise exception 'FAIL (R9689006): 0138 left [%]', got;
  end if;
  if (select retired_at from public.puzzles where id = 'r9689-gone') <> 7 then
    raise exception 'FAIL (R9689006): 0138 retired a retired puzzle again';
  end if;
  raise notice 'OK (R9689006): 0138 retires the generated puzzles older than version 8, once, and leaves the rest';
end $$;
rollback;

-- 0141 the same.
\echo '### R9983016: 0141 retires the generated puzzles older than version 9, of every tier, and nothing else ###'
begin;
insert into public.puzzles (id, kind, tier, goal, seed, rating, deviation, volatility, catalog_version,
                            generator_version, policy_version, position, created_at, day, daily_tier)
values
  ('r9983-easy', 'generated', 'easy', '{"kind":"lethal"}', 't1', 700, 350, 0.06, 'v1', 8, 'v1', '{"seed":"s"}', 1, null, null),
  ('r9983-medium', 'generated', 'medium', '{"kind":"mirror"}', 't2', 1200, 350, 0.06, 'v1', 8, 'v1', '{"seed":"s"}', 1, null, null),
  ('r9983-hard', 'generated', 'hard', '{"kind":"lethal"}', 't3', 1800, 350, 0.06, 'v1', 6, 'v1', '{"seed":"s"}', 1, null, null),
  ('r9983-new', 'generated', 'hard', '{"kind":"clearAll"}', 't4', 1800, 350, 0.06, 'v1', 9, 'v1', '{"seed":"s"}', 1, null, null),
  ('r9983-daily', 'daily', 'hard', '{"kind":"lethal"}', 't5', 1800, 350, 0.06, 'v1', 8, 'v1', '{"seed":"s"}', 1, '2026-12-21', 'hard'),
  ('r9983-gone', 'generated', 'easy', '{"kind":"mirror"}', 't6', 700, 350, 0.06, 'v1', 4, 'v1', '{"seed":"s"}', 1, null, null);
update public.puzzles set retired_at = 7, retired_reason = 'earlier_patch' where id = 'r9983-gone';
\i /tmp/0141_retire_repeating_puzzles.sql
\i /tmp/0141_retire_repeating_puzzles.sql
do $$
declare
  got text;
begin
  select string_agg(id || ' ' || coalesce(retired_reason, 'served'), ', ' order by id) into got
    from public.puzzles where id like 'r9983-%';
  if got is distinct from 'r9983-daily served, r9983-easy rules_changed, r9983-gone earlier_patch, r9983-hard rules_changed, r9983-medium rules_changed, r9983-new served' then
    raise exception 'FAIL (R9983016): 0141 left [%]', got;
  end if;
  if (select retired_at from public.puzzles where id = 'r9983-gone') <> 7 then
    raise exception 'FAIL (R9983016): 0141 retired a retired puzzle again';
  end if;
  raise notice 'OK (R9983016): 0141 retires the generated puzzles older than version 9, once, and leaves the rest';
end $$;
rollback;
