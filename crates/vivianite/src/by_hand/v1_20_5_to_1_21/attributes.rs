//! Modifiers of attributes had a UUID and a name, and have an id now
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_20_5to1_21/data/AttributeModifierMappings1_21.java

use crate::Error;
use crate::key::strip_minecraft_namespace;

/// Some have two UUIDs. The last one counts for an id.
const IDS: [(u128, &str); 40] = [
    (0xC1C727718B8EBA4A_ACE081A93C8928B2, "armor.body"),
    (0x7107DE5E7CE84030_940E514C1F160890, "effect.slowness"),
    (0x60B1B7DBFFFD4AD0_817CD6C6A93D8A45, "enchantment.aqua_affinity"),
    (0x49455A497EC545BA_B8863B90B23A1718, "attacking"),
    (0x020E0DFB87AE4653_9556831010E291A0, "attacking"),
    (0x55FCED67E92A486E_9800B47F202C4386, "effect.minining_fatigue"),
    (0xB9716DBD50DF4080_850E70347D24E687, "enchantment.soul_speed"),
    (0x92437D00C3A74F2E_8F6C1F21585D5DD0, "enchantment.swift_sneak"),
    (0x5CD17E52A79A43D3_A52990FDE04B181E, "drinking"),
    (0x736565D2E1A7403D_A3F81AEB3E302542, "creative_mode_block_range"),
    (0x3CEB37C0DB6246B5_BD02785457B01D96, "enchantment.efficiency"),
    (0x5D6F0BA2118646AC_B896C61C5CEE99CC, "effect.health_boost"),
    (0x7E0292F2943448D5_A29F9583AF7DF27F, "covered"),
    (0xEAE29CF0701E4ED6_883A96F798F3DAB5, "effect.absorption"),
    (0x98491EF697B14584_AE8271A8CC85CF73, "creative_mode_entity_range"),
    (0xCC5AF1422BD24215_B6362605AED11727, "effect.unluck"),
    (0xD8499B040E664726_AB2964469D734E0D, "armor.leggings"),
    (0x5D3D087BDEBE4037_B53ED84F3FF51F17, "enchantment.sweeping_edge"),
    (0x91AEAA56376B4498_935B2F7F68070635, "effect.speed"),
    (0x87F46A96686F4796_B03522E16EE9E038, "enchantment.soul_speed"),
    (0x07A65791F64D4E79_86C7F83932F007EC, "enchantment.respiration"),
    (0x9E36292401DE4DDD_A2B2D0F7A405A174, "suffocating"),
    (0x662A6B8DDA3E4C1C_881396EA6097278D, "sprinting"),
    (0x9F3D476DC1184544_836564846904B48E, "armor.chestplate"),
    (0xB572ECD2AC0C4071_ABDE9594AF072A37, "enchantment.fire_protection"),
    (0x648D70646A604F59_8ABEC2C23A6DD7A9, "effect.strength"),
    (0xFA233E1C41804865_B01BBCCE9785ACA3, "base_attack_speed"),
    (0xC0105BF3AEF846B0_9EBC92943757CCBE, "effect.jump_boost"),
    (0x03C3C89D70374B42_869FB146BCB64D2E, "effect.luck"),
    (0x1EAF83FF72074596_B37AD7A07B3EC4CE, "powder_snow"),
    (0x845DB27CC624495F_8C9F6020A9A58B6B, "armor.boots"),
    (0xAF8B6E3F33284C0A_AA365BA2BB9DBEF3, "effect.haste"),
    (0x2AD3F246FEE14E67_B88669FD380BB150, "armor.helmet"),
    (0xB9766B5995664402_BC1F2EE2A276D836, "baby"),
    (0x22653B89116E49DC_9B6B9971489B5BE5, "effect.weakness"),
    (0x40A9968F5C664E2F_B7F42EC2F4B3E450, "enchantment.blast_protection"),
    (0x6555BE7463B341F1_A24577833B3C2562, "evil"),
    (0x766BFA6411F311EA_8D71362B9E155667, "baby"),
    (0x11DC269A447646C0_AFF39E17D7EB6801, "enchantment.depth_strider"),
    (0xCB3F55D3645C4F38_A4979C13A33DB5CF, "base_attack_damage"),
];

const NAMES: [(&str, &str); 5] = [
    ("Random spawn bonus", "random_spawn_bonus"),
    ("Random zombie-spawn bonus", "zombie_random_spawn_bonus"),
    ("Leader zombie bonus", "leader_zombie_bonus"),
    ("Zombie reinforcement callee charge", "reinforcement_callee_charge"),
    ("Zombie reinforcement caller charge", "reinforcement_caller_charge"),
];

// Instead of: AttributeModifierMappings1_21.uuidToId/1 #dd8469dc
pub(crate) fn uuid_to_id(uuid: u128) -> Result<Option<&'static str>, Error> {
    Ok(IDS.iter().find(|it| it.0 == uuid).map(|it| it.1))
}

// Instead of: AttributeModifierMappings1_21.idToUuid/1 #4da0fcf9
pub(crate) fn id_to_uuid(id: &str) -> Result<Option<u128>, Error> {
    let id = strip_minecraft_namespace(id);
    Ok(IDS.iter().rfind(|it| it.1 == id).map(|it| it.0))
}

// Instead of: AttributeModifierMappings1_21.nameToId/1 #2f9dde65
pub(crate) fn name_to_id(name: &str) -> Result<Option<&'static str>, Error> {
    Ok(NAMES.iter().find(|it| it.0 == name).map(|it| it.1))
}

// Instead of: AttributeModifierMappings1_21.idToName/1 #a54d8e85
pub(crate) fn id_to_name(id: &str) -> Result<Option<&'static str>, Error> {
    let id = strip_minecraft_namespace(id);
    Ok(NAMES.iter().find(|it| it.1 == id).map(|it| it.0))
}
