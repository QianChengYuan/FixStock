-- 009: 按用户导出的完整《维修项目》清单补全维修项目基础资料
-- 数据来源：docs/维修项目_202612170738143814.xls（工作表「维修项目」，102 条）
-- 说明：
--   1) 新增导出中出现的 9 个项目分类；与现有名称相同的分类直接复用，不重复创建。
--   2) 以项目名称去重，只补入库中不存在的 69 个项目，不覆盖用户已有项目。
--   3) 工时费从导出表的元换算为分（×100）；空维修方案存 NULL。
--   4) 回填 007 迁移导入时缺失、而新导出已给出取值的两条旧项目：
--      「不开机」补维修方案「检测」；「解锁」补维修方案「刷机」与工时费 10 元。

INSERT OR IGNORE INTO repair_project_categories(id, category_name) VALUES
  ('rpc_base_11', '信号/有线/无线连接'),
  ('rpc_base_12', '卡槽问题'),
  ('rpc_base_13', '声音问题'),
  ('rpc_base_14', '感应功能问题'),
  ('rpc_base_15', '按键问题'),
  ('rpc_base_16', '掉水'),
  ('rpc_base_17', '有锁'),
  ('rpc_base_18', '电源问题'),
  ('rpc_base_19', '系统故障');

UPDATE repair_projects SET repair_plan = '检测'
WHERE project_name = '不开机' AND (repair_plan IS NULL OR trim(repair_plan) = '');

UPDATE repair_projects SET repair_plan = '刷机', labor_cost = 1000
WHERE project_name = '解锁' AND (repair_plan IS NULL OR trim(repair_plan) = '') AND labor_cost = 0;

-- 补入新导出中尚未入库的项目（按导出表顺序编号 rpr_full_001..）
-- 034｜电源问题｜尾插不充电
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_001', c.id, '尾插不充电', '换尾插', 0
FROM repair_project_categories c
WHERE c.category_name = '电源问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '尾插不充电');

-- 035｜屏幕问题｜外屏破碎
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_002', c.id, '外屏破碎', '更换外屏', 0
FROM repair_project_categories c
WHERE c.category_name = '屏幕问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '外屏破碎');

-- 036｜屏幕问题｜内屏碎（图像不正常）
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_003', c.id, '内屏碎（图像不正常）', '更换屏幕总成', 0
FROM repair_project_categories c
WHERE c.category_name = '屏幕问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '内屏碎（图像不正常）');

-- 037｜声音问题｜麦克风异常
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_004', c.id, '麦克风异常', '更换麦克风或更换排线', 0
FROM repair_project_categories c
WHERE c.category_name = '声音问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '麦克风异常');

-- 038｜有锁｜华为账户锁
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_005', c.id, '华为账户锁', '刷机', 5000
FROM repair_project_categories c
WHERE c.category_name = '有锁'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '华为账户锁');

-- 039｜有锁｜oppo解账户锁
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_006', c.id, 'oppo解账户锁', '刷机', 5000
FROM repair_project_categories c
WHERE c.category_name = '有锁'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = 'oppo解账户锁');

-- 040｜有锁｜客户解锁
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_007', c.id, '客户解锁', '刷机', 3000
FROM repair_project_categories c
WHERE c.category_name = '有锁'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '客户解锁');

-- 041｜掉水｜掉水开机
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_008', c.id, '掉水开机', '清理', 3000
FROM repair_project_categories c
WHERE c.category_name = '掉水'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '掉水开机');

-- 042｜有锁｜华为解锁
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_009', c.id, '华为解锁', '刷机', 2000
FROM repair_project_categories c
WHERE c.category_name = '有锁'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '华为解锁');

-- 043｜有锁｜oppo解帐户锁
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_010', c.id, 'oppo解帐户锁', '刷机', 10000
FROM repair_project_categories c
WHERE c.category_name = '有锁'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = 'oppo解帐户锁');

-- 044｜电源问题｜充不上电
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_011', c.id, '充不上电', '维修主板', 10000
FROM repair_project_categories c
WHERE c.category_name = '电源问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '充不上电');

-- 045｜开关机问题｜无限重启
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_012', c.id, '无限重启', '更换开机按键或开机排线', 0
FROM repair_project_categories c
WHERE c.category_name = '开关机问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '无限重启');

