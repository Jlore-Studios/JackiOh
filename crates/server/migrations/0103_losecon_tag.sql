-- ============================================================================
-- Migration 0103: the Losecon tag (SPEC §5, issue #5382)
-- ============================================================================
-- Serves SPEC.md §5 (tags) and issue #5382 (R5382000), which adds the Losecon
-- tag, Wincon's mirror, to the three cards that lose their controller the
-- game: Stinkyscape #4.4 Last Word, Stinkyscape+ T-alnilam Alnilam and
-- Felinors vs Humans #82 The Last Meow. The same issue gives the Golem tag
-- (0102's) to the earlier sets' Golem tokens, which needs no new check.
--
-- Why this exists: 0102's `cards_tags_check` does not admit Losecon, and
-- `seed-catalog` copies every catalog entry of a set that ships into
-- public.cards in one transaction, so the three cards would fail the whole
-- catalog and the release would never boot. This file puts the same check
-- back with Losecon added and nothing else changed, exactly as 0102 did. The
-- tag list stays in the same order as the engine's `Tag` union
-- (crates/engine/src/wire/catalog_types.rs), where Losecon follows Golem,
-- before Token.
--
-- Nothing reads the tags at runtime: the API serves catalog.json itself, and
-- public.cards only gives the collection's foreign keys and L6 something to
-- point at (0002's comment on the table). No existing row is rewritten. Every
-- row 0102 admitted, this check admits too.
--
-- Apply order: 0002 (`public.cards`) -> ... -> 0101 -> 0102 -> 0103 (this
-- file). Safe to re-apply: drop-constraint-if-exists-then-add, as 0102 does.
-- ============================================================================

alter table public.cards drop constraint if exists cards_tags_check;
alter table public.cards add constraint cards_tags_check check (
  -- SPEC §5: the tags a card may carry. BUILD M4-T1 named the first seven and
  -- Token, R278 added Jlockeed, patch v0.2.0 Book, Pancake and AI, the v0.2.x
  -- mechanics patch Plague, patch v0.2.Y Catalyst, Prime and Acclaimed, the
  -- Meditative set Wincon, the Meditative+ set Potion, #1837 Terminus, Quest,
  -- Otherworldly, Other-Origins and Jelly Bean, the Stinkyscape set Drone
  -- Core, Weapon, War Doctrine and Swarm, #2511 Legacy, #2521 Resource and
  -- Faction, #3038 Starship, #3535 Mindustrial, Mineral, Automa-α,
  -- Automa-β, Automa-γ, Automa-δ, Automa-Ω, Automa-ζ and Paperclip,
  -- #4577 Hallucination, Overclock, Batch, Recursion, Jailbreak, Firewall,
  -- Scraper, Singularity and Commander, #5235 Plagiarized, Roblox-Tool
  -- and Golem, and #5382 Losecon.
  tags <@ array[
    'Human', 'Felinor', 'KY', 'CN', 'Fruit', 'Call to Chaos', 'Quickdraw', 'Jlockeed', 'Book', 'Pancake', 'AI', 'Plague', 'Catalyst', 'Prime', 'Acclaimed', 'Wincon', 'Potion', 'Terminus', 'Quest', 'Otherworldly', 'Other-Origins', 'Jelly Bean', 'Drone Core', 'Weapon', 'War Doctrine', 'Swarm', 'Legacy', 'Resource', 'Faction', 'Starship', 'Mindustrial', 'Mineral', 'Automa-α', 'Automa-β', 'Automa-γ', 'Automa-δ', 'Automa-Ω', 'Automa-ζ', 'Paperclip', 'Hallucination', 'Overclock', 'Batch', 'Recursion', 'Jailbreak', 'Firewall', 'Scraper', 'Singularity', 'Commander', 'Plagiarized', 'Roblox-Tool', 'Golem', 'Losecon', 'Token'
  ]::text[]
);

comment on constraint cards_tags_check on public.cards is
  $$SPEC §5, R278, patch v0.2.0 (B2.4), the v0.2.x mechanics patch, patch
  v0.2.Y, the Meditative set (R1411), the Meditative+ set (R1178000), #1837
  (R1837000), the Stinkyscape set (R1857000), #2511 (R2511000), #2521, #3038
  (R3038000), #3535 (R3535002), #4577 (R4577001), #5235 (R5235002) and #5382
  (R5382000): every
  tag is one of Human, Felinor, KY, CN, Fruit, 'Call to Chaos', Quickdraw,
  Jlockeed, Book, Pancake, AI, Plague, Catalyst, Prime, Acclaimed, Wincon,
  Potion, Terminus, Quest, Otherworldly, Other-Origins, 'Jelly Bean',
  'Drone Core', Weapon, 'War Doctrine', Swarm, Legacy, Resource, Faction,
  Starship, Mindustrial, Mineral, Automa-α, Automa-β, Automa-γ, Automa-δ, Automa-Ω,
  Automa-ζ, Paperclip, Hallucination, Overclock, Batch, Recursion, Jailbreak,
  Firewall, Scraper, Singularity, Commander, Plagiarized, Roblox-Tool, Golem,
  Losecon, Token. First defined in 0002; 0010 re-added it with Jlockeed, 0015 with
  Book, Pancake and AI, 0020 with Plague, 0026 with Catalyst, Prime and
  Acclaimed, 0030 with Wincon, 0043 with Potion, 0058 with Terminus, Quest,
  Otherworldly, Other-Origins and Jelly Bean, 0065 with Drone Core, Weapon,
  War Doctrine and Swarm, 0069 with Legacy, 0070 with Resource and Faction,
  0083 with Starship, 0088 with Mindustrial, Mineral, Automa-α, Automa-β,
  Automa-γ, Automa-δ, Automa-Ω, Automa-ζ and Paperclip, 0099 with
  Hallucination, Overclock, Batch, Recursion, Jailbreak, Firewall, Scraper,
  Singularity and Commander, 0102 with Plagiarized, Roblox-Tool and Golem,
  0103 with Losecon.$$;

-- ----------------------------------------------------------------------------
-- Grants: nothing changes. public.cards keeps 0002's grants and policies.
-- ============================================================================
