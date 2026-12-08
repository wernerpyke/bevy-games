# Roadmap: Long Way

Next free ID: `lw006`.

Open items for Long Way. The rules for all roadmaps are in `dev-docs/ROADMAP.md`. Done items are in `dev-docs/ROADMAP-completed.md`. Ask the user for the design of each item before building it. Open player art questions are in `player.md`, "Open".

Kit items that Long Way waits for or uses: `gk001` (map editor), `gk003` (collision groups), `gk004` (one input layer). Workspace item: `ws001` (web build and screen size).

### lw003. Keyboard-only play (priority 1)

Wanted by the user, 2026-11-13. The kit input layer is `gk004`.
- Key labels on the weapon buttons (Z, X, C, V) and the gauges (1 to 4), made from `WEAPON_KEYS` (`hud.rs`) so that rebinding changes them, and readable at the window scale.
- Load a weapon from the open drawer by keyboard. Decide first: the drawer does not pause the game (`adr-lw31`), so which keys does it use, and does it pause?
- Escape closes the drawer. With a pause key (`lw005`), Escape pauses only when no drawer is open.

### lw005. Death, restart and pause (priority 2)

The kit app flow (`AppFlowPlugin`, `state_root`, `PauseDialog`) works, and Jet uses all of it (`games/jet/src/flow.rs`). Today Long Way starts in `Playing` (`main.rs`), has no pause key, and at 0 HP the player stays alive and damage stops (`hp.rs`).
- Death: the player plays `Die`, the game goes to `GameOver`, and a restart resets the maps, enemies, pickups, HP, energy and active weapons.
- The content of the title and game over screens.
- A pause key and the content of the pause dialog.

### lw004. Combat: next features (priority 3)

- The fire wall and the ice wall: `dev-docs/PLAN-walls.md` (not started).
- A cooldown per cast (the user's decision of 2026-11-11: a separate plan). Then decide whether a held cast key casts again.
- Sound, including impacts.
- The fireball's later target rule: in a cluster, the enemy with the most HP (`weapons.md`, "Fireball").
