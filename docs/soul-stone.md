# Soul Stone

The Tinker slot now grants a passive 50-energy pool. An ability or amulet
draws from its own reserve, then Soul Stone, then the player's main energy.
An unaffordable activation leaves all pools unchanged. Main energy recovery
from Energy potions, Verdania Sap, energy-bearing hearts, and Royal Honey
also restores Soul Stone independently, even when main energy is full. Soul
Stone neither consumes an action nor refills at level-up.

Soul Stone reuses Tinker's internal ID so the blessing slot and saved runs
remain stable. The recorded command boundary keeps Tinker's original
mechanics while replaying old prefixes. Existing items blessed by Tinker
retain their grants. Soul Stone's remaining charge is part of the actor state
and rewinds with that state.

Payment now adds one bounded pool debit to the existing ability/amulet
path. Pool ownership uses the same canonical actor as main energy.
Inspection simulates the same order via a scratch balance; no new world scan
or recurring task is needed.
