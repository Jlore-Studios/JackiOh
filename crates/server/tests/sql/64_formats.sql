-- All Random is queued, paired, dealt and recorded by format (migration 0113, SPEC §9.5, R6370000; issue
-- #6370). Runs after 63_admin_daily.sql.
\set ON_ERROR_STOP on

-- Same rules as 01-63: every check raises on failure (`raise exception 'FAIL (R…): …'`), every expected
-- refusal is matched on its sqlstate and on the constraint it names, each check that could pass vacuously
-- carries a guard, and every block runs inside a transaction that is rolled back. Each heading names the
-- ruling this file proves, as `### R6370000: … ###`.

\echo '### R6370000: a ticket, a room and a match written without a format read ''all'', and 0113 applied again keeps a pick ###'
begin;
-- Rows as a server from before 0113 writes them: no format named. One ticket already holds a pick, which
-- 0113 applied again must leave.
insert into auth.users (id, email, email_confirmed_at) values
  ('b6370000-0000-4000-8000-000000000001', 'format1@example.test', now()),
  ('b6370000-0000-4000-8000-000000000002', 'format2@example.test', now());
insert into public.tickets (id, profile_id, rating, mode, frozen_deck, catalog_version, status)
values ('a6370000-0000-4000-8000-000000000001', 'b6370000-0000-4000-8000-000000000001', 1000, 'random', '[]',
        'core-1', 'cancelled');
insert into public.tickets (id, profile_id, rating, mode, frozen_deck, catalog_version, status, format_pick)
values ('a6370000-0000-4000-8000-000000000002', 'b6370000-0000-4000-8000-000000000002', 1000, 'random', '[]',
        'core-1', 'cancelled', 'classic');
insert into public.matches (id, room_code, room_mode, status, seed, p1_profile_id, p1_deck, catalog_version,
                            ceiling_at)
values ('c6370000-0000-4000-8000-000000000001', 'FRMTAL', 'random', 'open', '',
        'b6370000-0000-4000-8000-000000000001', '[]', 'core-1', now() + interval '1 hour');
\i /tmp/0113_formats.sql
do $$
declare
  v text;
  n int;
begin
  select count(*) into n from public.tickets where id::text like 'a6370000-%';
  if n <> 2 then
    raise exception 'FAIL (R6370000): % seeded tickets, not 2; the checks below would prove nothing', n;
  end if;
  select format_pick into v from public.tickets where id = 'a6370000-0000-4000-8000-000000000001';
  if v is distinct from 'all' then
    raise exception 'FAIL (R6370000): a ticket written without a pick reads %, not ''all''', v;
  end if;
  select format_pick into v from public.tickets where id = 'a6370000-0000-4000-8000-000000000002';
  if v is distinct from 'classic' then
    raise exception 'FAIL (R6370000): applying 0113 again rewrote a ticket''s pick to %', v;
  end if;
  select room_format_pick into v from public.matches where id = 'c6370000-0000-4000-8000-000000000001';
  if v is distinct from 'all' then
    raise exception 'FAIL (R6370000): a room written without a pick reads %, not ''all''', v;
  end if;
  select format into v from public.matches where id = 'c6370000-0000-4000-8000-000000000001';
  if v is distinct from 'all' then
    raise exception 'FAIL (R6370000): a match written without a format reads %, not ''all''', v;
  end if;
  raise notice 'OK (R6370000): no format reads ''all'', and a pick already made stays';
end $$;
rollback;

\echo '### R6370000: a pick is ''all'', ''random'' or an id, and a match''s format is never ''random'' ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('b6370000-0000-4000-8000-000000000003', 'format3@example.test', now());
do $$
declare
  refused_by text;
  junk text;
begin
  foreach junk in array array['', 'Core', 'core; drop table x', '42', 'a-format-id-far-too-long-to-be-any-format'] loop
    begin
      insert into public.tickets (profile_id, rating, mode, frozen_deck, catalog_version, status, format_pick)
      values ('b6370000-0000-4000-8000-000000000003', 1000, 'random', '[]', 'core-1', 'cancelled', junk);
      raise exception 'FAIL (R6370000): a ticket took the pick %', quote_literal(junk);
    exception
      when check_violation then
        get stacked diagnostics refused_by = constraint_name;
        if refused_by <> 'tickets_format_pick_check' then
          raise exception 'FAIL (R6370000): % was refused by %, not tickets_format_pick_check', quote_literal(junk), refused_by;
        end if;
    end;
    begin
      insert into public.matches (room_code, room_mode, status, seed, p1_profile_id, p1_deck, catalog_version,
                                  ceiling_at, room_format_pick)
      values ('FRMTJK', 'random', 'open', '', 'b6370000-0000-4000-8000-000000000003', '[]', 'core-1',
              now() + interval '1 hour', junk);
      raise exception 'FAIL (R6370000): a room took the pick %', quote_literal(junk);
    exception
      when check_violation then
        get stacked diagnostics refused_by = constraint_name;
        if refused_by <> 'matches_room_format_pick_check' then
          raise exception 'FAIL (R6370000): % was refused by %, not matches_room_format_pick_check', quote_literal(junk), refused_by;
        end if;
    end;
  end loop;
  foreach junk in array array['', 'Core', 'random'] loop
    begin
      insert into public.matches (room_code, room_mode, status, seed, p1_profile_id, p1_deck, catalog_version,
                                  ceiling_at, format)
      values ('FRMTJK', 'random', 'open', '', 'b6370000-0000-4000-8000-000000000003', '[]', 'core-1',
              now() + interval '1 hour', junk);
      raise exception 'FAIL (R6370000): a match took the format %', quote_literal(junk);
    exception
      when check_violation then
        get stacked diagnostics refused_by = constraint_name;
        if refused_by <> 'matches_format_check' then
          raise exception 'FAIL (R6370000): % was refused by %, not matches_format_check', quote_literal(junk), refused_by;
        end if;
    end;
  end loop;
  insert into public.tickets (profile_id, rating, mode, frozen_deck, catalog_version, status, format_pick)
  values ('b6370000-0000-4000-8000-000000000003', 1000, 'random', '[]', 'core-1', 'cancelled', 'random');
  insert into public.matches (room_code, room_mode, status, seed, p1_profile_id, p1_deck, catalog_version,
                              ceiling_at, room_format_pick, format)
  values ('FRMTPK', 'random', 'open', '', 'b6370000-0000-4000-8000-000000000003', '[]', 'core-1',
          now() + interval '1 hour', 'random', 'stinkyscape');
  raise notice 'OK (R6370000): junk is refused, ''random'' is refused as a match''s format, and a pick and a format are taken';
end $$;
rollback;

\echo '### R6370000: a player reads their own ticket''s pick, and no client reads a match''s format ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('b6370000-0000-4000-8000-000000000004', 'format4@example.test', now());
insert into public.tickets (id, profile_id, rating, mode, frozen_deck, catalog_version, status, format_pick)
values ('a6370000-0000-4000-8000-000000000004', 'b6370000-0000-4000-8000-000000000004', 1000, 'random', '[]',
        'core-1', 'cancelled', 'meditative');
do $$
begin
  if has_column_privilege('authenticated', 'public.matches', 'format', 'SELECT')
     or has_column_privilege('anon', 'public.matches', 'format', 'SELECT')
     or has_column_privilege('authenticated', 'public.matches', 'room_format_pick', 'SELECT') then
    raise exception 'FAIL (R6370000): a client role reads a match''s format or a room''s pick';
  end if;
  if has_column_privilege('anon', 'public.tickets', 'format_pick', 'SELECT') then
    raise exception 'FAIL (R6370000): anon reads a ticket''s pick';
  end if;
end $$;
set local role authenticated;
select set_config('request.jwt.claim.sub', 'b6370000-0000-4000-8000-000000000004', true);
do $$
declare
  v text;
begin
  select format_pick into v from public.tickets where id = 'a6370000-0000-4000-8000-000000000004';
  if v is distinct from 'meditative' then
    raise exception 'FAIL (R6370000): the ticket''s owner reads its pick as %, not meditative', v;
  end if;
  raise notice 'OK (R6370000): the owner reads their pick, and no client reads a match''s';
end $$;
rollback;
