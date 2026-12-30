-- SPEC §14.11, migration 0144 (R10042001, R10042002, #10042): both ledgers take 'shop', keep every reason they took
-- before it, and still refuse one nobody named.
\set ON_ERROR_STOP on

\echo '### R10042001: the Jlore and cosmetic ledgers take shop and keep their older reasons ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('b1004200-0000-4000-8000-000000000001', 'shop@example.test', now());
do $$
declare
  r text;
  jlore text[] := array['game', 'quest', 'track', 'pack_purchase', 'dev', 'launch', 'news', 'shop'];
  cosmetics text[] := array['game', 'quest', 'track', 'pack_purchase', 'pack_open', 'token_bar', 'token_redeem',
                            'chase_shard', 'dev', 'launch', 'jlorious', 'shop'];
begin
  foreach r in array jlore loop
    insert into public.jlore_grants (profile_id, delta, reason, dev)
    values ('b1004200-0000-4000-8000-000000000001', 1, r, r = 'dev');
  end loop;
  foreach r in array cosmetics loop
    insert into public.cosmetic_grants (profile_id, card_id, cosmetic_id, delta, reason, dev)
    values ('b1004200-0000-4000-8000-000000000001', null, 'card-back-jlorious', 1, r, r = 'dev');
  end loop;
  begin
    insert into public.jlore_grants (profile_id, delta, reason)
    values ('b1004200-0000-4000-8000-000000000001', 1, 'gift');
    raise exception 'FAIL (R10042001): jlore_grants took a reason nobody named';
  exception when check_violation then null;
  end;
  begin
    insert into public.cosmetic_grants (profile_id, card_id, cosmetic_id, delta, reason)
    values ('b1004200-0000-4000-8000-000000000001', null, 'card-back-jlorious', 1, 'gift');
    raise exception 'FAIL (R10042001): cosmetic_grants took a reason nobody named';
  exception when check_violation then null;
  end;
  raise notice 'OK (R10042001): both ledgers take shop beside every older reason';
end $$;
rollback;
