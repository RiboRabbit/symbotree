# Clamp helper.
def clamp(value, lo, hi)
  [[value, lo].max, hi].min
end
