-- 依据 docs/数据库与数据表设计.md 扩展数据模型（SQLite 适配）
-- 保留现有业务表与字段，补齐设计文档中的字典、分类、门店/仓库、收付款方式、
-- 商品扩展属性、维修项目、回收单、收支、通知模板与操作日志视图。

-- 1) 员工 / 权限
CREATE TABLE IF NOT EXISTS employee_roles (
  id        TEXT PRIMARY KEY,
  role_code TEXT NOT NULL UNIQUE,
  role_name TEXT NOT NULL UNIQUE
);

ALTER TABLE users ADD COLUMN email TEXT;
ALTER TABLE users ADD COLUMN phone TEXT;
ALTER TABLE users ADD COLUMN entry_time TEXT;
ALTER TABLE users ADD COLUMN leave_time TEXT;
ALTER TABLE users ADD COLUMN updated_at TEXT;

-- 2) 客户分类 / 等级
CREATE TABLE IF NOT EXISTS customer_categories (
  id            TEXT PRIMARY KEY,
  category_name TEXT NOT NULL UNIQUE
);

CREATE TABLE IF NOT EXISTS customer_levels (
  id         TEXT PRIMARY KEY,
  level_name TEXT NOT NULL UNIQUE
);

ALTER TABLE customers ADD COLUMN customer_type TEXT REFERENCES customer_categories(id);
ALTER TABLE customers ADD COLUMN level_id TEXT REFERENCES customer_levels(id);
ALTER TABLE customers ADD COLUMN contact_person TEXT;
ALTER TABLE customers ADD COLUMN email TEXT;
ALTER TABLE customers ADD COLUMN address TEXT;

-- 3) 供应商分类
CREATE TABLE IF NOT EXISTS supplier_categories (
  id            TEXT PRIMARY KEY,
  category_name TEXT NOT NULL UNIQUE
);

ALTER TABLE suppliers ADD COLUMN category_id TEXT REFERENCES supplier_categories(id);
ALTER TABLE suppliers ADD COLUMN contact_person TEXT;
ALTER TABLE suppliers ADD COLUMN address TEXT;
ALTER TABLE suppliers ADD COLUMN created_at TEXT;

-- 4) 仓库 / 门店 / 收付款方式
CREATE TABLE IF NOT EXISTS warehouses (
  id             TEXT PRIMARY KEY,
  warehouse_name TEXT NOT NULL UNIQUE,
  location       TEXT NOT NULL DEFAULT '',
  contact_person TEXT,
  phone          TEXT,
  manager_id     TEXT REFERENCES users(id),
  remarks        TEXT,
  created_at     TEXT NOT NULL,
  updated_at     TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS stores (
  id             TEXT PRIMARY KEY,
  store_name     TEXT NOT NULL UNIQUE,
  address        TEXT NOT NULL DEFAULT '',
  contact_number TEXT,
  manager_id     TEXT REFERENCES users(id),
  status         TEXT NOT NULL DEFAULT 'active',
  opening_hours  TEXT,
  closing_hours  TEXT,
  remarks        TEXT,
  created_at     TEXT NOT NULL,
  updated_at     TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS payment_methods (
  id          TEXT PRIMARY KEY,
  method_name TEXT NOT NULL UNIQUE,
  is_default  INTEGER NOT NULL DEFAULT 0,
  is_active   INTEGER NOT NULL DEFAULT 1,
  remarks     TEXT
);

-- 5) 商品(配件)扩展字典与图片
CREATE TABLE IF NOT EXISTS product_categories (
  id            TEXT PRIMARY KEY,
  category_name TEXT NOT NULL UNIQUE
);

CREATE TABLE IF NOT EXISTS product_brands (
  id         TEXT PRIMARY KEY,
  brand_name TEXT NOT NULL UNIQUE
);

CREATE TABLE IF NOT EXISTS product_models (
  id         TEXT PRIMARY KEY,
  model_name TEXT NOT NULL UNIQUE
);

CREATE TABLE IF NOT EXISTS product_specifications (
  id                 TEXT PRIMARY KEY,
  specification_name TEXT NOT NULL UNIQUE
);

CREATE TABLE IF NOT EXISTS product_images (
  id         TEXT PRIMARY KEY,
  product_id TEXT NOT NULL REFERENCES parts(id) ON DELETE CASCADE,
  image_path TEXT NOT NULL
);

ALTER TABLE parts ADD COLUMN model_id TEXT REFERENCES product_models(id);
ALTER TABLE parts ADD COLUMN specification_id TEXT REFERENCES product_specifications(id);
ALTER TABLE parts ADD COLUMN image_path TEXT;
ALTER TABLE parts ADD COLUMN initial_stock INTEGER NOT NULL DEFAULT 0;
ALTER TABLE parts ADD COLUMN expiry_date INTEGER NOT NULL DEFAULT 90;
ALTER TABLE parts ADD COLUMN remarks TEXT;
ALTER TABLE parts ADD COLUMN updated_at TEXT;

CREATE VIEW IF NOT EXISTS product_stocks AS
SELECT part_id AS product_id,
       warehouse_id,
       store_id,
       qty AS stock_quantity,
       stock_status,
       updated_at AS stock_update_time,
       remarks
FROM inventory;

-- 6) 采购扩展字段
ALTER TABLE purchase_orders ADD COLUMN purchaser_id TEXT REFERENCES users(id);
ALTER TABLE purchase_orders ADD COLUMN payment_method_id TEXT REFERENCES payment_methods(id);
ALTER TABLE purchase_orders ADD COLUMN round_off_amount INTEGER NOT NULL DEFAULT 0;
ALTER TABLE purchase_orders ADD COLUMN current_debt INTEGER NOT NULL DEFAULT 0;
ALTER TABLE purchase_orders ADD COLUMN total_debt INTEGER NOT NULL DEFAULT 0;
ALTER TABLE purchase_orders ADD COLUMN payment_status TEXT NOT NULL DEFAULT 'unpaid';
ALTER TABLE purchase_orders ADD COLUMN warehouse_id TEXT REFERENCES warehouses(id);
ALTER TABLE purchase_orders ADD COLUMN store_id TEXT REFERENCES stores(id);
ALTER TABLE purchase_orders ADD COLUMN remarks TEXT;

