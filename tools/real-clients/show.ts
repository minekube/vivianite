/** Everything that a server can show to a player, as commands for its console */

/** What the game says about itself, `--reports` of its data generator */
export interface Reports {
  readonly registries: Readonly<Record<string, { readonly entries: Readonly<Record<string, unknown>> }>>;
  readonly blocks: Readonly<Record<string, { readonly states: readonly { readonly properties?: Readonly<Record<string, string>> }[] }>>;
}

export interface Group {
  readonly name: string;
  /** Batches, as the server only tells what is left of its changes at the end of a tick */
  readonly batches: readonly (readonly string[])[];
}

const chunked = <T>(all: readonly T[], size: number) => Array.from({ length: Math.ceil(all.length / size) }, (_, it) => all.slice(it * size, (it + 1) * size));

const PLACE = "0 100 0";
const at = (index: number, width: number, height: number) => `${(index % width) - width / 2} ${height} ${Math.floor(index / width) - width / 2}`;

/** Commands that differ between versions stand here in all their forms. A server refuses those that it doesn't know. */
export const PREPARE = [
  "gamerule doImmediateRespawn true", "gamerule immediate_respawn true", "gamerule doDaylightCycle false", "gamerule advance_time false",
  "gamerule doMobSpawning false", "gamerule spawn_mobs false", "gamerule sendCommandFeedback false", "gamerule send_command_feedback false",
  "gamerule commandBlockOutput false", "gamerule command_block_output false", "gamerule logAdminCommands false", "gamerule log_admin_commands false",
  "gamerule randomTickSpeed 0", "gamerule random_tick_speed 0", "gamerule doTileDrops false", "gamerule block_drops false",
  "gamerule mobGriefing false", "gamerule mob_griefing false", "gamerule tntExplodes false", "gamerule tnt_explodes false",
  "difficulty easy", "time set 6000", "weather clear", "kill @e[type=!player]", "fill -20 99 -20 20 99 20 stone", "fill -20 100 -20 20 110 20 air",
  "gamemode creative @a", "gamemode 1 @a", `tp @a ${PLACE}`,
];

const PARTICLES = [
  "dust{color:[1.0,0.5,0.2],scale:1.0}", "dust_color_transition{from_color:[1.0,0.0,0.0],to_color:[0.0,1.0,0.0],scale:1.0}", "block{block_state:\"minecraft:stone\"}",
  "falling_dust{block_state:\"minecraft:sand\"}", "block_marker{block_state:\"minecraft:barrier\"}", "dust_pillar{block_state:\"minecraft:stone\"}",
  "block_crumble{block_state:\"minecraft:stone\"}", "item{item:\"minecraft:diamond\"}", "entity_effect{color:[1.0,0.0,0.0,1.0]}", "effect{color:-65536,power:1.0}",
  "instant_effect{color:-65536,power:1.0}", "flash{color:-65536}", "tinted_leaves{color:-65536}", "sculk_charge{roll:0.5}", "shriek{delay:1}",
  "vibration{destination:{type:\"minecraft:block\",pos:[0,105,0]},arrival_in_ticks:20}", "trail{target:[0.0,105.0,0.0],color:255,duration:20}", "dragon_breath{power:1.0}",
  "dust 1.0 0.5 0.2 1.0", "dust_color_transition 1 0 0 1 0 1 0", "block stone", "falling_dust sand", "block_marker barrier", "item diamond", "sculk_charge 0.5", "shriek 1",
  "vibration 0 105 0 20",
];

