# Decisions

Newest last. A decision that changes gets a new entry, the old one stays.

1. **Pins are releases that ship together** (26 Dec 2026): ViaProxy 3.5.1 with ViaVersion 5.13.2, ViaBackwards 5.13.2, ViaRewind 4.2.1, ViaNBT 5.4.2.
   Not the newest commits, as only these are in a jar with a fixed hash, and the oracle needs the same classes as the source. `Mappings` is at the
   last commit before that release. It is for looking things up: what we read are the files that ViaVersion ships.
2. **Only the client's side** (`isClientSide()`), as ViaProxy uses it to its server. The other branch belongs to platforms inside a server.
3. **Values travel through the chain, not bytes.** Reading and writing at each step would be simpler, but a packet is read 11 times on average between
   1.8 and 26.4.1. And Java hands values on, so writing in between could change them where a type doesn't read exactly what it writes.
4. **Steps are visited by a folded table for the version pair.** The plain way stays, and the tests compare both.
5. **State once per connection**, see plan.md.
6. **One crate for all steps**, see plan.md.
7. **Not ported yet is an error.** A step that has no code for a packet says so and never passes it on.
8. **ViaLegacy is not in the plan**, nor ViaBedrock and ViaAprilFools. vialite packs them, but its docs only promise "older backends".
9. **The configuration has the defaults of upstream.** ViaProxy changes 14 of them; they are a second preset, as that is what users of vialite have.
10. **Handlers are registered by functions, once per process.** A table of constants would save about 6 KB per step, but the shared registrations of Java
    give closures with parameters, and a step appends to and replaces them. The same functions in the same order can be compared with Java, a
    test does that for every step.
11. **The caller chooses the route.** In Java the handshake chooses it. The owner of the sockets has to read the handshake anyway to know the version, and
    then blocked versions and unknown ones are its decision as well.
12. **What a server nests has a limit of 512.** Java has none there and trusts its stack. Vanilla refuses NBT at the same depth.
13. **An error ends a connection.** Java leaves the choice to the platform, but the steps may have different ideas of the connection afterwards.
14. **The oracle loads the steps of Via with one thread.** With several, 1.21 to 1.20.5 sometimes fails to load: nothing makes it wait for the entity types
    that another step sets up. Via goes on without that step then. It is a race in the original (5.13.2), not in our use of it.
15. **All mappings are one file of tables, read where it lies.** `tools/data` makes it from the pinned upstreams: runs, pairs or plain numbers,
    whichever is smallest. Nothing is unpacked at runtime.
16. **The components of an item keep their order.** Java has them in a hash map from fastutil, so there the order depends on ids, on the size of the map and on
    what was removed. The client doesn't care about the order. For the comparison the oracle runs Java with maps that keep the order too
    (`tools/java-oracle/Patches.java`), and that is the only thing about Java that it changes.
17. **Values of components are described, not programmed.** Java has a class with three methods for each: read, write, and write for the hash. Here one
    description (`Shape`) does all of it, and what a step changes stands in it as well. The value stays bytes until somebody asks for it.
18. **Where Java hashes a `HashMap`, its order is rebuilt**, as the hash that the client gets depends on it (`item/hash_map.rs`).
19. **A step says what is particular about it in one trait** (`Rewriters`), with the usual behaviour as the default. Java has a class with overridden methods
    for each kind of rewriter. Handlers that many steps share take the trait, so a step that changes nothing of its own is a few lines.
20. **Entities stand once per connection**, with two bytes per step for the type. Java has a map per step, up to 53 of them. There are at most 65,536
    entities, more is an error. The names in the registries are shared between steps too, as long as they are the same.
21. **What Java asks its platform for comes from the caller or goes to it.** Compression and encryption that 26.4 can switch on during the login are
    outputs (`ReadFromServer`, `WriteToServer`) in the order in which they take effect. Random numbers are a function that the caller gives.
22. **The oracle invents texts, items and registries that mean something**, next to those that are random. Random bytes nearly never have the names that
    a handler looks for. How often a session got to a handler with a packet that Java accepted is what counts, and the oracle says which packets never did.
23. **The oracle has a client that answers.** It puts items somewhere else and clicks on them with their hashes, as Via only gives an item back
    correctly if it knows what it has changed. Packets with many kinds of things in them come more often than others.
24. **A comparison counts when it notices mistakes.** Before a part is done we break its code on purpose in a few places and look if the sessions differ.
    That found that no array with numbers had ever been valid in the sessions, and then three mistakes in the port.
25. **Blocks and biomes of a chunk stay packed.** A handler that changes ids changes the palette, and only a section without one, or one whose palette has to
    grow or shrink, is unpacked. Java unpacks into an object for each section.
26. **Settings belong to a route** (`Settings`), not to the process. `emulate_26_3_biome_zoom` is the first one, off as in Via.
27. **The exchange of keys goes to the caller** (`Output::ExchangeKeys`, `Connection::answer_keys`). Between 26.3 and 26.4 the encryption changed so much that
    whoever stands between client and server has to do it alone, with keys of its own and with the account of the player. That is cryptography, secrets
    and a request to the session server, and the library has none of them. It says what the server asked for and writes the answer in the format of that
    server. Java checks the key of the server before, here the caller does.
28. **JSON is read as Gson reads it** (`json.rs`): without quotes, with comments, with nothing between commas. What Gson accepts and Rust's JSON libraries
    don't would otherwise end a connection that works with Via. Only one thing differs: digits of other scripts in a text aren't a number.
29. **Steps can be tested in a chain before they are finished.** `Route::outline` takes what Java registers for each step (`handlers.txt`), so numbers change
    as they do there, and what nobody has ported yet is an error when a packet needs it. `Route::new` only takes finished steps. A step in progress
    stands in a list of its own.
