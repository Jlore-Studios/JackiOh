-- §17.11, migration 0127 (R8359001, R8359002, #8359): a Rush battle's checks, one open battle run per account, one
-- open challenge per pair and direction, and what an account's deletion leaves. Run after every migration; each
-- check that could pass vacuously carries a guard, and the block that writes is rolled back. The client's refusal
-- on the tables is 02_rls_as_client.sql's CHECK 3; their RLS is 01's.
\set ON_ERROR_STOP on

\echo '### R8359001: the battles'' checks ###'
\echo '### R8359002: the challenges'' checks ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('b8359000-0000-4000-8000-000000000001', 'battle-a@example.test', now()),
       ('b8359000-0000-4000-8000-000000000002', 'battle-b@example.test', now());
do $$
declare
  a constant uuid := 'b8359000-0000-4000-8000-000000000001';
  b constant uuid := 'b8359000-0000-4000-8000-000000000002';
  pair constant uuid := 'd8359000-0000-4000-8000-000000000001';
  haunted constant uuid := 'd8359000-0000-4000-8000-000000000002';
  bad text;
begin
  -- Vacuity guard: a pair's battle, a ghost's, and both players' runs are taken.
  insert into public.rush_battles (id, kind, seed, puzzles, starts_at, deadline, a_profile, b_kind, b_profile)
  values (pair, 'rated', 's', '["p"]', 1000, 301000, a, 'player', b);
  insert into public.rush_battles (id, kind, seed, puzzles, starts_at, deadline, a_profile, b_kind, ghost_name,
                                   ghost_rating, ghost_timeline)
  values (haunted, 'rated', 's', '["p"]', 1000, 301000, a, 'ghost', 'Ghosty', 1000, '[]');
  insert into public.rush_runs (id, profile_id, rush, battle, seed, started_at, deadline, served_at)
  values ('c8359000-0000-4000-8000-000000000001', a, 'mixed', pair, 's', 1000, 301000, 1000),
         ('c8359000-0000-4000-8000-000000000002', b, 'mixed', pair, 's', 1000, 301000, 1000);

  foreach bad in array array[
    $q$update public.rush_battles set kind = 'ranked' where id = $1$q$,
    $q$update public.rush_battles set puzzles = '[]' where id = $1$q$,
    $q$update public.rush_battles set puzzles = '{}' where id = $1$q$,
    $q$update public.rush_battles set deadline = 1000 where id = $1$q$,
    $q$update public.rush_battles set b_profile = a_profile where id = $1$q$,
    $q$update public.rush_battles set ghost_rating = 1000 where id = $1$q$,
    $q$update public.rush_battles set b_kind = 'ghost' where id = $1$q$,
    $q$update public.rush_battles set winner = 'a' where id = $1$q$,
    $q$update public.rush_battles set settled_at = 2, winner = 'c' where id = $1$q$,
    $q$update public.rush_battles set a_before = 1, a_after = 2 where id = $1$q$,
    $q$update public.rush_battles set settled_at = 2, winner = 'a', a_before = 1 where id = $1$q$,
    $q$update public.rush_battles set settled_at = 2, winner = 'a', kind = 'friend', a_before = 1, a_after = 2
        where id = $1$q$
  ] loop
    begin
      execute bad using pair;
      raise exception 'FAIL (R8359001): a battle took: %', bad;
    exception when check_violation then
      raise notice 'OK (R8359001): refused: %', bad;
    end;
  end loop;
  begin
    update public.rush_battles set kind = 'friend' where id = haunted;
    raise exception 'FAIL (R8359003): a friend battle holds a ghost';
  exception when check_violation then
    raise notice 'OK (R8359003): only a rated battle holds a ghost (%)', sqlstate;
  end;
  begin
    update public.rush_battles set settled_at = 2, winner = 'a', b_before = 1, b_after = 2 where id = haunted;
    raise exception 'FAIL (R8359004): a ghost''s rating moved';
  exception when check_violation then
    raise notice 'OK (R8359004): a ghost''s rating never moves (%)', sqlstate;
  end;
  begin
    insert into public.rush_runs (id, profile_id, rush, battle, seed, started_at, deadline, served_at)
    values ('c8359000-0000-4000-8000-000000000003', a, 'mixed', haunted, 's', 1000, 301000, 1000);
    raise exception 'FAIL (R8359001): an account took a second open battle run';
  exception when unique_violation then
    raise notice 'OK (R8359001): one open battle run per account (%)', sqlstate;
  end;
  begin
    update public.rush_runs set battle = 'd8359000-0000-4000-8000-00000000000f'
     where id = 'c8359000-0000-4000-8000-000000000001';
    raise exception 'FAIL (R8359001): a run named no battle';
  exception when foreign_key_violation then
    raise notice 'OK (R8359001): a battle run names its battle (%)', sqlstate;
  end;

  insert into public.rush_battle_challenges (id, from_profile, to_profile, created_at, expires_at)
  values ('e8359000-0000-4000-8000-000000000001', a, b, 1, 2), ('e8359000-0000-4000-8000-000000000002', b, a, 1, 2);
  begin
    insert into public.rush_battle_challenges (id, from_profile, to_profile, created_at, expires_at)
    values ('e8359000-0000-4000-8000-000000000003', a, b, 1, 2);
    raise exception 'FAIL (R8359002): two open challenges from one player to another';
  exception when unique_violation then
    raise notice 'OK (R8359002): one open challenge per pair and direction (%)', sqlstate;
  end;
  begin
    insert into public.rush_battle_challenges (id, from_profile, to_profile, created_at, expires_at)
    values ('e8359000-0000-4000-8000-000000000004', a, a, 1, 2);
    raise exception 'FAIL (R8359002): a player challenged themselves';
  exception when check_violation then
    raise notice 'OK (R8359002): nobody challenges themselves (%)', sqlstate;
  end;

  delete from auth.users where id = a;
  if (select count(*) from public.rush_battles where id in (pair, haunted) and a_profile is null) <> 2
     or not exists (select 1 from public.rush_battles where id = pair and b_profile = b) then
    raise exception 'FAIL (R8359001): a deleted player took the other''s battle';
  end if;
  if exists (select 1 from public.rush_runs where profile_id = a)
     or not exists (select 1 from public.rush_runs where profile_id = b and battle = pair) then
    raise exception 'FAIL (R8359001): a deleted player''s run stayed, or the other''s went';
  end if;
  if exists (select 1 from public.rush_battle_challenges) then
    raise exception 'FAIL (R8359002): a deleted player''s challenges stayed';
  end if;
  raise notice 'OK (R8359001, R8359002): a deletion leaves the other''s battle and no challenge';
end $$;
rollback;