const TEXTS = [
  `{"text":"plain"}`, `["",{"text":"a","color":"red"},{"text":"b","bold":true,"italic":true,"underlined":true,"strikethrough":true,"obfuscated":true}]`,
  `{"translate":"chat.type.text","with":["x",{"text":"y","color":"#12ab9f"}]}`, `{"selector":"@p"}`, `{"text":"font","font":"minecraft:alt"}`,
  `{"score":{"name":"@p","objective":"a"}}`, `{"text":"shadow","shadow_color":-65536}`, `{"object":"player","player":"Offline"}`, `{"sprite":"block/stone"}`,
  `{"text":"click","click_event":{"action":"run_command","command":"/help"},"hover_event":{"action":"show_text","value":"hover"},"insertion":"ins"}`,
  `{"text":"click","click_event":{"action":"open_url","url":"https://example.com"},"hover_event":{"action":"show_item","id":"minecraft:diamond_sword","count":1,"components":{"minecraft:damage":5,"minecraft:enchantments":{"minecraft:sharpness":2}}}}`,
  `{"text":"click","click_event":{"action":"copy_to_clipboard","value":"x"},"hover_event":{"action":"show_entity","id":"minecraft:pig","uuid":[I;1,2,3,4],"name":"Pig"}}`,
  `{"text":"click","clickEvent":{"action":"run_command","value":"/help"},"hoverEvent":{"action":"show_text","contents":"hover"},"insertion":"ins"}`,
  `{"text":"item","hoverEvent":{"action":"show_item","contents":{"id":"minecraft:diamond_sword","count":1,"tag":"{Damage:5}"}}}`,
  `{"text":"item","hoverEvent":{"action":"show_item","value":"{id:\\"minecraft:stone\\",Count:1b}"}}`,
];

const ITEMS = [
  `diamond_sword[enchantments={sharpness:5,unbreaking:3},damage=7,custom_name="Named",lore=["a",{text:"b",color:"red"}],unbreakable={}]`,
  `potion[potion_contents={potion:"strong_healing",custom_color:255,custom_effects:[{id:"speed",amplifier:1,duration:100}]}]`,
  `written_book[written_book_content={title:"t",author:"a",pages:["one",{text:"two",bold:true}]}]`, `writable_book[writable_book_content={pages:["one","two"]}]`,
  `firework_rocket[fireworks={flight_duration:1,explosions:[{shape:"star",colors:[I;255],fade_colors:[I;65280],has_trail:true,has_twinkle:true}]}]`,
  `player_head[profile="Offline"]`, `leather_chestplate[dyed_color=255,trim={material:"gold",pattern:"coast"}]`, `iron_chestplate[attribute_modifiers=[{type:"armor",id:"a:b",amount:3,operation:"add_value",slot:"chest"}]]`,
  `white_banner[banner_patterns=[{pattern:"creeper",color:"red"}]]`, `shield[base_color="blue"]`, `bundle[bundle_contents=[{id:"stone",count:3}]]`, `shulker_box[container=[{slot:0,item:{id:"stone",count:3}}]]`,
  `crossbow[charged_projectiles=[{id:"arrow"}]]`, `compass[lodestone_tracker={target:{dimension:"overworld",pos:[I;1,2,3]},tracked:false}]`, `stone[can_place_on={blocks:"dirt"},can_break={blocks:"stone"}]`,
  `apple[food={nutrition:5,saturation:2,can_always_eat:true},consumable={consume_seconds:1}]`, `stone[custom_data={a:{b:[1,2]}},max_stack_size=16,rarity="epic",item_model="diamond",tooltip_style="a:b"]`,
  `goat_horn[instrument="ponder_goat_horn"]`, `axolotl_bucket[axolotl/variant="blue",bucket_entity_data={Age:1}]`, `decorated_pot[pot_decorations=["brick","angler_pottery_sherd"]]`, `suspicious_stew[suspicious_stew_effects=[{id:"speed",duration:5}]]`,
  `diamond_sword{Enchantments:[{id:"minecraft:sharpness",lvl:5s}],Damage:7,display:{Name:'{"text":"Named"}',Lore:['"a"']},Unbreakable:1b}`, `potion{Potion:"minecraft:strong_healing"}`, `written_book{title:"t",author:"a",pages:['"one"']}`,
  `player_head{SkullOwner:"Offline"}`, `leather_chestplate{display:{color:255}}`, `shulker_box{BlockEntityTag:{Items:[{Slot:0b,id:"minecraft:stone",Count:3b}]}}`, `stone{CanPlaceOn:["minecraft:dirt"],AttributeModifiers:[{AttributeName:"generic.armor",Name:"a",Amount:3,Operation:0,UUID:[I;1,2,3,4]}]}`,
];

