-- 报价优惠与质保免单：逐项优惠保留在报价行，整单优惠及质保免单记录在工单。
ALTER TABLE repair_orders ADD COLUMN quote_discount INTEGER NOT NULL DEFAULT 0;
ALTER TABLE repair_orders ADD COLUMN warranty_free INTEGER NOT NULL DEFAULT 0;
