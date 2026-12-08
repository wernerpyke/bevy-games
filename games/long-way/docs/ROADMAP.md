# Roadmap: Long Way

Next free ID: `lw006`.

Open items for Long Way. The rules for all roadmaps are in `dev-docs/ROADMAP.md`, and the kit items in `dev-docs/extensions/ROADMAP.md`. Done items are in `dev-docs/ROADMAP-completed.md`.

Kit items that Long Way waits for or uses: `gk001` (map format and editor), `gk003` (collision groups), `gk004` (one input layer), `gk005` (screens and app states). Workspace item: `ws001` (web build and screen size).

### lw001. Art pipeline (priority 1)

Done: the palette is chosen and grows by appending colours (`adr-a4`, `adr-a5`, `adr-a8`, `adr-a10`); the map cell is 64 px and art is drawn at 1x or at a whole-number scale; the player is the Hunter, built from a sprite pack (`adr-lw15`, `games/long-way/docs/player.md`), with `Up` and `Down` drawn by the user and `Hurt` played when the player loses HP (`adr-lw28`); `Guy.aseprite` is deleted and the unused `Block` tag is gone. Existing assets in `~/Dark/graveyard_shift/diodrama-assets/` are still copied one file at a time on request (`adr-a3`). The shared Aseprite script helper is `ws002`.

Open:
- Decide whether the sprite sizes need one grid rule (now: Hunter 128x128 at 1x, trees 128x128, rocks 32x32 at 4x).
- An idle for each direction (only the side view has `Idle`).
- Play `Die` when the player dies. It waits for the death flow (`lw005`).
- Attack sheets from the pack (attack, charge, special, dash) and splitting their baked-in effects. Long Way's weapons are spells cast from the HUD, so ask the user whether the Hunter still needs melee or cast animations before doing this.

### lw002. Collision feel by play (priority 2)

Goal: blocked areas match what the player sees. Split from `gk003`, which holds the kit side of groups (the debug view, solid shapes, gap width). Step 1 of `gk003` (show groups in the debug tools) makes this item easier.

**Groups.** Check by playing whether the rules feel right: a thinner footprint for tall trees, a deliberate gap size, the top inset dropped under a neighbour (`Group::neighbour_above`), and the 12.8 px band of a lone rock. Rules: `collision.md`, `adr-lw14`, `adr-lw18`, `adr-lw23`.

Known issue: a shrub diagonal to the empty canopy cell of a medium green tree (`1.txt`, col 6 row 1) becomes a full-cell block, as the rule says.

**Markers.** A marker has a blocked area (the middle 80% of its width and the bottom half of its height, `adr-lw20`) and, with `exit_to`, a touch area 52 by 44 px (`markers.rs`, `adr-lw21`, `adr-x33`). One larger blocked area may be simpler (the player touches its edge to exit), at the cost of more blocked ground and different merging with trees and rocks. Questions: whether lanterns keep the small box, whether the arrival next to a marker still works (the `armed` rule, `adr-x33`), and whether the debug overlay draws the touch area. Compare by playing.

### lw003. Keyboard-only play (priority 3)

Wanted by the user, 2026-11-13. Split from `gk004`, which is the kit input layer.

Done: Long Way walks by click and by the arrow keys, opens a drawer with 1 to 4 and casts with Z, X, C and V (`adr-lw30`, `adr-lw38`); a cast key does nothing while its button is disabled for lack of energy (`adr-lw39`).

Open:
- Small key labels on each active weapon button (Z, X, C, V) and each gauge (1 to 4). Make them from `WEAPON_KEYS` (`hud.rs`), not fixed strings, so rebinding changes them. `KeyCode` is the physical key: on AZERTY the key at Z shows W; Bevy's logical `Key` gives the right label (check on the web too). The text must be readable at the window scale and must not cover the icon, the cost overlay or the gauge fill. Optional: show them only after the first key press.
- Loading a weapon from the open drawer by keyboard, for example left and right to highlight and Space or Enter to load. The game does not pause while the drawer is open (`adr-lw31`), so decide first whether the drawer takes the arrow keys (the player stands), pauses the game, or uses other keys (the energy key again, or Q and E). Start the highlight on the active weapon, skip or allow dimmed weapons, decide whether it wraps, share one look with the mouse hover (last device wins), and decide whether Space loads only or also casts.
- Escape closes the drawer. With a pause key later (`lw005`), Escape closes an open drawer first and pauses only when none is open.
- Optional: a help overlay key (F1 to F3 are the dev tools), numpad 1 to 4.
- When a cooldown comes (`lw004`), decide whether a held cast key casts again.
- Add `enter` and `space` to the script runner when the drawer keys are built.

### lw004. Combat basics (priority 4)

Done: four weapons built and tuned (fire ring, ice ring, tornado, fireball, `weapons.md`, `balance.md`), enemy HP and the ghost, player HP, energy cost per cast with a disabled button and cost overlay (`adr-lw39`), and weapons removed with their map. The fire wall and ice wall are planned in `dev-docs/PLAN-walls.md`.

Open (ask the user for the design before inventing mechanics):
- A cooldown per cast (the user's decision of 2026-11-11: a separate plan).
- Sound, impacts too.
- Enemy attacks other than the ghost's touch, and more enemy kinds (balance rules b2 and b13 wait for one).
- The fireball's later target rule (in a cluster, the enemy with the most HP).
- When several enemies attack at once, revisit the hit timing (the hit lands when the ghost's `Attack` ends).
- Exact blocked shapes for projectiles, if the 5 px early stop at tree sides is a problem (`adr-x21`).

The death and restart flow is in `lw005`. R-Town's player HP is `rt002`.

### lw005. Death, restart and screens (priority 5)

Split from `gk005`, which holds the kit side (title and game over screens on the full window, the overlay mode). Long Way's HUD has real content: weapon buttons, energy gauges and HP icons (`adr-lw34`). Long Way still starts in `Playing`, has no pause key, and at 0 HP the player stays alive and damage stops (`hp.rs`).

Open (ask the user what each screen shows before inventing it):
- **Death and restart:** the player plays `Die` (`lw001`), the game goes to `GameOver`, and a restart resets the game (maps, enemies, pickups, HP, energy, active weapons).
- **Title and game over screens:** their content. A game must not spawn the player in the title (`gk005`).
- **Pause:** a key, and content for the dialog. Escape must close an open weapon drawer first (`lw003`).