ALTER TABLE purchase_items ADD COLUMN serial_number TEXT;
ALTER TABLE purchase_items ADD COLUMN remarks TEXT;

CREATE VIEW IF NOT EXISTS product_purchases AS
SELECT pi.id AS id,
       pi.part_id AS product_id,
       po.supplier_id AS supplier_id,
       po.purchaser_id AS purchaser_id,
       pi.unit_cost AS purchase_price,
       pi.qty AS purchase_quantity,
       pi.serial_number AS serial_number,
       po.created_at AS purchase_time,
       po.payment_method_id AS payment_method_id,
       po.total AS total_amount,
       po.round_off_amount AS round_off_amount,
       po.paid AS actual_paid,
       po.current_debt AS current_debt,
       po.total_debt AS total_debt,
       po.payment_status AS payment_status,
       po.warehouse_id AS warehouse_id,
       po.store_id AS store_id,
       COALESCE(po.remarks, po.note) AS remarks
FROM purchase_items pi
JOIN purchase_orders po ON po.id = pi.order_id;

-- 7) 销售扩展字段
ALTER TABLE orders ADD COLUMN salesperson_id TEXT REFERENCES users(id);
ALTER TABLE orders ADD COLUMN payment_method_id TEXT REFERENCES payment_methods(id);
ALTER TABLE orders ADD COLUMN round_off_amount INTEGER NOT NULL DEFAULT 0;
ALTER TABLE orders ADD COLUMN current_debt INTEGER NOT NULL DEFAULT 0;
ALTER TABLE orders ADD COLUMN total_debt INTEGER NOT NULL DEFAULT 0;
ALTER TABLE orders ADD COLUMN payment_status TEXT NOT NULL DEFAULT 'unpaid';
ALTER TABLE orders ADD COLUMN warehouse_id TEXT REFERENCES warehouses(id);
ALTER TABLE orders ADD COLUMN store_id TEXT REFERENCES stores(id);
ALTER TABLE orders ADD COLUMN remarks TEXT;

ALTER TABLE order_items ADD COLUMN serial_number TEXT;