30. **Packets that Java schedules for later follow the packet that caused them.** As what is in `output` comes before the packet itself, the packet goes into
    `output` too then, and the verdict is `Cancel`.
31. **A connection reuses the memory for the values of a packet**, at most 16 values and 4 KB of bytes. Larger packets take their memory with them.
32. **The steps are generated** (`tools/transpiler`). javac reads the Java of the pins and writes it down as trees that know their types, and TypeScript makes
    Rust of them. Nobody edits the result: `check` writes it again and compares. A shape of Java that it doesn't know is refused with its place, and is
    `NotPorted` in the handler or registration where it stands. It never guesses and never leaves a statement out. The layer below the steps stays
    written by hand, as speed and memory are decided there. An agent or a person writes only what is refused, once, and later pins cost nearly nothing.
33. **What has to be written by hand is tied to its Java.** `// Instead of: Class.method/2 PACKET #1a2b3c4d` in `by_hand/<step>` stands for a method or a handler, and
    the number is that of its Java. If a pin changes that Java, or nothing asks for the function any more, the generator fails.
34. **What all steps share is registered for each step when it is generated.** Java looks through `DefaultRegistrations` when it starts, by the versions of a step.
    These stand fast, so a step just has the registrations that are left. A method of the shared rewriters is a function in
    `rewriter/` if somebody wrote it by hand (`registrations.ts` lists them), all others are translated with what the step overrides.
    Values that a class gets in its constructor (types of versions) are known then too.
35. **Random numbers are the same ones in the oracle**, in all classes of Via (`tools/java-oracle/FixedRandom.java`), as they are in the tests. This is the
    second thing about Java that the oracle changes.
36. **The id of a chat session of 26.2 belongs to a connection.** Java has one for the whole process.
37. **What a method changes through the connection, a text changes too.** A step can take part in every kind of text (`rewriter/text.rs`), and gets the
    connection there, as some steps count, remember or send something while they read one. Whether a step has texts at all is a rule of its own (`has_texts`).
38. **What a step remembers about an entity is found by the id of the entity**, never kept as an object that two places have (`Connection::note_of`). A tracker of a
    step's own is written by hand (`before_remove`), everything else about trackers that a step overrides is refused.
39. **Entities that go all at once go in the order of their ids.** Java takes the order of a hash map, which nobody can expect. It is only visible if a step
    sends something for each of them.
40. **A step can end a connection** (`Output::Disconnect`). The caller sends the text, as only it knows the state of its socket.
41. **Indexes of a chunk that point to nothing match nothing**, neither a fluid nor a bed. Java then takes what the last chunk of any player had there (`DataPaletteImpl.MATCHING_INDEXES`).
42. **The oracle knows which lines its packets reach.** `bun run oracle cover <folder>` in `tools/java-oracle` lists the others. Equal bytes say nothing about a line that
    never ran, so a step is only finished when what is left there can't be reached or is explained. Packets that random bytes never hit begin in a meant way (`Meant.java`).
    An invalid packet ends a session, so only one in thirty is one.
43. **What a function by hand needs from the generated code is said there** (`// Needs: Class.method/1`), so that the generator writes it although no Java that is translated
    calls it. A value that one part of an item leaves for another, as Java does with fields of a rewriter, is a note in the item (`Data::Places`), not state of the step.
44. **A constructor of a class that a step makes is run by the generator like the registrations.** Two steps register things in the constructor of their rewriter of
    registries, and those were left out without a word until the packets of the oracle meant something. A constructor that does something unknown is refused now.
45. **A packet of the oracle has one NaN at most.** Which of two NaNs a sum has is decided by the compiler, in Java and in Rust.
46. **The caller says when a tick of the game is over** (`Connection::tick`, every 50 ms). Java has tasks for that. A step asks for ticks while it needs them,
    and without one a tick costs nothing. The oracle has ticks as events of a session (`>tick`). How often a step does something is that of its task in Java, which looks for
    dialogs only every 20 ticks, but counts these as one: the "5 seconds" on its button are 100.
47. **The ids of windows that a step opens belong to a connection.** Java counts them for the whole process. The oracle sets it back for each session.
48. **What a client can click on is forgotten at some point.** Java remembers every click that a step made a command of, forever. Here it is 4096 of them and 8 MiB,
    and the command of an older one goes to the server. Dialogs, their tags, links and texts have limits too, and one that is too large is an error.
    A new id that is taken already is counted up, where Java asks for another random one.
49. **A text that is shown is changed where it stands, as in Java.** A click in it becomes a command only once, so dialogs have places in what the server has sent
    (`TextAt`), not copies. The components of an item in a text stay the same ones even if the text is taken apart (`parts.rs`).
50. **Texts are taken apart as MCStructs does it**, the library that Java has for that (MIT, see NOTICE). It is ported from its sources of the version in ViaVersion, see 60. Whether a letter may stand in a name of a template is up to the Unicode of Rust, not that of the Java that runs.
51. **A tag that Java has in two protocols is only in one here.** In a chain of steps, a later one there can still change a dialog or a click that an earlier one has
    remembered. Here each step remembers what it has read itself.
52. **Clients since 1.21.5 only send hashes of items**, and an older server wants the items. What a client got is kept as the bytes that it got (`SentComponents`), found by
    id and hash. The limits are those of Java (8 MiB, 512 components at least, 1 MiB for one, 8 MiB for a packet), but they count what is kept, where Java counts
    what its hash function has seen. Java keeps objects, which know more than the client: that a component is hidden in a tooltip is kept here too, the item
    of a trim that a server made up is not, nor its model index. Such a trim goes back to a server before 1.21.5 with the item 0 and the index 0.
53. **What is taken out of a tag is moved, and a tag that Java has in two places is refused if one of them changes it.** Java shares objects without a word. The generator
    knows the shapes in which that can't be seen, all others are written by hand (`update_show_item_hover`).
