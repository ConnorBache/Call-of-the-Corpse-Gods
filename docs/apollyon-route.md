# The Pearl and Apollyon

New games have a contiguous 40-floor route. Existing shorter campaigns and
their replays keep the rules they started with. The encounter cycles and
early-floor loot rules still use the displayed floor number. The five
normal Godbeast milestones are 5, 10, 15, 25 and 35.

- Floor 20 still has the Flesh Administrator. On the new route, defeating
  her does not start the collapse.
- Floor 30 has an altar before an effigy instead of a Godbeast. The Pearl
  of the Flesh occupies its own permanent slot in the Rings display,
  consumes no ring capacity, and cannot be dropped or thrown. It adds
  0.3% of maximum main energy each normal world turn.
- Picking up the Pearl seeds the collapse at the effigy, not under the
  player. The existing ascent collapse and trailing hellfire apply.
  The Pearl survives and can be taken either to the surface or deeper.
- Floor 40 has no down stair or ordinary Godbeast. Its Portal to Apollyon
  only opens for a player carrying the Pearl. Enter it by stepping onto
  it, interacting from adjacent, or descending while standing on it.
- Returning through the surface entrance with the Pearl wins with
  “Collapsed the flesh and recovered the pearl!” Entering Apollyon wins
  with “You have achieved the most coveted status amongst avatars: You
  have found your way home.” Dying with the Pearl adds a results note.

## Complexity

Landmark installation runs only on two generated floors and costs
O(V + A + I) time and scratch, using the existing reachability traversal,
where V is map cells, A actors and I ground items. The landmark is one
small optional field per floor. Save admission scans existing floors and
ground entries once. Portal lookup examines one indexed cell plus the
current-floor lookup, and carrying/regen checks scan only the backpack.
Pearl pickup reuses the collapse's existing one-time seed and
neighbor-floor processing; it adds no new per-turn map scan.
