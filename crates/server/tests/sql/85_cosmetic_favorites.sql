-- §9.5, migration 0144 (R10043000, #10043): an account has no favorites until it marks one, they are an object, a
-- settings merge leaves them, and no client role can write them.
\set ON_ERROR_STOP on

\echo '### R10043000: the favorites are none by default, an object, kept by a settings merge and server-written ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('b1004300-0000-4000-8000-000000000001', 'favorites@example.test', now());
update public.profiles set status = 'active' where id = 'b1004300-0000-4000-8000-000000000001';
do $$
declare
  p1 constant uuid := 'b1004300-0000-4000-8000-000000000001';
  held jsonb;
  refused_by text;
  r text;
  p text;
begin
  perform app.merge_player_settings(p1, '{"audio": {"at": 1, "values": {}}}', now(), 8, 4096);
  select favorites into held from public.player_settings where profile_id = p1;
  if held <> '{}'::jsonb then
    raise exception 'FAIL (R10043000): a new settings row has the favorites %', held;
  end if;

  update public.player_settings set favorites = '{"table": ["table-felt"]}' where profile_id = p1;
  perform app.merge_player_settings(p1, '{"audio": {"at": 2, "values": {}}}', now(), 8, 4096);
  select favorites into held from public.player_settings where profile_id = p1;
  if held <> '{"table": ["table-felt"]}'::jsonb then
    raise exception 'FAIL (R10043000): a settings merge left the favorites %', held;
  end if;

  begin
    update public.player_settings set favorites = '[]' where profile_id = p1;
  exception when check_violation then
    get stacked diagnostics refused_by = constraint_name;
  end;
  if refused_by is distinct from 'player_settings_favorites_object_check' then
    raise exception 'FAIL (R10043000): a list was refused by "%"', refused_by;
  end if;

  foreach r in array array['anon', 'authenticated'] loop
    foreach p in array array['insert', 'update'] loop
      if has_column_privilege(r, 'public.player_settings', 'favorites', p) then
        raise exception 'FAIL (R10043000): % may % player_settings.favorites', r, p;
      end if;
    end loop;
  end loop;
  raise notice 'OK (R10043000): none by default, an object, kept by a merge and written by the server alone';
end $$;
rollback;