-- 046｜系统故障｜系统故障
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_013', c.id, '系统故障', '重装系统', 3000
FROM repair_project_categories c
WHERE c.category_name = '系统故障'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '系统故障');

-- 047｜开关机问题｜开关机其他问题
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_014', c.id, '开关机其他问题', '检测', 0
FROM repair_project_categories c
WHERE c.category_name = '开关机问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '开关机其他问题');

-- 048｜开关机问题｜无法开机
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_015', c.id, '无法开机', '检测', 0
FROM repair_project_categories c
WHERE c.category_name = '开关机问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '无法开机');

-- 049｜信号/有线/无线连接｜信号其他问题
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_016', c.id, '信号其他问题', '检测', 0
FROM repair_project_categories c
WHERE c.category_name = '信号/有线/无线连接'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '信号其他问题');

-- 050｜声音问题｜听筒无声音
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_017', c.id, '听筒无声音', '更换听筒', 0
FROM repair_project_categories c
WHERE c.category_name = '声音问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '听筒无声音');

-- 051｜声音问题｜声音其他问题
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_018', c.id, '声音其他问题', '检测', 0
FROM repair_project_categories c
WHERE c.category_name = '声音问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '声音其他问题');

-- 052｜系统故障｜定制系统
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_019', c.id, '定制系统', '更改正常系统', 5000
FROM repair_project_categories c
WHERE c.category_name = '系统故障'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '定制系统');

-- 053｜系统故障｜定屏
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_020', c.id, '定屏', '刷机', 3000
FROM repair_project_categories c
WHERE c.category_name = '系统故障'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '定屏');

-- 054｜屏幕问题｜屏幕其他问题
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_021', c.id, '屏幕其他问题', '更换屏幕总成', 0
FROM repair_project_categories c
WHERE c.category_name = '屏幕问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '屏幕其他问题');

-- 055｜信号/有线/无线连接｜手机信号问题/无SIM卡
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_022', c.id, '手机信号问题/无SIM卡', '检测', 0
FROM repair_project_categories c
WHERE c.category_name = '信号/有线/无线连接'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '手机信号问题/无SIM卡');

-- 056｜按键问题｜按键失灵
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_023', c.id, '按键失灵', '清洗或更换', 3000
FROM repair_project_categories c
WHERE c.category_name = '按键问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '按键失灵');

-- 057｜开关机问题｜无故关机
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_024', c.id, '无故关机', '检测', 0
FROM repair_project_categories c
WHERE c.category_name = '开关机问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '无故关机');

-- 058｜卡槽问题｜没有卡槽
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_025', c.id, '没有卡槽', '卡槽', 1000
FROM repair_project_categories c
WHERE c.category_name = '卡槽问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '没有卡槽');

-- 059｜电源问题｜电池其他问题
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_026', c.id, '电池其他问题', '检测', 0
FROM repair_project_categories c
WHERE c.category_name = '电源问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '电池其他问题');

-- 060｜电源问题｜电池续航时间短
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_027', c.id, '电池续航时间短', '更换电池', 0
FROM repair_project_categories c
WHERE c.category_name = '电源问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '电池续航时间短');

-- 061｜按键问题｜电源锁屏开关键
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_028', c.id, '电源锁屏开关键', '更换开关排线', 0
FROM repair_project_categories c
WHERE c.category_name = '按键问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '电源锁屏开关键');

-- 062｜按键问题｜音量键
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_029', c.id, '音量键', '更换音量按键', 0
FROM repair_project_categories c
WHERE c.category_name = '按键问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '音量键');

-- 063｜信号/有线/无线连接｜GPS定位问题
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_030', c.id, 'GPS定位问题', '更换GPS模块', 0
FROM repair_project_categories c
WHERE c.category_name = '信号/有线/无线连接'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = 'GPS定位问题');

-- 064｜按键问题｜Home主屏幕键
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_031', c.id, 'Home主屏幕键', '更换Home键排线', 0
FROM repair_project_categories c
WHERE c.category_name = '按键问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = 'Home主屏幕键');