const world: Group = {
  name: "world", batches: [
    ["time set night", "weather thunder", "weather rain", "xp add @a 100 points", "experience add @a 5 levels", "xp 5 @a", "worldborder set 100 5", "worldborder center 1 1", "worldborder warning distance 10", "worldborder warning time 5", "worldborder set 50000"],
    ["effect give @a speed 100 3", "effect give @a levitation 1 1", "effect clear @a", "effect @a 1 100 3", "effect @a clear", "attribute @p max_health base set 40", "attribute @p generic.max_health base set 40", "damage @p 3 generic", "enchant @p sharpness 1"],
    ["gamemode survival @a", "gamemode 0 @a", "gamemode adventure @a", "gamemode 2 @a", "gamemode spectator @a", "gamemode 3 @a"], ["gamemode creative @a", "gamemode 1 @a"],
    ["title @a times 5 10 5", `title @a title "a"`, `title @a subtitle {"text":"b"}`, `title @a actionbar "c"`, "title @a clear", "title @a reset", "tick rate 40", "tick freeze"], ["tick rate 20", "tick unfreeze"],
    ["bossbar add a:b \"boss\"", "bossbar set a:b players @a", "bossbar set a:b value 50", "bossbar set a:b color red", "bossbar set a:b style notched_10", "bossbar set a:b name \"new\"", "bossbar remove a:b"],
    ["scoreboard objectives add a dummy", "scoreboard objectives add h health", "scoreboard objectives setdisplay sidebar a", "scoreboard objectives setdisplay below_name h", "scoreboard objectives setdisplay belowName h", "scoreboard objectives setdisplay list h",
      "scoreboard players set one a 5", "scoreboard players set two a 7", "scoreboard players display numberformat one a styled {\"color\":\"red\"}", "scoreboard players display name two a \"shown\"", "scoreboard objectives modify a displayname \"other\"", "scoreboard players reset one"],
    ["team add t", "scoreboard teams add t", "team modify t color red", "team modify t prefix \"p\"", "team modify t suffix {\"text\":\"s\"}", "team modify t nametagVisibility never", "team modify t collisionRule never", "team join t @a", "scoreboard teams join t @a", "team leave @a", "team remove t", "scoreboard teams remove t"],
    ["recipe give @a *", "advancement grant @a everything", "achievement give * @a"], ["recipe take @a *", "advancement revoke @a everything"],
    ["tp @a 1000 100 1000"], [`tp @a ${PLACE}`], ["execute in the_nether run tp @p 0 120 0", "execute in minecraft:the_nether run tp @p 0 120 0"], ["execute in the_end run tp @p 0 120 0"], [`execute in overworld run tp @p ${PLACE}`],
    ["kill @a"], [`tp @a ${PLACE}`, "gamemode creative @a", "gamemode 1 @a"], ["spawnpoint @a 0 100 0", "setworldspawn 0 100 0", "difficulty hard", "difficulty peaceful", "clear @a", "stopsound @a", "stopsound @a master"],
    ["dialog show @a {type:\"notice\",title:\"a\",body:{type:\"plain_message\",contents:\"b\"}}", "dialog show @a {type:\"multi_action\",title:\"a\",inputs:[{type:\"text\",key:\"k\",label:\"l\"},{type:\"boolean\",key:\"b\",label:\"l\"},{type:\"number_range\",key:\"n\",label:\"l\",start:1,end:5}],actions:[{label:\"x\",action:{type:\"run_command\",command:\"help\"}}]}"], ["dialog clear @a"],
    ["waypoint list", "loot give @p loot chests/simple_dungeon", "place feature oak 5 100 5", "locate structure village_plains"], ["fill -20 100 -20 20 115 20 air"],
  ],
};

