-- The complexity level of a Jlore Jlards room and match (migration 0155, SPEC §9.5, §19.9, R10807001; issue
-- #10807). Runs after 93_battlegrounds_puzzles.sql.
\set ON_ERROR_STOP on

-- Same rules as 01-93: every check raises on failure, every expected refusal is matched on its sqlstate and on
-- the constraint it names, and every block runs inside a transaction that is rolled back.

\echo '### R10807001: a level is 1 to 4, and a row that names none reads null, the whole mode ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('b1080700-0000-4000-8000-000000000001', 'levels1@example.test', now());
\i /tmp/0155_jlards_complexity.sql
do $$
declare
  host constant uuid := 'b1080700-0000-4000-8000-000000000001';
  held record;
  broken text;
  c text;
  level int;
begin
  -- As a server from before 0155 writes one.
  insert into public.matches (room_code, room_mode, status, seed, p1_profile_id, p1_deck, catalog_version, ceiling_at)
  values ('LVLAAA', 'jlards', 'open', '', host, '[]'::jsonb, 'test', now() + interval '1 hour')
  returning room_jlards_complexity, jlards_complexity into held;
  if held.room_jlards_complexity is not null or held.jlards_complexity is not null then
    raise exception 'FAIL (R10807001): a room that names no level reads %', held;
  end if;
  foreach c in array array['room_jlards_complexity', 'jlards_complexity'] loop
    for level in 1..4 loop
      execute format('update public.matches set %I = $1 where room_code = ''LVLAAA''', c) using level;
    end loop;
    foreach level in array array[0, 5] loop
      begin
        execute format('update public.matches set %I = $1 where room_code = ''LVLAAA''', c) using level;
        raise exception 'FAIL (R10807001): % took level %', c, level;
      exception when check_violation then
        get stacked diagnostics broken = constraint_name;
        if broken <> 'matches_' || c || '_check' then raise; end if;
      end;
    end loop;
  end loop;
  raise notice 'OK (R10807001): a level is 1 to 4 or null';
end $$;
rollback;

\echo '### R10807001: no client role reads or writes a level ###'
do $$
declare
  r text;
  c text;
begin
  foreach r in array array['anon', 'authenticated'] loop
    foreach c in array array['room_jlards_complexity', 'jlards_complexity'] loop
      if has_column_privilege(r, 'public.matches', c, 'select')
         or has_column_privilege(r, 'public.matches', c, 'update') then
        raise exception 'FAIL (R10807001): % can reach matches.%', r, c;
      end if;
    end loop;
  end loop;
  raise notice 'OK (R10807001): a level is the server''s alone';
end $$;
