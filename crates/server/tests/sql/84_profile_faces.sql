-- §14.2, migration 0142 (R10039001, #10039): an account has picked no picture and no frame until it does, and no
-- client role can read the columns or write them.
\set ON_ERROR_STOP on

\echo '### R10039001: the profile picture and frame are unpicked by default and server-only ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('b1003900-0000-4000-8000-000000000001', 'face@example.test', now());
do $$
declare
  r text;
  c text;
begin
  if not exists (select 1 from public.profiles
                  where id = 'b1003900-0000-4000-8000-000000000001' and picture is null and frame is null) then
    raise exception 'FAIL (R10039001): a new account has a picture or a frame picked';
  end if;
  foreach r in array array['anon', 'authenticated'] loop
    foreach c in array array['picture', 'frame'] loop
      if has_column_privilege(r, 'public.profiles', c, 'select')
         or has_column_privilege(r, 'public.profiles', c, 'update') then
        raise exception 'FAIL (R10039001): % can reach profiles.%', r, c;
      end if;
    end loop;
  end loop;
  raise notice 'OK (R10039001): unpicked by default, and neither client role reads or writes them';
end $$;
rollback;
