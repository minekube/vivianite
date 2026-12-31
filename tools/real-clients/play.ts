/** What a player does, as keys and clicks of the real client, and how the server shows that it understood them */

export interface Step {
  readonly name: string;
  /** Commands for the server before it. They stand here in all their forms. */
  readonly before: readonly string[];
  /** For the console of HMC-Specifics in the client, or milliseconds to wait */
  readonly does: readonly (string | number)[];
  /** What the server is asked afterwards, and what one of its lines has to say then */
  readonly asks: readonly string[];
  readonly expects: RegExp;
  /** What none may say */
  readonly never?: RegExp;
}

/** Of a window with 800 to 600 points and no scale */
const [WIDTH, HEIGHT] = [800, 600];

/** A click into the middle of a slot. The place is what the screen of the game says, from its own corner. */
const click = (screen: readonly [number, number], x: number, y: number, button = 0) =>
  `click p ${Math.floor((WIDTH - screen[0]) / 2) + x + 8} ${Math.floor((HEIGHT - screen[1]) / 2) + y + 8} ${button}`;
/** Before 1.13 the keys have only numbers */
const NUMBERS: Readonly<Record<string, number>> = { "1": 2, "3": 4, q: 16, w: 17, e: 18, "left.control": 29, s: 31, f: 33, j: 36, k: 37, "left.shift": 42, space: 57 };
const INVENTORY = [176, 166] as const, CHEST = [176, 168] as const, CREATIVE = [195, 136] as const;

const numbered = (it: string | number) => (typeof it === "number" ? it : it === "key escape" ? "close" : it.replace(/^key (\S+)/, (_, name: string) => `key ${NUMBERS[name]} -id`));

