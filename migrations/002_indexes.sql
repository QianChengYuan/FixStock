-- 补充索引（主要索引已在 001_init.sql 中定义）
CREATE INDEX IF NOT EXISTS idx_repair_paid_at ON repair_orders(paid_at);
CREATE INDEX IF NOT EXISTS idx_sale_created ON orders(created_at);
CREATE INDEX IF NOT EXISTS idx_purchase_status ON purchase_orders(status, created_at);