54. **`null` is an error of its own kind** (`java::NULL`). A `catch` of an `IllegalArgumentException` doesn't get it, one of an `Exception` does. A method that is
    one `try` as a whole, or only gives a value to something that takes `null`, takes it too (`optionalParameter`).
55. **A copied `HashMap` has another order in Java** than the one it is a copy of, as its table is as small as possible, since Java 19. Decision 87 says why that isn't copied.
56. **There is no log.** `log-text-component-conversion-errors` and the like are off. Errors go to the caller, and what Java only logs is silent.
57. **Items in clicks of clients from 1.20.5 to 1.21.4 are thrown away unread unless the caller wants them** (`Settings::reads_1_20_5_click_items`), as in Via, where the
    setting is the other way round.
58. **Texts in texts end at eight.** A text can have an item with a text as JSON or SNBT in it, and so on, and each is read anew. Java goes on until its stack ends.
59. **What several packets share in Java.** Java often hands on the same object, and a later step changes it where it lies. Where that decides what one packet looks like, we do
    the same: the id of an item in a hover event stands twice in its tag and is changed for both. Where it carries over from one packet to the next, we don't: 26.3 to 26.2 sends
    up to three packets with one particle object, each later step maps its id once per packet, so the second and third particle are other ones than the first. We send the same
    one each time. The oracle gives Java a copy there (`Patches.java`). The same goes for the explosion of 1.21.2 to 1.21, which writes one particle as the small and as the large
    one: every later step maps it twice, so a client of 1.20.3 gets another particle than the explosion. We map each of them once.
    And 1.21 to 1.21.2 sends the very list of data that it keeps for a boat, so the later steps change what a second new boat gets. We send what the server said. 1.20.2 to 1.20 does the same with the registries of the
    configuration, so another login without a configuration has the kinds of messages that the client got, not those of the server. 1.19 to 1.18.2 writes the world of a
    player into the login twice, and 1.18.2 to 1.18 takes the `#` out of both, so every client of 1.18 is told "inecraft:infiniburn_overworld". We take it out once. Only runs through many steps show such things, so the oracle has the newest version on the oldest ported
    server and the other way round, besides the pairs of neighbours.
60. **Texts of all versions are one model with one description** (`text/`), as in MCStructs: what a version does differently is a comparison with the version where it stands,
    not a copy of the rest. There are two readers and writers, as in Java: codecs since 1.20.3 for JSON and NBT (`codec.rs`), and JSON before that (`json.rs`). Only what Via
    or a step calls is ported: no versions that `SerializerVersion` leaves out, no verifiers, no formats of Bungee, Adventure or terminals.
61. **A text that is too much for us is an error, also where Java would show `<error>`** (`Fault::Limit`). At most 256 texts can be in each other, which fits into a stack
    of 2 MiB, and SNBT, separators and events that are read several times take from one budget. Java overflows its stack there, or its check for 512 levels says no.
62. **Every text counts the parts of its translations from the start.** From 1.16 to 1.19.4 Java goes on counting in the names of entities as long as it runs, until no old
    event with a translation in it works any more. The oracle makes new serializers for each text, so all else about that count is compared.
63. **SNBT of 1.7 with a comma at the start of a list is an error.** Java never comes to an end there. The oracle leaves such texts out, so nothing compares them.
64. **A `%` that is filled up with more than 65,535 spaces is an error**, although Java makes it if the memory is enough. No text can show it.
65. **Sines and cosines are those of fdlibm** (`sine.rs`), which Java's `StrictMath` has, bit for bit. In where 1.21 clients look one can see the last bit. The crate `libm` was
    tried first and differs in it now and then, as newer versions of fdlibm add things up in another order. Java's own `Math` differs too, depending on the processor, so the
    oracle runs Java without its shortcuts for them (`-XX:DisableIntrinsic`).
66. **What a step does for a new connection is generated from `Protocol.init`** and runs once, when the handshake names the versions (`Registry::start`). What it only keeps
    there needs nothing, as storage is made when somebody asks for it. The generator left `init` out without a word until 1.21.2, as no step before had anything else in it.
67. **A component is bytes, so whoever changes its value writes it back** (`Entries::change_value`), which the generator does. In Java it is the same object.
68. **Values that a step keeps for later are kept as bytes** and put back as `ENCODED` (`wrapper.rs`). The next step reads from them what it wants, as if each value had been
    written on its own. Java's `REMAINING_BYTES` can't be read as something else, and stays so.
69. **An item whose two names are one object in Java is known by its look.** 1.21 to 1.21.2 puts the name of an item into its custom name. A later step that changes one has then
    changed both, and saves only one of them. Items inside of others are bytes for us, so there is no place for a mark: the form of the name together with what that step has
    noted in the item says it (`has_shared_name`). An item that a server sends in this form itself misses a second backup of the same name.
70. **A tag that isn't there is an error where a step makes a text or a tag of it.** The names of an item, its lore or the state of a debug stick can say "no tag" with the id 0.
    No server sends that. Java writes the word `null` for some of them, and fails for others. What only goes through stays as it is.
    So the text of a server or the title of a menu or an objective has to be there for a client before 1.19.4 too, and the name of who says something for one before 1.19.3. Java misses that such a one is none when two steps come together. The same is true for enchantments without `levels` in the tag of an item:
    they are an error, also if the component comes a second time.
71. **What Java keeps in a `static {}` block is translated too, or refused.** The generator left such blocks out without a word until 1.20.5. Maps that are filled there with
    constants become tables. Where a step goes through all of such a `HashMap`, a second table has the order that Java has.
72. **A type of a data of an entity is one of the version before until its step has handled it** (`EntityData::is_new`). Java compares the types as objects. A step that looks at
    a data further behind sees the old one, so a comparison with a type of the new version says no, even if both have the same number.
