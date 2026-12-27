-- §18.12, migration 0133 (R9258000, R9258003, #9258): a Battlegrounds custom lobby's checks, one lobby a person, and
-- what the end of its game's row, an account's deletion and its own deletion leave. Run after every migration; the
-- block that writes is rolled back. The client's refusal on the tables is 02_rls_as_client.sql's CHECK 3; their RLS
-- is 01's.
\set ON_ERROR_STOP on

\echo '### R9258000: a seat is a person or a bot, and a person is in one lobby ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('b9258000-0000-4000-8000-000000000001', 'bgl-a@example.test', now()),
       ('b9258000-0000-4000-8000-000000000002', 'bgl-b@example.test', now());
do $$
declare
  a constant uuid := 'b9258000-0000-4000-8000-000000000001';
  b constant uuid := 'b9258000-0000-4000-8000-000000000002';
  game constant uuid := 'd9258000-0000-4000-8000-000000000001';
  bad text;
begin
  -- Vacuity guard: a lobby of two people and a bot, playing, is taken.
  insert into public.battlegrounds_games (id, content_version, state, created_at, saved_at)
  values (game, 'v', '\x01', now(), now());
  insert into public.battlegrounds_lobbies (code, seats, pace, created_at, expires_at, game_id)
  values ('AAAAAA', 4, 'slow', now(), now(), game), ('BBBBBB', 2, 'normal', now(), now(), null);
  insert into public.battlegrounds_lobby_seats (code, seat, profile_id, bot, ready, joined_rev)
  values ('AAAAAA', 0, a, null, true, 0), ('AAAAAA', 1, b, null, false, 1), ('AAAAAA', 2, null, 5, false, null);

  foreach bad in array array[
    $q$update public.battlegrounds_lobbies set seats = 1 where code = 'AAAAAA'$q$,
    $q$update public.battlegrounds_lobbies set seats = 9 where code = 'AAAAAA'$q$,
    $q$update public.battlegrounds_lobbies set pace = 'blitz' where code = 'AAAAAA'$q$,
    $q$update public.battlegrounds_lobby_seats set seat = 8 where code = 'AAAAAA' and seat = 2$q$,
    $q$update public.battlegrounds_lobby_seats set bot = 6 where code = 'AAAAAA' and seat = 2$q$,
    $q$update public.battlegrounds_lobby_seats set bot = 0 where code = 'AAAAAA' and seat = 2$q$,
    $q$update public.battlegrounds_lobby_seats set bot = null where code = 'AAAAAA' and seat = 2$q$,
    $q$update public.battlegrounds_lobby_seats set ready = true where code = 'AAAAAA' and seat = 2$q$,
    $q$update public.battlegrounds_lobby_seats set bot = 1 where code = 'AAAAAA' and seat = 0$q$,
    $q$update public.battlegrounds_lobby_seats set joined_rev = null where code = 'AAAAAA' and seat = 0$q$
  ] loop
    begin
      execute bad;
      raise exception 'FAIL (R9258000): a lobby took: %', bad;
    exception when check_violation then
      raise notice 'OK (R9258000): refused: %', bad;
    end;
  end loop;

  begin
    insert into public.battlegrounds_lobby_seats (code, seat, profile_id, joined_rev) values ('BBBBBB', 0, a, 0);
    raise exception 'FAIL (R9258000): a person is in two lobbies';
  exception when unique_violation then
    raise notice 'OK (R9258000): one lobby a person (%)', sqlstate;
  end;
  begin
    update public.battlegrounds_lobbies set game_id = game where code = 'BBBBBB';
    raise exception 'FAIL (R9258003): two lobbies play one game';
  exception when unique_violation then
    raise notice 'OK (R9258003): one lobby a game (%)', sqlstate;
  end;

  delete from public.battlegrounds_games where id = game;
  if (select game_id from public.battlegrounds_lobbies where code = 'AAAAAA') is not null then
    raise exception 'FAIL (R9258003): a lobby still names a game that is gone';
  end if;
  delete from auth.users where id = a;
  if (select count(*) from public.battlegrounds_lobby_seats where code = 'AAAAAA') <> 2 then
    raise exception 'FAIL (R9258000): a deleted account kept its seat, or took another''s';
  end if;
  delete from public.battlegrounds_lobbies where code = 'AAAAAA';
  if exists (select from public.battlegrounds_lobby_seats where code = 'AAAAAA') then
    raise exception 'FAIL (R9258000): a lobby''s seats outlive it';
  end if;
  raise notice 'OK (R9258000, R9258003): the cascades';
end $$;
rollback;
