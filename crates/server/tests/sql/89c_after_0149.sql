-- What migration 0149 keeps of 89b_before_0149.sql's rows (R10423002, R10423003, R10423004). It clears them and
-- turns new accounts on again, as every later file expects.
\set ON_ERROR_STOP on
do $$
begin
  if (app.setting('new_accounts_enabled') #>> '{}') is distinct from 'false' then
    raise exception 'FAIL (0149): the pause in force was not carried over: new_accounts_enabled is %',
      coalesce(app.setting('new_accounts_enabled') #>> '{}', '(missing)');
  end if;
  if exists (select 1 from app.settings where key = 'redemption_enabled') then
    raise exception 'FAIL (0149): app.settings still holds redemption_enabled';
  end if;
  if (select string_agg(ip_hash, ', ') from public.account_activations) is distinct from 'ip-0149-ok' then
    raise exception 'FAIL (0149): account_activations holds [%], expected the attempt that worked alone',
      (select string_agg(ip_hash, ', ') from public.account_activations);
  end if;
  if to_regclass('public.invite_codes') is not null or to_regclass('public.code_attempts') is not null then
    raise exception 'FAIL (0149): a table of the invite codes is still there';
  end if;
  if exists (select 1 from pg_proc p join pg_namespace n on n.oid = p.pronamespace
              where n.nspname = 'app' and p.proname = 'redeem_invite_code') then
    raise exception 'FAIL (0149): app.redeem_invite_code is still there';
  end if;
  raise notice 'OK (0149): the pause and the activation are carried over, the codes are gone';
end $$;
delete from public.account_activations where ip_hash = 'ip-0149-ok';
update app.settings set value = 'true'::jsonb where key = 'new_accounts_enabled';
