-- §18, migration 0132 (R9256002, R9256003, R9256005, #9256): a Battlegrounds game's checks, one live seat per
-- account, and what an account's deletion leaves. Run after every migration; the block that writes is rolled back.
-- The client's refusal on the tables is 02_rls_as_client.sql's CHECK 3; their RLS is 01's.
\set ON_ERROR_STOP on

\echo '### R9256002: a game and its state ###'
\echo '### R9256005: one live seat per account ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('b9256000-0000-4000-8000-000000000001', 'bg-a@example.test', now()),
       ('b9256000-0000-4000-8000-000000000002', 'bg-b@example.test', now());
do $$
declare
  a constant uuid := 'b9256000-0000-4000-8000-000000000001';
  b constant uuid := 'b9256000-0000-4000-8000-000000000002';
  first constant uuid := 'd9256000-0000-4000-8000-000000000001';
  next constant uuid := 'd9256000-0000-4000-8000-000000000002';
  bad text;
begin
  -- Vacuity guard: a live game of two people and a bot is taken.
  insert into public.battlegrounds_games (id, content_version, state, created_at, saved_at)
  values (first, 'v', '\x01', now(), now()), (next, 'v', '\x01', now(), now());
  insert into public.battlegrounds_seats (game_id, seat, profile_id, bot)
  values (first, 0, a, false), (first, 1, b, false), (first, 2, null, true);

  foreach bad in array array[
    $q$update public.battlegrounds_games set state = null where id = $1$q$,
    $q$update public.battlegrounds_games set state = '' where id = $1$q$,
    $q$update public.battlegrounds_games set ended_at = now() where id = $1$q$,
    $q$update public.battlegrounds_games set voided = true where id = $1$q$,
    $q$update public.battlegrounds_games set version = 0 where id = $1$q$,
    $q$update public.battlegrounds_seats set seat = 8 where game_id = $1 and seat = 2$q$,
    $q$update public.battlegrounds_seats set place = 9, over = true where game_id = $1 and seat = 2$q$,
    $q$update public.battlegrounds_seats set place = 3 where game_id = $1 and seat = 2$q$,
    $q$update public.battlegrounds_seats set bot = true where game_id = $1 and seat = 0$q$,
    $q$update public.battlegrounds_seats set profile_id = null where game_id = $1 and seat = 0$q$
  ] loop
    begin
      execute bad using first;
      raise exception 'FAIL (R9256002): a game took: %', bad;
    exception when check_violation then
      raise notice 'OK (R9256002): refused: %', bad;
    end;
  end loop;

  begin
    insert into public.battlegrounds_seats (game_id, seat, profile_id, bot) values (next, 0, a, false);
    raise exception 'FAIL (R9256005): an account took a second live seat';
  exception when unique_violation then
    raise notice 'OK (R9256005): one live seat per account (%)', sqlstate;
  end;
  begin
    delete from auth.users where id = a;
    raise exception 'FAIL (R9256005): an account in a live game was deleted';
  exception when check_violation then
    raise notice 'OK (R9256005): an account in a live game stays (%)', sqlstate;
  end;

  -- Placed, the account is free for the next game and may go, its seat kept empty.
  update public.battlegrounds_seats set over = true, place = 3 where game_id = first and seat = 0;
  insert into public.battlegrounds_seats (game_id, seat, profile_id, bot) values (next, 0, a, false);
  update public.battlegrounds_games set state = null, ended_at = now(), voided = true where id = next;
  update public.battlegrounds_seats set over = true where game_id = next;
  delete from auth.users where id = a;
  if (select count(*) from public.battlegrounds_seats where profile_id is null and not bot and over) <> 2 then
    raise exception 'FAIL (R9256005): a deleted player''s finished seats are not kept empty';
  end if;
  raise notice 'OK (R9256005): a deletion leaves the finished seats, empty';
end $$;
rollback;
