-- R10042001, R10042002 (issue #10042): the ledgers' reason for a cosmetic bought by name in the Shop, alone or in a
-- hero bundle (SPEC §14.6, §14.11): one jlore_grants row for what it cost and one cosmetic_grants row for each
-- cosmetic it granted, their ref the cosmetic's or the bundle's id. A bought cosmetic pack keeps 'pack_purchase'.
-- Both checks are closed lists, restated whole from 0077 (Jlore) and 0074 (cosmetics) with 'shop' added. Safe to
-- re-apply.

alter table public.jlore_grants drop constraint if exists jlore_grants_reason_check;
alter table public.jlore_grants add constraint jlore_grants_reason_check check (
  reason in ('game', 'quest', 'track', 'pack_purchase', 'dev', 'launch', 'news', 'shop'));

alter table public.cosmetic_grants drop constraint if exists cosmetic_grants_reason_check;
alter table public.cosmetic_grants add constraint cosmetic_grants_reason_check check (
  reason in ('game', 'quest', 'track', 'pack_purchase', 'pack_open', 'token_bar', 'token_redeem',
             'chase_shard', 'dev', 'launch', 'jlorious', 'shop'));
