//! R767000: the shipped catalog versions this build carries, all but its own, so a replay folds under
//! the version it was played on: definitions rebuilt from `build.rs`'s `history.json` (the snapshot's
//! entries as they differ from `catalog.json`'s), scripts kept in `KEPT_SCRIPTS`, win-rate tables
//! (R1266000, R1329000) and card lists (R2173000). Each is built on first ask and kept for the process,
//! a catalog static rule 4 allows. R3538000, R3538002: the same history answers a card's past (`PAST`,
//! `record_at`, R3882000, `past_scripts`), walked from `PAST_FROM`, the oldest version the browser
//! carries, so the browser and the server read one past.

use std::sync::{Arc, LazyLock, OnceLock};

use indexmap::{IndexMap, IndexSet};
use jackioh_engine::catalog::IdHash;
use jackioh_engine::config::{
    EARLIER_CARD_COST_CAP, EARLIER_MAX_MANA, EARLIER_STARSHIP_LAUNCH_COST, WIN_RATE_RECORD_MIN_GAMES,
};
use jackioh_engine::effects::{
    SummonFittingArgs, cards_in_card_scope, discover_number, replace_hand_with_random, set_cost_mod,
    set_number, summon_fitting,
};
use jackioh_engine::market_auras::{destroyed_a_unit, destroyer_as_it_is_now};
use jackioh_engine::prelude::{
    CardInstance, CardScope, CardType, CardZone, ConditionHook, EffectContext, GameEvent, GameEventType,
    GameState, GrantKeywordArgs, Keyword, Row, ScopeSide, Script, SetCostModArgs, Tag, TargetDecl,
    TargetSpec, TriggerWhen, Zone, ZoneSlot, active_units_of, adjacent, aura_hook, card_at, condition_hook,
    current_stats, first_entry_zone, grant_keyword, hook, identity_of, in_units_row_or_standing, is_simple,
    is_starship_piece, json, json_as, numbers_on, opponent_of, param, price_paid, row_size, slot_of, tags_of,
    target_check,
};
use jackioh_engine::wire::{CardFace, HELD_SINGLE_PLAYER_SETS};
use jackioh_engine::zones::BOTH_ROWS;
use jackioh_engine::{
    CardDef, CardDefs, CardLists, CardScripts, FaceKind, ShippedCatalog, WinRateTable, fill_params,
};
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::scripts::classic::{
    c001_curse_of_the_forgotten_classic, c004_palantir, c006_cloaked_toe_cracker, c008_pickle,
    c009_income_tax, c013_boots_on_the_ground, c014_shadowstep, c020_the_power_to_punish, c023_devils_pact,
    c024_book_of_knowledge, c027_pestilent_slime, c028_second_wind, c032_felinor_feelings, c035_prep,
    c037_last_hurrah, c039_outbreak, c040_mc_tech, c047_recurring_felinor, c052_final_gambit, c057_echo,
    c062_living_bomb, c064_malzahars_recycler, c070_book_of_plague, c074_corpse_plantation,
    c088_siphon_squad, c090_in_too_deep,
};
use crate::scripts::classic_plus::{
    c007_the_house, c011_anime_armor, c016_conjure_rush_token, c019_1_top_loser, c019_2_jungle_loser,
    c019_3_mid_loser, c019_5_bot_loser, c023_dropshipping, c026_tommy_tempo, c029_portal_to_the_past,
    c030_felinor_fuser, c033_ivory_tower, c037_wardrum, c040_appropriations, c042_kys_test, c043_ai_slop,
    c047_joggs_box, c048_jlockeeds_lobbyist, c049_jay_fungus, c051_jlockeeds_j15_fighter,
    c053_book_of_tokens, c062_kys_papaya, c068_organic_produce, c071_book_of_buff, c073_1_classic_golem,
    c078_claudes_datacenter,
};
use crate::scripts::core::{
    c002_speciesist, c004_gary_the_gambler, c021_hinder, c023_reoccurring_dream, c029_giga_glowy_jelly_bean,
    c032_prem_panther, c033_unstable_clone_machine, c042_eugenics, c043_big_felinor,
    c049_snom_bunny_mind_control, c050_k_pop_fanatic, c051_1_kys_empty_notebook, c052_silly_silas,
    c054_straaza, c059_unbiased_immigration, c060_bear_honeypot, c065_1_spikey_pillow, c065_masochism_mask,
    c069_call_to_arms, c070_spiteful_stab, c073_anti_oneshot_armor, c074_adaptive_ui, c075_infinite_reserves,
    c079_twinspell, c080_zao_gao, c081_radiant_saintess, c083_transmogulate, c084_going_long,
    c085_unlicensed_experimentation, c089_corpse_eater, c098_heroic_power,
};
use crate::scripts::infinite_assault::c224_rollback_point;
use crate::scripts::meditative::{
    c001_disruptive_disruptor, c005_death_by_1000_cuts, c006_me_no_likey, c007_introspection,
    c009_joint_filing, c010_double_counting, c017_true_craft_a_card, c018_expedition12, c019_1_temporal_rift,
    c019_expedition123, c021_api_key_fishing, c030_fickle_e_kitten, c032_spiritually_zhongguo,
    c033_first_day_of_xuexiao, c037_cn_in_a_bottle, c038_h1b_printer, c040_feng_shui, c044_cn_jade_well,
    c045_knowledge_breaker, c047_taotie, c048_tranquility, c049_1_yilegpt_unleashed, c049_3_ai_girlfriend,
    c049_yilegpt_tamed, c050_cn_tech, c051_devin_bot, c053_prestige, c054_money_machine, c056_house_party,
    c060_eschews, c063_skull_of_jnari, c065_keymaster_keenus, c074_montana_giant, c078_occidentless_mandate,
    c080_aluneth, c081_deadmans_hand, c083_medina_enforcer, c085_playtester, c087_tatches_the_totem,
    c090_spell_basket, c093_1_growing_felinor_sr, c093_2_growing_felinor_sr_sr,
    c093_3_growing_felinor_super_senior, c093_growing_felinor, c094_shrinking_felinor, c095_1_cn_golem,
    c095_call_to_chaos_meditative_edition, c097_2_wishing_well, c097_8_prison, c099_paranoia,
    c102_catboy_maid_ssr,
};
use crate::scripts::meditative_plus::{
    c001_5_star_chart, c001_bobs_plan, c002_na_tech, c003_wondrous_wand, c009_magic_amplifier,
    c012_living_armor_potion, c019_grubby_gloves, c022_mountaintop_garden, c023_enormous_elderberry,
};
use crate::scripts::stinkyscape::{
    c004_olivian_expanse, c007_the_greatest_heist, c009_ticketed, c010_1_inner_fire, c010_2_divine_spirit,
    c010_3_power_word_shield, c011_2_arcane_missiles, c013_asphyxiants_cloud, c016_rod_of_ages,
    c018_1_melchior, c018_3_casper, c018_imitated_instrumentality, c023_warp_disruptor,
    c024_warp_disruptor_ii, c025_kys_tricknology, c026_zolarketh, c033_drone_core_vii, c034_drone_core_viii,
    c035_drone_core_ix, c036_drone_core_x, c042_core_researcher, c045_drone_commander,
    c046_circadian_halfcycler, c049_spacemine, c050_beam_v3, c051_repeater_v3, c052_cannon_v3, c053_flak_v3,
    c054_beam_v4, c055_repeater_v4, c056_cannon_v4, c057_flak_v4, c058_beam_v5, c059_repeater_v5,
    c060_cannon_v5, c061_flak_v5, c070_zzoth, c074_paragon_x, c080_galaxy, c083_halo, c086_prototype_x2,
    c087_siva_1, c094_tmack_trav, c096_ocean_tsunami, c109_xxfreshjack, c110_ikwzki, c111_shockwave447,
    c112_job_application, c115_scornboi, c116_megabase, c119_unsecure_system, c129_jlockeeds_missile_pod,
    c134_felinor_containment_chamber, c135_1_sack, c135_sacked, c137_firststrike_capability,
    c140_rush_token_launcher, c143_book_launcher, c148_alteran_reach, c149_wildar, c153_stimmycheck,
    c154_dice_of_doom, c158_stratos_swarm, c163_swear_loyalities, c165_the_trade_union, c168_drone_hanger,
    c169_tiny_asteroid, c170_medium_asteroid, c171_large_asteroid, c172_huge_asteroid,
    c173_abandoned_spice_tower, c176_preemptive_strike, t_drone_corvette, t_drone_interceptor, t_narcor,
    t_red_narcor, t_reknite,
};
use crate::scripts::stinkyscape_plus::{
    c004_profe_yates, c007_churnwalker, c009_drone_assembler_v4, c010_drone_assembler_v5, c017_smoothie,
    c018_large_smoothie, c021_jlockeed_shredder_12, c024_forced_propagation, c025_snom_bunny, c037_scorch,
    c039_mindustrial_cross_over, c041_mend_projector, c045_surge_alloy, c046_phase_fabric, c047_plastanium,
    c049_metaglass, c050_graphite, c056_impact_reactor, c059_mass_driver, c061_1_shawarma_law,
    c062_overdrive_projector, c063_overdrive_dome, c064_surge_wall, c065_thorium_wall, c066_plastanium_wall,
    c067_phase_wall, c076_ayys_lmao, c077_black_hole, c079_a_glimpse_into_the_endless_sea,
    c080_the_last_voyage, c082_endless_expedition, c090_meltdown, c093_recessive_replicators,
    c097_selective_enrollment, c101_a_wee_whelp, c102_cosmic_bard, c104_tireless_cultivation, c119_eclipse,
    c120_crawler, c121_1_toxopid_leg, c121_toxopid, c131_tetrative_reconstructor,
    c132_great_paperclip_theory_ii, c145_fire_beam_v5, c150_scorching_rounds, c151_volcanic_rounds,
    c155_the_far_vagabond, c158_quick_chaos, c159_raven, c166_mindustrial_revolution,
};
use crate::scripts::training_grounds::{
    c012_fortify, c015_in_a_hurry, c027_hopeful_jelly_bean, c031_level_up, c035_corpse_recycler,
    c036_training_dummy, c038_tutorial_master, c039_call_to_chaos_training_grounds_edition,
    c040_goetzmann_game_design, c045_jlockeeds_weapons,
    c050_glowy_jelly_bean as c050_legacy_glowy_jelly_bean,
    c052_snom_bunny_mind_control as c052_legacy_snom_bunny_mind_control,
    c056_corpse_eater as c056_legacy_corpse_eater,
};
use crate::{CATALOG, REGISTRY, catalog_json};

/// R767000, R388: the scripts kept for shipped versions, `(ID, key, script)`: a patch changing what a
/// script does keeps the one it replaces here (`docs/ADDING_CARDS.md` §3), covering its key's version
/// back to the card's previous row. A card patch before them kept none, and a game it alters is refused
/// by its final hash. Rows with no comment keep R987, R1143, R1045000, R1149000, R1149001, R1279000,
/// R844, R831003, R406, R1748003, R1828000, R1828001, R1828002, R1828003, R1103, R1851003, R2396000,
/// R2657000 (`never_defense_kept`), R2657001, R2657002, R2657004, R3778000, R3935000 and R4382001.
/// R4779000: a key is a version or a `FRAGMENT_KEY` (`resolve_kept_key`), resolved once in
/// `HISTORY.kept_at`.
pub static KEPT_SCRIPTS: &[KeptScript] = &[
    (c074_adaptive_ui::ID, "v0.1.0d", c074_adaptive_ui::script_v0_1_0d),
    (
        c097_2_wishing_well::ID,
        "v0.3.1",
        c097_2_wishing_well::script_v0_3_7b,
    ),
    (c097_8_prison::ID, "v0.3.1", c097_8_prison::script_v0_3_7b),
    (
        c074_montana_giant::ID,
        "v0.3.1",
        c074_montana_giant::script_v0_3_7b,
    ),
    (
        c050_k_pop_fanatic::ID,
        "v0.3.1",
        c050_k_pop_fanatic::script_v0_3_7b,
    ),
    (
        c049_snom_bunny_mind_control::ID,
        "v0.3.1",
        c049_snom_bunny_mind_control::script_v0_3_7b,
    ),
    (c088_siphon_squad::ID, "v0.3.1", c088_siphon_squad::script_v0_3_7b),
    (
        c017_true_craft_a_card::ID,
        "v0.3.1",
        c017_true_craft_a_card::script_v0_3_7b,
    ),
    (
        c037_cn_in_a_bottle::ID,
        "v0.3.1",
        c037_cn_in_a_bottle::script_v0_3_7b,
    ),
    (
        c040_appropriations::ID,
        "v0.3.1",
        c040_appropriations::script_v0_3_7b,
    ),
    (
        c064_malzahars_recycler::ID,
        "v0.3.1",
        c064_malzahars_recycler::script_v0_3_7b,
    ),
    (c033_ivory_tower::ID, "v0.3.1", c033_ivory_tower::script_v0_3_7b),
    (
        c054_money_machine::ID,
        "v0.3.1",
        c054_money_machine::script_v0_3_7b,
    ),
    (c080_aluneth::ID, "v0.3.1", c080_aluneth::script_v0_3_7b),
    (c008_pickle::ID, "v0.4.0b", c008_pickle::script_v0_3_16),
    (c009_income_tax::ID, "v0.4.0b", c009_income_tax::script_v0_3_16),
    (c090_in_too_deep::ID, "v0.4.0b", c090_in_too_deep::script_v0_3_16),
    (
        c049_yilegpt_tamed::ID,
        "v0.4.0f",
        c049_yilegpt_tamed::script_v0_4_0f,
    ),
    (
        c029_giga_glowy_jelly_bean::ID,
        "v0.4.0f",
        c029_giga_glowy_jelly_bean::script_v0_4_0f,
    ),
    (
        c018_expedition12::ID,
        "v0.4.0f",
        c018_expedition12::script_v0_4_0f,
    ),
    (
        c019_expedition123::ID,
        "v0.4.0f",
        c019_expedition123::script_v0_4_0f,
    ),
    (c001_bobs_plan::ID, "v0.4.0f", c001_bobs_plan::script_v0_4_0f),
    (c062_kys_papaya::ID, "v0.4.0f", c062_kys_papaya::script_v0_4_0f),
    (c007_the_house::ID, "v0.4.0f", c007_the_house::script_v0_4_0f),
    (
        c032_felinor_feelings::ID,
        "v0.4.0f",
        c032_felinor_feelings::script_v0_4_0f,
    ),
    (
        c052_final_gambit::ID,
        "v0.4.0f",
        c052_final_gambit::script_v0_4_0f,
    ),
    (c054_straaza::ID, "v0.4.0f", c054_straaza::script_v0_4_0f),
    (
        c030_fickle_e_kitten::ID,
        "v0.4.0f",
        c030_fickle_e_kitten::script_v0_4_0f,
    ),
    (
        c037_cn_in_a_bottle::ID,
        "v0.4.0f",
        c037_cn_in_a_bottle::script_v0_4_0f,
    ),
    (
        c040_appropriations::ID,
        "v0.4.0f",
        c040_appropriations::script_v0_4_0f,
    ),
    (c090_in_too_deep::ID, "v0.4.0f", c090_in_too_deep::script_v0_4_0f),
    (c021_hinder::ID, "v0.4.4b", c021_hinder::script_v0_4_4b),
    (
        c023_reoccurring_dream::ID,
        "v0.4.4b",
        c023_reoccurring_dream::script_v0_4_4b,
    ),
    (c042_eugenics::ID, "v0.4.4b", c042_eugenics::script_v0_4_4b),
    (
        c069_call_to_arms::ID,
        "v0.4.4b",
        c069_call_to_arms::script_v0_4_4b,
    ),
    (c080_zao_gao::ID, "v0.4.4b", c080_zao_gao::script_v0_4_4b),
    (c039_outbreak::ID, "v0.4.4b", c039_outbreak::script_v0_4_4b),
    (
        c078_claudes_datacenter::ID,
        "v0.4.4b",
        c078_claudes_datacenter::script_v0_4_4b,
    ),
    (
        c037_cn_in_a_bottle::ID,
        "v0.4.4b",
        c037_cn_in_a_bottle::script_v0_4_4b,
    ),
    (c038_h1b_printer::ID, "v0.4.4b", c038_h1b_printer::script_v0_4_4b),
    (
        c003_wondrous_wand::ID,
        "v0.4.4b",
        c003_wondrous_wand::script_v0_4_4b,
    ),
    (
        c019_grubby_gloves::ID,
        "v0.4.4b",
        c019_grubby_gloves::script_v0_4_4b,
    ),
    (
        c021_api_key_fishing::ID,
        "v0.4.9",
        c021_api_key_fishing::script_v0_4_9,
    ),
    (c043_ai_slop::ID, "v0.4.9", c043_ai_slop::script_v0_4_9),
    (
        c051_1_kys_empty_notebook::ID,
        "v0.4.9",
        c051_1_kys_empty_notebook::script_v0_4_9,
    ),
    (
        c094_shrinking_felinor::ID,
        "v0.4.9",
        c094_shrinking_felinor::script_v0_4_9,
    ),
    (c053_prestige::ID, "v0.4.11", c053_prestige::script_v0_4_11),
    (c014_shadowstep::ID, "v0.4.12b", c014_shadowstep::script_v0_4_12b),
    (
        c075_infinite_reserves::ID,
        "v0.4.12c",
        c075_infinite_reserves::script_v0_4_12c,
    ),
    // #2179 (R1161, R920, R580, R2179003).
    (c048_tranquility::ID, "v0.5.2", c048_tranquility::script_v0_5_2),
    (
        c045_knowledge_breaker::ID,
        "v0.5.2",
        c045_knowledge_breaker::script_v0_5_2,
    ),
    (
        c030_felinor_fuser::ID,
        "v0.5.2",
        c030_felinor_fuser::script_v0_5_2,
    ),
    // #9157 (R9157001): fused into the first card, not together. Through v0.9.5k it declared no `costLimit`,
    // which the same script reads with its fallback.
    (
        c030_felinor_fuser::ID,
        "v0.9.5k",
        c030_felinor_fuser::script_before_9157,
    ),
    (
        c030_felinor_fuser::ID,
        "fragment:a-fused-card-stays-itself-and-cards-fused-together-become-a",
        c030_felinor_fuser::script_before_9157,
    ),
    (
        crate::scripts::felinors_vs_humans::c150_merge_conflict::ID,
        "fragment:a-fused-card-stays-itself-and-cards-fused-together-become-a",
        crate::scripts::felinors_vs_humans::c150_merge_conflict::script_before_9157,
    ),
    (
        c083_transmogulate::ID,
        "v0.5.2",
        c083_transmogulate::script_v0_5_2,
    ),
    (c023_devils_pact::ID, "v0.5.2", c023_devils_pact::script_v0_5_2),
    (c085_playtester::ID, "v0.5.2", c085_playtester::script_v0_5_2),
    (
        c102_catboy_maid_ssr::ID,
        "v0.5.2",
        c102_catboy_maid_ssr::script_v0_5_2,
    ),
    (
        c009_magic_amplifier::ID,
        "v0.5.2",
        c009_magic_amplifier::script_v0_5_2,
    ),
    (c035_prep::ID, "v0.5.2", c035_prep::script_v0_5_2),
    (c011_anime_armor::ID, "v0.5.2", c011_anime_armor::script_v0_5_2),
    (c023_dropshipping::ID, "v0.5.2", c023_dropshipping::script_v0_5_2),
    (
        c020_the_power_to_punish::ID,
        "v0.5.2",
        c020_the_power_to_punish::script_v0_5_2,
    ),
    // #8148 (R8148000).
    (
        c020_the_power_to_punish::ID,
        "fragment:the-power-to-punish-s-radiant-doom-takes-only-the-units",
        c020_the_power_to_punish::script_before_8148,
    ),
    // #8486 (R8486000): through v0.9.0b the Last Hero declared no `tokens`.
    (
        crate::scripts::vainglorious::c096_1_the_last_hero::ID,
        "v0.9.0b",
        crate::scripts::vainglorious::c096_1_the_last_hero::script_v0_9_0b,
    ),
    (
        crate::scripts::vainglorious::c096_1_the_last_hero::ID,
        "fragment:a-radiant-the-last-hero-summons-and-adds-the-plain-cards-its",
        crate::scripts::vainglorious::c096_1_the_last_hero::script_before_8486,
    ),
    (
        crate::scripts::vainglorious::c056_healing_flask::ID,
        "fragment:healing-flask-s-book-of-heal-is-aimed-by-dragging-its",
        healing_flask_before_8684,
    ),
    // #8513 (R8513000); through v0.9.0b three declared fewer numbers, read printed there (`param_or`).
    (
        crate::scripts::vainglorious::c038_miho::ID,
        "v0.9.0b",
        miho_before_8513,
    ),
    (
        crate::scripts::vainglorious::c106_lyra::ID,
        "v0.9.0b",
        crate::scripts::vainglorious::c106_lyra::script_before_8513,
    ),
    (
        crate::scripts::vainglorious::c177_malene::ID,
        "v0.9.0b",
        crate::scripts::vainglorious::c177_malene::script_before_8513,
    ),
    (
        crate::scripts::vainglorious::c038_miho::ID,
        "fragment:a-met-mighty-condition-always-plays-mighty-and-a-mighty",
        miho_before_8513,
    ),
    (
        crate::scripts::vainglorious::c038_miho::ID,
        "fragment:miho-counts-a-failed-chance-roll-as-unlucky",
        miho_before_8907,
    ),
    (
        crate::scripts::vainglorious::c069_yates::ID,
        "fragment:a-met-mighty-condition-always-plays-mighty-and-a-mighty",
        crate::scripts::vainglorious::c069_yates::script_before_8513,
    ),
    (
        crate::scripts::vainglorious::c096_1_the_last_hero::ID,
        "fragment:a-met-mighty-condition-always-plays-mighty-and-a-mighty",
        crate::scripts::vainglorious::c096_1_the_last_hero::script_before_8513,
    ),
    (
        crate::scripts::vainglorious::c106_lyra::ID,
        "fragment:a-met-mighty-condition-always-plays-mighty-and-a-mighty",
        crate::scripts::vainglorious::c106_lyra::script_before_8513,
    ),
    (
        crate::scripts::vainglorious::c177_malene::ID,
        "fragment:a-met-mighty-condition-always-plays-mighty-and-a-mighty",
        crate::scripts::vainglorious::c177_malene::script_before_8513,
    ),
    (
        crate::scripts::vainglorious::c193_call_to_chaos_glorious_edition::ID,
        "fragment:a-met-mighty-condition-always-plays-mighty-and-a-mighty",
        crate::scripts::vainglorious::c193_call_to_chaos_glorious_edition::script_before_8513,
    ),
    // #9119 (R7782009).
    (
        crate::scripts::vainglorious::c193_call_to_chaos_glorious_edition::ID,
        "fragment:call-to-chaos-glorious-edition-s-quest-runs-its-cry",
        crate::scripts::vainglorious::c193_call_to_chaos_glorious_edition::script_before_9119,
    ),
    // #7370 (R7370001).
    (
        c074_corpse_plantation::ID,
        "fragment:corpse-plantation-is-disarmed-only-by-the-play-it-allowed",
        c074_corpse_plantation::script_before_7370,
    ),
    (
        c032_spiritually_zhongguo::ID,
        "v0.5.2",
        c032_spiritually_zhongguo::script_v0_5_2,
    ),
    (
        c081_radiant_saintess::ID,
        "v0.5.2",
        c081_radiant_saintess::script_v0_5_2,
    ),
    (c071_book_of_buff::ID, "v0.5.2", c071_book_of_buff::script_v0_5_2),
    (
        c078_claudes_datacenter::ID,
        "v0.5.2",
        c078_claudes_datacenter::script_v0_5_2,
    ),
    (c042_kys_test::ID, "v0.5.2", c042_kys_test::script_v0_5_2),
    (
        c049_3_ai_girlfriend::ID,
        "v0.5.7",
        c049_3_ai_girlfriend::script_v0_5_7,
    ),
    (c032_prem_panther::ID, "v0.5.7", c032_prem_panther::script_v0_5_11),
    (
        c013_boots_on_the_ground::ID,
        "v0.5.7",
        c013_boots_on_the_ground::script_v0_5_11,
    ),
    (c095_1_cn_golem::ID, "v0.5.7", c095_1_cn_golem::script_v0_5_11),
    (
        c027_pestilent_slime::ID,
        "v0.5.7",
        c027_pestilent_slime::script_v0_5_11,
    ),
    (c084_going_long::ID, "v0.5.7", c084_going_long::script_v0_5_11),
    (c080_aluneth::ID, "v0.5.7", c080_aluneth::script_v0_5_11),
    (c001_bobs_plan::ID, "v0.5.7", c001_bobs_plan::script_v0_5_11),
    (
        c001_bobs_plan::ID,
        "fragment:bob-s-plan-discovers-a-wincon-and-every-wincon-card-gets-a",
        c001_bobs_plan::script_kept_5720,
    ),
    (c026_zolarketh::ID, "v0.5.7", c026_zolarketh::script_v0_5_11),
    (c050_beam_v3::ID, "v0.5.7", c050_beam_v3::script_v0_5_11),
    (c051_repeater_v3::ID, "v0.5.7", c051_repeater_v3::script_v0_5_11),
    (c052_cannon_v3::ID, "v0.5.7", c052_cannon_v3::script_v0_5_11),
    (c053_flak_v3::ID, "v0.5.8b", c053_flak_v3::script_v0_5_11),
    (c054_beam_v4::ID, "v0.5.7", c054_beam_v4::script_v0_5_11),
    (c055_repeater_v4::ID, "v0.5.7", c055_repeater_v4::script_v0_5_11),
    (c056_cannon_v4::ID, "v0.5.7", c056_cannon_v4::script_v0_5_11),
    (c057_flak_v4::ID, "v0.5.8b", c057_flak_v4::script_v0_5_11),
    (c058_beam_v5::ID, "v0.5.7", c058_beam_v5::script_v0_5_11),
    (c059_repeater_v5::ID, "v0.5.7", c059_repeater_v5::script_v0_5_11),
    (c060_cannon_v5::ID, "v0.5.7", c060_cannon_v5::script_v0_5_11),
    (c061_flak_v5::ID, "v0.5.8b", c061_flak_v5::script_v0_5_11),
    (c074_paragon_x::ID, "v0.5.7", c074_paragon_x::script_v0_5_11),
    (c094_tmack_trav::ID, "v0.5.7", c094_tmack_trav::script_v0_5_11),
    (
        c163_swear_loyalities::ID,
        "v0.5.7",
        c163_swear_loyalities::script_v0_5_11,
    ),
    (t_narcor::ID, "v0.5.7", t_narcor::script_v0_5_11),
    (t_red_narcor::ID, "v0.5.7", t_red_narcor::script_v0_5_11),
    (
        c024_book_of_knowledge::ID,
        "v0.5.9f",
        c024_book_of_knowledge::script_v0_5_9f,
    ),
    (c035_prep::ID, "v0.5.9f", c035_prep::script_v0_5_9f),
    (
        c047_recurring_felinor::ID,
        "v0.5.9f",
        c047_recurring_felinor::script_v0_5_9f,
    ),
    (c019_1_top_loser::ID, "v0.5.9f", c019_1_top_loser::script_v0_5_9f),
    (
        c048_jlockeeds_lobbyist::ID,
        "v0.5.9f",
        c048_jlockeeds_lobbyist::script_v0_5_9f,
    ),
    (
        c051_jlockeeds_j15_fighter::ID,
        "v0.5.9f",
        c051_jlockeeds_j15_fighter::script_v0_5_9f,
    ),
    (
        c053_book_of_tokens::ID,
        "v0.5.9f",
        c053_book_of_tokens::script_v0_5_9f,
    ),
    (
        c073_1_classic_golem::ID,
        "v0.5.9f",
        c073_1_classic_golem::script_v0_5_9f,
    ),
    (
        c029_giga_glowy_jelly_bean::ID,
        "v0.5.9f",
        c029_giga_glowy_jelly_bean::script_v0_5_9f,
    ),
    (
        c065_1_spikey_pillow::ID,
        "v0.5.9f",
        c065_1_spikey_pillow::script_v0_5_9f,
    ),
    (
        c073_anti_oneshot_armor::ID,
        "v0.5.9f",
        c073_anti_oneshot_armor::script_v0_5_9f,
    ),
    (
        c032_spiritually_zhongguo::ID,
        "v0.5.9f",
        c032_spiritually_zhongguo::script_v0_5_9f,
    ),
    (
        c049_1_yilegpt_unleashed::ID,
        "v0.5.9f",
        c049_1_yilegpt_unleashed::script_v0_5_9f,
    ),
    (
        c090_spell_basket::ID,
        "v0.5.9f",
        c090_spell_basket::script_v0_5_9f,
    ),
    (
        c093_1_growing_felinor_sr::ID,
        "v0.5.9f",
        c093_1_growing_felinor_sr::script_v0_5_9f,
    ),
    (
        c093_2_growing_felinor_sr_sr::ID,
        "v0.5.9f",
        c093_2_growing_felinor_sr_sr::script_v0_5_9f,
    ),
    (
        c093_3_growing_felinor_super_senior::ID,
        "v0.5.9f",
        c093_3_growing_felinor_super_senior::script_v0_5_9f,
    ),
    (
        c093_growing_felinor::ID,
        "v0.5.9f",
        c093_growing_felinor::script_v0_5_9f,
    ),
    (c026_zolarketh::ID, "v0.5.9f", c026_zolarketh::script_v0_5_9f),
    (
        c034_drone_core_viii::ID,
        "v0.5.9f",
        c034_drone_core_viii::script_v0_5_9f,
    ),
    (
        c035_drone_core_ix::ID,
        "v0.5.9f",
        c035_drone_core_ix::script_v0_5_9f,
    ),
    (
        c036_drone_core_x::ID,
        "v0.5.9f",
        c036_drone_core_x::script_v0_5_9f,
    ),
    (c053_flak_v3::ID, "v0.5.9f", c053_flak_v3::script_v0_5_9f),
    (c057_flak_v4::ID, "v0.5.9f", c057_flak_v4::script_v0_5_9f),
    (c061_flak_v5::ID, "v0.5.9f", c061_flak_v5::script_v0_5_9f),
    (
        c086_prototype_x2::ID,
        "v0.5.9f",
        c086_prototype_x2::script_v0_5_9f,
    ),
    (c116_megabase::ID, "v0.5.9f", c116_megabase::script_v0_5_9f),
    (
        c143_book_launcher::ID,
        "v0.5.9f",
        c143_book_launcher::script_v0_5_9f,
    ),
    (c149_wildar::ID, "v0.5.9f", c149_wildar::script_v0_5_9f),
    (
        c169_tiny_asteroid::ID,
        "v0.5.9f",
        c169_tiny_asteroid::script_v0_5_9f,
    ),
    (
        c170_medium_asteroid::ID,
        "v0.5.9f",
        c170_medium_asteroid::script_v0_5_9f,
    ),
    (
        c171_large_asteroid::ID,
        "v0.5.9f",
        c171_large_asteroid::script_v0_5_9f,
    ),
    (
        c172_huge_asteroid::ID,
        "v0.5.9f",
        c172_huge_asteroid::script_v0_5_9f,
    ),
    (
        c173_abandoned_spice_tower::ID,
        "v0.5.9f",
        c173_abandoned_spice_tower::script_v0_5_9f,
    ),
    (
        c036_training_dummy::ID,
        "v0.5.9f",
        c036_training_dummy::script_v0_5_9f,
    ),
    (c115_scornboi::ID, "v0.5.11r", c115_scornboi::script_v0_5_11o),
    (
        c140_rush_token_launcher::ID,
        "v0.5.11r",
        c140_rush_token_launcher::script_v0_5_11o,
    ),
    (
        c013_asphyxiants_cloud::ID,
        "v0.5.11r",
        c013_asphyxiants_cloud::script_v0_5_11o,
    ),
    (
        c016_rod_of_ages::ID,
        "v0.5.11r",
        c016_rod_of_ages::script_v0_5_11o,
    ),
    (c026_zolarketh::ID, "v0.5.11r", c026_zolarketh::script_v0_5_11o),
    (
        c129_jlockeeds_missile_pod::ID,
        "v0.5.11r",
        c129_jlockeeds_missile_pod::script_v0_5_11o,
    ),
    (
        c168_drone_hanger::ID,
        "v0.5.11r",
        c168_drone_hanger::script_v0_5_11o,
    ),
    (
        c090_in_too_deep::ID,
        "v0.5.11r",
        c090_in_too_deep::script_v0_5_11o,
    ),
    (c079_twinspell::ID, "v0.5.11r", c079_twinspell::script_v0_5_11o),
    (c057_echo::ID, "v0.5.11r", c057_echo::script_v0_5_11o),
    (
        c005_death_by_1000_cuts::ID,
        "v0.5.11r",
        c005_death_by_1000_cuts::script_v0_5_11o,
    ),
    (
        c045_drone_commander::ID,
        "v0.5.11r",
        c045_drone_commander::script_v0_5_11o,
    ),
    (
        c033_drone_core_vii::ID,
        "v0.5.11r",
        c033_drone_core_vii::script_v0_5_11o,
    ),
    (c018_1_melchior::ID, "v0.5.11r", c018_1_melchior::script_v0_5_11o),
    (c004_palantir::ID, "v0.5.11r", c004_palantir::script_v0_5_11o),
    (
        c062_living_bomb::ID,
        "v0.5.11r",
        c062_living_bomb::script_v0_5_11o,
    ),
    (
        c070_book_of_plague::ID,
        "v0.5.11r",
        c070_book_of_plague::script_v0_5_11o,
    ),
    (
        c043_big_felinor::ID,
        "v0.5.11r",
        c043_big_felinor::script_v0_5_11o,
    ),
    (
        c049_snom_bunny_mind_control::ID,
        "v0.5.11r",
        c049_snom_bunny_mind_control::script_v0_5_11o,
    ),
    (
        c059_unbiased_immigration::ID,
        "v0.5.11r",
        c059_unbiased_immigration::script_v0_5_11o,
    ),
    (
        c065_masochism_mask::ID,
        "v0.5.11r",
        c065_masochism_mask::script_v0_5_11o,
    ),
    (
        c089_corpse_eater::ID,
        "v0.5.11r",
        c089_corpse_eater::script_v0_5_11o,
    ),
    (
        c038_tutorial_master::ID,
        "v0.5.11r",
        c038_tutorial_master::script_v0_5_11o,
    ),
    (
        c045_jlockeeds_weapons::ID,
        "v0.5.11r",
        c045_jlockeeds_weapons::script_v0_5_11o,
    ),
    (
        c153_stimmycheck::ID,
        "v0.5.11r",
        c153_stimmycheck::script_v0_5_11o,
    ),
    (
        c052_legacy_snom_bunny_mind_control::ID,
        "v0.5.11r",
        c052_legacy_snom_bunny_mind_control::script_v0_5_11o,
    ),
    (
        c037_last_hurrah::ID,
        "v0.5.11r",
        c037_last_hurrah::script_v0_5_11o,
    ),
    (
        c009_joint_filing::ID,
        "v0.5.11r",
        c009_joint_filing::script_v0_5_11o,
    ),
    (
        c098_heroic_power::ID,
        "v0.5.11r",
        c098_heroic_power::script_v0_5_11o,
    ),
    (
        c040_appropriations::ID,
        "v0.5.11r",
        c040_appropriations::script_v0_5_11o,
    ),
    (c040_feng_shui::ID, "v0.5.11r", c040_feng_shui::script_v0_5_11o),
    (
        c063_skull_of_jnari::ID,
        "v0.5.11r",
        c063_skull_of_jnari::script_v0_5_11o,
    ),
    (
        c054_money_machine::ID,
        "v0.5.11r",
        c054_money_machine::script_v0_5_11o,
    ),
    (
        c022_mountaintop_garden::ID,
        "v0.5.11r",
        c022_mountaintop_garden::script_v0_5_11o,
    ),
    (
        c081_deadmans_hand::ID,
        "v0.5.11r",
        c081_deadmans_hand::script_v0_5_11o,
    ),
    (
        c007_introspection::ID,
        "v0.5.11r",
        c007_introspection::script_v0_5_11o,
    ),
    (c047_joggs_box::ID, "v0.5.11r", c047_joggs_box::script_v0_5_11o),
    (
        c032_spiritually_zhongguo::ID,
        "v0.5.11r",
        c032_spiritually_zhongguo::script_v0_5_11o,
    ),
    (
        c016_conjure_rush_token::ID,
        "v0.5.11r",
        c016_conjure_rush_token::script_v0_5_11o,
    ),
    (c047_taotie::ID, "v0.5.11r", c047_taotie::script_v0_5_11o),
    (
        c065_keymaster_keenus::ID,
        "v0.6.0c",
        c065_keymaster_keenus::script_v0_6_0c,
    ),
    (
        c111_shockwave447::ID,
        "v0.6.0c",
        c111_shockwave447::script_v0_6_0c,
    ),
    (
        t_drone_interceptor::ID,
        "v0.6.0c",
        t_drone_interceptor::script_v0_6_0c,
    ),
    (t_drone_corvette::ID, "v0.6.0c", t_drone_corvette::script_v0_6_0c),
    (
        c109_xxfreshjack::ID,
        "v0.5.12ap",
        c109_xxfreshjack::script_v0_5_13g,
    ),
    // #3551's S01 (R3551000, R3551001, R3551002, R3551003, R3551004).
    (
        c098_heroic_power::ID,
        "v0.5.12ap",
        c098_heroic_power::script_v0_5_13g,
    ),
    (
        c054_money_machine::ID,
        "v0.5.12ap",
        c054_money_machine::script_v0_5_13g,
    ),
    (c049_jay_fungus::ID, "v0.5.12ap", c049_jay_fungus::script_v0_5_13g),
    (c042_eugenics::ID, "v0.5.12ap", c042_eugenics::script_v0_5_13g),
    (
        c051_jlockeeds_j15_fighter::ID,
        "v0.5.12ap",
        c051_jlockeeds_j15_fighter::script_v0_5_13g,
    ),
    (c094_tmack_trav::ID, "v0.5.12ap", c094_tmack_trav::script_v0_5_13g),
    (
        c073_1_classic_golem::ID,
        "v0.5.12ap",
        c073_1_classic_golem::script_v0_5_13g,
    ),
    // #3802: Jungle Loser's roll.
    (
        c019_2_jungle_loser::ID,
        "v0.6.1b",
        c019_2_jungle_loser::script_v0_6_1b,
    ),
    // R3806000.
    (c099_paranoia::ID, "v0.6.0g", c099_paranoia::script_v0_6_0g),
    // #3837 (R3837000, R3837003, R3837005).
    (c052_silly_silas::ID, "v0.6.2c", c052_silly_silas::script_v0_6_2c),
    (
        c029_portal_to_the_past::ID,
        "v0.6.2c",
        c029_portal_to_the_past::script_v0_6_2c,
    ),
    (
        c044_cn_jade_well::ID,
        "v0.6.2c",
        c044_cn_jade_well::script_v0_6_2c,
    ),
    (
        c087_tatches_the_totem::ID,
        "v0.6.2c",
        c087_tatches_the_totem::script_v0_6_2c,
    ),
    (
        c035_corpse_recycler::ID,
        "v0.6.2c",
        c035_corpse_recycler::script_v0_6_2c,
    ),
    (
        c096_ocean_tsunami::ID,
        "v0.6.2c",
        c096_ocean_tsunami::script_v0_6_2c,
    ),
    // #3800 (R3800003, S+ #104).
    (c037_wardrum::ID, "v0.6.3", c037_wardrum::script_v0_6_3),
    (
        c104_tireless_cultivation::ID,
        "v0.6.3",
        c104_tireless_cultivation::script_v0_6_3,
    ),
    // #3800 (R3800004).
    (
        c023_warp_disruptor::ID,
        "v0.6.3",
        c023_warp_disruptor::script_v0_6_3,
    ),
    (
        c024_warp_disruptor_ii::ID,
        "v0.6.3",
        c024_warp_disruptor_ii::script_v0_6_3,
    ),
    // #3869 (R3869000, R3869005).
    (
        c004_olivian_expanse::ID,
        "v0.6.3b",
        c004_olivian_expanse::script_v0_6_3b,
    ),
    (
        c154_dice_of_doom::ID,
        "v0.6.3b",
        c154_dice_of_doom::script_v0_6_3b,
    ),
    (c050_cn_tech::ID, "v0.6.3b", c050_cn_tech::script_v0_6_3b),
    (c002_na_tech::ID, "v0.6.3b", c002_na_tech::script_v0_6_3b),
    // #3835 (R1440).
    (c019_3_mid_loser::ID, "v0.6.4", c019_3_mid_loser::script_v0_6_4),
    // #3951 (R3951000, R3951001, R3951002).
    (
        c052_legacy_snom_bunny_mind_control::ID,
        "v0.6.4c",
        c052_legacy_snom_bunny_mind_control::script_v0_6_4c,
    ),
    (
        c082_endless_expedition::ID,
        "v0.6.4c",
        c082_endless_expedition::script_v0_6_4c,
    ),
    (c037_scorch::ID, "v0.6.4c", c037_scorch::script_v0_6_4c),
    (c031_level_up::ID, "v0.6.4c", c031_level_up::script_v0_6_4c),
    (
        c019_1_temporal_rift::ID,
        "v0.6.4c",
        c019_1_temporal_rift::script_v0_6_4c,
    ),
    (
        c112_job_application::ID,
        "v0.6.4c",
        c112_job_application::script_v0_6_4c,
    ),
    (
        c068_organic_produce::ID,
        "v0.6.4c",
        c068_organic_produce::script_v0_6_4c,
    ),
    (
        c087_tatches_the_totem::ID,
        "v0.6.4c",
        c087_tatches_the_totem::script_v0_6_4c,
    ),
    (
        c033_unstable_clone_machine::ID,
        "v0.6.4c",
        c033_unstable_clone_machine::script_v0_6_4c,
    ),
    (
        c046_phase_fabric::ID,
        "v0.6.4c",
        c046_phase_fabric::script_v0_6_4c,
    ),
    (
        c079_a_glimpse_into_the_endless_sea::ID,
        "v0.6.4c",
        c079_a_glimpse_into_the_endless_sea::script_v0_6_4c,
    ),
    (c028_second_wind::ID, "v0.6.4c", c028_second_wind::script_v0_6_4c),
    (
        c046_circadian_halfcycler::ID,
        "v0.6.4c",
        circadian_halfcycler_v0_6_4c,
    ),
    (
        c080_the_last_voyage::ID,
        "v0.6.4c",
        c080_the_last_voyage::script_v0_6_4c,
    ),
    (
        c155_the_far_vagabond::ID,
        "v0.6.4c",
        c155_the_far_vagabond::script_v0_6_4c,
    ),
    (c064_surge_wall::ID, "v0.6.5c", c064_surge_wall::script_v0_6_5c),
    (
        c065_thorium_wall::ID,
        "v0.6.5c",
        c065_thorium_wall::script_v0_6_5c,
    ),
    (
        c066_plastanium_wall::ID,
        "v0.6.5c",
        c066_plastanium_wall::script_v0_6_5c,
    ),
    (c067_phase_wall::ID, "v0.6.5c", c067_phase_wall::script_v0_6_5c),
    // #3996 group A (R3996000, R3996001, R3996002).
    (c004_profe_yates::ID, "v0.6.5b", c004_profe_yates::script_v0_6_5b),
    (
        c009_drone_assembler_v4::ID,
        "v0.6.5b",
        c009_drone_assembler_v4::script_v0_6_5b,
    ),
    (
        c010_drone_assembler_v5::ID,
        "v0.6.5b",
        c010_drone_assembler_v5::script_v0_6_5b,
    ),
    (
        c145_fire_beam_v5::ID,
        "v0.6.5b",
        c145_fire_beam_v5::script_v0_6_5b,
    ),
    (c047_taotie::ID, "v0.6.5b", c047_taotie::script_v0_6_5b),
    // #3996 group B (R3996100, R3996101).
    (c056_house_party::ID, "v0.6.5b", c056_house_party::script_v0_6_5b),
    (c015_in_a_hurry::ID, "v0.6.5b", c015_in_a_hurry::script_v0_6_5b),
    (
        c082_endless_expedition::ID,
        "v0.6.5b",
        c082_endless_expedition::script_v0_6_5b,
    ),
    // Feng Shui's v0.5.11s still declared the `luck` its script no longer read (R3140000), so the v0.6.5b
    // row covers only versions declaring no number.
    (c040_feng_shui::ID, "v0.5.11s", c040_feng_shui::script_v0_6_5b),
    (c040_feng_shui::ID, "v0.6.5b", c040_feng_shui::script_v0_6_5b),
    (
        c042_core_researcher::ID,
        "v0.6.5b",
        c042_core_researcher::script_v0_6_5b,
    ),
    (
        c052_legacy_snom_bunny_mind_control::ID,
        "v0.6.5b",
        c052_legacy_snom_bunny_mind_control::script_v0_6_5b,
    ),
    (
        c078_occidentless_mandate::ID,
        "v0.6.5b",
        c078_occidentless_mandate::script_v0_6_5b,
    ),
    // #3996 group C (R3996200, R3996201, R3996202).
    (c026_tommy_tempo::ID, "v0.6.5b", c026_tommy_tempo::script_v0_6_5b),
    (
        c021_jlockeed_shredder_12::ID,
        "v0.6.5b",
        c021_jlockeed_shredder_12::script_v0_6_5b,
    ),
    (c026_zolarketh::ID, "v0.6.5b", c026_zolarketh::script_v0_6_5b),
    (
        c045_jlockeeds_weapons::ID,
        "v0.6.5b",
        c045_jlockeeds_weapons::script_v0_6_5b,
    ),
    (
        c033_first_day_of_xuexiao::ID,
        "v0.6.5b",
        c033_first_day_of_xuexiao::script_v0_6_5b,
    ),
    (
        c046_phase_fabric::ID,
        "v0.6.5b",
        c046_phase_fabric::script_v0_6_5b,
    ),
    (
        c040_appropriations::ID,
        "v0.6.5b",
        c040_appropriations::script_v0_6_5b,
    ),
    // #4079 (R4079000).
    (
        c119_unsecure_system::ID,
        "v0.6.6d",
        c119_unsecure_system::script_v0_6_6d,
    ),
    (
        c010_2_divine_spirit::ID,
        "v0.6.6d",
        c010_2_divine_spirit::script_v0_6_6d,
    ),
    // #4154 lead (R4154001, the Tribute and Burn numbers).
    (
        c121_1_toxopid_leg::ID,
        "v0.6.6h",
        c121_1_toxopid_leg::script_v0_6_6h,
    ),
    (c119_eclipse::ID, "v0.6.6h", c119_eclipse::script_v0_6_6h),
    (
        c081_radiant_saintess::ID,
        "v0.6.6h",
        c081_radiant_saintess::script_v0_6_6h,
    ),
    (c109_xxfreshjack::ID, "v0.6.6h", c109_xxfreshjack::script_v0_6_6h),
    (
        c096_ocean_tsunami::ID,
        "v0.6.6h",
        c096_ocean_tsunami::script_v0_6_6h,
    ),
    (
        c018_imitated_instrumentality::ID,
        "v0.6.6h",
        c018_imitated_instrumentality::script_v0_6_6h,
    ),
    (
        c007_introspection::ID,
        "v0.6.6h",
        c007_introspection::script_v0_6_6h,
    ),
    // #4154 group A (R4154100 to R4154105).
    (c059_repeater_v5::ID, "v0.6.6h", c059_repeater_v5::script_v0_6_6h),
    (
        c097_selective_enrollment::ID,
        "v0.6.6h",
        c097_selective_enrollment::script_v0_6_6h,
    ),
    (
        c021_jlockeed_shredder_12::ID,
        "v0.6.6h",
        c021_jlockeed_shredder_12::script_v0_6_6h,
    ),
    (c047_taotie::ID, "v0.6.6h", c047_taotie::script_v0_6_6h),
    (c004_profe_yates::ID, "v0.6.6h", c004_profe_yates::script_v0_6_6h),
    (
        c080_the_last_voyage::ID,
        "v0.6.6h",
        c080_the_last_voyage::script_v0_6_6h,
    ),
    (
        c082_endless_expedition::ID,
        "v0.6.6h",
        c082_endless_expedition::script_v0_6_6h,
    ),
    (c002_na_tech::ID, "v0.6.6h", c002_na_tech::script_v0_6_6h),
    // v0.5.9f and before declared no `weapons`: the same script, kept apart.
    (c083_halo::ID, "v0.5.9f", c083_halo::script_v0_5_9f),
    (c083_halo::ID, "v0.6.6h", c083_halo::script_v0_6_6h),
    (
        c078_occidentless_mandate::ID,
        "v0.6.6h",
        c078_occidentless_mandate::script_v0_6_6h,
    ),
    (
        c040_appropriations::ID,
        "v0.6.6h",
        c040_appropriations::script_v0_6_6h,
    ),
    // #4154 group B (R4154200 to R4154213).
    (
        c079_a_glimpse_into_the_endless_sea::ID,
        "v0.6.6h",
        c079_a_glimpse_into_the_endless_sea::script_v0_6_6h,
    ),
    (c037_last_hurrah::ID, "v0.6.6h", c037_last_hurrah::script_v0_6_6h),
    // v0.5.11s, before v0.5.12's counted discard, still discarded the whole hand.
    (
        c037_last_hurrah::ID,
        "v0.5.11s",
        c037_last_hurrah::script_v0_5_11o,
    ),
    (
        c001_disruptive_disruptor::ID,
        "v0.6.6h",
        c001_disruptive_disruptor::script_v0_6_6h,
    ),
    (
        c148_alteran_reach::ID,
        "v0.6.6h",
        c148_alteran_reach::script_v0_6_6h,
    ),
    (
        c112_job_application::ID,
        "v0.6.6h",
        c112_job_application::script_v0_6_6h,
    ),
    (
        c165_the_trade_union::ID,
        "v0.6.6h",
        c165_the_trade_union::script_v0_6_6h,
    ),
    (
        c019_expedition123::ID,
        "v0.6.6h",
        c019_expedition123::script_v0_6_6h,
    ),
    (c070_zzoth::ID, "v0.6.6h", c070_zzoth::script_v0_6_6h),
    (
        c040_goetzmann_game_design::ID,
        "v0.6.6h",
        c040_goetzmann_game_design::script_v0_6_6h,
    ),
    (
        c010_double_counting::ID,
        "v0.6.6h",
        c010_double_counting::script_v0_6_6h,
    ),
    (
        c044_cn_jade_well::ID,
        "v0.6.6h",
        c044_cn_jade_well::script_v0_6_6h,
    ),
    (
        c070_spiteful_stab::ID,
        "v0.6.6h",
        c070_spiteful_stab::script_v0_6_6h,
    ),
    // #4154 group C (R4154300, R4154301, R4154302, R4154304, R4154305).
    (c121_toxopid::ID, "v0.6.6h", c121_toxopid::script_v0_6_6h),
    (c120_crawler::ID, "v0.6.6h", c120_crawler::script_v0_6_6h),
    (
        c061_1_shawarma_law::ID,
        "v0.6.6h",
        c061_1_shawarma_law::script_v0_6_6h,
    ),
    (
        c039_call_to_chaos_training_grounds_edition::ID,
        "v0.6.6h",
        c039_call_to_chaos_training_grounds_edition::script_v0_6_6h,
    ),
    (
        c095_call_to_chaos_meditative_edition::ID,
        "v0.6.6h",
        c095_call_to_chaos_meditative_edition::script_v0_6_6h,
    ),
    // #4238 (R4238000).
    (
        c001_curse_of_the_forgotten_classic::ID,
        "v0.6.7e",
        c001_curse_of_the_forgotten_classic::script_v0_6_7e,
    ),
    // #4285 Stinkyscape+ Balance Changes IV (R4285001 to R4285005).
    (
        c129_jlockeeds_missile_pod::ID,
        "v0.6.7k",
        c129_jlockeeds_missile_pod::script_v0_6_7k,
    ),
    (c083_halo::ID, "v0.6.7k", c083_halo::script_v0_6_7k),
    (c149_wildar::ID, "v0.6.7k", c149_wildar::script_v0_6_7k),
    (c004_profe_yates::ID, "v0.6.7k", c004_profe_yates::script_v0_6_7k),
    (
        c087_tatches_the_totem::ID,
        "v0.6.7k",
        c087_tatches_the_totem::script_v0_6_7k,
    ),
    (
        c039_mindustrial_cross_over::ID,
        "v0.6.7k",
        c039_mindustrial_cross_over::script_v0_6_7k,
    ),
    (
        c095_call_to_chaos_meditative_edition::ID,
        "v0.6.7k",
        c095_call_to_chaos_meditative_edition::script_v0_6_7k,
    ),
    // #4327 (R4327002).
    (c076_ayys_lmao::ID, "v0.6.8b", c076_ayys_lmao::script_v0_6_8b),
    // #4353 (R4353020, R4353021, R4353022, R4353024, R4353025), keyed at v0.6.8d, the newest shipped as it
    // merged.
    (c059_repeater_v5::ID, "v0.6.8d", c059_repeater_v5::script_v0_6_8b),
    (c052_silly_silas::ID, "v0.6.8d", c052_silly_silas::script_v0_6_8b),
    (c002_speciesist::ID, "v0.6.8d", c002_speciesist::script_v0_6_8b),
    (
        c083_medina_enforcer::ID,
        "v0.6.8d",
        c083_medina_enforcer::script_v0_6_8b,
    ),
    (
        c079_a_glimpse_into_the_endless_sea::ID,
        "v0.6.8d",
        c079_a_glimpse_into_the_endless_sea::script_v0_6_8b,
    ),
    (
        c166_mindustrial_revolution::ID,
        "v0.6.8d",
        c166_mindustrial_revolution::script_v0_6_8b,
    ),
    (
        c041_mend_projector::ID,
        "v0.6.8b",
        c041_mend_projector::script_v0_6_8b,
    ),
    // #4350 (R4350000), keyed at v0.6.9, the newest shipped as it merged.
    (
        c023_enormous_elderberry::ID,
        "v0.6.9",
        c023_enormous_elderberry::script_v0_6_8d,
    ),
    // #4331 (R4331000, R4331001).
    (c090_in_too_deep::ID, "v0.6.9c", c090_in_too_deep::script_v0_6_9c),
    (
        c007_the_greatest_heist::ID,
        "v0.6.9c",
        c007_the_greatest_heist::script_v0_6_9c,
    ),
    // #4395 (R4395000).
    (c014_shadowstep::ID, "v0.6.9g", c014_shadowstep::script_v0_6_9g),
    // #4396 (R4396000).
    (c049_spacemine::ID, "v0.6.9e", c049_spacemine::script_v0_6_9e),
    (
        c134_felinor_containment_chamber::ID,
        "v0.6.9e",
        c134_felinor_containment_chamber::script_v0_6_9e,
    ),
    // #4423 (R4423000).
    (
        c089_corpse_eater::ID,
        "v0.6.9i",
        c089_corpse_eater::script_v0_6_9i,
    ),
    (
        c056_legacy_corpse_eater::ID,
        "v0.6.9i",
        c056_legacy_corpse_eater::script_v0_6_9i,
    ),
    (
        c035_corpse_recycler::ID,
        "v0.6.9i",
        c035_corpse_recycler::script_v0_6_9i,
    ),
    (
        c093_recessive_replicators::ID,
        "v0.6.9i",
        c093_recessive_replicators::script_v0_6_9i,
    ),
    (c060_eschews::ID, "v0.6.9i", c060_eschews::script_v0_6_9i),
    (
        c007_the_greatest_heist::ID,
        "v0.6.9i",
        c007_the_greatest_heist::script_v0_6_9i,
    ),
    (c014_shadowstep::ID, "v0.6.9i", c014_shadowstep::script_v0_6_9i),
    // v0.6.9j to v0.6.9l shipped after #4423's base and ran the same scripts, so v0.6.9l keeps them too
    // (`covering_at` takes the nearest row at or after a version).
    (
        c089_corpse_eater::ID,
        "v0.6.9l",
        c089_corpse_eater::script_v0_6_9i,
    ),
    (
        c056_legacy_corpse_eater::ID,
        "v0.6.9l",
        c056_legacy_corpse_eater::script_v0_6_9i,
    ),
    (
        c035_corpse_recycler::ID,
        "v0.6.9l",
        c035_corpse_recycler::script_v0_6_9i,
    ),
    (
        c093_recessive_replicators::ID,
        "v0.6.9l",
        c093_recessive_replicators::script_v0_6_9i,
    ),
    (c060_eschews::ID, "v0.6.9l", c060_eschews::script_v0_6_9i),
    (
        c007_the_greatest_heist::ID,
        "v0.6.9l",
        c007_the_greatest_heist::script_v0_6_9i,
    ),
    (c014_shadowstep::ID, "v0.6.9l", c014_shadowstep::script_v0_6_9i),
    // #4424 (R4424000); Arcane Missiles' first pool is #4469's row.
    (
        c011_2_arcane_missiles::ID,
        "v0.6.9l",
        c011_2_arcane_missiles::script_v0_6_9l,
    ),
    // v0.6.9m ran v0.6.9l's scripts, so these rows are keyed there, covering v0.6.9l.
    (
        c011_2_arcane_missiles::ID,
        "v0.6.9m",
        c011_2_arcane_missiles::script_v0_6_9l,
    ),
    (
        c083_transmogulate::ID,
        "v0.6.9m",
        c083_transmogulate::script_v0_6_9l,
    ),
    (
        c085_unlicensed_experimentation::ID,
        "v0.6.9m",
        c085_unlicensed_experimentation::script_v0_6_9l,
    ),
    // #4469 (R3554003), kept under v0.6.9k, which shipped before #4489 merged.
    (c040_mc_tech::ID, "v0.6.9k", c040_mc_tech::script_v0_6_9j),
    (
        c011_2_arcane_missiles::ID,
        "v0.6.9k",
        c011_2_arcane_missiles::script_v0_6_9j,
    ),
    (c025_snom_bunny::ID, "v0.6.9k", c025_snom_bunny::script_v0_6_9j),
    (c018_3_casper::ID, "v0.6.9k", c018_3_casper::script_v0_6_9j),
    (c087_siva_1::ID, "v0.6.9k", c087_siva_1::script_v0_6_9j),
    // #4440 (R4440003, R4440004): Profe Yates's exile, its Prime's text since.
    (c004_profe_yates::ID, "v0.6.9n", c004_profe_yates::script_v0_6_9n),
    // #4440 (R4440050 to R4440055).
    (c109_xxfreshjack::ID, "v0.6.9n", c109_xxfreshjack::script_v0_6_9n),
    (c159_raven::ID, "v0.6.9n", c159_raven::script_v0_6_9n),
    (c077_black_hole::ID, "v0.6.9n", c077_black_hole::script_v0_6_9n),
    (c026_zolarketh::ID, "v0.6.9n", c026_zolarketh::script_v0_6_9n),
    (
        c158_stratos_swarm::ID,
        "v0.6.9n",
        c158_stratos_swarm::script_v0_6_9n,
    ),
    (c080_galaxy::ID, "v0.6.9n", c080_galaxy::script_v0_6_9n),
    (c037_last_hurrah::ID, "v0.6.9n", c037_last_hurrah::script_v0_6_9n),
    (c028_second_wind::ID, "v0.6.9n", c028_second_wind::script_v0_6_9n),
    (
        c080_the_last_voyage::ID,
        "v0.6.9n",
        c080_the_last_voyage::script_v0_6_9n,
    ),
    (c026_tommy_tempo::ID, "v0.6.9n", c026_tommy_tempo::script_v0_6_9n),
    (
        c010_double_counting::ID,
        "v0.6.9n",
        c010_double_counting::script_v0_6_9n,
    ),
    (
        c009_joint_filing::ID,
        "v0.6.9n",
        c009_joint_filing::script_v0_6_9n,
    ),
    // #4440's second part.
    (
        c131_tetrative_reconstructor::ID,
        "v0.6.11c",
        c131_tetrative_reconstructor::script_v0_6_11c,
    ),
    (
        c006_cloaked_toe_cracker::ID,
        "v0.6.11c",
        c006_cloaked_toe_cracker::script_v0_6_11c,
    ),
    // #4440's last part (R4440006).
    (c017_smoothie::ID, "v0.6.11d", c017_smoothie::script_v0_6_11d),
    (
        c018_large_smoothie::ID,
        "v0.6.11d",
        c018_large_smoothie::script_v0_6_11d,
    ),
    // #4666 (R4666000).
    (
        c040_appropriations::ID,
        "v0.6.12b",
        c040_appropriations::script_v0_6_12b,
    ),
    // #4665 Stinkyscape+ Balance Changes VII (R4665001, R4665002, R4665003, R4665004, R4665006).
    // v0.6.8c and v0.6.8d declared no `health` yet: they ran v0.6.8b's script.
    (
        c041_mend_projector::ID,
        "v0.6.8d",
        c041_mend_projector::script_v0_6_8b,
    ),
    (
        c041_mend_projector::ID,
        "v0.6.12c",
        c041_mend_projector::script_v0_6_12c,
    ),
    (
        c062_overdrive_projector::ID,
        "v0.6.12c",
        c062_overdrive_projector::script_v0_6_12c,
    ),
    (
        c063_overdrive_dome::ID,
        "v0.6.12c",
        c063_overdrive_dome::script_v0_6_12c,
    ),
    // #4825 (R3557001).
    (
        c024_forced_propagation::ID,
        "v0.6.13c",
        c024_forced_propagation::script_v0_6_13c,
    ),
    (
        c019_5_bot_loser::ID,
        "v0.6.12c",
        c019_5_bot_loser::script_v0_6_12c,
    ),
    (c053_flak_v3::ID, "v0.6.12c", c053_flak_v3::script_v0_6_12c),
    (c057_flak_v4::ID, "v0.6.12c", c057_flak_v4::script_v0_6_12c),
    (c061_flak_v5::ID, "v0.6.12c", c061_flak_v5::script_v0_6_12c),
    (
        c050_legacy_glowy_jelly_bean::ID,
        "v0.6.12c",
        c050_legacy_glowy_jelly_bean::script_v0_6_12c,
    ),
    (
        c007_churnwalker::ID,
        "v0.6.12c",
        c007_churnwalker::script_v0_6_12c,
    ),
    // #4665's Ticketed (R4665000).
    (c009_ticketed::ID, "v0.6.12c", c009_ticketed::script_v0_6_12c),
    // #4832 (R3568001).
    (
        c102_cosmic_bard::ID,
        "fragment:radiant-cosmic-bard-leaves-both-drawn-units-at-the-cheapest",
        c102_cosmic_bard::script_kept_4832,
    ),
    // #4828 (R4828000).
    (
        c098_heroic_power::ID,
        "fragment:end-times-gives-back-its-cuts-after-leaving-the-field",
        c098_heroic_power::script_v0_6_14,
    ),
    // #4840 (R1867002).
    (
        c010_1_inner_fire::ID,
        "fragment:inner-fire-reads-attack-below-0",
        c010_1_inner_fire::script_v0_6_13h,
    ),
    // #4844 (R656's help aims).
    (
        c012_fortify::ID,
        "fragment:help-aimed-buffs-land-stolen-and-random-casts-on-the-caster",
        c012_fortify::script_before_help_aim,
    ),
    (
        c027_hopeful_jelly_bean::ID,
        "fragment:help-aimed-buffs-land-stolen-and-random-casts-on-the-caster",
        c027_hopeful_jelly_bean::script_before_help_aim,
    ),
    (
        c010_2_divine_spirit::ID,
        "fragment:help-aimed-buffs-land-stolen-and-random-casts-on-the-caster",
        c010_2_divine_spirit::script_before_help_aim,
    ),
    (
        c010_3_power_word_shield::ID,
        "fragment:help-aimed-buffs-land-stolen-and-random-casts-on-the-caster",
        c010_3_power_word_shield::script_before_help_aim,
    ),
    (
        c045_surge_alloy::ID,
        "fragment:help-aimed-buffs-land-stolen-and-random-casts-on-the-caster",
        c045_surge_alloy::script_before_help_aim,
    ),
    (
        c047_plastanium::ID,
        "fragment:help-aimed-buffs-land-stolen-and-random-casts-on-the-caster",
        c047_plastanium::script_before_help_aim,
    ),
    (
        c049_metaglass::ID,
        "fragment:help-aimed-buffs-land-stolen-and-random-casts-on-the-caster",
        c049_metaglass::script_before_help_aim,
    ),
    (
        c050_graphite::ID,
        "fragment:help-aimed-buffs-land-stolen-and-random-casts-on-the-caster",
        c050_graphite::script_before_help_aim,
    ),
    // #4783 (R4783001, R4783020, R4783021, R4783022, R4783023, R4783024, R4783025, R4783030, R4783031).
    (
        c021_jlockeed_shredder_12::ID,
        "fragment:stinkyscape-balance-changes-viii",
        c021_jlockeed_shredder_12::script_v0_6_13h,
    ),
    (
        c049_metaglass::ID,
        "fragment:stinkyscape-balance-changes-viii",
        c049_metaglass::script_v0_6_13h,
    ),
    (
        c056_impact_reactor::ID,
        "fragment:stinkyscape-balance-changes-viii",
        c056_impact_reactor::script_v0_6_13h,
    ),
    (
        c080_the_last_voyage::ID,
        "fragment:stinkyscape-balance-changes-viii",
        c080_the_last_voyage::script_v0_6_13h,
    ),
    (
        c090_meltdown::ID,
        "fragment:stinkyscape-balance-changes-viii",
        c090_meltdown::script_v0_6_13h,
    ),
    (
        c101_a_wee_whelp::ID,
        "fragment:stinkyscape-balance-changes-viii",
        c101_a_wee_whelp::script_v0_6_13h,
    ),
    (
        c120_crawler::ID,
        "fragment:stinkyscape-balance-changes-viii",
        c120_crawler::script_v0_6_13h,
    ),
    (
        c121_toxopid::ID,
        "fragment:stinkyscape-balance-changes-viii",
        c121_toxopid::script_v0_6_13h,
    ),
    (
        c150_scorching_rounds::ID,
        "fragment:stinkyscape-balance-changes-viii",
        c150_scorching_rounds::script_v0_6_13h,
    ),
    (
        c151_volcanic_rounds::ID,
        "fragment:stinkyscape-balance-changes-viii",
        c151_volcanic_rounds::script_v0_6_13h,
    ),
    (
        c158_quick_chaos::ID,
        "fragment:stinkyscape-balance-changes-viii",
        c158_quick_chaos::script_v0_6_13h,
    ),
    (
        c004_gary_the_gambler::ID,
        "fragment:stinkyscape-balance-changes-viii",
        c004_gary_the_gambler::script_v0_6_13h,
    ),
    (
        c018_expedition12::ID,
        "fragment:stinkyscape-balance-changes-viii",
        c018_expedition12::script_v0_6_13h,
    ),
    (
        c045_knowledge_breaker::ID,
        "fragment:stinkyscape-balance-changes-viii",
        c045_knowledge_breaker::script_v0_6_13h,
    ),
    (
        c049_1_yilegpt_unleashed::ID,
        "fragment:stinkyscape-balance-changes-viii",
        c049_1_yilegpt_unleashed::script_v0_6_13h,
    ),
    // #4992 (R4992000).
    (
        c059_mass_driver::ID,
        "fragment:mass-driver-s-badge-states-its-countdown-once",
        c059_mass_driver::script_v0_6_14i,
    ),
    // #5048 (R5048000, R4154300).
    (
        c121_toxopid::ID,
        "fragment:toxopid-s-legs-are-flexible-and-crush-the-units-they-land-on",
        c121_toxopid::script_before_crushing_legs,
    ),
    // #4991 (R4991000).
    (
        c065_keymaster_keenus::ID,
        "fragment:a-flickered-card-starts-its-printed-brittle-again-and-a",
        c065_keymaster_keenus::script_before_transform_draw,
    ),
    (
        c111_shockwave447::ID,
        "fragment:a-flickered-card-starts-its-printed-brittle-again-and-a",
        c111_shockwave447::script_before_transform_draw,
    ),
    // #5106 (R5106000).
    (
        c137_firststrike_capability::ID,
        "fragment:starfleet-commander-and-preemptive-strike-still-discover-a",
        c137_firststrike_capability::script_before_launch_read_once,
    ),
    (
        c176_preemptive_strike::ID,
        "fragment:starfleet-commander-and-preemptive-strike-still-discover-a",
        c176_preemptive_strike::script_before_launch_read_once,
    ),
    // #5183 (R5183001, R5183002, R5183003).
    (
        c098_heroic_power::ID,
        "fragment:hero-armor-wears-down-by-1-with-each-hit-and-the-armor-cards",
        c098_heroic_power::script_kept_5183,
    ),
    (
        t_reknite::ID,
        "fragment:hero-armor-wears-down-by-1-with-each-hit-and-the-armor-cards",
        t_reknite::script_kept_5183,
    ),
    (
        c012_living_armor_potion::ID,
        "fragment:hero-armor-wears-down-by-1-with-each-hit-and-the-armor-cards",
        c012_living_armor_potion::script_kept_5183,
    ),
    // #5158 (R4594005).
    (
        c224_rollback_point::ID,
        "fragment:radiant-rollback-point-brings-its-units-back-on-their",
        c224_rollback_point::script_before_printed_face,
    ),
    // #5226 (R5226000).
    (
        c037_last_hurrah::ID,
        "fragment:immutable-keeps-last-hurrah-s-flashback-off-a-card-in-the",
        c037_last_hurrah::script_kept_5226,
    ),
    // #5222 (R5236006).
    (
        c079_twinspell::ID,
        "fragment:felinors-vs-humans-the-release-the-set-ships",
        twinspell_before_durability,
    ),
    // #5380 (R5380002). Bear Honeypot's is kept at v0.5.9f too, the last before it declared `tokens`, so
    // each row covers versions declaring its numbers.
    (
        c060_bear_honeypot::ID,
        "v0.5.9f",
        c060_bear_honeypot::script_kept_5380,
    ),
    (
        c060_bear_honeypot::ID,
        "fragment:a-unit-put-into-a-locked-zone-stands-there-and-never-dies-or",
        c060_bear_honeypot::script_kept_5380,
    ),
    (
        c025_kys_tricknology::ID,
        "fragment:a-unit-put-into-a-locked-zone-stands-there-and-never-dies-or",
        c025_kys_tricknology::script_kept_5380,
    ),
    (
        c007_the_house::ID,
        "fragment:a-unit-put-into-a-locked-zone-stands-there-and-never-dies-or",
        c007_the_house::script_kept_5380,
    ),
    // #5382 (R5382001 to R5382014).
    // Reignclipse through v0.6.8 declared a `damage` beside its `burns` (R4293000): its own row.
    (
        crate::scripts::stinkyscape_plus::c133_5_reignclipse::ID,
        "v0.6.8",
        crate::scripts::stinkyscape_plus::c133_5_reignclipse::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape::c007_the_greatest_heist::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape::c007_the_greatest_heist::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape::c064_miner_v3::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape::c064_miner_v3::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape::c065_miner_v4::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape::c065_miner_v4::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape::c066_miner_v5::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape::c066_miner_v5::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape::c114_arctic_citadel::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape::c114_arctic_citadel::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape::c137_firststrike_capability::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape::c137_firststrike_capability::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape::c176_preemptive_strike::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape::c176_preemptive_strike::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c046_phase_fabric::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c046_phase_fabric::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c057_phase_weaver::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c057_phase_weaver::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c072_foreshadow::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c072_foreshadow::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c112_fortress::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c112_fortress::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c113_scepter::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c113_scepter::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c114_reign::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c114_reign::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c117_zenith::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c117_zenith::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c118_antumbra::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c118_antumbra::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c119_eclipse::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c119_eclipse::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c122_quad::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c122_quad::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c123_oct::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c123_oct::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c124_sei::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c124_sei::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c125_omura::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c125_omura::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c126_vela::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c126_vela::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c127_corvus::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c127_corvus::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c129_multiplicative_reconstructor::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c129_multiplicative_reconstructor::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c130_exponential_reconstructor::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c130_exponential_reconstructor::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c131_tetrative_reconstructor::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c131_tetrative_reconstructor::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c133_3_fortnith::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c133_3_fortnith::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c133_4_sceptumbra::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c133_4_sceptumbra::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c133_5_reignclipse::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c133_5_reignclipse::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c138_delta_definition::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c138_delta_definition::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c139_operation_omega::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c139_operation_omega::script_before_5382,
    ),
    (
        crate::scripts::stinkyscape_plus::c155_the_far_vagabond::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::stinkyscape_plus::c155_the_far_vagabond::script_before_5382,
    ),
    (
        crate::scripts::felinors_vs_humans::c016_1_travertine_stack::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::felinors_vs_humans::c016_1_travertine_stack::script_before_5382,
    ),
    (
        crate::scripts::felinors_vs_humans::c036_heartrock::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::felinors_vs_humans::c036_heartrock::script_before_5382,
    ),
    (
        crate::scripts::felinors_vs_humans::c088_cattail::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::felinors_vs_humans::c088_cattail::script_before_5382,
    ),
    (
        crate::scripts::felinors_vs_humans::c116_spark_plug::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::felinors_vs_humans::c116_spark_plug::script_before_5382,
    ),
    (
        crate::scripts::felinors_vs_humans::c152_mana_leech::ID,
        "fragment:humans-vs-felinors-balance-patch-i",
        crate::scripts::felinors_vs_humans::c152_mana_leech::script_before_5382,
    ),
    // #5347 (R1875005, R5347000, R5347001, R5347002, R5347003, R5347004, R5347005, R5347006, R5347007,
    // R5347008, R5347010, R5347013).
    (
        c110_ikwzki::ID,
        "fragment:stinkyscape-balance-changes-ix",
        c110_ikwzki::script_kept_5347,
    ),
    (
        c135_1_sack::ID,
        "fragment:stinkyscape-balance-changes-ix",
        c135_1_sack::script_kept_5347,
    ),
    (
        c135_sacked::ID,
        "fragment:stinkyscape-balance-changes-ix",
        c135_sacked::script_kept_5347,
    ),
    (
        c009_drone_assembler_v4::ID,
        "fragment:stinkyscape-balance-changes-ix",
        c009_drone_assembler_v4::script_kept_5347,
    ),
    (
        c061_1_shawarma_law::ID,
        "fragment:stinkyscape-balance-changes-ix",
        c061_1_shawarma_law::script_kept_5347,
    ),
    (
        c132_great_paperclip_theory_ii::ID,
        "fragment:stinkyscape-balance-changes-ix",
        c132_great_paperclip_theory_ii::script_kept_5347,
    ),
    (
        c006_me_no_likey::ID,
        "fragment:stinkyscape-balance-changes-ix",
        c006_me_no_likey::script_kept_5347,
    ),
    (
        c037_cn_in_a_bottle::ID,
        "fragment:stinkyscape-balance-changes-ix",
        c037_cn_in_a_bottle::script_kept_5347,
    ),
    (
        c051_devin_bot::ID,
        "fragment:stinkyscape-balance-changes-ix",
        c051_devin_bot::script_kept_5347,
    ),
    (
        c047_taotie::ID,
        "fragment:stinkyscape-balance-changes-ix",
        c047_taotie::script_kept_5347,
    ),
    (
        c148_alteran_reach::ID,
        "fragment:stinkyscape-balance-changes-ix",
        c148_alteran_reach::script_kept_5347,
    ),
    (
        c001_5_star_chart::ID,
        "fragment:stinkyscape-balance-changes-ix",
        c001_5_star_chart::script_kept_5347,
    ),
    (
        c039_call_to_chaos_training_grounds_edition::ID,
        "fragment:stinkyscape-balance-changes-ix",
        c039_call_to_chaos_training_grounds_edition::script_kept_5347,
    ),
    // #5414 (R5414000).
    (
        crate::scripts::classic_plus::c025_soul_shot::ID,
        "fragment:soul-shot-both-reoccurring-dreams-and-mayor-medinamogger",
        crate::scripts::classic_plus::c025_soul_shot::script_kept_5414,
    ),
    (
        c023_reoccurring_dream::ID,
        "fragment:soul-shot-both-reoccurring-dreams-and-mayor-medinamogger",
        c023_reoccurring_dream::script_kept_5414,
    ),
    (
        crate::scripts::training_grounds::c049_reoccurring_dream::ID,
        "fragment:soul-shot-both-reoccurring-dreams-and-mayor-medinamogger",
        crate::scripts::training_grounds::c049_reoccurring_dream::script_kept_5414,
    ),
    // #5431 (R4594005): Plagiarized: Rollback Point.
    (
        crate::scripts::felinors_vs_humans::c180_rollback_point::ID,
        "fragment:plagiarized-rollback-point-s-radiant-face-brings-its-units",
        crate::scripts::felinors_vs_humans::c180_rollback_point::script_before_printed_face,
    ),
    // #5874 (R4589002).
    (
        crate::scripts::infinite_assault::c120_eternal_return::ID,
        "fragment:eternal-return-shuffles-back-an-earlier-eternal-return",
        crate::scripts::infinite_assault::c120_eternal_return::script_kept_5874,
    ),
    // #7249 (R783005).
    (
        crate::scripts::infinite_assault::c180_scraped_profile::ID,
        "fragment:plagiarism-bot-and-scraped-profile-answer-a-cloaked-set-as",
        crate::scripts::infinite_assault::c180_scraped_profile::script_kept_7249,
    ),
    (
        crate::scripts::infinite_assault::c181_plagiarism_bot::ID,
        "fragment:plagiarism-bot-and-scraped-profile-answer-a-cloaked-set-as",
        crate::scripts::infinite_assault::c181_plagiarism_bot::script_kept_7249,
    ),
    // #5475 (R5475000).
    (
        crate::scripts::infinite_assault::c141_logic_bomb::ID,
        "fragment:summoned-copied-and-reborn-logic-bombs-count-down",
        crate::scripts::infinite_assault::c141_logic_bomb::script_kept_5475,
    ),
    (
        crate::scripts::felinors_vs_humans::c151_logic_bomb::ID,
        "fragment:summoned-copied-and-reborn-logic-bombs-count-down",
        crate::scripts::felinors_vs_humans::c151_logic_bomb::script_kept_5475,
    ),
    // #5482 (R5482000 to R5482007).
    (
        crate::scripts::felinors_vs_humans::c082_the_last_meow::ID,
        "fragment:felinors-vs-humans-balance-changes-ii",
        crate::scripts::felinors_vs_humans::c082_the_last_meow::script_before_5482,
    ),
    // #5720 (R5720001): the deck's Felinors as their owner knows them.
    (
        crate::scripts::felinors_vs_humans::c082_the_last_meow::ID,
        "fragment:bob-s-plan-discovers-a-wincon-and-every-wincon-card-gets-a",
        crate::scripts::felinors_vs_humans::c082_the_last_meow::script_kept_5720,
    ),
    (
        crate::scripts::classic_plus::c054_book_of_books::ID,
        "fragment:felinors-vs-humans-balance-changes-ii",
        crate::scripts::classic_plus::c054_book_of_books::script_before_5482,
    ),
    (
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::ID,
        "fragment:felinors-vs-humans-balance-changes-ii",
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::script_before_5482,
    ),
    (
        crate::scripts::stinkyscape_plus::c078_slashed_dream_cries_in_red::ID,
        "fragment:felinors-vs-humans-balance-changes-ii",
        crate::scripts::stinkyscape_plus::c078_slashed_dream_cries_in_red::script_before_5482,
    ),
    (
        crate::scripts::felinors_vs_humans::c112_jilliax_deluxe::ID,
        "fragment:felinors-vs-humans-balance-changes-ii",
        crate::scripts::felinors_vs_humans::c112_jilliax_deluxe::script_before_5482,
    ),
    (
        crate::scripts::stinkyscape::c055_repeater_v4::ID,
        "fragment:felinors-vs-humans-balance-changes-ii",
        crate::scripts::stinkyscape::c055_repeater_v4::script_before_5482,
    ),
    (
        crate::scripts::stinkyscape::c059_repeater_v5::ID,
        "fragment:felinors-vs-humans-balance-changes-ii",
        crate::scripts::stinkyscape::c059_repeater_v5::script_before_5482,
    ),
    // #5559 (R5559000, R5239009, R3538005): Kethspiracy and xxFreshJack.
    (
        crate::scripts::felinors_vs_humans::c114_kethspiracy::ID,
        "fragment:kethspiracy-reads-the-simple-complexity-level",
        kethspiracy_before_simple_level,
    ),
    (
        c109_xxfreshjack::ID,
        "fragment:xxfreshjack-reads-the-busted-complexity-level",
        c109_xxfreshjack::script_before_5559,
    ),
    // #5560 (R5560000): the seven random fuses before they drew only their pools' simplest cards, each
    // kept until the fragment that ships the change does (R4779000).
    (
        crate::scripts::classic_plus::c031_fusion_lab::ID,
        "fragment:random-fuses-draw-the-simplest-cards-of-their-pool",
        crate::scripts::classic_plus::c031_fusion_lab::script_before_5560,
    ),
    (
        c043_ai_slop::ID,
        "fragment:random-fuses-draw-the-simplest-cards-of-their-pool",
        c043_ai_slop::script_before_5560,
    ),
    (
        crate::scripts::meditative::c059_permanent_upperclassman::ID,
        "fragment:random-fuses-draw-the-simplest-cards-of-their-pool",
        crate::scripts::meditative::c059_permanent_upperclassman::script_before_5560,
    ),
    (
        crate::scripts::stinkyscape_plus::c005_dingleberry_droat::ID,
        "fragment:random-fuses-draw-the-simplest-cards-of-their-pool",
        crate::scripts::stinkyscape_plus::c005_dingleberry_droat::script_before_5560,
    ),
    (
        crate::scripts::stinkyscape_plus::c006_1_fine_fermented_grape::ID,
        "fragment:random-fuses-draw-the-simplest-cards-of-their-pool",
        crate::scripts::stinkyscape_plus::c006_1_fine_fermented_grape::script_before_5560,
    ),
    (
        c017_smoothie::ID,
        "fragment:random-fuses-draw-the-simplest-cards-of-their-pool",
        c017_smoothie::script_before_5560,
    ),
    (
        c018_large_smoothie::ID,
        "fragment:random-fuses-draw-the-simplest-cards-of-their-pool",
        large_smoothie_before_5560,
    ),
    // #5691 (R5691000 to R5691009).
    (
        crate::scripts::stinkyscape_plus::c005_dingleberry_droat::ID,
        "fragment:felinors-vs-humans-balance-changes-iii",
        crate::scripts::stinkyscape_plus::c005_dingleberry_droat::script_before_5691,
    ),
    (
        c086_prototype_x2::ID,
        "fragment:felinors-vs-humans-balance-changes-iii",
        prototype_x2_before_5691,
    ),
    (
        c074_paragon_x::ID,
        "fragment:felinors-vs-humans-balance-changes-iii",
        c074_paragon_x::script_before_5691,
    ),
    (
        c109_xxfreshjack::ID,
        "fragment:felinors-vs-humans-balance-changes-iii",
        c109_xxfreshjack::script_before_5691,
    ),
    (
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::ID,
        "fragment:felinors-vs-humans-balance-changes-iii",
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::script_before_5691,
    ),
    (
        crate::scripts::felinors_vs_humans::c018_villa_d_moneybags::ID,
        "fragment:felinors-vs-humans-balance-changes-iii",
        crate::scripts::felinors_vs_humans::c018_villa_d_moneybags::script_before_5691,
    ),
    (
        c061_flak_v5::ID,
        "fragment:felinors-vs-humans-balance-changes-iii",
        c061_flak_v5::script_before_5691,
    ),
    (
        crate::scripts::stinkyscape_plus::c045_surge_alloy::ID,
        "fragment:felinors-vs-humans-balance-changes-iii",
        crate::scripts::stinkyscape_plus::c045_surge_alloy::script_before_5691,
    ),
    (
        crate::scripts::stinkyscape_plus::c008_drone_assembler_v3::ID,
        "fragment:felinors-vs-humans-balance-changes-iii",
        drone_assembler_v3_before_5691,
    ),
    (
        crate::scripts::stinkyscape_plus::c009_drone_assembler_v4::ID,
        "fragment:felinors-vs-humans-balance-changes-iii",
        crate::scripts::stinkyscape_plus::c009_drone_assembler_v4::script_before_5691,
    ),
    (
        crate::scripts::stinkyscape_plus::c165_shadiris::ID,
        "fragment:felinors-vs-humans-balance-changes-iii",
        crate::scripts::stinkyscape_plus::c165_shadiris::script_before_5691,
    ),
    (
        crate::scripts::core::c024_efficiency_dividend::ID,
        "fragment:felinors-vs-humans-balance-changes-iii",
        efficiency_dividend_before_5691,
    ),
    // #5700 (R5700000, R5700002 to R5700014).
    (
        c040_appropriations::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        c040_appropriations::script_before_5700,
    ),
    (
        crate::scripts::felinors_vs_humans::c171_deep_crawler::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        crate::scripts::felinors_vs_humans::c171_deep_crawler::script_before_5700,
    ),
    (
        c061_flak_v5::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        c061_flak_v5::script_before_5700,
    ),
    (
        c026_zolarketh::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        c026_zolarketh::script_before_5700,
    ),
    (
        crate::scripts::felinors_vs_humans::c091_kys_log_exp_of_the_fft::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        crate::scripts::felinors_vs_humans::c091_kys_log_exp_of_the_fft::script_before_5700,
    ),
    (
        crate::scripts::meditative::c021_api_key_fishing::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        crate::scripts::meditative::c021_api_key_fishing::script_before_5700,
    ),
    (
        crate::scripts::stinkyscape::c128_jlockeeds_yamato_cannon::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        yamato_cannon_before_5700,
    ),
    (
        crate::scripts::stinkyscape_plus::c065_thorium_wall::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        thorium_wall_before_5700,
    ),
    (
        crate::scripts::stinkyscape_plus::c066_plastanium_wall::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        plastanium_wall_before_5700,
    ),
    (
        crate::scripts::stinkyscape_plus::c139_operation_omega::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c139_operation_omega::script_before_5700,
    ),
    (
        crate::scripts::classic::c077_anti_magic_monkey::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        anti_magic_monkey_before_5700,
    ),
    (
        crate::scripts::core::c029_giga_glowy_jelly_bean::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        crate::scripts::core::c029_giga_glowy_jelly_bean::script_before_5700,
    ),
    (
        crate::scripts::felinors_vs_humans::c060_2_tools_of_cremation::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        crate::scripts::felinors_vs_humans::c060_2_tools_of_cremation::script_before_5700,
    ),
    (
        crate::scripts::meditative::c049_1_yilegpt_unleashed::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        crate::scripts::meditative::c049_1_yilegpt_unleashed::script_before_5700,
    ),
    // #5700 (R5700050 to R5700060).
    (
        c073_1_classic_golem::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        c073_1_classic_golem::script_before_5700,
    ),
    (
        crate::scripts::felinors_vs_humans::c115_call_to_chaos_vending_machine::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        crate::scripts::felinors_vs_humans::c115_call_to_chaos_vending_machine::script_before_5700,
    ),
    (
        crate::scripts::classic_plus::c073_call_to_chaos_classic_edition::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        crate::scripts::classic_plus::c073_call_to_chaos_classic_edition::script_before_5700,
    ),
    (
        crate::scripts::core::c095_call_to_chaos::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        crate::scripts::core::c095_call_to_chaos::script_before_5700,
    ),
    (
        crate::scripts::meditative::c095_call_to_chaos_meditative_edition::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        crate::scripts::meditative::c095_call_to_chaos_meditative_edition::script_before_5700,
    ),
    (
        crate::scripts::training_grounds::c039_call_to_chaos_training_grounds_edition::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        crate::scripts::training_grounds::c039_call_to_chaos_training_grounds_edition::script_before_5700,
    ),
    // R4783032: before v0.6.14i's numbers.
    (
        crate::scripts::stinkyscape_plus::c142_call_to_chaos_mindustrial_swarm_edition::ID,
        "v0.6.14h",
        crate::scripts::stinkyscape_plus::c142_call_to_chaos_mindustrial_swarm_edition::script_before_5700,
    ),
    (
        crate::scripts::stinkyscape_plus::c142_call_to_chaos_mindustrial_swarm_edition::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c142_call_to_chaos_mindustrial_swarm_edition::script_before_5700,
    ),
    (
        crate::scripts::stinkyscape::c150_call_to_chaos_stinky_edition::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        crate::scripts::stinkyscape::c150_call_to_chaos_stinky_edition::script_before_5700,
    ),
    (
        crate::scripts::stinkyscape::c151_call_to_chaos_scape_edition::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        scape_before_5700,
    ),
    (
        crate::scripts::felinors_vs_humans::c100_call_to_chaos_felinors_vs_humans_edition::ID,
        "fragment:felinors-vs-humans-balance-changes-iv",
        crate::scripts::felinors_vs_humans::c100_call_to_chaos_felinors_vs_humans_edition::script_before_5700,
    ),
    // #5744 (R5744000): Fortify Flesh's roll took one plain draw at a net below 0.
    (
        crate::scripts::stinkyscape::c145_fortify_flesh::ID,
        "fragment:a-nerfed-fortify-flesh-s-unlucky-rolls-its-armor-twice-and",
        crate::scripts::stinkyscape::c145_fortify_flesh::script_kept_5744,
    ),
    // #5719 (R5719000): Old-Timer Catboy rolled its Woozy after the pick.
    (
        crate::scripts::felinors_vs_humans::c081_old_timer_catboy::ID,
        "fragment:old-timer-catboy-s-woozy-comes-with-each-discover-option-1-2",
        crate::scripts::felinors_vs_humans::c081_old_timer_catboy::script_before_5719,
    ),
    // #5888 (R5888000 to R5888007): Felinors vs Humans Balance Changes V.
    (
        crate::scripts::stinkyscape_plus::c008_drone_assembler_v3::ID,
        "fragment:felinors-vs-humans-balance-changes-v",
        drone_assembler_v3_before_5888,
    ),
    (
        crate::scripts::stinkyscape_plus::c009_drone_assembler_v4::ID,
        "fragment:felinors-vs-humans-balance-changes-v",
        drone_assembler_v4_before_5888,
    ),
    (
        crate::scripts::stinkyscape_plus::c010_drone_assembler_v5::ID,
        "fragment:felinors-vs-humans-balance-changes-v",
        drone_assembler_v5_before_5888,
    ),
    (
        crate::scripts::felinors_vs_humans::c082_the_last_meow::ID,
        "fragment:felinors-vs-humans-balance-changes-v",
        crate::scripts::felinors_vs_humans::c082_the_last_meow::script_before_5888,
    ),
    (
        crate::scripts::felinors_vs_humans::c034_half_true_craft_a_card::ID,
        "fragment:felinors-vs-humans-balance-changes-v",
        crate::scripts::felinors_vs_humans::c034_half_true_craft_a_card::script_before_5888,
    ),
    (
        crate::scripts::stinkyscape_plus::c089_animosity::ID,
        "fragment:felinors-vs-humans-balance-changes-v",
        crate::scripts::stinkyscape_plus::c089_animosity::script_before_5888,
    ),
    (
        crate::scripts::stinkyscape_plus::c082_endless_expedition::ID,
        "fragment:felinors-vs-humans-balance-changes-v",
        crate::scripts::stinkyscape_plus::c082_endless_expedition::script_before_5888,
    ),
    (
        crate::scripts::felinors_vs_humans::c087_bakus_bingeing::ID,
        "fragment:felinors-vs-humans-balance-changes-v",
        crate::scripts::felinors_vs_humans::c087_bakus_bingeing::script_before_5888,
    ),
    (
        crate::scripts::stinkyscape_plus::c056_impact_reactor::ID,
        "fragment:felinors-vs-humans-balance-changes-v",
        crate::scripts::stinkyscape_plus::c056_impact_reactor::script_before_5888,
    ),
    (
        crate::scripts::stinkyscape_plus::c023_giga_ify::ID,
        "fragment:felinors-vs-humans-balance-changes-v",
        crate::scripts::stinkyscape_plus::c023_giga_ify::script_before_5888,
    ),
    (
        crate::scripts::stinkyscape_plus::c053_laser_drill::ID,
        "fragment:felinors-vs-humans-balance-changes-v",
        crate::scripts::stinkyscape_plus::c053_laser_drill::script_before_5888,
    ),
    // #5966 (R5966000): under FvH #100's lasting GIGA, one entry zone was room for a summon's GIGA Unit.
    // After #5888's rows: while both fragments are pending their keys tie, the first row wins (`covering_at`),
    // and #5888 merged first, so it ships first.
    (
        crate::scripts::stinkyscape_plus_plus::c001_starpiece_assembler_mk3::ID,
        "fragment:under-the-lasting-giga-an-activate-a-trap-and-a-cast-on-draw",
        starpiece_assembler_mk3_before_5966,
    ),
    (
        crate::scripts::stinkyscape_plus_plus::c002_starpiece_assembler_mk4::ID,
        "fragment:under-the-lasting-giga-an-activate-a-trap-and-a-cast-on-draw",
        starpiece_assembler_mk4_before_5966,
    ),
    (
        crate::scripts::stinkyscape_plus_plus::c003_starpiece_assembler_mk5::ID,
        "fragment:under-the-lasting-giga-an-activate-a-trap-and-a-cast-on-draw",
        starpiece_assembler_mk5_before_5966,
    ),
    (
        crate::scripts::stinkyscape_plus_plus::c006_spacemine_launcher::ID,
        "fragment:under-the-lasting-giga-an-activate-a-trap-and-a-cast-on-draw",
        spacemine_launcher_before_5966,
    ),
    (
        crate::scripts::stinkyscape_plus_plus::c036_above_sky_hangar::ID,
        "fragment:under-the-lasting-giga-an-activate-a-trap-and-a-cast-on-draw",
        above_sky_hangar_before_5966,
    ),
    (
        crate::scripts::stinkyscape_plus::c008_drone_assembler_v3::ID,
        "fragment:under-the-lasting-giga-an-activate-a-trap-and-a-cast-on-draw",
        drone_assembler_v3_before_5966,
    ),
    (
        crate::scripts::stinkyscape_plus::c009_drone_assembler_v4::ID,
        "fragment:under-the-lasting-giga-an-activate-a-trap-and-a-cast-on-draw",
        drone_assembler_v4_before_5966,
    ),
    (
        crate::scripts::stinkyscape_plus::c010_drone_assembler_v5::ID,
        "fragment:under-the-lasting-giga-an-activate-a-trap-and-a-cast-on-draw",
        drone_assembler_v5_before_5966,
    ),
    (
        crate::scripts::stinkyscape_plus::c136_crawler_assembly_line::ID,
        "fragment:under-the-lasting-giga-an-activate-a-trap-and-a-cast-on-draw",
        crawler_assembly_line_before_5966,
    ),
    (
        crate::scripts::stinkyscape_plus::c160_icarus::ID,
        "fragment:under-the-lasting-giga-an-activate-a-trap-and-a-cast-on-draw",
        icarus_before_5966,
    ),
    (
        crate::scripts::stinkyscape::c140_rush_token_launcher::ID,
        "fragment:under-the-lasting-giga-an-activate-a-trap-and-a-cast-on-draw",
        crate::scripts::stinkyscape::c140_rush_token_launcher::script_kept_5966,
    ),
    (
        c007_the_house::ID,
        "fragment:under-the-lasting-giga-an-activate-a-trap-and-a-cast-on-draw",
        c007_the_house::script_kept_5966,
    ),
    (
        c060_bear_honeypot::ID,
        "fragment:under-the-lasting-giga-an-activate-a-trap-and-a-cast-on-draw",
        c060_bear_honeypot::script_kept_5966,
    ),
    // #6216 (R6216001 to R6216005): Stinkyscape++ Balance Changes I.
    (
        crate::scripts::felinors_vs_humans::c176_privilege_escalation::ID,
        "fragment:stinkyscape-balance-changes-i",
        crate::scripts::felinors_vs_humans::c176_privilege_escalation::script_before_6216,
    ),
    (
        crate::scripts::stinkyscape_plus::c017_smoothie::ID,
        "fragment:stinkyscape-balance-changes-i",
        crate::scripts::stinkyscape_plus::c017_smoothie::script_before_6216,
    ),
    (
        crate::scripts::stinkyscape_plus::c018_large_smoothie::ID,
        "fragment:stinkyscape-balance-changes-i",
        crate::scripts::stinkyscape_plus::c018_large_smoothie::script_before_6216,
    ),
    (
        crate::scripts::felinors_vs_humans::c100_call_to_chaos_felinors_vs_humans_edition::ID,
        "fragment:stinkyscape-balance-changes-i",
        crate::scripts::felinors_vs_humans::c100_call_to_chaos_felinors_vs_humans_edition::script_before_6216,
    ),
    (
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::ID,
        "fragment:stinkyscape-balance-changes-i",
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::script_before_6216,
    ),
    (
        crate::scripts::stinkyscape_plus::c155_the_far_vagabond::ID,
        "fragment:stinkyscape-balance-changes-i",
        crate::scripts::stinkyscape_plus::c155_the_far_vagabond::script_before_6216,
    ),
    (
        crate::scripts::stinkyscape_plus_plus::c037_splicing_matrix::ID,
        "fragment:stinkyscape-balance-changes-i",
        crate::scripts::stinkyscape_plus_plus::c037_splicing_matrix::script_before_6216,
    ),
    // #6168 (R767000): S-Tier Speciesist spared a face-down Human card.
    (
        crate::scripts::felinors_vs_humans::c063_s_tier_speciesist::ID,
        "fragment:s-tier-speciesist-and-plagiarized-eternal-return-fixes",
        crate::scripts::felinors_vs_humans::c063_s_tier_speciesist::script_before_6168,
    ),
    // #6168 (R4589002): Plagiarized: Eternal Return left out every copy of itself.
    (
        crate::scripts::felinors_vs_humans::c188_eternal_return::ID,
        "fragment:s-tier-speciesist-and-plagiarized-eternal-return-fixes",
        crate::scripts::felinors_vs_humans::c188_eternal_return::script_before_6168,
    ),
    // #6510 (R767000), R6510001.
    (
        crate::scripts::felinors_vs_humans::c191_everything_youve_ever_played::ID,
        "fragment:stinkyscape-balance-changes-ii",
        crate::scripts::felinors_vs_humans::c191_everything_youve_ever_played::script_before_6510,
    ),
    // R6510002.
    (
        crate::scripts::stinkyscape::c023_warp_disruptor::ID,
        "fragment:stinkyscape-balance-changes-ii",
        crate::scripts::stinkyscape::c023_warp_disruptor::script_before_6510,
    ),
    (
        crate::scripts::stinkyscape::c024_warp_disruptor_ii::ID,
        "fragment:stinkyscape-balance-changes-ii",
        crate::scripts::stinkyscape::c024_warp_disruptor_ii::script_before_6510,
    ),
    // #7167 (R7167002).
    (
        crate::scripts::stinkyscape::c023_warp_disruptor::ID,
        "fragment:a-forced-attack-counts-as-its-attacker-s-attack-for-the-turn",
        crate::scripts::stinkyscape::c023_warp_disruptor::script_before_7167,
    ),
    (
        crate::scripts::stinkyscape::c024_warp_disruptor_ii::ID,
        "fragment:a-forced-attack-counts-as-its-attacker-s-attack-for-the-turn",
        crate::scripts::stinkyscape::c024_warp_disruptor_ii::script_before_7167,
    ),
    // R6510003.
    (
        crate::scripts::stinkyscape_plus::c005_dingleberry_droat::ID,
        "fragment:stinkyscape-balance-changes-ii",
        crate::scripts::stinkyscape_plus::c005_dingleberry_droat::script_before_6510,
    ),
    // R6510004.
    (
        crate::scripts::stinkyscape_plus_plus::c006_spacemine_launcher::ID,
        "fragment:stinkyscape-balance-changes-ii",
        crate::scripts::stinkyscape_plus_plus::c006_spacemine_launcher::script_before_6510,
    ),
    // R6510005.
    (
        crate::scripts::stinkyscape_plus_plus::c017_ice_miner_mk4::ID,
        "fragment:stinkyscape-balance-changes-ii",
        crate::scripts::stinkyscape_plus_plus::c017_ice_miner_mk4::script_before_6510,
    ),
    (
        crate::scripts::stinkyscape_plus_plus::c018_ice_miner_mk5::ID,
        "fragment:stinkyscape-balance-changes-ii",
        crate::scripts::stinkyscape_plus_plus::c018_ice_miner_mk5::script_before_6510,
    ),
    // R6510007.
    (
        crate::scripts::classic_plus::c050_adaptive_growth::ID,
        "fragment:stinkyscape-balance-changes-ii",
        crate::scripts::classic_plus::c050_adaptive_growth::script_before_6510,
    ),
    // R6510008.
    (
        crate::scripts::felinors_vs_humans::c082_the_last_meow::ID,
        "fragment:stinkyscape-balance-changes-ii",
        crate::scripts::felinors_vs_humans::c082_the_last_meow::script_before_6510,
    ),
    // R6510009.
    (
        crate::scripts::stinkyscape::c050_beam_v3::ID,
        "fragment:stinkyscape-balance-changes-ii",
        crate::scripts::stinkyscape::c050_beam_v3::script_before_6510,
    ),
    (
        crate::scripts::stinkyscape::c054_beam_v4::ID,
        "fragment:stinkyscape-balance-changes-ii",
        crate::scripts::stinkyscape::c054_beam_v4::script_before_6510,
    ),
    (
        crate::scripts::stinkyscape::c058_beam_v5::ID,
        "fragment:stinkyscape-balance-changes-ii",
        crate::scripts::stinkyscape::c058_beam_v5::script_before_6510,
    ),
    // R6510010.
    (
        crate::scripts::training_grounds::c050_glowy_jelly_bean::ID,
        "fragment:stinkyscape-balance-changes-ii",
        crate::scripts::training_grounds::c050_glowy_jelly_bean::script_before_6510,
    ),
    // R6510000.
    (
        crate::scripts::stinkyscape_plus_plus::c021_hydrax::ID,
        "fragment:stinkyscape-balance-changes-ii",
        crate::scripts::stinkyscape_plus_plus::c021_hydrax::script_before_6510,
    ),
    // R6510011.
    (
        crate::scripts::core::c026_glowy_jelly_bean::ID,
        "fragment:stinkyscape-balance-changes-ii",
        glowy_jelly_bean_before_6510,
    ),
    // R6510012.
    (
        crate::scripts::stinkyscape_plus::c157_phantom_shipyard::ID,
        "fragment:stinkyscape-balance-changes-ii",
        phantom_shipyard_before_6510,
    ),
    // #7203 (R767000), R7203002, R7203003, R7203004.
    (
        crate::scripts::felinors_vs_humans::c083_maomao::ID,
        "fragment:stinkyscape-balance-changes-iii",
        crate::scripts::felinors_vs_humans::c083_maomao::script_before_7203,
    ),
    (
        crate::scripts::stinkyscape_plus::c153_noxious_rounds::ID,
        "fragment:stinkyscape-balance-changes-iii",
        crate::scripts::stinkyscape_plus::c153_noxious_rounds::script_before_7203,
    ),
    (
        crate::scripts::stinkyscape::c053_flak_v3::ID,
        "fragment:stinkyscape-balance-changes-iii",
        crate::scripts::stinkyscape::c053_flak_v3::script_before_7203,
    ),
    (
        crate::scripts::stinkyscape::c057_flak_v4::ID,
        "fragment:stinkyscape-balance-changes-iii",
        crate::scripts::stinkyscape::c057_flak_v4::script_before_7203,
    ),
    (
        crate::scripts::stinkyscape::c061_flak_v5::ID,
        "fragment:stinkyscape-balance-changes-iii",
        crate::scripts::stinkyscape::c061_flak_v5::script_before_7203,
    ),
    (
        crate::scripts::core::c091_fed_fauci::ID,
        "fragment:stinkyscape-balance-changes-iii",
        crate::scripts::core::c091_fed_fauci::script_before_7203,
    ),
    // #7203's second part (R767000), R7203006 to R7203012.
    (
        crate::scripts::stinkyscape::c089_spice::ID,
        "fragment:stinkyscape-balance-changes-iii-part-2",
        crate::scripts::stinkyscape::c089_spice::script_before_7203,
    ),
    (
        crate::scripts::felinors_vs_humans::c093_twin_tyrant::ID,
        "fragment:stinkyscape-balance-changes-iii-part-2",
        crate::scripts::felinors_vs_humans::c093_twin_tyrant::script_before_7203,
    ),
    (
        crate::scripts::core::c095_call_to_chaos::ID,
        "fragment:stinkyscape-balance-changes-iii-part-2",
        crate::scripts::core::c095_call_to_chaos::script_before_7203,
    ),
    (
        crate::scripts::stinkyscape::c173_abandoned_spice_tower::ID,
        "fragment:stinkyscape-balance-changes-iii-part-2",
        crate::scripts::stinkyscape::c173_abandoned_spice_tower::script_before_7203,
    ),
    (
        crate::scripts::stinkyscape_plus::c097_selective_enrollment::ID,
        "fragment:stinkyscape-balance-changes-iii-part-2",
        crate::scripts::stinkyscape_plus::c097_selective_enrollment::script_before_7203,
    ),
    (
        crate::scripts::core::c052_silly_silas::ID,
        "fragment:stinkyscape-balance-changes-iii-part-2",
        crate::scripts::core::c052_silly_silas::script_before_7203,
    ),
    (
        crate::scripts::stinkyscape_plus_plus::c015_strip_miner_mk4::ID,
        "fragment:stinkyscape-balance-changes-iii-part-2",
        crate::scripts::stinkyscape_plus_plus::c015_strip_miner_mk4::script_before_7203,
    ),
    (
        crate::scripts::stinkyscape_plus_plus::c016_strip_miner_mk5::ID,
        "fragment:stinkyscape-balance-changes-iii-part-2",
        crate::scripts::stinkyscape_plus_plus::c016_strip_miner_mk5::script_before_7203,
    ),
    // #7203's third part (R767000), R7203030 and R7203031.
    (
        crate::scripts::stinkyscape_plus_plus::c017_ice_miner_mk4::ID,
        "fragment:balance-changes-iii-cooldown-trade-tribute",
        crate::scripts::stinkyscape_plus_plus::c017_ice_miner_mk4::script_before_7203,
    ),
    (
        crate::scripts::stinkyscape_plus_plus::c018_ice_miner_mk5::ID,
        "fragment:balance-changes-iii-cooldown-trade-tribute",
        crate::scripts::stinkyscape_plus_plus::c018_ice_miner_mk5::script_before_7203,
    ),
    (
        crate::scripts::classic::c060_pile_on::ID,
        "fragment:balance-changes-iii-cooldown-trade-tribute",
        crate::scripts::classic::c060_pile_on::script_before_7203,
    ),
    // #7203's fourth part (R767000), R7203032.
    (
        c086_prototype_x2::ID,
        "fragment:prototype-x2-tribute-x",
        c086_prototype_x2::script_before_7203,
    ),
    // R7373000.
    (
        crate::scripts::stinkyscape::c144_prepare_for_liftoff::ID,
        "fragment:prepare-for-liftoff-reveals-only-when-a-starship-piece-dies",
        prepare_for_liftoff_before_7373,
    ),
    // R7407000.
    (
        crate::scripts::classic_plus::c027_zephrys_zealotism::ID,
        "fragment:zephrys-zealotism-deals-only-cards-its-caster-can-play",
        crate::scripts::classic_plus::c027_zephrys_zealotism::script_before_7407,
    ), // R767000, R7619000.
    (
        crate::scripts::classic_plus::c049_jay_fungus::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::classic_plus::c049_jay_fungus::script_before_7619,
    ),
    (
        crate::scripts::core::c042_eugenics::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::core::c042_eugenics::script_before_7619,
    ),
    (
        crate::scripts::felinors_vs_humans::c068_closeted_commentator::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::felinors_vs_humans::c068_closeted_commentator::script_before_7619,
    ),
    (
        crate::scripts::felinors_vs_humans::c111_vicious_fledgeling::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::felinors_vs_humans::c111_vicious_fledgeling::script_before_7619,
    ),
    (
        crate::scripts::felinors_vs_humans::c145_evolutionary_loop::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::felinors_vs_humans::c145_evolutionary_loop::script_before_7619,
    ),
    (
        crate::scripts::infinite_assault::c112_evolutionary_loop::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::infinite_assault::c112_evolutionary_loop::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape::c091_the_propagations_wasp::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape::c091_the_propagations_wasp::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape::c092_the_propagations_hornet::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape::c092_the_propagations_hornet::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::c002_lone_drifter::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::c002_lone_drifter::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::c003_high_evolutionary::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::c003_high_evolutionary::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::c006_2_stinky_cheese::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::c006_2_stinky_cheese::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::c027_gargantuar::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::c027_gargantuar::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::c075_j_lease_s_space_ex_plorer::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::c075_j_lease_s_space_ex_plorer::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::c083_offworld_replicant::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::c083_offworld_replicant::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::c086_astrophage::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::c086_astrophage::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::c087_frontier_flora::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::c087_frontier_flora::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::c088_colony_watcher::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::c088_colony_watcher::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::c092_crystalline_chiton::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::c092_crystalline_chiton::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::c093_recessive_replicators::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::c093_recessive_replicators::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::c101_a_wee_whelp::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::c101_a_wee_whelp::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::c142_2_swarm_golem::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::c142_2_swarm_golem::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::c142_call_to_chaos_mindustrial_swarm_edition::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::c142_call_to_chaos_mindustrial_swarm_edition::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::c161_space_invader::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::c161_space_invader::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::c163_accelerationist::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::c163_accelerationist::script_before_7619,
    ),
    (
        crate::scripts::stinkyscape_plus::t_ai_05::ID,
        "fragment:remove-evolve-and-the-swarm-tag",
        crate::scripts::stinkyscape_plus::t_ai_05::script_before_7619,
    ),
    (
        crate::scripts::felinors_vs_humans::c016_1_travertine_stack::ID,
        "fragment:vainglorious-mechanics-on-shipped-cards",
        crate::scripts::felinors_vs_humans::c016_1_travertine_stack::script_before_7760,
    ),
    // #7368: its label and prompt read a literal 2.
    (
        crate::scripts::stinkyscape_plus::c029_grinder_veteran::ID,
        "fragment:mass-driver-and-grinder-veteran-name-their-tuned-counts",
        crate::scripts::stinkyscape_plus::c029_grinder_veteran::script_before_7368,
    ),
    // #7368 (R7368000): Burns kept as they were before the sum.
    (
        crate::scripts::stinkyscape_plus::c133_3_fortnith::ID,
        "fragment:automa-fusions-burn-their-two-cards-current-sum",
        crate::scripts::stinkyscape_plus::c133_3_fortnith::script_before_7368,
    ),
    (
        crate::scripts::stinkyscape_plus::c133_4_sceptumbra::ID,
        "fragment:automa-fusions-burn-their-two-cards-current-sum",
        crate::scripts::stinkyscape_plus::c133_4_sceptumbra::script_before_7368,
    ),
    (
        crate::scripts::stinkyscape_plus::c133_5_reignclipse::ID,
        "fragment:automa-fusions-burn-their-two-cards-current-sum",
        crate::scripts::stinkyscape_plus::c133_5_reignclipse::script_before_7368,
    ),
    // #7368 (R7368001): Cold Sun holding Beam mk4.
    (
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::ID,
        "fragment:cold-sun-holds-beam-mk5",
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::script_before_7368,
    ),
    (
        crate::scripts::stinkyscape_plus::c155_the_far_vagabond::ID,
        "fragment:cold-sun-holds-beam-mk5",
        crate::scripts::stinkyscape_plus::c155_the_far_vagabond::script_before_7368,
    ),
    // #7203 (R7203020): the twenty's loadouts before eight hulls gained Stinkyscape+ pieces.
    (
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::ID,
        "fragment:terminus-starships-gain-stinkyscape-plus-pieces",
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::script_before_7203,
    ),
    (
        crate::scripts::stinkyscape_plus::c155_the_far_vagabond::ID,
        "fragment:terminus-starships-gain-stinkyscape-plus-pieces",
        crate::scripts::stinkyscape_plus::c155_the_far_vagabond::script_before_7203,
    ),
    // #8190 (R8190001, R8190002, R8190006): the scripts before their rare rolls.
    (
        crate::scripts::felinors_vs_humans::c057_3_felinor_companion::ID,
        "fragment:six-rare-rolls",
        crate::scripts::felinors_vs_humans::c057_3_felinor_companion::script_kept_8190,
    ),
    (
        crate::scripts::stinkyscape::c147_2_wardrum_blob::ID,
        "fragment:six-rare-rolls",
        crate::scripts::stinkyscape::c147_2_wardrum_blob::script_kept_8190,
    ),
    (
        crate::scripts::meditative::c039_1_auspicious_rock::ID,
        "fragment:six-rare-rolls",
        crate::scripts::meditative::c039_1_auspicious_rock::script_kept_8190,
    ),
    // #7905 (R7905000): Black Hole passing Dormant piles by.
    (
        c077_black_hole::ID,
        "fragment:black-hole-keeps-its-lane-s-zones-in-line-and-swallows",
        c077_black_hole::script_kept_7905,
    ),
    // #7867 Stinkyscape++ Balance Changes V (R7867000 to R7867006).
    (
        crate::scripts::stinkyscape::c006_tylannt::ID,
        "fragment:stinkyscape-balance-changes-v",
        crate::scripts::stinkyscape::c006_tylannt::script_before_balance_v,
    ),
    (
        crate::scripts::felinors_vs_humans::c071_felinor_reanimator::ID,
        "fragment:stinkyscape-balance-changes-v",
        crate::scripts::felinors_vs_humans::c071_felinor_reanimator::script_before_balance_v,
    ),
    (
        crate::scripts::stinkyscape_plus::c044_blast_compound::ID,
        "fragment:stinkyscape-balance-changes-v",
        crate::scripts::stinkyscape_plus::c044_blast_compound::script_before_balance_v,
    ),
    (
        crate::scripts::stinkyscape_plus::c045_surge_alloy::ID,
        "fragment:stinkyscape-balance-changes-v",
        crate::scripts::stinkyscape_plus::c045_surge_alloy::script_before_balance_v,
    ),
    (
        crate::scripts::stinkyscape_plus::c046_phase_fabric::ID,
        "fragment:stinkyscape-balance-changes-v",
        crate::scripts::stinkyscape_plus::c046_phase_fabric::script_before_balance_v,
    ),
    (
        crate::scripts::stinkyscape_plus::c047_plastanium::ID,
        "fragment:stinkyscape-balance-changes-v",
        crate::scripts::stinkyscape_plus::c047_plastanium::script_before_balance_v,
    ),
    (
        crate::scripts::stinkyscape_plus::c048_thorium::ID,
        "fragment:stinkyscape-balance-changes-v",
        crate::scripts::stinkyscape_plus::c048_thorium::script_before_balance_v,
    ),
    (
        crate::scripts::stinkyscape_plus::c049_metaglass::ID,
        "fragment:stinkyscape-balance-changes-v",
        crate::scripts::stinkyscape_plus::c049_metaglass::script_before_balance_v,
    ),
    (
        crate::scripts::stinkyscape_plus::c050_graphite::ID,
        "fragment:stinkyscape-balance-changes-v",
        crate::scripts::stinkyscape_plus::c050_graphite::script_before_balance_v,
    ),
    (
        crate::scripts::stinkyscape::c102_book_of_nono_words::ID,
        "fragment:stinkyscape-balance-changes-v",
        crate::scripts::stinkyscape::c102_book_of_nono_words::script_before_balance_v,
    ),
    (
        crate::scripts::stinkyscape_plus::c025_snom_bunny::ID,
        "fragment:stinkyscape-balance-changes-v",
        crate::scripts::stinkyscape_plus::c025_snom_bunny::script_before_balance_v,
    ),
    (
        crate::scripts::stinkyscape::c142_jade_launcher::ID,
        "fragment:stinkyscape-balance-changes-v",
        crate::scripts::stinkyscape::c142_jade_launcher::script_before_balance_v,
    ), // #8389 (R8389000 to R8389010): Vainglorious Balance Changes I.
    (
        crate::scripts::stinkyscape::c130_jlockeeds_starship_retrofitting_program::ID,
        "fragment:vainglorious-balance-changes-i",
        crate::scripts::stinkyscape::c130_jlockeeds_starship_retrofitting_program::script_before_balance_vg_i,
    ),
    (
        crate::scripts::stinkyscape_plus::c007_churnwalker::ID,
        "fragment:vainglorious-balance-changes-i",
        crate::scripts::stinkyscape_plus::c007_churnwalker::script_before_balance_vg_i,
    ),
    (
        crate::scripts::vainglorious::c061_churnwalker::ID,
        "fragment:vainglorious-balance-changes-i",
        crate::scripts::vainglorious::c061_churnwalker::script_before_balance_vg_i,
    ),
    (
        crate::scripts::vainglorious::c069_yates::ID,
        "fragment:vainglorious-balance-changes-i",
        crate::scripts::vainglorious::c069_yates::script_before_balance_vg_i,
    ),
    (
        crate::scripts::vainglorious::c087_1_reforger::ID,
        "fragment:vainglorious-balance-changes-i",
        crate::scripts::vainglorious::c087_1_reforger::script_before_balance_vg_i,
    ),
    (
        crate::scripts::vainglorious::c161_ocean_tracenami::ID,
        "fragment:vainglorious-balance-changes-i",
        crate::scripts::vainglorious::c161_ocean_tracenami::script_before_balance_vg_i,
    ),
    (
        crate::scripts::vainglorious::c162_joule::ID,
        "fragment:vainglorious-balance-changes-i",
        crate::scripts::vainglorious::c162_joule::script_before_balance_vg_i,
    ),
    (
        crate::scripts::vainglorious::c165_roll_lock_mid::ID,
        "fragment:vainglorious-balance-changes-i",
        crate::scripts::vainglorious::c165_roll_lock_mid::script_before_balance_vg_i,
    ),
    (
        crate::scripts::vainglorious::c190_deal_with_the_devil::ID,
        "fragment:vainglorious-balance-changes-i",
        crate::scripts::vainglorious::c190_deal_with_the_devil::script_before_balance_vg_i,
    ),
    (
        crate::scripts::vainglorious::c191_vain_crystal::ID,
        "fragment:vainglorious-balance-changes-i",
        crate::scripts::vainglorious::c191_vain_crystal::script_before_balance_vg_i,
    ), // #8487 (R8487000): Tempo Discard's discard reads its Lucky.
    (
        crate::scripts::vainglorious::c197_tempo_discard::ID,
        "fragment:radiant-tempo-discard-s-lucky-2-rerolls-its-random-discard",
        crate::scripts::vainglorious::c197_tempo_discard::script_before_lucky_discard,
    ),
    // #8341 Stinkyscape++ Balance Changes VI (R8341000 to R8341010).
    (
        crate::scripts::classic::c035_prep::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::classic::c035_prep::script_before_balance_vi,
    ),
    (
        crate::scripts::classic::c042_transmutable_toxins::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::classic::c042_transmutable_toxins::script_before_balance_vi,
    ),
    (
        crate::scripts::classic_plus::c034_memory_leak::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::classic_plus::c034_memory_leak::script_before_balance_vi,
    ),
    (
        crate::scripts::classic_plus::c040_appropriations::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::classic_plus::c040_appropriations::script_before_balance_vi,
    ),
    (
        crate::scripts::classic_plus::c073_call_to_chaos_classic_edition::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::classic_plus::c073_call_to_chaos_classic_edition::script_before_balance_vi,
    ),
    (
        crate::scripts::core::c099_craft_a_card::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::core::c099_craft_a_card::script_before_balance_vi,
    ),
    (
        crate::scripts::felinors_vs_humans::c029_book_of_legends::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::felinors_vs_humans::c029_book_of_legends::script_before_balance_vi,
    ),
    (
        crate::scripts::felinors_vs_humans::c083_maomao::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::felinors_vs_humans::c083_maomao::script_before_balance_vi,
    ),
    (
        crate::scripts::felinors_vs_humans::c138_burning_ambition::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::felinors_vs_humans::c138_burning_ambition::script_before_balance_vi,
    ),
    // R7239000: through v0.8.5i it declared no `times`, which the same script reads with its fallback.
    (
        crate::scripts::felinors_vs_humans::c154_patch_tuesday_exploit::ID,
        "v0.8.5i",
        crate::scripts::felinors_vs_humans::c154_patch_tuesday_exploit::script_before_balance_vi,
    ),
    (
        crate::scripts::felinors_vs_humans::c154_patch_tuesday_exploit::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::felinors_vs_humans::c154_patch_tuesday_exploit::script_before_balance_vi,
    ),
    (
        crate::scripts::meditative::c043_cn_jade_market::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::meditative::c043_cn_jade_market::script_before_balance_vi,
    ),
    (
        crate::scripts::meditative_plus::c003_wondrous_wand::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::meditative_plus::c003_wondrous_wand::script_before_balance_vi,
    ),
    (
        crate::scripts::meditative_plus::c004_supply_drop::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::meditative_plus::c004_supply_drop::script_before_balance_vi,
    ),
    (
        crate::scripts::meditative_plus::c009_magic_amplifier::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::meditative_plus::c009_magic_amplifier::script_before_balance_vi,
    ),
    (
        crate::scripts::meditative_plus::c014_potion_pouch::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::meditative_plus::c014_potion_pouch::script_before_balance_vi,
    ),
    (
        crate::scripts::meditative_plus::c015_book_of_potions::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::meditative_plus::c015_book_of_potions::script_before_balance_vi,
    ),
    (
        crate::scripts::meditative_plus::c024_bob_wisconsins_strongest_soldier::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::meditative_plus::c024_bob_wisconsins_strongest_soldier::script_before_balance_vi,
    ),
    (
        crate::scripts::stinkyscape::c129_jlockeeds_missile_pod::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::stinkyscape::c129_jlockeeds_missile_pod::script_before_balance_vi,
    ),
    (
        crate::scripts::stinkyscape_plus::c057_phase_weaver::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::stinkyscape_plus::c057_phase_weaver::script_before_balance_vi,
    ),
    (
        crate::scripts::stinkyscape_plus::c064_surge_wall::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::stinkyscape_plus::c064_surge_wall::script_before_balance_vi,
    ),
    (
        crate::scripts::stinkyscape_plus::c065_thorium_wall::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::stinkyscape_plus::c065_thorium_wall::script_before_balance_vi,
    ),
    (
        crate::scripts::stinkyscape_plus::c066_plastanium_wall::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::stinkyscape_plus::c066_plastanium_wall::script_before_balance_vi,
    ),
    (
        crate::scripts::stinkyscape_plus::c067_phase_wall::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::stinkyscape_plus::c067_phase_wall::script_before_balance_vi,
    ),
    (
        crate::scripts::stinkyscape_plus::c150_scorching_rounds::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::stinkyscape_plus::c150_scorching_rounds::script_before_balance_vi,
    ),
    (
        crate::scripts::stinkyscape_plus_plus::c016_strip_miner_mk5::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::stinkyscape_plus_plus::c016_strip_miner_mk5::script_before_balance_vi,
    ),
    (
        crate::scripts::training_grounds::c013_explosive_runes::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::training_grounds::c013_explosive_runes::script_before_balance_vi,
    ),
    (
        crate::scripts::training_grounds::c025_trigor::ID,
        "fragment:stinkyscape-balance-changes-vi",
        crate::scripts::training_grounds::c025_trigor::script_before_balance_vi,
    ),
    // #8566 Vainglorious Balance Changes II (R8566000 to R8566019).
    (
        crate::scripts::classic::c058_common_resources::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::classic::c058_common_resources::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::classic::c065_ace_in_the_hole::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::classic::c065_ace_in_the_hole::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::classic::c078_mutate_spell::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::classic::c078_mutate_spell::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::core::c001_big_d_fender::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::core::c001_big_d_fender::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::core::c076_field_of_dreams::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::core::c076_field_of_dreams::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::core::c077_professor_curvature::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::core::c077_professor_curvature::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::felinors_vs_humans::c003_kys_pocket_galaxy::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::felinors_vs_humans::c003_kys_pocket_galaxy::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::felinors_vs_humans::c127_glitch_specter::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::felinors_vs_humans::c127_glitch_specter::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::felinors_vs_humans::c139_callback::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::felinors_vs_humans::c139_callback::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::felinors_vs_humans::c142_core_dump::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::felinors_vs_humans::c142_core_dump::script_before_balance_vg_ii,
    ),
    // #8817 (R8817000): a copy of a dead X/X token was its printed 0/0.
    (
        crate::scripts::felinors_vs_humans::c133_redundant_copy::ID,
        "fragment:a-copy-of-a-dead-x-x-token-keeps-its-x-x",
        crate::scripts::felinors_vs_humans::c133_redundant_copy::script_before_8817,
    ),
    (
        crate::scripts::felinors_vs_humans::c142_core_dump::ID,
        "fragment:a-copy-of-a-dead-x-x-token-keeps-its-x-x",
        crate::scripts::felinors_vs_humans::c142_core_dump::script_before_8817,
    ),
    // R7239000: through v0.8.5i it declared no `units`, which the same script reads with its fallback.
    (
        crate::scripts::felinors_vs_humans::c180_rollback_point::ID,
        "v0.8.5i",
        crate::scripts::felinors_vs_humans::c180_rollback_point::script_before_8817,
    ),
    (
        crate::scripts::felinors_vs_humans::c180_rollback_point::ID,
        "fragment:a-copy-of-a-dead-x-x-token-keeps-its-x-x",
        crate::scripts::felinors_vs_humans::c180_rollback_point::script_before_8817,
    ),
    (
        crate::scripts::stinkyscape_plus::c093_recessive_replicators::ID,
        "fragment:a-copy-of-a-dead-x-x-token-keeps-its-x-x",
        crate::scripts::stinkyscape_plus::c093_recessive_replicators::script_before_8817,
    ),
    (
        crate::scripts::classic_plus::c012_8_frostspatula::ID,
        "fragment:a-copy-of-a-dead-x-x-token-keeps-its-x-x",
        crate::scripts::classic_plus::c012_8_frostspatula::script_before_8817,
    ),
    (
        crate::scripts::vainglorious::c203_snom_bunny_water::ID,
        "fragment:a-copy-of-a-dead-x-x-token-keeps-its-x-x",
        crate::scripts::vainglorious::c203_snom_bunny_water::script_before_8817,
    ),
    (
        crate::scripts::felinors_vs_humans::c160_rate_limiter::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::felinors_vs_humans::c160_rate_limiter::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::felinors_vs_humans::c170_checkpoint_daemon::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::felinors_vs_humans::c170_checkpoint_daemon::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::felinors_vs_humans::c175_ouroboros_engine::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::felinors_vs_humans::c175_ouroboros_engine::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::meditative::c044_cn_jade_well::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::meditative::c044_cn_jade_well::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::meditative_plus::c001_5_star_chart::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::meditative_plus::c001_5_star_chart::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::stinkyscape::c006_tylannt::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::stinkyscape::c006_tylannt::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::stinkyscape::c022_gatinsir::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::stinkyscape::c022_gatinsir::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::stinkyscape::c044_great_paperclip_theory::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::stinkyscape::c044_great_paperclip_theory::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::stinkyscape::c121_system_schematic::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::stinkyscape::c121_system_schematic::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::stinkyscape::c148_alteran_reach::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::stinkyscape::c148_alteran_reach::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::stinkyscape_plus::c063_overdrive_dome::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::stinkyscape_plus::c063_overdrive_dome::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::training_grounds::c025_trigor::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::training_grounds::c025_trigor::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::training_grounds::c028_occidental::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::training_grounds::c028_occidental::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::vainglorious::c081_1_mimicked_frost_lich::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::vainglorious::c081_1_mimicked_frost_lich::script_before_balance_vg_ii,
    ),
    (
        // R767000: v0.9.0 and v0.9.0b printed no `minAttack` (it reads 5 by default), so they get an entry of
        // their own, the same script.
        crate::scripts::vainglorious::c081_3_mimicked_shadowreaper::ID,
        "v0.9.0b",
        crate::scripts::vainglorious::c081_3_mimicked_shadowreaper::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::vainglorious::c081_3_mimicked_shadowreaper::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::vainglorious::c081_3_mimicked_shadowreaper::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::vainglorious::c081_4_mimicked_the_hollow::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::vainglorious::c081_4_mimicked_the_hollow::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::vainglorious::c081_5_mimicked_bloodreaver::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::vainglorious::c081_5_mimicked_bloodreaver::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::vainglorious::c100_street_magician::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::vainglorious::c100_street_magician::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::vainglorious::c120_rivershop::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::vainglorious::c120_rivershop::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::vainglorious::c148_gold_miner::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::vainglorious::c148_gold_miner::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::vainglorious::c190_deal_with_the_devil::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::vainglorious::c190_deal_with_the_devil::script_before_balance_vg_ii,
    ),
    (
        crate::scripts::vainglorious::c200_in_pursuit_of_arcane_dust::ID,
        "fragment:vainglorious-balance-changes-ii",
        crate::scripts::vainglorious::c200_in_pursuit_of_arcane_dust::script_before_balance_vg_ii,
    ),
    // R767000, R8782000.
    (
        crate::scripts::vainglorious::c062_alternating_current::ID,
        "fragment:alternating-current-no-longer-pays-out-for-a-unit-that-can-t",
        alternating_current_before_8782,
    ),
    // #8819 (R5865852).
    (
        crate::scripts::vainglorious::c072_ringo::ID,
        "fragment:storm-crown-s-and-tension-bow-s-first-attack-bonus-ends-with",
        crate::scripts::vainglorious::c072_ringo::script_before_8819,
    ),
    (
        crate::scripts::vainglorious::c150_munion_seed::ID,
        "fragment:a-buffed-munion-seed-grows-in-your-hand-by-the-number-on-its",
        crate::scripts::vainglorious::c150_munion_seed::script_before_8906,
    ),
    // R767000: issue #8846.
    (
        crate::scripts::classic_plus::c065_5_mythic_grape::ID,
        "fragment:vainglorious-balance-changes-iii",
        || mythic_grape_before_10343(true),
    ),
    (
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::ID,
        "fragment:vainglorious-balance-changes-iii",
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::script_before_8846,
    ),
    (
        crate::scripts::stinkyscape_plus::c082_endless_expedition::ID,
        "fragment:vainglorious-balance-changes-iii",
        crate::scripts::stinkyscape_plus::c082_endless_expedition::script_before_8846,
    ),
    (
        crate::scripts::training_grounds::c049_reoccurring_dream::ID,
        "fragment:vainglorious-balance-changes-iii",
        crate::scripts::training_grounds::c049_reoccurring_dream::script_before_8846,
    ),
    (
        crate::scripts::vainglorious::c078_1_blastcrystal_potion::ID,
        "fragment:vainglorious-balance-changes-iii",
        crate::scripts::vainglorious::c078_1_blastcrystal_potion::script_before_8846,
    ),
    (
        crate::scripts::vainglorious::c106_lyra::ID,
        "fragment:vainglorious-balance-changes-iii",
        crate::scripts::vainglorious::c106_lyra::script_before_8846,
    ),
    // R767000, R8972000: "your Units" auras that reached every card of their controller.
    (
        crate::scripts::vainglorious::c007_metal_jacket::ID,
        "fragment:auras-that-say-your-units-have-reach-your-units-only",
        metal_jacket_before_8972,
    ),
    (
        crate::scripts::vainglorious::c008_aegis::ID,
        "fragment:auras-that-say-your-units-have-reach-your-units-only",
        aegis_before_8972,
    ),
    (
        crate::scripts::vainglorious::c020_book_of_eulogies::ID,
        "fragment:auras-that-say-your-units-have-reach-your-units-only",
        book_of_eulogies_before_8972,
    ),
    (
        crate::scripts::vainglorious::c024_breaking_point::ID,
        "fragment:auras-that-say-your-units-have-reach-your-units-only",
        breaking_point_before_8972,
    ),
    (
        crate::scripts::vainglorious::c025_tornado_trigger::ID,
        "fragment:auras-that-say-your-units-have-reach-your-units-only",
        tornado_trigger_before_8972,
    ),
    (
        crate::scripts::vainglorious::c026_tyrants_monocle::ID,
        "fragment:auras-that-say-your-units-have-reach-your-units-only",
        tyrants_monocle_before_8972,
    ),
    (
        crate::scripts::vainglorious::c027_lucky_strike::ID,
        "fragment:auras-that-say-your-units-have-reach-your-units-only",
        lucky_strike_before_8972,
    ),
    (
        crate::scripts::vainglorious::c029_serpent_mask::ID,
        "fragment:auras-that-say-your-units-have-reach-your-units-only",
        serpent_mask_before_8972,
    ),
    (
        crate::scripts::vainglorious::c092_weapon_infusion::ID,
        "fragment:auras-that-say-your-units-have-reach-your-units-only",
        weapon_infusion_before_8972,
    ),
    (
        crate::scripts::vainglorious::c131_brazen_billy::ID,
        "fragment:auras-that-say-your-units-have-reach-your-units-only",
        brazen_billy_before_8972,
    ),
    (
        crate::scripts::classic::c090_in_too_deep::ID,
        "fragment:auras-that-say-your-units-have-reach-your-units-only",
        in_too_deep_before_8972,
    ),
    // #8820; no `params` through v0.9.0b.
    (
        crate::scripts::vainglorious::c018_celeste::ID,
        "v0.9.0b",
        celeste_before_8820,
    ),
    (
        crate::scripts::vainglorious::c162_joule::ID,
        "v0.9.0b",
        crate::scripts::vainglorious::c162_joule::script_before_8820,
    ),
    (
        crate::scripts::vainglorious::c018_celeste::ID,
        "fragment:joule-s-blast-celeste-s-fallen-star-and-thieves-gloves-meet",
        celeste_before_8820,
    ),
    (
        crate::scripts::vainglorious::c030_thieves_gloves::ID,
        "fragment:joule-s-blast-celeste-s-fallen-star-and-thieves-gloves-meet",
        thieves_gloves_before_8820,
    ),
    (
        crate::scripts::vainglorious::c162_joule::ID,
        "fragment:joule-s-blast-celeste-s-fallen-star-and-thieves-gloves-meet",
        crate::scripts::vainglorious::c162_joule::script_before_8820,
    ),
    // #8974 (R8974000, R8974001).
    (
        crate::scripts::vainglorious::c121_cull::ID,
        "fragment:sovereigns-rise-and-halcyon-fold-summon-every-card-that-fits",
        cull_before_8974,
    ),
    (
        crate::scripts::vainglorious::c187_halcyon_fold::ID,
        "fragment:sovereigns-rise-and-halcyon-fold-summon-every-card-that-fits",
        halcyon_fold_before_8974,
    ),
    (
        crate::scripts::vainglorious::c219_sovereigns_rise::ID,
        "fragment:sovereigns-rise-and-halcyon-fold-summon-every-card-that-fits",
        sovereigns_rise_before_8974,
    ),
    // #8973; the engine's half is `COPIES_KEEP_NUMBERS_KEY`'s.
    (
        crate::scripts::vainglorious::c093_crystal_infusion::ID,
        COPIES_KEEP_NUMBERS_KEY,
        crate::scripts::vainglorious::c093_crystal_infusion::script_before_8973,
    ),
    // R767000, R8975000: the five cards that read a GIGA in one lane.
    (
        crate::scripts::training_grounds::c021_flame_tongue_totem::ID,
        "fragment:flame-tongue-totem-felinor-feelings-jungle-loser-manifestor",
        flame_tongue_totem_before_8975,
    ),
    (
        crate::scripts::classic::c032_felinor_feelings::ID,
        "fragment:flame-tongue-totem-felinor-feelings-jungle-loser-manifestor",
        felinor_feelings_before_8975,
    ),
    (
        crate::scripts::classic_plus::c019_2_jungle_loser::ID,
        "fragment:flame-tongue-totem-felinor-feelings-jungle-loser-manifestor",
        jungle_loser_before_8975,
    ),
    (
        crate::scripts::felinors_vs_humans::c046_manifestor::ID,
        "fragment:flame-tongue-totem-felinor-feelings-jungle-loser-manifestor",
        manifestor_before_8975,
    ),
    (
        crate::scripts::vainglorious::c196_certified_throwcon::ID,
        "fragment:flame-tongue-totem-felinor-feelings-jungle-loser-manifestor",
        certified_throwcon_before_8975,
    ),
    // R767000, R8905000: the seven cards as they were before #8905.
    // VG #105 and #202 declared their numbers from v0.9.0c: a second row each.
    (
        crate::scripts::vainglorious::c105_high_rolling_initiate::ID,
        "v0.9.0b",
        high_rolling_initiate_before_8905,
    ),
    (
        crate::scripts::vainglorious::c202_paper_weights::ID,
        "v0.9.0b",
        paper_weights_before_8905,
    ),
    (
        crate::scripts::meditative::c021_api_key_fishing::ID,
        "fragment:api-key-fishing-reoccurring-dream-and-selective-breeding",
        api_key_fishing_before_8905,
    ),
    (
        c023_reoccurring_dream::ID,
        "fragment:api-key-fishing-reoccurring-dream-and-selective-breeding",
        reoccurring_dream_before_8905,
    ),
    (
        crate::scripts::training_grounds::c049_reoccurring_dream::ID,
        "fragment:api-key-fishing-reoccurring-dream-and-selective-breeding",
        legacy_reoccurring_dream_before_8905,
    ),
    (
        crate::scripts::core::c042_eugenics::ID,
        "fragment:api-key-fishing-reoccurring-dream-and-selective-breeding",
        selective_breeding_before_8905,
    ),
    (
        crate::scripts::vainglorious::c105_high_rolling_initiate::ID,
        "fragment:api-key-fishing-reoccurring-dream-and-selective-breeding",
        high_rolling_initiate_before_8905,
    ),
    (
        crate::scripts::vainglorious::c170_gachaholics_anonymous::ID,
        "fragment:api-key-fishing-reoccurring-dream-and-selective-breeding",
        gachaholics_anonymous_before_8905,
    ),
    (
        crate::scripts::vainglorious::c202_paper_weights::ID,
        "fragment:api-key-fishing-reoccurring-dream-and-selective-breeding",
        paper_weights_before_8905,
    ),
    (
        // R767000: before issue #8854 the next five declared fewer numbers (each kept script defaults them).
        crate::scripts::felinors_vs_humans::c101_dangerous_variant::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::felinors_vs_humans::c101_dangerous_variant::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c005_dingleberry_droat::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::stinkyscape_plus::c005_dingleberry_droat::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c054_viola::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::vainglorious::c054_viola::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c124_songbird::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::before_9652::songbird_before_9131,
    ),
    (
        crate::scripts::vainglorious::c185_armory::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::vainglorious::c185_armory::script_before_9131,
    ),
    (
        // R767000: v0.9.0 and v0.9.0b declared fewer of the next four's numbers (each reads its printed one by default), so
        // they get an entry of their own, the same script.
        crate::scripts::vainglorious::c044_catherine::ID,
        "v0.9.0b",
        crate::scripts::vainglorious::c044_catherine::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c054_viola::ID,
        "v0.9.0b",
        crate::scripts::vainglorious::c054_viola::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c115_scout_mine::ID,
        "v0.9.0b",
        crate::scripts::vainglorious::c115_scout_mine::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c124_songbird::ID,
        "v0.9.0b",
        crate::before_9652::songbird_before_9131,
    ),
    (
        crate::scripts::classic::c020_the_power_to_punish::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::classic::c020_the_power_to_punish::script_before_9131,
    ),
    (
        crate::scripts::felinors_vs_humans::c101_dangerous_variant::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::felinors_vs_humans::c101_dangerous_variant::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape::c039_the_narcor_project::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape::c039_the_narcor_project::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape::c096_ocean_tsunami::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape::c096_ocean_tsunami::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape::c116_megabase::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape::c116_megabase::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape::c121_system_schematic::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape::c121_system_schematic::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape::c125_jlockeeds_spacerace_propaganda::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape::c125_jlockeeds_spacerace_propaganda::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape::c151_call_to_chaos_scape_edition::ID,
        "fragment:vainglorious-balance-changes-iv",
        scape_before_9131,
    ),
    (
        crate::scripts::stinkyscape::c164_the_syndicate::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape::c164_the_syndicate::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c005_dingleberry_droat::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c005_dingleberry_droat::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c037_scorch::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c037_scorch::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c072_foreshadow::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c072_foreshadow::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c111_mace::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c111_mace::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c112_fortress::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c112_fortress::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c113_scepter::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c113_scepter::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c114_reign::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c114_reign::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c117_zenith::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c117_zenith::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c118_antumbra::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c118_antumbra::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c119_eclipse::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c119_eclipse::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c133_2_macizon::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c133_2_macizon::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c133_3_fortnith::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c133_3_fortnith::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c133_4_sceptumbra::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c133_4_sceptumbra::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c133_5_reignclipse::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c133_5_reignclipse::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c149_flaming_rounds::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c149_flaming_rounds::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c150_scorching_rounds::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c150_scorching_rounds::script_before_9131,
    ),
    (
        crate::scripts::stinkyscape_plus::c152_venomous_rounds::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::stinkyscape_plus::c152_venomous_rounds::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c012_atlas_pauldron::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c012_atlas_pauldron::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c044_catherine::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c044_catherine::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c054_1_harmony_note::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c054_1_harmony_note::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c054_2_discord_note::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c054_2_discord_note::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c054_viola::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c054_viola::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c055_shatterglass::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c055_shatterglass::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c115_scout_mine::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c115_scout_mine::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c120_rivershop::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c120_rivershop::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c124_songbird::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::before_9652::songbird_before_9131,
    ),
    (
        crate::scripts::vainglorious::c126_entrench::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c126_entrench::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c177_malene::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c177_malene::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c185_armory::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c185_armory::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c186_armory_buildout::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c186_armory_buildout::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c190_deal_with_the_devil::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c190_deal_with_the_devil::script_before_9131,
    ),
    // R767000, R7784010, R9305000, R9305001: Radiant Midas passed the backrow by, Radiant Scout Mine took a
    // standing Unit, and Radiant Grumpjaw read a token's printed 0/0.
    (
        crate::scripts::vainglorious::c035_grumpjaw::ID,
        "fragment:radiant-midas-s-touch-scout-mine-and-grumpjaw-do-what-their",
        crate::scripts::vainglorious::c035_grumpjaw::script_before_9305,
    ),
    (
        crate::scripts::vainglorious::c115_scout_mine::ID,
        "fragment:radiant-midas-s-touch-scout-mine-and-grumpjaw-do-what-their",
        scout_mine_before_9305,
    ),
    (
        crate::scripts::vainglorious::c190_deal_with_the_devil::ID,
        "fragment:radiant-midas-s-touch-scout-mine-and-grumpjaw-do-what-their",
        crate::scripts::vainglorious::c190_deal_with_the_devil::script_before_9305,
    ),
    // R767000, R9067000: Radiant Midas's Touch made no later play Radiant, only the permanents its watch reached.
    (
        crate::scripts::vainglorious::c190_deal_with_the_devil::ID,
        "fragment:radiant-midas-s-touch-reaches-the-spells-you-play-later",
        crate::scripts::vainglorious::c190_deal_with_the_devil::script_before_9067,
    ),
    (
        crate::scripts::vainglorious::c191_vain_crystal::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c191_vain_crystal::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c192_call_to_chaos_vain_edition::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c192_call_to_chaos_vain_edition::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c212_boosting_session::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c212_boosting_session::script_before_9131,
    ),
    (
        crate::scripts::vainglorious::c213_ranked_lobby::ID,
        "fragment:vainglorious-balance-changes-iv",
        crate::scripts::vainglorious::c213_ranked_lobby::script_before_9131,
    ),
    // R3541000: before it, Astrophage also gained the points an Immutable Unit refused.
    (
        crate::scripts::stinkyscape_plus::c086_astrophage::ID,
        "fragment:astrophage-gains-only-the-stats-it-really-steals",
        crate::scripts::stinkyscape_plus::c086_astrophage::script_before_9118,
    ),
    // R6510008: before #9117 its watch looked the dead card up, so a dead token never counted.
    (
        crate::scripts::felinors_vs_humans::c082_the_last_meow::ID,
        "fragment:the-last-meow-ends-the-game-when-its-last-token-dies",
        crate::scripts::felinors_vs_humans::c082_the_last_meow::script_before_9117,
    ),
    // R767000, R2179002: traps on a played Unit answered one cast on draw or on discard.
    (
        crate::scripts::core::c041_sheepish::ID,
        "fragment:sheepish-explosive-runes-cognitive-dissonance-and",
        sheepish_before_9116,
    ),
    (
        crate::scripts::training_grounds::c014_explosive_trap::ID,
        "fragment:sheepish-explosive-runes-cognitive-dissonance-and",
        explosive_runes_before_9116,
    ),
    (
        crate::scripts::infinite_assault::c043_cognitive_dissonance::ID,
        "fragment:sheepish-explosive-runes-cognitive-dissonance-and",
        cognitive_dissonance_before_9116,
    ),
    (
        crate::scripts::infinite_assault::c188_overfitting::ID,
        "fragment:sheepish-explosive-runes-cognitive-dissonance-and",
        overfitting_before_9116,
    ),
    // R767000, R9180000: the seven cards as they were before #9180. S #158 declared `stratos` through
    // v0.8.2: a second row.
    (c158_stratos_swarm::ID, "v0.8.2", stratos_swarm_before_9180),
    (
        c081_deadmans_hand::ID,
        "fragment:lucky-works-on-deadmans-hand-book-of-knowledge-stratos-swarm-and-circadian-halfcycler",
        deadmans_hand_before_9180,
    ),
    (
        c024_book_of_knowledge::ID,
        "fragment:lucky-works-on-deadmans-hand-book-of-knowledge-stratos-swarm-and-circadian-halfcycler",
        book_of_knowledge_before_9180,
    ),
    (
        c158_stratos_swarm::ID,
        "fragment:lucky-works-on-deadmans-hand-book-of-knowledge-stratos-swarm-and-circadian-halfcycler",
        stratos_swarm_before_9180,
    ),
    (
        c046_circadian_halfcycler::ID,
        "fragment:lucky-works-on-deadmans-hand-book-of-knowledge-stratos-swarm-and-circadian-halfcycler",
        circadian_halfcycler_before_9180,
    ),
    (
        crate::scripts::vainglorious::c105_high_rolling_initiate::ID,
        "fragment:lucky-works-on-deadmans-hand-book-of-knowledge-stratos-swarm-and-circadian-halfcycler",
        high_rolling_initiate_before_9180,
    ),
    (
        crate::scripts::vainglorious::c170_gachaholics_anonymous::ID,
        "fragment:lucky-works-on-deadmans-hand-book-of-knowledge-stratos-swarm-and-circadian-halfcycler",
        gachaholics_anonymous_before_9180,
    ),
    (
        crate::scripts::vainglorious::c202_paper_weights::ID,
        "fragment:lucky-works-on-deadmans-hand-book-of-knowledge-stratos-swarm-and-circadian-halfcycler",
        paper_weights_before_9180,
    ),
    // R767000: issue #8853, the Radiant pass (R8853000).
    (
        crate::scripts::core::t_sheep::ID,
        "fragment:the-radiant-pass",
        sheep_before_8853,
    ),
    (
        crate::scripts::stinkyscape::c134_felinor_containment_chamber::ID,
        "fragment:the-radiant-pass",
        crate::scripts::stinkyscape::c134_felinor_containment_chamber::script_before_8853,
    ),
    (
        crate::scripts::stinkyscape_plus::c035_scatter::ID,
        "fragment:the-radiant-pass",
        crate::scripts::stinkyscape_plus::c035_scatter::script_before_8853,
    ),
    (
        crate::scripts::infinite_assault::c098_echo_chamber::ID,
        "fragment:the-radiant-pass",
        crate::scripts::infinite_assault::c098_echo_chamber::script_before_8853,
    ),
    (
        crate::scripts::vainglorious::c009_slumbering_husk::ID,
        "fragment:the-radiant-pass",
        crate::scripts::vainglorious::c009_slumbering_husk::script_before_8853,
    ),
    (
        crate::scripts::vainglorious::c038_miho::ID,
        "fragment:the-radiant-pass",
        miho_before_8853,
    ),
    (
        crate::scripts::vainglorious::c072_ringo::ID,
        "fragment:the-radiant-pass",
        crate::scripts::vainglorious::c072_ringo::script_before_8853,
    ),
    (
        crate::scripts::vainglorious::c150_munion_seed::ID,
        "fragment:the-radiant-pass",
        munion_seed_before_8853,
    ),
    (
        crate::scripts::vainglorious::c170_gachaholics_anonymous::ID,
        "fragment:the-radiant-pass",
        crate::scripts::vainglorious::c170_gachaholics_anonymous::script_before_8853,
    ),
    (
        crate::scripts::vainglorious::c194_diamond_hands::ID,
        "fragment:the-radiant-pass",
        diamond_hands_before_8853,
    ),
    // R767000: before issue #8854 these declared fewer numbers (each kept script defaults them).
    (
        crate::scripts::classic_plus::c054_book_of_books::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::classic_plus::c054_book_of_books::script_before_9280,
    ),
    (
        crate::scripts::felinors_vs_humans::c087_bakus_bingeing::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::felinors_vs_humans::c087_bakus_bingeing::script_before_9280,
    ),
    (
        crate::scripts::meditative_plus::c010_medina_grifter::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::meditative_plus::c010_medina_grifter::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape::c026_zolarketh::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::stinkyscape::c026_zolarketh::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape::c080_galaxy::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::stinkyscape::c080_galaxy::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape::c113_a_very_dandy_lad::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::stinkyscape::c113_a_very_dandy_lad::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c021_jlockeed_shredder_12::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::stinkyscape_plus::c021_jlockeed_shredder_12::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c052_airblast_drill::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::stinkyscape_plus::c052_airblast_drill::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c059_mass_driver::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::stinkyscape_plus::c059_mass_driver::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c097_selective_enrollment::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::stinkyscape_plus::c097_selective_enrollment::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c125_omura::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::stinkyscape_plus::c125_omura::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c139_operation_omega::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::stinkyscape_plus::c139_operation_omega::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus_plus::c021_hydrax::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        crate::scripts::stinkyscape_plus_plus::c021_hydrax::script_before_9280,
    ),
    (
        crate::scripts::classic::c013_boots_on_the_ground::ID,
        FIVE_MANA_KEY,
        crate::scripts::classic::c013_boots_on_the_ground::script_before_9280,
    ),
    (
        crate::scripts::classic::c024_book_of_knowledge::ID,
        FIVE_MANA_KEY,
        crate::scripts::classic::c024_book_of_knowledge::script_before_9280,
    ),
    (
        crate::scripts::classic::c090_in_too_deep::ID,
        FIVE_MANA_KEY,
        crate::scripts::classic::c090_in_too_deep::script_before_9280,
    ),
    (
        crate::scripts::classic_plus::c054_book_of_books::ID,
        FIVE_MANA_KEY,
        crate::scripts::classic_plus::c054_book_of_books::script_before_9280,
    ),
    (
        crate::scripts::core::c049_snom_bunny_mind_control::ID,
        FIVE_MANA_KEY,
        crate::scripts::core::c049_snom_bunny_mind_control::script_before_9280,
    ),
    (
        crate::scripts::core::c098_heroic_power::ID,
        FIVE_MANA_KEY,
        crate::scripts::core::c098_heroic_power::script_before_9280,
    ),
    (
        crate::scripts::core::c099_craft_a_card::ID,
        FIVE_MANA_KEY,
        crate::scripts::core::c099_craft_a_card::script_before_9280,
    ),
    (
        crate::scripts::felinors_vs_humans::c002_mother::ID,
        FIVE_MANA_KEY,
        crate::scripts::felinors_vs_humans::c002_mother::script_before_9280,
    ),
    (
        crate::scripts::felinors_vs_humans::c018_villa_d_moneybags::ID,
        FIVE_MANA_KEY,
        crate::scripts::felinors_vs_humans::c018_villa_d_moneybags::script_before_9280,
    ),
    (
        crate::scripts::felinors_vs_humans::c034_half_true_craft_a_card::ID,
        FIVE_MANA_KEY,
        crate::scripts::felinors_vs_humans::c034_half_true_craft_a_card::script_before_9280,
    ),
    (
        crate::scripts::felinors_vs_humans::c040_travel_master_drungar::ID,
        FIVE_MANA_KEY,
        crate::scripts::felinors_vs_humans::c040_travel_master_drungar::script_before_9280,
    ),
    (
        crate::scripts::felinors_vs_humans::c063_s_tier_speciesist::ID,
        FIVE_MANA_KEY,
        crate::scripts::felinors_vs_humans::c063_s_tier_speciesist::script_before_9280,
    ),
    (
        crate::scripts::felinors_vs_humans::c087_bakus_bingeing::ID,
        FIVE_MANA_KEY,
        crate::scripts::felinors_vs_humans::c087_bakus_bingeing::script_before_9280,
    ),
    (
        crate::scripts::felinors_vs_humans::c121_compute_shard::ID,
        FIVE_MANA_KEY,
        crate::scripts::felinors_vs_humans::c121_compute_shard::script_before_9280,
    ),
    // Undeclared numbers through v0.8.5i: the same script on its own (`param_or`).
    (
        crate::scripts::felinors_vs_humans::c163_scrape_the_graveyard::ID,
        "v0.8.5i",
        crate::scripts::felinors_vs_humans::c163_scrape_the_graveyard::script_before_9280,
    ),
    (
        crate::scripts::felinors_vs_humans::c163_scrape_the_graveyard::ID,
        FIVE_MANA_KEY,
        crate::scripts::felinors_vs_humans::c163_scrape_the_graveyard::script_before_9280,
    ),
    (
        crate::scripts::meditative::c004_juicy_kumquat_melon::ID,
        FIVE_MANA_KEY,
        crate::scripts::meditative::c004_juicy_kumquat_melon::script_before_9280,
    ),
    (
        crate::scripts::meditative::c007_introspection::ID,
        FIVE_MANA_KEY,
        crate::scripts::meditative::c007_introspection::script_before_9280,
    ),
    (
        crate::scripts::meditative::c040_feng_shui::ID,
        FIVE_MANA_KEY,
        crate::scripts::meditative::c040_feng_shui::script_before_9280,
    ),
    (
        crate::scripts::meditative::c049_1_yilegpt_unleashed::ID,
        FIVE_MANA_KEY,
        crate::scripts::meditative::c049_1_yilegpt_unleashed::script_before_9280,
    ),
    (
        crate::scripts::meditative_plus::c010_medina_grifter::ID,
        FIVE_MANA_KEY,
        crate::scripts::meditative_plus::c010_medina_grifter::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape::c026_zolarketh::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape::c026_zolarketh::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape::c074_paragon_x::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape::c074_paragon_x::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape::c080_galaxy::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape::c080_galaxy::script_before_9280,
    ),
    // Undeclared numbers through v0.5.9f: the same script on its own (`param_or`).
    (
        crate::scripts::stinkyscape::c085_prototype_x1::ID,
        "v0.5.9f",
        crate::scripts::stinkyscape::c085_prototype_x1::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape::c085_prototype_x1::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape::c085_prototype_x1::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape::c086_prototype_x2::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape::c086_prototype_x2::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape::c096_ocean_tsunami::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape::c096_ocean_tsunami::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape::c109_xxfreshjack::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape::c109_xxfreshjack::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape::c113_a_very_dandy_lad::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape::c113_a_very_dandy_lad::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape::c115_scornboi::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape::c115_scornboi::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape::c148_alteran_reach::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape::c148_alteran_reach::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c017_smoothie::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus::c017_smoothie::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c021_jlockeed_shredder_12::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus::c021_jlockeed_shredder_12::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c025_snom_bunny::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus::c025_snom_bunny::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c052_airblast_drill::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus::c052_airblast_drill::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c059_mass_driver::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus::c059_mass_driver::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c097_selective_enrollment::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus::c097_selective_enrollment::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c114_reign::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus::c114_reign::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c119_eclipse::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus::c119_eclipse::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c123_oct::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus::c123_oct::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c125_omura::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus::c125_omura::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c127_corvus::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus::c127_corvus::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c131_tetrative_reconstructor::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus::c131_tetrative_reconstructor::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c133_5_reignclipse::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus::c133_5_reignclipse::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c139_operation_omega::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus::c139_operation_omega::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus::c160_icarus::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus::c160_icarus::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus_plus::c021_hydrax::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus_plus::c021_hydrax::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus_plus::c036_above_sky_hangar::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus_plus::c036_above_sky_hangar::script_before_9280,
    ),
    (
        crate::scripts::stinkyscape_plus_plus::c042_5_year_plan::ID,
        FIVE_MANA_KEY,
        crate::scripts::stinkyscape_plus_plus::c042_5_year_plan::script_before_9280,
    ),
    (
        crate::scripts::vainglorious::c070_windmill::ID,
        FIVE_MANA_KEY,
        crate::scripts::vainglorious::c070_windmill::script_before_9280,
    ),
    // R767000, R2196000, R9070000: TG #2 offered itself to a triggered Cry, PB #14 read a GIGA in one lane.
    (
        crate::scripts::training_grounds::c002_personal_trainer::ID,
        "fragment:personal-trainer-and-bulwark-totem",
        personal_trainer_before_9070,
    ),
    (
        crate::scripts::puzzle_box::c014_bulwark_totem::ID,
        "fragment:personal-trainer-and-bulwark-totem",
        bulwark_totem_before_9070,
    ),
    (
        crate::scripts::classic_plus::c041_kys_constant::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        kys_constant_before_8854,
    ),
    // R767000: issue #9304 (R9304000).
    (
        crate::scripts::felinors_vs_humans::c191_everything_youve_ever_played::ID,
        "fragment:mimicked-bloodreaver-and-everything-you-ve-ever-played-keep",
        everything_before_9304,
    ),
    (
        crate::scripts::vainglorious::c081_5_mimicked_bloodreaver::ID,
        "fragment:mimicked-bloodreaver-and-everything-you-ve-ever-played-keep",
        bloodreaver_before_9304,
    ),
    (
        crate::scripts::felinors_vs_humans::c027_book_of_monstruo::ID,
        "fragment:book-of-monstruo-can-add-the-two-vainglorious-chaos-golems",
        crate::scripts::felinors_vs_humans::c027_book_of_monstruo::script_before_9242,
    ),
    // R767000: issue #9386 (R9386000).
    (
        crate::scripts::infinite_assault::c143_zero_click::ID,
        "fragment:a-card-that-locks-a-unit-s-zone-locks-every-zone-a-giga-or",
        crate::scripts::infinite_assault::c143_zero_click::script_before_9386,
    ),
    (
        crate::scripts::infinite_assault::c232_spaghettification::ID,
        "fragment:a-card-that-locks-a-unit-s-zone-locks-every-zone-a-giga-or",
        crate::scripts::infinite_assault::c232_spaghettification::script_before_9386,
    ),
    // R767000, R9387000.
    (
        crate::scripts::felinors_vs_humans::c073_bloodforged_crusader::ID,
        "fragment:bloodforged-crusader-spares-your-units-on-the-board-that-are",
        bloodforged_crusader_before_9387,
    ),
    // R767000: issue #9456 (R9456000).
    (
        crate::scripts::stinkyscape::c113_a_very_dandy_lad::ID,
        COST_READ_KEY,
        a_very_dandy_lad_before_9456,
    ),
    (
        crate::scripts::felinors_vs_humans::c075_illinois_jones::ID,
        COST_READ_KEY,
        illinois_jones_before_9456,
    ),
    (
        crate::scripts::felinors_vs_humans::c176_privilege_escalation::ID,
        COST_READ_KEY,
        plagiarized_escalation_before_9456,
    ),
    // Before #8854 it declared no `stealCost`: a row covers only the versions declaring its numbers.
    (
        crate::scripts::felinors_vs_humans::c176_privilege_escalation::ID,
        "fragment:standard-categories-for-what-a-buff-a-nerf-and-ky-s-constant",
        plagiarized_escalation_before_9456,
    ),
    (
        crate::scripts::infinite_assault::c131_privilege_escalation::ID,
        COST_READ_KEY,
        privilege_escalation_before_9456,
    ),
    (
        crate::scripts::infinite_assault::c144_total_compromise::ID,
        COST_READ_KEY,
        total_compromise_before_9456,
    ),
    (
        crate::scripts::stinkyscape_plus::c025_snom_bunny::ID,
        COST_READ_KEY,
        snom_bunny_before_9456,
    ),
    // #9234 (R767000, R9234000): Trigor's chain mark, before its Death read the turn's first Trigor death.
    (
        crate::scripts::training_grounds::c025_trigor::ID,
        "fragment:trigor-summons-the-next-one-only-if-it-is-the-first-trigor",
        crate::scripts::training_grounds::c025_trigor::script_before_first_death,
    ),
    // #9534 (R767000, R9534003): Goetzmann Game Design's pool, before it held the cards' past versions.
    (
        c040_goetzmann_game_design::ID,
        "fragment:goetzmann-game-design-draws-from-the-past",
        goetzmann_game_design_before_9534,
    ),
    // #9533 (R9533000): xxFreshJack on the S tier and Busted pool.
    (
        c109_xxfreshjack::ID,
        "fragment:xxfreshjack-casts-from-the-top-win-rates-of-v0-8-and-v0-9",
        c109_xxfreshjack::script_before_9533,
    ),
    // R767000, R9455000.
    (
        crate::scripts::vainglorious::c215_frozen_through_time::ID,
        "fragment:a-card-with-something-fused-into-it-still-counts-as-itself",
        frozen_through_time_before_9455,
    ),
    (
        crate::scripts::vainglorious::c096_heros_journey::ID,
        "fragment:a-card-with-something-fused-into-it-still-counts-as-itself",
        heros_journey_before_9455,
    ),
    // R9652000 to R9652010: #9652.
    (
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::ID,
        DISCIPLE_REWORK_KEY,
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::script_before_9652,
    ),
    (
        crate::scripts::felinors_vs_humans::c082_the_last_meow::ID,
        DISCIPLE_REWORK_KEY,
        crate::scripts::felinors_vs_humans::c082_the_last_meow::script_before_9652,
    ),
    (
        crate::scripts::vainglorious::c081_the_mimicked_otherworld::ID,
        DISCIPLE_REWORK_KEY,
        crate::scripts::vainglorious::c081_the_mimicked_otherworld::script_before_9652,
    ),
    // Through v0.9.5k it declared `humanCost` alone (R8854000).
    (
        crate::scripts::vainglorious::c097_2_mimicked_deathstalker::ID,
        "v0.9.5k",
        crate::scripts::vainglorious::c097_2_mimicked_deathstalker::script_before_9652,
    ),
    (
        crate::scripts::vainglorious::c097_2_mimicked_deathstalker::ID,
        DISCIPLE_REWORK_KEY,
        crate::scripts::vainglorious::c097_2_mimicked_deathstalker::script_before_9652,
    ),
    (
        crate::scripts::vainglorious::c091_coronation::ID,
        DISCIPLE_REWORK_KEY,
        crate::before_9652::coronation,
    ),
    (
        crate::scripts::vainglorious::c096_heros_journey::ID,
        DISCIPLE_REWORK_KEY,
        crate::before_9652::heros_journey,
    ),
    (
        crate::scripts::vainglorious::c096_2_heir_of_the_last_light::ID,
        DISCIPLE_REWORK_KEY,
        crate::before_9652::heir_of_the_last_light,
    ),
    // Through v0.9.0b these four declared no number; the scripts read them with `param_or`.
    (
        crate::scripts::vainglorious::c097_deathstalker_dario::ID,
        "v0.9.0b",
        crate::before_9652::deathstalker_dario,
    ),
    (
        crate::scripts::vainglorious::c097_deathstalker_dario::ID,
        DISCIPLE_REWORK_KEY,
        crate::before_9652::deathstalker_dario,
    ),
    (
        crate::scripts::vainglorious::c107_professors_pet::ID,
        "v0.9.0b",
        crate::before_9652::professors_pet,
    ),
    (
        crate::scripts::vainglorious::c107_professors_pet::ID,
        DISCIPLE_REWORK_KEY,
        crate::before_9652::professors_pet,
    ),
    (
        crate::scripts::vainglorious::c123_commander_of_the_guard::ID,
        "v0.9.0b",
        crate::before_9652::commander_of_the_guard,
    ),
    (
        crate::scripts::vainglorious::c123_commander_of_the_guard::ID,
        DISCIPLE_REWORK_KEY,
        crate::before_9652::commander_of_the_guard,
    ),
    (
        crate::scripts::vainglorious::c124_songbird::ID,
        DISCIPLE_REWORK_KEY,
        crate::before_9652::songbird,
    ),
    (
        crate::scripts::vainglorious::c178_manor_attendant::ID,
        "v0.9.0b",
        crate::before_9652::manor_attendant,
    ),
    (
        crate::scripts::vainglorious::c178_manor_attendant::ID,
        DISCIPLE_REWORK_KEY,
        crate::before_9652::manor_attendant,
    ),
    (
        crate::scripts::vainglorious::c179_miho_main::ID,
        DISCIPLE_REWORK_KEY,
        crate::before_9652::miho_main,
    ),
    (
        crate::scripts::classic_plus::c019_league_of_losers::ID,
        VGP_KEY,
        league_of_losers_before_9663,
    ),
    (
        crate::scripts::vainglorious::c004_mobile_losers::ID,
        VGP_KEY,
        mobile_losers_before_9663,
    ),
    (
        crate::scripts::vainglorious::c171_swear_roll::ID,
        VGP_KEY,
        swear_roll_before_9663,
    ),
    // R9663161, R9663162: issue #9663's two reworked cards, through the last version before it.
    (
        crate::scripts::meditative::c021_api_key_fishing::ID,
        VGP_KEY,
        api_key_fishing_before_9663,
    ),
    (
        c154_dice_of_doom::ID,
        VGP_KEY,
        c154_dice_of_doom::script_before_9663,
    ),
    // R9686000 to R9686010: #9686.
    (
        crate::scripts::vainglorious::c019_minions_foot::ID,
        BEFORE_8854,
        crate::scripts::vainglorious::c019_minions_foot::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c019_minions_foot::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::vainglorious::c019_minions_foot::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c025_tornado_trigger::ID,
        BEFORE_8854,
        crate::scripts::vainglorious::c025_tornado_trigger::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c025_tornado_trigger::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::vainglorious::c025_tornado_trigger::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c043_shiversteel::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::vainglorious::c043_shiversteel::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c054_viola::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::vainglorious::c054_viola::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c089_eternal_forge::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::vainglorious::c089_eternal_forge::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c173_one_trick::ID,
        BEFORE_8854,
        crate::scripts::vainglorious::c173_one_trick::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c173_one_trick::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::vainglorious::c173_one_trick::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c174_two_trick::ID,
        BEFORE_8854,
        crate::scripts::vainglorious::c174_two_trick::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c174_two_trick::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::vainglorious::c174_two_trick::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c178_manor_attendant::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::vainglorious::c178_manor_attendant::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c187_halcyon_fold::ID,
        BEFORE_8854,
        crate::scripts::vainglorious::c187_halcyon_fold::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c187_halcyon_fold::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::vainglorious::c187_halcyon_fold::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c219_sovereigns_rise::ID,
        BEFORE_8854,
        crate::scripts::vainglorious::c219_sovereigns_rise::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c219_sovereigns_rise::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::vainglorious::c219_sovereigns_rise::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c191_vain_crystal::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::vainglorious::c191_vain_crystal::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c195_black_hands::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::vainglorious::c195_black_hands::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c207_lightning_bolt::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::vainglorious::c207_lightning_bolt::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c212_boosting_session::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::vainglorious::c212_boosting_session::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c215_3_the_third_winter::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::vainglorious::c215_3_the_third_winter::script_before_9686,
    ),
    (
        crate::scripts::vainglorious::c215_7_fimbulwinter::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::vainglorious::c215_7_fimbulwinter::script_before_9686,
    ),
    (
        crate::scripts::classic::c020_the_power_to_punish::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::classic::c020_the_power_to_punish::script_before_9686,
    ),
    (
        crate::scripts::classic::c084_lockdown::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::classic::c084_lockdown::script_before_9686,
    ),
    (
        crate::scripts::stinkyscape::c080_galaxy::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::stinkyscape::c080_galaxy::script_before_9686,
    ),
    (
        crate::scripts::stinkyscape::c116_megabase::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::stinkyscape::c116_megabase::script_before_9686,
    ),
    (
        crate::scripts::stinkyscape_plus::c125_omura::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::stinkyscape_plus::c125_omura::script_before_9686,
    ),
    (
        crate::scripts::stinkyscape_plus::c155_the_far_vagabond::ID,
        BEFORE_8854,
        crate::scripts::stinkyscape_plus::c155_the_far_vagabond::script_before_9686,
    ),
    (
        crate::scripts::stinkyscape_plus::c155_the_far_vagabond::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::stinkyscape_plus::c155_the_far_vagabond::script_before_9686,
    ),
    (
        crate::scripts::felinors_vs_humans::c029_book_of_legends::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::felinors_vs_humans::c029_book_of_legends::script_before_9686,
    ),
    (
        crate::scripts::felinors_vs_humans::c115_call_to_chaos_vending_machine::ID,
        BEFORE_8854,
        crate::scripts::felinors_vs_humans::c115_call_to_chaos_vending_machine::script_before_9686,
    ),
    (
        crate::scripts::felinors_vs_humans::c115_call_to_chaos_vending_machine::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::felinors_vs_humans::c115_call_to_chaos_vending_machine::script_before_9686,
    ),
    (
        crate::scripts::felinors_vs_humans::c154_patch_tuesday_exploit::ID,
        BALANCE_CHANGES_V_KEY,
        crate::scripts::felinors_vs_humans::c154_patch_tuesday_exploit::script_before_9686,
    ),
    // R9762002: #9762.
    (
        crate::scripts::meditative::c097_7_the_great_wall::ID,
        WIDE_WALL_KEY,
        crate::scripts::meditative::c097_7_the_great_wall::script_before_9762,
    ),
    // R10308000: #10308.
    (
        crate::scripts::meditative::c097_7_the_great_wall::ID,
        WIDE_KEYWORD_KEY,
        crate::before_10308::great_wall,
    ),
    (
        crate::scripts::vainglorious::c071_mr_wide::ID,
        WIDE_KEYWORD_KEY,
        crate::scripts::vainglorious::c071_mr_wide::script_before_10308,
    ),
    // R9994000 to R9994010: #9994.
    (
        crate::scripts::core::c049_snom_bunny_mind_control::ID,
        VGP_BALANCE_I_KEY,
        crate::scripts::core::c049_snom_bunny_mind_control::script_before_9994,
    ),
    (
        crate::scripts::meditative::c026_alternate_fate::ID,
        VGP_BALANCE_I_KEY,
        crate::scripts::meditative::c026_alternate_fate::script_before_9994,
    ),
    (
        crate::scripts::meditative::c096_meditative_journey::ID,
        VGP_BALANCE_I_KEY,
        crate::scripts::meditative::c096_meditative_journey::script_before_9994,
    ),
    (
        crate::scripts::stinkyscape::c026_zolarketh::ID,
        VGP_BALANCE_I_KEY,
        crate::scripts::stinkyscape::c026_zolarketh::script_before_9994,
    ),
    (
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::ID,
        VGP_BALANCE_I_KEY,
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::script_before_9994,
    ),
    (
        crate::scripts::stinkyscape_plus::c097_selective_enrollment::ID,
        VGP_BALANCE_I_KEY,
        crate::scripts::stinkyscape_plus::c097_selective_enrollment::script_before_9994,
    ),
    (
        crate::scripts::stinkyscape_plus::c155_the_far_vagabond::ID,
        VGP_BALANCE_I_KEY,
        crate::scripts::stinkyscape_plus::c155_the_far_vagabond::script_before_9994,
    ),
    (
        crate::scripts::vainglorious::c087_1_reforger::ID,
        VGP_BALANCE_I_KEY,
        crate::scripts::vainglorious::c087_1_reforger::script_before_9994,
    ),
    (
        crate::scripts::vainglorious::c089_eternal_forge::ID,
        VGP_BALANCE_I_KEY,
        crate::scripts::vainglorious::c089_eternal_forge::script_before_9994,
    ),
    (
        crate::scripts::vainglorious::c114_scout_trap::ID,
        VGP_BALANCE_I_KEY,
        crate::scripts::vainglorious::c114_scout_trap::script_before_9994,
    ),
    (
        crate::scripts::vainglorious::c115_scout_mine::ID,
        VGP_BALANCE_I_KEY,
        crate::scripts::vainglorious::c115_scout_mine::script_before_9994,
    ),
    (
        crate::scripts::vainglorious::c190_deal_with_the_devil::ID,
        VGP_BALANCE_I_KEY,
        crate::scripts::vainglorious::c190_deal_with_the_devil::script_before_9994,
    ),
    (
        crate::scripts::vainglorious::c191_vain_crystal::ID,
        VGP_BALANCE_I_KEY,
        crate::scripts::vainglorious::c191_vain_crystal::script_before_9994,
    ),
    (
        crate::scripts::vainglorious::c192_call_to_chaos_vain_edition::ID,
        VGP_BALANCE_I_KEY,
        crate::scripts::vainglorious::c192_call_to_chaos_vain_edition::script_before_9994,
    ),
    (
        crate::scripts::vainglorious::c197_tempo_discard::ID,
        VGP_BALANCE_I_KEY,
        crate::scripts::vainglorious::c197_tempo_discard::script_before_9994,
    ),
    // R10006000: #10006.
    (
        crate::scripts::vainglorious_plus::c014_j_lease_v_vain_ex_plorer::ID,
        ONE_ACTIVATE_KEY,
        crate::scripts::vainglorious_plus::c014_j_lease_v_vain_ex_plorer::script_before_10006,
    ),
    // R10123000.
    (
        crate::scripts::infinite_assault::c240_unpatched::ID,
        "fragment:a-stolen-spell-is-stolen-back-once-a-turn",
        crate::scripts::infinite_assault::c240_unpatched::script_before_10123,
    ),
    (
        crate::scripts::stinkyscape::c139_wormhole::ID,
        "fragment:a-stolen-spell-is-stolen-back-once-a-turn",
        crate::scripts::stinkyscape::c139_wormhole::script_before_10123,
    ),
    // R10232000 on: #10232.
    // The same script twice: from v0.9.5k's next version on, Core #89's gain is a declared number (#10111).
    (
        crate::scripts::core::c089_corpse_eater::ID,
        "v0.9.5k",
        crate::scripts::core::c089_corpse_eater::script_before_10232,
    ),
    (
        crate::scripts::core::c089_corpse_eater::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::core::c089_corpse_eater::script_before_10232,
    ),
    (
        crate::scripts::meditative::c047_taotie::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::meditative::c047_taotie::script_before_10232,
    ),
    (
        crate::scripts::meditative::c052_economic_anxiety::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::meditative::c052_economic_anxiety::script_before_10232,
    ),
    (
        crate::scripts::stinkyscape::c116_megabase::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::stinkyscape::c116_megabase::script_before_10232,
    ),
    (
        crate::scripts::stinkyscape::c148_alteran_reach::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::stinkyscape::c148_alteran_reach::script_before_10232,
    ),
    (
        crate::scripts::classic::c090_in_too_deep::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::classic::c090_in_too_deep::script_before_10232,
    ),
    (
        crate::scripts::stinkyscape_plus::c088_colony_watcher::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::stinkyscape_plus::c088_colony_watcher::script_before_10232,
    ),
    (
        crate::scripts::stinkyscape_plus::c024_forced_propagation::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::stinkyscape_plus::c024_forced_propagation::script_before_10232,
    ),
    (
        crate::scripts::felinors_vs_humans::c112_jilliax_deluxe::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::felinors_vs_humans::c112_jilliax_deluxe::script_before_10232,
    ),
    (
        crate::scripts::felinors_vs_humans::c112_4_starpiece_module::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::felinors_vs_humans::c112_4_starpiece_module::script_before_10232,
    ),
    (
        crate::scripts::vainglorious::c089_eternal_forge::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::vainglorious::c089_eternal_forge::script_before_10232,
    ),
    (
        crate::scripts::vainglorious::c114_scout_trap::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::vainglorious::c114_scout_trap::script_before_10232,
    ),
    (
        crate::scripts::vainglorious::c115_scout_mine::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::vainglorious::c115_scout_mine::script_before_10232,
    ),
    (
        crate::scripts::vainglorious::c116_contraption::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::vainglorious::c116_contraption::script_before_10232,
    ),
    (
        crate::scripts::vainglorious::c196_certified_throwcon::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::vainglorious::c196_certified_throwcon::script_before_10232,
    ),
    (
        crate::scripts::vainglorious_plus::c011_jafka::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::vainglorious_plus::c011_jafka::script_before_10232,
    ),
    (
        crate::scripts::vainglorious_plus::c012_midnight_tumulation::ID,
        VGP_BALANCE_II_KEY,
        crate::scripts::vainglorious_plus::c012_midnight_tumulation::script_before_10232,
    ),
    // R9966009.
    (
        crate::scripts::vainglorious_plus::c022_3_vigor::ID,
        VIGOR_CAP_KEY,
        crate::scripts::vainglorious_plus::c022_3_vigor::script_before_9966,
    ),
    (
        crate::scripts::classic::c029_book_of_vital_kill::ID,
        VGP_BALANCE_III_KEY,
        crate::scripts::classic::c029_book_of_vital_kill::script_before_10343,
    ),
    (
        crate::scripts::vainglorious::c216_superscout_2000::ID,
        VGP_BALANCE_III_KEY,
        crate::scripts::vainglorious::c216_superscout_2000::script_before_10343,
    ),
    // R10343002 to R10343015: #10343's reworked cards.
    (
        crate::scripts::classic_plus::c027_zephrys_zealotism::ID,
        VGP_REWORKS_KEY,
        crate::scripts::classic_plus::c027_zephrys_zealotism::script_before_10343,
    ),
    (
        crate::scripts::classic_plus::c065_5_mythic_grape::ID,
        VGP_REWORKS_KEY,
        || mythic_grape_before_10343(false),
    ),
    (
        crate::scripts::stinkyscape::c065_miner_v4::ID,
        VGP_REWORKS_KEY,
        crate::scripts::stinkyscape::c065_miner_v4::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape::c066_miner_v5::ID,
        VGP_REWORKS_KEY,
        crate::scripts::stinkyscape::c066_miner_v5::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape::c095_vanguard_coalition::ID,
        VGP_REWORKS_KEY,
        crate::scripts::stinkyscape::c095_vanguard_coalition::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape::c159_ethics::ID,
        VGP_REWORKS_KEY,
        crate::scripts::stinkyscape::c159_ethics::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape::c160_golden_accord::ID,
        VGP_REWORKS_KEY,
        crate::scripts::stinkyscape::c160_golden_accord::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape::c161_pegasus::ID,
        VGP_REWORKS_KEY,
        crate::scripts::stinkyscape::c161_pegasus::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape::c162_star_jumper_core::ID,
        VGP_REWORKS_KEY,
        crate::scripts::stinkyscape::c162_star_jumper_core::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape_plus::c024_forced_propagation::ID,
        VGP_REWORKS_KEY,
        crate::scripts::stinkyscape_plus::c024_forced_propagation::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape_plus::c030_yeah_im_a_war_hero::ID,
        VGP_REWORKS_KEY,
        crate::scripts::stinkyscape_plus::c030_yeah_im_a_war_hero::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::ID,
        VGP_REWORKS_KEY,
        crate::scripts::stinkyscape_plus::c080_the_last_voyage::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape_plus::c089_animosity::ID,
        VGP_REWORKS_KEY,
        crate::scripts::stinkyscape_plus::c089_animosity::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape_plus::c096_open_enrollment::ID,
        "v0.9.5k",
        crate::scripts::stinkyscape_plus::c096_open_enrollment::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape_plus::c096_open_enrollment::ID,
        VGP_REWORKS_KEY,
        crate::scripts::stinkyscape_plus::c096_open_enrollment::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape_plus::c097_selective_enrollment::ID,
        VGP_REWORKS_KEY,
        crate::scripts::stinkyscape_plus::c097_selective_enrollment::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape_plus::c155_the_far_vagabond::ID,
        VGP_REWORKS_KEY,
        crate::scripts::stinkyscape_plus::c155_the_far_vagabond::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape_plus::c165_shadiris::ID,
        "v0.9.5k",
        crate::scripts::stinkyscape_plus::c165_shadiris::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape_plus::c165_shadiris::ID,
        VGP_REWORKS_KEY,
        crate::scripts::stinkyscape_plus::c165_shadiris::script_before_10343,
    ),
    (
        crate::scripts::stinkyscape_plus_plus::c014_precision_miner_mk5::ID,
        VGP_REWORKS_KEY,
        crate::scripts::stinkyscape_plus_plus::c014_precision_miner_mk5::script_before_10343,
    ),
    (
        crate::scripts::training_grounds::c031_level_up::ID,
        VGP_REWORKS_KEY,
        crate::scripts::training_grounds::c031_level_up::script_before_10343,
    ),
    (
        crate::scripts::training_grounds::c038_tutorial_master::ID,
        "v0.5.11s",
        crate::scripts::training_grounds::c038_tutorial_master::script_before_10343,
    ),
    (
        crate::scripts::training_grounds::c038_tutorial_master::ID,
        VGP_REWORKS_KEY,
        crate::scripts::training_grounds::c038_tutorial_master::script_before_10343,
    ),
    (
        crate::scripts::vainglorious::c050_conjure_drakes::ID,
        VGP_REWORKS_KEY,
        crate::scripts::vainglorious::c050_conjure_drakes::script_before_10343,
    ),
    (
        crate::scripts::vainglorious::c087_1_reforger::ID,
        VGP_REWORKS_KEY,
        crate::scripts::vainglorious::c087_1_reforger::script_before_10343,
    ),
    (
        crate::scripts::vainglorious::c089_eternal_forge::ID,
        VGP_REWORKS_KEY,
        crate::scripts::vainglorious::c089_eternal_forge::script_before_10343,
    ),
    (
        crate::scripts::vainglorious::c118_eve_of_harvest::ID,
        VGP_REWORKS_KEY,
        crate::scripts::vainglorious::c118_eve_of_harvest::script_before_10343,
    ),
    (
        crate::scripts::vainglorious::c163_roll_lock_top::ID,
        VGP_REWORKS_KEY,
        crate::scripts::vainglorious::c163_roll_lock_top::script_before_10343,
    ),
    (
        crate::scripts::vainglorious::c164_roll_lock_jungle::ID,
        VGP_REWORKS_KEY,
        crate::scripts::vainglorious::c164_roll_lock_jungle::script_before_10343,
    ),
    (
        crate::scripts::vainglorious::c165_roll_lock_mid::ID,
        VGP_REWORKS_KEY,
        crate::scripts::vainglorious::c165_roll_lock_mid::script_before_10343,
    ),
    (
        crate::scripts::vainglorious::c166_roll_lock_support::ID,
        VGP_REWORKS_KEY,
        crate::scripts::vainglorious::c166_roll_lock_support::script_before_10343,
    ),
    (
        crate::scripts::vainglorious::c167_roll_lock_bot::ID,
        VGP_REWORKS_KEY,
        crate::scripts::vainglorious::c167_roll_lock_bot::script_before_10343,
    ),
    (
        crate::scripts::vainglorious::c190_deal_with_the_devil::ID,
        VGP_REWORKS_KEY,
        crate::scripts::vainglorious::c190_deal_with_the_devil::script_before_10343,
    ),
    (
        crate::scripts::vainglorious_plus::c004_roll_lock_river::ID,
        VGP_REWORKS_KEY,
        crate::scripts::vainglorious_plus::c004_roll_lock_river::script_before_10343,
    ),
    (
        crate::scripts::vainglorious::c069_yates::ID,
        TWO_MAN_KEY,
        crate::scripts::vainglorious::c069_yates::script_before_10343,
    ),
    (
        crate::scripts::vainglorious_plus::c008_brim_stoner::ID,
        TWO_MAN_KEY,
        crate::scripts::vainglorious_plus::c008_brim_stoner::script_before_10343,
    ),
    (
        crate::scripts::vainglorious_plus::t_smoke::ID,
        TWO_MAN_KEY,
        crate::scripts::vainglorious_plus::t_smoke::script_before_10343,
    ),
    // R10742000 to R10742008: #10742.
    (
        crate::scripts::stinkyscape::c096_ocean_tsunami::ID,
        VGP_BALANCE_IV_KEY,
        crate::scripts::stinkyscape::c096_ocean_tsunami::script_before_10742,
    ),
    (
        crate::scripts::stinkyscape_plus::c024_forced_propagation::ID,
        VGP_BALANCE_IV_KEY,
        crate::scripts::stinkyscape_plus::c024_forced_propagation::script_before_10742,
    ),
    (
        crate::scripts::vainglorious::c030_thieves_gloves::ID,
        VGP_BALANCE_IV_KEY,
        crate::scripts::vainglorious::c030_thieves_gloves::script_before_10742,
    ),
    (
        crate::scripts::vainglorious::c054_viola::ID,
        VGP_BALANCE_IV_KEY,
        crate::scripts::vainglorious::c054_viola::script_before_10742,
    ),
    (
        crate::scripts::vainglorious::c069_yates::ID,
        VGP_BALANCE_IV_KEY,
        crate::scripts::vainglorious::c069_yates::script_before_10742,
    ),
    (
        crate::scripts::vainglorious::c212_boosting_session::ID,
        VGP_BALANCE_IV_KEY,
        crate::scripts::vainglorious::c212_boosting_session::script_before_10742,
    ),
    (
        crate::scripts::vainglorious::c215_2_the_second_winter::ID,
        VGP_BALANCE_IV_KEY,
        crate::scripts::vainglorious::c215_2_the_second_winter::script_before_10742,
    ),
    (
        crate::scripts::vainglorious_plus::c011_jafka::ID,
        VGP_BALANCE_IV_KEY,
        crate::scripts::vainglorious_plus::c011_jafka::script_before_10742,
    ),
    (
        crate::scripts::vainglorious_plus::c012_midnight_tumulation::ID,
        VGP_BALANCE_IV_KEY,
        crate::scripts::vainglorious_plus::c012_midnight_tumulation::script_before_10742,
    ),
    // R10742011 to R10742018: #10742's second.
    (
        crate::scripts::felinors_vs_humans::c161_replica_hatchery::ID,
        VGP_BALANCE_IV_2_KEY,
        crate::scripts::felinors_vs_humans::c161_replica_hatchery::script_before_10742,
    ),
    // The last version whose copy's Brittle was no declared number.
    (
        crate::scripts::felinors_vs_humans::c161_replica_hatchery::ID,
        "v0.9.5k",
        crate::scripts::felinors_vs_humans::c161_replica_hatchery::script_before_10742,
    ),
    (
        crate::scripts::meditative::c040_feng_shui::ID,
        VGP_BALANCE_IV_2_KEY,
        crate::scripts::meditative::c040_feng_shui::script_before_10742,
    ),
    (
        crate::scripts::stinkyscape_plus_plus::c003_starpiece_assembler_mk5::ID,
        VGP_BALANCE_IV_2_KEY,
        crate::scripts::stinkyscape_plus_plus::c003_starpiece_assembler_mk5::script_before_10742,
    ),
    // The last version whose piece's Cost was no declared number.
    (
        crate::scripts::stinkyscape_plus_plus::c003_starpiece_assembler_mk5::ID,
        "v0.9.5k",
        crate::scripts::stinkyscape_plus_plus::c003_starpiece_assembler_mk5::script_before_10742,
    ),
    (
        crate::scripts::vainglorious::c196_certified_throwcon::ID,
        VGP_BALANCE_IV_2_KEY,
        crate::scripts::vainglorious::c196_certified_throwcon::script_before_10742,
    ),
    (
        crate::scripts::vainglorious::c214_capacitor_plate::ID,
        VGP_BALANCE_IV_2_KEY,
        crate::scripts::vainglorious::c214_capacitor_plate::script_before_10742,
    ),
    (
        crate::scripts::vainglorious::c216_superscout_2000::ID,
        VGP_BALANCE_IV_2_KEY,
        crate::scripts::vainglorious::c216_superscout_2000::script_before_10742,
    ),
    (
        crate::scripts::vainglorious_plus::c007_clove::ID,
        VGP_BALANCE_IV_2_KEY,
        crate::scripts::vainglorious_plus::c007_clove::script_before_10742,
    ),
    (
        crate::scripts::vainglorious_plus::c008_brim_stoner::ID,
        VGP_BALANCE_IV_2_KEY,
        crate::scripts::vainglorious_plus::c008_brim_stoner::script_before_10742,
    ),
];

/// R9966009, R767000: the last version whose Vigor had no cap.
const VIGOR_CAP_KEY: &str = "fragment:vigor-stops-growing-at-999";

/// R10006000, R767000: the last version whose crafted Field Spell had two Activates.
const ONE_ACTIVATE_KEY: &str = "fragment:j-lease-v-vain-ex-plorer-s-field-spell-does-both-effects";

/// R9663014, R9663160, R767000: the last version before Vainglorious+, for the five shipped cards it changes.
const VGP_KEY: &str = "fragment:vainglorious-the-mini-set";

/// R9663014, R767000: C+ #19 before Vainglorious+. This and the two below sit here so their cards' files keep
/// their code lines (R5558000).
fn league_of_losers_before_9663() -> CardScripts {
    use crate::scripts::classic_plus::c019_league_of_losers::league;
    CardScripts {
        base: league(false, false),
        radiant: league(true, false),
    }
}

/// R9663014, R767000: VG #4 before Vainglorious+.
fn mobile_losers_before_9663() -> CardScripts {
    use crate::scripts::vainglorious::c004_mobile_losers::losers;
    CardScripts {
        base: losers(false, false),
        radiant: losers(true, false),
    }
}

/// R9663014, R767000: VG #171 before Vainglorious+.
fn swear_roll_before_9663() -> CardScripts {
    use crate::scripts::vainglorious::c171_swear_roll::swear_roll;
    CardScripts {
        base: swear_roll(false, false),
        radiant: swear_roll(true, false),
    }
}

/// R9456000, R767000: the fragment since which six cards read a permanent's cost, not the price paid.
const COST_READ_KEY: &str = "fragment:cards-that-read-a-permanent-s-cost-read-its-cost-not-the";

/// R767000, R9456000: S #113 before #9456, its aura reading the price paid. This and the five below sit here
/// so their cards' files keep their code lines (R5558000).
pub(crate) fn a_very_dandy_lad_before_9456() -> CardScripts {
    use crate::scripts::stinkyscape::c113_a_very_dandy_lad::lad;
    CardScripts {
        base: lad("any", true),
        radiant: lad("enemy", true),
    }
}

/// R767000, R9456000.
pub(crate) fn illinois_jones_before_9456() -> CardScripts {
    use crate::scripts::felinors_vs_humans::c075_illinois_jones::jones;
    CardScripts {
        base: jones(false, price_paid),
        radiant: jones(true, price_paid),
    }
}

/// R767000, R9456000.
pub(crate) fn plagiarized_escalation_before_9456() -> CardScripts {
    use crate::scripts::felinors_vs_humans::c176_privilege_escalation::{CAP, RADIANT_CAP, escalation};
    CardScripts {
        base: escalation(CAP, true, price_paid),
        radiant: escalation(RADIANT_CAP, true, price_paid),
    }
}

/// R767000, R9456000.
pub(crate) fn privilege_escalation_before_9456() -> CardScripts {
    use crate::scripts::infinite_assault::c131_privilege_escalation::{CAP, RADIANT_CAP, escalation};
    CardScripts {
        base: escalation(CAP, price_paid),
        radiant: escalation(RADIANT_CAP, price_paid),
    }
}

/// R767000, R9456000.
pub(crate) fn total_compromise_before_9456() -> CardScripts {
    use crate::scripts::infinite_assault::c144_total_compromise::{CAP, RADIANT_CAP, compromise};
    CardScripts {
        base: compromise(CAP, price_paid),
        radiant: compromise(RADIANT_CAP, price_paid),
    }
}

/// R767000, R9456000.
pub(crate) fn snom_bunny_before_9456() -> CardScripts {
    crate::scripts::stinkyscape_plus::c025_snom_bunny::script_before_balance_v()
}

/// R767000, R9305000: Scout Mine as before #9305, which took a Unit standing in the backrow. Built here, not in the
/// card's file, so its code lines cross no level (R5558000).
pub(crate) fn scout_mine_before_9305() -> CardScripts {
    let face = |every| crate::scripts::vainglorious::c115_scout_mine::scout_mine(every, true, true);
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

/// R767000, R8854002: KY's Constant as before #8854, which took any number not already 3. Built here, not in
/// the card's file, so its code lines cross no level (R5558000).
pub(crate) fn kys_constant_before_8854() -> CardScripts {
    let mut scripts = crate::scripts::classic_plus::c041_kys_constant::script();
    for script in [&mut scripts.base, &mut scripts.radiant] {
        script.target_checks.insert(
            "number",
            target_check(|a| {
                a.candidate.is_some_and(|candidate| {
                    numbers_on(a.state, candidate)
                        .iter()
                        .any(|entry| entry.value != 3)
                })
            }),
        );
    }
    scripts.base.cry = Some(hook(|_ctx| {
        vec![set_number(json_as(
            json!({ "target": { "of": "chosen" }, "which": "random", "value": 3 }),
        ))]
    }));
    scripts.radiant.cry = Some(hook(|_ctx| {
        vec![discover_number(json_as(json!({
            "target": { "of": "chosen" },
            "value": 3,
            "count": 3,
            "step": "picked",
        })))]
    }));
    scripts
}

/// R767000, R9304000: FvH #191 before #9304, a Unit drawn for a zone it cannot stand in lost.
pub(crate) fn everything_before_9304() -> CardScripts {
    use crate::scripts::felinors_vs_humans::c191_everything_youve_ever_played::everything;
    CardScripts {
        base: everything(false, true, false),
        radiant: everything(true, true, false),
    }
}

/// R767000, R9304000: VG #81.5 before #9304, likewise. Here, not in its file, which is on a complexity
/// level's bound (R5558000).
pub(crate) fn bloodreaver_before_9304() -> CardScripts {
    use crate::scripts::vainglorious::c081_5_mimicked_bloodreaver::reaver;
    use crate::scripts::vainglorious::c081_the_mimicked_otherworld::with_hero_armor;
    CardScripts {
        base: with_hero_armor(reaver(false, None)),
        radiant: with_hero_armor(reaver(true, None)),
    }
}

/// R767000, R9455000: `scripts` before #9455, each trigger with a condition passing by a play of a card with
/// something fused into it.
fn passing_by_fused_plays(mut scripts: CardScripts) -> CardScripts {
    for script in [&mut scripts.base, &mut scripts.radiant] {
        for trigger in &mut script.triggers {
            if let Some(when) = trigger.when.clone() {
                trigger.when = Some(Arc::new(move |ctx, event| {
                    when(ctx, event)
                        && matches!(event, GameEvent::CardPlayed { def_id, .. } | GameEvent::CardResolved { def_id, .. }
                            if identity_of(def_id) == def_id)
                }));
            }
        }
    }
    scripts
}

/// Here, not in its file, which is near a complexity level's bound (R5558000).
pub(crate) fn frozen_through_time_before_9455() -> CardScripts {
    passing_by_fused_plays(crate::scripts::vainglorious::c215_frozen_through_time::script())
}

pub(crate) fn heros_journey_before_9455() -> CardScripts {
    passing_by_fused_plays(crate::before_9652::heros_journey())
}

/// R767000, R8974001: VG #121 before #8974, a kill paying whoever controls the killer now, so a dead token's
/// paid no one. This and the two below sit here so their cards' files keep their code lines (R5558000).
pub(crate) fn cull_before_8974() -> CardScripts {
    let mut scripts = crate::scripts::vainglorious::c121_cull::script();
    for script in [&mut scripts.base, &mut scripts.radiant] {
        for trigger in &mut script.triggers {
            if trigger.on.contains(&GameEventType::Destroyed) {
                *trigger = trigger.clone().with_when(|ctx, event| {
                    destroyed_a_unit(ctx.state, event)
                        && destroyer_as_it_is_now(ctx.state, event) == Some(ctx.controller)
                });
            }
        }
    }
    scripts
}

/// R8973000, R767000: the fragment a copy keeps its card's printed numbers from. The rule is the engine's, on
/// every copy path and both play logs, so a version before it folds under a catalog that drops them
/// (`ShippedCatalog::with_copies_dropping_numbers`), not under a kept script for each card.
const COPIES_KEEP_NUMBERS_KEY: &str = "fragment:a-copy-keeps-the-numbers-printed-on-its-card";

/// R8973000: whether `version` ran before `COPIES_KEEP_NUMBERS_KEY`'s fragment.
fn copies_drop_numbers_at(version: &str) -> bool {
    ran_before(COPIES_KEEP_NUMBERS_KEY, version)
}

/// R9280000, R767000: the fragment max mana stops at `MAX_MANA` from. The rule is the engine's, so a version
/// before it folds under a catalog at `EARLIER_MAX_MANA` (`ShippedCatalog::with_mana_cap`).
const FIVE_MANA_KEY: &str = "fragment:mana-and-value-rebalance";

/// R9280000: whether `version` ran before `FIVE_MANA_KEY`'s fragment.
fn four_mana_at(version: &str) -> bool {
    ran_before(FIVE_MANA_KEY, version)
}

/// R9652000, R767000: issue #9652's fragment, a Starship's launch costing `STARSHIP_LAUNCH_COST` from it. The
/// launch is the engine's, so a version before it folds under a catalog at `EARLIER_STARSHIP_LAUNCH_COST`
/// (`ShippedCatalog::with_launch_cost`).
const DISCIPLE_REWORK_KEY: &str = "fragment:disciple-rework-and-terminus-touches";

/// R9652000: whether `version` ran before `DISCIPLE_REWORK_KEY`'s fragment.
fn launches_cost_4_at(version: &str) -> bool {
    ran_before(DISCIPLE_REWORK_KEY, version)
}

const BEFORE_8854: &str = "v0.9.5k";

/// R9762002, R767000: issue #9762's fragment, since which The Great Wall stands in three unit zones and Locks none.
const WIDE_WALL_KEY: &str = "fragment:mr-wide-and-the-great-wall-fill-your-whole-side-when-giga";

/// R10308000: since which wide cards print Wide.
const WIDE_KEYWORD_KEY: &str = "fragment:wide-a-keyword-that-stretches-a-unit-over-three-unit-zones";

/// R9686000, R767000: issue #9686's fragment. A version before it folds with a played card's rank remembered
/// unboosted (R9686003, `ShippedCatalog::with_unboosted_memory`).
const BALANCE_CHANGES_V_KEY: &str = "fragment:vainglorious-balance-changes-v";

/// R9994000, R767000: issue #9994's fragment, for the cards whose scripts it changes.
const VGP_BALANCE_I_KEY: &str = "fragment:vainglorious-plus-balance-changes-i";

/// R9686003: whether `version` ran before `BALANCE_CHANGES_V_KEY`'s fragment.
fn remembers_unboosted_at(version: &str) -> bool {
    ran_before(BALANCE_CHANGES_V_KEY, version)
}

/// R9659000, R767000: since this fragment "may attack again" gives one attack back. The engine's rule, so an
/// older version folds with `ShippedCatalog::with_every_attack_refreshed`.
const ONE_ATTACK_BACK_KEY: &str = "fragment:activate-attack-is-alt-attack-and-a-refresh-gives-back-one";

fn refreshes_every_attack_at(version: &str) -> bool {
    ran_before(ONE_ATTACK_BACK_KEY, version)
}

/// R767000: issue #10232's fragment, for the cards whose scripts it changes. The Marketplace's floor
/// (R10232001) is the engine's, so an older version folds with `ShippedCatalog::with_offers_at_any_price`.
const VGP_BALANCE_II_KEY: &str = "fragment:vainglorious-plus-balance-changes-ii";

fn offers_any_price_at(version: &str) -> bool {
    ran_before(VGP_BALANCE_II_KEY, version)
}

/// R767000, R10343000: issue #10343's first fragment.
const VGP_BALANCE_III_KEY: &str = "fragment:vainglorious-plus-balance-changes-iii";

/// R767000: issue #10343's second fragment, for its reworked cards.
const VGP_REWORKS_KEY: &str = "fragment:vainglorious-plus-reworked-cards";

/// R767000: issue #10742's first fragment.
const VGP_BALANCE_IV_KEY: &str = "fragment:vainglorious-plus-balance-changes-iv";

/// R767000: issue #10742's second.
const VGP_BALANCE_IV_2_KEY: &str = "fragment:vainglorious-plus-balance-changes-iv-part-2";

fn costs_stop_at_4_at(version: &str) -> bool {
    ran_before(VGP_BALANCE_III_KEY, version)
}

/// R767000: issue #10343's third fragment. That the Marketplace sells contracts (R10343017) is the engine's, so an
/// older version, whose shop rolled cards, folds with `ShippedCatalog::with_rolled_market_cards`.
const MARKET_CONTRACTS_KEY: &str = "fragment:marketplace-contracts-and-covenants";

/// R767000: issue #10343's fourth fragment.
const TWO_MAN_KEY: &str = "fragment:two-man-yates-brim-stoner-and-smoke";

fn rolls_market_cards_at(version: &str) -> bool {
    ran_before(MARKET_CONTRACTS_KEY, version)
}

/// Whether `version` is the one a kept key stands for or an older one.
fn ran_before(key: &str, version: &str) -> bool {
    let last = resolve_kept_key(key, &HISTORY.order, &HISTORY.fragments);
    HISTORY
        .order_at
        .get(version)
        .is_some_and(|at| last.is_some_and(|last| *at <= last))
}

/// R767000, R8972000: `scripts` with each aura reaching every card of its controller, as before #8972. Built
/// here, not in the cards' files, so no card's code lines cross a level (R5558000).
pub(crate) fn aura_by_controller(mut scripts: CardScripts) -> CardScripts {
    for script in [&mut scripts.base, &mut scripts.radiant] {
        script.aura = script.aura.take().map(|aura| {
            aura_hook(move |args| {
                let controller = args.self_.controller;
                let mut entries = aura(args);
                for entry in &mut entries {
                    entry.applies = Box::new(move |card| card.controller == controller);
                }
                entries
            })
        });
    }
    scripts
}

/// R767000, R8974000: `scripts` with its Cry summoning `list`, the Flexible cards in turn.
fn summons_in_turn(mut scripts: CardScripts, list: fn(&EffectContext<'_>) -> Vec<String>) -> CardScripts {
    for (script, radiant) in [(&mut scripts.base, false), (&mut scripts.radiant, true)] {
        script.cry = Some(hook(move |ctx| {
            vec![summon_fitting(SummonFittingArgs {
                def_ids: list(&*ctx),
                player: None,
                radiant: Some(radiant),
                flexible_in_turn: Some(true),
            })]
        }));
    }
    scripts
}

/// R767000, R8974000: VG #187 before #8974.
pub(crate) fn halcyon_fold_before_8974() -> CardScripts {
    use crate::scripts::vainglorious::c187_halcyon_fold::{SUMMONS, script_before_9686};
    summons_in_turn(script_before_9686(), |_ctx| {
        SUMMONS.iter().map(|def_id| def_id.to_string()).collect()
    })
}

/// R767000, R8974000: VG #219 before #8974.
pub(crate) fn sovereigns_rise_before_8974() -> CardScripts {
    use crate::scripts::vainglorious::c219_sovereigns_rise::{script_before_9686, summons};
    summons_in_turn(script_before_9686(), |ctx| {
        summons(param(ctx, "turrets"), param(ctx, "armories"))
    })
}

fn metal_jacket_before_8972() -> CardScripts {
    aura_by_controller(crate::scripts::vainglorious::c007_metal_jacket::script())
}

fn aegis_before_8972() -> CardScripts {
    aura_by_controller(crate::scripts::vainglorious::c008_aegis::script())
}

fn book_of_eulogies_before_8972() -> CardScripts {
    aura_by_controller(crate::scripts::vainglorious::c020_book_of_eulogies::script())
}

fn breaking_point_before_8972() -> CardScripts {
    aura_by_controller(crate::scripts::vainglorious::c024_breaking_point::script())
}

fn tornado_trigger_before_8972() -> CardScripts {
    aura_by_controller(crate::scripts::vainglorious::c025_tornado_trigger::script_before_9686())
}

fn tyrants_monocle_before_8972() -> CardScripts {
    aura_by_controller(crate::scripts::vainglorious::c026_tyrants_monocle::script())
}

fn lucky_strike_before_8972() -> CardScripts {
    aura_by_controller(crate::scripts::vainglorious::c027_lucky_strike::script())
}

fn serpent_mask_before_8972() -> CardScripts {
    aura_by_controller(crate::scripts::vainglorious::c029_serpent_mask::script())
}

fn weapon_infusion_before_8972() -> CardScripts {
    aura_by_controller(crate::scripts::vainglorious::c092_weapon_infusion::script())
}

fn brazen_billy_before_8972() -> CardScripts {
    aura_by_controller(crate::scripts::vainglorious::c131_brazen_billy::script())
}

fn in_too_deep_before_8972() -> CardScripts {
    aura_by_controller(crate::scripts::classic::c090_in_too_deep::script())
}

/// R767000, R2179002: `scripts` with each condition reading a cast on draw's `cardResolved` as a play's,
/// as before #9116. Built here, as `aura_by_controller` is (R5558000).
fn answering_casts_on_draw(mut scripts: CardScripts) -> CardScripts {
    for script in [&mut scripts.base, &mut scripts.radiant] {
        for trigger in &mut script.triggers {
            trigger.when = trigger.when.take().map(|when| -> TriggerWhen {
                Arc::new(move |ctx, event| {
                    let mut played = event.clone();
                    if let GameEvent::CardResolved { on_draw, .. } = &mut played {
                        *on_draw = None;
                    }
                    when(ctx, &played)
                })
            });
        }
    }
    scripts
}

fn sheepish_before_9116() -> CardScripts {
    answering_casts_on_draw(crate::scripts::core::c041_sheepish::script())
}

fn explosive_runes_before_9116() -> CardScripts {
    answering_casts_on_draw(crate::scripts::training_grounds::c014_explosive_trap::script())
}

fn cognitive_dissonance_before_9116() -> CardScripts {
    answering_casts_on_draw(crate::scripts::infinite_assault::c043_cognitive_dissonance::script())
}

fn overfitting_before_9116() -> CardScripts {
    answering_casts_on_draw(crate::scripts::infinite_assault::c188_overfitting::script())
}

// R767000, R8975000: what five cards read before #8975: a card's anchor lane alone. Their older kept scripts
// read it too.

pub(crate) fn anchor_lane(card: &CardInstance) -> Vec<i32> {
    match card.zone {
        Zone::Field { lane, .. } => vec![lane],
        _ => Vec::new(),
    }
}

/// The zones beside `card`'s anchor lane in its row.
pub(crate) fn beside_anchor(state: &GameState, card: &CardInstance) -> Vec<ZoneSlot> {
    slot_of(state, card).map_or_else(Vec::new, adjacent)
}

/// Two Units on opposite sides whose anchor lanes match.
pub(crate) fn across_by_anchor(state: &GameState, a: &CardInstance, b: &CardInstance) -> bool {
    in_units_row_or_standing(state, a)
        && in_units_row_or_standing(state, b)
        && anchor_lane(a) == anchor_lane(b)
}

pub(crate) fn flame_tongue_totem_before_8975() -> CardScripts {
    crate::scripts::training_grounds::c021_flame_tongue_totem::totem(beside_anchor, anchor_lane)
}

pub(crate) fn felinor_feelings_before_8975() -> CardScripts {
    c032_felinor_feelings::units_only(anchor_lane)
}

pub(crate) fn jungle_loser_before_8975() -> CardScripts {
    c019_2_jungle_loser::unrolled(across_by_anchor)
}

pub(crate) fn manifestor_before_8975() -> CardScripts {
    crate::scripts::felinors_vs_humans::c046_manifestor::manifestors(beside_anchor)
}

pub(crate) fn certified_throwcon_before_8975() -> CardScripts {
    crate::scripts::vainglorious::c196_certified_throwcon::throwcons(beside_anchor)
}

/// R767000, R9534003: Goetzmann Game Design before #9534, which drew from current cards alone, built
/// here to keep its code level (R5558000).
pub(crate) fn goetzmann_game_design_before_9534() -> CardScripts {
    CardScripts {
        base: c040_goetzmann_game_design::design(false, true, false),
        radiant: c040_goetzmann_game_design::design(true, true, false),
    }
}

/// R767000, R2196000: TG #2 before #9070, its target not leaving the Trainer out, built here to keep its
/// code level (R5558000).
pub(crate) fn personal_trainer_before_9070() -> CardScripts {
    let mut scripts = crate::scripts::training_grounds::c002_personal_trainer::script();
    for face in [&mut scripts.base, &mut scripts.radiant] {
        for filter in face.targets.iter_mut().filter_map(|decl| decl.filter.as_mut()) {
            filter.exclude_self = None;
        }
    }
    scripts
}

/// R767000, R9070000: PB #14 before #9070, reading a card's anchor lane alone.
pub(crate) fn bulwark_totem_before_9070() -> CardScripts {
    crate::scripts::puzzle_box::c014_bulwark_totem::guards(beside_anchor, anchor_lane)
}

/// R767000, R7373000: S #144 before #7373, a card made to fuse revealing it too, here to keep its file under
/// 40 code lines (R5558000).
pub(crate) fn prepare_for_liftoff_before_7373() -> CardScripts {
    use crate::scripts::stinkyscape::c144_prepare_for_liftoff::liftoff;
    CardScripts {
        base: liftoff(false, true),
        radiant: liftoff(true, true),
    }
}

/// R767000, R8782000: VG #62 before #8782, its pick a plain target, so an Untributable Unit paid and
/// stayed; here to keep its file at 60 code lines (R5558000).
pub(crate) fn alternating_current_before_8782() -> CardScripts {
    use crate::scripts::vainglorious::c062_alternating_current::alternating_current;
    let filter = serde_json::json!({ "side": "ally", "of": ["unit"] });
    alternating_current(TargetDecl::target(1, 1, filter))
}

/// R767000, R9387000: FvH #73 before #9387, its field walk exiling an immune Unit too; here to keep its
/// file at 60 code lines (R5558000).
pub(crate) fn bloodforged_crusader_before_9387() -> CardScripts {
    use crate::scripts::felinors_vs_humans::c073_bloodforged_crusader::crusade;
    CardScripts {
        base: crusade(false, false),
        radiant: crusade(true, false),
    }
}

/// R767000, R8905000: M #21 before #8905, here to keep its file at 60 code lines (R5558000).
pub(crate) fn api_key_fishing_before_8905() -> CardScripts {
    use crate::scripts::meditative::c021_api_key_fishing::fishing;
    CardScripts {
        base: fishing(Some(false), false, false),
        radiant: fishing(Some(true), false, false),
    }
}

/// R767000, R9663161: M #21 through v0.10.1c, adding a copy of its face and staying in the graveyard.
pub(crate) fn api_key_fishing_before_9663() -> CardScripts {
    use crate::scripts::meditative::c021_api_key_fishing::fishing;
    CardScripts {
        base: fishing(Some(false), false, true),
        radiant: fishing(Some(true), false, true),
    }
}

/// R767000, R8905000.
pub(crate) fn reoccurring_dream_before_8905() -> CardScripts {
    crate::scripts::core::c023_reoccurring_dream::dream(true, true, false)
}

/// R767000, R8905000.
pub(crate) fn legacy_reoccurring_dream_before_8905() -> CardScripts {
    use crate::scripts::training_grounds::c049_reoccurring_dream::{RADIANT_LUCKY, dream};
    dream(true, RADIANT_LUCKY, false)
}

/// R767000, R8905000.
pub(crate) fn selective_breeding_before_8905() -> CardScripts {
    use crate::scripts::core::c042_eugenics::selective_breeding;
    CardScripts {
        base: selective_breeding(false, true, false, false),
        radiant: selective_breeding(true, true, false, false),
    }
}

/// R767000, R8905000: with the luck-based pool of before #8905.
pub(crate) fn high_rolling_initiate_before_8905() -> CardScripts {
    use crate::query::benefit_from_luck_before_8905 as pool;
    use crate::scripts::vainglorious::c105_high_rolling_initiate::face;
    CardScripts {
        base: face(false, pool),
        radiant: face(true, pool),
    }
}

/// R767000, R8905000.
pub(crate) fn gachaholics_anonymous_before_8905() -> CardScripts {
    use crate::query::benefit_from_luck_before_8905 as pool;
    use crate::scripts::vainglorious::c170_gachaholics_anonymous::{RADIANT_LUCKY_MOST_BEFORE_8853, face};
    CardScripts {
        base: face(None, pool),
        radiant: face(Some(RADIANT_LUCKY_MOST_BEFORE_8853), pool),
    }
}

/// R767000, R8905000.
pub(crate) fn paper_weights_before_8905() -> CardScripts {
    use crate::query::benefit_from_luck_before_8905 as pool;
    use crate::scripts::vainglorious::c202_paper_weights::face;
    CardScripts {
        base: face(false, pool),
        radiant: face(true, pool),
    }
}

/// R767000, R9180000: M #81 before #9180, here to keep its file at 60 code lines (R5558000).
pub(crate) fn deadmans_hand_before_9180() -> CardScripts {
    use crate::scripts::meditative::c081_deadmans_hand::deadmans_hand;
    CardScripts {
        base: deadmans_hand(false, true, false),
        radiant: deadmans_hand(true, true, false),
    }
}

/// R767000, R9180000.
pub(crate) fn book_of_knowledge_before_9180() -> CardScripts {
    crate::scripts::classic::c024_book_of_knowledge::book(false)
}

/// R767000, R9180000.
pub(crate) fn stratos_swarm_before_9180() -> CardScripts {
    use crate::scripts::stinkyscape::c158_stratos_swarm::swarm;
    CardScripts {
        base: swarm(false, false),
        radiant: swarm(true, false),
    }
}

/// R767000: S #46 through v0.6.4c, which summoned one Interceptor.
pub(crate) fn circadian_halfcycler_v0_6_4c() -> CardScripts {
    use crate::scripts::stinkyscape::c046_circadian_halfcycler::face;
    CardScripts {
        base: face(false, false, false),
        radiant: face(true, false, false),
    }
}

/// R767000, R9180000.
pub(crate) fn circadian_halfcycler_before_9180() -> CardScripts {
    use crate::scripts::stinkyscape::c046_circadian_halfcycler::face;
    CardScripts {
        base: face(false, true, false),
        radiant: face(true, true, false),
    }
}

/// R767000, R9180000: with the luck-based pool of before #9180.
pub(crate) fn high_rolling_initiate_before_9180() -> CardScripts {
    use crate::query::benefit_from_luck_before_9180 as pool;
    use crate::scripts::vainglorious::c105_high_rolling_initiate::face;
    CardScripts {
        base: face(false, pool),
        radiant: face(true, pool),
    }
}

/// R767000, R9180000.
pub(crate) fn gachaholics_anonymous_before_9180() -> CardScripts {
    use crate::query::benefit_from_luck_before_9180 as pool;
    use crate::scripts::vainglorious::c170_gachaholics_anonymous::{RADIANT_LUCKY_MOST_BEFORE_8853, face};
    CardScripts {
        base: face(None, pool),
        radiant: face(Some(RADIANT_LUCKY_MOST_BEFORE_8853), pool),
    }
}

/// R767000, R9180000.
pub(crate) fn paper_weights_before_9180() -> CardScripts {
    use crate::query::benefit_from_luck_before_9180 as pool;
    use crate::scripts::vainglorious::c202_paper_weights::face;
    CardScripts {
        base: face(false, pool),
        radiant: face(true, pool),
    }
}

/// R767000, #8820: VG #18 before big Units; here to keep its file under 100 code lines (R5558000).
pub(crate) fn celeste_before_8820() -> CardScripts {
    fn units_beside(state: &GameState, star: &CardInstance) -> Vec<String> {
        let Zone::Field { player, row, lane } = star.zone else {
            return Vec::new();
        };
        [lane - 1, lane + 1]
            .into_iter()
            .filter(|beside| (1..=row_size(row)).contains(beside))
            .filter_map(|beside| {
                card_at(
                    state,
                    ZoneSlot {
                        player,
                        row,
                        lane: beside,
                    },
                )
            })
            .filter(|card| current_stats(state, card).is_some())
            .map(|card| card.id.clone())
            .collect()
    }
    crate::scripts::vainglorious::c018_celeste::both_faces(units_beside)
}

/// R767000, #8820: VG #30 before GIGA; here to keep its file at 60 code lines (R5558000).
pub(crate) fn thieves_gloves_before_8820() -> CardScripts {
    fn taken_lanes_beside(state: &GameState, card: &CardInstance) -> Vec<i32> {
        let Zone::Field {
            player,
            row: Row::Backrow,
            lane,
        } = card.zone
        else {
            return Vec::new();
        };
        [lane - 1, lane + 1]
            .into_iter()
            .filter(|beside| (1..=row_size(Row::Backrow)).contains(beside))
            .filter(|beside| {
                card_at(
                    state,
                    ZoneSlot {
                        player,
                        row: Row::Backrow,
                        lane: *beside,
                    },
                )
                .is_some()
            })
            .collect()
    }
    crate::scripts::vainglorious::c030_thieves_gloves::both_faces(taken_lanes_beside)
}

/// R767000, R6510012: S+ #157 before #6510, here to keep its file under 40 code lines (R5558000).
pub(crate) fn phantom_shipyard_before_6510() -> CardScripts {
    const USES_BEFORE_6510: i32 = 3;
    let face = crate::scripts::stinkyscape_plus::c157_phantom_shipyard::shipyard(USES_BEFORE_6510);
    CardScripts {
        base: face.clone(),
        radiant: face,
    }
}

/// R767000, R6510011: Core #26 before #6510, here to keep its file under 20 code lines (R5558000).
pub(crate) fn glowy_jelly_bean_before_6510() -> CardScripts {
    use jackioh_engine::prelude::{TargetDecl, json, json_as, set_radiant};
    fn bean(picks: i32) -> Script {
        Script {
            targets: vec![TargetDecl::hand(picks, picks, json!({ "of": ["hand"] }))],
            cry: Some(hook(move |_ctx| {
                (0..picks)
                    .map(|index| {
                        set_radiant(json_as(json!({ "target": { "of": "chosen", "index": index } })))
                    })
                    .collect()
            })),
            ..Script::default()
        }
    }
    CardScripts {
        base: bean(1),
        radiant: bean(2),
    }
}

pub(crate) fn anti_magic_monkey_before_5700() -> CardScripts {
    use jackioh_engine::prelude::{CostAura, CostAuraWhose, CostRule, read_hook};
    let base = Script {
        cost_aura: Some(read_hook(|args| {
            vec![CostAura {
                rule: CostRule {
                    types: Some(vec![CardType::Spell]),
                    amount: Some(param(&args, "surcharge")),
                    ..CostRule::default()
                },
                whose: CostAuraWhose::All,
                ban: None,
            }]
        })),
        ..Script::default()
    };
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

pub(crate) fn plastanium_wall_before_5700() -> CardScripts {
    use crate::scripts::stinkyscape_plus::{
        c065_thorium_wall::embiggened_wall_before_balance_vi, c066_plastanium_wall::plastanium_wall,
    };
    CardScripts {
        base: plastanium_wall(embiggened_wall_before_balance_vi(), false),
        radiant: plastanium_wall(embiggened_wall_before_balance_vi(), false),
    }
}

pub(crate) fn thorium_wall_before_5700() -> CardScripts {
    use crate::scripts::stinkyscape_plus::c065_thorium_wall::embiggened_wall_before_balance_vi;
    CardScripts {
        base: embiggened_wall_before_balance_vi(),
        radiant: embiggened_wall_before_balance_vi(),
    }
}

pub(crate) fn yamato_cannon_before_5700() -> CardScripts {
    use crate::scripts::stinkyscape::c128_jlockeeds_yamato_cannon::cannon;
    CardScripts {
        base: cannon(0),
        radiant: cannon(0),
    }
}

/// R9131006: 2 Interceptors beside the Corvette, the Systems cast, and an Interceptor for every zone.
pub(crate) fn scape_before_9131() -> CardScripts {
    use crate::scripts::stinkyscape::c151_call_to_chaos_scape_edition::{CHAOS_SCAPE_EFFECTS, rolling};
    use jackioh_engine::subsystems::{self, ChaosEffectDef};
    const TABLE: &[ChaosEffectDef] = &{
        let mut entries = *CHAOS_SCAPE_EFFECTS.first_chunk::<10>().expect("ten entries");
        entries[1].label = "Summon a Drone Corvette and 2 Drone Interceptors";
        entries[1].build = subsystems::scape_corvettes_before_9131;
        entries[3].label = "Cast 2 different Radiant cards of Core System, Secure System, Unsecure System and Wild System, picked at random";
        entries[3].build = subsystems::scape_systems_before_9131;
        entries[5].label =
            "Summon a Drone Interceptor into each of your zones, unit and backrow, on top of any card there";
        entries[5].build = subsystems::scape_interceptors_before_9131;
        entries
    };
    rolling(TABLE)
}

pub(crate) fn scape_before_5700() -> CardScripts {
    use crate::scripts::stinkyscape::c151_call_to_chaos_scape_edition::{build_anomaly, rolling};
    use jackioh_engine::subsystems::{self, ChaosEffectDef, ChaosGroup};
    const TABLE: &[ChaosEffectDef] = &[
        ChaosEffectDef {
            name: "anomaly",
            group: ChaosGroup::Unique,
            label: "Replace your side of the field with a random Anomaly, any of the ten",
            build: build_anomaly,
        },
        ChaosEffectDef {
            name: "corvettes",
            group: ChaosGroup::Unique,
            label: "Summon 2 Drone Corvettes",
            build: subsystems::scape_corvettes_before_5700,
        },
        ChaosEffectDef {
            name: "battleship",
            group: ChaosGroup::Unique,
            label: "Summon the Drone Battleship",
            build: subsystems::scape_battleship_before_5700,
        },
        ChaosEffectDef {
            name: "systems",
            group: ChaosGroup::Unique,
            label: "Cast 2 different cards of Core System, Secure System, Unsecure System and Wild System, picked at random",
            build: subsystems::scape_systems_before_5700,
        },
        ChaosEffectDef {
            name: "pieces",
            group: ChaosGroup::Unique,
            label: "Add 3 random Starship Pieces to your hand, which cost (0)",
            build: subsystems::scape_pieces,
        },
        ChaosEffectDef {
            name: "interceptors",
            group: ChaosGroup::Unique,
            label: "Summon a Drone Interceptor into each of your unit zones, on top of any Unit there",
            build: subsystems::scape_interceptors_before_5700,
        },
        ChaosEffectDef {
            name: "launch",
            group: ChaosGroup::Unique,
            label: "Fuse 3 random Starship Pieces into your Dormant Starship, then launch it",
            build: subsystems::scape_launch_before_5700,
        },
        ChaosEffectDef {
            name: "weapons",
            group: ChaosGroup::Unique,
            label: "Add 2 random Radiant Weapons to your hand, which cost (0)",
            build: subsystems::scape_weapons_before_5700,
        },
        ChaosEffectDef {
            name: "market",
            group: ChaosGroup::More,
            label: "For the rest of the game, the Marketplace offers you a Call to Chaos for 20 Credits each turn",
            build: subsystems::scape_market_before_5700,
        },
        ChaosEffectDef {
            name: "recast",
            group: ChaosGroup::Other,
            label: "Cast a random Call to Chaos",
            build: subsystems::cast_random_call_to_chaos,
        },
    ];
    rolling(TABLE)
}

/// R767000, R5691000: S+ #8 before #5691, built here to keep its code level (R5558000).
pub(crate) fn drone_assembler_v3_before_5691() -> CardScripts {
    use crate::scripts::stinkyscape_plus::c008_drone_assembler_v3::assemble;
    CardScripts {
        base: assemble(false, false),
        radiant: assemble(true, false),
    }
}

/// R767000, R5691002: S #86 before #5691, built here to keep its code level (R5558000).
pub(crate) fn prototype_x2_before_5691() -> CardScripts {
    use crate::scripts::stinkyscape::c086_prototype_x2::{TRIBUTE_BEFORE_5691, arm};
    use jackioh_engine::prelude::Rarity;
    CardScripts {
        base: arm(Rarity::Epic, false, TRIBUTE_BEFORE_5691),
        radiant: arm(Rarity::Legendary, false, TRIBUTE_BEFORE_5691),
    }
}

/// R767000, R5691009: Core #24 before #5691, built here as S #86's.
pub(crate) fn efficiency_dividend_before_5691() -> CardScripts {
    use crate::scripts::core::c024_efficiency_dividend::{
        DIVIDEND_RADIANT_MANA, MODE_DAMAGE, MODE_HEAL, dividend,
    };
    use jackioh_engine::prelude::TargetDecl;
    use serde_json::json;
    let targets = || {
        vec![TargetDecl {
            for_modes: Some(vec![MODE_DAMAGE.to_string(), MODE_HEAL.to_string()]),
            ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "hero"] }))
        }]
    };
    CardScripts {
        base: dividend(0, targets()),
        radiant: dividend(DIVIDEND_RADIANT_MANA, targets()),
    }
}

/// R767000, R5236006: Core #79 Twinspell before Durability 1 (#5222), built here so its script's code
/// lines (R1846000) stay as they were.
fn twinspell_before_durability() -> CardScripts {
    CardScripts {
        base: c079_twinspell::twinspell(false, false),
        radiant: c079_twinspell::twinspell(true, false),
    }
}

/// R767000, R8513000: VG #38 Miho before a met condition forced Mighty. Built here, as Twinspell's
/// above: in its file the kept function would carry the script across the BUSTED line, and every pool
/// that reads that list with it (R1846000).
pub(crate) fn miho_before_8513() -> CardScripts {
    jackioh_engine::heroic::optional_mighty(miho_before_8907())
}

/// R767000, R8907000: VG #38 Miho before failed chance rolls counted, only coins, checked dice and crits. Built
/// here as `miho_before_8513` is. It covers the cards that roll too: their scripts note a failure, and the game
/// counts it only under a Miho without this mark.
pub(crate) fn miho_before_8907() -> CardScripts {
    jackioh_engine::heroic::rolled_only_mighty(miho_before_8853())
}

/// R767000, R8853000: the Sheep Token whose Radiant face was worth 3 Tributes. Built here, as are the three
/// below, so no card's code lines cross a level (R5558000).
pub(crate) fn sheep_before_8853() -> CardScripts {
    use crate::scripts::core::t_sheep::sheep;
    const RADIANT_WORTH: i32 = 3;
    CardScripts {
        base: sheep(jackioh_engine::config::SHEEP_TRIBUTE_VALUE),
        radiant: sheep(RADIANT_WORTH),
    }
}

/// R767000, R8853000: VG #38 Miho, whose Radiant face was Mighty after one Unlucky.
pub(crate) fn miho_before_8853() -> CardScripts {
    use crate::scripts::vainglorious::c038_miho::{UNLUCKY, face};
    const RADIANT_UNLUCKY: i32 = 1;
    CardScripts {
        base: face(UNLUCKY),
        radiant: face(RADIANT_UNLUCKY),
    }
}

/// R767000, R8853000: VG #150 Munion Seed, whose faces both grew by the base face's number.
pub(crate) fn munion_seed_before_8853() -> CardScripts {
    use crate::scripts::vainglorious::c150_munion_seed::{GROWTH, seed};
    CardScripts {
        base: seed(GROWTH),
        radiant: seed(GROWTH),
    }
}

/// R767000, R8853000: VG #194 Diamond Hands, whose Radiant face gained 10 Credits.
pub(crate) fn diamond_hands_before_8853() -> CardScripts {
    use crate::scripts::vainglorious::c194_diamond_hands::{CREDITS, hands};
    const RADIANT_CREDITS: i32 = 10;
    CardScripts {
        base: hands(CREDITS[0], false),
        radiant: hands(RADIANT_CREDITS, true),
    }
}

/// R767000, R5865659: VG #56 Healing Flask before its Activate declared the Book's target (#8684), built
/// here to keep its code level (R5558000).
pub(crate) fn healing_flask_before_8684() -> CardScripts {
    use jackioh_engine::effects::{CastDef, CastHow, CastNewArgs, cast_new};
    let mut scripts = crate::scripts::vainglorious::c056_healing_flask::script();
    for (face, radiant) in [(&mut scripts.base, false), (&mut scripts.radiant, true)] {
        face.target_checks.clear();
        for pour in &mut face.activations {
            pour.targets.clear();
            pour.run = hook(move |_ctx| {
                vec![cast_new(CastNewArgs {
                    def: CastDef {
                        def_id: "classic-003".to_string(),
                        radiant: Some(radiant),
                    }
                    .into(),
                    radiant: None,
                    how: CastHow::default(),
                })]
            });
        }
    }
    scripts
}

/// R767000, R10343014: C+ #65.5 Mythic Grape before #10343, a new hand of random Mythics; `priced`, before #8846, at
/// the declared `setCost` (R386). Built here, as the Large Smoothie's below, so that its file stays Simple (R5560000).
pub(crate) fn mythic_grape_before_10343(priced: bool) -> CardScripts {
    let [base, radiant] = [false, true].map(|radiant| Script {
        cry: Some(hook(move |ctx| {
            let cost = priced.then(|| param(&*ctx, "setCost"));
            let args = json!({ "query": { "rarity": "Mythic" }, "costOverride": cost, "radiant": radiant });
            vec![replace_hand_with_random(json_as(args))]
        })),
        ..Script::default()
    });
    CardScripts { base, radiant }
}

/// R767000, R5560000: S+ #18 Large Smoothie before its three Fruits came from its pool's simplest
/// cards. Built here, as Twinspell's above: in its file the kept function would carry the script across
/// the 20-line level, Simple, and every pool that draws the simplest cards with it (R5558000).
pub(crate) fn large_smoothie_before_5560() -> CardScripts {
    CardScripts {
        base: c017_smoothie::smoothie_before_5560(c018_large_smoothie::FRUITS, false),
        radiant: c017_smoothie::smoothie_before_5560(c018_large_smoothie::FRUITS, true),
    }
}

/// R767000, R5239009, R5559000: FvH #114 Kethspiracy before it read "simple" as `is_simple`. Frozen
/// here, as Twinspell's above: in its file the copy would move the card's 50 code lines, Involved,
/// across the 60-line level and every complexity reader's pool with it (R5558000).
pub(crate) fn kethspiracy_before_simple_level() -> CardScripts {
    /// As the card's file states them.
    const TRIBES: [Tag; 2] = [Tag::Human, Tag::Felinor];
    /// R5261002: as the card's file states them.
    const PIECE_TYPES: [CardType; 4] = [
        CardType::Unit,
        CardType::FieldSpell,
        CardType::Trap,
        CardType::FieldTrap,
    ];

    fn simple_tribesmen_before(ctx: &EffectContext<'_>) -> Vec<String> {
        let scope = CardScope {
            side: Some(ScopeSide::SelfSide),
            zones: vec![CardZone::Field, CardZone::Hand, CardZone::Library],
            types: Some(PIECE_TYPES.to_vec()),
            ..CardScope::default()
        };
        cards_in_card_scope(ctx, &scope, None)
            .into_iter()
            .filter(|scoped| scoped.matches)
            .map(|scoped| scoped.card)
            .filter(|card| tags_of(ctx.state, card).iter().any(|tag| TRIBES.contains(tag)))
            .filter(|card| is_simple(&card.def_id) && !is_starship_piece(ctx.state, card))
            .map(|card| card.id)
            .collect()
    }

    fn before(discounted: bool) -> Script {
        Script {
            cry: Some(hook(move |ctx| {
                let discount = if discounted { param(&*ctx, "discount") } else { 0 };
                let mut effects = Vec::new();
                for id in simple_tribesmen_before(ctx) {
                    let target = TargetSpec::Instance { instance_id: id };
                    effects.push(grant_keyword(GrantKeywordArgs {
                        target: target.clone(),
                        keyword: Keyword::StarshipPiece,
                    }));
                    if discounted {
                        effects.push(set_cost_mod(SetCostModArgs {
                            target: Some(target),
                            amount: -discount,
                            ..SetCostModArgs::default()
                        }));
                    }
                }
                effects
            })),
            ..Script::default()
        }
    }

    CardScripts {
        base: before(false),
        radiant: before(true),
    }
}

/// R5966000: the unit row, where a summoned Unit enters (R64, R688).
const UNIT_ROW: &[Row] = &[Row::Units];

/// R767000, R5966000: an Activate's gate before #5966: one entry zone in `rows`, and an enemy Unit to name
/// when `aimed` (R430), whether or not the Unit it summons would enter GIGA.
fn room_before_5966(rows: &'static [Row], aimed: bool) -> ConditionHook {
    condition_hook(move |c| {
        rows.iter()
            .any(|row| first_entry_zone(c.state, c.controller, *row).is_some())
            && (!aimed || !active_units_of(c.state, opponent_of(c.controller)).is_empty())
    })
}

/// R767000, R5966000: `scripts` with every Activate's gate as it stood before #5966. Built here rather than
/// in the cards' files, so no card's code lines cross a level (R5558000).
fn activates_before_5966(mut scripts: CardScripts, rows: &'static [Row], aimed: bool) -> CardScripts {
    for script in [&mut scripts.base, &mut scripts.radiant] {
        for activation in &mut script.activations {
            activation.can_activate = Some(room_before_5966(rows, aimed));
        }
    }
    scripts
}

/// R767000: starpiece assembler mk3's Activate before #5966 (R5966000).
pub(crate) fn starpiece_assembler_mk3_before_5966() -> CardScripts {
    activates_before_5966(
        crate::scripts::stinkyscape_plus_plus::c001_starpiece_assembler_mk3::script(),
        UNIT_ROW,
        true,
    )
}

/// R767000: starpiece assembler mk4's Activate before #5966 (R5966000).
pub(crate) fn starpiece_assembler_mk4_before_5966() -> CardScripts {
    activates_before_5966(
        crate::scripts::stinkyscape_plus_plus::c002_starpiece_assembler_mk4::script(),
        UNIT_ROW,
        true,
    )
}

/// R767000: starpiece assembler mk5's Activate before #5966 (R5966000).
pub(crate) fn starpiece_assembler_mk5_before_5966() -> CardScripts {
    activates_before_5966(
        crate::scripts::stinkyscape_plus_plus::c003_starpiece_assembler_mk5::script(),
        UNIT_ROW,
        true,
    )
}

/// R767000: spacemine launcher's Activate before #5966 (R5966000).
pub(crate) fn spacemine_launcher_before_5966() -> CardScripts {
    // R6510004.
    activates_before_5966(
        crate::scripts::stinkyscape_plus_plus::c006_spacemine_launcher::script_before_6510(),
        UNIT_ROW,
        true,
    )
}

/// R767000: above sky hangar's Activate before #5966 (R5966000).
pub(crate) fn above_sky_hangar_before_5966() -> CardScripts {
    activates_before_5966(
        crate::scripts::stinkyscape_plus_plus::c036_above_sky_hangar::script(),
        UNIT_ROW,
        false,
    )
}

/// R767000, R5966000: drone assembler v3's script before #5888, with the gate it had then.
pub(crate) fn drone_assembler_v3_before_5888() -> CardScripts {
    activates_before_5966(
        crate::scripts::stinkyscape_plus::c008_drone_assembler_v3::script_before_5888(),
        &BOTH_ROWS,
        true,
    )
}

/// R767000, R5966000: drone assembler v4's script before #5888, with the gate it had then.
pub(crate) fn drone_assembler_v4_before_5888() -> CardScripts {
    activates_before_5966(
        crate::scripts::stinkyscape_plus::c009_drone_assembler_v4::script_before_5888(),
        &BOTH_ROWS,
        true,
    )
}

/// R767000, R5966000: drone assembler v5's script before #5888, with the gate it had then.
pub(crate) fn drone_assembler_v5_before_5888() -> CardScripts {
    activates_before_5966(
        crate::scripts::stinkyscape_plus::c010_drone_assembler_v5::script_before_5888(),
        &BOTH_ROWS,
        true,
    )
}

/// R767000: drone assembler v3's Activate before #5966 (R5966000).
pub(crate) fn drone_assembler_v3_before_5966() -> CardScripts {
    activates_before_5966(
        crate::scripts::stinkyscape_plus::c008_drone_assembler_v3::script(),
        &BOTH_ROWS,
        true,
    )
}

/// R767000: drone assembler v4's Activate before #5966 (R5966000).
pub(crate) fn drone_assembler_v4_before_5966() -> CardScripts {
    activates_before_5966(
        crate::scripts::stinkyscape_plus::c009_drone_assembler_v4::script(),
        &BOTH_ROWS,
        true,
    )
}

/// R767000: drone assembler v5's Activate before #5966 (R5966000).
pub(crate) fn drone_assembler_v5_before_5966() -> CardScripts {
    activates_before_5966(
        crate::scripts::stinkyscape_plus::c010_drone_assembler_v5::script(),
        &BOTH_ROWS,
        true,
    )
}

/// R767000: crawler assembly line's Activate before #5966 (R5966000).
pub(crate) fn crawler_assembly_line_before_5966() -> CardScripts {
    activates_before_5966(
        crate::scripts::stinkyscape_plus::c136_crawler_assembly_line::script(),
        UNIT_ROW,
        false,
    )
}

/// R767000: icarus's Activate before #5966 (R5966000).
pub(crate) fn icarus_before_5966() -> CardScripts {
    activates_before_5966(
        crate::scripts::stinkyscape_plus::c160_icarus::script(),
        UNIT_ROW,
        false,
    )
}

/// A `KEPT_SCRIPTS` row: `ID`, key (a version or a `FRAGMENT_KEY`, R4779000), and the `fn` building
/// that version's scripts.
pub type KeptScript = (&'static str, &'static str, fn() -> CardScripts);

/// R4779000: `"fragment:<stem>"`, `<stem>` a file name in `crates/cards/patches/pending/` less `.json`.
pub const FRAGMENT_KEY: &str = "fragment:";

/// R4779000: the index into `order` (oldest first) of the version `key` stands for, `fragments` each
/// shipped version's stem. A version stands for itself; a `FRAGMENT_KEY` for the version just before
/// the first naming its stem (`None` if that is the first), or the newest while none does, since every
/// version so far ran the script it keeps.
pub fn resolve_kept_key(key: &str, order: &[String], fragments: &IndexMap<String, String>) -> Option<usize> {
    let Some(stem) = key.strip_prefix(FRAGMENT_KEY) else {
        return order.iter().position(|version| version == key);
    };
    match order
        .iter()
        .position(|version| fragments.get(version).is_some_and(|shipped| shipped == stem))
    {
        Some(at) => at.checked_sub(1),
        None => order.len().checked_sub(1),
    }
}

/// `history.json`, as `build.rs` writes it.
#[derive(Deserialize, Default)]
struct History {
    #[serde(default)]
    order: Vec<String>,
    #[serde(default)]
    versions: Vec<VersionDelta>,
    /// Where each card's entry changes among `versions`; a card no version changes has no row.
    #[serde(default)]
    cards: IndexMap<String, Vec<(usize, Place)>>,
    /// R1371000: `patches/aliases.json`'s map, each old name to its new one; empty before the retcon.
    #[serde(default)]
    aliases: IndexMap<String, String>,
    /// R2532000: `patches/aliases.json`'s `marked`: for each older scheme a marked file can name, each
    /// of its names a later retcon renamed, to its name now.
    #[serde(default)]
    marked: IndexMap<String, IndexMap<String, String>>,
    /// R4779000: each version's pending-fragment stem, where `patches.json` records it.
    #[serde(default)]
    fragments: IndexMap<String, String>,
    /// R4779000: each `KEPT_SCRIPTS` key resolved once (`resolve_kept_key`), `None` if it names no
    /// shipped version.
    #[serde(skip)]
    kept_at: Vec<Option<usize>>,
    /// Each carried version's place in `versions`.
    #[serde(skip)]
    carried_at: IndexMap<String, usize>,
    /// `kept_row`'s indexes: each version's place in `order`, each id's `KEPT_SCRIPTS` rows.
    #[serde(skip)]
    order_at: IndexMap<String, usize>,
    #[serde(skip)]
    kept_rows: IndexMap<&'static str, Vec<usize>>,
}

/// R2173000: a `card_metrics/<version>.json`: the BUSTED and complicated lists, and the Involved,
/// Standard and simple ones where it kept them (R5558000).
#[derive(Deserialize, Default)]
struct ListsFile {
    busted: Vec<String>,
    complicated: Vec<String>,
    #[serde(default)]
    involved: Option<Vec<String>>,
    #[serde(default)]
    standard: Option<Vec<String>>,
    #[serde(default)]
    simple: Option<Vec<String>>,
}

/// What turns a catalog entry back into a snapshot's: top-level keys set to the snapshot's values,
/// and keys the snapshot's entry did not have.
#[derive(Deserialize, Default)]
struct DefPatch {
    #[serde(default)]
    set: Map<String, Value>,
    #[serde(default)]
    unset: Vec<String>,
}

/// A `DefPatch`'s faces, typed: `set`'s `Map` would sort their `grants`.
#[derive(Deserialize)]
struct FacesPatch {
    set: PatchedFaces,
}

#[derive(Deserialize)]
struct PatchedFaces {
    #[serde(default)]
    base: Option<CardFace>,
    #[serde(default)]
    radiant: Option<CardFace>,
}

/// How a carried version holds a card, as `build.rs`'s `cards` writes it.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(from = "Option<i64>")]
enum Place {
    /// Its snapshot has no entry for it.
    Absent,
    /// `catalog.json`'s own entry.
    Current,
    /// `catalog.json`'s entry under this one of `PATCHES`.
    Patched(usize),
}

impl From<Option<i64>> for Place {
    fn from(written: Option<i64>) -> Place {
        match written {
            None => Place::Current,
            Some(patch) => usize::try_from(patch).map_or(Place::Absent, Place::Patched),
        }
    }
}

/// One carried version and the tables it reads.
#[derive(Deserialize, Default)]
struct VersionDelta {
    #[serde(default)]
    version: String,
    #[serde(default, rename = "winRates")]
    win_rates: Option<usize>,
    /// R3882000: its win rates of record, when it has a `records/<version>.json`. Only the record reads
    /// them, never a fold's CN Tech (R3049000).
    #[serde(default)]
    records: Option<usize>,
    /// R2173000: its lists, when it has a file.
    #[serde(default, rename = "cardLists")]
    card_lists: Option<usize>,
}

impl History {
    /// The carried version `version`'s place in `versions`.
    fn at(&self, version: &str) -> Option<usize> {
        self.carried_at.get(version).copied()
    }

    /// How the version at `at` holds `id`; an id `catalog.json` lacks reads as `Current`.
    fn place(&self, id: &str, at: usize) -> Place {
        let places = self.cards.get(id).map_or(&[][..], Vec::as_slice);
        match places.partition_point(|(from, _)| *from <= at).checked_sub(1) {
            Some(last) => places[last].1,
            None => Place::Current,
        }
    }

    /// The stretches of versions from `from` on that hold `id` alike, oldest first: each its first and last
    /// version's place in `versions`.
    fn places_of(&self, id: &str, from: usize) -> Vec<(usize, usize, Place)> {
        let mut out: Vec<(usize, usize, Place)> = Vec::new();
        let mut first = from;
        while first < self.versions.len() {
            let next = self
                .cards
                .get(id)
                .and_then(|places| places.iter().map(|(at, _)| *at).find(|at| *at > first))
                .unwrap_or(self.versions.len());
            out.push((first, next - 1, self.place(id, first)));
            first = next;
        }
        out
    }
}

static HISTORY: LazyLock<History> = LazyLock::new(|| {
    let mut history: History = serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/history.json")))
        .unwrap_or_else(|error| panic!("crates/cards/build.rs's history.json: {error}"));
    history.kept_at = KEPT_SCRIPTS
        .iter()
        .map(|(_, key, _)| resolve_kept_key(key, &history.order, &history.fragments))
        .collect();
    for (at, version) in history.order.iter().enumerate() {
        history.order_at.entry(version.clone()).or_insert(at);
    }
    for (at, delta) in history.versions.iter().enumerate() {
        history.carried_at.entry(delta.version.clone()).or_insert(at);
    }
    for (at, (id, _, _)) in KEPT_SCRIPTS.iter().enumerate() {
        history.kept_rows.entry(*id).or_default().push(at);
    }
    history
});

/// One of `build.rs`'s tables beside `history.json`, each read when first asked for: a card's record needs no
/// definition, and most games need neither.
fn table_file<T: for<'de> Deserialize<'de>>(name: &str, text: &'static str) -> Vec<T> {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("crates/cards/build.rs's {name}: {error}"))
}

/// Every patch a carried version's entry differs from `catalog.json`'s by, each once.
static PATCHES: LazyLock<Vec<DefPatch>> = LazyLock::new(|| table_file("history_patches.json", PATCHES_JSON));

/// `PATCHES`' faces, each at its patch's index.
static PATCHED_FACES: LazyLock<Vec<FacesPatch>> =
    LazyLock::new(|| table_file("history_patches.json", PATCHES_JSON));

static PATCHES_JSON: &str = include_str!(concat!(env!("OUT_DIR"), "/history_patches.json"));

/// R1329000: every table a version's `win_rates/<version>.json` or `records/<version>.json` holds, each once.
static WIN_RATES: LazyLock<Vec<WinRateTable>> = LazyLock::new(|| {
    table_file(
        "history_win_rates.json",
        include_str!(concat!(env!("OUT_DIR"), "/history_win_rates.json")),
    )
});

/// R2173000: every pair of lists a version's `card_metrics/<version>.json` holds, each once.
static CARD_LISTS: LazyLock<Vec<ListsFile>> = LazyLock::new(|| {
    table_file(
        "history_card_lists.json",
        include_str!(concat!(env!("OUT_DIR"), "/history_card_lists.json")),
    )
});

/// Each carried version's catalog, in `HISTORY.versions`' order, built on first use.
static BUILT: LazyLock<Vec<OnceLock<ShippedCatalog>>> =
    LazyLock::new(|| HISTORY.versions.iter().map(|_| OnceLock::new()).collect());

/// R5558000: each of `CARD_LISTS`, sorted on first use, shared by a version's catalog and its
/// past ids' levels.
static LISTS_BUILT: LazyLock<Vec<OnceLock<CardLists>>> =
    LazyLock::new(|| CARD_LISTS.iter().map(|_| OnceLock::new()).collect());

/// R767000: every shipped version this build carries, oldest first: all but the newest.
pub fn carried_versions() -> Vec<&'static str> {
    HISTORY
        .versions
        .iter()
        .filter(|delta| delta.version != crate::CATALOG_VERSION)
        .map(|delta| delta.version.as_str())
        .collect()
}

/// R4382000: `id`'s eras among the carried versions, oldest first, each its first and last version:
/// runs over which its definition (its `Place`) and covering `KEPT_SCRIPTS` row stay the same,
/// a version lacking the card ending one. Builds no catalog.
pub fn card_eras(id: &str) -> Vec<(&'static str, &'static str)> {
    if !CATALOG.contains_key(id) {
        return Vec::new();
    }
    let mut eras: Vec<(&'static str, &'static str)> = Vec::new();
    let mut before: Option<(Place, Option<usize>)> = None;
    for (at, delta) in HISTORY
        .versions
        .iter()
        .enumerate()
        .filter(|(_, delta)| delta.version != crate::CATALOG_VERSION)
    {
        let place = HISTORY.place(id, at);
        if place == Place::Absent {
            before = None;
            continue;
        }
        let era = (place, kept_row(&delta.version, id));
        match eras.last_mut() {
            Some((_, last)) if before == Some(era) => *last = delta.version.as_str(),
            _ => eras.push((delta.version.as_str(), delta.version.as_str())),
        }
        before = Some(era);
    }
    eras
}

/// R767000: a carried version's catalog, what `register_all` registers; `None` for the build's own or
/// one it does not carry.
pub fn shipped_catalog(version: &str) -> Option<&'static ShippedCatalog> {
    if version == crate::CATALOG_VERSION {
        return None;
    }
    let at = HISTORY.at(version)?;
    Some(BUILT[at].get_or_init(|| build(at)))
}

/// R1371000: an unmarked file's version name now (`patches/aliases.json`). Only such a reader asks:
/// marked files and the build name versions the new way, and an old name the retcon reused names
/// another catalog there.
pub fn current_version_name(unmarked: &str) -> &str {
    version_alias(unmarked).unwrap_or(unmarked)
}

/// R1371000: the new name of a version the retcon renamed, `None` for any other name.
pub fn version_alias(old: &str) -> Option<&'static str> {
    HISTORY.aliases.get(old).map(String::as_str)
}

/// R2532000: a version name from a file of `scheme` now (`VERSIONS_SCHEME` is today's): scheme 1's
/// through `version_alias`, an older marked file's through `patches/aliases.json`'s `marked`.
pub fn version_name_from(scheme: u32, name: &str) -> &str {
    version_alias_from(scheme, name).unwrap_or(name)
}

/// R2532000: the name now of a version a retcon renamed since `scheme`, `None` for any other name.
pub fn version_alias_from(scheme: u32, name: &str) -> Option<&'static str> {
    if scheme <= 1 {
        return version_alias(name);
    }
    HISTORY
        .marked
        .get(&scheme.to_string())?
        .get(name)
        .map(String::as_str)
}

/// R388: every shipped catalog version from `patches.json`, in release order.
pub fn shipped_versions() -> Vec<&'static str> {
    HISTORY.order.iter().map(String::as_str).collect()
}

/// R388, R5575000: the catalog of any shipped version in `patches.json`.
pub fn catalog_at(version: &str) -> Option<&'static ShippedCatalog> {
    let at = HISTORY.at(version)?;
    Some(BUILT[at].get_or_init(|| build(at)))
}

/// R5558000: the lists `version` kept (R2173000), sorted, unbuilt: what its past ids read their
/// complexity level off. `None` for a version not carried or one that kept none.
pub fn card_lists_at(version: &str) -> Option<&'static CardLists> {
    let delta = &HISTORY.versions[HISTORY.at(version)?];
    let at = delta.card_lists?;
    Some(LISTS_BUILT[at].get_or_init(|| lists_of(&CARD_LISTS, delta).unwrap_or_default().sorted()))
}

/// R388: a shipped version's carried catalog; `None` for one `patches.json` does not hold.
pub fn catalog_defs_at(version: &str) -> Option<&'static CardDefs> {
    catalog_at(version).map(|catalog| catalog.defs())
}

/// R388: `catalog_defs_at` without R5575000's entries, copied, for `GET /api/catalog/:version`.
pub fn snapshot_defs_at(version: &str) -> Option<CardDefs> {
    let beside = carried_beside(HISTORY.at(version)?);
    let defs = catalog_defs_at(version)?;
    Some(
        defs.iter()
            .filter(|(id, _)| !beside.contains(*id))
            .map(|(id, def)| (id.clone(), def.clone()))
            .collect(),
    )
}

/// R5575000: the ids the snapshot at `at` lacks (R1420) that its cards' `refs` name, transitively, and R8363004:
/// every card of a held single-player set, which a pinned puzzle folds and no snapshot will ever hold.
fn carried_beside(at: usize) -> IndexSet<String> {
    let absent = |id: &str| HISTORY.place(id, at) == Place::Absent;
    let refs_of = |id: &str| -> Vec<String> {
        let patch = match HISTORY.place(id, at) {
            Place::Patched(patch) => Some(&PATCHES[patch]),
            Place::Absent | Place::Current => None,
        };
        match patch.and_then(|patch| patch.set.get("refs")) {
            Some(refs) => serde_json::from_value(refs.clone()).unwrap_or_default(),
            None if patch.is_some_and(|patch| patch.unset.iter().any(|key| key == "refs")) => Vec::new(),
            None => CATALOG
                .get(id)
                .and_then(|def| def.refs.clone())
                .unwrap_or_default(),
        }
    };
    let mut todo: Vec<String> = CATALOG
        .keys()
        .filter(|id| !absent(id))
        .flat_map(|id| refs_of(id))
        .chain(
            CATALOG
                .values()
                .filter(|def| HELD_SINGLE_PLAYER_SETS.contains(&def.set))
                .map(|def| def.id.clone()),
        )
        .collect();
    let mut beside = IndexSet::new();
    while let Some(id) = todo.pop() {
        if absent(&id) && CATALOG.contains_key(&id) && beside.insert(id.clone()) {
            todo.extend(refs_of(&id));
        }
    }
    beside
}

/// `CATALOG` in order without the ids it lacked but `carried_beside`'s, each changed id's raw entry
/// patched back, and the scripts kept for it.
fn build(at: usize) -> ShippedCatalog {
    let delta = &HISTORY.versions[at];
    let beside = carried_beside(at);
    let mut defs = CardDefs::new();
    for (id, def) in CATALOG.iter() {
        let place = HISTORY.place(id, at);
        if place == Place::Absent && !beside.contains(id) {
            continue;
        }
        defs.insert(id.clone(), placed(&delta.version, id, def, place));
    }
    let scripts = defs
        .keys()
        .filter_map(|id| kept_row(&delta.version, id).map(|at| (id.clone(), (KEPT_SCRIPTS[at].2)())))
        .collect();
    let mut shipped =
        ShippedCatalog::new(&delta.version, defs, scripts).with_win_rates(table_of(&WIN_RATES, delta));
    if copies_drop_numbers_at(&delta.version) {
        shipped = shipped.with_copies_dropping_numbers();
    }
    if four_mana_at(&delta.version) {
        shipped = shipped.with_mana_cap(EARLIER_MAX_MANA);
    }
    if launches_cost_4_at(&delta.version) {
        shipped = shipped.with_launch_cost(EARLIER_STARSHIP_LAUNCH_COST);
    }
    if remembers_unboosted_at(&delta.version) {
        shipped = shipped.with_unboosted_memory();
    }
    if refreshes_every_attack_at(&delta.version) {
        shipped = shipped.with_every_attack_refreshed();
    }
    if offers_any_price_at(&delta.version) {
        shipped = shipped.with_offers_at_any_price();
    }
    if rolls_market_cards_at(&delta.version) {
        shipped = shipped.with_rolled_market_cards();
    }
    if costs_stop_at_4_at(&delta.version) {
        shipped = shipped.with_card_cost_cap(EARLIER_CARD_COST_CAP);
    }
    match card_lists_at(&delta.version) {
        Some(lists) => shipped.with_card_lists(lists.clone()),
        None => shipped,
    }
}

/// `version`'s definition of `id`, `now` the catalog's: patched back where `place` says so.
fn placed(version: &str, id: &str, now: &CardDef, place: Place) -> CardDef {
    match place {
        Place::Patched(patch) => {
            let faces = &PATCHED_FACES[patch].set;
            CardDef {
                base: faces.base.as_ref().unwrap_or(&now.base).clone(),
                radiant: faces.radiant.as_ref().unwrap_or(&now.radiant).clone(),
                ..patched(version, id, RAW.get(id), &PATCHES[patch])
            }
        }
        Place::Absent | Place::Current => now.clone(),
    }
}

/// `version`'s definition of `id`: the catalog's raw entry with `patch` applied.
fn patched(version: &str, id: &str, raw: Option<&Value>, patch: &DefPatch) -> CardDef {
    let mut entry = raw.and_then(Value::as_object).cloned().unwrap_or_default();
    for key in &patch.unset {
        entry.remove(key);
    }
    for (key, value) in &patch.set {
        entry.insert(key.clone(), value.clone());
    }
    serde_json::from_value(Value::Object(entry)).unwrap_or_else(|error| {
        panic!("crates/cards/patches/{version}.json: \"{id}\" does not read as a card: {error}")
    })
}

/// R767000: the row of `kept` whose script `id` ran on `version`: the one kept at the earliest version
/// at or after it in `order`, since a script is kept under the last version that ran it. R4779000:
/// `keys` holds each row's resolved key. R3538002: an index, so a kept script builds once. `None` when
/// none is or `order` lacks `version`.
#[cfg(test)]
fn covering_at<T>(
    order: &[String],
    kept: &[(&str, &str, T)],
    keys: &[Option<usize>],
    version: &str,
    id: &str,
) -> Option<usize> {
    let from = order.iter().position(|listed| listed == version)?;
    let rows = kept
        .iter()
        .enumerate()
        .filter(|(_, (kept_id, _, _))| *kept_id == id);
    covering_in(from, rows.map(|(at, _)| at), keys)
}

/// `covering_at` over one id's `rows`.
fn covering_in(from: usize, rows: impl Iterator<Item = usize>, keys: &[Option<usize>]) -> Option<usize> {
    rows.filter_map(|at| Some((keys[at]?, at)))
        .filter(|(key, _)| *key >= from)
        .min_by_key(|(key, _)| *key)
        .map(|(_, at)| at)
}

/// R767000, R4779000: by every row's key as `HISTORY` resolved it, through its indexes.
fn kept_row(version: &str, id: &str) -> Option<usize> {
    let from = *HISTORY.order_at.get(version)?;
    let rows = HISTORY.kept_rows.get(id)?;
    covering_in(from, rows.iter().copied(), &HISTORY.kept_at)
}

/// R1266000, R1329000: its `win_rates/<version>.json`, or with no file the empty table every version
/// before v0.3.15 shipped with.
fn table_of(tables: &[WinRateTable], delta: &VersionDelta) -> WinRateTable {
    delta
        .win_rates
        .map_or_else(WinRateTable::default, |at| tables[at].clone())
}

/// R2173000: its `card_metrics/<version>.json`, or none with no file, as every version before the
/// first card reading them, whose folds read the build's. R5558000: its level and simple lists too.
fn lists_of(files: &'static [ListsFile], delta: &VersionDelta) -> Option<CardLists> {
    let file = &files[delta.card_lists?];
    let ids = |list: &'static Vec<String>| list.iter().map(String::as_str).collect();
    let kept = |list: &'static Option<Vec<String>>| list.as_ref().map(ids);
    Some(CardLists {
        busted: ids(&file.busted),
        complicated: ids(&file.complicated),
        involved: kept(&file.involved),
        standard: kept(&file.standard),
        simple: kept(&file.simple),
    })
}

/// R3538002: the oldest version the browser's module carries (`BROWSER_CARRIED_FROM`), so every host
/// walks the same past.
const PAST_FROM: &str = env!("JACKIOH_PAST_FROM");

/// R8356000: `PAST_FROM`, for the server.
pub fn browser_carried_from() -> &'static str {
    PAST_FROM
}

/// R3538002: `catalog.json` parsed once, what a carried version's definition is patched from.
static RAW: LazyLock<Map<String, Value>> = LazyLock::new(|| {
    serde_json::from_str(catalog_json()).unwrap_or_else(|error| panic!("crates/cards/catalog.json: {error}"))
});

/// R3538002: whether one could stand in for the other without changing a game: cost, tags, numbers
/// and both faces, not the name, flavor, wording or `loc`.
fn plays_alike(a: &CardDef, b: &CardDef) -> bool {
    a.type_ == b.type_
        && a.rarity == b.rarity
        && a.tags == b.tags
        && a.cost == b.cost
        && a.params == b.params
        && a.base == b.base
        && a.radiant == b.radiant
}

/// R3538002: a stretch of carried versions a card played alike through, `first` and `last` indexing
/// `HISTORY.versions`; `def` has the past id `<card>@<last version>`.
struct Run {
    first: usize,
    last: usize,
    def: CardDef,
}

/// R3538002: every card's play-alike runs from `PAST_FROM` on, each card's built the first time it is asked
/// for its past; tier pools never touch it.
static PAST: LazyLock<IndexMap<&'static str, OnceLock<Vec<Run>>>> =
    LazyLock::new(|| CATALOG.keys().map(|id| (id.as_str(), OnceLock::new())).collect());

/// R3538002: `card`'s runs; `None` for an id the catalog lacks.
fn runs_of(card: &str) -> Option<&'static [Run]> {
    let (id, runs) = PAST.get_key_value(card)?;
    Some(runs.get_or_init(|| {
        let from = HISTORY.at(PAST_FROM).unwrap_or(HISTORY.versions.len());
        build_runs(&HISTORY, id, from, |version, place| {
            placed(version, id, &CATALOG[*id], place)
        })
    }))
}

/// R3538002: `id`'s runs in `history` from `from` on, `def_at` its definition as a version and a place hold it:
/// one look at each stretch of versions holding it alike, not at every version.
fn build_runs(history: &History, id: &str, from: usize, def_at: impl Fn(&str, Place) -> CardDef) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for (first, last, place) in history.places_of(id, from) {
        if place == Place::Absent {
            continue;
        }
        let version = &history.versions[last].version;
        let mut def = def_at(version, place);
        def.id = format!("{id}@{version}");
        push_run(&mut runs, first, last, def);
    }
    runs
}

/// R3538002, R8459000: each card's past definitions at the build's version, oldest first, held in `PAST`:
/// what every search of the past reads. Each card's are worked out the first time they are asked for.
static OWN_PAST: LazyLock<IndexMap<&'static str, OnceLock<Vec<&'static CardDef>>, IdHash>> =
    LazyLock::new(|| CATALOG.keys().map(|id| (id.as_str(), OnceLock::new())).collect());

/// R3538002: `card`'s past definitions at `version`, `past_ids`' in its order, when `version` is the
/// build's; `None` for any other, which `past_ids` answers.
pub fn own_past_defs(card: &str, version: &str) -> Option<&'static [&'static CardDef]> {
    if version != crate::CATALOG_VERSION {
        return None;
    }
    let Some((id, defs)) = OWN_PAST.get_key_value(card) else {
        return Some(&[]);
    };
    Some(defs.get_or_init(|| {
        let (Some(runs), Some(own)) = (runs_of(id), HISTORY.at(version)) else {
            return Vec::new();
        };
        past_runs(runs, own, &CATALOG[*id])
            .into_iter()
            .map(|run| &run.def)
            .collect()
    }))
}

/// R3538002: `def` (over `first` to `last`) joins the newest run if it plays alike, else opens one.
fn push_run(runs: &mut Vec<Run>, first: usize, last: usize, def: CardDef) {
    match runs.last_mut() {
        Some(run) if plays_alike(&run.def, &def) => {
            run.last = last;
            run.def = def;
        }
        _ => runs.push(Run { first, last, def }),
    }
}

/// R3538002: each run that ended before `version` and plays differently from the card then, oldest
/// first, keeping only the latest of runs that play alike each other. Empty for an unknown version.
/// R8459000: the card then is `catalog.json`'s only for the card itself (not `past`) at the build's version.
pub fn past_ids(card: &str, version: &str, past: bool) -> Vec<String> {
    if !past && let Some(defs) = own_past_defs(card, version) {
        return defs.iter().map(|def| def.id.clone()).collect();
    }
    let (Some(runs), Some(reference)) = (runs_of(card), HISTORY.at(version)) else {
        return Vec::new();
    };
    past_ids_in(runs, reference, past, None)
}

/// `past_ids` over `runs`, `current` the card at the build's version: the card then is the run reaching
/// `reference` for a past id or a carried version.
fn past_ids_in(runs: &[Run], reference: usize, past: bool, current: Option<&CardDef>) -> Vec<String> {
    let now = match current {
        Some(now) if !past => now,
        _ => match runs
            .iter()
            .find(|run| run.first <= reference && reference <= run.last)
        {
            Some(run) => &run.def,
            None => return Vec::new(),
        },
    };
    past_runs(runs, reference, now)
        .iter()
        .map(|run| run.def.id.clone())
        .collect()
}

/// R8459000: `past_ids` over `runs`; the run reaching `reference` is past when it plays unlike `now`, as a
/// pending change makes it at the build's version.
fn past_runs<'a>(runs: &'a [Run], reference: usize, now: &CardDef) -> Vec<&'a Run> {
    let mut out: Vec<&Run> = Vec::new();
    for run in runs.iter().rev() {
        if run.last > reference || plays_alike(&run.def, now) {
            continue;
        }
        if out.iter().any(|kept| plays_alike(&run.def, &kept.def)) {
            continue;
        }
        out.push(run);
    }
    out.reverse();
    out
}

/// R8459000: the cards whose pending change moves one of `fields`: the lines their ship writes.
pub(crate) fn pending_moved(fields: &[&str]) -> Vec<String> {
    let Some(own) = HISTORY.at(crate::CATALOG_VERSION) else {
        return Vec::new();
    };
    CATALOG
        .keys()
        .filter(|id| {
            let (Place::Patched(patch), Some(now)) =
                (HISTORY.place(id, own), RAW.get(*id).and_then(Value::as_object))
            else {
                return false;
            };
            let patch = &PATCHES[patch];
            let mut then = now.clone();
            for key in &patch.unset {
                then.remove(key);
            }
            for (key, value) in &patch.set {
                then.insert(key.clone(), value.clone());
            }
            moves_fields(&then, now, fields)
        })
        .cloned()
        .collect()
}

/// R8459000: whether two raw entries differ in one of `fields` as `patches ship`'s `changed_fields` reads them.
fn moves_fields(then: &Map<String, Value>, now: &Map<String, Value>, fields: &[&str]) -> bool {
    fields.iter().any(|field| {
        let Some((face, key)) = field.split_once('.') else {
            return then.get(*field) != now.get(*field);
        };
        let (Some(was), Some(is)) = (
            then.get(face).and_then(Value::as_object),
            now.get(face).and_then(Value::as_object),
        ) else {
            return false;
        };
        let texts = key == "text"
            && was.get(key).is_some_and(Value::is_string)
            && is.get(key).is_some_and(Value::is_string);
        if !texts {
            return was.get(key) != is.get(key);
        }
        let printed = |entry: &Map<String, Value>| {
            let kind = if face == "radiant" {
                FaceKind::Radiant
            } else {
                FaceKind::Base
            };
            serde_json::from_value::<CardDef>(Value::Object(entry.clone()))
                .map(|def| fill_params(&def, kind, None))
                .ok()
        };
        match (printed(then), printed(now)) {
            (Some(was), Some(is)) => was != is,
            _ => was.get(key) != is.get(key),
        }
    })
}

/// R3538002: a past id's definition: the run whose last version is the id's. `None` for any other id.
pub fn past_def(past_id: &str) -> Option<&'static CardDef> {
    let (card, version) = jackioh_engine::catalog::split_past_id(past_id)?;
    runs_of(card)?
        .iter()
        .find_map(|run| (HISTORY.versions[run.last].version == version).then_some(&run.def))
}

/// R9533001: what `card`, as it stood at `at`, is called in a game of `version`: the card itself while it
/// plays alike, else the past id a pool finds it by (`past_ids`). `None` when either version lacks it.
pub fn card_as_of(card: &str, at: &str, version: &str) -> Option<String> {
    let runs = runs_of(card)?;
    let run_at = |place: usize| {
        runs.iter()
            .find(|run| run.first <= place && place <= run.last)
            .map(|run| &run.def)
    };
    let then = run_at(HISTORY.at(at)?)?;
    // A test's catalog is no shipped version: read as the build's.
    let (reference, now) = match HISTORY.at(version).filter(|_| version != crate::CATALOG_VERSION) {
        Some(reference) => (reference, run_at(reference)?),
        None => (HISTORY.at(crate::CATALOG_VERSION)?, CATALOG.get(card)?),
    };
    if plays_alike(then, now) {
        return Some(card.to_string());
    }
    past_runs(runs, reference, now)
        .into_iter()
        .find(|run| plays_alike(&run.def, then))
        .map(|run| run.def.id.clone())
}

/// R9533001: whether what `key` marks the start of (`resolve_kept_key`) had begun by `version`; at the
/// build's version, a test's or an unknown one, it had.
pub fn begun_by(key: &str, version: &str) -> bool {
    if version == crate::CATALOG_VERSION {
        return true;
    }
    let Some(&at) = HISTORY.order_at.get(version) else {
        return true;
    };
    resolve_kept_key(key, &HISTORY.order, &HISTORY.fragments).is_none_or(|before| before < at)
}

/// R3538002: one built kept script per `KEPT_SCRIPTS` row, shared by every past version it covers.
static KEPT_BUILT: LazyLock<Vec<OnceLock<CardScripts>>> =
    LazyLock::new(|| (0..KEPT_SCRIPTS.len()).map(|_| OnceLock::new()).collect());

/// R3538002: the kept script covering its version, `None` for one with no kept row, which runs its
/// card's own.
pub fn past_scripts(past_id: &str) -> Option<&'static CardScripts> {
    let (card, version) = jackioh_engine::catalog::split_past_id(past_id)?;
    let at = kept_row(version, card)?;
    Some(KEPT_BUILT[at].get_or_init(|| (KEPT_SCRIPTS[at].2)()))
}

/// R3538000: every frozen win-rate table, each card's `(wins, games)`, in `WIN_RATES`' order.
static TABLE_ROWS: LazyLock<Vec<IndexMap<String, (i32, i32)>>> = LazyLock::new(|| {
    WIN_RATES
        .iter()
        .map(|table| {
            table
                .cards
                .iter()
                .map(|row| (row.id.clone(), (row.wins, row.games)))
                .collect()
        })
        .collect()
});

/// R3538000: the newest table from `PAST_FROM` on holding a row for `card` with at least
/// `WIN_RATE_RECORD_MIN_GAMES` games. `None` for an unknown version or when none names the card.
pub fn record_at(card: &str, version: &str) -> Option<(i32, i32)> {
    record_in(&HISTORY.versions, &TABLE_ROWS, PAST_FROM, card, version)
}

/// `record_at` over `versions` and their `rows`, walked back to `from`. R3882000: a version's win
/// rates of record when it ships them, else its `win_rates/` table (R3538000).
fn record_in(
    versions: &[VersionDelta],
    rows: &[IndexMap<String, (i32, i32)>],
    from: &str,
    card: &str,
    version: &str,
) -> Option<(i32, i32)> {
    let reference = versions.iter().position(|delta| delta.version == version)?;
    let from = versions.iter().position(|delta| delta.version == from)?;
    let mut at = reference + 1;
    while at > from {
        at -= 1;
        let Some(table_at) = versions[at].records.or(versions[at].win_rates) else {
            continue;
        };
        if let Some(&(wins, games)) = rows[table_at].get(card)
            && games >= WIN_RATE_RECORD_MIN_GAMES
        {
            return Some((wins, games));
        }
    }
    None
}

/// R767000: a script kept for it, or the build's own.
pub fn has_script_at(version: &str, id: &str) -> bool {
    kept_row(version, id).is_some() || REGISTRY.iter().any(|(registered, _)| *registered == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// R4779000: the version `KEPT_SCRIPTS[at]`'s key stands for, as `HISTORY` resolved it.
    fn kept_version(at: usize) -> Option<&'static str> {
        HISTORY.kept_at[at].map(|key| HISTORY.order[key].as_str())
    }

    /// R767000, R3538002: a kept script runs on every version it covers, so from v0.5.0 on each declares
    /// its kept version's numbers (`param` refuses an undeclared one). Flak mk3 to mk5 rolled `least` to
    /// `most` from v0.5.9 and dealt `damage` from v0.5.7b to v0.5.8b, so that script is kept at v0.5.8b,
    /// not v0.5.7 (#3800, S+ #33).
    #[test]
    fn r767000_from_v0_5_0_on_a_kept_script_covers_only_versions_declaring_its_numbers() {
        let keys = |version: &str, id: &str| -> Option<Vec<String>> {
            let def = catalog_defs_at(version)?.get(id)?;
            Some(
                def.params
                    .iter()
                    .flatten()
                    .map(|param| param.key.clone())
                    .collect(),
            )
        };
        let from = HISTORY
            .order
            .iter()
            .position(|version| version == "v0.5.0")
            .expect("v0.5.0 shipped");
        let mut wrong: Vec<String> = Vec::new();
        for (at, (id, _, _)) in KEPT_SCRIPTS.iter().enumerate() {
            let Some(kept_at) = kept_version(at) else {
                continue;
            };
            let own = keys(kept_at, id);
            for version in &HISTORY.order[from..] {
                if kept_row(version, id) != Some(at) {
                    continue;
                }
                let Some(theirs) = keys(version, id) else {
                    continue;
                };
                if Some(&theirs) != own.as_ref() {
                    wrong.push(format!(
                        "{id} kept at {kept_at} covers {version}: {own:?} against {theirs:?}"
                    ));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn r767000_kept_row_agrees_with_the_scan_on_every_version() {
        let ids: IndexSet<&str> = KEPT_SCRIPTS.iter().map(|(id, _, _)| *id).collect();
        for version in &HISTORY.order {
            for id in ids.iter().copied().chain(["no-such-card"]) {
                assert_eq!(
                    kept_row(version, id),
                    covering_at(&HISTORY.order, KEPT_SCRIPTS, &HISTORY.kept_at, version, id),
                    "{id} on {version}"
                );
            }
        }
        assert_eq!(kept_row("v99.99.99", ids[0]), None);
    }

    #[test]
    fn r767000_a_kept_script_covers_its_version_and_those_before_back_to_the_previous() {
        let order: Vec<String> = ["v1", "v2", "v3", "v4", "v5"].map(String::from).to_vec();
        let kept = [("a", "v2", 1), ("a", "v4", 2), ("b", "v1", 3)];
        let keys: Vec<Option<usize>> = kept
            .iter()
            .map(|(_, key, _)| resolve_kept_key(key, &order, &IndexMap::new()))
            .collect();
        let at =
            |version: &str, id: &str| covering_at(&order, &kept, &keys, version, id).map(|row| kept[row].2);
        assert_eq!(at("v1", "a"), Some(1));
        assert_eq!(at("v2", "a"), Some(1));
        assert_eq!(at("v3", "a"), Some(2));
        assert_eq!(at("v4", "a"), Some(2));
        assert_eq!(at("v5", "a"), None, "after the last kept, the build's own");
        assert_eq!(at("v1", "b"), Some(3));
        assert_eq!(at("v2", "b"), None);
        assert_eq!(at("v1", "c"), None);
        assert_eq!(at("v0", "a"), None, "a version the order does not hold");
    }

    /// R4779000: such a key stands for the newest shipped version, covering those shipped while the
    /// branch waited.
    #[test]
    fn r4779000_a_pending_fragment_key_covers_every_shipped_version_back_to_the_cards_previous_row() {
        let order: Vec<String> = ["v1", "v2", "v3", "v4", "v5"].map(String::from).to_vec();
        let fragments = IndexMap::from([("v3".to_string(), "other".to_string())]);
        let kept = [("a", "v2", 1), ("a", "fragment:mine", 2), ("b", "v4", 3)];
        let keys: Vec<Option<usize>> = kept
            .iter()
            .map(|(_, key, _)| resolve_kept_key(key, &order, &fragments))
            .collect();
        assert_eq!(keys, [Some(1), Some(4), Some(3)]);
        let at =
            |version: &str, id: &str| covering_at(&order, &kept, &keys, version, id).map(|row| kept[row].2);
        assert_eq!(at("v1", "a"), Some(1));
        assert_eq!(at("v2", "a"), Some(1));
        for version in ["v3", "v4", "v5"] {
            assert_eq!(
                at(version, "a"),
                Some(2),
                "{version} ran the script the fragment keeps"
            );
        }
        assert_eq!(at("v5", "b"), None, "after the last kept, the build's own");
    }

    /// R4779000: of one ship of `first` then `second`, the second's covers the first's version, and a
    /// stem the very first version shipped from covers none.
    #[test]
    fn r4779000_a_shipped_fragment_key_resolves_to_the_version_just_before_the_one_it_shipped_as() {
        let order: Vec<String> = ["v1", "v2", "v3", "v4"].map(String::from).to_vec();
        let fragments: IndexMap<String, String> = [("v1", "zero"), ("v3", "first"), ("v4", "second")]
            .map(|(version, stem)| (version.to_string(), stem.to_string()))
            .into_iter()
            .collect();
        let resolved = |key: &str| resolve_kept_key(key, &order, &fragments);
        assert_eq!(resolved("fragment:second"), Some(2));
        assert_eq!(resolved("fragment:first"), Some(1));
        assert_eq!(
            resolved("fragment:zero"),
            None,
            "nothing shipped before the first version"
        );
        assert_eq!(
            resolved("fragment:pending"),
            Some(3),
            "a pending stem: the newest version"
        );
        assert_eq!(resolved("v2"), Some(1), "a version stands for itself");
        assert_eq!(resolved("v9"), None, "a version the order does not hold");
        let kept = [("a", "fragment:first", 1), ("a", "fragment:second", 2)];
        let keys: Vec<Option<usize>> = kept.iter().map(|(_, key, _)| resolved(key)).collect();
        let at = |version: &str| covering_at(&order, &kept, &keys, version, "a").map(|row| kept[row].2);
        assert_eq!(at("v1"), Some(1));
        assert_eq!(at("v2"), Some(1));
        assert_eq!(
            at("v3"),
            Some(2),
            "v3 shipped `first`'s change and ran `second`'s kept script"
        );
        assert_eq!(at("v4"), None, "v4 shipped `second`'s change");
    }

    #[test]
    fn r767000_jungle_loser_roll_is_kept_through_the_newest_version_that_ran_it() {
        crate::register_all();
        let id = c019_2_jungle_loser::ID;
        for version in [
            "v0.5.12ap",
            "v0.6.0b",
            "v0.6.0d",
            "v0.6.0e",
            "v0.6.0f",
            "v0.6.0g",
            "v0.6.1",
            "v0.6.1b",
        ] {
            assert!(
                kept_row(version, id).is_some(),
                "{version} ran the roll: its replays need the kept script"
            );
        }
        // v0.6.2 ran #3810's script: #8975's row covers it, never the roll's.
        assert_ne!(
            kept_row("v0.6.2", id).and_then(kept_version),
            Some("v0.6.1b"),
            "v0.6.2 ran no roll"
        );
    }

    /// #3951 merged after `patches ship` named v0.6.4c and shipped as v0.6.4d.
    #[test]
    fn r767000_issue_3951_scripts_are_kept_through_v0_6_4c_the_newest_version_that_ran_them() {
        crate::register_all();
        let ids = [
            c052_legacy_snom_bunny_mind_control::ID,
            c082_endless_expedition::ID,
            c037_scorch::ID,
            c031_level_up::ID,
            c019_1_temporal_rift::ID,
            c112_job_application::ID,
            c068_organic_produce::ID,
            c087_tatches_the_totem::ID,
            c033_unstable_clone_machine::ID,
            c046_phase_fabric::ID,
            c079_a_glimpse_into_the_endless_sea::ID,
            c028_second_wind::ID,
            c046_circadian_halfcycler::ID,
            c080_the_last_voyage::ID,
            c155_the_far_vagabond::ID,
        ];
        for id in ids {
            let kept_at = |version: &str| kept_row(version, id).map(|at| KEPT_SCRIPTS[at].1);
            assert_eq!(
                kept_at("v0.6.4c"),
                Some("v0.6.4c"),
                "{id}: v0.6.4c ran the old script"
            );
            assert_ne!(kept_at("v0.6.4d"), Some("v0.6.4c"), "{id}: v0.6.4d ran #3951's");
        }
    }

    /// R767000: each of `ids` folds every version of `ran_it` (the last its key) under its row, and
    /// `after`, the first to run its replacement, under none.
    fn assert_kept_through(ids: &[&str], ran_it: &[&str], after: &str) {
        crate::register_all();
        let key = *ran_it.last().expect("a version");
        for id in ids {
            let kept_at = |version: &str| kept_row(version, id).and_then(kept_version);
            for version in ran_it {
                assert_eq!(
                    kept_at(version),
                    Some(key),
                    "{id}: {version} ran the script kept at {key}"
                );
            }
            assert_ne!(kept_at(after), Some(key), "{id}: {after} ran its replacement");
        }
    }

    #[test]
    fn r767000_issue_4331_scripts_are_kept_through_v0_6_9c_the_newest_version_that_ran_them() {
        assert_kept_through(
            &[c090_in_too_deep::ID, c007_the_greatest_heist::ID],
            &[
                "v0.6.7k", "v0.6.7l", "v0.6.7m", "v0.6.8", "v0.6.8b", "v0.6.8c", "v0.6.8d", "v0.6.8e",
                "v0.6.9", "v0.6.9b", "v0.6.9c",
            ],
            "v0.6.9d",
        );
    }

    #[test]
    fn r767000_issue_4353_scripts_are_kept_through_v0_6_8d_the_newest_version_that_ran_them() {
        assert_kept_through(
            &[
                c059_repeater_v5::ID,
                c052_silly_silas::ID,
                c002_speciesist::ID,
                c083_medina_enforcer::ID,
                c079_a_glimpse_into_the_endless_sea::ID,
                c166_mindustrial_revolution::ID,
            ],
            &["v0.6.8b", "v0.6.8c", "v0.6.8d"],
            "v0.6.8e",
        );
    }

    #[test]
    fn r767000_issue_4350_elderberry_is_kept_through_v0_6_9_the_newest_version_that_ran_it() {
        assert_kept_through(
            &[c023_enormous_elderberry::ID],
            &["v0.6.8d", "v0.6.8e", "v0.6.9"],
            "v0.6.9b",
        );
    }

    /// Through v0.6.9g Shadowstep's base trigger answered any card of yours destroyed; v0.4.12b and before
    /// keep their own row.
    #[test]
    fn r767000_issue_4395_shadowstep_is_kept_through_v0_6_9g_the_newest_version_that_ran_it() {
        crate::register_all();
        let kept_at = |version: &str| kept_row(version, c014_shadowstep::ID).map(|at| KEPT_SCRIPTS[at].1);
        assert_eq!(kept_at("v0.4.12b"), Some("v0.4.12b"));
        for version in [
            "v0.4.12c", "v0.4.12d", "v0.5.0", "v0.6.9", "v0.6.9e", "v0.6.9f", "v0.6.9g",
        ] {
            assert_eq!(
                kept_at(version),
                Some("v0.6.9g"),
                "{version} ran the script kept at v0.6.9g"
            );
        }
        assert_ne!(
            kept_at("v0.6.9h"),
            Some("v0.6.9g"),
            "v0.6.9h ran the units-only trigger"
        );
    }

    /// Profe Yates's exile ran from v0.6.7l, after its v0.6.7k row, through v0.6.9n.
    #[test]
    fn r767000_issue_4440_scripts_are_kept_through_v0_6_9n_the_newest_version_that_ran_them() {
        assert_kept_through(
            &[
                c109_xxfreshjack::ID,
                c159_raven::ID,
                c077_black_hole::ID,
                c026_zolarketh::ID,
                c158_stratos_swarm::ID,
                c080_galaxy::ID,
                c037_last_hurrah::ID,
                c028_second_wind::ID,
                c080_the_last_voyage::ID,
                c026_tommy_tempo::ID,
                c010_double_counting::ID,
                c009_joint_filing::ID,
            ],
            &[
                "v0.6.9f", "v0.6.9g", "v0.6.9h", "v0.6.9i", "v0.6.9j", "v0.6.9k", "v0.6.9l", "v0.6.9m",
                "v0.6.9n",
            ],
            "v0.6.9o",
        );
        assert_kept_through(
            &[c004_profe_yates::ID],
            &[
                "v0.6.7l", "v0.6.7m", "v0.6.8", "v0.6.8b", "v0.6.8c", "v0.6.8d", "v0.6.8e", "v0.6.9",
                "v0.6.9b", "v0.6.9c", "v0.6.9d", "v0.6.9e", "v0.6.9f", "v0.6.9g", "v0.6.9h", "v0.6.9i",
                "v0.6.9j", "v0.6.9k", "v0.6.9l", "v0.6.9m", "v0.6.9n",
            ],
            "v0.6.9o",
        );
    }

    #[test]
    fn r767000_issue_4440_part_2_scripts_are_kept_through_v0_6_11c_the_newest_version_that_ran_them() {
        assert_kept_through(
            &[c131_tetrative_reconstructor::ID, c006_cloaked_toe_cracker::ID],
            &[
                "v0.6.10", "v0.6.10b", "v0.6.10c", "v0.6.10d", "v0.6.11", "v0.6.11b", "v0.6.11c",
            ],
            "v0.6.11d",
        );
    }

    #[test]
    fn r767000_issue_4440_part_3_the_smoothies_are_kept_through_v0_6_11d_the_newest_version_that_ran_them() {
        assert_kept_through(
            &[c017_smoothie::ID, c018_large_smoothie::ID],
            &["v0.6.11", "v0.6.11b", "v0.6.11c", "v0.6.11d"],
            "v0.6.11e",
        );
    }

    #[test]
    fn r767000_issue_4396_scripts_are_kept_through_v0_6_9e_the_newest_version_that_ran_them() {
        assert_kept_through(
            &[c049_spacemine::ID, c134_felinor_containment_chamber::ID],
            &["v0.6.9d", "v0.6.9e"],
            "v0.6.9f",
        );
    }

    /// Shadowstep's previous row is v0.6.9g's (#4395), so it ran the kept script from v0.6.9h.
    #[test]
    fn r767000_issue_4423_scripts_are_kept_through_v0_6_9i_the_newest_version_that_ran_them() {
        assert_kept_through(
            &[
                c089_corpse_eater::ID,
                c056_legacy_corpse_eater::ID,
                c035_corpse_recycler::ID,
                c093_recessive_replicators::ID,
                c060_eschews::ID,
                c007_the_greatest_heist::ID,
            ],
            &["v0.6.9d", "v0.6.9e", "v0.6.9f", "v0.6.9g", "v0.6.9h", "v0.6.9i"],
            "v0.6.9j",
        );
        assert_kept_through(&[c014_shadowstep::ID], &["v0.6.9h", "v0.6.9i"], "v0.6.9j");
    }

    /// v0.6.9j to v0.6.9l shipped after #4423's base, still running the kept scripts; v0.6.9m first ran
    /// #4480's.
    #[test]
    fn r767000_issue_4423_scripts_are_kept_through_v0_6_9l_once_it_shipped() {
        crate::register_all();
        for id in [
            c089_corpse_eater::ID,
            c056_legacy_corpse_eater::ID,
            c035_corpse_recycler::ID,
            c093_recessive_replicators::ID,
            c060_eschews::ID,
            c007_the_greatest_heist::ID,
            c014_shadowstep::ID,
        ] {
            let kept_at = |version: &str| kept_row(version, id).map(|at| KEPT_SCRIPTS[at].1);
            assert_eq!(
                kept_at("v0.6.9i"),
                Some("v0.6.9i"),
                "{id}: v0.6.9i keeps its own row"
            );
            for version in ["v0.6.9j", "v0.6.9k", "v0.6.9l"] {
                assert_eq!(
                    kept_at(version),
                    Some("v0.6.9l"),
                    "{id}: {version} ran the script kept at v0.6.9i"
                );
            }
            assert_ne!(kept_at("v0.6.9m"), Some("v0.6.9l"), "{id}: v0.6.9m ran #4480's");
        }
    }

    #[test]
    fn r767000_issue_4424_scripts_are_kept_through_v0_6_9m_the_newest_version_that_ran_them() {
        assert_kept_through(
            &[c083_transmogulate::ID, c085_unlicensed_experimentation::ID],
            &[
                "v0.6.9f", "v0.6.9g", "v0.6.9h", "v0.6.9i", "v0.6.9j", "v0.6.9k", "v0.6.9l", "v0.6.9m",
            ],
            "v0.6.9n",
        );
    }

    /// #4424: Arcane Missiles ran the unfiltered pool through v0.6.9k (#4469's row), the slash-aware one
    /// in v0.6.9l and v0.6.9m, and from v0.6.9n draws from `cards_in_scope`, under no row.
    #[test]
    fn r767000_issue_4424_arcane_missiles_keeps_the_pool_each_of_v0_6_9k_l_and_m_ran() {
        crate::register_all();
        let kept_at =
            |version: &str| kept_row(version, c011_2_arcane_missiles::ID).map(|at| KEPT_SCRIPTS[at].1);
        for (version, key) in [
            ("v0.6.9i", "v0.6.9k"),
            ("v0.6.9j", "v0.6.9k"),
            ("v0.6.9k", "v0.6.9k"),
            ("v0.6.9l", "v0.6.9l"),
            ("v0.6.9m", "v0.6.9m"),
        ] {
            assert_eq!(
                kept_at(version),
                Some(key),
                "{version} ran the script kept at {key}"
            );
        }
        assert_eq!(kept_at("v0.6.9n"), None, "v0.6.9n draws from cards_in_scope");
    }

    /// v0.6.9k shipped ten minutes before #4489 merged, so it ran the kept scripts.
    #[test]
    fn r767000_issue_4469_scripts_are_kept_through_v0_6_9k_the_newest_version_that_ran_them() {
        assert_kept_through(
            &[
                c040_mc_tech::ID,
                c011_2_arcane_missiles::ID,
                c025_snom_bunny::ID,
                c018_3_casper::ID,
                c087_siva_1::ID,
            ],
            &["v0.6.9", "v0.6.9h", "v0.6.9i", "v0.6.9j", "v0.6.9k"],
            "v0.6.9l",
        );
    }

    /// #4086: each block below was once keyed older than the newest shipped as it merged (a `patches
    /// ship` landed ahead of it), so the versions between folded under its replacement. #3778 shipped in
    /// v0.6.0d.
    #[test]
    fn r767000_issue_3778_scripts_are_kept_through_v0_6_0c_the_newest_version_that_ran_them() {
        assert_kept_through(
            &[
                c065_keymaster_keenus::ID,
                c111_shockwave447::ID,
                t_drone_interceptor::ID,
                t_drone_corvette::ID,
            ],
            &["v0.6.0b", "v0.6.0c"],
            "v0.6.0d",
        );
    }

    /// #4086: #3837 shipped in v0.6.3, and Tatches the Totem's #3951 row still follows its own.
    #[test]
    fn r767000_issue_3837_scripts_are_kept_through_v0_6_2c_the_newest_version_that_ran_them() {
        assert_kept_through(
            &[
                c052_silly_silas::ID,
                c029_portal_to_the_past::ID,
                c044_cn_jade_well::ID,
                c087_tatches_the_totem::ID,
                c035_corpse_recycler::ID,
                c096_ocean_tsunami::ID,
            ],
            &["v0.6.1b", "v0.6.2", "v0.6.2b", "v0.6.2c"],
            "v0.6.3",
        );
        let tatches = kept_row("v0.6.3", c087_tatches_the_totem::ID);
        assert_eq!(tatches.map(|at| KEPT_SCRIPTS[at].1), Some("v0.6.4c"));
    }

    /// #4086: #3800's fix shipped in v0.6.3b.
    #[test]
    fn r767000_issue_3800_scripts_are_kept_through_v0_6_3_the_newest_version_that_ran_them() {
        assert_kept_through(
            &[
                c037_wardrum::ID,
                c104_tireless_cultivation::ID,
                c023_warp_disruptor::ID,
                c024_warp_disruptor_ii::ID,
            ],
            &["v0.6.2b", "v0.6.2c", "v0.6.3"],
            "v0.6.3b",
        );
    }

    /// #4086: #3869 shipped in v0.6.3c.
    #[test]
    fn r767000_issue_3869_scripts_are_kept_through_v0_6_3b_the_newest_version_that_ran_them() {
        assert_kept_through(
            &[
                c004_olivian_expanse::ID,
                c154_dice_of_doom::ID,
                c050_cn_tech::ID,
                c002_na_tech::ID,
            ],
            &["v0.6.2b", "v0.6.2c", "v0.6.3", "v0.6.3b"],
            "v0.6.3c",
        );
    }

    /// #4086: #3835's coin shipped in v0.6.4b.
    #[test]
    fn r767000_mid_loser_coin_is_kept_through_v0_6_4_the_newest_version_that_ran_it() {
        assert_kept_through(
            &[c019_3_mid_loser::ID],
            &["v0.6.2b", "v0.6.2c", "v0.6.3", "v0.6.3b", "v0.6.3c", "v0.6.4"],
            "v0.6.4b",
        );
    }

    /// #4086: #2179's seventeen shipped in v0.5.3.
    #[test]
    fn r767000_issue_2179_scripts_are_kept_through_v0_5_2_the_newest_version_that_ran_them() {
        assert_kept_through(
            &[
                c048_tranquility::ID,
                c045_knowledge_breaker::ID,
                c030_felinor_fuser::ID,
                c083_transmogulate::ID,
                c023_devils_pact::ID,
                c085_playtester::ID,
                c102_catboy_maid_ssr::ID,
                c009_magic_amplifier::ID,
                c035_prep::ID,
                c011_anime_armor::ID,
                c023_dropshipping::ID,
                c020_the_power_to_punish::ID,
                c032_spiritually_zhongguo::ID,
                c081_radiant_saintess::ID,
                c071_book_of_buff::ID,
                c078_claudes_datacenter::ID,
                c042_kys_test::ID,
            ],
            &["v0.5.1", "v0.5.1b", "v0.5.2"],
            "v0.5.3",
        );
    }

    #[test]
    fn r1329000_a_version_carries_the_table_its_file_held_and_one_with_no_file_the_empty_table() {
        let files: Vec<WinRateTable> = serde_json::from_value(serde_json::json!([{
            "patch": "v2",
            "source": "provisional",
            "cards": [{ "id": "core-001", "wins": 30, "games": 40 }],
        }]))
        .expect("the tables");
        let history: History = serde_json::from_value(serde_json::json!({
            "order": ["v1", "v2", "v3"],
            "versions": [
                { "version": "v1" },
                { "version": "v2", "winRates": 0 },
                { "version": "v3", "winRates": 0 },
            ],
        }))
        .expect("a history");
        let tables: Vec<WinRateTable> = history
            .versions
            .iter()
            .map(|delta| table_of(&files, delta))
            .collect();
        assert_eq!(tables[0], WinRateTable::default(), "no file, no rows");
        assert_eq!(tables[1].cards.len(), 1);
        assert_eq!(tables[2], tables[1], "two versions share the one table");

        crate::register_all();
        // Every version through v0.3.7b shipped before `patches ship` kept a table: no rows.
        for version in ["v0.1.0", "v0.3.1"] {
            let carried = catalog_at(version).expect("in patches.json").win_rates();
            assert!(carried.cards.is_empty(), "{version}: {carried:?}");
        }
    }

    #[test]
    fn r2173000_a_version_carries_the_lists_its_file_held_and_one_with_no_file_none() {
        let files: &'static Vec<ListsFile> = Box::leak(Box::new(
            serde_json::from_value(serde_json::json!([
                { "busted": ["core-009", "core-001"], "complicated": ["core-001"] },
            ]))
            .expect("the lists"),
        ));
        let history: History = serde_json::from_value(serde_json::json!({
            "order": ["v1", "v2", "v3"],
            "versions": [
                { "version": "v1" },
                { "version": "v2", "cardLists": 0 },
                { "version": "v3", "cardLists": 0 },
            ],
        }))
        .expect("a history");
        let lists: Vec<Option<CardLists>> = history
            .versions
            .iter()
            .map(|delta| lists_of(files, delta))
            .collect();
        assert_eq!(lists[0], None, "no file, no lists: its folds read the build's");
        let kept = lists[1].clone().expect("v2 kept its lists");
        assert_eq!(kept.busted, vec!["core-009", "core-001"]);
        assert_eq!(kept.complicated, vec!["core-001"]);
        assert_eq!(lists[2], lists[1], "two versions share the one file");
        // `with_card_lists` sorts them for the engine's binary search.
        let shipped = ShippedCatalog::new("v2", CardDefs::new(), IndexMap::new()).with_card_lists(kept);
        assert_eq!(
            shipped.card_lists().map(|lists| lists.busted.clone()),
            Some(vec!["core-001", "core-009"])
        );

        crate::register_all();
        // v0.1.0 and v0.3.1 shipped before any card read the lists: none kept.
        for version in ["v0.1.0", "v0.3.1"] {
            assert!(
                catalog_at(version)
                    .expect("in patches.json")
                    .card_lists()
                    .is_none(),
                "{version}"
            );
        }
    }

    /// R5558000: a file that kept only the two carries none of the others; `card_lists_at` reads a
    /// carried version's lists, sorted, as its catalog does.
    #[test]
    fn r5558000_a_versions_file_carries_its_level_and_simple_lists() {
        let files: &'static Vec<ListsFile> = Box::leak(Box::new(
            serde_json::from_value(serde_json::json!([
                { "busted": ["core-009"], "complicated": ["core-009"] },
                {
                    "busted": ["core-009"],
                    "complicated": ["core-009", "core-008"],
                    "involved": ["core-007"],
                    "standard": ["core-006", "core-005"],
                    "simple": ["core-002", "core-001"],
                },
            ]))
            .expect("the lists"),
        ));
        let history: History = serde_json::from_value(serde_json::json!({
            "order": ["v1", "v2"],
            "versions": [
                { "version": "v1", "cardLists": 0 },
                { "version": "v2", "cardLists": 1 },
            ],
        }))
        .expect("a history");
        let lists: Vec<CardLists> = history
            .versions
            .iter()
            .map(|delta| lists_of(files, delta).expect("each kept its lists"))
            .collect();
        assert_eq!(
            (&lists[0].involved, &lists[0].standard, &lists[0].simple),
            (&None, &None, &None),
            "a file of the two lists alone keeps no level"
        );
        assert_eq!(lists[1].involved, Some(vec!["core-007"]));
        assert_eq!(lists[1].standard, Some(vec!["core-006", "core-005"]));
        assert_eq!(lists[1].simple, Some(vec!["core-002", "core-001"]));
        let sorted = lists[1].clone().sorted();
        assert_eq!(sorted.standard, Some(vec!["core-005", "core-006"]));
        assert_eq!(sorted.simple, Some(vec!["core-001", "core-002"]));
        assert_eq!(sorted.complicated, vec!["core-008", "core-009"]);

        crate::register_all();
        // v0.3.1 kept none; v0.7.0, the first holding FvH #114, keeps its simple list (the cross test holds
        // every carried version).
        for version in ["v0.3.1", "v0.7.0"] {
            assert_eq!(
                card_lists_at(version),
                catalog_at(version).and_then(ShippedCatalog::card_lists),
                "{version}: its catalog's lists"
            );
        }
        assert!(card_lists_at("v0.3.1").is_none());
        assert!(card_lists_at("v0.7.0").is_some_and(|lists| lists.simple.is_some()));
        assert_eq!(card_lists_at("no-such-version"), None);
    }

    /// `defs` without the held single-player sets' cards (R8363004) and those their `refs` name that `snapshot`
    /// lacks (R5575000).
    fn snapshots_own(defs: &CardDefs, snapshot: &CardDefs) -> CardDefs {
        let held = CATALOG
            .values()
            .filter(|def| HELD_SINGLE_PLAYER_SETS.contains(&def.set));
        let mut todo: Vec<&str> = held.map(|def| def.id.as_str()).collect();
        let mut beside = IndexSet::new();
        while let Some(id) = todo.pop() {
            if !snapshot.contains_key(id) && beside.insert(id) {
                todo.extend(CATALOG[id].refs.iter().flatten().map(String::as_str));
            }
        }
        let kept = defs.iter().filter(|(id, _)| !beside.contains(id.as_str()));
        kept.map(|(id, def)| (id.clone(), def.clone())).collect()
    }

    #[test]
    fn r767000_the_build_carries_every_shipped_version_but_its_own() {
        let patches: Value =
            serde_json::from_str(include_str!("../patches/patches.json")).expect("patches.json is JSON");
        let shipped: Vec<&str> = patches
            .as_array()
            .expect("patches.json is a list")
            .iter()
            .filter_map(|patch| patch.get("version").and_then(Value::as_str))
            .collect();
        let (own, older) = shipped.split_last().expect("a shipped patch");
        assert_eq!(*own, crate::CATALOG_VERSION);
        assert_eq!(carried_versions(), older.to_vec());
        assert!(shipped_catalog(own).is_none());
        assert!(shipped_catalog("v0.0.0-unknown").is_none());

        let oldest = shipped_catalog("v0.1.0").expect("v0.1.0 is carried");
        assert_eq!(oldest.version(), "v0.1.0");
        let snapshot: CardDefs = serde_json::from_value(
            serde_json::to_value(crate::snapshot_fold::snapshot("v0.1.0")).expect("a snapshot"),
        )
        .expect("v0.1.0 reads as cards");
        assert_eq!(
            serde_json::to_value(snapshots_own(oldest.defs(), &snapshot)).expect("serializes"),
            serde_json::to_value(&snapshot).expect("serializes")
        );
        assert!(
            std::ptr::eq(oldest, shipped_catalog("v0.1.0").expect("carried")),
            "built once"
        );
        assert!(older.iter().all(|version| has_script_at(version, "core-001")));
    }

    const HELD_TOKENS: [&str; 4] = [
        "infiniteassault-025-1",
        "infiniteassault-078-1",
        "infiniteassault-154-1",
        "infiniteassault-041-1",
    ];

    /// By bytes: `==` ignores the order of `grants`. The newest version, not carried yet, is read too.
    #[test]
    fn r767000_a_shipped_face_is_carried_with_its_grants_in_the_snapshots_order() {
        #[derive(Deserialize)]
        struct Written {
            set: CardDefs,
        }
        let mut several = 0;
        for (version, raw) in crate::snapshot_fold::DELTAS {
            let written: Written = serde_json::from_str(raw).expect("a delta reads as cards");
            let carried = catalog_defs_at(version).expect("a shipped version");
            for (id, def) in &written.set {
                let Some(held) = carried.get(id) else {
                    continue;
                };
                for (shipped, held) in [(&def.base, &held.base), (&def.radiant, &held.radiant)] {
                    several += usize::from(shipped.grants.as_ref().is_some_and(|grants| grants.len() > 1));
                    assert_eq!(
                        serde_json::to_string(held).expect("serializes"),
                        serde_json::to_string(shipped).expect("serializes"),
                        "{version} {id}"
                    );
                }
            }
        }
        assert!(several > 0, "no shipped face grants several");
    }

    #[test]
    fn r5575000_a_carried_version_holds_every_entry_its_cards_refs_name() {
        for version in carried_versions() {
            let defs = shipped_catalog(version).expect("carried").defs();
            for (id, def) in defs {
                for named in def.refs.iter().flatten() {
                    assert!(
                        !CATALOG.contains_key(named) || defs.contains_key(named),
                        "{version}: \"{id}\" names \"{named}\", which it does not carry"
                    );
                }
            }
        }
        let defs = shipped_catalog("v0.7.0").expect("v0.7.0 is carried").defs();
        for token in HELD_TOKENS {
            assert_eq!(
                defs.get(token).and_then(|def| serde_json::to_string(def).ok()),
                serde_json::to_string(&CATALOG[token]).ok(),
                "v0.7.0 carries {token} at the build's definition"
            );
        }
        assert!(
            !defs.contains_key("infiniteassault-041"),
            "a card of the set no ref names stays out"
        );
        let snapshot: CardDefs = serde_json::from_value(
            serde_json::to_value(crate::snapshot_fold::snapshot("v0.7.0")).expect("a snapshot"),
        )
        .expect("v0.7.0 reads as cards");
        assert!(HELD_TOKENS.iter().all(|token| !snapshot.contains_key(*token)));
        assert_eq!(
            serde_json::to_value(snapshot_defs_at("v0.7.0").expect("v0.7.0 is shipped")).expect("serializes"),
            serde_json::to_value(&snapshot).expect("serializes"),
            "R388: `GET /api/catalog/:version` serves the snapshot alone"
        );
        assert!(snapshot_defs_at("v0.0.0-unknown").is_none());
    }

    /// R8363004: a puzzle pinned to any version this build carries can still name the Puzzle Box's cards.
    #[test]
    fn r8363004_every_carried_version_holds_the_puzzle_box_as_it_stands() {
        let cards: Vec<&CardDef> = CATALOG
            .values()
            .filter(|def| HELD_SINGLE_PLAYER_SETS.contains(&def.set))
            .collect();
        assert!(!cards.is_empty());
        for version in carried_versions() {
            let defs = shipped_catalog(version).expect("carried").defs();
            for card in &cards {
                assert_eq!(
                    defs.get(&card.id).and_then(|def| serde_json::to_string(def).ok()),
                    serde_json::to_string(card).ok(),
                    "{version} carries {} at the build's definition",
                    card.id
                );
            }
        }
        let served = snapshot_defs_at("v0.7.0").expect("v0.7.0 is shipped");
        assert!(
            cards.iter().all(|card| !served.contains_key(&card.id)),
            "R388: the snapshot alone is served"
        );
    }

    #[test]
    fn r767000_a_kept_script_runs_only_in_its_fold() {
        crate::register_all();
        // Big D-fender kept as Anti-oneshot Armor's script, as a patch that changed what it does
        // would keep its old one (R388).
        let kept = jackioh_engine::scripts::registered_entry("core-073")
            .cloned()
            .expect("Anti-oneshot Armor has a script");
        let shipped: &'static ShippedCatalog = Box::leak(Box::new(ShippedCatalog::new(
            "v-test",
            CATALOG.clone(),
            IndexMap::from([("core-001".to_string(), kept)]),
        )));
        let anti_oneshot = || {
            jackioh_engine::scripts::registered_entry("core-001")
                .and_then(|entry| entry.base.static_flags.as_ref())
                .and_then(|flags| flags.anti_oneshot)
                == Some(true)
        };
        assert!(!anti_oneshot());
        assert!(jackioh_engine::with_shipped(Some(shipped), || {
            assert_eq!(jackioh_engine::catalog::catalog_version(), "v-test");
            anti_oneshot()
        }));
        assert!(!anti_oneshot());
        assert_eq!(jackioh_engine::catalog::catalog_version(), crate::CATALOG_VERSION);
    }

    #[test]
    fn r767000_a_v0_3_7b_fold_runs_the_scripts_and_prices_1194_kept() {
        use jackioh_engine::testkit::*;

        crate::register_all();
        let v0_3_7b = catalog_at("v0.3.1").expect("v0.3.1 is carried");
        let menace = "core-019"; // Midrange Menace
        let filler = "core-005";
        let board = || {
            crate::scenario(json!({
                "seed": "kept-1194",
                "p1": {
                    "hand": [menace, "classicplus-064", filler],
                    "backrow": [c080_aluneth::ID, c064_malzahars_recycler::ID, c033_ivory_tower::ID, c054_money_machine::ID],
                    "library": [menace, menace, menace, menace, menace, menace],
                },
                "p2": { "hand": [filler], "library": [filler, filler, filler] },
            }))
        };
        let held = |s: &Scenario, def_id: &str| {
            s.hand(PlayerId::P1)
                .into_iter()
                .find(|card| card.def_id == def_id)
                .expect("in hand")
        };
        let abilities = |s: &Scenario, def_id: &str| -> Vec<String> {
            let card = s.card(def_id).clone();
            jackioh_engine::scripts::script_of(s.state(), &card)
                .activations
                .iter()
                .map(|decl| decl.id.clone())
                .collect()
        };
        jackioh_engine::with_shipped(Some(v0_3_7b), || {
            let mut s = board();
            // Mulch Muncher's printed (10), Ivory Tower with no Aura, the Recycler's and Money Machine's old
            // Activates.
            assert_eq!(
                effective_cost(s.state(), &held(&s, "classicplus-064"), Default::default()),
                10
            );
            assert!(!unit_has(s.state(), &held(&s, menace), KeywordKind::Flying));
            assert!(abilities(&s, c064_malzahars_recycler::ID).is_empty());
            assert_eq!(abilities(&s, c054_money_machine::ID), vec!["tribute".to_string()]);
            // The Recycler discards 2 at the end of the turn and Aluneth's 3 draws (and the
            // Recycler's 2) take no discount.
            s.end_turn();
            let discarded = s
                .last_events()
                .iter()
                .filter(|event| {
                    matches!(
                        event,
                        GameEvent::Discarded {
                            owner: PlayerId::P1,
                            ..
                        }
                    )
                })
                .count();
            assert_eq!(discarded, 2);
            let costs: Vec<i32> = s
                .hand(PlayerId::P1)
                .iter()
                .filter(|card| card.def_id == menace)
                .map(|card| effective_cost(s.state(), card, Default::default()))
                .collect();
            assert!(costs.iter().all(|cost| *cost == 3), "{costs:?}");
        });
        // The build's own: the new prices and scripts.
        let s = board();
        assert_eq!(
            effective_cost(s.state(), &held(&s, "classicplus-064"), Default::default()),
            6
        );
        assert!(unit_has(s.state(), &held(&s, menace), KeywordKind::Flying));
        assert_eq!(
            abilities(&s, c064_malzahars_recycler::ID),
            vec!["discard".to_string()]
        );
        // S01: the Machine prints, it no longer Activates.
        assert!(abilities(&s, c054_money_machine::ID).is_empty());
    }

    #[test]
    fn r767000_the_history_keeps_a_card_only_where_a_version_changes_it() {
        // Every version kept whole made `history.json` 23.8 MB, 99% of it the version before's, all parsed the
        // first time a game asked for a card's record.
        assert!(!HISTORY.cards.is_empty());
        for (id, places) in &HISTORY.cards {
            assert!(CATALOG.contains_key(id), "{id} is a catalog card");
            let mut held = Place::Current;
            let mut from = None;
            for &(at, place) in places {
                assert!(from < Some(at) && at < HISTORY.versions.len(), "{id}: {places:?}");
                assert_ne!(held, place, "{id} says again at {at} what already holds");
                (held, from) = (place, Some(at));
            }
        }
    }

    #[test]
    fn r3538002_the_stretches_of_a_cards_past_cover_every_version_once() {
        for id in CATALOG.keys() {
            let mut next = 0;
            for (first, last, place) in HISTORY.places_of(id, 0) {
                assert_eq!(first, next, "{id}");
                assert!((first..=last).all(|at| HISTORY.place(id, at) == place), "{id}");
                next = last + 1;
            }
            assert_eq!(next, HISTORY.versions.len(), "{id}");
        }
    }

    fn carried_def(card: &str, at: usize) -> CardDef {
        let version = &HISTORY.versions[at].version;
        let mut def = placed(version, card, &CATALOG[card], HISTORY.place(card, at));
        def.id = format!("{card}@{version}");
        def
    }

    #[test]
    fn r8459000_a_pending_change_deals_the_pools_its_ship_will() {
        // A pending stat swap (as #8392's) on a card that hit one harder before: v2 is the build's version.
        let card = "vainglorious-048";
        let shipped = CATALOG[card].clone();
        let mut pending = shipped.clone();
        let mut base = pending.base.clone();
        (base.attack, base.health) = (base.health, base.attack);
        pending.base = base;
        let mut older = shipped.clone();
        let mut stronger = older.base.clone();
        stronger.attack = stronger.attack.map(|attack| attack + 1);
        older.base = stronger;
        assert!(
            !plays_alike(&shipped, &pending)
                && !plays_alike(&older, &shipped)
                && !plays_alike(&older, &pending),
            "each plays differently"
        );
        let at = |version: &str, def: &CardDef| CardDef {
            id: format!("{card}@{version}"),
            ..def.clone()
        };
        let history = |defs: &[(&str, &CardDef)]| {
            let mut runs: Vec<Run> = Vec::new();
            for (index, (version, def)) in defs.iter().enumerate() {
                push_run(&mut runs, index, index, at(version, def));
            }
            runs
        };
        let before = history(&[("v1", &older), ("v2", &shipped)]);
        let after = history(&[("v1", &older), ("v2", &shipped), ("v3", &pending)]);
        let ids = |list: &[&str]| -> Vec<String> {
            list.iter().map(|version| format!("{card}@{version}")).collect()
        };
        // The card itself: the shipped stats are past before the ship and after it.
        let dealt = past_ids_in(&before, 1, false, Some(&pending));
        assert_eq!(dealt, ids(&["v1", "v2"]));
        assert_eq!(
            dealt,
            past_ids_in(&after, 2, false, Some(&pending)),
            "the ship deals no other past"
        );
        // Its past id at the build's version lists only earlier ones, as the shipped `@v2` does.
        let own = past_ids_in(&before, 1, true, Some(&pending));
        assert_eq!(own, ids(&["v1"]), "not itself, and measured against its own run");
        assert_eq!(
            own,
            past_ids_in(&after, 1, true, None),
            "the ship's answer for the same id"
        );
        assert_eq!(own, past_ids_in(&after, 1, false, None), "a carried version");
        let mut reworded = shipped.clone();
        reworded.name = format!("{} (reworded)", shipped.name);
        assert_eq!(past_ids_in(&before, 1, false, Some(&reworded)), ids(&["v1"]));
        let after_rewording = history(&[("v1", &older), ("v2", &shipped), ("v3", &reworded)]);
        assert_eq!(
            past_ids_in(&after_rewording, 2, false, Some(&reworded)),
            ids(&["v1"])
        );

        let own = HISTORY
            .versions
            .iter()
            .position(|delta| delta.version == crate::CATALOG_VERSION)
            .expect("the build's version is the newest shipped");
        for (card, now) in CATALOG.iter() {
            let Some(runs) = runs_of(card) else {
                continue;
            };
            let mut shipped_runs: Vec<Run> = runs
                .iter()
                .map(|run| Run {
                    first: run.first,
                    last: run.last,
                    def: run.def.clone(),
                })
                .collect();
            if HISTORY.place(card, own) != Place::Absent {
                assert_eq!(
                    shipped_runs.last().map(|run| run.def.id.clone()),
                    Some(carried_def(card, own).id),
                    "{card}'s newest run reaches the build's version"
                );
            }
            let next = CardDef {
                id: format!("{card}@next"),
                ..now.clone()
            };
            push_run(&mut shipped_runs, own + 1, own + 1, next);
            assert_eq!(
                past_ids(card, crate::CATALOG_VERSION, false),
                past_ids_in(&shipped_runs, own + 1, false, Some(now)),
                "{card}"
            );
            assert_eq!(
                past_ids(card, crate::CATALOG_VERSION, true),
                past_ids_in(&shipped_runs, own, false, None),
                "{card}@{}",
                crate::CATALOG_VERSION
            );
        }
    }

    fn recorded_fields(change: &Value) -> Vec<&str> {
        change["fields"]
            .as_array()
            .map(|fields| fields.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default()
    }

    #[test]
    fn r8459000_a_pending_change_counts_the_line_its_ship_writes() {
        use crate::patch_history::TEXT_OR_NUMBER_FIELDS;
        let shipped: Vec<Value> =
            serde_json::from_str(include_str!("../patches/patches.json")).expect("patches.json is a list");
        let mut before: Map<String, Value> = Map::new();
        let mut lines = 0;
        for ((version, raw), entry) in crate::snapshot_fold::DELTAS.iter().zip(&shipped) {
            assert_eq!(entry["version"].as_str(), Some(*version));
            let delta: Value = serde_json::from_str(raw).expect("a delta");
            let mut after = before.clone();
            for id in delta["unset"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                after.remove(id);
            }
            for (id, def) in delta["set"].as_object().into_iter().flatten() {
                after.insert(id.clone(), def.clone());
            }
            for change in entry["changes"].as_array().into_iter().flatten() {
                let id = change["id"].as_str().expect("a change names its card");
                let (Some(was), Some(is)) = (
                    before.get(id).and_then(Value::as_object),
                    after.get(id).and_then(Value::as_object),
                ) else {
                    continue;
                };
                let recorded = recorded_fields(change)
                    .iter()
                    .any(|field| TEXT_OR_NUMBER_FIELDS.contains(field));
                assert_eq!(
                    moves_fields(was, is, TEXT_OR_NUMBER_FIELDS),
                    recorded,
                    "{version} {id}: {:?}",
                    recorded_fields(change)
                );
                lines += 1;
            }
            before = after;
        }
        assert!(lines > 1000, "{lines} change lines read");
        let entry = RAW["vainglorious-048"].as_object().expect("an entry").clone();
        let mut renamed = entry.clone();
        renamed.insert("name".to_string(), Value::from("Dusk Drake"));
        renamed.insert("loc".to_string(), Value::from(14));
        assert!(!moves_fields(&entry, &renamed, TEXT_OR_NUMBER_FIELDS));
        let mut stronger = entry.clone();
        stronger["base"]["attack"] = Value::from(4);
        assert!(moves_fields(&entry, &stronger, TEXT_OR_NUMBER_FIELDS));
        let mut spelled_out = entry.clone();
        spelled_out["base"]["text"] = Value::from("Cry: Gain +1 Attack for each empty space in your hand.");
        assert!(
            !moves_fields(&entry, &spelled_out, TEXT_OR_NUMBER_FIELDS),
            "it prints the same"
        );
        let pending = pending_moved(TEXT_OR_NUMBER_FIELDS);
        let shipped_counts =
            crate::patch_history::text_or_number_changes_of(include_str!("../patches/patches.json"))
                .expect("reads");
        for card in CATALOG.keys() {
            assert_eq!(
                crate::patch_history::text_or_number_changes(card),
                shipped_counts.get(card).copied().unwrap_or(0) + usize::from(pending.contains(card)),
                "{card}"
            );
        }
    }

    #[test]
    fn r3538002_past_ids_are_play_alike_runs_before_the_reference() {
        // Core #13 Jlockeed Shredder-10 played three ways from v0.3.0c through v0.6.2b. The reference is a
        // shipped version, not the build's own, so the count holds on every history a promotion appends.
        let reference = "v0.6.2b";
        let ids = past_ids("core-013", reference, false);
        assert_eq!(ids.len(), 2, "{ids:?}");
        assert!(
            ids.windows(2).all(|pair| pair[0] < pair[1]),
            "oldest first: {ids:?}"
        );
        let reference_def = catalog_defs_at(reference)
            .and_then(|defs| defs.get("core-013"))
            .expect("v0.6.2b carries Core #13");
        for id in &ids {
            let past = past_def(id).expect("a past definition");
            assert!(past.id == *id, "its id is the past id");
            assert!(
                !plays_alike(past, reference_def),
                "{id} plays differently from {reference}'s"
            );
        }
        // At an older version only the runs before it show, a subset of the reference's.
        let then = past_ids("core-013", "v0.4.0", false);
        assert_eq!(then.len(), 1, "{then:?}");
        assert!(then.iter().all(|id| ids.contains(id)), "{then:?} of {ids:?}");
        // A held card never shipped: no past. Neither has a version the history does not hold.
        assert!(past_ids("stinkyscapeplus-033", reference, false).is_empty());
        assert!(past_ids("core-013", "v0.0.0-unknown", false).is_empty());
        assert!(past_def("core-013@v0.0.0-unknown").is_none());
    }

    #[test]
    fn r3538002_a_run_joins_across_an_absence_and_a_rewording() {
        let (a, b) = ("core-013", "core-008");
        let (absent, now) = (Place::Absent, Place::Current);
        let [p0, p1, p2] = [0, 1, 2].map(Place::Patched);
        let history = History {
            versions: (0..9)
                .map(|at| VersionDelta {
                    version: format!("v{at}"),
                    ..VersionDelta::default()
                })
                .collect(),
            cards: IndexMap::from([
                (
                    a.to_string(),
                    [p1, p0, absent, p0, p1, p2, absent, p2, now]
                        .into_iter()
                        .enumerate()
                        .collect(),
                ),
                (
                    b.to_string(),
                    vec![(1, absent), (2, p0), (3, p1), (4, p0), (5, now)],
                ),
            ]),
            ..History::default()
        };
        // Patches 0 and 1 play unlike each other and the catalog's; patch 2 is patch 1 under another name.
        let read = |card: &str| -> Vec<(usize, usize, String, String)> {
            build_runs(&history, card, 1, |_, place| {
                let mut def = CATALOG[card].clone();
                if let Place::Patched(patch) = place {
                    def.name = format!("{card} patch {patch}");
                    def.base.attack = Some(if patch == 0 { 100 } else { 200 });
                }
                def
            })
            .into_iter()
            .map(|run| (run.first, run.last, run.def.id, run.def.name))
            .collect()
        };
        let run =
            |first: usize, last: usize, id: &str, name: &str| (first, last, id.to_string(), name.to_string());
        assert_eq!(
            read(a),
            [
                run(1, 3, "core-013@v3", "core-013 patch 0"),
                run(4, 7, "core-013@v7", "core-013 patch 2"),
                run(8, 8, "core-013@v8", &CATALOG[a].name),
            ],
            "v0 is before `from`; v2 and v6 lack the card; patch 2 only renames patch 1"
        );
        assert_eq!(
            read(b),
            [
                run(2, 2, "core-008@v2", "core-008 patch 0"),
                run(3, 3, "core-008@v3", "core-008 patch 1"),
                run(4, 4, "core-008@v4", "core-008 patch 0"),
                run(5, 8, "core-008@v8", &CATALOG[b].name),
            ],
            "a patch that comes back opens a run; v5 on neither changes nor lacks the card"
        );
    }

    #[test]
    fn r3538002_the_past_table_is_every_versions_definition_in_runs() {
        let from = HISTORY
            .versions
            .iter()
            .position(|delta| delta.version == PAST_FROM)
            .expect("the browser's oldest version is carried");
        // Every version of a few cards read on its own: every card would take minutes.
        for card in ["core-013", "core-008", "stinkyscape-053", "vainglorious-048"] {
            let mut runs: Vec<Run> = Vec::new();
            for at in from..HISTORY.versions.len() {
                if HISTORY.place(card, at) != Place::Absent {
                    push_run(&mut runs, at, at, carried_def(card, at));
                }
            }
            let read = |runs: &[Run]| -> Vec<(usize, usize, CardDef)> {
                runs.iter()
                    .map(|run| (run.first, run.last, run.def.clone()))
                    .collect()
            };
            assert_eq!(
                read(runs_of(card).expect("in the catalog")),
                read(&runs),
                "{card}"
            );
        }
    }

    #[test]
    fn r3538002_the_builds_own_past_pool_is_its_past_ids_definitions() {
        let version = crate::CATALOG_VERSION;
        let own = HISTORY
            .versions
            .iter()
            .position(|delta| delta.version == version)
            .expect("the build's version is the newest shipped");
        let mut held = 0;
        for (card, now) in CATALOG.iter() {
            let runs = runs_of(card).expect("in the catalog");
            let ids = past_ids_in(runs, own, false, Some(now));
            let defs = own_past_defs(card, version).expect("the build's version");
            assert_eq!(defs.len(), ids.len(), "{card}");
            for (def, id) in defs.iter().zip(&ids) {
                let past = past_def(id).expect("a past definition");
                assert!(std::ptr::eq(*def, past), "{id}: `PAST`'s own, not a copy");
            }
            assert_eq!(past_ids(card, version, false), ids, "{card}");
            held += ids.len();
        }
        assert!(held > 1000, "{held} past definitions");
        assert_eq!(own_past_defs("no-such-card", version), Some(&[][..]), "no past");
        assert_eq!(own_past_defs("core-013", "v0.6.2b"), None, "the ids' to answer");
        assert_eq!(own_past_defs("core-013", "test"), None);
    }

    #[test]
    fn r3538002_a_pool_folded_under_an_older_version_reads_that_versions_past() {
        crate::register_all();
        let pool = |version: Option<&str>| -> Vec<String> {
            let shipped = version.map(|version| shipped_catalog(version).expect("carried"));
            jackioh_engine::with_shipped(shipped, || {
                let mut ids: Vec<String> =
                    jackioh_engine::catalog::query_whole(&crate::past_versions_of("core-013"))
                        .iter()
                        .map(|def| def.id.clone())
                        .collect();
                ids.sort();
                ids
            })
        };
        let past = |version: &str| {
            let mut ids = past_ids("core-013", version, false);
            ids.sort();
            ids
        };
        let folded = pool(Some("v0.6.2b"));
        assert_eq!(folded, past("v0.6.2b"));
        assert_eq!(folded.len(), 2, "{folded:?}");
        let own = pool(None);
        assert_eq!(own, past(crate::CATALOG_VERSION));
        assert!(own.len() > folded.len(), "{own:?}");
    }

    /// R3574001: its own declaration first: `stinkyscape-053@v0.5.8b` declares `damage` while its covering
    /// script (v0.5.9f's, R767000) reads `least` and `most`.
    #[test]
    fn r3574001_a_past_version_reads_a_number_it_never_declared_off_its_card() {
        crate::register_all();
        let s = jackioh_engine::testkit::scenario(serde_json::json!({ "seed": "r3574001" }));
        let state = s.state();
        let mut missing = 0;
        for (card, now) in CATALOG.iter() {
            for past in past_ids(card, crate::CATALOG_VERSION, false) {
                let def = past_def(&past).expect("a past definition");
                for param in now.params.iter().flatten() {
                    let decl = jackioh_engine::params::param_decl_of(state, &past, &param.key)
                        .unwrap_or_else(|| panic!("{past} reads no {}", param.key));
                    let own = def.params.iter().flatten().find(|held| held.key == param.key);
                    match own {
                        Some(own) => assert_eq!(decl.base, own.base, "{past}: its own {} first", param.key),
                        None => {
                            assert_eq!(decl.base, param.base, "{past}: {} off its card", param.key);
                            missing += 1;
                        }
                    }
                }
            }
        }
        assert!(
            missing > 0,
            "some past version lacks a number its card declares now"
        );
        let least = jackioh_engine::params::param_decl_of(state, "stinkyscape-053@v0.5.8b", "least")
            .expect("Flak mk3's past version reads least");
        assert_eq!(
            least.base,
            CATALOG["stinkyscape-053"].params.as_ref().expect("params")[0].base
        );
        // A catalog card still declares only its own numbers.
        assert!(jackioh_engine::params::param_decl_of(state, "stinkyscape-053", "damage").is_none());
    }

    /// R4382000: carried definitions whose replays panicked, each lacking a number the build's script
    /// reads.
    const R4382000_MISSING: [(&str, &str, &str); 5] = [
        ("v0.2.5f", "core-001", "armor"),
        ("v0.3.1", "meditative-088", "setCost"),
        ("v0.3.2b", "meditative-088", "setCost"),
        ("v0.4.5", "classic-039", "drawPer"),
        ("v0.4.5", "core-023", "chance"),
    ];

    #[test]
    fn r4382000_the_four_carried_definitions_read_their_missing_numbers_off_the_build() {
        use jackioh_engine::params::{ParamValueOptions, param_decl_of, param_value};
        use jackioh_engine::{PlayerId, with_shipped};
        crate::register_all();
        for (version, card, key) in R4382000_MISSING {
            let carried = &catalog_defs_at(version).expect("a carried version")[card];
            assert!(
                !carried.params.iter().flatten().any(|param| param.key == key),
                "{version}'s {card} declares {key}"
            );
            let build = CATALOG[card]
                .params
                .iter()
                .flatten()
                .find(|param| param.key == key)
                .unwrap_or_else(|| panic!("the build's {card} declares {key}"))
                .base;
            let s = jackioh_engine::testkit::scenario(serde_json::json!({
                "seed": "r4382000",
                "p1": { "hand": [card] },
            }));
            let state = s.state();
            let instance = state.players[PlayerId::P1].hand[0].clone();
            with_shipped(shipped_catalog(version), || {
                assert_eq!(
                    param_value(state, Some(&instance), key, ParamValueOptions::default()),
                    build,
                    "{version} {card} reads {key} off the build's definition"
                );
                // R2657006: `param_or` still reads its printed number there.
                assert!(
                    param_decl_of(state, card, key).is_none(),
                    "{version} {card} declares {key}"
                );
                let undeclared = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    param_value(
                        state,
                        Some(&instance),
                        "noSuchNumber",
                        ParamValueOptions::default(),
                    )
                }));
                let message = undeclared.expect_err("a number no definition declares read as a number");
                let message = message.downcast_ref::<String>().cloned().unwrap_or_default();
                assert!(message.contains("declares no number"), "{message}");
            });
            // Off a carried catalog, the build's card reads its own declaration as before.
            assert_eq!(
                param_value(state, Some(&instance), key, ParamValueOptions::default()),
                build
            );
        }
    }

    #[test]
    fn card_eras_start_at_each_change_of_definition_or_kept_script() {
        let carried = carried_versions();
        let at = |version: &str| {
            carried
                .iter()
                .position(|listed| *listed == version)
                .unwrap_or_else(|| panic!("{version} is not carried"))
        };
        for id in ["core-001", "classic-039", "core-023", "meditative-088"] {
            let eras = card_eras(id);
            assert!(!eras.is_empty(), "{id} has no era");
            for (first, last) in &eras {
                assert!(at(first) <= at(last), "{id}: {first} to {last}");
            }
            for pair in eras.windows(2) {
                assert!(at(pair[0].1) < at(pair[1].0), "{id}: {pair:?} overlap");
            }
        }
        let starts = |id: &str| {
            card_eras(id)
                .into_iter()
                .map(|(first, _)| first)
                .collect::<Vec<_>>()
        };
        // Outbreak's kept row ends at v0.4.4b and its definition declares `drawPer` from v0.4.6.
        assert!(
            starts("classic-039").contains(&"v0.4.5"),
            "{:?}",
            card_eras("classic-039")
        );
        assert!(
            starts("classic-039").contains(&"v0.4.6"),
            "{:?}",
            card_eras("classic-039")
        );
        assert!(
            starts("core-023").contains(&"v0.4.5"),
            "{:?}",
            card_eras("core-023")
        );
        // The True Sheep played alike from v0.3.1 to v0.3.2b, and declares `setCost` from v0.3.3.
        let sheep = card_eras("meditative-088");
        let holding = |version: &str| {
            sheep
                .iter()
                .position(|(first, last)| at(first) <= at(version) && at(version) <= at(last))
        };
        assert_eq!(holding("v0.3.1"), holding("v0.3.2b"), "{sheep:?}");
        assert!(starts("meditative-088").contains(&"v0.3.3"), "{sheep:?}");
        assert!(card_eras("no-such-card").is_empty());
    }

    #[test]
    fn r3538002_a_past_id_runs_the_script_kept_for_its_version() {
        // Pickle kept its v0.3.16 script under v0.4.0b: a past version from then runs it.
        let at = kept_row("v0.4.0b", "classic-008").expect("Pickle's kept row covers v0.4.0b");
        assert_eq!(KEPT_SCRIPTS[at].0, c008_pickle::ID);
        assert_eq!(KEPT_SCRIPTS[at].1, "v0.4.0b");
        assert!(std::ptr::fn_addr_eq(
            KEPT_SCRIPTS[at].2,
            c008_pickle::script_v0_3_16 as fn() -> CardScripts
        ));
        assert!(past_scripts("classic-008@v0.4.0b").is_some());
        // Core #13 has no kept row: its past versions run the card's own script.
        for id in past_ids("core-013", crate::CATALOG_VERSION, false) {
            assert!(past_scripts(&id).is_none(), "{id}");
        }
    }

    #[test]
    fn r3538000_a_record_is_the_newest_table_row_at_or_before_the_version() {
        // The v0.5.12k file's own rows: the record at that version is the file's row.
        assert_eq!(record_at("classic-002", "v0.5.12k"), Some((21, 43)));
        // The v0.4.0 file's: an older reference reads the older row.
        assert_eq!(record_at("classic-002", "v0.4.0"), Some((51, 113)));
        // No table ships from v0.5.12l to v0.6.2b, so v0.6.2b reads v0.5.12k's row too (the catalog
        // version reads the newest records file's, R3882000).
        assert_eq!(record_at("classic-002", "v0.6.2b"), Some((21, 43)));
        // A thin row is no record: v0.5.12k holds classic-001 at 10/16, so the walk goes back.
        let walked = record_at("classic-001", "v0.5.12k").expect("an older row");
        assert!(walked.1 >= WIN_RATE_RECORD_MIN_GAMES, "{walked:?}");
        assert_ne!(walked, (10, 16), "not the thin row");
        assert!(record_at("core-001", "v0.0.0-unknown").is_none());
    }

    #[test]
    fn r3882000_a_versions_records_come_first_and_a_later_file_moves_no_earlier_version() {
        let delta = |version: &str, win_rates: Option<usize>, records: Option<usize>| VersionDelta {
            version: version.to_string(),
            win_rates,
            records,
            ..VersionDelta::default()
        };
        let versions = [
            delta("v1", Some(0), None),
            delta("v2", None, None),
            delta("v3", Some(0), Some(1)),
            delta("v4", None, Some(2)),
        ];
        let table = |rows: &[(&str, i32, i32)]| -> IndexMap<String, (i32, i32)> {
            rows.iter()
                .map(|&(id, wins, games)| (id.to_string(), (wins, games)))
                .collect()
        };
        let rows = [
            table(&[("a", 10, 40), ("b", 5, 30)]),
            table(&[("a", 30, 40), ("b", 1, 5)]),
            table(&[("c", 25, 50)]),
        ];
        let record = |from: &str, card: &str, version: &str| record_in(&versions, &rows, from, card, version);
        // v3's records answer before its `win_rates/` table, and v4's, which lack "a", walk back to them.
        assert_eq!(record("v1", "a", "v3"), Some((30, 40)));
        assert_eq!(record("v1", "a", "v4"), Some((30, 40)));
        assert_eq!(record("v1", "c", "v4"), Some((25, 50)));
        // A thin row of record is no record: the walk goes on back to v1's table.
        assert_eq!(record("v1", "b", "v3"), Some((5, 30)));
        // Records shipped with v3 move nothing at v2 or before, so its games fold as they were played.
        assert_eq!(record("v1", "a", "v2"), Some((10, 40)));
        assert_eq!(record("v1", "c", "v3"), None);
        assert_eq!(record("v2", "a", "v2"), None);
    }

    #[test]
    fn r388_catalog_defs_at_rebuilds_every_shipped_snapshot_exact() {
        let patches: Value =
            serde_json::from_str(include_str!("../patches/patches.json")).expect("patches.json is JSON");
        let shipped: Vec<&str> = patches
            .as_array()
            .expect("patches.json is a list")
            .iter()
            .filter_map(|patch| patch.get("version").and_then(Value::as_str))
            .collect();
        assert_eq!(shipped_versions(), shipped);

        let oldest = catalog_defs_at("v0.1.0").expect("v0.1.0 is carried");
        let snapshot_v0_1_0: CardDefs = serde_json::from_value(
            serde_json::to_value(crate::snapshot_fold::snapshot("v0.1.0")).expect("a snapshot"),
        )
        .expect("v0.1.0 reads as cards");
        assert_eq!(
            serde_json::to_value(snapshots_own(oldest, &snapshot_v0_1_0)).expect("serializes"),
            serde_json::to_value(&snapshot_v0_1_0).expect("serializes")
        );

        // The newest is carried too, and v0.3.7b is rebuilt as its snapshot holds it, without the
        // pending patches' changes `catalog.json` already has.
        assert!(
            catalog_defs_at(crate::CATALOG_VERSION).is_some(),
            "the newest is carried"
        );
        let v0_3_7b = catalog_defs_at("v0.3.1").expect("v0.3.1 is carried");
        let snapshot_v0_3_7b: CardDefs = serde_json::from_value(
            serde_json::to_value(crate::snapshot_fold::snapshot("v0.3.1")).expect("a snapshot"),
        )
        .expect("v0.3.1 reads as cards");
        assert_eq!(
            serde_json::to_value(snapshots_own(v0_3_7b, &snapshot_v0_3_7b)).expect("serializes"),
            serde_json::to_value(&snapshot_v0_3_7b).expect("serializes")
        );

        assert!(catalog_defs_at("v0.0.0-unknown").is_none());
        assert!(catalog_at("v0.0.0-unknown").is_none());
    }

    /// R5414000, R767000, R4779000: from v0.7.0, the first with Unlucky; Core #23's games through v0.4.4b
    /// still fold under its printed odds. Read off the shipped history, it holds while the fragment is
    /// pending and once `patches ship` ships it.
    #[test]
    fn r5414000_r767000_games_before_it_fold_soul_shot_and_both_dreams_under_the_kept_scripts() {
        const KEY: &str = "fragment:soul-shot-both-reoccurring-dreams-and-mayor-medinamogger";
        let kept: [KeptScript; 3] = [
            (
                crate::scripts::classic_plus::c025_soul_shot::ID,
                KEY,
                crate::scripts::classic_plus::c025_soul_shot::script_kept_5414,
            ),
            (
                c023_reoccurring_dream::ID,
                KEY,
                c023_reoccurring_dream::script_kept_5414,
            ),
            (
                crate::scripts::training_grounds::c049_reoccurring_dream::ID,
                KEY,
                crate::scripts::training_grounds::c049_reoccurring_dream::script_kept_5414,
            ),
        ];
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let first = order
            .iter()
            .position(|version| version == "v0.7.0")
            .expect("v0.7.0 shipped");
        // The first version on the build's scripts: the fragment's, or none while it is pending.
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        for (id, key, script) in kept {
            let at = kept_row("v0.7.0", id).unwrap_or_else(|| panic!("{id}: a kept row covers v0.7.0"));
            assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, key));
            assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, script), "{id}");
            for version in &order[first..shipped_as] {
                assert_eq!(
                    kept_row(version, id),
                    Some(at),
                    "{id}: {version} ran the kept script"
                );
            }
            for version in &order[shipped_as..] {
                assert_ne!(
                    kept_row(version, id),
                    Some(at),
                    "{id}: {version} runs the build's script"
                );
            }
        }
        let at = kept_row("v0.4.4b", c023_reoccurring_dream::ID).expect("the v0.4.4b row");
        assert!(std::ptr::fn_addr_eq(
            KEPT_SCRIPTS[at].2,
            c023_reoccurring_dream::script_v0_4_4b as fn() -> CardScripts
        ));
    }

    /// R8905000, R767000, R4779000.
    #[test]
    fn r8905000_r767000_games_before_it_fold_the_seven_cards_under_the_kept_scripts() {
        const KEY: &str = "fragment:api-key-fishing-reoccurring-dream-and-selective-breeding";
        let kept: [KeptScript; 7] = [
            (
                crate::scripts::meditative::c021_api_key_fishing::ID,
                KEY,
                api_key_fishing_before_8905,
            ),
            (c023_reoccurring_dream::ID, KEY, reoccurring_dream_before_8905),
            (
                crate::scripts::training_grounds::c049_reoccurring_dream::ID,
                KEY,
                legacy_reoccurring_dream_before_8905,
            ),
            (
                crate::scripts::core::c042_eugenics::ID,
                KEY,
                selective_breeding_before_8905,
            ),
            (
                crate::scripts::vainglorious::c105_high_rolling_initiate::ID,
                KEY,
                high_rolling_initiate_before_8905,
            ),
            (
                crate::scripts::vainglorious::c170_gachaholics_anonymous::ID,
                KEY,
                gachaholics_anonymous_before_8905,
            ),
            (
                crate::scripts::vainglorious::c202_paper_weights::ID,
                KEY,
                paper_weights_before_8905,
            ),
        ];
        // TG #49 has #8846's row too. `patches ship` takes the fragments in the order they merged (R646),
        // so whichever has not shipped yet is added here in that order: #8846's, then this one.
        const MERGED_BEFORE: &str = "fragment:vainglorious-balance-changes-iii";
        let mut order = HISTORY.order.clone();
        let mut fragments = HISTORY.fragments.clone();
        for (key, next) in [(MERGED_BEFORE, "next"), (KEY, "after-next")] {
            let stem = key.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
            if !fragments.values().any(|shipped| shipped == stem) {
                order.push(next.to_string());
                fragments.insert(next.to_string(), stem.to_string());
            }
        }
        let ships_at = |key: &str| {
            let stem = key.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
            order
                .iter()
                .position(|version| fragments.get(version).is_some_and(|shipped| shipped == stem))
                .expect("shipped, or added above")
        };
        let keys: Vec<Option<usize>> = KEPT_SCRIPTS
            .iter()
            .map(|(_, key, _)| resolve_kept_key(key, &order, &fragments))
            .collect();
        let row = |version: &str, id: &str| covering_at(&order, KEPT_SCRIPTS, &keys, version, id);
        let shipped_as = ships_at(KEY);
        let newest_before = &order[shipped_as - 1];
        for (id, key, script) in kept {
            let at = row(newest_before, id).unwrap_or_else(|| panic!("{id}: no kept row"));
            assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, key));
            assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, script), "{id}");
            for version in &order[shipped_as..] {
                assert_ne!(
                    row(version, id),
                    Some(at),
                    "{id}: {version} runs the build's script"
                );
            }
        }
        let legacy = crate::scripts::training_grounds::c049_reoccurring_dream::ID;
        let before_both = &order[ships_at(MERGED_BEFORE) - 1];
        let at = row(before_both, legacy).expect("#8846's row");
        assert_eq!(KEPT_SCRIPTS[at].1, MERGED_BEFORE, "{before_both}");
        for (id, _, script) in &kept[4..] {
            for version in ["v0.9.0", "v0.9.0b"] {
                let at = kept_row(version, id).unwrap_or_else(|| panic!("{id}: no kept row at {version}"));
                assert!(
                    std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, *script),
                    "{id} at {version}"
                );
            }
        }
    }

    /// R9180000, R767000, R4779000.
    #[test]
    fn r9180000_r767000_games_before_it_fold_the_seven_cards_under_the_kept_scripts() {
        const KEY: &str =
            "fragment:lucky-works-on-deadmans-hand-book-of-knowledge-stratos-swarm-and-circadian-halfcycler";
        let kept: [KeptScript; 7] = [
            (c081_deadmans_hand::ID, KEY, deadmans_hand_before_9180),
            (c024_book_of_knowledge::ID, KEY, book_of_knowledge_before_9180),
            (c158_stratos_swarm::ID, KEY, stratos_swarm_before_9180),
            (
                c046_circadian_halfcycler::ID,
                KEY,
                circadian_halfcycler_before_9180,
            ),
            (
                crate::scripts::vainglorious::c105_high_rolling_initiate::ID,
                KEY,
                high_rolling_initiate_before_9180,
            ),
            (
                crate::scripts::vainglorious::c170_gachaholics_anonymous::ID,
                KEY,
                gachaholics_anonymous_before_9180,
            ),
            (
                crate::scripts::vainglorious::c202_paper_weights::ID,
                KEY,
                paper_weights_before_9180,
            ),
        ];
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let mut order = HISTORY.order.clone();
        let mut fragments = HISTORY.fragments.clone();
        if !fragments.values().any(|shipped| shipped == stem) {
            order.push("next".to_string());
            fragments.insert("next".to_string(), stem.to_string());
        }
        let shipped_as = order
            .iter()
            .position(|version| fragments.get(version).is_some_and(|shipped| shipped == stem))
            .expect("shipped, or added above");
        let keys: Vec<Option<usize>> = KEPT_SCRIPTS
            .iter()
            .map(|(_, key, _)| resolve_kept_key(key, &order, &fragments))
            .collect();
        let row = |version: &str, id: &str| covering_at(&order, KEPT_SCRIPTS, &keys, version, id);
        let newest_before = &order[shipped_as - 1];
        for (id, key, script) in kept {
            let at = row(newest_before, id).unwrap_or_else(|| panic!("{id}: no kept row"));
            assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, key));
            assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, script), "{id}");
            for version in &order[shipped_as..] {
                assert_ne!(
                    row(version, id),
                    Some(at),
                    "{id}: {version} runs the build's script"
                );
            }
        }
        // S #158 declared `stratos` through v0.8.2, `least` and `most` from v0.8.2b.
        let swarm = c158_stratos_swarm::ID;
        for (version, key) in [("v0.6.9o", "v0.8.2"), ("v0.8.2", "v0.8.2"), ("v0.8.2b", KEY)] {
            let at = row(version, swarm).unwrap_or_else(|| panic!("{version}: no kept row"));
            assert_eq!(KEPT_SCRIPTS[at].1, key, "{version}");
            assert!(
                std::ptr::fn_addr_eq(
                    KEPT_SCRIPTS[at].2,
                    stratos_swarm_before_9180 as fn() -> CardScripts
                ),
                "{version}"
            );
        }
    }

    /// R5475000, R767000, R4779000: read off the shipped history, so it holds while the fragment is
    /// pending and once it ships.
    #[test]
    fn r5475000_r767000_games_before_it_fold_logic_bombs_under_the_kept_scripts() {
        const KEY: &str = "fragment:summoned-copied-and-reborn-logic-bombs-count-down";
        let kept: [KeptScript; 2] = [
            (
                crate::scripts::infinite_assault::c141_logic_bomb::ID,
                KEY,
                crate::scripts::infinite_assault::c141_logic_bomb::script_kept_5475,
            ),
            (
                crate::scripts::felinors_vs_humans::c151_logic_bomb::ID,
                KEY,
                crate::scripts::felinors_vs_humans::c151_logic_bomb::script_kept_5475,
            ),
        ];
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        for (id, key, script) in kept {
            let at = kept_row(&order[0], id).unwrap_or_else(|| panic!("{id}: a kept row covers it"));
            assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, key));
            assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, script), "{id}");
            for version in &order[..shipped_as] {
                assert_eq!(
                    kept_row(version, id),
                    Some(at),
                    "{id}: {version} ran the kept script"
                );
            }
            for version in &order[shipped_as..] {
                assert_ne!(
                    kept_row(version, id),
                    Some(at),
                    "{id}: {version} runs the build's script"
                );
            }
        }
    }

    /// R8782000, R767000, R4779000: read off the shipped history, so it holds while the fragment is
    /// pending and once it ships.
    #[test]
    fn r8782000_r767000_games_before_it_fold_alternating_current_under_the_kept_script() {
        const KEY: &str = "fragment:alternating-current-no-longer-pays-out-for-a-unit-that-can-t";
        let id = crate::scripts::vainglorious::c062_alternating_current::ID;
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        // The first version on the build's script: the fragment's, or none while it is pending.
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
        assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, KEY));
        let kept: fn() -> CardScripts = alternating_current_before_8782;
        assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, kept));
        for version in &order[shipped_as..] {
            assert_ne!(
                kept_row(version, id),
                Some(at),
                "{version} runs the build's script"
            );
        }
    }

    /// R7782009, R767000, R4779000.
    #[test]
    fn r7782009_r767000_games_before_it_fold_call_to_chaos_glorious_under_the_kept_script() {
        const KEY: &str = "fragment:call-to-chaos-glorious-edition-s-quest-runs-its-cry";
        let id = crate::scripts::vainglorious::c193_call_to_chaos_glorious_edition::ID;
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
        assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, KEY));
        let kept: fn() -> CardScripts =
            crate::scripts::vainglorious::c193_call_to_chaos_glorious_edition::script_before_9119;
        assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, kept));
        for version in &order[shipped_as..] {
            assert_ne!(
                kept_row(version, id),
                Some(at),
                "{version} runs the build's script"
            );
        }
    }

    #[test]
    fn r3541000_r767000_games_before_it_fold_astrophage_under_the_kept_script() {
        const KEY: &str = "fragment:astrophage-gains-only-the-stats-it-really-steals";
        let id = crate::scripts::stinkyscape_plus::c086_astrophage::ID;
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
        assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, KEY));
        let kept: fn() -> CardScripts = crate::scripts::stinkyscape_plus::c086_astrophage::script_before_9118;
        assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, kept));
        for version in &order[shipped_as..] {
            assert_ne!(
                kept_row(version, id),
                Some(at),
                "{version} runs the build's script"
            );
        }
    }

    #[test]
    fn r8906000_r767000_games_before_it_fold_munion_seed_under_the_kept_script() {
        const KEY: &str = "fragment:a-buffed-munion-seed-grows-in-your-hand-by-the-number-on-its";
        let id = crate::scripts::vainglorious::c150_munion_seed::ID;
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
        assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, KEY));
        let kept: fn() -> CardScripts = crate::scripts::vainglorious::c150_munion_seed::script_before_8906;
        assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, kept));
        for version in &order[shipped_as..] {
            assert_ne!(
                kept_row(version, id),
                Some(at),
                "{version} runs the build's script"
            );
        }
    }

    #[test]
    fn r9762002_r767000_games_before_it_fold_the_great_wall_under_the_kept_script() {
        let id = crate::scripts::meditative::c097_7_the_great_wall::ID;
        let stem = WIDE_WALL_KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
        assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, WIDE_WALL_KEY));
        let kept: fn() -> CardScripts = crate::scripts::meditative::c097_7_the_great_wall::script_before_9762;
        assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, kept));
        for version in &order[shipped_as..] {
            assert_ne!(
                kept_row(version, id),
                Some(at),
                "{version} runs the build's script"
            );
        }
    }

    #[test]
    fn r10308000_r767000_games_before_it_fold_both_wide_cards_under_their_kept_scripts() {
        use crate::scripts::{meditative::c097_7_the_great_wall, vainglorious::c071_mr_wide};
        let stem = WIDE_KEYWORD_KEY
            .strip_prefix(FRAGMENT_KEY)
            .expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        for id in [c097_7_the_great_wall::ID, c071_mr_wide::ID] {
            let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
            assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, WIDE_KEYWORD_KEY));
            let kept = KEPT_SCRIPTS[at].2();
            for face in [&kept.base, &kept.radiant] {
                assert_eq!(face.flags().stands_wide, Some(true), "{id}");
            }
            for version in &order[shipped_as..] {
                assert_ne!(
                    kept_row(version, id),
                    Some(at),
                    "{version} runs the build's script"
                );
            }
        }
    }

    /// R8974000, R8974001: the three #8974 keeps, as the test above reads its row.
    #[test]
    fn r8974000_r767000_games_before_it_fold_the_three_under_their_kept_scripts() {
        const KEY: &str = "fragment:sovereigns-rise-and-halcyon-fold-summon-every-card-that-fits";
        use crate::scripts::vainglorious::{c121_cull, c187_halcyon_fold, c219_sovereigns_rise};
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        type Kept = fn() -> CardScripts;
        let rows: [(&str, Kept); 3] = [
            (c121_cull::ID, cull_before_8974),
            (c187_halcyon_fold::ID, halcyon_fold_before_8974),
            (c219_sovereigns_rise::ID, sovereigns_rise_before_8974),
        ];
        for (id, kept) in rows {
            let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
            assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, KEY));
            assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, kept), "{id}");
            for version in &order[shipped_as..] {
                assert_ne!(
                    kept_row(version, id),
                    Some(at),
                    "{id}: {version} runs the build's script"
                );
            }
        }
    }

    /// R9304000: the two #9304 keeps, as the test above reads its rows.
    #[test]
    fn r9304000_r767000_games_before_it_fold_the_two_under_their_kept_scripts() {
        const KEY: &str = "fragment:mimicked-bloodreaver-and-everything-you-ve-ever-played-keep";
        use crate::scripts::felinors_vs_humans::c191_everything_youve_ever_played;
        use crate::scripts::vainglorious::c081_5_mimicked_bloodreaver;
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        type Kept = fn() -> CardScripts;
        let rows: [(&str, Kept); 2] = [
            (c191_everything_youve_ever_played::ID, everything_before_9304),
            (c081_5_mimicked_bloodreaver::ID, bloodreaver_before_9304),
        ];
        for (id, kept) in rows {
            let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
            assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, KEY));
            assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, kept), "{id}");
            for version in &order[shipped_as..] {
                assert_ne!(
                    kept_row(version, id),
                    Some(at),
                    "{id}: {version} runs the build's script"
                );
            }
        }
    }

    /// R9386000: the two #9386 keeps, their rows as above, and each Locking a GIGA target's left zone alone.
    #[test]
    fn r9386000_r767000_games_before_it_fold_the_two_under_their_kept_scripts() {
        use crate::testing::{P2, card_spec, json, scenario};
        const KEY: &str = "fragment:a-card-that-locks-a-unit-s-zone-locks-every-zone-a-giga-or";
        use crate::scripts::infinite_assault::{c143_zero_click, c232_spaghettification};
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        // The zones the Radiant face Locks: a GIGA in lanes 2 and 3 its first target, a Unit in lane 4 its
        // second or its neighbor.
        let locks = |id: &str| {
            let mut s = scenario(json!({
                "seed": "kept-9386",
                "p1": { "hand": [card_spec(id, true), "core-005"], "library": crate::filler(4), "mana": 10 },
                "p2": {
                    "hand": ["core-005"],
                    "field": [{ "def": "core-008", "lane": 2 }, { "def": "core-008", "lane": 4 }],
                    "library": crate::filler(4),
                },
            }));
            let picks = [2, 4].map(|lane| s.unit_at(P2, lane).id);
            crate::stamp_giga(&mut s, &picks[0]);
            let aimed = if id == c143_zero_click::ID { 2 } else { 1 };
            let targets: Vec<serde_json::Value> = picks[..aimed]
                .iter()
                .map(|pick| json!({ "pick": "instance", "instanceId": pick }))
                .collect();
            s.play(id, json!({ "targets": targets }));
            crate::lock_events(&s)
        };
        type Kept = fn() -> CardScripts;
        let rows: [(&str, Kept); 2] = [
            (c143_zero_click::ID, c143_zero_click::script_before_9386),
            (
                c232_spaghettification::ID,
                c232_spaghettification::script_before_9386,
            ),
        ];
        for (id, kept) in rows {
            let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
            assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, KEY));
            assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, kept), "{id}");
            for version in &order[shipped_as..] {
                assert_ne!(
                    kept_row(version, id),
                    Some(at),
                    "{id}: {version} runs the build's script"
                );
            }
            assert_eq!(
                crate::under_kept_all(vec![(id, kept())], || locks(id)),
                ["p2 units 2", "p2 units 4"],
                "{id}: before"
            );
            assert_eq!(locks(id), ["p2 units 2", "p2 units 3", "p2 units 4"], "{id}: now");
        }
    }

    #[test]
    fn r8972000_r767000_games_before_it_fold_the_eleven_under_their_kept_scripts() {
        use crate::testing::{json, scenario};
        const KEY: &str = "fragment:auras-that-say-your-units-have-reach-your-units-only";
        const TRAP: &str = "core-018";
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        // Whether an aura of `script`, on the field as `id`, admits a set Trap of its controller.
        let admits_a_trap = |id: &str, script: &Script| {
            let unit = CATALOG[id].type_ == CardType::Unit;
            let (field, up) = (json!([id]), json!({ "def": id, "faceUp": true, "lane": 2 }));
            let mut s = scenario(json!({ "p1": {
                "field": if unit { field } else { json!([]) },
                "backrow": if unit { json!([TRAP]) } else { json!([TRAP, up]) },
            } }));
            if id == c090_in_too_deep::ID {
                s.card_mut(id).memory.insert(
                    jackioh_engine::subsystems::QUEST_MEMORY_KEY.to_string(),
                    json!({ "active": [], "progress": {}, "done": ["10"], "auras": ["M"], "waiting": [] }),
                );
            }
            let args = jackioh_engine::prelude::HookArgs {
                state: s.state(),
                self_: s.card(id),
                radiant: false,
            };
            let entries = script.aura.as_ref().expect("an aura")(args);
            assert!(!entries.is_empty(), "{id}: its aura acts");
            entries.iter().any(|entry| (entry.applies)(s.card(TRAP)))
        };
        let rows: Vec<&KeptScript> = KEPT_SCRIPTS.iter().filter(|(_, key, _)| *key == KEY).collect();
        assert_eq!(rows.len(), 11);
        let build = crate::scripts_of();
        for (id, _, script) in rows {
            let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
            assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (*id, KEY));
            for version in &order[shipped_as..] {
                assert_ne!(
                    kept_row(version, id),
                    Some(at),
                    "{version} runs the build's script"
                );
            }
            let kept = script();
            for (kept, now) in [
                (&kept.base, &build[*id].base),
                (&kept.radiant, &build[*id].radiant),
            ] {
                assert!(admits_a_trap(id, kept), "{id}: the kept aura reaches a Trap");
                assert!(!admits_a_trap(id, now), "{id}: the build's does not");
            }
        }
        for (id, key, script) in KEPT_SCRIPTS {
            if *id == c090_in_too_deep::ID && ![FIVE_MANA_KEY, VGP_BALANCE_II_KEY].contains(key) {
                assert!(
                    admits_a_trap(id, &script().base),
                    "{key}: In Too Deep's older script too"
                );
            }
        }
    }

    #[test]
    fn r8975000_r767000_games_before_it_fold_the_five_cards_under_their_kept_scripts() {
        const KEY: &str = "fragment:flame-tongue-totem-felinor-feelings-jungle-loser-manifestor";
        type Builder = fn() -> CardScripts;
        let kept: [(&str, Builder); 5] = [
            (
                crate::scripts::training_grounds::c021_flame_tongue_totem::ID,
                flame_tongue_totem_before_8975,
            ),
            (c032_felinor_feelings::ID, felinor_feelings_before_8975),
            (c019_2_jungle_loser::ID, jungle_loser_before_8975),
            (
                crate::scripts::felinors_vs_humans::c046_manifestor::ID,
                manifestor_before_8975,
            ),
            (
                crate::scripts::vainglorious::c196_certified_throwcon::ID,
                certified_throwcon_before_8975,
            ),
        ];
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        for (id, before) in kept {
            let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
            assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, KEY));
            assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, before), "{id}");
            for version in &order[shipped_as..] {
                assert_ne!(
                    kept_row(version, id),
                    Some(at),
                    "{version} runs the build's script"
                );
            }
        }
    }

    #[test]
    fn r9070000_r767000_games_before_it_fold_both_cards_under_their_kept_scripts() {
        const KEY: &str = "fragment:personal-trainer-and-bulwark-totem";
        type Builder = fn() -> CardScripts;
        let kept: [(&str, Builder); 2] = [
            (
                crate::scripts::training_grounds::c002_personal_trainer::ID,
                personal_trainer_before_9070,
            ),
            (
                crate::scripts::puzzle_box::c014_bulwark_totem::ID,
                bulwark_totem_before_9070,
            ),
        ];
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        for (id, before) in kept {
            let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
            assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, KEY));
            assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, before), "{id}");
            for version in &order[shipped_as..] {
                assert_ne!(
                    kept_row(version, id),
                    Some(at),
                    "{version} runs the build's script"
                );
            }
        }
    }

    /// R8973000: every version up to the one the key stands for folds with copies that drop the numbers, logs
    /// without them and Crystal Infusion's kept script; the build, and a version after it, keep them.
    #[test]
    fn r8973000_r767000_games_before_it_fold_copies_without_the_numbers() {
        use crate::testing::*;
        crate::register_all();
        let infusion = crate::scripts::vainglorious::c093_crystal_infusion::ID;
        let last = resolve_kept_key(COPIES_KEEP_NUMBERS_KEY, &HISTORY.order, &HISTORY.fragments)
            .expect("the key stands for a version");
        for (at, version) in HISTORY.order.iter().enumerate() {
            assert_eq!(copies_drop_numbers_at(version), at <= last, "{version}");
        }
        let before = &HISTORY.order[last];
        let row = kept_row(before, infusion).expect("a kept row covers the version before it");
        assert_eq!(
            (KEPT_SCRIPTS[row].0, KEPT_SCRIPTS[row].1),
            (infusion, COPIES_KEEP_NUMBERS_KEY)
        );
        let older = catalog_at(before).expect("a carried version");

        let copied = |catalog: Option<&'static ShippedCatalog>| {
            jackioh_engine::with_shipped(catalog, || {
                let mut s = crate::scenario(json!({
                    "p1": {
                        "backrow": [{ "def": infusion, "faceUp": true, "lane": 1 }],
                        "hand": [crate::JOLT, SPELL],
                        "library": crate::filler(4),
                        "mana": 10,
                    },
                    "p2": { "hand": [SPELL], "library": crate::filler(4) },
                }));
                let jolt = crate::numbered_jolt(&mut s, crate::JOLT);
                s.play(&jolt, pick::targets(pick::hero(P2)));
                let copy = s.hand(P1).into_iter().find(|card| card.def_id == crate::JOLT);
                let logged = js(&s.state().players[P1]).to_string();
                (
                    copy.expect("the copy"),
                    logged.contains("stamped\":{\"cost\":4,\"damage\":7,\"heal\":5},\"turn"),
                )
            })
        };
        let (copy, logged) = copied(Some(older));
        assert_eq!((copy.stamped, copy.fixed_x, logged), (None, None, false));
        let (copy, logged) = copied(None);
        crate::expect_numbers(&copy, Some(4));
        assert!(logged, "the recursion log names them");
    }

    /// R9280000: every version up to the one the key stands for folds with max mana at 4; the build at 5.
    #[test]
    fn r9280000_r767000_games_before_it_stop_at_4_max_mana() {
        use crate::testing::*;
        crate::register_all();
        let last = resolve_kept_key(FIVE_MANA_KEY, &HISTORY.order, &HISTORY.fragments)
            .expect("the key stands for a version");
        for (at, version) in HISTORY.order.iter().enumerate() {
            assert_eq!(four_mana_at(version), at <= last, "{version}");
        }
        let older = catalog_at(&HISTORY.order[last]).expect("a carried version");
        let most = |catalog: Option<&'static ShippedCatalog>| {
            jackioh_engine::with_shipped(catalog, || {
                let mut s = crate::scenario(json!({
                    "p1": { "hand": [SPELL], "library": crate::filler(4) },
                    "p2": { "hand": [SPELL], "library": crate::filler(4) },
                }));
                s.state_mut().players.p1.turns_started = 20;
                crate::next_turn_of(&mut s, P1);
                s.state().players.p1.mana.max
            })
        };
        assert_eq!((most(Some(older)), most(None)), (EARLIER_MAX_MANA, MAX_MANA));
    }

    #[test]
    fn r9652000_r767000_games_before_it_launch_a_starship_for_4() {
        use crate::testing::*;
        use jackioh_engine::config::STARSHIP_LAUNCH_COST;
        crate::register_all();
        let last = resolve_kept_key(DISCIPLE_REWORK_KEY, &HISTORY.order, &HISTORY.fragments)
            .expect("the key stands for a version");
        for (at, version) in HISTORY.order.iter().enumerate() {
            assert_eq!(launches_cost_4_at(version), at <= last, "{version}");
        }
        let older = catalog_at(&HISTORY.order[last]).expect("a carried version");
        let asked = |catalog: Option<&'static ShippedCatalog>| {
            jackioh_engine::with_shipped(catalog, || {
                let s = crate::scenario(json!({ "p1": {}, "p2": {} }));
                jackioh_engine::prelude::launch_cost(s.state(), P1)
            })
        };
        assert_eq!(
            (asked(Some(older)), asked(None)),
            (EARLIER_STARSHIP_LAUNCH_COST, STARSHIP_LAUNCH_COST)
        );
        assert_eq!((EARLIER_STARSHIP_LAUNCH_COST, STARSHIP_LAUNCH_COST), (4, 3));
    }

    /// R10343000: a Nerf, a fusion and a craft stop at (5) now, at (4) in an older game.
    #[test]
    fn r10343000_r767000_games_before_it_cap_a_nerf_a_fusion_and_a_craft_at_4() {
        use jackioh_engine::config::{CRAFT_MAX_COST, EARLIER_CARD_COST_CAP, FUSE_COST_CAP, TUNE_COST_CAP};
        crate::register_all();
        let order = &HISTORY.order;
        let last = resolve_kept_key(VGP_BALANCE_III_KEY, order, &HISTORY.fragments)
            .expect("the key stands for a version");
        for (at, version) in order.iter().enumerate() {
            assert_eq!(costs_stop_at_4_at(version), at <= last, "{version}");
        }
        let older = catalog_at(&order[last]).expect("a carried version");
        let caps = |catalog: Option<&'static ShippedCatalog>| {
            jackioh_engine::with_shipped(catalog, || {
                [FUSE_COST_CAP, TUNE_COST_CAP, CRAFT_MAX_COST].map(jackioh_engine::prelude::standard_cost_cap)
            })
        };
        assert_eq!(caps(Some(older)), [EARLIER_CARD_COST_CAP; 3]);
        assert_eq!(caps(None), [5; 3]);
        assert_eq!(EARLIER_CARD_COST_CAP, 4);
    }

    /// R10343017: the Marketplace stocks its contracts now, and rolls cards in an older game.
    #[test]
    fn r10343017_r767000_games_before_it_roll_cards_at_the_marketplace() {
        use crate::testing::*;
        use jackioh_engine::effects::gain_market_credits;
        crate::register_all();
        let order = &HISTORY.order;
        let last = resolve_kept_key(MARKET_CONTRACTS_KEY, order, &HISTORY.fragments)
            .expect("the key stands for a version");
        for (at, version) in order.iter().enumerate() {
            assert_eq!(rolls_market_cards_at(version), at <= last, "{version}");
        }
        let older = catalog_at(&order[last]).expect("a carried version");
        let shops = |catalog: Option<&'static ShippedCatalog>| {
            jackioh_engine::with_shipped(catalog, || {
                let mut s = crate::scenario(json!({ "p1": {}, "p2": {} }));
                run_as(&mut s, gain_market_credits(json_as(json!({ "amount": 5 }))), P1);
                let market = s.state().marketplace.clone().expect("open");
                market
                    .offers
                    .iter()
                    .filter(|offer| offer.owner == Some(P1))
                    .map(|offer| offer.shop.is_some())
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(shops(Some(older)), [false; 4]);
        assert_eq!(shops(None), [true; 5]);
    }

    /// R9686003: a played Unit is remembered BOOSTED now, unboosted in an older game.
    #[test]
    fn r9686003_r767000_games_before_it_remember_a_rank_without_its_boost() {
        use crate::testing::*;
        crate::register_all();
        let order = &HISTORY.order;
        let last = resolve_kept_key(BALANCE_CHANGES_V_KEY, order, &HISTORY.fragments)
            .expect("the key stands for a version");
        for (at, version) in order.iter().enumerate() {
            assert_eq!(remembers_unboosted_at(version), at <= last, "{version}");
        }
        let older = catalog_at(&order[last]).expect("a carried version");
        let gained = |catalog: Option<&'static ShippedCatalog>| {
            jackioh_engine::with_shipped(catalog, || {
                let mut s = crate::scenario(json!({
                    "p1": { "backrow": ["vainglorious-210"], "hand": ["stand-in (0) 1/1", FILLER] },
                    "p2": {},
                }));
                let unit = s.hand(P1)[0].id.clone();
                let natural = s
                    .card(&unit)
                    .rank
                    .expect("ranked while a ranked Field Spell stands");
                s.play(unit.as_str(), json!({ "zone": 1 }));
                s.state().players[P1].last_played_rank.expect("remembered") - natural
            })
        };
        assert_eq!((gained(Some(older)), gained(None)), (0, 1));
    }

    /// R9659000: a Windfury Direwolf (Frenzy) attacks twice after its kill in an older game (#9926), once now.
    #[test]
    fn r9659000_r767000_games_before_it_get_every_attack_back() {
        use crate::testing::*;
        const DIREWOLF: &str = "felinorsvshumans-014";
        const WALL: &str = "stand-in (0) 0/99";
        const PREY: &str = "stand-in (0) 0/1";
        crate::register_all();
        let order = &HISTORY.order;
        let last = resolve_kept_key(ONE_ATTACK_BACK_KEY, order, &HISTORY.fragments)
            .expect("the key stands for a version");
        assert_eq!(order[last], "v0.10.1d");
        for (at, version) in order.iter().enumerate() {
            assert_eq!(refreshes_every_attack_at(version), at <= last, "{version}");
        }
        let last_attack = |version: Option<&str>| {
            let catalog = version.map(|version| catalog_at(version).expect("a carried version"));
            jackioh_engine::with_shipped(catalog, || {
                let mut s = crate::scenario(json!({
                    "p1": { "field": [{ "def": DIREWOLF, "lane": 1 }] },
                    "p2": { "field": [{ "def": WALL, "lane": 1 }, { "def": PREY, "lane": 2 }] },
                }));
                s.state_mut().players[P1].auto_end_turn = Some(false);
                let wolf = s.unit_at(P1, 1).id;
                let wall = s.unit_at(P2, 1).id;
                let prey = s.unit_at(P2, 2).id;
                jackioh_engine::state::find_instance_mut(s.state_mut(), &wolf)
                    .expect("it stands")
                    .granted_keywords
                    .push(Keyword::Windfury);
                s.attack(&wolf, &wall).attack(&wolf, &prey);
                assert!(s.unit(P2, 2).is_none(), "the kill Frenzy answers");
                s.attack(&wolf, &wall);
                let attack = jackioh_engine::Action::new(
                    jackioh_engine::ActionBody::Attack {
                        attacker_id: wolf,
                        target_id: wall,
                    },
                    P1,
                    "last-attack",
                );
                jackioh_engine::reduce(s.state(), &attack).error
            })
        };
        assert_eq!(last_attack(Some("v0.8.8e")), None);
        assert_eq!(last_attack(Some(&order[last])), None);
        let refused = Some("that unit has already acted this turn".to_string());
        assert_eq!(last_attack(None), refused);
        if let Some(after) = order
            .get(last + 1)
            .filter(|version| catalog_at(version).is_some())
        {
            assert_eq!(last_attack(Some(after)), refused, "{after}");
        }
    }

    /// R9652001: every card issue #9652 rewrote folds the version before it under its script of then.
    #[test]
    fn r9652001_r767000_games_before_it_fold_the_disciples_under_their_kept_scripts() {
        let order = &HISTORY.order;
        let last = resolve_kept_key(DISCIPLE_REWORK_KEY, order, &HISTORY.fragments)
            .expect("the key stands for a version");
        let kept: Vec<(usize, &str)> = KEPT_SCRIPTS
            .iter()
            .enumerate()
            .filter(|(_, row)| row.1 == DISCIPLE_REWORK_KEY)
            .map(|(at, row)| (at, row.0))
            .collect();
        assert_eq!(kept.len(), 13);
        for (at, id) in kept {
            assert_eq!(kept_row(&order[last], id), Some(at), "{id}");
            for version in &order[last + 1..] {
                assert_ne!(
                    kept_row(version, id),
                    Some(at),
                    "{id}: {version} runs the build's script"
                );
            }
        }
    }

    /// R767000, R4779000, R5966000: #5888's and #5966's fragments both keep each Drone Assembler. While
    /// both are pending their keys stand for the same version and the first row wins, so #5888's row,
    /// the script before its Taunt and #5966's gate, must come first: it is what that version ran. Once
    /// they ship, #5888 first, each row covers the version its own key stands for.
    #[test]
    fn r5966000_r767000_a_drone_assembler_folds_5888_s_row_where_both_fragments_stand_for_one_version() {
        use crate::scripts::stinkyscape_plus::{
            c008_drone_assembler_v3, c009_drone_assembler_v4, c010_drone_assembler_v5,
        };
        crate::register_all();
        let row = |id: &str, stem: &str| {
            KEPT_SCRIPTS
                .iter()
                .position(|(kept_id, key, _)| *kept_id == id && *key == format!("{FRAGMENT_KEY}{stem}"))
                .unwrap_or_else(|| panic!("{id}: a row kept under {stem}"))
        };
        for id in [
            c008_drone_assembler_v3::ID,
            c009_drone_assembler_v4::ID,
            c010_drone_assembler_v5::ID,
        ] {
            let before_5888 = row(id, "felinors-vs-humans-balance-changes-v");
            let before_5966 = row(id, "under-the-lasting-giga-an-activate-a-trap-and-a-cast-on-draw");
            let at_5888 = kept_version(before_5888).expect("#5888's key stands for a version");
            assert_eq!(
                kept_row(at_5888, id),
                Some(before_5888),
                "{id}: {at_5888} ran the script before #5888"
            );
            let at_5966 = kept_version(before_5966).expect("#5966's key stands for a version");
            if at_5966 != at_5888 {
                assert_eq!(
                    kept_row(at_5966, id),
                    Some(before_5966),
                    "{id}: {at_5966} ran #5888's script"
                );
            }
        }
    }

    /// R767000, R8853000: #9180 and #8853 both keep Gachaholics Anonymous. As above, #9180's row comes first:
    /// it holds the script before either, #8853's the one with #9180's pool.
    #[test]
    fn r8853000_r767000_gachaholics_anonymous_folds_9180_s_row_first() {
        crate::register_all();
        let id = crate::scripts::vainglorious::c170_gachaholics_anonymous::ID;
        let row = |stem: &str| {
            KEPT_SCRIPTS
                .iter()
                .position(|(kept_id, key, _)| *kept_id == id && *key == format!("{FRAGMENT_KEY}{stem}"))
                .unwrap_or_else(|| panic!("a row kept under {stem}"))
        };
        let before_9180 =
            row("lucky-works-on-deadmans-hand-book-of-knowledge-stratos-swarm-and-circadian-halfcycler");
        let before_8853 = row("the-radiant-pass");
        let at_9180 = kept_version(before_9180).expect("#9180's key stands for a version");
        assert_eq!(
            kept_row(at_9180, id),
            Some(before_9180),
            "{at_9180} ran the script before both"
        );
        let at_8853 = kept_version(before_8853).expect("#8853's key stands for a version");
        if at_8853 != at_9180 {
            assert_eq!(
                kept_row(at_8853, id),
                Some(before_8853),
                "{at_8853} ran #9180's script"
            );
        }
    }

    #[test]
    fn r2179002_r767000_games_before_it_spring_the_four_traps_on_a_unit_cast_on_draw() {
        const KEY: &str = "fragment:sheepish-explosive-runes-cognitive-dissonance-and";
        type Builder = fn() -> CardScripts;
        let kept: [(&str, Builder); 4] = [
            (crate::scripts::core::c041_sheepish::ID, sheepish_before_9116),
            (
                crate::scripts::training_grounds::c014_explosive_trap::ID,
                explosive_runes_before_9116,
            ),
            (
                crate::scripts::infinite_assault::c043_cognitive_dissonance::ID,
                cognitive_dissonance_before_9116,
            ),
            (
                crate::scripts::infinite_assault::c188_overfitting::ID,
                overfitting_before_9116,
            ),
        ];
        for (id, before) in kept {
            for radiant in [false, true] {
                crate::under_kept_all(vec![(id, before())], || {
                    // p1 draws the Cast on draw Unit (C+ #26 Tommy Tempo) as its turn starts.
                    let mut s = crate::scenario(serde_json::json!({
                        "active": "p2",
                        "p1": { "library": ["classicplus-026", "core-008", "core-008"] },
                        "p2": {
                            "backrow": [{ "def": id, "radiant": radiant, "faceUp": false, "lane": 1 }],
                            "hand": ["core-008"],
                            "library": ["core-008", "core-008"],
                        },
                    }));
                    s.end_turn();
                    assert!(
                        s.events().iter().any(
                            |event| matches!(event, GameEvent::TrapFired { def_id, .. } if def_id == id)
                        ),
                        "{id} radiant={radiant}: the kept script answers the cast on draw"
                    );
                });
            }
        }
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        for (id, before) in kept {
            let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
            assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, KEY));
            assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, before), "{id}");
            for version in &order[shipped_as..] {
                assert_ne!(
                    kept_row(version, id),
                    Some(at),
                    "{version} runs the build's script"
                );
            }
        }
    }

    #[test]
    fn r9305000_r767000_games_before_it_fold_the_three_under_their_kept_scripts() {
        const KEY: &str = "fragment:radiant-midas-s-touch-scout-mine-and-grumpjaw-do-what-their";
        type Builder = fn() -> CardScripts;
        let kept: [(&str, Builder); 3] = [
            (
                crate::scripts::vainglorious::c035_grumpjaw::ID,
                crate::scripts::vainglorious::c035_grumpjaw::script_before_9305,
            ),
            (
                crate::scripts::vainglorious::c115_scout_mine::ID,
                scout_mine_before_9305,
            ),
            (
                crate::scripts::vainglorious::c190_deal_with_the_devil::ID,
                crate::scripts::vainglorious::c190_deal_with_the_devil::script_before_9305,
            ),
        ];
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        for (id, before) in kept {
            let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
            assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, KEY));
            assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, before), "{id}");
            for version in &order[shipped_as..] {
                assert_ne!(
                    kept_row(version, id),
                    Some(at),
                    "{version} runs the build's script"
                );
            }
        }
    }

    #[test]
    fn r767000_games_before_it_fold_book_of_monstruo_under_the_kept_script() {
        const KEY: &str = "fragment:book-of-monstruo-can-add-the-two-vainglorious-chaos-golems";
        let id = crate::scripts::felinors_vs_humans::c027_book_of_monstruo::ID;
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
        assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, KEY));
        let kept: fn() -> CardScripts =
            crate::scripts::felinors_vs_humans::c027_book_of_monstruo::script_before_9242;
        assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, kept));
        for version in &order[shipped_as..] {
            assert_ne!(
                kept_row(version, id),
                Some(at),
                "{version} runs the build's script"
            );
        }
    }

    /// R9387000, R767000, R4779000.
    #[test]
    fn r9387000_r767000_games_before_it_fold_bloodforged_crusader_under_the_kept_script() {
        const KEY: &str = "fragment:bloodforged-crusader-spares-your-units-on-the-board-that-are";
        let id = crate::scripts::felinors_vs_humans::c073_bloodforged_crusader::ID;
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
        assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, KEY));
        let kept: fn() -> CardScripts = bloodforged_crusader_before_9387;
        assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, kept));
        for version in &order[shipped_as..] {
            assert_ne!(
                kept_row(version, id),
                Some(at),
                "{version} runs the build's script"
            );
        }
    }

    /// R10006000, R767000, R4779000.
    #[test]
    fn r10006000_r767000_games_before_it_fold_j_lease_under_the_kept_script() {
        use crate::scripts::vainglorious_plus::c014_j_lease_v_vain_ex_plorer::{ID, script_before_10006};
        let order = &HISTORY.order;
        let last = resolve_kept_key(ONE_ACTIVATE_KEY, order, &HISTORY.fragments).expect("a version");
        let at = kept_row(&order[last], ID).expect("a kept row covers the version before it");
        assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (ID, ONE_ACTIVATE_KEY));
        let kept: fn() -> CardScripts = script_before_10006;
        assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, kept));
        assert_eq!(
            kept_row("v0.10.1p", ID),
            Some(at),
            "the version that brought the card"
        );
        for version in &order[last + 1..] {
            assert_ne!(
                kept_row(version, ID),
                Some(at),
                "{version} runs the build's script"
            );
        }
    }

    /// R9966009, R767000, R4779000.
    #[test]
    fn r9966009_r767000_games_before_it_fold_vigor_under_the_kept_script() {
        use crate::scripts::vainglorious_plus::c022_3_vigor::{ID, script_before_9966};
        let order = &HISTORY.order;
        let last = resolve_kept_key(VIGOR_CAP_KEY, order, &HISTORY.fragments).expect("a version");
        let at = kept_row(&order[last], ID).expect("a kept row covers the version before it");
        assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (ID, VIGOR_CAP_KEY));
        let kept: fn() -> CardScripts = script_before_9966;
        assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, kept));
        assert_eq!(
            kept_row("v0.10.1p", ID),
            Some(at),
            "the version that brought the card"
        );
        for version in &order[last + 1..] {
            assert_ne!(
                kept_row(version, ID),
                Some(at),
                "{version} runs the build's script"
            );
        }
    }

    /// R9455000, R767000, R4779000.
    #[test]
    fn r9455000_r767000_games_before_it_fold_the_two_quests_under_their_kept_scripts() {
        use crate::scripts::vainglorious::{c096_heros_journey, c215_frozen_through_time};
        const KEY: &str = "fragment:a-card-with-something-fused-into-it-still-counts-as-itself";
        let stem = KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        type Kept = fn() -> CardScripts;
        let rows: [(&str, Kept); 2] = [
            (c215_frozen_through_time::ID, frozen_through_time_before_9455),
            (c096_heros_journey::ID, heros_journey_before_9455),
        ];
        for (id, kept) in rows {
            let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
            assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, KEY));
            assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, kept), "{id}");
            for version in &order[shipped_as..] {
                assert_ne!(
                    kept_row(version, id),
                    Some(at),
                    "{id}: {version} runs the build's script"
                );
            }
        }
    }

    /// R9456000: what `id`'s Radiant face makes of an Embiggened card of p2's: the Lad's exiles, Jones's draws,
    /// a Privilege Escalation's picks, Total Compromise's steals, and whether the Bunny ranks a (1) Wall above
    /// a (3) Unit.
    fn reads_an_embiggened_card(id: &str) -> usize {
        use crate::testing::*;
        use jackioh_engine::testkit::cursor_where;
        let wall = (THORIUM_WALL, json!({ "embiggen": true, "zone": 1 }));
        let held = json!({ "hand": [card_spec(id, true)] });
        let stands = json!({ "hand": [HIT_JOB], "field": [card_spec(id, true)] });
        match id {
            "stinkyscape-113" => against_played(stands, &[wall]).pile(P2, "exile").len(),
            "felinorsvshumans-075" => {
                let aura = (UNBIASED_IMMIGRATION, json!({ "embiggen": true }));
                let mut s = against_played(held, &[aura]);
                let field = s.backrow(P2, 1).expect("p2's Field Spell");
                s.play(id, pick::targets(pick::instance(&field)));
                s.last_count("drawn")
            }
            "felinorsvshumans-176" | "infiniteassault-131" => {
                against_played(held, &[wall]).play_targets(id).len()
            }
            "infiniteassault-144" => {
                let mut s = against_played(held, &[wall]);
                s.play(id, json!({}));
                units_of(&s, P1).len()
            }
            "stinkyscapeplus-025" => {
                let three = ("stand-in (3) 3/3", json!({ "zone": 4 }));
                let mut s = against_played(stands, &[wall, three]);
                let seed = s.state().seed.clone();
                s.state_mut().rng_cursor = cursor_where(&seed, |cursor| {
                    let mut rng = Rng::new(&seed, cursor);
                    (rng.int(2), rng.int(2)) == (0, 1)
                });
                let bunny = s.unit_at(P1, 1);
                s.play(HIT_JOB, pick::targets(pick::instance(&bunny)));
                standing(&s, P1, THORIUM_WALL).len()
            }
            other => panic!("{other} is none of the six"),
        }
    }

    /// R9456000, R767000, R4779000: the six rows, and each script kept before them, read the price paid.
    #[test]
    fn r9456000_r767000_games_before_it_fold_the_six_under_their_kept_scripts() {
        use crate::scripts::felinors_vs_humans::{c075_illinois_jones, c176_privilege_escalation};
        use crate::scripts::infinite_assault::{c131_privilege_escalation, c144_total_compromise};
        use crate::scripts::stinkyscape::c113_a_very_dandy_lad;
        type Kept = fn() -> CardScripts;
        let stem = COST_READ_KEY.strip_prefix(FRAGMENT_KEY).expect("a fragment key");
        let order = &HISTORY.order;
        let shipped_as = order
            .iter()
            .position(|version| {
                HISTORY
                    .fragments
                    .get(version)
                    .is_some_and(|shipped| shipped == stem)
            })
            .unwrap_or(order.len());
        let newest_before = &order[shipped_as - 1];
        let rows: [(&str, Kept, &[Kept], usize, usize); 6] = [
            (
                c113_a_very_dandy_lad::ID,
                a_very_dandy_lad_before_9456,
                &[c113_a_very_dandy_lad::script_before_9280],
                1,
                0,
            ),
            (c075_illinois_jones::ID, illinois_jones_before_9456, &[], 3, 5),
            (
                c176_privilege_escalation::ID,
                plagiarized_escalation_before_9456,
                &[c176_privilege_escalation::script_before_6216],
                1,
                0,
            ),
            (
                c131_privilege_escalation::ID,
                privilege_escalation_before_9456,
                &[],
                1,
                0,
            ),
            (c144_total_compromise::ID, total_compromise_before_9456, &[], 1, 0),
            (
                c025_snom_bunny::ID,
                snom_bunny_before_9456,
                &[
                    c025_snom_bunny::script_before_9280,
                    c025_snom_bunny::script_before_balance_v,
                    c025_snom_bunny::script_v0_6_9j,
                ],
                0,
                1,
            ),
        ];
        for (id, kept, older, now, then) in rows {
            let at = kept_row(newest_before, id).expect("a kept row covers the version before it");
            assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, COST_READ_KEY));
            assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, kept), "{id}");
            for version in &order[shipped_as..] {
                assert_ne!(
                    kept_row(version, id),
                    Some(at),
                    "{id}: {version} runs the build's script"
                );
            }
            assert_eq!(reads_an_embiggened_card(id), now, "{id}: now");
            for (place, script) in std::iter::once(&kept).chain(older).enumerate() {
                let read = crate::under_kept(id, script(), || reads_an_embiggened_card(id));
                assert_eq!(read, then, "{id}: kept script {place}");
            }
        }
    }

    /// R9663014: in `TRIES` games of `id`, how many held its River card once played.
    fn river_games(id: &str, modes: serde_json::Value, river: &str) -> usize {
        use crate::testing::{FILLER, P1, card_spec, filler, idle, json, scenario};
        const TRIES: usize = 100;
        (0..TRIES)
            .filter(|n| {
                let mut s = scenario(json!({
                    "seed": format!("river-swap-{n}"),
                    "p1": { "hand": [card_spec(id, false), FILLER], "library": filler(4), "mana": 10 },
                    "p2": idle(),
                }));
                s.play(id, modes.clone());
                s.unit(P1, 4).is_some_and(|unit| unit.def_id == river)
                    || s.hand(P1).iter().any(|card| card.def_id == river)
            })
            .count()
    }

    #[test]
    fn r9663014_r767000_games_before_it_never_swap_a_support_option_for_rivers() {
        use crate::query::RIVER;
        use crate::scripts::classic_plus::c019_league_of_losers;
        use crate::scripts::vainglorious::{c004_mobile_losers, c171_swear_roll, c173_one_trick};
        use crate::testing::json;
        type Kept = fn() -> CardScripts;
        let order = &HISTORY.order;
        let last = resolve_kept_key(VGP_KEY, order, &HISTORY.fragments).expect("a version");
        let rows: [(&str, Kept, &str, serde_json::Value); 3] = [
            (
                c019_league_of_losers::ID,
                league_of_losers_before_9663,
                RIVER.loser,
                json!({}),
            ),
            (
                c004_mobile_losers::ID,
                mobile_losers_before_9663,
                RIVER.mobile_loser,
                json!({}),
            ),
            (
                c171_swear_roll::ID,
                swear_roll_before_9663,
                RIVER.id,
                json!({ "modes": ["Support"] }),
            ),
        ];
        for (id, kept, river, modes) in rows {
            let at = kept_row(&order[last], id).expect("a kept row covers the version before it");
            assert_eq!((KEPT_SCRIPTS[at].0, KEPT_SCRIPTS[at].1), (id, VGP_KEY));
            assert!(std::ptr::fn_addr_eq(KEPT_SCRIPTS[at].2, kept), "{id}");
            for version in &order[last + 1..] {
                assert_ne!(
                    kept_row(version, id),
                    Some(at),
                    "{id}: {version} runs the build's script"
                );
            }
            assert!(river_games(id, modes.clone(), river) > 0, "{id}: now");
            let then = crate::under_kept(id, kept(), || river_games(id, modes, river));
            assert_eq!(then, 0, "{id}: then");
        }
        // R9663013: One Trick's pool is read from the version's catalog, which had no River.
        let before = catalog_at(&order[last]).expect("a carried version");
        for unit in RIVER.units {
            assert!(!before.defs().contains_key(unit), "{unit}");
        }
        jackioh_engine::with_shipped(Some(before), || {
            for unit in RIVER.units {
                assert_eq!(river_games(c173_one_trick::ID, json!({}), unit), 0);
            }
        });
    }
}
