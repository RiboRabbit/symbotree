-- Classify.
local function kind(n)
  if n > 0 then return "pos" end
  return "neg"
end
return kind
