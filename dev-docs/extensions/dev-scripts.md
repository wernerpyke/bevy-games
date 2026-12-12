# Dev scripts for screenshots and art checks

All scripts take the game, file and sizes as arguments. They never change the input file, except `set_durations` and `rename_tag` with `apply=1`, and `resize` and `canvas`, which always save over the input. Screenshots and grids go in `target/screenshots/`. Delete them after the check (`CLAUDE.md`, "Disk use").

## Zoomed screenshot

`./dev-scripts/shot.sh <game> <name> "<commands>" [map=<map>] [cx= cy= w= h= scale=]`

- Runs `rust.sh script` with `--debug`, adds `screenshot:<name>;quit`, then crops.
- `map`: start in that map (`3` or `3.txt`, as `rust.sh script` takes it).
- `cx`, `cy`: world centre of the crop (y up), the camera centre when left out. `w`, `h`: world size. `scale`: whole-number zoom.
- With each screenshot the script runner logs `screenshot view cam_x= cam_y= px= py= ppu=`: the world camera's centre, its pixel in the image and image pixels per world unit. `shot.sh` passes these to `crop`, which places the crop at `(px, py) + (world - camera) * ppu`, y flipped. So the crop is right when the camera stops at a map edge and with a HUD bar.
- Output: `<name>.png` (whole window) and `<name>_crop.png`.

## Aseprite checks

`./dev-scripts/aseprite.sh <script> <file> [key=value ...]` runs `dev-scripts/aseprite/<script>.lua` with the Aseprite CLI (`ASEPRITE` sets another binary).

| Script | Input | Parameters | Result |
|---|---|---|---|
| `check` | `.aseprite` | `palette=<file>`, `edge=<px>` | Canvas, colour mode, layers, tags (frames, durations), colours outside the palette, bounds and feet row per frame, frames cut off at the edge |
| `frame_grid` | `.aseprite` | `out=`, `tag=` or `frames=a-b`, `cols=`, `scale=`, `gap=` | One PNG grid of the visible layers |
| `sheet_analysis` | sheet `.png` | `frame=WxH` | Bounds and colour count per frame, all colours of the sheet |
| `colors` | `.aseprite` (RGB) | `layer=`, `tags=a,b`, `top=` | Colours per tag (RRGGBBAA) with pixel counts, and how many of each sit on the outline of the body (touch a transparent pixel). Read only |
| `set_durations` | `.aseprite` | `tags=a,b` or `all`, `ms=` or `total=`, `apply=1`, `out=` | Sets the frame duration of those tags: `ms` for every frame, or `total` for one play of each tag, spread over its frames in whole milliseconds (500 over 6 frames gives 83 83 84 83 83 84). A dry run (lists the frames it would change) unless `apply=1`, which saves to `out=` or over the input. Close the file in Aseprite first |
| `rename_tag` | `.aseprite` | `from=`, `to=`, `apply=1`, `out=` | Renames one tag. Refuses a missing or repeated `from` and an existing `to`. A dry run unless `apply=1`, which saves to `out=` or over the input. Close the file in Aseprite first. Rename the tag in the code too |
| `resize` | `.aseprite` | `width=`, `height=` | Resizes the sprite with nearest neighbour (ratio not locked) and saves over the input |
| `canvas` | `.aseprite` | `width=`, `height=`, `bottom=` | Grows the canvas without scaling: art centred horizontally, its bottom `bottom` px above the new bottom edge. Saves over the input. Refuses a smaller size |
| `crop` | `.png` | `out=`, `scale=`, `cx cy w h` with the logged view `cam_x cam_y px py ppu`, or `x y w h` | Cropped and scaled PNG |
| `catalogue` | sheet `.png` | `tile=` (or `tilew tileh`), `out=`, `backdrop=` | `.aseprite` copy of the sheet at 1:1 with column and row rulers and a grid. See `tile-sheet-catalogue.md` |
| `extract_block` | original sheet `.png` | `col row cols rows tile=`, `scale=`, `anchor=bottom\|trunk\|none`, `out=` | One-frame `.aseprite` of that block, anchored in its cell space and scaled. See `tile-sheet-catalogue.md` |
| `remap_colors` | `.aseprite` (RGB) | `map=from:to,...` (RRGGBB to RRGGBB keeps alpha, to RRGGBBAA sets it), `tags=a,b`, `layer=`, `apply=1`, `out=` | Replaces exact colours in every cel, or only in the cels of those tags and that layer (refuses when a selected cel is linked to a frame outside them). A dry run (lists pixel counts per pair and untouched colours) unless `apply=1`. Use before `extend_palette` (`adr-a8`) |
| `simplify_colors` | `.aseprite` (RGB) | `tags=a,b`, `keep=RRGGBB,...`, `layer=`, `alpha=opaque\|<hex steps>`, `cut=<hex>`, `sat=`, `apply=1`, `out=` | Reduces those tags to the kept colours: pixels under `cut` alpha are removed, a coloured pixel goes to the nearest kept colour, a grey to the nearest kept grey, and alpha to opaque or the nearest step. A dry run (colours before and after per tag) unless `apply=1`. Refuses linked cels outside the tags |
| `set_palette` | `.aseprite` (RGB) | `palette=<file>`, `apply=1` | Gives the file the palette of another file without changing a pixel. Refuses (and saves nothing) when a visible colour is not in that palette. A dry run unless `apply=1` |
| `new_sprite` | a palette `.aseprite` | `out=`, `width=`, `height=`, `fill=<palette index>`, `layer=`, `frames=`, `tags=a,b`, `art=<name>` | Makes a new RGB file with that palette, one layer (with `art=`: that layer hidden and filled on every frame, and an empty layer `<name>` above it), optionally filled with one colour, with `frames` empty frames and one tag per frame. Does not overwrite |
| `draw_grids` | a palette `.aseprite` | `grids=<text file>`, `out=`, `size=`, `block=<px per character>`, `backdrop=<palette index>` | Draws small placeholder art from text grids: `key <char>=<index>`, `tag <name>`, `frame <ms>`, then rows of characters. Each frame is centred; `backdrop` adds a hidden layer under the art. Format in the script header. Does not overwrite |
| `draw_button` | a palette `.aseprite` | `out=`, `width=`, `height=`, `outline= face= light= shadow=` (palette indexes), `bevel=`, `disabled=1`, `disabled_face=` | Makes a new RGB file with a plain bevelled button: tags `Up` (raised) and `Down` (pressed), clear corners. `disabled=1` adds tag `Disabled`, a flat frame with no bevel in `disabled_face` (default: the face). Does not overwrite |
| `remove_colors` | `.aseprite` (RGB) | `colors=RRGGBB,...`, `apply=1`, `out=` | Makes every pixel of those exact colours transparent in every cel. A dry run (lists pixel counts) unless `apply=1` |
| `keep_largest_part` | `.aseprite` (RGB) | `apply=1`, `out=` | Clears every part of each cel that is not joined to its largest part (8 way). Removes loose marks. A dry run (the default) lists the pixels. |
| `tagged_stacks` | PNG sheets (a script, not `aseprite.sh`) | `out=`, `frame=WxH`, `sheets=Tag=file.png,...`, `direction=vertical\|horizontal\|auto`, `duration=` | Builds one `.aseprite` from sheets of frames stacked in a column or a row, one tag per sheet, frames unchanged. Run with `aseprite -b --script dev-scripts/aseprite/tagged_stacks.lua`. |

Why Lua and not `aseprite --crop`: the CLI `--crop` gave the wrong region and `--frame-range` is ignored together with `--sheet`.
