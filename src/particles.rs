//! 粒子名称 → `pumpkin:plugin/particles.particle` 枚举映射。
//!
//! 名称以 `particles.wit` 的规范名为基准（内部统一存 snake_case），
//! 查询时同时接受 kebab-case 与 `minecraft:` 前缀。

use pumpkin_plugin_api::wit::pumpkin::plugin::particles::Particle;

/// 全部可用粒子（规范名, 枚举值）。
pub static PARTICLES: &[(&str, Particle)] = &[
    ("angry_villager", Particle::AngryVillager),
    ("block", Particle::Block),
    ("block_marker", Particle::BlockMarker),
    ("bubble", Particle::Bubble),
    ("sulfur_bubbles", Particle::SulfurBubbles),
    ("noxious_gas", Particle::NoxiousGas),
    ("noxious_gas_cloud", Particle::NoxiousGasCloud),
    ("geyser", Particle::Geyser),
    ("geyser_base", Particle::GeyserBase),
    ("geyser_poof", Particle::GeyserPoof),
    ("geyser_plume", Particle::GeyserPlume),
    ("cloud", Particle::Cloud),
    ("copper_fire_flame", Particle::CopperFireFlame),
    ("crit", Particle::Crit),
    ("damage_indicator", Particle::DamageIndicator),
    ("dragon_breath", Particle::DragonBreath),
    ("dripping_lava", Particle::DrippingLava),
    ("falling_lava", Particle::FallingLava),
    ("landing_lava", Particle::LandingLava),
    ("dripping_water", Particle::DrippingWater),
    ("falling_water", Particle::FallingWater),
    ("dust", Particle::Dust),
    ("dust_color_transition", Particle::DustColorTransition),
    ("effect", Particle::Effect),
    ("elder_guardian", Particle::ElderGuardian),
    ("enchanted_hit", Particle::EnchantedHit),
    ("enchant", Particle::Enchant),
    ("end_rod", Particle::EndRod),
    ("entity_effect", Particle::EntityEffect),
    ("explosion_emitter", Particle::ExplosionEmitter),
    ("explosion", Particle::Explosion),
    ("gust", Particle::Gust),
    ("small_gust", Particle::SmallGust),
    ("gust_emitter_large", Particle::GustEmitterLarge),
    ("gust_emitter_small", Particle::GustEmitterSmall),
    ("sonic_boom", Particle::SonicBoom),
    ("falling_dust", Particle::FallingDust),
    ("firework", Particle::Firework),
    ("fishing", Particle::Fishing),
    ("flame", Particle::Flame),
    ("infested", Particle::Infested),
    ("cherry_leaves", Particle::CherryLeaves),
    ("pale_oak_leaves", Particle::PaleOakLeaves),
    ("red_poplar_leaves", Particle::RedPoplarLeaves),
    ("orange_poplar_leaves", Particle::OrangePoplarLeaves),
    ("yellow_poplar_leaves", Particle::YellowPoplarLeaves),
    ("tinted_leaves", Particle::TintedLeaves),
    ("sculk_soul", Particle::SculkSoul),
    ("sculk_charge", Particle::SculkCharge),
    ("sculk_charge_pop", Particle::SculkChargePop),
    ("soul_fire_flame", Particle::SoulFireFlame),
    ("soul", Particle::Soul),
    ("flash", Particle::Flash),
    ("happy_villager", Particle::HappyVillager),
    ("composter", Particle::Composter),
    ("heart", Particle::Heart),
    ("instant_effect", Particle::InstantEffect),
    ("item", Particle::Item),
    ("vibration", Particle::Vibration),
    ("trail", Particle::Trail),
    ("pause_mob_growth", Particle::PauseMobGrowth),
    ("reset_mob_growth", Particle::ResetMobGrowth),
    ("item_slime", Particle::ItemSlime),
    ("item_cobweb", Particle::ItemCobweb),
    ("item_snowball", Particle::ItemSnowball),
    ("large_smoke", Particle::LargeSmoke),
    ("lava", Particle::Lava),
    ("mycelium", Particle::Mycelium),
    ("note", Particle::Note),
    ("poof", Particle::Poof),
    ("portal", Particle::Portal),
    ("rain", Particle::Rain),
    ("smoke", Particle::Smoke),
    ("white_smoke", Particle::WhiteSmoke),
    ("sneeze", Particle::Sneeze),
    ("spit", Particle::Spit),
    ("squid_ink", Particle::SquidInk),
    ("sweep_attack", Particle::SweepAttack),
    ("totem_of_undying", Particle::TotemOfUndying),
    ("underwater", Particle::Underwater),
    ("splash", Particle::Splash),
    ("witch", Particle::Witch),
    ("bubble_pop", Particle::BubblePop),
    ("current_down", Particle::CurrentDown),
    ("bubble_column_up", Particle::BubbleColumnUp),
    ("nautilus", Particle::Nautilus),
    ("dolphin", Particle::Dolphin),
    ("campfire_cosy_smoke", Particle::CampfireCosySmoke),
    ("campfire_signal_smoke", Particle::CampfireSignalSmoke),
    ("dripping_honey", Particle::DrippingHoney),
    ("falling_honey", Particle::FallingHoney),
    ("landing_honey", Particle::LandingHoney),
    ("falling_nectar", Particle::FallingNectar),
    ("falling_spore_blossom", Particle::FallingSporeBlossom),
    ("ash", Particle::Ash),
    ("crimson_spore", Particle::CrimsonSpore),
    ("warped_spore", Particle::WarpedSpore),
    ("spore_blossom_air", Particle::SporeBlossomAir),
    ("dripping_obsidian_tear", Particle::DrippingObsidianTear),
    ("falling_obsidian_tear", Particle::FallingObsidianTear),
    ("landing_obsidian_tear", Particle::LandingObsidianTear),
    ("reverse_portal", Particle::ReversePortal),
    ("white_ash", Particle::WhiteAsh),
    ("small_flame", Particle::SmallFlame),
    ("snowflake", Particle::Snowflake),
    ("dripping_dripstone_lava", Particle::DrippingDripstoneLava),
    ("falling_dripstone_lava", Particle::FallingDripstoneLava),
    ("dripping_dripstone_water", Particle::DrippingDripstoneWater),
    ("falling_dripstone_water", Particle::FallingDripstoneWater),
    ("glow_squid_ink", Particle::GlowSquidInk),
    ("glow", Particle::Glow),
    ("wax_on", Particle::WaxOn),
    ("wax_off", Particle::WaxOff),
    ("electric_spark", Particle::ElectricSpark),
    ("scrape", Particle::Scrape),
    ("shriek", Particle::Shriek),
    ("egg_crack", Particle::EggCrack),
    ("dust_plume", Particle::DustPlume),
    ("trial_spawner_detection", Particle::TrialSpawnerDetection),
    ("trial_spawner_detection_ominous", Particle::TrialSpawnerDetectionOminous),
    ("vault_connection", Particle::VaultConnection),
    ("dust_pillar", Particle::DustPillar),
    ("ominous_spawning", Particle::OminousSpawning),
    ("raid_omen", Particle::RaidOmen),
    ("trial_omen", Particle::TrialOmen),
    ("block_crumble", Particle::BlockCrumble),
    ("firefly", Particle::Firefly),
    ("sulfur_cube_goo", Particle::SulfurCubeGoo),
];

/// 按名称查找粒子（大小写不敏感，接受 kebab-case 与 `minecraft:` 前缀）。
#[must_use]
pub fn lookup(name: &str) -> Option<Particle> {
    let trimmed = name.trim().to_ascii_lowercase();
    let bare = trimmed.strip_prefix("minecraft:").unwrap_or(&trimmed);
    let norm = bare.replace('-', "_");
    PARTICLES
        .iter()
        .find(|(n, _)| *n == norm)
        .map(|(_, p)| *p)
}

/// 该粒子是否可以无附加数据地渲染。
///
/// `block` / `item` 需要内嵌方块状态或物品栈，WIT 当前只暴露枚举本身，
/// 发出去客户端会因缺少数据而报错或不可见，因此直接拒绝。
#[must_use]
pub fn is_renderable(p: Particle) -> bool {
    !matches!(p, Particle::Block | Particle::Item)
}

/// 返回全部粒子的规范名称。
#[must_use]
pub fn names() -> Vec<&'static str> {
    PARTICLES.iter().map(|(n, _)| *n).collect()
}