73. **A null in a list of items is a hole** (`Item::hole`), another thing than air: nobody can write it, but it can become `{id:"air"}` in a tag of 1.20.3. Until 1.20.3 each item
    that isn't there is one, as a server can also say that there is one with the id 0.
74. **Errors know their place in debug builds only** (`Error`, `track_caller`). In a release an error stays as small as it was.
75. **A text that Java would cut inside of a surrogate pair is an error.** Java keeps half of the pair, which our texts can't have at runtime and which a client can't show.
76. **Cookies of a server for a client before 1.20.5 have 1 MiB together.** Via keeps them for as long as the connection lasts, and has a limit for each but none for all.
77. **Items with a tag remember the texts that the first step has read** (`ReadTexts`, `DataItemWithExtras` of ViaBackwards). Later steps look at the same ones and not at what the
    steps between have made of them, so a change of a name can be lost. This is what Java does, and whoever ignores the item that it gives back keeps the old id.
78. **An item in a particle keeps the format that it was read with** (`Argument::NamedItem`). Via still reads the ones in data of entities of 1.20.2 as if their tags had a name,
    which no server sends, and gives them on like that. We do the same. A step between two formats of items, like the one from 1.20 to 1.20.2, writes the new one.
79. **A place of a lodestone has at most 12 bits for its height**, as it has in a packet. Java keeps a larger number between two steps, as the item isn't written there. No world is
    that high, and the oracle doesn't ask for it.
80. **A step can decide what a packet is before its handlers run** (`Registry.transform`, `Turn`), for `Protocol.transform`. Only the steps next to 1.20 do: their client and their server
    are in different states. Routes ask such a step for every packet, also for those that nobody else looks at.
81. **Packets that wait for a client in the configuration have 64 MiB together** (`Queue`). Java counts those of the client, at most 1,000, and has no limit for those of the server.
82. **The registries of a server before 1.20.2 are kept as bytes** (`Packed`) and not as a tag, which takes a multiple of that. Another world has the same ones if the tags are equal,
    not the bytes. An empty list is the same as another one. Java also compares what could be in it, which nobody knows any more after a login has waited in the queue, so
    it configures such a client a second time.
83. **Stored answers are only renewed when something of them is wrong.** A change to what the oracle makes up changes all of them, which is about 40 MB in the history of the
    repository each time. While steps are ported only those of new pairs are added, and the longest chain replaces the shorter ones.
84. **Nothing is sent after an error** (`Connection::clientbound`). Java still runs what a step has scheduled for later, on a connection that it is about to close.
85. **`Item` and `Option<Item>` become each other between two steps before 1.20.5** (`Item::convert`), as Java has one type for both. Other values of another type are an error.
86. **A text display has at most 1,024 lines besides the last one for clients before 1.19.4**, as each of them becomes an entity with packets of its own. Java has no limit. The entities
    that a step makes up count to a limit of their own, the one for entities (`MAX_ENTITIES`). When the id for one is taken, the next one is tried. Java asks for another random number.
87. **The hash of a text is the one of its bytes.** Java hashes the tag that it has, and one that a step has just made has compounds around the tags of a list with several kinds, which are
    gone once it was read. So the backup of hashes that 26.2 to 26.3 keeps in an item can have another number than ours. It is only compared with itself. The oracle gives Java
    the tag as it would be read (`Patches.java`). The states of a block are a map without an order, and in Java a copy of it can have its entries in another one, because it is
    as small as it can be. We keep the order, and so does the copy of the oracle.
88. **No player's account is ever here.** `ChatSession1_19_0`, `ChatSession1_19_1`, `ChatSession1_19_3` and `SignableCommandArgumentsProvider` are only there when a program at the side
    of the player, like ViaProxy, signs messages for the account that is logged in with it. The generator takes out what stands behind them (`prune.ts`). Messages go to the server
    without a signature, as with Java on a server or a proxy.
89. **RSA is written by hand** (`rsa.rs`), only for the one number that a client from 1.19 to 1.19.2 gives back to the server while it logs in. Nothing of it is a secret, so it
    doesn't have to take the same time for every key. A key has 512 to 4,096 bits and an exponent of at most 64 bits, vanilla has 1,024 and 17. Java also takes larger ones.
    The padding comes from the random numbers of the caller, one byte of each that can't be zero, and the oracle has the same (`FixedRandom.encryptNonce`).
90. **A signature that is kept for a client of 1.19.1 has at most 4,096 bytes** (`ReceivedMessages`), vanilla has 256. Java has no limit. It also asks whether a signature is the
    same as the last one, but compares the arrays by their address, so that it never is, and we don't ask.
91. **The time comes from the caller too** (`Clock`), as a function that is only called where a message has to say when it was written, from 1.18.2 to 1.19 on. In the oracle it
    stands still (`FixedRandom.now`).
92. **Ids that ViaBackwards changes by its settings are changed in the data** (`CHANGED_IDS`): the sculk shrieker is crying obsidian for clients before 1.19 with the settings as they are
    delivered, which are the ones that we have. The generator of the data counts the places in Java where this happens, so that a new one can't be missed.
93. **A number in the data of an entity changes its bytes when it changes its type** between one that is there and one that can be nothing. Java writes the value, we have the bytes
    that were read (`EntityDataType::write`). A type for another class of values is an error there, as in Java, and then the data is left out.
94. **1.19 to 1.18.2 counts how often an entity got blindness or darkness** (`by_hand/v1_19_to_1_18_2/effects.rs`), as one stands for the other. Java keeps an entry for each time and
    has no limit. We have two numbers for each entity, and at most 65,536 entities.
