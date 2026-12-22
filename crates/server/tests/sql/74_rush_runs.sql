-- §17.11, migration 0126 (R8358001, R8358002, #8358): a Puzzle Rush run's checks, one open solo run per
-- account, and the runs and their attempts going with their profile. Run after every migration; each check that
-- could pass vacuously carries a guard, and the block that writes is rolled back. The client's refusal on the
-- table is 02_rls_as_client.sql's CHECK 3; its RLS is 01's.
\set ON_ERROR_STOP on

\echo '### R8358001: one open solo run per account, and its checks ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('b8358000-0000-4000-8000-000000000001', 'rush@example.test', now());
insert into public.puzzles (id, kind, tier, goal, seed, rating, deviation, volatility, catalog_version,
                            generator_version, policy_version, position, solution, final_hash, created_at)
values ('puzzle-r8358-a', 'generated', 'easy', '{"kind":"lethal"}', 's-a', 600, 350, 0.06, 'v1', 1, 'v1',
        '{"seed":"s"}', '[]', 'h', 1);
do $$
declare
  who constant uuid := 'b8358000-0000-4000-8000-000000000001';
  run constant uuid := 'c8358000-0000-4000-8000-000000000001';
begin
  -- Vacuity guard: an open solo run and its attempt are taken.
  insert into public.rush_runs (id, profile_id, rush, seed, started_at, deadline, puzzles, served_at)
  values (run, who, 'mixed', 's', 1000, 301000, '["puzzle-r8358-a"]', 1000);
  insert into public.puzzle_attempts (id, profile_id, puzzle_id, mode, rated, solved, counted, log, client_ms, at,
                                      rush_run)
  values ('a8358000-0000-4000-8000-000000000001', who, 'puzzle-r8358-a', 'rush', false, true, true, '[]', 5000,
          10, run);
  begin
    insert into public.rush_runs (id, profile_id, rush, seed, started_at, deadline, served_at)
    values ('c8358000-0000-4000-8000-000000000002', who, 'easy', 's', 1000, 301000, 1000);
    raise exception 'FAIL (R8358001): an account took a second open solo run';
  exception when unique_violation then
    raise notice 'OK (R8358001): one open solo run per account (%)', sqlstate;
  end;
  begin
    update public.rush_runs set rush = 'hallOfFame' where id = run;
    raise exception 'FAIL (R8358001): a run took the Rush "hallOfFame"';
  exception when check_violation then
    raise notice 'OK (R8358001): a Rush outside the four is refused (%)', sqlstate;
  end;
  begin
    update public.rush_runs set strikes = 2 where id = run;
    raise exception 'FAIL (R8358001): a run holds more answers than puzzles';
  exception when check_violation then
    raise notice 'OK (R8358001): no more answers than puzzles (%)', sqlstate;
  end;
  begin
    update public.rush_runs set finished_at = 999 where id = run;
    raise exception 'FAIL (R8358001): a run ended before it started';
  exception when check_violation then
    raise notice 'OK (R8358001): a run ends no sooner than it starts (%)', sqlstate;
  end;
  begin
    update public.rush_runs set deadline = 1000 where id = run;
    raise exception 'FAIL (R8358001): a run took a deadline at its start';
  exception when check_violation then
    raise notice 'OK (R8358001): a deadline is after the start (%)', sqlstate;
  end;
  -- Once it is over, or beside a battle's, another may open.
  update public.rush_runs set score = 1, finished_at = 301000 where id = run;
  insert into public.rush_battles (id, kind, seed, puzzles, starts_at, deadline, a_profile, b_kind)
  values ('d8358000-0000-4000-8000-000000000001', 'friend', 's', '["puzzle-r8358-a"]', 2000, 302000, who, 'player');
  insert into public.rush_runs (id, profile_id, rush, battle, seed, started_at, deadline, served_at)
  values ('c8358000-0000-4000-8000-000000000003', who, 'easy', null, 's', 2000, 302000, 2000),
         ('c8358000-0000-4000-8000-000000000004', who, 'easy', 'd8358000-0000-4000-8000-000000000001', 's', 2000,
          302000, 2000);
  raise notice 'OK (R8358001): the runs'' checks hold';
end $$;

\echo '### R8358002: a Rush attempt names its run, and both go with their profile ###'
do $$
declare
  who constant uuid := 'b8358000-0000-4000-8000-000000000001';
begin
  -- Vacuity guard: the block above left the account's runs and its attempt.
  if (select count(*) from public.rush_runs where profile_id = who) <> 3
     or (select count(*) from public.puzzle_attempts where profile_id = who) <> 1 then
    raise exception 'FAIL (R8358002): the runs and the attempt to delete are not there';
  end if;
  begin
    update public.puzzle_attempts set rush_run = 'c8358000-0000-4000-8000-00000000000f'
     where id = 'a8358000-0000-4000-8000-000000000001';
    raise exception 'FAIL (R8358002): an attempt named no run';
  exception when foreign_key_violation then
    raise notice 'OK (R8358002): a Rush attempt names its run (%)', sqlstate;
  end;
  delete from auth.users where id = who;
  if exists (select 1 from public.rush_runs where profile_id = who)
     or exists (select 1 from public.puzzle_attempts where profile_id = who) then
    raise exception 'FAIL (R8358002): a deleted profile''s runs or attempts stayed';
  end if;
  raise notice 'OK (R8358002): a deleted profile took its runs and attempts';
end $$;
rollback;
