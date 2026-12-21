-- The qualifier and the Bot Arena (migration 0120, SPEC §9.14; R7861003, R7861004, R7861007; issue #7861).
-- Runs after 67_bot_standing.sql; profiles 1 and 2 (11111111-…, 22222222-…) are active by then (03 activated
-- them). Each table's checks and the open ticket's key. The client's refusal on all three tables is
-- 02_rls_as_client.sql's CHECK 3, with the other server-only tables; their RLS is 01's.
\set ON_ERROR_STOP on

-- Same rules as 01-67: every check raises on failure, every expected refusal is matched on its sqlstate,
-- each check that could pass vacuously carries a guard, and every block that writes is rolled back.

\echo '### R7861003: bot_arena_matches takes a qualifier or arena row with a token seat, and refuses another kind or none ###'
begin;
insert into public.matches (id, status, seed, p1_profile_id, p2_profile_id, p1_deck, p2_deck,
                            catalog_version, started_at, ceiling_at)
values ('e7861000-0000-4000-8000-000000000001', 'live', 'seed-7861',
        '11111111-1111-1111-1111-111111111111', '22222222-2222-2222-2222-222222222222',
        '[]', '[]', 'core-1', now(), now() + interval '1 hour');

do $$
begin
  -- Vacuity guard: a row in range is taken.
  insert into public.bot_arena_matches (match_id, kind, p1_token_id, p1_owner_id, house_bot_id, created_at)
  values ('e7861000-0000-4000-8000-000000000001', 'qualifier', 'b7861000-0000-4000-8000-000000000001',
          '11111111-1111-1111-1111-111111111111', '22222222-2222-2222-2222-222222222222', 10);
  if (select count(*) from public.bot_arena_matches
       where match_id = 'e7861000-0000-4000-8000-000000000001' and finished_at is null) <> 1 then
    raise exception 'FAIL (R7861003): a row in range was not taken';
  end if;
  begin
    update public.bot_arena_matches set kind = 'ranked' where match_id = 'e7861000-0000-4000-8000-000000000001';
    raise exception 'FAIL (R7861003): bot_arena_matches took the kind "ranked"';
  exception when check_violation then
    raise notice 'OK (R7861003): a kind outside qualifier and arena is refused (%)', sqlstate;
  end;
  begin
    update public.bot_arena_matches set p1_token_id = null where match_id = 'e7861000-0000-4000-8000-000000000001';
    raise exception 'FAIL (R7861003): bot_arena_matches took a row with no token seat';
  exception when check_violation then
    raise notice 'OK (R7861003): a row with no token seat is refused (%)', sqlstate;
  end;
  -- The match's row going takes the arena row with it.
  delete from public.matches where id = 'e7861000-0000-4000-8000-000000000001';
  if exists (select 1 from public.bot_arena_matches where match_id = 'e7861000-0000-4000-8000-000000000001') then
    raise exception 'FAIL (R7861003): the arena row outlived its match';
  end if;
  raise notice 'OK (R7861003): bot_arena_matches checks its kind and seats and goes with its match';
end $$;
rollback;

\echo '### R7861004, R7861007: one open ticket per token, a matched ticket names its match, and an arena rating stays in range ###'
begin;
insert into public.bot_tokens (id, profile_id, name, token_hash, scopes, created_at, expires_at)
values ('b7861000-0000-4000-8000-000000000001', '11111111-1111-1111-1111-111111111111', 'runner',
        repeat('b', 64), array['play:arena'], 1, 9000000000000);

do $$
begin
  -- Vacuity guard: an open ticket is taken.
  insert into public.bot_arena_tickets (id, token_id, profile_id, rating, deck, catalog_version, enqueued_at,
                                         status)
  values ('a7861000-0000-4000-8000-000000000001', 'b7861000-0000-4000-8000-000000000001',
          '11111111-1111-1111-1111-111111111111', 1000, '{}', 'v1', 10, 'open');
  begin
    insert into public.bot_arena_tickets (id, token_id, profile_id, rating, deck, catalog_version, enqueued_at,
                                         status)
    values ('a7861000-0000-4000-8000-000000000002', 'b7861000-0000-4000-8000-000000000001',
            '11111111-1111-1111-1111-111111111111', 1000, '{}', 'v1', 11, 'open');
    raise exception 'FAIL (R7861004): a token took a second open ticket';
  exception when unique_violation then
    raise notice 'OK (R7861004): one open ticket per token (%)', sqlstate;
  end;
  begin
    update public.bot_arena_tickets set status = 'matched' where id = 'a7861000-0000-4000-8000-000000000001';
    raise exception 'FAIL (R7861004): a matched ticket took no match';
  exception when check_violation then
    raise notice 'OK (R7861004): a matched ticket names its match (%)', sqlstate;
  end;
  begin
    update public.bot_arena_tickets set status = 'waiting' where id = 'a7861000-0000-4000-8000-000000000001';
    raise exception 'FAIL (R7861004): a ticket took the status "waiting"';
  exception when check_violation then
    raise notice 'OK (R7861004): a status outside the three is refused (%)', sqlstate;
  end;
  -- A closed ticket frees its token for another.
  update public.bot_arena_tickets set status = 'cancelled', closed_at = 12
   where id = 'a7861000-0000-4000-8000-000000000001';
  insert into public.bot_arena_tickets (id, token_id, profile_id, rating, deck, catalog_version, enqueued_at,
                                         status)
  values ('a7861000-0000-4000-8000-000000000003', 'b7861000-0000-4000-8000-000000000001',
          '11111111-1111-1111-1111-111111111111', 1000, '{}', 'v1', 13, 'open');

  insert into public.bot_arena_ratings (token_id, profile_id, rating, deviation, volatility, updated_at)
  values ('b7861000-0000-4000-8000-000000000001', '11111111-1111-1111-1111-111111111111', 1000, 350, 0.06, 1);
  begin
    update public.bot_arena_ratings set games = -1 where token_id = 'b7861000-0000-4000-8000-000000000001';
    raise exception 'FAIL (R7861007): an arena rating took a negative count';
  exception when check_violation then
    raise notice 'OK (R7861007): a negative count is refused (%)', sqlstate;
  end;
  begin
    update public.bot_arena_ratings set deviation = 0 where token_id = 'b7861000-0000-4000-8000-000000000001';
    raise exception 'FAIL (R7861007): an arena rating took a deviation of 0';
  exception when check_violation then
    raise notice 'OK (R7861007): a deviation of 0 is refused (%)', sqlstate;
  end;
  -- A token going takes its tickets and rating with it.
  delete from public.bot_tokens where id = 'b7861000-0000-4000-8000-000000000001';
  if exists (select 1 from public.bot_arena_tickets where token_id = 'b7861000-0000-4000-8000-000000000001')
     or exists (select 1 from public.bot_arena_ratings where token_id = 'b7861000-0000-4000-8000-000000000001') then
    raise exception 'FAIL (R7861004): a deleted token''s ticket or rating stayed';
  end if;
  raise notice 'OK (R7861004, R7861007): the tickets'' and ratings'' checks hold';
end $$;
rollback;