export const groups = (reports: Reports | undefined): readonly Group[] => {
  const names = (registry: string) => Object.keys(reports?.registries[`minecraft:${registry}`]?.entries ?? {});
  const numbers = (count: number) => Array.from({ length: count }, (_, it) => String(it + 1));
  const blocks = reports === undefined
    ? numbers(255).flatMap((id) => [0, 1, 2, 5].map((data) => `${id} ${data}`))
    : Object.entries(reports.blocks).flatMap(([name, { states }]) => states.map(({ properties }) => `${name}[${Object.entries(properties ?? {}).map((it) => it.join("=")).join(",")}]`));
  const items = reports === undefined ? [...numbers(453), ...numbers(12).map((it) => String(2255 + Number(it)))] : names("item");
  const entities = reports === undefined ? OLD_ENTITIES : names("entity_type").filter((it) => !it.endsWith(":player"));
  const given = (item: string) => [`give @a ${item}`];
  return [
    world,
    // Next to them, as some of them are portals
    { name: "blocks", batches: [["tp @a 0 100 15"], ...chunked(blocks.map((it, index) => `setblock ${at(index % 400, 20, 100 + (Math.floor(index / 400) % 4) * 2)} ${it}`), 400), ["fill -20 100 -20 20 115 20 air"]] },
    // All recipes first, or each new item has them sent again, which is too much for clients that get them all at once
    { name: "items", batches: [["recipe give @a *"], ...chunked(items.flatMap(given), 36).flatMap((it) => [it, ["clear @a"]])] },
    { name: "items with something", batches: [...chunked(ITEMS.flatMap(given), 18).flatMap((it) => [it, ["clear @a"]]), ["item replace entity @p armor.head with diamond_helmet", "item replace entity @p weapon.offhand with shield", "replaceitem entity @p armor.head diamond_helmet"]] },
    { name: "entities", batches: [...chunked(entities, 20).flatMap((some) => [
      some.flatMap((it, index) => [`summon ${it} ${at(index, 5, 101)} {NoAI:1b,NoGravity:1b,CustomName:"\\"n\\"",CustomNameVisible:1b,Glowing:1b}`, `summon ${it} ${at(index, 5, 103)}`]),
      ["effect give @e[type=!player] invisibility 1 1", "tp @e[type=!player] ~ ~1 ~", "execute as @e[type=!player] at @s run tp @s ~1 ~ ~ 30 40", "damage @e[limit=1,type=!player] 1"], ["kill @e[type=!player]"],
    ]), ["fill -20 100 -20 20 115 20 air"]] },
    { name: "riding", batches: [["summon pig 2 100 2", "summon boat 4 100 2", "summon oak_boat 4 100 2", "summon zombie 6 100 2 {equipment:{head:{id:\"diamond_helmet\"},mainhand:{id:\"bow\"}},HandItems:[{id:\"bow\",Count:1b},{}]}", "summon armor_stand 3 100 5 {Pose:{Head:[1f,2f,3f]},ShowArms:1b}"], ["ride @p mount @e[type=pig,limit=1]"], ["ride @p dismount", "spectate @e[type=pig,limit=1] @p"], ["kill @e[type=!player]"]] },
    { name: "particles", batches: chunked([...names("particle_type"), ...PARTICLES], 40).map((some) => some.map((it) => `particle ${it} 0 101 3 0.1 0.1 0.1 0.01 2`)) },
    { name: "sounds", batches: [...chunked(names("sound_event"), 200).map((some) => some.map((it) => `playsound ${it} master @a 0 100 0 1 1`)), ["playsound a:custom master @a", "playsound random.click @a"]] },
    { name: "texts", batches: [TEXTS.flatMap((it) => [`tellraw @a ${it}`, `title @a actionbar ${it}`]), ["say hello", "me waves", "msg @a psst", "tellraw @a \"\""]] },
    { name: "block entities", batches: [[
      `setblock 1 100 1 oak_sign{front_text:{messages:["a","b",{text:"c",color:"red"},"d"],has_glowing_text:1b,color:"red"}}`, `setblock 1 100 1 oak_sign{Text1:'"a"',Text2:'{"text":"b"}'}`, `setblock 2 100 1 chest{Items:[{Slot:0b,id:"stone",count:3}],CustomName:"x"}`,
      `setblock 3 100 1 spawner{SpawnData:{entity:{id:"minecraft:pig"}}}`, `setblock 4 100 1 player_head{profile:"Offline"}`, `setblock 5 100 1 white_banner{patterns:[{pattern:"creeper",color:"red"}]}`, `setblock 6 100 1 beacon`, `setblock 7 100 1 command_block{Command:"help"}`,
      `setblock 1 100 3 campfire{Items:[{Slot:0b,id:"beef",count:1}]}`, `setblock 2 100 3 decorated_pot{sherds:["brick","angler_pottery_sherd","brick","brick"]}`, `setblock 3 100 3 trial_spawner`, `setblock 4 100 3 vault`, `setblock 5 100 3 conduit`, `setblock 6 100 3 end_gateway`, `setblock 7 100 3 structure_block`, `setblock 8 100 3 jigsaw`,
      `setblock 9 100 3 bell`, `setblock 10 100 3 lectern[has_book=true]{Book:{id:"writable_book",count:1}}`, `setblock 11 100 3 test_block`, `setblock 12 100 3 shulker_box`, `setblock 13 100 3 moving_piston`, `setblock 14 100 3 white_bed`,
    ], ["tp @a 200 100 200"], [`tp @a ${PLACE}`], ["fill -20 100 -20 20 115 20 air"]] },
  ];
};

