-- Reduce the colours of some tags of an RGB .aseprite file to a few kept colours. Without apply=1 it only reports
-- what it would change and writes nothing.
--
-- Usage (see dev-scripts/aseprite.sh):
--   ./dev-scripts/aseprite.sh simplify_colors <file.aseprite> tags=Attack,Damage keep=000000,ffffff,fd117a \
--     [layer=art] [alpha=opaque|4c,7f,b3,e6,ff] [cut=80] [sat=60] [apply=1] [out=<file>]
--
--   tags:  comma separated tags. Only the cels in their frames change.
--   keep:  the RRGGBB colours to keep. Every pixel ends as one of them.
--   layer: change only the cels of this layer.
--   alpha: opaque (default) makes every kept pixel fully opaque. A list of hex alpha steps rounds each pixel to the
--          nearest step instead.
--   cut:   hex alpha. A pixel below it becomes transparent (default 80, half opaque).
--   sat:   a pixel whose highest and lowest RGB channel differ by more than this is a colour, and goes to the nearest
--          kept colour. Any other pixel is a grey, and goes to the nearest kept grey (a kept colour that is not a
--          colour by the same test); with only black and white kept, that is black below half brightness, otherwise
--          white (default 60). Black and white must be in keep.
local spr = app.sprite
local p = app.params
if not spr or not p["tags"] or not p["keep"] then
  print("✗ Usage: simplify_colors <file.aseprite> tags=<a,b> keep=<RRGGBB,...> [layer=] [alpha=] [cut=] [sat=] [apply=1]")
  return
end
if spr.colorMode ~= ColorMode.RGB then
  print("✗ The file is not in RGB colour mode")
  return
end

local pc = app.pixelColor
local function parse(h)
  return tonumber(h:sub(1, 2), 16), tonumber(h:sub(3, 4), 16), tonumber(h:sub(5, 6), 16)
end

local keep = {}
local has_black, has_white = false, false
for h in string.gmatch(p["keep"], "%x%x%x%x%x%x") do
  local r, g, b = parse(h:lower())
  keep[#keep + 1] = { r = r, g = g, b = b }
  if h:lower() == "000000" then has_black = true end
  if h:lower() == "ffffff" then has_white = true end
end
if not has_black or not has_white then
  print("✗ keep must include 000000 and ffffff")
  return
end

local steps = nil
if p["alpha"] and p["alpha"] ~= "opaque" then
  steps = {}
  for h in string.gmatch(p["alpha"], "%x%x") do steps[#steps + 1] = tonumber(h, 16) end
end
local cut = tonumber(p["cut"] or "80", 16)
local sat = tonumber(p["sat"] or "60")
local layer_name = p["layer"]

local frames, tag_of = {}, {}
for name in string.gmatch(p["tags"], "[^,]+") do
  local found = false
  for _, tag in ipairs(spr.tags) do
    if tag.name == name then
      found = true
      for f = tag.fromFrame.frameNumber, tag.toFrame.frameNumber do
        frames[f] = true
        tag_of[f] = name
      end
    end
  end
  if not found then
    print("✗ No such tag: " .. name)
    return
  end
end

local function selected(cel)
  return frames[cel.frameNumber] and (not layer_name or cel.layer.name == layer_name)
end

local chosen_images = {}
for _, cel in ipairs(spr.cels) do
  if selected(cel) then chosen_images[cel.image.id] = true end
end
for _, cel in ipairs(spr.cels) do
  if not selected(cel) and chosen_images[cel.image.id] then
    print(string.format("✗ Frame %d of layer %s is linked to a selected cel. Unlink it first.", cel.frameNumber,
      cel.layer.name))
    return
  end
end

local function is_colour(r, g, b)
  return math.max(r, g, b) - math.min(r, g, b) > sat
end

local function target_rgb(r, g, b)
  local colour = is_colour(r, g, b)
  local best, best_d = nil, math.huge
  for _, k in ipairs(keep) do
    if colour or not is_colour(k.r, k.g, k.b) then
      local d = (r - k.r) ^ 2 + (g - k.g) ^ 2 + (b - k.b) ^ 2
      if d < best_d then best, best_d = k, d end
    end
  end
  return best.r, best.g, best.b
end

local function target_alpha(a)
  if not steps then return 255 end
  local best, best_d = steps[1], math.huge
  for _, s in ipairs(steps) do
    if math.abs(a - s) < best_d then best, best_d = s, math.abs(a - s) end
  end
  return best
end

local stats = {}
for _, cel in ipairs(spr.cels) do
  if selected(cel) then
    local name = tag_of[cel.frameNumber]
    local s = stats[name] or { before = {}, after = {}, changed = 0, removed = 0 }
    stats[name] = s
    for it in cel.image:pixels() do
      local v = it()
      local a = pc.rgbaA(v)
      if a > 0 then
        local r, g, b = pc.rgbaR(v), pc.rgbaG(v), pc.rgbaB(v)
        s.before[string.format("%02x%02x%02x%02x", r, g, b, a)] = true
        if a < cut then
          s.removed = s.removed + 1
          it(pc.rgba(0, 0, 0, 0))
        else
          local nr, ng, nb = target_rgb(r, g, b)
          local na = target_alpha(a)
          if nr ~= r or ng ~= g or nb ~= b or na ~= a then s.changed = s.changed + 1 end
          s.after[string.format("%02x%02x%02x%02x", nr, ng, nb, na)] = true
          it(pc.rgba(nr, ng, nb, na))
        end
      end
    end
  end
end

for name in string.gmatch(p["tags"], "[^,]+") do
  local s = stats[name]
  if s then
    local nb, after = 0, {}
    for _ in pairs(s.before) do nb = nb + 1 end
    for k in pairs(s.after) do after[#after + 1] = k end
    table.sort(after)
    print(string.format("%s: %d -> %d colours, %d px changed, %d px removed (%s)", name, nb, #after, s.changed,
      s.removed, table.concat(after, " ")))
  end
end

if p["apply"] == "1" then
  local out = p["out"] or spr.filename
  spr:saveAs(out)
  print("✓ saved " .. out)
else
  print("Dry run, nothing written. Add apply=1 to save.")
end
