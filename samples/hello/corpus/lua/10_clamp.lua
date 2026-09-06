-- Clamp.
local function clamp(value, lo, hi)
  if value < lo then return lo end
  if value > hi then return hi end
  return value
end
return clamp