95. **The light of chunks is kept for clients of 1.18 on older servers** (`by_hand/v1_17_1_to_1_18/light.rs`), as it comes in a packet of its own before the chunk. Java does this
    with the setting `cache-1_17-light` as it is delivered. We keep the bytes of the packet, and a part with the same light everywhere is two of them. At most 65,536 chunks and
    128 MiB for each connection, Java has no limit.
96. **Bits that a chunk before 1.18 has left over are zero when it is copied** (`Section::copied`): Java reads the cells and writes them again, and what stands between or behind them
    is lost. From 1.18 on nobody looks at the cells of a chunk that only changes its form, so there they stay.
97. **A null for a parameter that doesn't say `@Nullable` is an error at the call** in what is generated. Where Java only looks at it later, or never, the handler is written by hand.
98. **A head whose look isn't a text gets the same id as others like it** (`by_hand/v1_16_2_to_1_16_1`). Clients before 1.16.2 keep how a player looks by the id of the player, so
    ViaBackwards makes it from the hash of the look. For arrays, and for all but empty lists and compounds, this hash is a place in memory or needs what is in them. No server
    sends one, and a client only takes it to tell two heads apart.
99. **A chunk before 1.17 that isn't whole becomes changes of blocks** (`by_hand/v1_16_4_to_1_17`), one packet for each section, as in Java, for which it also is a chunk that a
    client can't have any more. All formats of chunks from 1.14 to 1.17.1 are one type (`OldChunkType`), which knows since which version it has which field.
100. **What a handler still needs of a packet that it empties is taken out before** (`keptFromPacket` in the generator). A value that passes otherwise stays in the packet and is
    looked up there, as Java has the same object at two places.
101. **What kind of world an entity tracker is in is kept once per connection** (`World.environment`), and only steps before 1.16 set it. Chunks before 1.14 need it for the light of the
    sky.
102. **Biomes of a server before 1.15 are one per column, also for clients since 26.4** (`repeat_columns`). The step to 1.15 keeps the 256 columns at the beginning of the array, as in
    Java, and the last step reads them there.
103. **The names of the worlds of a server before 1.16 are always the ones of vanilla.** ViaVersion can take others from its settings or from a plugin (`WorldIdentifiers`). The
    generator takes out the question.
104. **A step before 1.16 can have work of its own on each object of a text** (`Rewriters::own_json`), which runs after the shared one, as Java calls `super.processText` first. A text that
    isn't JSON, also where only a part inside of it isn't, stays the text that it is.
105. **What is known of the player stays when a second login gives them another id** (`rename_entity`), and a step that forgets all entities still knows the player (`clear_others`).
    Java has the player as an object that its trackers add again.
106. **A list can have tags without knowing their kind** (`List::prepend_unchecked`), as when 1.17.1 puts lines into an empty lore past the list. It can't be written then, but that is
    only an error if somebody wants to: a client since 1.20 never gets the recipe in which it was found.
107. **The light that a client before 1.14 needs is kept in two bytes for a section that has the same everywhere** (`ChunkLightStorage`), and a connection keeps at most that of
    65,536 chunks or 128 MiB. Java has 4 KiB for each section and no limit.
108. **A section of 1.13.2 gets light of its own.** Java makes the blocks dark that don't fill their place right in the light it keeps, or in `FULL_LIGHT`, which is one for all players, so
    chunks of others get dark spots over time. The oracle gives each section a copy (`Patches.copyLight`).
109. **The step to 1.14 tells the client with each chunk where the player is.** Java means to do so only for those far away, but its `isForceSendCenterChunk` is never set back.
110. **A value that doesn't fit the type of its data is refused where it is set** (`Data::has_class_of`), as `EntityData.checkValue` does. A value that is nothing fits everything only
    after it was given another type, and is an error when that type can't be nothing.
111. **The texts of 1.12 stand in one sorted table** (`LANGUAGE_1_12`), shared by all steps that write names into lines for old clients.
    Things that had numbers of their own before 1.14 stand in `ObjectTypes`, a table for each version that had others.
112. **`Fault::Json` is a text that isn't one though it is right JSON.** Java throws a `JsonParseException` for it, which some handlers catch where they don't catch wrong JSON.
113. **A rewriter that a protocol only makes to register its packets counts as the one of the step** for the generator (`texts` in `step.ts`), as long as there is just one. The shared code still
    doesn't ask it, as in Java.
114. **A particle of falling dust from a server before 1.13.2 has four numbers, not a block.** `Types1_13` reads it like that, and the rewriter of particles then fails at it, so the
    entry of the entity is lost. We do the same, since what is behind it would shift. One from a newer server has its block.
115. **Blocks that connect are kept with as few bits as their section needs** (`by_hand/v1_12_2_to_1_13/connections/storage.rs`). Java has 8 KiB for each section, here it is 2 KiB with up to 16
    different states, 4 KiB with up to 256, and 8 KiB at most. At most 131,072 sections and 128 MiB for each connection, Java has no limit. Two mistakes of Java are kept, as one can see them: a section
    counts a block that replaces another one again, in 16 bits, and goes when that count is 0, so after 65,536 of them blocks can be lost that are still there. And the section
    at the blocks -16 to -1 of all three axes can't be found right after another one has gone.
116. **Which age a fire has when it connects is decided by the order of a hash map** in Java, as all ages stand for the same way of connecting there. `tools/data/connections.ts` goes through
    the states in that order. Vines that hang on nothing stay, as `vine-climb-fix` is off as it is delivered, so `VineConnectionHandler` has no port.
117. **Blocks whose look was in their block entity are kept per place, in a table with a limit** (`rewriter/block_storage.rs`, used by both steps between 1.12.2 and 1.13): Java has a map without
    one for each connection. Each part of a step's own storage is one field of its generated `ProtocolStorables`, never a second storage beside it.
