-- 依据 docs/数据库与数据表设计.md 初始化基础字典与默认配置
-- 仅补充默认字典/基础数据，并对既有业务数据回填新增字段

-- 角色字典
INSERT OR IGNORE INTO employee_roles(id, role_code, role_name) VALUES
  ('role_admin', 'admin', '管理员'),
  ('role_manager', 'manager', '店长'),
  ('role_clerk', 'clerk', '接单员'),
  ('role_technician', 'technician', '技师'),
  ('role_stock', 'stock', '库管'),
  ('role_purchaser', 'purchaser', '采购员'),
  ('role_sales', 'sales', '销售员');

-- 客户分类 / 等级
INSERT OR IGNORE INTO customer_categories(id, category_name) VALUES
  ('cc_personal', '个人客户'),
  ('cc_enterprise', '企业客户'),
  ('cc_peer', '同行客户');

INSERT OR IGNORE INTO customer_levels(id, level_name) VALUES
  ('cl_normal', '普通客户'),
  ('cl_silver', '银卡客户'),
  ('cl_gold', '金卡客户'),
  ('cl_vip', 'VIP客户');

-- 供应商分类
INSERT OR IGNORE INTO supplier_categories(id, category_name) VALUES
  ('sc_manufacturer', '配件厂商'),
  ('sc_wholesale', '配件批发商'),
  ('sc_logistics', '物流服务'),
  ('sc_other', '其他');

-- 仓库 / 门店
INSERT OR IGNORE INTO warehouses(id, warehouse_name, location, remarks, created_at, updated_at) VALUES
  ('wh_central', '中心仓', '门店后仓', '默认仓库', strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'), strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime')),
  ('wh_backup', '备用仓', '备用储物区', '备用仓库', strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'), strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'));

INSERT OR IGNORE INTO stores(id, store_name, address, contact_number, status, opening_hours, closing_hours, remarks, created_at, updated_at) VALUES
  ('store_main', '总店', '总店地址（请在设置中完善）', '', 'active', '09:00', '21:00', '默认门店', strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'), strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime')),
  ('store_branch', '分店', '分店地址（请在设置中完善）', '', 'inactive', '09:00', '21:00', '备用门店', strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'), strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'));

-- 收付款方式（id 与业务枚举值 cash/wechat/alipay/card 对应）
INSERT OR IGNORE INTO payment_methods(id, method_name, is_default, is_active, remarks) VALUES
  ('cash', '现金', 1, 1, '默认收付款方式'),
  ('wechat', '微信', 0, 1, ''),
  ('alipay', '支付宝', 0, 1, ''),
  ('card', '银行卡', 0, 1, '');

-- 商品(配件)分类 / 品牌 / 型号 / 规格
INSERT OR IGNORE INTO product_categories(id, category_name) VALUES
  ('pc_screen', '屏幕总成'),
  ('pc_battery', '电池'),
  ('pc_camera', '摄像头'),
  ('pc_board', '主板'),
  ('pc_shell', '外壳'),
  ('pc_flex', '排线'),
  ('pc_speaker', '喇叭'),
  ('pc_consumable', '耗材'),
  ('pc_phone', '整机'),
  ('pc_other', '其他');

INSERT OR IGNORE INTO product_categories(id, category_name)
SELECT 'pc_' || TRIM(category), TRIM(category)
FROM parts
WHERE TRIM(COALESCE(category, '')) <> '';

INSERT OR IGNORE INTO product_brands(id, brand_name) VALUES
  ('pb_apple', 'Apple'),
  ('pb_huawei', 'Huawei'),
  ('pb_xiaomi', 'Xiaomi'),
  ('pb_samsung', 'Samsung'),
  ('pb_vivo', 'vivo'),
  ('pb_oppo', 'OPPO'),
  ('pb_honor', '荣耀'),
  ('pb_other', '其他');

INSERT OR IGNORE INTO product_brands(id, brand_name)
SELECT 'pb_' || TRIM(brand), TRIM(brand)
FROM models
WHERE TRIM(COALESCE(brand, '')) <> '';

INSERT OR IGNORE INTO product_brands(id, brand_name)
SELECT 'pb_' || TRIM(brand), TRIM(brand)
FROM parts
WHERE TRIM(COALESCE(brand, '')) <> '';

INSERT OR IGNORE INTO product_models(id, model_name)
SELECT 'pm_' || id, TRIM(brand) || ' ' || TRIM(name)
FROM models;

INSERT OR IGNORE INTO product_specifications(id, specification_name) VALUES
  ('ps_original', '原装'),
  ('ps_domestic', '国产'),
  ('ps_used', '拆机'),
  ('ps_new', '全新'),
  ('ps_generic', '通用'),
  ('ps_64g', '64GB'),
  ('ps_128g', '128GB'),
  ('ps_256g', '256GB'),
  ('ps_512g', '512GB');

