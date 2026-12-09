# PLAN: keyboard-only play for Long Way (lw003)

Roadmap item `lw003` (`games/long-way/docs/ROADMAP.md`). Goal: the player can play Long Way with the keyboard only. The mouse keeps working as it does today.

## Status (2026-12-09): resume here

K1 and K2 are done and committed. K3 is done in code, not committed: `DrawerState::is_open`, Escape in `drawer_keys` (`weapon_menu.rs`), and `walk_direction` in `player.rs`. Next: the user's play test of K3, then K4 (gates and the full keyboard-only play test) and K5 (docs).

## What is already in place

- **Keys today (`adr-lw38`):** the arrows walk (`player.rs`, `key_direction`, `walk_by_keys`, `stop_goal_on_keys`). 1, 2, 3, 4 open, switch or close the drawer of red, blue, violet, black. Z, X, C, V cast the active weapon of the same energy. The table is `WEAPON_KEYS` in `hud.rs`, and `press_weapon_keys` sends the same messages as a click (`GaugeClicked`, `ActiveWeaponClicked`).
- **Missing:** a weapon in the drawer is loaded only by a click (`weapon_menu.rs`, `load_weapon`, an observer on `PointerClick`). The HUD shows no key names. Escape does nothing in Long Way.
- **Drawer (`adr-lw31`, `adr-lw34`):** `DrawerState { open, slide, shown }`. `rebuild_buttons` builds one `WeaponButton` per weapon of the open energy. A weapon that is not built is dimmed and takes no click. Hover colours come from observers (`set_colour`, `BUTTON_HOVER`).
- **Script runner:** `parse_key` in `crates/game-kit/src/script.rs` already knows `left`, `right`, `enter`, `escape` and `1` to `4`. A key press in a script is `hold:<key>:0.1`.

## Decisions (the user, 2026-12-09)

| Topic | Decision |
|---|---|
| Load from the drawer | While a drawer is open, Left and Right move a highlight over its buttons, and Enter loads the highlighted weapon. The arrows do not walk the player while a drawer is open. |
| Pause | The drawer does not pause the game. `adr-lw31` stays. The real pause comes with `lw005`. |
| Order | `lw003` comes before the kit input layer `gk004`. The keys stay in the game table `WEAPON_KEYS`. The labels read from that table, so `gk004` can change the source later without a HUD change. |
| Gauges and labels (K1) | Layout (a): the gauges are 28 px high (y 70 to 98), and the HP row stays at y 104. The digit sits inside the gauge, and the letter inside the active button. Both are white, in the bottom-left corner, 4 px from the left and bottom edges, in Courier Prime at 16 px. |
| Drawer highlight (K2) | A drawer opens on the weapon loaded for its energy, otherwise on the first built weapon. Left and Right stop at the ends and skip dimmed weapons. Up and Down do nothing. No key hint. The pointer moves the same highlight, and the highlight stays when the pointer leaves the button. |
| Arrows and Escape (K3) | `player.rs` reads `DrawerState::is_open()`: one read of a public resource, and no new type. While a drawer is open, the arrows give no walk direction, so the player stands as if the keys were released. Escape closes the drawer, and wins over Enter in the same frame. With no drawer open, Escape does nothing until `lw005`. |

## Out of scope

- The kit input layer, rebinding at run time, and gamepads (`gk004`).
- The pause key and the pause dialog (`lw005`).
- The web build (`adr-e11`).

## Steps

Each step ends with the user's play test. Commit only when the user says so.

### K1. Taller energy gauges, then key labels in the HUD bar

**K1a. Taller gauges (the user, 2026-12-09).** Do this first. The label placement for the digits depends on it.

- Today, in art pixels (`hud.rs`): the active buttons fill y 12 to 68. Each gauge is 12 high at y 70, with a click pad of 2 above and below it (68 to 84). The HP row starts at y 104 and is 32 high (to 136). The bar is 160 high. The const asserts under `HP_GAP` keep the bands apart.
- Free space: 84 to 104 (20 px) under the gauges, and 136 to 160 (24 px) under the HP row. If the HP row moves down to y 120 (it then ends at 152, with 8 px below it), the gauge band can use y 70 to 118.
- Check `backgrounds/hud.aseprite` before you choose. The fence art can have lines that line up with the bands.
- **Open questions (ask before code):**
  - The new gauge height, and whether the HP row moves down. Two layouts to show in screenshots: (a) the digit inside the gauge: a gauge of about 24 to 28 px, with the digit over the track at its left end; (b) the digit below the gauge: a gauge of about 18 to 20 px and a row of about 12 px for the digit under it, which uses the space now taken by the hover line and the pad below.
  - Does the 2 px hover line stay below the gauge in layout (b), or does it move? The line uses the pad below the gauge (`game_kit::hud::GaugeStyle`, `hover_height`).
- Change only `GAUGE_HEIGHT`, `GAUGE_TOP` and `HP_TOP` (and the asserts) in `hud.rs`. The kit `gauge` takes its size from `GaugeStyle`, so the kit does not change. Check that a click on the gauge still opens the drawer: `ui_click` in `weapons.md` gives the click positions, and they can move with the new layout.
- Check: `./dev-scripts/shot.sh long-way gauges "wait:0.5" cx= cy= w= h= scale=` on the bar, for each layout.

