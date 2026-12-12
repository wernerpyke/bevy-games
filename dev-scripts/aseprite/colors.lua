-- Report the colours of an RGB .aseprite file per tag, with pixel counts. Read only: the file is never changed.
--
-- Usage (see dev-scripts/aseprite.sh):
--   ./dev-scripts/aseprite.sh colors <file.aseprite> [layer=art] [tags=Idle,Attack] [top=30]
--
--   layer: count only this layer (default: every visible layer, each cel on its own).
--   tags:  comma separated tags to report (default: every tag).
--   top:   list at most this many colours per tag, most used first (default 40).
-- Colours are RRGGBBAA. "edge" counts the pixels of that colour that touch a transparent pixel or the canvas edge
-- (4 neighbours): the outline of the body, where ghosting sits.
local spr = app.sprite
if not spr then
  print("✗ No sprite open")
  return
end
if spr.colorMode ~= ColorMode.RGB then
  print("✗ The file is not in RGB colour mode")
  return
end

local layer_name = app.params["layer"]
local top = tonumber(app.params["top"] or "40")
local wanted = nil
if app.params["tags"] then
  wanted = {}
  for t in string.gmatch(app.params["tags"], "[^,]+") do wanted[t] = true end
end

local function layers()
  local out = {}
  for _, l in ipairs(spr.layers) do
    if (layer_name and l.name == layer_name) or (not layer_name and l.isVisible and not l.isGroup) then
      out[#out + 1] = l
    end
  end
  return out
end

local pc = app.pixelColor
local function hex(px)
  return string.format("%02x%02x%02x%02x", pc.rgbaR(px), pc.rgbaG(px), pc.rgbaB(px), pc.rgbaA(px))
end

local function count_cel(cel, counts, edges)
  local img = cel.image
  local w, h = img.width, img.height
  local ox, oy = cel.position.x, cel.position.y
  local function alpha_at(x, y)
    if x < 0 or y < 0 or x >= w or y >= h then return 0 end
    return pc.rgbaA(img:getPixel(x, y))
  end
  for y = 0, h - 1 do
    for x = 0, w - 1 do
      local px = img:getPixel(x, y)
      if pc.rgbaA(px) > 0 then
        local k = hex(px)
        counts[k] = (counts[k] or 0) + 1
        local cx, cy = ox + x, oy + y
        local at_canvas_edge = cx == 0 or cy == 0 or cx == spr.width - 1 or cy == spr.height - 1
        if at_canvas_edge or alpha_at(x - 1, y) == 0 or alpha_at(x + 1, y) == 0
          or alpha_at(x, y - 1) == 0 or alpha_at(x, y + 1) == 0 then
          edges[k] = (edges[k] or 0) + 1
        end
      end
    end
  end
end

local ls = layers()
if #ls == 0 then
  print("✗ No such layer: " .. tostring(layer_name))
  return
end

for _, tag in ipairs(spr.tags) do
  if not wanted or wanted[tag.name] then
    local counts, edges = {}, {}
    for f = tag.fromFrame.frameNumber, tag.toFrame.frameNumber do
      for _, l in ipairs(ls) do
        local cel = l:cel(f)
        if cel then count_cel(cel, counts, edges) end
      end
    end
    local list, total = {}, 0
    for k, n in pairs(counts) do
      list[#list + 1] = k
      total = total + n
    end
    table.sort(list, function(a, b) return counts[a] > counts[b] end)
    print(string.format("%s: frames %d-%d, %d colours, %d px", tag.name, tag.fromFrame.frameNumber,
      tag.toFrame.frameNumber, #list, total))
    for i = 1, math.min(top, #list) do
      local k = list[i]
      print(string.format("  %s %6d  edge %5d", k, counts[k], edges[k] or 0))
    end
  end
end