-- 维修项目分类 / 常用维修项目（工时费单位：分）
INSERT OR IGNORE INTO repair_project_categories(id, category_name) VALUES
  ('rpc_screen', '屏幕维修'),
  ('rpc_battery', '电池更换'),
  ('rpc_board', '主板维修'),
  ('rpc_water', '进水处理'),
  ('rpc_shell', '外壳/配件更换'),
  ('rpc_software', '系统软件'),
  ('rpc_other', '其他');

INSERT OR IGNORE INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost, remarks) VALUES
  ('rpr_outer_screen', 'rpc_screen', '外屏更换', '分离外屏并压合新外屏，检测触摸与显示', 8000, '人工费参考'),
  ('rpr_lcd', 'rpc_screen', '屏幕总成更换', '拆机更换屏幕总成，检测触摸、显示与亮度', 12000, '人工费参考'),
  ('rpr_battery', 'rpc_battery', '电池更换', '拆机更换电池并检测充放电与健康度', 5000, '人工费参考'),
  ('rpr_charging_port', 'rpc_battery', '尾插/充电口更换', '更换尾插排线并检测充电与数据传输', 6000, '人工费参考'),
  ('rpr_board', 'rpc_board', '主板维修', '检测主板故障点，维修或更换芯片及元件', 15000, '人工费参考'),
  ('rpr_water', 'rpc_water', '进水清洗', '拆机清洗腐蚀区域，检测各功能模块', 8000, '人工费参考'),
  ('rpr_back_cover', 'rpc_shell', '后盖更换', '拆机更换后盖并恢复密封', 4000, '人工费参考'),
  ('rpr_camera', 'rpc_shell', '摄像头更换', '更换前后摄像头并检测成像与对焦', 8000, '人工费参考'),
  ('rpr_speaker', 'rpc_shell', '听筒/喇叭更换', '更换听筒或扬声器并检测通话与音量', 5000, '人工费参考'),
  ('rpr_flash', 'rpc_software', '刷机解锁', '备份数据后刷机、解锁并恢复系统', 5000, '人工费参考'),
  ('rpr_other', 'rpc_other', '其他维修', '按实际检测情况处理', 0, '自定义项目');

-- 常用机型字典补充
INSERT OR IGNORE INTO models(id, brand, name) VALUES
  ('m_apple_11', 'Apple', 'iPhone 11'),
  ('m_apple_14', 'Apple', 'iPhone 14'),
  ('m_apple_15_pro', 'Apple', 'iPhone 15 Pro'),
  ('m_apple_15_pm', 'Apple', 'iPhone 15 Pro Max'),
  ('m_apple_16', 'Apple', 'iPhone 16'),
  ('m_huawei_p60', 'Huawei', 'P60'),
  ('m_huawei_mate60pro', 'Huawei', 'Mate 60 Pro'),
  ('m_huawei_nova10', 'Huawei', 'nova 10'),
  ('m_xiaomi_14pro', 'Xiaomi', 'Xiaomi 14 Pro'),
  ('m_xiaomi_redmik70', 'Xiaomi', 'Redmi K70'),
  ('m_samsung_s24u', 'Samsung', 'Galaxy S24 Ultra'),
  ('m_vivo_x100', 'vivo', 'X100'),
  ('m_oppo_findx7', 'OPPO', 'Find X7'),
  ('m_honor_magic6', '荣耀', 'Magic6');

INSERT OR IGNORE INTO product_models(id, model_name)
SELECT 'pm_' || id, TRIM(brand) || ' ' || TRIM(name)
FROM models;

-- 维修进度字典（与 RepairStatus 枚举值对应）
INSERT OR IGNORE INTO repair_progresses(id, progress_code, progress_name, remarks) VALUES
  ('rp_pending', 'pending', '待检测', '新单/待受理'),
  ('rp_inspect', 'inspect', '检测中', '正在检测故障'),
  ('rp_quoted', 'quoted', '待确认报价', '已报价，等待客户确认'),
  ('rp_repairing', 'repairing', '维修中', '客户已确认，正在维修'),
  ('rp_ready', 'ready', '待取机', '维修完成，等待客户取机'),
  ('rp_done', 'done', '已完成', '已取机并结清'),
  ('rp_cancelled', 'cancelled', '已取消', '客户取消或作废'),
  ('rp_unrepairable', 'unrepairable', '无法修复', '检测后判定无法修复'),
  ('rp_outsourced', 'outsourced', '转寄修', '转交由外部维修');

-- 收支项目
INSERT OR IGNORE INTO income_expense_items(id, item_name, item_type) VALUES
  ('iei_repair', '维修收入', 'income'),
  ('iei_retail', '配件零售', 'income'),
  ('iei_recycle', '回收转售', 'income'),
  ('iei_other_income', '其他收入', 'income'),
  ('iei_purchase', '配件采购', 'expense'),
  ('iei_rent', '房租', 'expense'),
  ('iei_utility', '水电', 'expense'),
  ('iei_salary', '工资', 'expense'),
  ('iei_tool', '设备工具', 'expense'),
  ('iei_other_expense', '其他支出', 'expense');

