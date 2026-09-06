-- Lookup.
findKey :: Eq k => k -> [(k, v)] -> Maybe v
findKey = lookup
