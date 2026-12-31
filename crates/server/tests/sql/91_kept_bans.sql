-- §9.4, migration 0150 (R10222009, #10222): the kept bans are the server's alone, and hold a fingerprint and no
-- Jlore ID or address.
\set ON_ERROR_STOP on

\echo '### R10222009: kept_bans is server-only and takes nothing but fingerprints ###'
begin;
do $$
declare
  r text;
  p text;
  readable text;
begin
  foreach r in array array['anon', 'authenticated'] loop
    foreach p in array array['select', 'insert', 'update', 'delete'] loop
      if has_table_privilege(r, 'public.kept_bans', p) then
        raise exception 'FAIL (R10222009): % may % public.kept_bans', r, p;
      end if;
    end loop;
  end loop;
  if not (select relrowsecurity from pg_class where oid = 'public.kept_bans'::regclass) then
    raise exception 'FAIL (R10222009): row-level security is off';
  end if;
  foreach readable in array array['abcdefghijklmnopqrstuvwx27', 'max@example.test'] loop
    begin
      insert into public.kept_bans (mark, ban, until) values (readable, 'b', now());
      raise exception 'FAIL (R10222009): % was kept as it is', readable;
    exception when check_violation then null;
    end;
  end loop;
  raise notice 'OK (R10222009): server-only, and fingerprints alone';
end $$;
rollback;
