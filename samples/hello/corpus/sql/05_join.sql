SELECT o.id, u.name
FROM orders AS o
JOIN users AS u ON u.id = o.user_id
WHERE o.status = 'open';
