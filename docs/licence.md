# Licence: what is possible, and what the owner decides

This is a list of options, not legal advice. Where it matters for money or for a published product, ask a lawyer.

**What is fixed.** ViaVersion (except its `api` directory), ViaBackwards, ViaRewind and ViaProxy are GPL-3.0. A port follows their code closely, so we
treat Vivianite as a derived work under GPL-3.0. ViaVersion's `api` directory and ViaNBT are MIT. Their notices stay in [NOTICE](../NOTICE).
We can't give Vivianite another licence on our own, only all holders of the copyright could.

**What the GPL asks for.** Who gets a program with GPL code in it also gets its source and the same rights. It asks for that when a copy is
passed on ("conveying"). Running it on your own servers for others is not passing it on. That is the difference to the AGPL.

| Way | Program and Vivianite | Passed on to others | Only run by us |
|---|---|---|---|
| A. **Own process**, connected by a socket | Two programs. Usually seen as separate works, as long as they only talk over a normal protocol | The other program keeps its licence. Vivianite's source has to be offered | Nothing to do |
| B. **Linked**, static or as a library loaded at runtime (also through Go) | Commonly seen as one work | The whole program under GPL-3.0 terms. A private program can't be passed on like that | Nothing to do as long as no copy leaves the house. A customer who gets the program or image gets a copy |
| C. **Loaded by the user**, the program only knows an interface | Disputed. The Free Software Foundation sees it like B | Uncertain | Nothing to do |

- **Gate** is open source under Apache-2.0, which fits into GPL-3.0 in this direction. With A nothing changes for Gate. With B, a Gate binary that contains Vivianite
  would be passed on under GPL-3.0 as a whole, while Gate's own source stays Apache-2.0.
- **vialite already is in this situation today**: it packs the same GPL code, as an own process or loaded into Gate.
- **Private proxies of Minekube**: A is the careful way. B only as long as they are never passed on.
- **Geyserite is MIT.** No code goes from Vivianite into Geyserite. The other way is fine for what is our own work there.

**Recommendation:** offer both, with the own process as the default, as vialite does. Then nobody has to decide it to use Vivianite.

**For the owner to decide:**
1. Is the own process enough for the private proxies, or do they need it linked?
2. May Gate load it into its process by default, or only if the user turns it on?
3. When Vivianite becomes public. Until then no copy may be passed on without its source.
