# Games

A Cargo workspace of pixel art games built with Bevy. Each game lives in `games/<name>/`.

| Game | Folder |
|---|---|
| Long Way | `games/long-way/` |
| R-Town | `games/r-town/` |
| Jet | `games/jet/` (a fast player defends a house from swarms; ported from Pyxel) |

Single entry point for players and users: quick start, controls, common commands and troubleshooting.

## Quick start

```
./dev-scripts/rust.sh run long-way
./dev-scripts/rust.sh run r-town
./dev-scripts/rust.sh run jet

# starts with the F2 info box and the F3 grid visible
./dev-scripts/rust.sh run r-town --debug

# skips the title screen (a game with a title screen only; scripted runs always skip it)
./dev-scripts/rust.sh run long-way --skip-title

# starts in a map of games/<game>/assets/maps/ (".txt" may be left out; F1 reloads the map file)
./dev-scripts/rust.sh run long-way 3
./dev-scripts/rust.sh run long-way 3 --debug

# runs script commands about 1 s after the start, then leaves the game open to play
# (`pickup:<kind>:<count>` gives the player pickups; the other commands are in crates/game-kit/src/script.rs)
./dev-scripts/rust.sh run long-way 3 --script "pickup:energy_red:2;pickup:energy_blue:3"
```

A script command with a typo is skipped, and the log says so (`script: ... skipped`).

The first build takes several minutes.

## Controls

- Long Way: the arrow keys walk, or click with the left mouse button to walk to that place. The player goes around trees and rocks, and a click on a blocked place goes to the nearest place it can reach. A new click changes the goal, and an arrow key stops it. Weapons: click an energy gauge in the HUD bar (or press 1, 2, 3, 4 for red, blue, violet, black) to open its drawer, click a weapon there to load it into that energy's button, then click the button (or press Z, X, C, V) to cast it. In an open drawer you can also use the keyboard: Left and Right choose a weapon, Enter loads it and Escape closes the drawer (the arrows do not walk then). Each button and gauge shows its key. Red starts with the fire ring and blue with the tornado. Each cast costs energy, and you start with none: collect the coloured pickups first. A weapon you cannot pay for has a flat button and a greyed icon. The fireball aims itself at the closest enemy.
- Jet: the arrow keys dash in four directions; the player stops at once when the key is released or at a wall. The moving player kills the enemies its shockwave sweeps over; a still player kills nothing. A kill gives a 2 s heal charge: run into the house to take one damage off it. Sweep over a pickup to collect it. `Escape` pauses. The game ends when a hit pushes the house past full; `Enter` restarts. F1 reloads the map and resets the game, F2 the info box, F3 the grid.
- R-Town: arrow keys walk. X fires a projectile (R-Town, it flies the way the player faces). F1 reloads the map and resets the game (R-Town), F2 toggles the info box, F3 toggles the grid and the movement debug (they start hidden unless the game runs with `--debug`). Enemies (R-Town) kill the player on a touch: press F1 to start again.

## Run in a browser (paused)

The web build is paused (`dev-docs/adr/ENGINE.md` adr-e11): the games read their maps from disk, so they do not run in a browser now. The steps below are kept for when it comes back (`ws001`).

Install the runner once: `cargo install wasm-server-runner`. The workspace `.cargo/config.toml` sets it as the runner for `wasm32-unknown-unknown`. Start it **from the crate folder**, because it serves `./assets` of the folder it runs in:

```
cd games/<crate> && cargo run -p <crate> --target wasm32-unknown-unknown
```

It prints a URL (`http://127.0.0.1:1334`). The first load is slow (the debug `.wasm` is over 100 MB). The real web release is `ws001`.

## Troubleshooting

- Asset not found when running the binary directly: run it through `./dev-scripts/rust.sh run <game>`, or set `BEVY_ASSET_ROOT` to the game folder (for example `games/long-way`).
- The game stops at start with a message like `assets/maps/test.txt:15: row has 157 characters between the bars but 159 are needed for 80 cells`: the map file has a mistake on that line. The message names the file and line. Common causes are a missing or extra space in a row, a wrong row label, a character that is not in the legend, and a row count that does not match `size`. The format is in `dev-docs/extensions/map-files.md`.
- Map rows look broken in the editor: use a fixed-width font and turn off word wrap. A blank cell is a space, so do not let the editor remove spaces before the closing `|`.
- I can walk through a tree, or cannot walk behind one: an item that touches another item (also at a corner) is part of a solid group. An item with no neighbour can be walked behind. Move or remove the neighbour.
- The map does not change after an edit (R-Town): press F1 in the game. F1 also puts the player back at the start and removes the enemies and projectiles. If the file has an error, the game logs it and keeps the old map. The web build cannot reload.
- Cell numbers in the map file and on the F3 grid differ: the file counts rows from its `origin` corner. R-Town uses `top-left`, and its F3 grid counts from the top to match. Long Way uses `bottom-left`.
- A scripted screenshot is all black, or is not saved, and the log shows no error: this happens when the display is asleep or locked, when the window was touched during the run, and sometimes late in a long run (seen in Jet after 25 s on the game-over screen). Run the script again, with shorter waits, and do not touch the window while it runs.
- `target/` takes a lot of disk space: run `./dev-scripts/rust.sh size` to see the sizes and `./dev-scripts/rust.sh prune` to delete the incremental cache and stale binaries. A clean build is about 2.2 GB. If `target/` is over 8 GB after a prune, run `cargo clean` and build again (about 10 minutes). Dev builds keep no debug info for dependencies, so a debugger cannot step into Bevy code.
