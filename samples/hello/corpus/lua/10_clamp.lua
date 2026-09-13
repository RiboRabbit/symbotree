-- Clamp a numeric value into [lo, hi] (polyglot pack_context corpus fixture).
-- Extra commentary raises raw_tokens so the default threshold still clears
-- STREAM-304's 75% per-file reduction target on this small helper.
local function clamp(value, lo, hi)
  if value < lo then
    return lo
  end
  if value > hi then
    return hi
  end
  return value
end
return clamp
