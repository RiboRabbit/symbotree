CREATE VIEW open_orders AS
SELECT id, user_id, status
FROM orders
WHERE status = 'open';
