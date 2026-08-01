-- Sample query for symbotree parser fixtures
SELECT u.id, u.name
FROM users AS u
WHERE u.active = TRUE
ORDER BY u.name;