export const steps = (client: number, server: number): readonly Step[] => {
  const isOld = server < 13;
  /** In front of the player, who stands at 0.5 100 0.5 */
  const FRONT = "0 100 2", FLOOR = "0 100 1";
  const stand = (pitch: number) => `tp @a 0.5 100 0.5 0 ${pitch}`;
  const isBlock = (place: string, block: string) => (isOld ? `testforblock ${place} ${block}` : `execute if block ${place} ${block}`);
  const has = (item: string) => (isOld ? `clear @a ${item} -1 0` : `clear @a ${item} 0`);
  const isThere = (entity: string) => (isOld ? `testfor @e[type=${server < 11 ? entity[0]!.toUpperCase() + entity.slice(1) : entity}]` : `execute if entity @e[type=${entity}]`);
  const YES = /^(Test passed|Successfully found the block|Found \S+$)/, NO = /^(Test failed|The block at .* is |The entity UUID|Entity .* cannot be found|.*cannot be found|No entity was found)/;
  const HAS = /(Found [1-9]\d* matching|has [1-9]\d* items? that match)/, HASNT = /^(No items were found|Could not clear|Cannot clear)/;
  const CLEAN = ["gamemode survival @a", "gamemode 0 @a", "clear @a", `kill @e[type=!${server < 11 ? "Player" : "player"}]`, "fill -5 100 -5 5 105 5 air", "effect clear @a", "effect @a clear"];
  /** How the server calls it */
  const sign = server < 14 ? "sign" : "oak_sign", boat = server < 13 ? "boat" : "oak_boat";
  return [
    { name: "talks", before: [], does: ["msg hello from here"], asks: [], expects: /<Offline> hello from here/ },
    { name: "says a command", before: [], does: ["/ me dances", "/me dances"], asks: [], expects: /\* Offline dances/ },
    { name: "walks", before: [stand(0)], does: ["key w --duration 800", 1200], asks: [isOld ? "tp @a ~ ~ ~" : "data get entity Offline Pos"], expects: isOld ? /to \S+ \S+ ([2-9]|1\d)/ : /, ([2-9]|1\d)\.\d+d\]/ },
    { name: "jumps, sneaks and runs", before: [stand(0)], does: ["key space", 700, "key left.shift --duration 400", 600, "key left.control --duration 500", "key s --duration 500", 900], asks: ["list"], expects: /Offline/ },
    { name: "digs a block", before: [`setblock ${FRONT} dirt`, stand(30)], does: ["key k --duration 1600", 2000], asks: [isBlock(FRONT, "dirt")], expects: NO },
    { name: "digs, but lets go", before: [`setblock ${FRONT} stone`, stand(30)], does: ["key k --duration 300", 800], asks: [isBlock(FRONT, "stone")], expects: YES },
    { name: "places a block", before: ["give @a stone 1", stand(60)], does: ["key j", 500], asks: [isBlock(FLOOR, "stone")], expects: YES },
    { name: "takes something out of a chest", before: [`setblock ${FRONT} chest`, `item replace block ${FRONT} container.0 with diamond`, `replaceitem block ${FRONT} container.0 diamond`, `replaceitem block ${FRONT} slot.container.0 diamond`, stand(30)],
      does: ["key j", 1000, click(CHEST, 8, 18), 400, click(CHEST, 8, 85), 400, "key escape", 400], asks: [has("diamond")], expects: HAS },
    { name: "splits a stack in the inventory", before: ["give @a stone 10", stand(0)], does: ["key e", 700, click(INVENTORY, 8, 142, 1), 400, click(INVENTORY, 8, 84), 400, "key escape", 400], asks: [has("stone")], expects: /10 matching|has 10 items/ },
    { name: "makes planks", before: [`give @a ${server < 13 ? "log" : "oak_log"} 1`, stand(0)],
      does: ["key e", 700, click(INVENTORY, 8, 142), 400, client < 9 ? click(INVENTORY, 88, 26) : click(INVENTORY, 98, 18), 600, client < 9 ? click(INVENTORY, 144, 36) : click(INVENTORY, 154, 28), 400, click(INVENTORY, 8, 84), 400, "key escape", 400],
      asks: [has(server < 13 ? "planks" : "oak_planks")], expects: HAS },
    { name: "takes a block of the creative mode", before: ["gamemode creative @a", "gamemode 1 @a", stand(0)], does: ["key e", 900, click(CREATIVE, 9, 18), 400, click(CREATIVE, 9, 112), 400, "key escape", 500], asks: [isOld ? "clear @a" : "clear @a * 0", "clear @a"], expects: /(Found|Removed|Cleared) [1-9]|has [1-9]|Cleared the inventory of Offline, removing [1-9]/ },
    { name: "throws an item away", before: ["give @a diamond 1", stand(0)], does: ["key q", 600], asks: [has("diamond")], expects: HASNT },
    { name: "takes another hand", before: ["give @a diamond 1", stand(0)], does: ["key 3", 300, "key 1", 300, ...(client < 9 ? [] : ["key f", 300, "key f", 300])], asks: [has("diamond")], expects: HAS },
    { name: "hits a chicken", before: ["give @a diamond_sword 1", "summon chicken 0.5 100 2.5 {NoAI:1b}", "summon Chicken 0.5 100 2.5 {NoAI:1b}", stand(36)], does: [1000, "key k", 1500], asks: [isThere("chicken"), "list"], expects: /Offline/, never: /^(Test passed|Found Chicken|Found chicken)/ },
    { name: "eats", before: ["give @a golden_apple 1", stand(-30)], does: [300, "key j --duration 2200", 2600], asks: [has("golden_apple")], expects: HASNT },
    { name: "shoots with a bow", before: ["give @a bow 1", "give @a arrow 1", stand(-10)], does: [300, "key j --duration 1200", 1600], asks: [has("arrow")], expects: HASNT },
    { name: "writes on a sign", before: [`give @a ${sign} 1`, stand(60)], does: ["key j", 900, "key escape", 500], asks: [isBlock(FLOOR, server < 13 ? "standing_sign" : sign)], expects: YES },
    { name: "rides a boat", before: [server < 13 ? "summon boat 0.5 100 2.2" : "summon oak_boat 0.5 100 2.2", "summon Boat 0.5 100 2.2", "summon boat 0.5 100 2.2", stand(40)], does: [600, "key j", 600, "key w --duration 600", 900, "key left.shift --duration 300", 700],
      asks: ["list"], expects: /Offline/ },
    { name: "dies and comes back", before: ["kill @a"], does: [1200, "respawn", 1500, "key w --duration 300", 600], asks: ["list"], expects: /Offline/ },
  ].map((it) => ({ ...it, before: [...CLEAN, ...it.before], does: client < 13 ? it.does.map(numbered) : it.does }));
};