-- 065｜信号/有线/无线连接｜SIM卡无法识别/无法取出
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_032', c.id, 'SIM卡无法识别/无法取出', '更换SIM卡托', 0
FROM repair_project_categories c
WHERE c.category_name = '信号/有线/无线连接'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = 'SIM卡无法识别/无法取出');

-- 066｜信号/有线/无线连接｜WiFi连接问题
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_033', c.id, 'WiFi连接问题', '更换WIFI模块', 0
FROM repair_project_categories c
WHERE c.category_name = '信号/有线/无线连接'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = 'WiFi连接问题');

-- 067｜其他问题｜usb脱落
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_034', c.id, 'usb脱落', '焊接', 1000
FROM repair_project_categories c
WHERE c.category_name = '其他问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = 'usb脱落');

-- 068｜声音问题｜免提不送话
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_035', c.id, '免提不送话', '更换送麦克风或更换排线', 0
FROM repair_project_categories c
WHERE c.category_name = '声音问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '免提不送话');

-- 069｜其他问题｜其他问题
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_036', c.id, '其他问题', '检测', 0
FROM repair_project_categories c
WHERE c.category_name = '其他问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '其他问题');

-- 070｜摄像头问题｜前置摄像头不弹出
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_037', c.id, '前置摄像头不弹出', '清理或者更换摄像头模组', 0
FROM repair_project_categories c
WHERE c.category_name = '摄像头问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '前置摄像头不弹出');

-- 071｜卡槽问题｜取不出卡
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_038', c.id, '取不出卡', '拆机取', 3000
FROM repair_project_categories c
WHERE c.category_name = '卡槽问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '取不出卡');

-- 072｜屏幕问题｜外屏碎（图像正常）
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_039', c.id, '外屏碎（图像正常）', '更换屏幕总成', 0
FROM repair_project_categories c
WHERE c.category_name = '屏幕问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '外屏碎（图像正常）');

-- 073｜屏幕问题｜屏幕断线
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_040', c.id, '屏幕断线', '飞线', 0
FROM repair_project_categories c
WHERE c.category_name = '屏幕问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '屏幕断线');

-- 074｜屏幕问题｜屏幕碎裂
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_041', c.id, '屏幕碎裂', '更换屏幕总成', 0
FROM repair_project_categories c
WHERE c.category_name = '屏幕问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '屏幕碎裂');

-- 075｜屏幕问题｜屏幕离胶
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_042', c.id, '屏幕离胶', '粘粘', 3000
FROM repair_project_categories c
WHERE c.category_name = '屏幕问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '屏幕离胶');

-- 076｜其他问题｜应用安装
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_043', c.id, '应用安装', '数据迁移', 0
FROM repair_project_categories c
WHERE c.category_name = '其他问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '应用安装');

-- 077｜其他问题｜异常发热
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_044', c.id, '异常发热', '检测', 0
FROM repair_project_categories c
WHERE c.category_name = '其他问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '异常发热');

-- 078｜感应功能问题｜感应功能其他问题
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_045', c.id, '感应功能其他问题', '检测', 0
FROM repair_project_categories c
WHERE c.category_name = '感应功能问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '感应功能其他问题');

-- 079｜感应功能问题｜打电话屏幕不黑
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_046', c.id, '打电话屏幕不黑', '更换距离感应模块', 0
FROM repair_project_categories c
WHERE c.category_name = '感应功能问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '打电话屏幕不黑');

-- 080｜声音问题｜扬声器声音异常
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_047', c.id, '扬声器声音异常', '更换喇叭', 0
FROM repair_project_categories c
WHERE c.category_name = '声音问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '扬声器声音异常');

-- 081｜声音问题｜扬声器外放无声音
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_048', c.id, '扬声器外放无声音', '更换扬声器', 0
FROM repair_project_categories c
WHERE c.category_name = '声音问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '扬声器外放无声音');

-- 082｜其他问题｜指纹问题
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_049', c.id, '指纹问题', '检测', 0
FROM repair_project_categories c
WHERE c.category_name = '其他问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '指纹问题');

-- 083｜摄像头问题｜摄像头有灰
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_050', c.id, '摄像头有灰', '清理', 1000
FROM repair_project_categories c
WHERE c.category_name = '摄像头问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '摄像头有灰');