CREATE VIEW IF NOT EXISTS product_sales AS
SELECT oi.id AS id,
       oi.part_id AS product_id,
       o.customer_id AS customer_id,
       o.salesperson_id AS salesperson_id,
       oi.unit_price AS selling_price,
       oi.qty AS sale_quantity,
       oi.serial_number AS serial_number,
       o.created_at AS sale_time,
       o.payment_method_id AS payment_method_id,
       o.total AS amount_due,
       o.round_off_amount AS round_off_amount,
       o.paid AS actual_received,
       o.current_debt AS current_debt,
       o.total_debt AS total_debt,
       o.payment_status AS payment_status,
       o.warehouse_id AS warehouse_id,
       o.store_id AS store_id,
       o.remarks AS remarks
FROM order_items oi
JOIN orders o ON o.id = oi.order_id;

-- 8) 库存扩展字段
ALTER TABLE inventory ADD COLUMN warehouse_id TEXT REFERENCES warehouses(id);
ALTER TABLE inventory ADD COLUMN store_id TEXT REFERENCES stores(id);
ALTER TABLE inventory ADD COLUMN stock_status TEXT NOT NULL DEFAULT 'normal';
ALTER TABLE inventory ADD COLUMN remarks TEXT;

-- 9) 维修项目 / 进度 / 维修单扩展
CREATE TABLE IF NOT EXISTS repair_project_categories (
  id            TEXT PRIMARY KEY,
  category_name TEXT NOT NULL UNIQUE
);

CREATE TABLE IF NOT EXISTS repair_projects (
  id           TEXT PRIMARY KEY,
  category_id  TEXT REFERENCES repair_project_categories(id),
  project_name TEXT NOT NULL,
  repair_plan  TEXT,
  labor_cost   INTEGER NOT NULL DEFAULT 0,
  remarks      TEXT
);

CREATE TABLE IF NOT EXISTS repair_progresses (
  id            TEXT PRIMARY KEY,
  progress_code TEXT NOT NULL UNIQUE,
  progress_name TEXT NOT NULL,
  remarks       TEXT
);

ALTER TABLE repair_orders ADD COLUMN serial_number TEXT;
ALTER TABLE repair_orders ADD COLUMN repair_project_id TEXT REFERENCES repair_projects(id);
ALTER TABLE repair_orders ADD COLUMN remarks TEXT;

CREATE VIEW IF NOT EXISTS repair_order_products AS
SELECT id,
       order_id AS repair_order_id,
       part_id AS product_id,
       qty AS quantity_used
FROM repair_part_usages;

-- 10) 回收单
CREATE TABLE IF NOT EXISTS recycle_orders (
  id            TEXT PRIMARY KEY,
  recycle_no    TEXT NOT NULL UNIQUE,
  customer_id   TEXT REFERENCES customers(id),
  serial_number TEXT,
  product_id    TEXT REFERENCES parts(id),
  quantity      INTEGER NOT NULL DEFAULT 1,
  price         INTEGER NOT NULL DEFAULT 0,
  recycler_id   TEXT REFERENCES users(id),
  recycle_time  TEXT NOT NULL,
  remarks       TEXT
);

-- 11) 收支项目 / 收支流水
CREATE TABLE IF NOT EXISTS income_expense_items (
  id        TEXT PRIMARY KEY,
  item_name TEXT NOT NULL UNIQUE,
  item_type TEXT NOT NULL DEFAULT 'both'
);

CREATE TABLE IF NOT EXISTS income_expenses (
  id                  TEXT PRIMARY KEY,
  income_expense_time TEXT NOT NULL,
  store_id            TEXT REFERENCES stores(id),
  item_id             TEXT REFERENCES income_expense_items(id),
  payment_method_id   TEXT REFERENCES payment_methods(id),
  amount              INTEGER NOT NULL DEFAULT 0,
  type                TEXT NOT NULL,
  operator_id         TEXT REFERENCES users(id),
  remarks             TEXT
);

-- 12) 通知模板
CREATE TABLE IF NOT EXISTS notification_templates (
  id               TEXT PRIMARY KEY,
  template_name    TEXT NOT NULL UNIQUE,
  template_content TEXT NOT NULL,
  remarks          TEXT
);

-- 13) 操作日志视图（对应设计文档 operation_logs，底层为 audit_logs）
CREATE VIEW IF NOT EXISTS operation_logs AS
SELECT id,
       created_at AS operation_time,
       user_id AS operator_id,
       action AS operation_type,
       COALESCE(entity, '') AS operation_module,
       COALESCE(entity_id, '') AS operation_object,
       COALESCE(detail, '') AS operation_content
FROM audit_logs;
