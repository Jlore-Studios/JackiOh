-- §9.8, migration 0149 (R10639000, #10639): a visitor's place keeps a hash and never an address, no client role
-- reaches the table, and a place goes with its profile.
\set ON_ERROR_STOP on

\echo '### R10639000: guest places ###'
begin;
insert into public.profiles (id, kind, status) values
  ('10639000-0000-4000-8000-000000000001', 'device', 'pending');
insert into public.guest_places (profile_id, network, taken_at) values
  ('10639000-0000-4000-8000-000000000001', repeat('a', 64), 1);
do $$
declare
  r text;
begin
  begin
    update public.guest_places set network = '203.0.113.7';
    raise exception 'FAIL (R10639000): an address was stored in the clear';
  exception when check_violation then null;
  end;

  foreach r in array array['anon', 'authenticated'] loop
    if has_table_privilege(r, 'public.guest_places', 'select, insert, update, delete') then
      raise exception 'FAIL (R10639000): % can reach guest_places', r;
    end if;
  end loop;

  delete from public.profiles where id = '10639000-0000-4000-8000-000000000001';
  if exists (select 1 from public.guest_places) then
    raise exception 'FAIL (R10639000): a deleted profile leaves its network';
  end if;
  raise notice 'OK (R10639000): hashed, server-only and gone with its profile';
end $$;
rollback;
