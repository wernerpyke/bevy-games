-- Set the frame duration of the frames in some tags of the open .aseprite file. Without apply=1 it only reports
-- what it would change and writes nothing. Use `check` to read durations.
--
-- Usage (see dev-scripts/aseprite.sh):
--   aseprite -b <file.aseprite> --script-param tags=marker,marker_red --script-param ms=250 \
--     [--script-param apply=1] [--script-param out=<file.aseprite>] --script dev-scripts/aseprite/set_durations.lua
--
--   tags:  comma separated tag names, or "all" for every frame of the file
--   ms:    new duration in milliseconds, for every frame of those tags
--   total: instead of ms: the length of one play of each tag in milliseconds, spread over its frames in whole
--          milliseconds (500 over 6 frames gives 83 83 84 83 83 84). Not with tags=all.
--   apply: 1 saves the file (to out=, default the input file). Anything else is a dry run.
-- A frame in two named tags gets the value of the last of them. A tag name that does not exist is an error.
local spr = app.sprite
if not spr then
  print("✗ No sprite open")
  return
end

local ms = tonumber(app.params["ms"])
local total = tonumber(app.params["total"])
local tag_param = app.params["tags"]
if (not ms) == (not total) or (ms and ms <= 0) or (total and total <= 0) or not tag_param
  or (total and tag_param == "all") then
  print("✗ Usage: set_durations <file> tags=<a,b|all> ms=<milliseconds> | total=<milliseconds> [apply=1] [out=<file>]")
  return
end

local target = {}
if tag_param == "all" then
  for n = 1, #spr.frames do
    target[n] = ms
  end
else
  for name in tag_param:gmatch("[^,]+") do
    local found = false
    for _, tag in ipairs(spr.tags) do
      if tag.name == name then
        found = true
        local first, last = tag.fromFrame.frameNumber, tag.toFrame.frameNumber
        local count = last - first + 1
        for n = first, last do
          if total then
            local i = n - first
            target[n] = (total * (i + 1)) // count - (total * i) // count
          else
            target[n] = ms
          end
        end
        if total and total // count < 1 then
          print(string.format("✗ %s: %d ms is too short for %d frames", name, total, count))
          return
        end
      end
    end
    if not found then
      print("✗ No tag named " .. name)
      return
    end
  end
end

local changed = 0
for n = 1, #spr.frames do
  if target[n] then
    local before = math.floor(spr.frames[n].duration * 1000 + 0.5)
    if before ~= target[n] then
      print(string.format("  frame %d: %d ms -> %d ms", n, before, target[n]))
      spr.frames[n].duration = target[n] / 1000
      changed = changed + 1
    end
  end
end

if changed == 0 then
  print("✓ Nothing to change, every selected frame already has its duration")
  return
end
if app.params["apply"] ~= "1" then
  print(string.format("Dry run: %d frames would change. Add apply=1 to save.", changed))
  return
end
local path = app.params["out"] or spr.filename
spr:saveAs(path)
print(string.format("✓ Set %d frames, saved %s", changed, path))