118. **Entity data are written with the types of the version that they are of.** Data of an entity that nobody knows pass a step as they are, and its numbers of types mean something else before 1.13.
    Each value therefore says of which version its type is, as `EntityDataType` does in Java.
119. **Whether something is null is asked for where Java asks.** The generator knows for each method whether its result can be null (`optionalResult`, `mayBeNothing`), folds the question away
    only where it can't be, and refuses a variable that becomes null later if it can't be an `Option`. Data of an entity can be null for every type, also an item before 1.20.5 (`java::is_null`).
120. **What a palette has several times stays there, and a block that is set takes the last of them**, also where the block was that one before. One can see it in the bytes.
121. **JSON that is deeper than 255 is wrong JSON, not a limit of ours**, as for Gson, so whoever catches wrong JSON in Java gets it here as well.
122. **The particle of a cloud never reaches the handler that ViaBackwards has for it in 1.13 to 1.12.2**, as an earlier one drops all particles. `cloud` is ported and can't run. The same goes for its
    advancements, which are replaced by a `cancel`.
123. **A component can be there with `null` as its value** (`Data::Null`), as a text without what belongs in it leaves it. It only is an error where somebody needs the value, so one after it with the same
    name can still replace it.
124. **A handler that gives data of an entity another type also says of which version it is** (`Event::keeps_type`), as Java compares the types themselves and not their numbers.
125. **A packet that is sent later without `skipCurrentPipeline` goes through the step that made it as well** (`Context::send_through_later`), as `scheduleSend(protocol, false)` does. The others start
    behind it.
126. **There are no holograms in the step to 1.11**, as `hologram-patch` is off as it is delivered. `EntityTracker1_11.removeEntity` has nothing to do then, so its hook does nothing.
127. **Data of an entity whose type the version after doesn't have stay of the version before**, also when a step handled them. Java writes them with the type that they came with, so a client can get
    a number that it doesn't know (the tag of 1.12 on 1.11.1).
128. **An entity type of another version is never equal to one of this version**, also when both have the same name, as each version has objects of its own in Java. So the generator writes `false` for a
    comparison across versions. The motion of the hook in 1.10 to 1.11 is the only one, and never runs in Java either.
129. **In steps without names of entities, the player comes from the table of types.** Before 1.13 there is no list of entities to look the name up in.
130. **The withers that stand for boss bars get their ids per connection.** ViaRewind counts them for all players of a process together (`WitherBossBar.highestId`), so what one player gets
     depends on the others. The first one of a connection has the same id as the first one of a process there.
131. **A map without an order in Java keeps the order in which entries came** in the steps of ViaRewind and in 1.8 to 1.9 (`Map::in_line`), and in the oracle too (`Patches`, the linked map in the place of
     `Int2ObjectOpenHashMap`), as decision 39 does it for entities.
132. **The clock of a session in the oracle goes on with its ticks**, 50 ms for each (`FixedRandom.currentTimeMillis`), and the tests give the library the same one. Steps to 1.8 and older measure times between
     packets: hits, titles, mining.
133. **`trackPlayer` and `setClientEntityId` are two things.** The first one forgets what was known of the player, also when another entity has taken its id. The second one keeps it.
134. **What isn't there in the data of an entity is `null` whatever its type is**, so a place that isn't there counts as no owner.
135. **What is in the hand of a player on a server of 1.8 is nothing**, as `HandItemProvider` says it without a platform, and ViaProxy, on which vialite is built, has no other one either. So the packet for using
     an item says no item, and no shield appears for a client that blocks with a sword. Which chunks are loaded and what is in which slot isn't remembered, as only settings that are off ask for it
     (`chunk-border-fix`, `show-shield-when-sword-in-hand`).
136. **Compression that a server of 1.8 begins in the game comes out as `Output::ReadFromServer` and `Output::WriteToServer`**, the same way as the options of 26.4, as the library has no channel that
     `CompressionProvider` could change. A platform at the side of the server throws there.
137. **Boss bars of 1.8 are known by their entity**, not by their object as in Java. Their packets are those of `CommonBoss`, and only what this step does with one is ported.
138. **Interactions with blocks are forgotten after 250 ms or when there are 1,000 newer ones.** Java has a cache of Guava, which throws some away a little earlier if there are nearly as many.
139. **A `HashMap` that is made with a size has the order of one with this size** (`Map::with_room`), which can be seen in the attributes of a player on 1.8.
140. **A part of a tracker can be written by hand**, and only that field is missing in the generated struct then. Whoever asks for it in generated code gets an error of the compiler.
141. **Neighbours of a chunk that comes again** (1.12.2 to 1.13): Java sends the chunk to the client first and goes through its sections then. The step
    to 1.18 has filled the empty ones in the same object by that time, so a client of 1.18 or newer gets the updates beside all 16. We ask for the
    version of the client instead of keeping the chunk.
142. **What a client of 1.7 gets packed has other bytes than in Java, but the same content.** Chunks and the tags of items are compressed, and zlib and
    `miniz_oxide` (MIT, zlib or Apache, without `unsafe`) take other ways to the same end. The tests unpack both sides and compare everything else as it
    is, also the lengths inside. The sums at the end of what a client packed aren't checked, as in Java, which never reads up to there.
143. **A tag that a client of 1.7 packed has 2 MiB at most when it is unpacked**, or a few bytes could ask for gigabytes. And one of ours with more than
    32,767 packed bytes ends the connection, where Java writes a length that is cut off and the client reads something else.
144. **A client of 1.7 has no compression**, so what a server of 1.8 says about it is only `Output::ReadFromServer` and `Output::WriteToServer`.
    `TrackingCompressionHandlerProvider` of ViaRewind takes it out of the channel of the client in both directions with the next packet, for which the
    library has no reason.
