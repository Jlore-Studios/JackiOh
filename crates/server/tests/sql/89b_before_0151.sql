-- What a database holds before migration 0151 (#10423): an unused invite code and a used one, an attempt that worked, one that
-- failed, and the operator's pause in force. 89c_after_0151.sql checks what is left. Not rolled back: 89c clears it.
\set ON_ERROR_STOP on
insert into public.invite_codes (code_hash, label, max_uses) values ('hash-0151', 'unused', 5);
insert into public.invite_codes (code_hash, label, max_uses, uses) values ('hash-0151-used', 'used', 5, 1);
insert into public.code_attempts (ip_hash, succeeded) values ('ip-0151-ok', true), ('ip-0151-failed', false);
update app.settings set value = 'false'::jsonb where key = 'redemption_enabled';
do $$
begin
  if (app.setting('redemption_enabled') #>> '{}') is distinct from 'false' then
    raise exception 'FAIL (0151): there was no pause to carry over';
  end if;
end $$;
