-- Unique values from a list (polyglot pack_context corpus fixture).
-- Extra commentary keeps raw_tokens high enough that the default
-- threshold still clears STREAM-304's 75% per-file reduction target.
local function distinct(items)
  local seen = {}
  local out = {}
  for _, value in ipairs(items) do
    if not seen[value] then
      seen[value] = true
      out[#out + 1] = value
    end
  end
  return out
end
return distinct
