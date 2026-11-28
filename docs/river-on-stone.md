# River on Stone

In current R52, the Pelian slot formerly displayed as I Came For You is a
passive called River on Stone. The canonical ID is retained deliberately for
existing ownership and replay commands, and the replay transition is tied to
a saved command cursor. At adoption, old active pursuit state is cleared.
Old recordings without a transition still use their prior ability behavior.

The owner can bump-attack ordinary dungeon walls or explicitly target them
with a bow or thrown weapon. Wall strikes use normal attack damage without
dodge or creature-only modifiers; other throws and effects do not target them. Each wall has 500 HP and keeps
damage across turns and saves; a broken wall becomes a floor tile. Boss
structures and walls with their own temporary/shared rules keep those rules.
Walls do not enter the creature index, take turns, get statuses, or drop
corpses or hearts. Shattering cannot destroy stone that the passive treats as
a wall monster. Directly visible walls use the normal creature hover format
with HP and a player attack forecast, but no enemy attacks. Walking beyond
the grid is ignored even for a confused player.

Eligibility costs O(A + MK + P + T + S): player abilities A, authored
modifications with at most K cells each, portal links P, temporary terrain T,
and stone seals S. Untouched wall HP is implicit; only damaged walls take
O(D) total floor space. One strike performs O(1) expected sparse-map work,
plus the existing copy-on-write floor cost when a floor snapshot is shared.
No periodic wall update or artificial actors are added.
