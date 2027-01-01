-- §9.11, migration 0155 (R10638000, #10638): a game left out of the card statistics holds one of the four reasons, no
-- client role reaches the table, and a row goes with its match.
\set ON_ERROR_STOP on

\echo '### R10638000: games left out of the card statistics ###'
begin;
insert into public.profiles (id, kind, status) values
  ('10638000-0000-4000-8000-000000000001', 'device', 'pending'),
  ('10638000-0000-4000-8000-000000000002', 'device', 'pending');
insert into public.matches (id, status, seed, p1_profile_id, p2_profile_id, p1_deck, p2_deck,
                            catalog_version, ceiling_at, started_at, ended_at)
values ('10638000-0000-4000-8000-00000000000a', 'over', 's', '10638000-0000-4000-8000-000000000001',
        '10638000-0000-4000-8000-000000000002', '[]', '[]', 'core-1', now(), now(), now());
insert into public.uncounted_games (match_id, reason) values ('10638000-0000-4000-8000-00000000000a', 'pair');
do $$
declare
  r text;
begin
  foreach r in array array['network', 'early', 'visitor', 'pair'] loop
    update public.uncounted_games set reason = r;
  end loop;
  begin
    update public.uncounted_games set reason = '203.0.113.7';
    raise exception 'FAIL (R10638000): a reason that is none was stored';
  exception when check_violation then null;
  end;

  foreach r in array array['anon', 'authenticated'] loop
    if has_table_privilege(r, 'public.uncounted_games', 'select, insert, update, delete') then
      raise exception 'FAIL (R10638000): % can reach uncounted_games', r;
    end if;
  end loop;

  delete from public.matches where id = '10638000-0000-4000-8000-00000000000a';
  if exists (select 1 from public.uncounted_games) then
    raise exception 'FAIL (R10638000): a deleted match leaves its row';
  end if;
  raise notice 'OK (R10638000): four reasons, server-only and gone with its match';
end $$;
rollback;
