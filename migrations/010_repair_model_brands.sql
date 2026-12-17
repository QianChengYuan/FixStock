-- 010: 维修机型品牌字典
-- 以前品牌只存在于 models.brand，新增机型时无法选择品牌；
-- 这里登记已有品牌，并允许在尚未录入机型时先创建品牌。
CREATE TABLE IF NOT EXISTS repair_model_brands (
  id         TEXT PRIMARY KEY,
  brand_name TEXT NOT NULL UNIQUE
);

INSERT OR IGNORE INTO repair_model_brands(id, brand_name)
SELECT 'rmb_' || brand, brand
FROM (SELECT DISTINCT brand FROM models WHERE trim(brand) <> '')
ORDER BY brand;