**K1b. Key labels.** After the user chooses the K1a layout.

- A plain function `key_label(KeyCode) -> &'static str` in `hud.rs` ("Z", "1", and so on). Every label comes from `WEAPON_KEYS`, so a change to the table changes the labels. A unit test covers each key in the table, and a key that has no label.
- One label per active weapon button (Z, X, C, V) and one per gauge (1 to 4). Font: Courier Prime (`art-pipeline.md`), as the drawer labels.
- **Open questions (ask before code):**
  - Where does each letter go? Recommendation: the top-left corner of its active button. The digit goes inside or below the gauge, as the user chose in K1a.
  - Size and colour. It must be readable at the window scale of 1.125 (`camera.rs`). A font size that is not an integer number of window pixels can look soft: compare two sizes in a zoomed screenshot (`./dev-scripts/shot.sh`).
  - Does a label stay on a disabled or blank active button?
- Check: `script long-way "wait:0.5;screenshot:labels;quit" --debug`.

### K2. Highlight and Enter in the drawer

- `DrawerState` gets a highlight index. A plain function moves it, for unit tests: it skips weapons that are not built, and an energy with no weapons has no highlight.
- Left and Right (`just_pressed`) move the highlight. Enter loads the highlighted weapon with the same code path as `load_weapon` (load, log, close). Move the shared part into one function, so the click and the key cannot drift apart.
- The highlighted button uses the hover colour. The mouse and the keyboard share one highlight: a pointer over a button moves the highlight there (last device wins, as `gk004` plans).
- Tests in `weapon_menu.rs` (read `dev-docs/testing.md` first): the move rule in each direction, at each end, past a dimmed weapon, and with no weapons; Enter loads the highlighted weapon into the slot of the open energy; Enter with no drawer open does nothing. Prove each test can fail.
- **Open questions (ask before code):**
  - Which button is highlighted when a drawer opens? Recommendation: the weapon now in that energy's slot, otherwise the first built weapon.
  - At the last button, does Right stop or wrap to the first? Recommendation: stop.
  - Do Up and Down do anything while a drawer is open? Recommendation: nothing.
  - Does the drawer show a key hint (for example "← → Enter")?
- Check: `script long-way "wait:0.5;hold:2:0.1;wait:0.4;hold:right:0.1;wait:0.2;screenshot:highlight;hold:enter:0.1;wait:0.4;screenshot:loaded;quit" --debug`. The blue slot must show the second blue weapon only if it is built.

### K3. Arrows do not walk while a drawer is open, and Escape closes it

- While a drawer is open, `walk_by_keys` and `stop_goal_on_keys` take the arrow direction as zero. Do not stop the systems with a run condition: `walk_one` must still write a still `MoveState`, or the walk animation keeps playing. A click in the game area still closes the drawer and walks the player (`adr-lw31`).
- **Decision to ask (plugin boundary):** how `player.rs` knows that a drawer is open. Recommendation: `weapon_menu.rs` exposes `DrawerState::is_open()`, and the player systems read the resource. It is one read of a public resource, no call into the other plugin. The other choice is a small `ArrowsTaken` resource that the drawer writes, which keeps `player.rs` free of drawer types, at the cost of one more type.
- Escape closes an open drawer. With no drawer open it does nothing for now. Record in `lw005` that its pause key must check the drawer first.
- Edge cases to test: an arrow held when the drawer opens (the player stops, the highlight does not move, because it moves only on `just_pressed`); an arrow still held when the drawer closes (the player walks again); Escape and Enter in the same frame.
- Tests in `player.rs`: an open drawer gives a zero walk and a still `MoveState`, in a later frame than the key press. Prove each test can fail.
- Check: `script long-way "wait:0.5;hold:2:0.1;hold:left:0.5;screenshot:no_walk;hold:escape:0.1;wait:0.3;hold:left:0.5;screenshot:walks;quit" --debug`. Compare the player position in the two shots.

### K4. Gates

- `./dev-scripts/rust.sh lint` and `./dev-scripts/rust.sh test long-way`.
- A full keyboard-only play test by the user: walk, open each drawer, load, cast, close with Escape.
- Say which parts were not seen on screen. Delete the files in `target/screenshots/`.

### K5. Migrate lasting content and close the plan

- `games/long-way/docs/adr.md`: a new `adr-lw45` for the drawer keys (amends `adr-lw31` and `adr-lw38`): why, not how. Add the K1 gauge height and label placement to it (it then also amends `adr-lw34`), or to `adr-lw34` if the user prefers. Update the `ui_click` positions in `weapons.md` and `adr-lw31` if the gauges moved.
- `games/long-way/docs/player.md` and `weapons.md`: the new keys.
- `docs/README.md`, "Controls": Left, Right, Enter and Escape in the drawer, and the labels.
- `games/long-way/docs/ROADMAP.md`: move `lw003` to `dev-docs/ROADMAP-completed.md` (area: Long Way). Move its Escape note into `lw005`. Update the text of `gk004` in `dev-docs/extensions/ROADMAP.md`, which cites `lw003`.
- `dev-docs/bevy/notes.md`: only if a new verified Bevy pattern came up.
- Ask the user before the commit. Then delete this plan.
