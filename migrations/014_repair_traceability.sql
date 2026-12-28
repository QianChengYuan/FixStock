-- 014: 维修过程留痕（附件、时间轴事件、交机验机清单与快照）
CREATE TABLE IF NOT EXISTS repair_attachments (
  id            TEXT PRIMARY KEY,
  order_id      TEXT NOT NULL REFERENCES repair_orders(id) ON DELETE CASCADE,
  stage         TEXT NOT NULL,
  rel_path      TEXT NOT NULL,
  original_name TEXT NOT NULL,
  mime_type     TEXT NOT NULL,
  size_bytes    INTEGER NOT NULL,
  note          TEXT,
  uploaded_by   TEXT REFERENCES users(id),
  uploaded_at   TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_repair_attachment_order ON repair_attachments(order_id, uploaded_at);

CREATE TABLE IF NOT EXISTS repair_events (
  id          TEXT PRIMARY KEY,
  order_id    TEXT NOT NULL REFERENCES repair_orders(id) ON DELETE CASCADE,
  kind        TEXT NOT NULL DEFAULT 'auto',
  action      TEXT NOT NULL,
  content     TEXT NOT NULL,
  operator    TEXT,
  created_at  TEXT NOT NULL,
  voided_at   TEXT,
  voided_by   TEXT
);
CREATE INDEX IF NOT EXISTS idx_repair_event_order ON repair_events(order_id, created_at);

CREATE TABLE IF NOT EXISTS repair_inspections (
  id           TEXT PRIMARY KEY,
  order_id     TEXT NOT NULL UNIQUE REFERENCES repair_orders(id) ON DELETE CASCADE,
  inspector    TEXT,
  inspected_at TEXT,
  result       TEXT NOT NULL DEFAULT '',
  remark       TEXT,
  sealed       INTEGER NOT NULL DEFAULT 0,
  sealed_by    TEXT,
  sealed_at    TEXT,
  updated_at   TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS repair_inspection_items (
  id            TEXT PRIMARY KEY,
  inspection_id TEXT NOT NULL REFERENCES repair_inspections(id) ON DELETE CASCADE,
  item_key      TEXT NOT NULL,
  item_label    TEXT NOT NULL,
  result        TEXT NOT NULL,
  note          TEXT,
  sort_order    INTEGER NOT NULL DEFAULT 0,
  UNIQUE(inspection_id, item_key)
);
CREATE INDEX IF NOT EXISTS idx_inspection_item ON repair_inspection_items(inspection_id, sort_order);