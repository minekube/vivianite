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
