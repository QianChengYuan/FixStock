-- 基础机型字典；默认管理员由应用运行时创建，不写入固定哈希
INSERT OR IGNORE INTO sequences(name, prefix, current, width) VALUES
  ('repair', 'RP', 0, 5),
  ('purchase', 'PO', 0, 5),
  ('purchase_return', 'PR', 0, 5),
  ('sale', 'SO', 0, 5),
  ('sale_return', 'SR', 0, 5);

INSERT OR IGNORE INTO models(id, brand, name) VALUES
  ('m_apple_13', 'Apple', 'iPhone 13'),
  ('m_apple_12', 'Apple', 'iPhone 12'),
  ('m_apple_15', 'Apple', 'iPhone 15'),
  ('m_huawei_mate60', 'Huawei', 'Mate 60'),
  ('m_xiaomi_14', 'Xiaomi', 'Xiaomi 14');
