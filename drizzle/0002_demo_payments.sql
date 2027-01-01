CREATE TABLE IF NOT EXISTS demo_payments (
  id TEXT PRIMARY KEY,
  amount INTEGER NOT NULL,
  expires INTEGER NOT NULL,
  paid INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS demo_expiry ON demo_payments(expires);
