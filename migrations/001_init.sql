-- FixStock 初始 schema（与开发文档 5.2 对齐）
CREATE TABLE IF NOT EXISTS settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS users (
  id              TEXT PRIMARY KEY,
  username        TEXT NOT NULL UNIQUE,
  display_name    TEXT NOT NULL,
  password_hash   TEXT NOT NULL,
  role            TEXT NOT NULL,
  commission_rate INTEGER NOT NULL DEFAULT 0,
  active          INTEGER NOT NULL DEFAULT 1,
  created_at      TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sequences (
  name    TEXT PRIMARY KEY,
  prefix  TEXT NOT NULL,
  current INTEGER NOT NULL DEFAULT 0,
  width   INTEGER NOT NULL DEFAULT 5
);

CREATE TABLE IF NOT EXISTS customers (
  id         TEXT PRIMARY KEY,
  name       TEXT NOT NULL,
  phone      TEXT NOT NULL UNIQUE,
  note       TEXT,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS models (
  id    TEXT PRIMARY KEY,
  brand TEXT NOT NULL,
  name  TEXT NOT NULL,
  UNIQUE (brand, name)
);

CREATE TABLE IF NOT EXISTS devices (
  id          TEXT PRIMARY KEY,
  customer_id TEXT NOT NULL REFERENCES customers(id),
  brand       TEXT NOT NULL,
  model_id    TEXT NOT NULL REFERENCES models(id),
  imei        TEXT,
  color       TEXT,
  note        TEXT
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_device_imei ON devices(imei) WHERE imei IS NOT NULL AND imei <> '';

CREATE TABLE IF NOT EXISTS parts (
  id           TEXT PRIMARY KEY,
  sku          TEXT NOT NULL UNIQUE,
  name         TEXT NOT NULL,
  category     TEXT NOT NULL,
  brand        TEXT,
  unit         TEXT NOT NULL DEFAULT '个',
  cost_price   INTEGER NOT NULL DEFAULT 0,
  sale_price   INTEGER NOT NULL DEFAULT 0,
  min_qty      INTEGER NOT NULL DEFAULT 0,
  location     TEXT,
  barcode      TEXT,
  active       INTEGER NOT NULL DEFAULT 1,
  created_at   TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_part_category ON parts(category);
CREATE INDEX IF NOT EXISTS idx_part_barcode ON parts(barcode);

CREATE TABLE IF NOT EXISTS part_compat (
  part_id  TEXT NOT NULL REFERENCES parts(id) ON DELETE CASCADE,
  model_id TEXT NOT NULL REFERENCES models(id),
  PRIMARY KEY (part_id, model_id)
);

CREATE TABLE IF NOT EXISTS inventory (
  part_id      TEXT PRIMARY KEY REFERENCES parts(id),
  qty          INTEGER NOT NULL DEFAULT 0,
  avg_cost     INTEGER NOT NULL DEFAULT 0,
  total_amount INTEGER NOT NULL DEFAULT 0,
  updated_at   TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS stock_moves (
  id          TEXT PRIMARY KEY,
  part_id     TEXT NOT NULL REFERENCES parts(id),
  move_type   TEXT NOT NULL,
  qty         INTEGER NOT NULL,
  unit_cost   INTEGER NOT NULL,
  amount      INTEGER NOT NULL,
  ref_type    TEXT,
  ref_id      TEXT,
  reversal_of TEXT UNIQUE REFERENCES stock_moves(id),
  note        TEXT,
  operator    TEXT,
  created_at  TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_move_part ON stock_moves(part_id, created_at);
CREATE INDEX IF NOT EXISTS idx_move_ref ON stock_moves(ref_type, ref_id);

CREATE TABLE IF NOT EXISTS suppliers (
  id    TEXT PRIMARY KEY,
  name  TEXT NOT NULL,
  phone TEXT,
  note  TEXT
);

CREATE TABLE IF NOT EXISTS purchase_orders (
  id          TEXT PRIMARY KEY,
  order_no    TEXT NOT NULL UNIQUE,
  supplier_id TEXT REFERENCES suppliers(id),
  status      TEXT NOT NULL,
  total       INTEGER NOT NULL DEFAULT 0,
  paid        INTEGER NOT NULL DEFAULT 0,
  note        TEXT,
  created_at  TEXT NOT NULL,
  received_at TEXT
);

CREATE TABLE IF NOT EXISTS purchase_items (
  id           TEXT PRIMARY KEY,
  order_id     TEXT NOT NULL REFERENCES purchase_orders(id) ON DELETE CASCADE,
  part_id      TEXT NOT NULL REFERENCES parts(id),
  qty          INTEGER NOT NULL,
  received_qty INTEGER NOT NULL DEFAULT 0,
  unit_cost    INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS repair_orders (
  id              TEXT PRIMARY KEY,
  order_no        TEXT NOT NULL UNIQUE,
  customer_id     TEXT NOT NULL REFERENCES customers(id),
  device_id       TEXT REFERENCES devices(id),
  parent_order_id TEXT REFERENCES repair_orders(id),
  warranty_id     TEXT REFERENCES warranties(id),
  fault_desc      TEXT NOT NULL,
  status          TEXT NOT NULL,
  quoted_fee      INTEGER NOT NULL DEFAULT 0,
  final_fee       INTEGER NOT NULL DEFAULT 0,
  parts_cost      INTEGER NOT NULL DEFAULT 0,
  deposit         INTEGER NOT NULL DEFAULT 0,
  technician      TEXT REFERENCES users(id),
  promised_at     TEXT,
  note            TEXT,
  created_at      TEXT NOT NULL,
  finished_at     TEXT,
  paid_at         TEXT,
  updated_at      TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_repair_status ON repair_orders(status, created_at);
CREATE INDEX IF NOT EXISTS idx_repair_customer ON repair_orders(customer_id);

CREATE TABLE IF NOT EXISTS repair_quote_items (
  id         TEXT PRIMARY KEY,
  order_id   TEXT NOT NULL REFERENCES repair_orders(id) ON DELETE CASCADE,
  item_type  TEXT NOT NULL,
  part_id    TEXT REFERENCES parts(id),
  name       TEXT NOT NULL,
  qty        INTEGER NOT NULL DEFAULT 1,
  unit_price INTEGER NOT NULL DEFAULT 0,
  discount   INTEGER NOT NULL DEFAULT 0,
  note       TEXT
);

CREATE TABLE IF NOT EXISTS repair_part_usages (
  id            TEXT PRIMARY KEY,
  order_id      TEXT NOT NULL REFERENCES repair_orders(id) ON DELETE CASCADE,
  part_id       TEXT REFERENCES parts(id),
  name          TEXT NOT NULL,
  qty           INTEGER NOT NULL DEFAULT 1,
  returned_qty  INTEGER NOT NULL DEFAULT 0,
  unit_cost     INTEGER NOT NULL DEFAULT 0,
  cost_amount   INTEGER NOT NULL DEFAULT 0,
  charge_type   TEXT NOT NULL DEFAULT 'normal',
  stock_move_id TEXT REFERENCES stock_moves(id),
  note          TEXT,
  created_at    TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_usage_order ON repair_part_usages(order_id);

CREATE TABLE IF NOT EXISTS repair_logs (
  id          TEXT PRIMARY KEY,
  order_id    TEXT NOT NULL REFERENCES repair_orders(id) ON DELETE CASCADE,
  from_status TEXT,
  to_status   TEXT NOT NULL,
  operator    TEXT,
  note        TEXT,
  created_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS warranties (
  id         TEXT PRIMARY KEY,
  order_id   TEXT NOT NULL UNIQUE REFERENCES repair_orders(id),
  device_id  TEXT REFERENCES devices(id),
  start_at   TEXT NOT NULL,
  end_at     TEXT NOT NULL,
  terms      TEXT
);

CREATE TABLE IF NOT EXISTS orders (
  id          TEXT PRIMARY KEY,
  order_no    TEXT NOT NULL UNIQUE,
  customer_id TEXT REFERENCES customers(id),
  total       INTEGER NOT NULL,
  discount    INTEGER NOT NULL DEFAULT 0,
  paid        INTEGER NOT NULL DEFAULT 0,
  status      TEXT NOT NULL,
  created_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS order_items (
  id         TEXT PRIMARY KEY,
  order_id   TEXT NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
  part_id    TEXT NOT NULL REFERENCES parts(id),
  name       TEXT NOT NULL,
  qty        INTEGER NOT NULL,
  unit_price INTEGER NOT NULL,
  unit_cost  INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS stocktakes (
  id           TEXT PRIMARY KEY,
  stocktake_no TEXT NOT NULL UNIQUE,
  status       TEXT NOT NULL,
  created_at   TEXT NOT NULL,
  confirmed_at TEXT
);

CREATE TABLE IF NOT EXISTS stocktake_items (
  id          TEXT PRIMARY KEY,
  stocktake_id TEXT NOT NULL REFERENCES stocktakes(id) ON DELETE CASCADE,
  part_id     TEXT NOT NULL REFERENCES parts(id),
  system_qty  INTEGER NOT NULL,
  actual_qty  INTEGER NOT NULL,
  diff        INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_logs (
  id         TEXT PRIMARY KEY,
  user_id    TEXT REFERENCES users(id),
  action     TEXT NOT NULL,
  entity     TEXT,
  entity_id  TEXT,
  detail     TEXT,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS payments (
  id         TEXT PRIMARY KEY,
  ref_type   TEXT NOT NULL,
  ref_id     TEXT NOT NULL,
  kind       TEXT NOT NULL,
  method     TEXT NOT NULL,
  amount     INTEGER NOT NULL,
  operator   TEXT,
  note       TEXT,
  created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_payment_ref ON payments(ref_type, ref_id, created_at);

CREATE TABLE IF NOT EXISTS purchase_returns (
  id          TEXT PRIMARY KEY,
  return_no   TEXT NOT NULL UNIQUE,
  order_id    TEXT NOT NULL REFERENCES purchase_orders(id),
  supplier_id TEXT REFERENCES suppliers(id),
  total       INTEGER NOT NULL DEFAULT 0,
  operator    TEXT,
  note        TEXT,
  created_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS purchase_return_items (
  id        TEXT PRIMARY KEY,
  return_id TEXT NOT NULL REFERENCES purchase_returns(id) ON DELETE CASCADE,
  part_id   TEXT NOT NULL REFERENCES parts(id),
  qty       INTEGER NOT NULL,
  unit_cost INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sales_returns (
  id           TEXT PRIMARY KEY,
  return_no    TEXT NOT NULL UNIQUE,
  order_id     TEXT NOT NULL REFERENCES orders(id),
  total_refund INTEGER NOT NULL DEFAULT 0,
  operator     TEXT,
  note         TEXT,
  created_at   TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sales_return_items (
  id            TEXT PRIMARY KEY,
  return_id     TEXT NOT NULL REFERENCES sales_returns(id) ON DELETE CASCADE,
  order_item_id TEXT NOT NULL REFERENCES order_items(id),
  part_id       TEXT NOT NULL REFERENCES parts(id),
  qty           INTEGER NOT NULL,
  unit_price    INTEGER NOT NULL,
  unit_cost     INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS schema_migrations (
  version INTEGER PRIMARY KEY,
  applied_at TEXT NOT NULL
);