-- 084｜摄像头问题｜摄像头镜面
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_051', c.id, '摄像头镜面', '更换摄像头', 0
FROM repair_project_categories c
WHERE c.category_name = '摄像头问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '摄像头镜面');

-- 085｜信号/有线/无线连接｜数据线插口问题
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_052', c.id, '数据线插口问题', '更换尾插排线、更换底部软板组件（带振子）', 0
FROM repair_project_categories c
WHERE c.category_name = '信号/有线/无线连接'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '数据线插口问题');

-- 086｜其他问题｜数据迁移
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_053', c.id, '数据迁移', '数据迁移', 0
FROM repair_project_categories c
WHERE c.category_name = '其他问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '数据迁移');

-- 087｜感应功能问题｜无指南针
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_054', c.id, '无指南针', '检测', 0
FROM repair_project_categories c
WHERE c.category_name = '感应功能问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '无指南针');

-- 088｜电源问题｜电池无法充电
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_055', c.id, '电池无法充电', '更换底部软板组件（带振子）', 0
FROM repair_project_categories c
WHERE c.category_name = '电源问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '电池无法充电');

-- 089｜电源问题｜电池膨胀
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_056', c.id, '电池膨胀', '更换电池', 0
FROM repair_project_categories c
WHERE c.category_name = '电源问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '电池膨胀');

-- 090｜系统故障｜系统重启
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_057', c.id, '系统重启', '刷机', 3000
FROM repair_project_categories c
WHERE c.category_name = '系统故障'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '系统重启');

-- 091｜声音问题｜耳机插口
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_058', c.id, '耳机插口', '更换耳机插座', 0
FROM repair_project_categories c
WHERE c.category_name = '声音问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '耳机插口');

-- 092｜屏幕问题｜背光有水
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_059', c.id, '背光有水', '更换背光', 0
FROM repair_project_categories c
WHERE c.category_name = '屏幕问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '背光有水');

-- 093｜感应功能问题｜自动调节亮度失灵
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_060', c.id, '自动调节亮度失灵', '更换光感组件', 0
FROM repair_project_categories c
WHERE c.category_name = '感应功能问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '自动调节亮度失灵');

-- 094｜信号/有线/无线连接｜蓝牙连接问题
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_061', c.id, '蓝牙连接问题', '更换蓝牙组件', 0
FROM repair_project_categories c
WHERE c.category_name = '信号/有线/无线连接'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '蓝牙连接问题');

-- 095｜按键问题｜触摸按键
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_062', c.id, '触摸按键', '更换屏幕总成', 0
FROM repair_project_categories c
WHERE c.category_name = '按键问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '触摸按键');

-- 096｜系统故障｜进rec
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_063', c.id, '进rec', '换音量键', 0
FROM repair_project_categories c
WHERE c.category_name = '系统故障'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '进rec');

-- 097｜其他问题｜进水
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_064', c.id, '进水', '检测', 0
FROM repair_project_categories c
WHERE c.category_name = '其他问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '进水');

-- 098｜感应功能问题｜重力感应失灵
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_065', c.id, '重力感应失灵', '更换重力感应模块', 0
FROM repair_project_categories c
WHERE c.category_name = '感应功能问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '重力感应失灵');

-- 099｜掉水｜重启
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_066', c.id, '重启', '更换芯片', 5000
FROM repair_project_categories c
WHERE c.category_name = '掉水'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '重启');

-- 100｜摄像头问题｜闪光灯问题
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_067', c.id, '闪光灯问题', '检测', 0
FROM repair_project_categories c
WHERE c.category_name = '摄像头问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '闪光灯问题');

-- 101｜其他问题｜震动失灵
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_068', c.id, '震动失灵', '检测', 0
FROM repair_project_categories c
WHERE c.category_name = '其他问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '震动失灵');

-- 102｜声音问题｜麦克风失灵
INSERT INTO repair_projects(id, category_id, project_name, repair_plan, labor_cost)
SELECT 'rpr_full_069', c.id, '麦克风失灵', '更换尾插排线', 0
FROM repair_project_categories c
WHERE c.category_name = '声音问题'
  AND NOT EXISTS (SELECT 1 FROM repair_projects WHERE project_name = '麦克风失灵');
