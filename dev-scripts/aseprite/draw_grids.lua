-- Make a new RGB .aseprite file from text grids, one character per block of pixels, with the palette of the open file.
-- Used to draw small placeholder art (particles, icons) by hand in a text file. Refuses to overwrite an existing file.
--
-- Usage (see dev-scripts/aseprite.sh; the input file is the palette file):
--   ./dev-scripts/aseprite.sh draw_grids games/jet/assets/art/palette.aseprite \
--     grids=<grids.txt> out=<file.aseprite> size=32 block=4 [backdrop=14]
--
--   grids:    the text file (format below, required)
--   out:      file to write (required)
--   size:     square canvas size in pixels (required)
--   block:    pixels per grid character (default 1)
--   backdrop: palette index of a hidden `backdrop` layer under the art (default: none)
--
-- Grid file format, one statement per line; `#` starts a comment line:
--   key <char>=<palette index> ...   colours of the characters ('.' and ' ' are transparent)
--   tag <name>                       the frames that follow belong to this tag (forward)
--   frame <ms>                       starts a frame with this duration; the rows follow
--   <row>                            one row of characters; each frame is centred on the canvas
local palette_spr = app.sprite
local grids_path = app.params["grids"]
local out = app.params["out"]
local size = tonumber(app.params["size"])
local block = tonumber(app.params["block"] or "1")
local backdrop = tonumber(app.params["backdrop"] or "")
if not palette_spr or not grids_path or not out or not size then
  print("✗ Usage: draw_grids <palette.aseprite> grids=<file> out=<file> size=<n> [block=<n>] [backdrop=<index>]")
  return
end
if app.fs.isFile(out) then
  print("✗ " .. out .. " exists, not overwriting")
  return
end
local file = io.open(grids_path, "r")
if not file then
  print("✗ cannot read " .. grids_path)
  return
end

local palette = palette_spr.palettes[1]
local keys = {}
local tags = {}
local frames = {}
local current_tag = nil
for line in file:lines() do
  local trimmed = line:gsub("%s+$", "")
  if trimmed:match("^#") or trimmed == "" then
    -- comment or blank
  elseif trimmed:match("^key ") then
    for char, index in trimmed:gmatch("(%S)=(%d+)") do
      keys[char] = tonumber(index)
    end
  elseif trimmed:match("^tag ") then
    current_tag = { name = trimmed:sub(5), from = #frames + 1 }
    table.insert(tags, current_tag)
  elseif trimmed:match("^frame ") then
    table.insert(frames, { ms = tonumber(trimmed:sub(7)), rows = {} })
    if current_tag then current_tag.to = #frames end
  else
    if #frames == 0 then
      print("✗ a row before the first frame: " .. trimmed)
      return
    end
    table.insert(frames[#frames].rows, trimmed)
  end
end
file:close()
if #frames == 0 then
  print("✗ no frames in " .. grids_path)
  return
end

local function pixel(index)
  local colour = palette:getColor(index)
  return app.pixelColor.rgba(colour.red, colour.green, colour.blue, colour.alpha)
end

local spr = Sprite(size, size, ColorMode.RGB)
spr:setPalette(palette)
for _ = 2, #frames do spr:newEmptyFrame() end
local art = spr.layers[1]
art.name = "art"
if backdrop then
  local back = spr:newLayer()
  back.name = "backdrop"
  back.stackIndex = 1
  back.isVisible = false
  local fill = Image(size, size, ColorMode.RGB)
  fill:clear(pixel(backdrop))
  for i = 1, #frames do spr:newCel(back, spr.frames[i], fill, Point(0, 0)) end
end

for i, frame in ipairs(frames) do
  local rows = frame.rows
  local width = 0
  for _, row in ipairs(rows) do width = math.max(width, #row) end
  local left = (size - width * block) // 2
  local top = (size - #rows * block) // 2
  local image = Image(size, size, ColorMode.RGB)
  for y, row in ipairs(rows) do
    for x = 1, #row do
      local char = row:sub(x, x)
      if char ~= "." and char ~= " " then
        local index = keys[char]
        if not index then
          print("✗ frame " .. i .. ": no key for '" .. char .. "'")
          return
        end
        local value = pixel(index)
        for dy = 0, block - 1 do
          for dx = 0, block - 1 do
            image:drawPixel(left + (x - 1) * block + dx, top + (y - 1) * block + dy, value)
          end
        end
      end
    end
  end
  spr:newCel(art, spr.frames[i], image, Point(0, 0))
  spr.frames[i].duration = frame.ms / 1000
end
for _, tag in ipairs(tags) do
  local t = spr:newTag(tag.from, tag.to)
  t.name = tag.name
end
spr:saveAs(out)
print(string.format("✓ %s: %d frames, %d tags, %dx%d", out, #frames, #tags, size, size))
