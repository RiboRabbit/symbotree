-- Schema fragment retained for fidelity
CREATE TABLE ledger (
    id INTEGER PRIMARY KEY,
    amount NUMERIC NOT NULL,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