145. **Texts of more than one line for clients of 1.7 are split with a budget.** Each part of a line gets a copy of the whole style, so a text of some
    kilobytes could become gigabytes. All copies for one message have about 16 MiB. A text without a line that ends isn't split at all, as nothing would
    change.
146. **Titles, bars above the hotbar and the list of players have no other way to be shown to a client of 1.7.** `TitleRenderProvider` is for platforms,
    and without one ViaRewind leaves them out too.
147. **The scheduler of Via stands still in the oracle.** Its tasks for each tick would send packets from another thread whenever they want. The sessions
    run them with `>tick`.
148. **Holograms are a number in the tracker, and everything else about them is in a storage** (`Holograms`). In Java they have the connection and send
    packets themselves. The generated code only copies the number (`isHandle`).
149. **A path has as many steps as it needs.** Via alone stops at 50, which is just enough for 1.8 on 26.4.1, and ViaLegacy takes this limit away for
    ViaProxy, on which vialite is built. So clients of 1.7 can join new servers here too.
150. **An order of a `HashMap` depends on how something came in.** `put` adds behind the others of the same place, `computeIfAbsent` before them.
    `Map::or_put` does the same: which of two teams with the same player decides about the name above it is seen by clients of 1.7.
151. **A text that has to be there and isn't ends the connection at once.** Java carries the `null` on, and only fails when it writes it, so a step that
    throws the packet away saves the connection. No server sends that.
152. **A packet of the login stays one of the login.** Clients before 26.4 can't join a server of 26.4.1 that compresses, which servers do by default, with
    Via 5.13.2: the step to 26.4 sends the confirmation of the login on again, and as its type is not known there Java takes the state of the
    connection, which the packet itself has just changed. So the next step takes it for the end of the configuration. ViaProxy 3.5.1 fails
    in the same way, a real client of 1.21.4 has shown it (31 December 2026). Here a packet remembers in which state it came.
153. **Recipes for clients before 1.13 are not built.** Each new recipe makes the step to 1.21 send all of them again, as Java does, and the step to 1.12.2
    throws them away. No step between keeps anything of them. With a recorded session of 1.8.9 on 26.4.1 that was 16.6 of 17.2 seconds, and the output is the
    same without.
154. **The program is called like vialite**, with the same file, so Gate can start either. One port for each server. The version of a server comes from its
    status, for 30 seconds and for each version of a client, as a server with Via answers each one with its own. If both sides have the same version, the bytes go
    through unread. The way to the client is never compressed, as Gate is on the same machine. A server that wants to check accounts itself is refused with a
    reason: only Gate has the account of the player. What only ViaProxy itself says about its version (`vv:app_details`) isn't sent.
155. **A real session is a test.** `record` in the file of the program names a folder, and each connection writes there what comes in. `bun run oracle replay` asks
    Java what it makes of the same packets. Off by default, as everything that players write is in there.
156. **Real clients run without a screen** (`tools/real-clients`), in HeadlessMc: the game as it is sold, with only the drawing taken out. The server shows them each
    block, item, entity, particle and sound it knows. Where a client complains, the same with ViaProxy (`--java`) says whose mistake it is.
157. **What a real session has found stays as a short one** in `tools/java-oracle/records`: only the packets that it needs, in the form of a record. `store` asks Java for
    the answers, which every test run compares.
158. **The program uses the settings of ViaProxy**, as vialite does: `Settings::VIA_PROXY`. They are read at run time, as Java reads them, and the oracle plays more
    sessions with them (`via-proxy` in the head) for each step that asks for one. Except `1_13-tab-complete-delay`: with it Via 5.13.2 never asks a server before 1.13 for
    suggestions, because its task looks for the text in the wrong place. Without it each text is asked for at once, which is the default of Via.
159. **Real clients play, too** (`bun run join <client> <server> --play`): they talk, walk, dig, build, use chests, craft, hit, eat, shoot, write on a sign, ride and die, and
    for each of it the server is asked whether it understood. The keys come from the mod HMC-Specifics, so these clients have Fabric, or Forge before 1.13. The game as
    it is sold joins without the option. Commands for servers before 1.13 go to their own console, as their remote one runs them beside the game and ends the server.
160. **What several steps do in one tick comes in the order in which ViaVersion, ViaBackwards and ViaRewind start their tasks**, the oldest step first in each. Java
    has a timer for each, so it promises nothing, but the comparison needs one order.
