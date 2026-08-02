SELECT
    id,
    CASE
        WHEN amount < 0 THEN 'debit'
        WHEN amount > 0 THEN 'credit'
        ELSE 'zero' -- balanced
    END AS kind
FROM ledger;
