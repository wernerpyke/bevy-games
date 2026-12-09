# Roadmap: Long Way

Next free ID: `lw006`.

Open items for Long Way. The rules for all roadmaps are in `dev-docs/ROADMAP.md`. Done items are in `dev-docs/ROADMAP-completed.md`. Ask the user for the design of each item before building it. Open player art questions are in `player.md`, "Open".

Kit items that Long Way waits for or uses: `gk001` (map editor), `gk003` (collision groups), `gk004` (one input layer). Workspace item: `ws001` (web build).

### lw005. Death, restart and pause (priority 2)

The kit app flow (`AppFlowPlugin`, `state_root`, `PauseDialog`) works, and Jet uses all of it (`games/jet/src/flow.rs`). Today Long Way starts in `Playing` (`main.rs`), has no pause key, and at 0 HP the player stays alive and damage stops (`hp.rs`).
- Death: the player plays `Die`, the game goes to `GameOver`, and a restart resets the maps, enemies, pickups, HP, energy and active weapons.
- The content of the title and game over screens.
- A pause key and the content of the pause dialog. Escape closes an open weapon drawer (`adr-lw45`), so a pause on Escape acts only when no drawer is open.

### lw004. Combat: next features (priority 3)

- The fire wall and the ice wall: `dev-docs/PLAN-walls.md` (not started).
- A cooldown per cast (the user's decision of 2026-11-11: a separate plan). Then decide whether a held cast key casts again.
- Sound, including impacts.
- The fireball's later target rule: in a cluster, the enemy with the most HP (`weapons.md`, "Fireball").
