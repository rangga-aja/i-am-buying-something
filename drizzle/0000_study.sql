CREATE TABLE IF NOT EXISTS observations (
  participant TEXT NOT NULL,
  task TEXT NOT NULL,
  received TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  record TEXT NOT NULL,
  PRIMARY KEY (participant, task)
);
