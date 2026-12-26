-- 回收单补充：门店、付款方式、状态与撤销追溯，并关联库存流水和回收支出。
ALTER TABLE recycle_orders ADD COLUMN payment_method_id TEXT REFERENCES payment_methods(id);
ALTER TABLE recycle_orders ADD COLUMN store_id TEXT REFERENCES stores(id);
ALTER TABLE recycle_orders ADD COLUMN status TEXT NOT NULL DEFAULT 'normal';
ALTER TABLE recycle_orders ADD COLUMN expense_id TEXT;
ALTER TABLE recycle_orders ADD COLUMN stock_move_id TEXT;
ALTER TABLE recycle_orders ADD COLUMN reversed_at TEXT;
ALTER TABLE recycle_orders ADD COLUMN reversed_by TEXT REFERENCES users(id);
ALTER TABLE recycle_orders ADD COLUMN reverse_reason TEXT;

-- 历史回收单回填其回收入库流水，用于后续撤销时冲回库存。
UPDATE recycle_orders
SET stock_move_id = (
  SELECT sm.id FROM stock_moves sm
  WHERE sm.ref_type = 'recycle' AND sm.ref_id = recycle_orders.id
    AND sm.move_type = 'IN_RECYCLE' AND sm.reversal_of IS NULL
  ORDER BY sm.created_at LIMIT 1
)
WHERE stock_move_id IS NULL;

-- 回收支出独立成项，回收登记有金额时自动记一笔支出。
INSERT OR IGNORE INTO income_expense_items(id, item_name, item_type)
VALUES ('iei_recycle_expense', '回收支出', 'expense');

CREATE INDEX IF NOT EXISTS idx_recycle_status ON recycle_orders(status, recycle_time);