/** Before 1.11 and after it. A server refuses the names of the others. */
const OLD_ENTITIES = [
  "Item", "XPOrb", "ArmorStand", "Arrow", "Snowball", "Fireball", "SmallFireball", "ThrownEnderpearl", "EyeOfEnderSignal", "ThrownPotion", "ThrownExpBottle", "ItemFrame", "WitherSkull", "PrimedTnt", "FallingSand",
  "FireworksRocketEntity", "Boat", "MinecartRideable", "MinecartChest", "MinecartFurnace", "MinecartTNT", "MinecartHopper", "MinecartSpawner", "MinecartCommandBlock", "Creeper", "Skeleton", "Spider", "Giant", "Zombie", "Slime", "Ghast",
  "PigZombie", "Enderman", "CaveSpider", "Silverfish", "Blaze", "LavaSlime", "EnderDragon", "WitherBoss", "Bat", "Witch", "Endermite", "Guardian", "Pig", "Sheep", "Cow", "Chicken", "Squid", "Wolf", "MushroomCow", "SnowMan", "Ozelot",
  "VillagerGolem", "EntityHorse", "Rabbit", "Villager", "EnderCrystal", "Shulker", "ShulkerBullet", "SpectralArrow", "TippedArrow", "DragonFireball", "AreaEffectCloud", "PolarBear",
  "item", "xp_orb", "armor_stand", "arrow", "snowball", "fireball", "small_fireball", "ender_pearl", "potion", "xp_bottle", "item_frame", "wither_skull", "tnt", "falling_block", "fireworks_rocket", "boat", "minecart", "chest_minecart",
  "elder_guardian", "wither_skeleton", "stray", "husk", "zombie_villager", "skeleton_horse", "zombie_horse", "donkey", "mule", "evocation_illager", "vex", "vindication_illager", "illusion_illager", "creeper", "skeleton", "spider", "giant", "zombie",
  "slime", "ghast", "zombie_pigman", "enderman", "cave_spider", "silverfish", "blaze", "magma_cube", "ender_dragon", "wither", "bat", "witch", "endermite", "guardian", "shulker", "pig", "sheep", "cow", "chicken", "squid", "wolf", "mooshroom",
  "snowman", "ocelot", "villager_golem", "horse", "rabbit", "polar_bear", "llama", "llama_spit", "parrot", "villager", "ender_crystal", "evocation_fangs", "shulker_bullet", "spectral_arrow", "area_effect_cloud", "dragon_fireball", "leash_knot", "painting",
];
