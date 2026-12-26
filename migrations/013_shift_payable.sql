-- 013: 收银日结交接班 + 采购付款流水
CREATE TABLE IF NOT EXISTS cashier_shifts (
  id           TEXT PRIMARY KEY,
  shift_no     TEXT NOT NULL UNIQUE,
  status       TEXT NOT NULL DEFAULT 'open',
  opened_by    TEXT NOT NULL REFERENCES users(id),
  opened_at    TEXT NOT NULL,
  opening_cash INTEGER NOT NULL DEFAULT 0,
  closed_by    TEXT REFERENCES users(id),
  closed_at    TEXT,
  counted_cash INTEGER NOT NULL DEFAULT 0,
  note         TEXT
);
CREATE INDEX IF NOT EXISTS idx_shift_status ON cashier_shifts(status, opened_at);
ALTER TABLE payments ADD COLUMN shift_id TEXT;
CREATE INDEX IF NOT EXISTS idx_payment_shift ON payments(shift_id);

CREATE TABLE IF NOT EXISTS purchase_payments (
  id         TEXT PRIMARY KEY,
  order_id   TEXT NOT NULL REFERENCES purchase_orders(id),
  supplier_id TEXT REFERENCES suppliers(id),
  method     TEXT NOT NULL,
  amount     INTEGER NOT NULL,
  operator   TEXT,
  note       TEXT,
  created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_purchase_payment_order ON purchase_payments(order_id, created_at);
INSERT OR IGNORE INTO sequences(name, prefix, current, width) VALUES('shift', 'SH', 0, 4);
