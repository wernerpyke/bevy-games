-- Grow the canvas of the open sprite to width x height without scaling, and save it in place.
-- The art is centred horizontally. Its bottom row stays `bottom` px above the new bottom edge (default 0).
--
-- Usage (see dev-scripts/aseprite.sh):
--   aseprite -b <file.aseprite> --script-param width=48 --script-param height=64 [--script-param bottom=4] \
--     --script dev-scripts/aseprite/canvas.lua
local spr = app.sprite
if not spr then
  print("✗ No sprite open")
  return
end

local width = tonumber(app.params["width"])
local height = tonumber(app.params["height"])
local bottom = tonumber(app.params["bottom"] or "0")
if not width or not height then
  print("✗ Pass width and height with --script-param")
  return
end

local old_w, old_h = spr.width, spr.height
if width < old_w or height < old_h + bottom then
  print(string.format("✗ %dx%d (bottom %d) is smaller than the canvas %dx%d", width, height, bottom, old_w, old_h))
  return
end

local left = (width - old_w) // 2
app.command.CanvasSize {
  ui = false,
  left = left,
  right = width - old_w - left,
  top = height - old_h - bottom,
  bottom = bottom,
}
spr:saveAs(spr.filename)
print(string.format("✓ %s %dx%d -> %dx%d", app.fs.fileName(spr.filename), old_w, old_h, spr.width, spr.height))
