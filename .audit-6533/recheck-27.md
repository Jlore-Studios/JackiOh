# State 27 (a spend's idempotency key): re-check

## NEW CHECKED-AT:

**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `1cc6d52e40` (#5950, R5817000) has `buyPack` send `{ pack, count }` (`count` defaulting to one) and `buy_pack_once` buy `count` packs in one keyed spend; the key hashes the whole body, so another count is another press at the client (IK8) and the same key with another count is refused 422 at the server (IK10), and the shop's wallet fold moved from `Shop.tsx`'s `buy` to its `handleBought`, behind `PackDetail.tsx`'s `confirm` (IK19's text, below); `4966bb871b` (#6410) and `ca01e48ee1` (#6229) change other reads of `api.ts`, and `31973a03d6` (#5869) only shortens `retention.rs`'s header comment: they move no row. (`git log cfc78bd12f.. --` the other `*_once` spends' files, `economy/cosmetic_packs.rs`, `news.rs`, `tokens.rs` and `api/codes.rs`, prints nothing more.)

## ROW EDITS:

IK19, its Expected column:

old: `**Mismatch named, needs a ruling**: the replay's `jlore` is the wallet after the first try, and the shop (`Shop.tsx`'s `buy`) sets it as the wallet now, so it shows a stale balance until the wallet is read again`

new: `**Mismatch named, needs a ruling**: the replay's `jlore` is the wallet after the first try, and the shop (`Shop.tsx`'s `handleBought`, behind `PackDetail.tsx`'s `confirm`, since #5950; `buyPack`'s kept wallet read with it) sets it as the wallet now, so it shows a stale balance until the wallet is read again`

(The behaviour is unchanged: `handleBought` does `setWallet({ jlore: bought.jlore })`, and `buyPack` still `rememberRead`s `keptPaths.wallet` from the answer; only the function the row names is gone.)

No other row, Files, Fields or What-moves-it text moves.

## CITATION SCAN:

All 7 vitest citations (IK1, IK3 to IK8) found verbatim in `apps/web/src/net/api.test.ts`; all 9 Rust citations (IK9, IK10, IK12, IK13, IK16 to IK18) found as `fn` in the named files (`crates/server/tests/api/packs.rs`, `crates/server/tests/api/codes.rs` with its module `r2124000_idempotency_key`, `crates/server/tests/store/contract.rs`).

## TESTS RUN:

None needed: no row's behaviour moved and no test was added.