-- 通知模板
INSERT OR IGNORE INTO notification_templates(id, template_name, template_content, remarks) VALUES
  ('nt_repair_done', '维修完成通知', '{customer_name}您好，您的设备({device})维修单 {order_no} 已完成，应收金额 {amount} 元，请携带取机凭证到店取机。', '工单完成时发送'),
  ('nt_pickup_reminder', '待取机提醒', '{customer_name}您好，您的设备({device})已维修完成，请尽快到 {store_name} 取机，感谢您的信任。', '待取机超过 3 天提醒'),
  ('nt_warranty_reminder', '质保到期提醒', '{customer_name}您好，您的设备({device})维修质保将于 {warranty_end} 到期，如有问题请及时联系我们。', '质保到期前提醒'),
  ('nt_revisit', '客户回访', '{customer_name}您好，感谢您选择 {store_name}，想了解您对本次维修服务的满意度，欢迎提出宝贵建议。', '维修完成后回访');

-- 单号序列补充
INSERT OR IGNORE INTO sequences(name, prefix, current, width) VALUES
  ('repair', 'RP', 0, 5),
  ('purchase', 'PO', 0, 5),
  ('purchase_return', 'PR', 0, 5),
  ('sale', 'SO', 0, 5),
  ('sale_return', 'SR', 0, 5),
  ('stocktake', 'ST', 0, 4),
  ('recycle', 'RC', 0, 5);

-- 默认设置
INSERT OR IGNORE INTO settings(key, value) VALUES
  ('store_name', 'FixStock 手机维修'),
  ('warranty_days', '90'),
  ('warranty_terms', '保修 90 天');

-- 回填既有业务数据的新增字段
UPDATE users
SET entry_time = COALESCE(entry_time, created_at),
    updated_at = COALESCE(updated_at, created_at)
WHERE entry_time IS NULL OR updated_at IS NULL;

UPDATE customers
SET customer_type = COALESCE(customer_type, 'cc_personal'),
    level_id = COALESCE(level_id, 'cl_normal'),
    contact_person = COALESCE(NULLIF(contact_person, ''), name)
WHERE customer_type IS NULL OR level_id IS NULL OR contact_person IS NULL;

UPDATE suppliers
SET category_id = COALESCE(category_id, 'sc_other'),
    created_at = COALESCE(created_at, strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
WHERE category_id IS NULL OR created_at IS NULL;

UPDATE parts
SET initial_stock = COALESCE((SELECT qty FROM inventory WHERE inventory.part_id = parts.id), initial_stock),
    model_id = COALESCE(model_id, (SELECT model_id FROM part_compat WHERE part_compat.part_id = parts.id LIMIT 1)),
    updated_at = COALESCE(updated_at, created_at);

UPDATE inventory
SET warehouse_id = COALESCE(warehouse_id, 'wh_central'),
    store_id = COALESCE(store_id, 'store_main'),
    stock_status = CASE
      WHEN qty <= COALESCE((SELECT min_qty FROM parts WHERE parts.id = inventory.part_id), 0) THEN 'alert'
      ELSE 'normal'
    END;

UPDATE purchase_orders
SET purchaser_id = COALESCE(
      purchaser_id,
      (SELECT id FROM users ORDER BY CASE WHEN role = 'admin' THEN 0 WHEN role = 'stock' THEN 1 ELSE 2 END, created_at LIMIT 1)
    ),
    payment_method_id = COALESCE(payment_method_id, 'cash'),
    warehouse_id = COALESCE(warehouse_id, 'wh_central'),
    store_id = COALESCE(store_id, 'store_main'),
    remarks = COALESCE(remarks, note),
    round_off_amount = COALESCE(round_off_amount, 0),
    current_debt = CASE WHEN paid < total THEN total - paid ELSE 0 END,
    total_debt = CASE WHEN paid < total THEN total - paid ELSE 0 END,
    payment_status = CASE
      WHEN COALESCE(paid, 0) <= 0 AND total > 0 THEN 'unpaid'
      WHEN paid >= total THEN 'paid'
      ELSE 'partial'
    END;

UPDATE orders
SET salesperson_id = COALESCE(
      salesperson_id,
      (SELECT id FROM users ORDER BY CASE WHEN role = 'admin' THEN 0 WHEN role = 'clerk' THEN 1 ELSE 2 END, created_at LIMIT 1)
    ),
    payment_method_id = COALESCE(payment_method_id, 'cash'),
    warehouse_id = COALESCE(warehouse_id, 'wh_central'),
    store_id = COALESCE(store_id, 'store_main'),
    round_off_amount = CASE WHEN COALESCE(round_off_amount, 0) = 0 THEN COALESCE(discount, 0) ELSE round_off_amount END,
    current_debt = CASE WHEN paid < total THEN total - paid ELSE 0 END,
    total_debt = CASE WHEN paid < total THEN total - paid ELSE 0 END,
    payment_status = CASE
      WHEN COALESCE(paid, 0) <= 0 AND total > 0 THEN 'unpaid'
      WHEN paid >= total THEN 'paid'
      ELSE 'partial'
    END;

UPDATE repair_orders
SET serial_number = COALESCE(serial_number, (SELECT imei FROM devices WHERE devices.id = repair_orders.device_id)),
    remarks = COALESCE(remarks, note);