161. **A correction of ViaVersion that lets players in is taken before its release.** Clients of 1.17 to 1.18.1 leave a server of 26.4 with ViaBackwards 5.13.2, as a tag of entities
    that they need has another name there. ViaBackwards renames it since d337f816 (#1399). `EARLY` in the transpiler and `fix` in `ViaHost.java` say the same one line, so the comparison stays
    one of equal bytes. Everything else waits for the next pin.
162. **The program can tell an OpenTelemetry collector how it is doing** ([telemetry.md](telemetry.md), 1 January 2027). All of it is in `crates/vivianite-proxy/src/telemetry`: the library stays without sockets, threads and a clock, and what
    it returns already is enough: the state of a connection, and the step, packet and kind of an error. The messages are written by us as in Geyserite, from which the form and much of the code is, as the official
    crates need a thread for each signal and far more room. The tests read them with the official `opentelemetry-proto`.
    - **Only variables, nothing in the config file.** That file is the one of vialite, Gate writes it and deletes it again, and `--server` has none. Headers with a token don't belong into it either. The one setting that OpenTelemetry has no variable
      for is `VIVIANITE_TELEMETRY_PLAYERS`.
    - **HTTPS is in the program, with rustls, ring and the authorities of Mozilla**, as those who offer storage for telemetry only have that. It makes the program 1.1 MB larger and nothing of it runs until it is used. Together with the rest of the telemetry, 0.4 MiB more of the program are in memory without it being on. `aws-lc-rs`, which rustls prefers since ring has nothing against
      quantum computers, would be another 1.5 MB, for messages in which there is no secret of players. The HTTP around it is a `POST` with a connection of its own, about 200 lines and no crate.
    - **Who has the version of the server is counted in bytes only**, in a metric of its own, so that decision 154 stays: these bytes go through unread. They count as joined when the server is reached.
    - **One of 16 packets is measured.** Asking for the time twice and adding it to numbers that all threads share takes about as long as translating a small packet.
    - **The reason for an end is a word from a list**, next to the text in the log. Whether the server has kicked somebody is seen by the number of the packet that `Connection::disconnect` would use itself.
163. **What is kept for long and seldom read is packed with LZ4** (`lz4_flex`, MIT, without unsafe code; 1 January 2027): the light of chunks, packets that wait for the end of the configuration, and sections with blocks that
    connect. Limits that Java has still count the bytes as they are there. [performance.md](performance.md) has the numbers, and what else was tried.
164. **Addresses of IPv4 are tried before those of IPv6** (1 January 2027), for servers and collectors, as Java does. Without it, `localhost` took two seconds longer on Windows if the other side only listens at `127.0.0.1`: the first run on a
    real Windows found it.
165. **Pins can be commits, not only releases** (2 January 2027), so that a fix of Via doesn't wait for its next release, nor for one of ViaProxy. They have to build with each other. The oracle compiles the
    pinned commits out of the submodules (`via` in `oracle.ts`), refuses a submodule that is at another commit or changed, and takes only the libraries of Via from the jar of ViaProxy 3.5.1, with its hash.
    Three classes come from the jar too, as the jar lacks interfaces that they need, and nothing that is compared asks them. Before the first question `ViaHost` looks where the class of each step
    and rewriter was loaded from and which commit Via says that it is, prints it, and stops if that is another one. Replaces decision 1. What
    decision 161 took early is in these pins, so `EARLY` in the transpiler and `fix` in `ViaHost.java` are gone.
166. **A packet that has to come right behind the one that caused it waits with it** (`Wrapper::add_follower`), as in `PacketWrapper.sendAfter`. It goes through the steps after the one that made it, also when
    the packet itself is cancelled. Those of one step stay in their order, and those of later steps come first, as in Java.
167. **The chunks that 1.16.4 to 1.17 keeps are 4 MiB at most** (`partial_chunks.rs`): a client of 1.17 only takes whole sections, so since ViaVersion 65b509a1 the blocks of the last 32 chunks that came in parts
    are kept, as in Java. They change all the time, so they aren't packed as in decision 163.
168. **At most 4,096 players look the same in the list of a client of 1.7** (`MAX_ALIKE`). Names are cut to 16 letters there, and since ViaRewind 5.0.0 codes of colors keep those apart that are the same then. Java
    counts on without an end, and for each player it tries all numbers from the first one. Here each name knows its free numbers (`profiles.rs`), and the result is the same: a test compares 40,000 random steps with the slow way.
    4,096 players with one name need 6 ms instead of 1.6 s.
169. **A mannequin whose number another entity has taken gets no team any more.** 1.21.9 to 1.21.7 finds mannequins by who they are, and here what it keeps of them is with the entity. Java still sends the
    team of the one that is gone, which nobody sees.
170. **Java forgets clicks too now, so we do it in the same way** (replaces a part of decision 48). When there are more than 1,024, the one that nobody used for the longest time goes, and it counts as used when the
    client clicks on it. The 8 MiB stay ours. An id that is taken already gets the new click, as in Java.
171. **Sections with blocks that connect are kept as a whole** since ViaVersion 65b509a1 (replaces a part of decision 115). So the mistake with the count of 16 bits is gone. An index of a palette that points to nothing is an error
    when somebody reads that block, as in Java, and not before. The limits stay.
172. **What a mannequin wears is sent again as the server said it** (as in decision 59). 1.21.9 to 1.21.7 sends the items and data that it keeps when the mannequin gets another skin, and in Java the steps after it have changed them by then, so a
    client of 1.21.2 sees other items. The oracle gives Java copies there.
173. **One packet can ask for 8 MiB more than what stands in it** (`Context::spend`, 2 January 2027), then it is `Error::Limit`. It counts what a step copies out of what it remembers, or searches, as often as the packet asks for it, and
    before the memory is taken. Java has no such limit. Without one, 4 KB that name a tag of 100,000 blocks a thousand times became 100 MB, and 402 MB of memory at once. It counts for the tags in the predicates of blocks
    (1.20.3 to 1.20.5), teams and skins of mannequins (1.21.9 to 1.21.7), and for 1.7 the armor of spectators and the members of teams whose names are hidden. A packet that has waited starts at nothing again.
    - **Why no honest server reaches it:** 1.20.3 has 1,058 blocks, so no tag can have more, which is about 2 KB each time. A client takes 8 MiB for one packet at most (1.8: 2 MiB), so it would refuse a chest with that many blocks anyway. A chest
      of 90 items with five tags of 1,500 blocks each, which is more than there are, needs 684 KB.
    - The ids aren't shared between items: a later step keeps them as bytes, so that would only move the copy.
174. **For a client of 1.7.2 the head that the player wears is remembered as the client gets it**, as in Java, where it is the same object that the last step changes. That client reads the owner of a head only as a name, and nobody changes the
    packet with which it gets the head back after it was a spectator. So here Java's way is the right one, unlike in decisions 59 and 172. `records/worn-head.txt` has the packets.
175. **The `KeyExchangeVersionProvider` of Via isn't here.** It tells a platform inside a server of 26.4 or newer which key exchange its server does. On the client's side of a server nobody asks for it. What Via asks of its other
    providers is in `Output`, in `Settings` or with the caller.
