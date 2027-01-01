# License: what it means for programs around Vivianite

This is how we understand it, not legal advice. Where it matters for money, ask a lawyer.

ViaVersion (except its `api` directory), ViaBackwards, ViaRewind and ViaProxy are under the GPL, version 3 or later. A port follows their code closely,
so Vivianite is a derived work under the same license. ViaVersion's `api` directory and ViaNBT are MIT. Their notices stay in [NOTICE](../NOTICE).
We can't give Vivianite another license on our own, only all holders of the copyright could.

The GPL asks for something when a copy is passed on: who gets the program also gets its source and the same rights. Running it on your own servers for others is not
passing it on. That is the difference to the AGPL.

| Way | Passed on to others | Only run by yourself |
|---|---|---|
| **A process of its own**, connected by a socket, as Gate does it | The other program keeps its license. Whoever passes Vivianite on as well offers its source | Nothing to do |
| **Linked** into a program, static or loaded at runtime | Commonly seen as one work, so the whole program is under the terms of the GPL | Nothing to do as long as no copy leaves the house |

- **Gate** is under the Apache License 2.0. It downloads Vivianite and starts it as a process of its own, so nothing changes for Gate.
- **Geyserite is MIT.** No code goes from here into Geyserite. The other way is fine for what is our own work there.
