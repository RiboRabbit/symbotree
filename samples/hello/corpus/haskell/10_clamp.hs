-- Clamp.
clamp :: Ord a => a -> a -> a -> a
clamp value lo hi = max lo (min value hi)
