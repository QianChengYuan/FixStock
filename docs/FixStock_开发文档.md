

# 手机维修行业进销存系统开发文档

**项目代号**：`FixStock`
**版本**：v1.0
**文档类型**：系统设计与开发文档
**技术栈**：Rust + egui/eframe + SQLite

---

## 目录

1. [项目概述](#1-项目概述)
2. [需求分析](#2-需求分析)
3. [技术选型](#3-技术选型)
4. [系统架构](#4-系统架构)
5. [数据库设计](#5-数据库设计)
6. [功能模块详细设计](#6-功能模块详细设计)
7. [UI/UX 设计](#7-uiux-设计)
8. [关键业务流程与状态机](#8-关键业务流程与状态机)
9. [关键技术实现](#9-关键技术实现)
10. [安全与权限](#10-安全与权限)
11. [测试计划](#11-测试计划)
12. [打包与发布](#12-打包与发布)
13. [开发计划与里程碑](#13-开发计划与里程碑)
14. [风险与演进规划](#14-风险与演进规划)

---

## 1. 项目概述

### 1.1 背景

手机维修门店的日常经营同时涉及**维修工单管理**、**配件库存**、**采购入库**、**零售收银**和**客户与保修管理**。市面上通用进销存软件缺少维修行业特有的"工单—领料—报价—质保"闭环，而维修管理软件又往往不做库存成本核算。本系统面向中小型手机维修门店（单店或 2–5 家连锁），提供一体化桌面解决方案。

### 1.2 目标

| 目标       | 说明                                               |
| ---------- | -------------------------------------------------- |
| 业务闭环   | 从客户报修到完工收款、质保跟踪全流程线上化         |
| 成本可控   | 配件移动加权平均成本核算，工单毛利实时可见         |
| 离线可用   | 本地 SQLite 单文件数据库，断网可营业，支持一键备份 |
| 体验现代   | 深/浅色主题、卡片式布局、键盘优先操作、毫秒级响应  |
| 单文件分发 | 编译为单个可执行文件，无需安装运行时               |

### 1.3 范围

**包含**：维修工单、配件库存、采购、零售、客户与设备档案、保修、报表、用户权限、数据备份。
**不包含**（v1.0）：多门店云端同步、在线支付、电商对接、财务总账（仅导出）。

### 1.4 术语

| 术语         | 含义                                                         |
| ------------ | ------------------------------------------------------------ |
| SKU          | 库存最小单位，如"iPhone 13 屏幕总成（原装）"                 |
| 工单         | 一次维修服务的完整记录                                       |
| 领料         | 工单消耗配件并扣减库存                                       |
| 移动加权平均 | 库存成本核算方法：新成本 =（原库存金额 + 入库金额）/（原数量 + 入库数量） |
| 兼容机型     | 一个 SKU 可适用的多个手机型号                                |

---

## 2. 需求分析

### 2.1 角色

| 角色        | 职责                                 |
| ----------- | ------------------------------------ |
| 店长/管理员 | 全部权限、报表、设置、用户管理、备份 |
| 前台/接单员 | 开单、报价、收款、客户管理           |
| 技师        | 检测、维修、领料、更新工单进度       |
| 库管        | 采购入库、盘点、调拨、库存预警处理   |

### 2.2 核心业务流程

```
客户到店
  │
  ├─→ 快速零售（配件/整机）──→ 收银 ──→ 出库 ──→ 完成
  │
  └─→ 维修报修
        │
        ▼
   [新建工单] 登记客户 + 设备(品牌/型号/IMEI/故障描述)
        │
        ▼
   [检测] 技师填写检测结论 ──→ [报价] 工时费 + 配件明细
        │
        ├─ 客户拒绝 ──→ 工单关闭（未维修）
        ▼
   [客户确认] ──→ [维修中] 领料扣库存（成本入工单）
        │
        ├─ 无法修复 ──→ [转寄修] 或 [关闭]
        ▼
   [完工] ──→ 通知取机 ──→ [收款] ──→ [已取机/完成]
        │
        ▼
   [质保] 生成保修记录（如 90 天）
```

### 2.3 功能需求清单

**F1 维修工单**
- F1.1 工单创建：客户选择/新建、设备登记（品牌与机型从机型字典选择、IMEI/序列号、颜色、外观照片路径——v1.0 仅记录照片路径作为附件，维修前后对比图见 v2.0）、故障描述、附件
- F1.2 状态流转：待检测 → 检测中 → 待确认报价 → 维修中 → 待取机 → 已完成 / 已取消 / 无法修复 / 转寄修
- F1.3 报价明细：独立存储于 `repair_quote_items`，工时费 + 配件费，支持行折扣/整单折扣；定金写入 `payments`（`kind='deposit'`），不改变工单状态
- F1.4 领料与退料：领料记录独立存储于 `repair_part_usages`（不覆盖报价明细），正常领料扣库存并按移动加权成本计入工单；支持"自带件"（不扣库存、成本 0）与"质保免单"（`charge_type`）；支持退料（`IN_REPAIR_RETURN`，按原领料成本回库并冲减 `parts_cost`）
- F1.5 进度日志：每次状态变更记录操作人与时间
- F1.6 打印：维修接机单（客户联）、取机单（含质保条款）
- F1.7 质保：全额收款并完成工单（进入已完成）后生成保修期（默认 90 天，可配置），支持保修期内二次维修免单登记（`charge_type='warranty_free'`）
- F1.8 收款与退款：支持定金、分次收款与混合支付，全部收付款写入 `payments` 流水；累计实收达到 `final_fee` 后才流转为已完成并记录 `paid_at`；取消或退款写 `payments.kind='refund'`（已完成工单退款仅管理员）

**F2 库存管理**
- F2.1 配件档案：SKU 编码、名称、分类、品牌、兼容机型（机型字典多选）、单位、成本（参考最近采购价；库存成本以 `inventory.avg_cost` 为准）、售价、库位、低库存阈值
- F2.2 实时库存查询，按分类/品牌/机型筛选，条码搜索
- F2.3 库存流水（采购入库/工单领料/工单退料/零售出库/零售退货/采购退货/盘点调整/报废），不可修改，仅可冲销：冲销生成 `REVERSE` 反向流水并通过 `reversal_of` 关联原流水
- F2.4 低库存预警与看板提示
- F2.5 盘点：生成盘点单，录入实盘数；确认时以实时库存重算差异并生成调整单，建单快照仅用于提示期间变动
- F2.6 成本核算：移动加权平均，出库成本自动计算；金额统一整数存储（分 / 万分之一元），规则见 5.3

**F3 采购管理**
- F3.1 采购单：供应商、明细、预计到货、状态（草稿/已下单/部分到货/已入库/已取消）
- F3.2 入库：支持一次采购分批到货，按实收数量入库并更新成本
- F3.3 采购退货：按原采购明细生成退货单（`purchase_returns`），可退数量 ≤ 已入库 − 已退；按原采购单价出库冲减库存金额，并记入应付对账
- F3.4 应付记录（可选）

**F4 零售/收银**
- F4.1 快速开单：扫码/搜索加入购物车、数量、折扣（会员价列入 v1.1，v1.0 不实现）
- F4.2 支付与赊账：现金、微信、支付宝、银行卡，支持混合支付；赊账订单不写收款流水（`status='credit'`），支持分次还款（`payments.kind='credit_repay'`），付清后转 `paid`
- F4.3 小票打印、日结汇总（日结按当日 `payments` 收/退流水汇总，见 6.3）
- F4.4 退货/退款/作废：整单或部分退货生成退货单（`sales_returns`），按原销售成本回库（`IN_SALE_RETURN`）并写 `refund` 流水；未付款错误单可作废（`REVERSE` 冲销 `OUT_SALE` 流水恢复库存，订单置 `void`）

**F5 客户与设备**
- F5.1 客户档案：姓名、手机号（唯一）、备注、累计消费
- F5.2 设备档案：与客户关联，品牌与机型从机型字典选择，IMEI 非空时唯一，历史维修记录

**F6 报表**
- F6.1 营收报表：按日/周/月，工单收入 vs 零售收入
- F6.2 毛利报表：工单毛利 = 收费 − 配件成本
- F6.3 技师绩效：工单数、工时费、毛利、提成（提成 = 工时费 × `users.commission_rate / 10000`，不含配件收入；按权限仅可见个人绩效）
- F6.4 库存报表：库存金额、周转、滞销（90 天无出库）
- F6.5 导出 CSV（Excel 可直接打开；原生 xlsx 导出列入 v1.1）

**F7 系统设置**
- F7.1 门店信息（打印抬头、Logo）
- F7.2 用户与角色权限
- F7.3 数据备份/恢复（每日自动备份，保留 7 份；常驻运行也按周期触发）
- F7.4 主题切换、单号前缀、税率（税率仅作为打印/报表展示参数，v1.0 不参与金额计算，含税计算列入 v1.1）

### 2.4 非功能需求

| 类别   | 要求                                                         |
| ------ | ------------------------------------------------------------ |
| 性能   | 10 万条工单/流水下列表首屏渲染 < 100ms；查询 < 200ms；启动 < 1s |
| 可靠性 | 所有写操作事务化；异常退出不损坏数据库（WAL 模式）           |
| 可用性 | 核心操作（开单、领料、收银）≤ 3 次点击；支持全键盘操作       |
| 兼容性 | Windows 10+、macOS 12+、Linux x86_64；窗口最小 1280×800，支持 100%–200% DPI |
| 数据量 | 单店 5 年数据 < 2GB                                          |
| 中文   | 界面全中文，支持中文输入法（IME 正确提交/取消）              |

---

## 3. 技术选型

### 3.1 GUI 框架对比

| 框架              | 渲染模型             | 现代观感           | 表格/表单能力                       | 中文/IME                | 生态成熟度         | 结论                         |
| ----------------- | -------------------- | ------------------ | ----------------------------------- | ----------------------- | ------------------ | ---------------------------- |
| **egui / eframe** | 即时模式             | 高（易自定义主题） | 中上（`egui_extras::TableBuilder`） | 好（加载 CJK 字体即可） | 高，更新活跃       | ✅ **主选**                   |
| iced              | 保留模式（Elm 架构） | 高                 | 中                                  | 好                      | 中，API 变动较多   | 备选                         |
| Slint             | 声明式 DSL           | 高                 | 好                                  | 好                      | 中，商用需注意授权 | 备选                         |
| Tauri + Web       | WebView              | 最高               | 最好                                | 最好                    | 高                 | 需前端技能，包体积大、内存高 |
| GPUI              | GPU 保留模式         | 高                 | 中                                  | 中                      | 早期，文档少       | 观察                         |

**选型理由**：egui 即时模式让"状态即界面"的 CRUD 开发效率极高，无需处理复杂的数据绑定与组件生命周期；主题系统（`Visuals` + `Style`）可完全自定义圆角、间距、配色以达成现代观感；`TableBuilder` 配合虚拟滚动可承载万级数据；单二进制分发，符合门店轻部署需求。

**已知短板与对策**：
- 中文需手动加载字体 → 内置 `assets/fonts/NotoSansSC-Regular.ttf`（静态 glyf 字体，避免 CFF/可变字体的兼容问题），启动时 `FontDefinitions` 以 `Arc<FontData>` 注入。
- 即时模式表格内联编辑体验弱 → 采用"行点击 → 右侧抽屉表单"的编辑模式，而非单元格内联编辑。
- 复杂表单校验 → 自建 `FormState` 校验器，字段级错误提示。

### 3.2 其他依赖

| 用途          | Crate                                         | 说明                                      |
| ------------- | --------------------------------------------- | ----------------------------------------- |
| GUI           | `eframe` / `egui` 0.31                        | 含 `egui_extras`（表格、日期选择、图片）  |
| 图表          | `egui_plot` 0.31                              | 营收趋势；状态分布用柱状图（egui_plot 无内置饼/环图） |
| 数据库        | `rusqlite` + `r2d2_sqlite`（bundled）         | 同步 API 简单，连接池避免占用 UI 线程     |
| 后台任务      | `std::thread` + `std::sync::mpsc`             | 单个后台 DB 线程串行执行，结果经 channel 回传并调用 `ctx.request_repaint()` |
| 序列化        | `serde` / `serde_json`                        | 配置、导出                                |
| 时间          | `chrono`                                      | 本地时区、日期计算                        |
| 金额          | `rust_decimal`                                | 仅用于金额文本解析/格式化；落库为整数（分 / 万分之一元） |
| 密码哈希      | `argon2` + `rand`                             | 用户密码哈希与随机盐                      |
| 日志          | `tracing` + `tracing-subscriber`              | 滚动文件日志                              |
| 单号/ID       | `uuid`                                        | 内部主键用 UUIDv7，业务单号用序列         |
| CSV 导出      | `csv`                                         | 报表导出                                  |
| 打印          | `askama` + `open`                             | HTML 模板渲染后调用系统浏览器/打印命令    |
| 配置          | `figment` 或自写 `settings` 表                | 门店设置存库，用户偏好存配置文件          |
| 图标          | 内置 SVG/字体图标                             | 不引入额外图标 crate                      |

### 3.3 `Cargo.toml` 骨架

> 以下版本与第 7、9 节示例代码按 egui 0.31 API 对齐；实际以 `Cargo.lock` 锁定为准，升级 egui 时需按 release notes 同步校对。

```toml
[package]
name = "fixstock"
version = "1.0.0"
edition = "2021"

[dependencies]
eframe = { version = "0.31", features = ["default", "persistence"] }
egui_extras = { version = "0.31", features = ["datepicker", "image"] }
egui_plot = "0.31"
rusqlite = { version = "0.32", features = ["bundled", "chrono", "serde_json"] }
r2d2 = "0.8"
r2d2_sqlite = "0.25"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
chrono = { version = "0.4", features = ["serde"] }
rust_decimal = { version = "1", features = ["serde"] }
uuid = { version = "1", features = ["v7", "serde"] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
csv = "1"
askama = "0.12"
open = "5"
argon2 = { version = "0.5", features = ["std"] }
rand = "0.8"
anyhow = "1"
thiserror = "1"

[profile.release]
lto = true
codegen-units = 1
strip = true
opt-level = "z"
```

---

## 4. 系统架构

### 4.1 分层架构

```
┌──────────────────────────────────────────────────────────┐
│  表现层 (egui)                                            │
│  App(壳) → 页面(Pages) → 组件(Widgets) → 主题/样式         │
│  状态：UiState（当前页、选中项、弹窗、表单草稿）             │
└───────────────────────┬──────────────────────────────────┘
                        │ Command / Query（消息）
                        ▼
┌──────────────────────────────────────────────────────────┐
│  应用层 (App Services)                                    │
│  RepairService / InventoryService / PurchaseService /    │
│  SaleService / ReportService / AuthService               │
│  职责：事务边界、业务规则校验、单号生成、审计日志             │
└───────────────────────┬──────────────────────────────────┘
                        │ Repository / SQL
                        ▼
┌──────────────────────────────────────────────────────────┐
│  数据访问层 (Repository)                                  │
│  SqlitePool(后台线程) + 各 Repo 结构体                     │
└───────────────────────┬──────────────────────────────────┘
                        ▼
┌──────────────────────────────────────────────────────────┐
│  SQLite (WAL, 外键开启)                                   │
└──────────────────────────────────────────────────────────┘
```

**并发模型**：UI 线程只做渲染与事件分发。所有 DB 调用封装为 `Task`，通过 `std::sync::mpsc::Sender<Task>` 发往**单个后台 DB 线程**串行执行（单写者模型，写操作天然串行化），完成后经 `Receiver<TaskResult>` 回传 UI；后台线程在发送结果后调用 `ctx.request_repaint()` 唤醒 UI，UI 在 `update()` 中排空 `try_recv()` 并更新界面。单店场景不引入 tokio 运行时；若后续出现多终端/多写者，再在事务上启用 `BEGIN IMMEDIATE` 或迁移数据库。

```
UI 线程 ──(Task)──▶ 单后台 DB 线程 ──(SQL/事务)──▶ SQLite
   ▲                                             │
   └────(TaskResult via mpsc + request_repaint)──┘
```

### 4.2 目录结构

```
fixstock/
├── Cargo.toml
├── assets/
│   ├── fonts/NotoSansSC-Regular.ttf
│   ├── icons/            # 图标
│   └── templates/        # 打印模板 HTML
├── migrations/
│   ├── 001_init.sql
│   ├── 002_indexes.sql
│   └── 003_seed.sql
├── src/
│   ├── main.rs           # 启动、日志、数据库初始化、eframe 启动
│   ├── app.rs            # App 结构与 update 主循环
│   ├── theme.rs          # 颜色、字体、间距、圆角、Visuals
│   ├── components/       # 可复用控件
│   │   ├── mod.rs
│   │   ├── sidebar.rs
│   │   ├── topbar.rs
│   │   ├── data_table.rs
│   │   ├── drawer.rs
│   │   ├── modal.rs
│   │   ├── toast.rs
│   │   ├── form.rs       # 表单字段与校验
│   │   ├── stat_card.rs
│   │   └── status_badge.rs
│   ├── pages/
│   │   ├── mod.rs
│   │   ├── dashboard.rs
│   │   ├── repair.rs     # 工单列表 + 详情 + 新建向导
│   │   ├── inventory.rs
│   │   ├── purchase.rs
│   │   ├── sale.rs
│   │   ├── customer.rs
│   │   ├── report.rs
│   │   └── settings.rs
│   ├── domain/           # 领域模型
│   │   ├── mod.rs
│   │   ├── repair.rs
│   │   ├── part.rs
│   │   ├── order.rs
│   │   └── money.rs
│   ├── service/          # 应用服务
│   │   ├── mod.rs
│   │   ├── repair_service.rs
│   │   ├── inventory_service.rs
│   │   ├── purchase_service.rs
│   │   ├── sale_service.rs
│   │   ├── report_service.rs
│   │   └── auth_service.rs
│   ├── repo/             # 数据访问
│   │   ├── mod.rs
│   │   ├── db.rs         # 连接池、迁移执行
│   │   ├── part_repo.rs
│   │   ├── stock_repo.rs
│   │   ├── repair_repo.rs
│   │   ├── order_repo.rs
│   │   └── customer_repo.rs
│   ├── task.rs           # 任务通道、后台 DB 线程
│   ├── print.rs          # 打印模板渲染与调用
│   └── util/
│       ├── seq.rs        # 单号生成
│       ├── export.rs     # CSV 导出
│       └── backup.rs     # 备份/恢复
└── tests/
    ├── service_tests.rs
    └── inventory_cost_tests.rs
```

### 4.3 任务通道设计

```rust
// src/task.rs
pub enum Task {
    QueryParts { keyword: String, page: usize },
    CreateRepairOrder { draft: RepairDraft },
    ConsumeParts { order_id: String, items: Vec<ConsumeItem> },
    // ...
}

pub enum TaskResult {
    PartsLoaded(Vec<PartView>),
    RepairOrderCreated(RepairOrderView),
    Err(String),
}

pub struct Backend {
    tx: std::sync::mpsc::Sender<Task>,
    rx: std::sync::mpsc::Receiver<TaskResult>,
}
```

UI 在 `update()` 中：

```rust
while let Ok(res) = self.backend.rx.try_recv() {
    match res {
        TaskResult::PartsLoaded(v) => self.inventory.rows = v,
        TaskResult::Err(e) => self.toast.error(e),
        _ => {}
    }
}
```

> 注意：后台线程必须在 `send` 成功后调用 `ctx.request_repaint()`（`egui::Context` 为 `Clone + Send`，启动后传克隆给后台线程），否则 UI 空闲时不会进入 `update()`，任务结果会滞留到下一次鼠标/键盘事件。所有任务由单一后台线程串行处理，写事务统一使用 `TransactionBehavior::Immediate`（见 9.4）。

---

## 5. 数据库设计

### 5.1 ER 概览

> 依据 `migrations/001_init.sql`、`002_indexes.sql` 实际 schema 整理；标注 `ON DELETE CASCADE` 的关系表示随主表删除明细，其余外键默认为 `NO ACTION`（通过业务限制删除）。

**客户 / 设备 / 机型**

```
customers 1──n devices (customer_id, NOT NULL)
models    1──n devices (model_id, NOT NULL)
customers 1──n repair_orders (customer_id, NOT NULL)
customers 0..1──n orders (customer_id, 可空：散客零售)
models    n──n parts  via  part_compat(part_id, model_id)  （复合主键；删配件级联删兼容关系）
```

**配件 / 库存**

```
parts 1──1 inventory            (part_id 同时为 PK/FK)
parts 1──n stock_moves          (part_id)
parts 1──n purchase_items / repair_quote_items / repair_part_usages
         / order_items / stocktake_items / purchase_return_items / sales_return_items
stock_moves 1──0..1 stock_moves (reversal_of UNIQUE，自关联：冲销流水 → 原流水)
```

**采购**

```
suppliers 0..1──n purchase_orders (supplier_id，可空)
purchase_orders 1──n purchase_items   (ON DELETE CASCADE)
purchase_orders 1──n purchase_returns (order_id)
purchase_returns 1──n purchase_return_items (ON DELETE CASCADE)
suppliers 0..1──n purchase_returns (supplier_id，可空)
```

**维修 / 质保**

```
repair_orders 1──n repair_quote_items   (报价：工时/配件，ON DELETE CASCADE；part_id 可空)
repair_orders 1──n repair_part_usages   (实际领料/退料，ON DELETE CASCADE；part_id 可空=自带件)
repair_orders 1──n repair_logs          (状态流转日志，ON DELETE CASCADE)
repair_orders 1──0..1 warranties        (warranties.order_id UNIQUE)
warranties    n──0..1 devices           (device_id，可空)
repair_orders 0..1──n repair_orders     (parent_order_id：质保返修关联原工单)
repair_orders n──0..1 warranties        (repair_orders.warranty_id，可空；与 warranties.order_id UNIQUE 互为反向引用)
repair_orders 0..1──n users             (technician → users.id，可空)
stock_moves   0..1──1 repair_part_usages (repair_part_usages.stock_move_id，仅消耗库存的领料写入)
```

**零售 / 退货**

```
orders 1──n order_items              (ON DELETE CASCADE)
orders 1──n sales_returns            (order_id)
sales_returns 1──n sales_return_items (ON DELETE CASCADE)
sales_return_items n──1 order_items  (order_item_id，按原销售行退货)
sales_return_items n──1 parts        (part_id)
```

**盘点 / 审计 / 支付**

```
stocktakes 1──n stocktake_items      (ON DELETE CASCADE；schema 已建表，业务暂未启用)
stocktake_items n──1 parts           (part_id)
users 0..1──n audit_logs             (user_id，可空)
payments n──1 (repair_orders | orders) (多态引用：ref_type = 'repair' | 'sale' + ref_id，无外键约束)
stock_moves 多态引用 ref_type + ref_id → purchase_orders('purchase') / repair_orders('repair')
             / orders('sale') / purchase_returns('purchase_return') / sales_returns('sale_return')
```

**独立字典 / 系统表（无外键）**

```
settings(key, value)            sequences(name, prefix, current, width)
schema_migrations(version)      users（另被 repair_orders.technician、audit_logs.user_id 引用）
```

> 说明：`repair_logs.operator`、`payments.operator`、`stock_moves.operator`、`purchase_returns.operator`、`sales_returns.operator` 为文本快照，不建外键；仅 `repair_orders.technician` 与 `audit_logs.user_id` 真正引用 `users(id)`。

### 5.2 核心表 DDL

```sql
-- 000 基础设置
CREATE TABLE settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE users (
  id            TEXT PRIMARY KEY,
  username      TEXT NOT NULL UNIQUE,
  display_name  TEXT NOT NULL,
  password_hash TEXT NOT NULL,      -- Argon2
  role          TEXT NOT NULL,      -- admin/manager/clerk/technician/stock
  commission_rate INTEGER NOT NULL DEFAULT 0, -- 提成比例，万分比（1000 = 10%）
  active        INTEGER NOT NULL DEFAULT 1,
  created_at    TEXT NOT NULL
);

CREATE TABLE sequences (
  name    TEXT PRIMARY KEY,         -- 'repair', 'purchase', 'purchase_return', 'sale', 'sale_return'
  prefix  TEXT NOT NULL,            -- 'RP'
  current INTEGER NOT NULL DEFAULT 0,
  width   INTEGER NOT NULL DEFAULT 5
);

-- 001 客户与设备
CREATE TABLE customers (
  id         TEXT PRIMARY KEY,
  name       TEXT NOT NULL,
  phone      TEXT NOT NULL UNIQUE, -- 手机号作为客户唯一标识；共用号码场景留待后续改为 (phone,name) 唯一
  note       TEXT,
  created_at TEXT NOT NULL
);

CREATE TABLE models (
  id    TEXT PRIMARY KEY,
  brand TEXT NOT NULL,
  name  TEXT NOT NULL,
  UNIQUE (brand, name)
);

CREATE TABLE devices (
  id          TEXT PRIMARY KEY,
  customer_id TEXT NOT NULL REFERENCES customers(id),
  brand       TEXT NOT NULL,
  model_id    TEXT NOT NULL REFERENCES models(id), -- 机型字典，避免自由文本漂移
  imei        TEXT,
  color       TEXT,
  note        TEXT
);
CREATE UNIQUE INDEX idx_device_imei ON devices(imei) WHERE imei IS NOT NULL AND imei <> '';

-- 002 配件与库存
CREATE TABLE parts (
  id           TEXT PRIMARY KEY,
  sku          TEXT NOT NULL UNIQUE,
  name         TEXT NOT NULL,
  category     TEXT NOT NULL,        -- 屏幕/电池/摄像头/主板/外壳/耗材/整机/其他（整机 v1.0 仅按数量管理，IMEI 级追踪见 v1.1）
  brand        TEXT,
  unit         TEXT NOT NULL DEFAULT '个',
  cost_price   INTEGER NOT NULL DEFAULT 0,   -- 参考成本（分，最近采购价；库存成本以 inventory.avg_cost 为准）
  sale_price   INTEGER NOT NULL DEFAULT 0,   -- 售价（分）
  min_qty      INTEGER NOT NULL DEFAULT 0,
  location     TEXT,                 -- 库位
  barcode      TEXT,
  active       INTEGER NOT NULL DEFAULT 1,
  created_at   TEXT NOT NULL
);
CREATE INDEX idx_part_category ON parts(category);
CREATE INDEX idx_part_barcode ON parts(barcode);

CREATE TABLE part_compat (
  part_id  TEXT NOT NULL REFERENCES parts(id) ON DELETE CASCADE,
  model_id TEXT NOT NULL REFERENCES models(id),
  PRIMARY KEY (part_id, model_id)
);

CREATE TABLE inventory (
  part_id      TEXT PRIMARY KEY REFERENCES parts(id),
  qty          INTEGER NOT NULL DEFAULT 0,
  avg_cost     INTEGER NOT NULL DEFAULT 0,   -- 移动加权均价，单位：万分之一元（1 元 = 10000）
  total_amount INTEGER NOT NULL DEFAULT 0,   -- 库存金额，单位：分（1 元 = 100）
  updated_at   TEXT NOT NULL
);

CREATE TABLE stock_moves (
  id         TEXT PRIMARY KEY,
  part_id    TEXT NOT NULL REFERENCES parts(id),
  move_type  TEXT NOT NULL,          -- IN_PURCHASE/IN_REPAIR_RETURN/IN_SALE_RETURN/OUT_RETURN/OUT_REPAIR/OUT_SALE/OUT_SCRAP/ADJUST/REVERSE
  qty        INTEGER NOT NULL,       -- 正入负出
  unit_cost  INTEGER NOT NULL,       -- 单位成本/参考均价，单位：万分之一元
  amount     INTEGER NOT NULL,       -- 本次移动金额（分），正入负出，与 qty 同号
  ref_type   TEXT,                   -- 'repair'|'purchase'|'purchase_return'|'sale'|'sale_return'|'stocktake'
  ref_id     TEXT,
  reversal_of TEXT UNIQUE REFERENCES stock_moves(id), -- 非空表示本流水为原流水的冲销（move_type=REVERSE）
  note       TEXT,
  operator   TEXT,
  created_at TEXT NOT NULL
);
CREATE INDEX idx_move_part ON stock_moves(part_id, created_at);
CREATE INDEX idx_move_ref ON stock_moves(ref_type, ref_id);

-- 003 采购
CREATE TABLE purchase_orders (
  id          TEXT PRIMARY KEY,
  order_no    TEXT NOT NULL UNIQUE,
  supplier_id TEXT REFERENCES suppliers(id),
  status      TEXT NOT NULL,         -- draft/ordered/partial/received/cancelled
  total       INTEGER NOT NULL DEFAULT 0,   -- 实收金额（分，按实收重算）
  paid        INTEGER NOT NULL DEFAULT 0,   -- 已付金额（分）
  note        TEXT,
  created_at  TEXT NOT NULL,
  received_at TEXT
);

CREATE TABLE purchase_items (
  id         TEXT PRIMARY KEY,
  order_id   TEXT NOT NULL REFERENCES purchase_orders(id) ON DELETE CASCADE,
  part_id    TEXT NOT NULL REFERENCES parts(id),
  qty        INTEGER NOT NULL,
  received_qty INTEGER NOT NULL DEFAULT 0,
  unit_cost  INTEGER NOT NULL               -- 原采购单价（分）
);

CREATE TABLE suppliers (
  id    TEXT PRIMARY KEY,
  name  TEXT NOT NULL,
  phone TEXT,
  note  TEXT
);

-- 004 维修工单
CREATE TABLE repair_orders (
  id           TEXT PRIMARY KEY,
  order_no     TEXT NOT NULL UNIQUE,
  customer_id  TEXT NOT NULL REFERENCES customers(id),
  device_id    TEXT REFERENCES devices(id),
  parent_order_id TEXT REFERENCES repair_orders(id), -- 质保返修单指向原工单
  warranty_id  TEXT REFERENCES warranties(id),       -- 关联原保修记录
  fault_desc   TEXT NOT NULL,
  status       TEXT NOT NULL,        -- pending/inspect/quoted/repairing/ready/done/cancelled/unrepairable/outsourced
  quoted_fee   INTEGER NOT NULL DEFAULT 0,   -- 报价总额（分）
  final_fee    INTEGER NOT NULL DEFAULT 0,   -- 完工结算应收总额（含定金，分）
  parts_cost   INTEGER NOT NULL DEFAULT 0,   -- 领料成本合计（分，= Σ repair_part_usages 未退成本）
  deposit      INTEGER NOT NULL DEFAULT 0,   -- 已收定金累计（分，与 payments 中 deposit 流水一致）
  technician   TEXT REFERENCES users(id),
  promised_at  TEXT,
  note         TEXT,
  created_at   TEXT NOT NULL,
  finished_at  TEXT,                         -- 完工时间（进入待取机）
  paid_at      TEXT,                         -- 收款完成并取机时间（进入已完成，营收归属日按此列）
  updated_at   TEXT NOT NULL
);
CREATE INDEX idx_repair_status ON repair_orders(status, created_at);
CREATE INDEX idx_repair_customer ON repair_orders(customer_id);

-- 报价明细（对客户展示与确认的收费项）
CREATE TABLE repair_quote_items (
  id         TEXT PRIMARY KEY,
  order_id   TEXT NOT NULL REFERENCES repair_orders(id) ON DELETE CASCADE,
  item_type  TEXT NOT NULL,                 -- labor | part
  part_id    TEXT REFERENCES parts(id),
  name       TEXT NOT NULL,
  qty        INTEGER NOT NULL DEFAULT 1,
  unit_price INTEGER NOT NULL DEFAULT 0,    -- 对客户单价（分）
  discount   INTEGER NOT NULL DEFAULT 0,    -- 行折扣（分，正数减价，负数加价）
  note       TEXT
);

-- 实际领料/用料记录（维修中扣减库存，成本入工单）
CREATE TABLE repair_part_usages (
  id            TEXT PRIMARY KEY,
  order_id      TEXT NOT NULL REFERENCES repair_orders(id) ON DELETE CASCADE,
  part_id       TEXT REFERENCES parts(id),  -- 自带件为 NULL
  name          TEXT NOT NULL,
  qty           INTEGER NOT NULL DEFAULT 1,
  returned_qty  INTEGER NOT NULL DEFAULT 0, -- 已退料数量（IN_REPAIR_RETURN）
  unit_cost     INTEGER NOT NULL DEFAULT 0, -- 领料时移动加权均价（万分之一元）
  cost_amount   INTEGER NOT NULL DEFAULT 0, -- 实际计入工单成本（分），取自对应 OUT_REPAIR 流水 amount
  charge_type   TEXT NOT NULL DEFAULT 'normal', -- normal | self_supplied(自带件) | warranty_free(质保免单)
  stock_move_id TEXT REFERENCES stock_moves(id),
  note          TEXT,
  created_at    TEXT NOT NULL
);
CREATE INDEX idx_usage_order ON repair_part_usages(order_id);

CREATE TABLE repair_logs (
  id         TEXT PRIMARY KEY,
  order_id   TEXT NOT NULL REFERENCES repair_orders(id) ON DELETE CASCADE,
  from_status TEXT,
  to_status  TEXT NOT NULL,
  operator   TEXT,
  note       TEXT,
  created_at TEXT NOT NULL
);

CREATE TABLE warranties (
  id         TEXT PRIMARY KEY,
  order_id   TEXT NOT NULL UNIQUE REFERENCES repair_orders(id), -- 一单一条保修
  device_id  TEXT REFERENCES devices(id),
  start_at   TEXT NOT NULL,
  end_at     TEXT NOT NULL,
  terms      TEXT
);

-- 005 零售
CREATE TABLE orders (
  id          TEXT PRIMARY KEY,
  order_no    TEXT NOT NULL UNIQUE,
  customer_id TEXT REFERENCES customers(id),
  total       INTEGER NOT NULL,               -- 应收总额（分）
  discount    INTEGER NOT NULL DEFAULT 0,     -- 折扣（分）
  paid        INTEGER NOT NULL DEFAULT 0,     -- 已收累计（分，含后续赊账还款）
  status      TEXT NOT NULL,                  -- paid/credit/partial_return/returned/void
  created_at  TEXT NOT NULL
);

CREATE TABLE order_items (
  id         TEXT PRIMARY KEY,
  order_id   TEXT NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
  part_id    TEXT NOT NULL REFERENCES parts(id),
  name       TEXT NOT NULL,
  qty        INTEGER NOT NULL,
  unit_price INTEGER NOT NULL,               -- 售价（分）
  unit_cost  INTEGER NOT NULL                -- 出库成本快照（万分之一元）
);

-- 006 盘点与审计
CREATE TABLE stocktakes (
  id         TEXT PRIMARY KEY,
  stocktake_no TEXT NOT NULL UNIQUE,
  status     TEXT NOT NULL,         -- open/confirmed
  created_at TEXT NOT NULL,
  confirmed_at TEXT
);
CREATE TABLE stocktake_items (
  id           TEXT PRIMARY KEY,
  stocktake_id TEXT NOT NULL REFERENCES stocktakes(id) ON DELETE CASCADE,
  part_id      TEXT NOT NULL REFERENCES parts(id),
  system_qty   INTEGER NOT NULL,           -- 建单时库存快照；确认时以实时库存重算 diff
  actual_qty   INTEGER NOT NULL,
  diff         INTEGER NOT NULL
);

CREATE TABLE audit_logs (
  id         TEXT PRIMARY KEY,
  user_id    TEXT REFERENCES users(id),
  action     TEXT NOT NULL,
  entity     TEXT,
  entity_id  TEXT,
  detail     TEXT,
  created_at TEXT NOT NULL
);

-- 007 退货与收付款
CREATE TABLE payments (
  id         TEXT PRIMARY KEY,
  ref_type   TEXT NOT NULL,          -- 'repair' | 'sale'
  ref_id     TEXT NOT NULL,          -- repair_orders.id / orders.id
  kind       TEXT NOT NULL,          -- deposit(定金) | payment(收款) | refund(退款) | credit_repay(赊账还款)
  method     TEXT NOT NULL,          -- cash/wechat/alipay/card
  amount     INTEGER NOT NULL,       -- 金额（分，恒为正；收/退方向由 kind 决定）
  operator   TEXT,
  note       TEXT,                   -- 退款可记录对应退货单号
  created_at TEXT NOT NULL
);
CREATE INDEX idx_payment_ref ON payments(ref_type, ref_id, created_at);

CREATE TABLE purchase_returns (
  id          TEXT PRIMARY KEY,
  return_no   TEXT NOT NULL UNIQUE,
  order_id    TEXT NOT NULL REFERENCES purchase_orders(id),
  supplier_id TEXT REFERENCES suppliers(id),
  total       INTEGER NOT NULL DEFAULT 0,   -- 退货金额（分，= Σ qty × 原采购单价）
  operator    TEXT,
  note        TEXT,
  created_at  TEXT NOT NULL
);

CREATE TABLE purchase_return_items (
  id        TEXT PRIMARY KEY,
  return_id TEXT NOT NULL REFERENCES purchase_returns(id) ON DELETE CASCADE,
  part_id   TEXT NOT NULL REFERENCES parts(id),
  qty       INTEGER NOT NULL,
  unit_cost INTEGER NOT NULL               -- 原采购单价（分）
);

CREATE TABLE sales_returns (
  id           TEXT PRIMARY KEY,
  return_no    TEXT NOT NULL UNIQUE,
  order_id     TEXT NOT NULL REFERENCES orders(id),
  total_refund INTEGER NOT NULL DEFAULT 0,  -- 退货退款金额（分）
  operator     TEXT,
  note         TEXT,
  created_at   TEXT NOT NULL
);

CREATE TABLE sales_return_items (
  id            TEXT PRIMARY KEY,
  return_id     TEXT NOT NULL REFERENCES sales_returns(id) ON DELETE CASCADE,
  order_item_id TEXT NOT NULL REFERENCES order_items(id),
  part_id       TEXT NOT NULL REFERENCES parts(id),
  qty           INTEGER NOT NULL,
  unit_price    INTEGER NOT NULL,           -- 原售价（分）
  unit_cost     INTEGER NOT NULL            -- 原销售成本快照（万分之一元）
);
```

> 时间字段统一以 RFC3339 带偏移字符串存储（如 `2026-12-15T10:30:00+08:00`，`now_str()` 由 `chrono::Local::now().to_rfc3339()` 生成），报表“当日”按门店本地时区归属判定。

### 5.3 成本核算与取整规则

**存储单位约定**（全文一致）：

- 价格与金额（报价、售价、应收、实收、退款、库存金额、流水金额、工单/订单合计）：`INTEGER`，单位为**分**（1 元 = 100）。
- 成本单价与均价（`inventory.avg_cost`、`stock_moves.unit_cost`、`repair_part_usages.unit_cost`、`order_items.unit_cost`）：`INTEGER`，单位为**万分之一元**（1 元 = 10_000，即保留 4 位小数）。
- 舍入规则统一为四舍五入（round half up）；禁止依赖 SQL 的 TEXT→REAL 隐式转换做金额聚合或排序，聚合直接对 `INTEGER` 求和，除法与舍入在 Rust 中完成。
- 不变量：`inventory.total_amount = SUM(stock_moves.amount)` 且 `inventory.qty = SUM(stock_moves.qty)`（按 `part_id`）。

入库（`qty > 0`）：

```
new_qty         = old_qty + qty
in_amount_cents = round_half_up(qty * unit_cost_4dp / 100)   -- 万分之一元 → 分
new_amount      = old_amount + in_amount_cents
new_avg_4dp     = round_half_up(new_amount * 100 / new_qty)  -- 分 → 万分之一元
```

> 采购单价以分存储（`purchase_items.unit_cost`），入库时先换算 `unit_cost_4dp = unit_cost_分 × 100` 再入账，本次入库金额即 `qty * unit_cost_分`（精确到分）。

出库（领料/销售/报废，`qty > 0`）：

```
if qty == old_qty {
    out_cost_cents = old_amount                 -- 清空库存：按剩余金额出库，成本守恒、尾差不丢失
} else {
    out_cost_cents = round_half_up(qty * avg_cost_4dp / 100)
}
new_amount = old_amount - out_cost_cents
new_qty    = old_qty - qty
avg_cost   = 保持不变（qty 归零时 avg_cost 保留、金额归零，避免除零与成本漂移）
```

- 若 `old_amount - out_cost_cents < 0` 视为数据异常并回滚事务，不做钳零吞掉差额。
- 所有库存变更必须在同一事务中完成：`UPDATE inventory` + `INSERT stock_moves`；`stock_moves.amount` 记录本次实际金额（分，与 `qty` 同号），清空库存时 `unit_cost` 仍记录当前均价，`amount` 记录 `-out_cost_cents`，保证账实可追溯。
- 历史 `stock_moves` 不可修改或删除；冲销生成 `REVERSE` 反向流水（`qty/amount` 取反，`reversal_of` 指向原流水，`ref_type/ref_id` 沿用原流水，且 `reversal_of` 唯一约束保证一条流水至多冲销一次）。
- 退货类入库按原单成本处理，不按当前均价：
  - 采购退货（`OUT_RETURN`）：按原 `purchase_items.unit_cost` 扣减数量与金额（`amount = -qty × 原采购单价`），可能轻微改变当前均价；
  - 零售退货（`IN_SALE_RETURN`）：按原 `order_items.unit_cost` 回库；
  - 工单退料（`IN_REPAIR_RETURN`）：按原 `repair_part_usages.unit_cost` 回库，同步减少 `returned_qty` 并冲减该工单 `parts_cost`。

---

## 6. 功能模块详细设计

### 6.1 维修工单服务接口

> 报价行写入 `repair_quote_items`（对客户收费口径），实际领料写入 `repair_part_usages`（成本口径）；费用明细界面展示报价，毛利按 `final_fee − parts_cost` 计算。金额参数统一为分（`i64`）。所有服务方法必须接收 `&AuthContext`（下列签名已显式列出）：服务层据此校验功能权限与行级范围；UI 隐藏按钮仅作体验优化，不作为安全边界。

```rust
pub struct AuthContext {
    pub user_id: String,
    pub role: Role,               // admin/manager/clerk/technician/stock
    pub scope: ReportScope,       // All / DayClose / Technician(user_id) / StockOnly
}
impl AuthContext {
    pub fn require(&self, p: Permission) -> Result<()> { /* 查权限矩阵，拒绝则返回 Forbidden */ }
}

pub struct RepairService { pool: SqlitePool }

impl RepairService {
    pub fn create(&self, auth: &AuthContext, draft: RepairDraft, operator: &str) -> Result<RepairOrder>;
    pub fn update_fault(&self, auth: &AuthContext, id: &str, desc: &str) -> Result<()>;
    pub fn set_quote(&self, auth: &AuthContext, id: &str, items: Vec<QuoteItem>, operator: &str) -> Result<()>;
    pub fn confirm_quote(&self, auth: &AuthContext, id: &str) -> Result<()>;
    pub fn add_deposit(&self, auth: &AuthContext, id: &str, amount: i64, method: PaymentMethod, operator: &str) -> Result<()>;
    pub fn consume_parts(&self, auth: &AuthContext, id: &str, items: Vec<ConsumeItem>, operator: &str) -> Result<()>;
    pub fn return_parts(&self, auth: &AuthContext, id: &str, items: Vec<ReturnItem>, operator: &str) -> Result<()>;
    pub fn finish(&self, auth: &AuthContext, id: &str, final_fee: i64) -> Result<()>;
    pub fn cancel(&self, auth: &AuthContext, id: &str, reason: &str, operator: &str) -> Result<()>;
    pub fn pay(&self, auth: &AuthContext, id: &str, amount: i64, method: PaymentMethod, operator: &str) -> Result<()>;
    pub fn refund(&self, auth: &AuthContext, id: &str, amount: i64, method: PaymentMethod, reason: &str, operator: &str) -> Result<()>;
    pub fn list(&self, auth: &AuthContext, filter: RepairFilter) -> Result<Vec<RepairOrderView>>;
    pub fn detail(&self, auth: &AuthContext, id: &str) -> Result<RepairOrderDetail>;
}
```

**领料事务伪代码**：

```rust
fn consume_parts(&self, auth: &AuthContext, order_id: &str, items: Vec<ConsumeItem>, operator: &str) -> Result<()> {
    auth.require(Permission::ConsumeParts)?;
    let mut conn = self.pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status = repair_repo::load_status(&tx, order_id)?;
    if auth.role == Role::Technician {
        ensure!(repair_repo::technician_of(&tx, order_id)? == auth.user_id, "仅可操作自己的工单");
    }
    ensure!(matches!(status, Status::Quoted | Status::Repairing), "当前状态不可领料");

    let mut total_cost: i64 = 0; // 分
    for it in items {
        let (cost_cents, move_id) = match it.charge_type {
            ChargeType::SelfSupplied => (0, None), // 自带件：不扣库存、成本为 0
            ChargeType::Normal | ChargeType::WarrantyFree => {
                let part_id = it.part_id.as_deref().context("缺少配件")?;
                let (avail_qty, _, _) = stock_repo::load_inventory(&tx, part_id)?;
                ensure!(avail_qty >= it.qty, "库存不足：{}", it.name);
                let (cost, move_id) = stock_repo::apply_out(
                    &tx, part_id, it.qty, MoveType::OutRepair, "repair", order_id, operator)?;
                (cost, Some(move_id))
            }
        };
        repair_repo::insert_usage(&tx, order_id, &it, cost_cents, move_id.as_deref())?;
        total_cost += cost_cents;
    }
    repair_repo::add_parts_cost(&tx, order_id, total_cost)?;
    // 仅在 Quoted → Repairing 时迁移并写日志；Repairing 状态追加领料不重复迁移
    if status == Status::Quoted {
        repair_repo::set_status(&tx, order_id, Status::Repairing, operator, "领料")?;
    }
    tx.commit()?;
    Ok(())
}
```

### 6.2 库存服务

```rust
impl InventoryService {
    pub fn receive_purchase(&self, auth: &AuthContext, po_id: &str, lines: Vec<ReceiveLine>, operator: &str) -> Result<()>;
    pub fn adjust(&self, auth: &AuthContext, part_id: &str, delta: i64, reason: &str, operator: &str) -> Result<()>;
    pub fn confirm_stocktake(&self, auth: &AuthContext, st_id: &str, operator: &str) -> Result<()>;
    pub fn low_stock(&self, auth: &AuthContext) -> Result<Vec<LowStockItem>>;
    pub fn moves(&self, auth: &AuthContext, filter: MoveFilter) -> Result<Vec<StockMoveView>>;
}
```

> `confirm_stocktake` 在同一事务内以确认时的 `inventory.qty` 重算 `diff` 并生成 `ADJUST` 流水；`stocktake_items.system_qty` 仅作为建单快照。若确认时发现盘点期间存在该 SKU 的 `stock_moves`，提示用户复核并重新录入实盘后再确认，避免用过期快照调整库存。

### 6.3 报表计算口径

| 报表             | 口径                                                         |
| ---------------- | ------------------------------------------------------------ |
| 今日营收（权责） | 当日收款完成（`repair_orders.paid_at` 为当日且 `status='done'`）的工单 `final_fee` 合计 + 当日零售净额（当日新开单 `orders.total`（`status != 'void'`）− 当日 `sales_returns.total_refund`） |
| 今日实收（现金） | 当日 `payments` 中 `kind IN ('deposit','payment','credit_repay')` 的 `amount` 合计 − 当日 `kind='refund'` 的 `amount` 合计；按 `method` 拆分即日结汇总 |
| 工单毛利         | `final_fee − parts_cost`（`parts_cost` 为未退料成本合计，分） |
| 技师绩效         | 按 `technician` 分组，统计工单数、工时费、`final_fee`、毛利；提成 = 工时费 × `commission_rate / 10000`（万分比） |
| 库存金额         | `SUM(inventory.total_amount)`（对整数分求和）                |
| 滞销             | 90 天内无 `OUT_*` 流水的 SKU                                 |

> 报表范围由 `AuthContext.scope` 在 SQL 的 `WHERE` 中强制注入：clerk 仅当日日结、technician 仅 `technician = auth.user_id`、stock 仅库存报表；不允许先查全量再在 UI 过滤。

### 6.4 单号生成

```rust
pub fn next_no(tx: &Transaction, name: &str) -> Result<String> {
    let (prefix, current, width) = repo::load_seq(tx, name)?;
    let next = current + 1;
    repo::update_seq(tx, name, next)?;
    Ok(format!("{}{:0width$}", prefix, next))
}
// 例：RP00001 / PO00012 / SO00034
```

### 6.5 收款、退货与作废接口（摘要）

```rust
impl SaleService {
    pub fn create_sale(&self, auth: &AuthContext, items: Vec<SaleItem>, payment: Option<PaymentRequest>,
                       customer_id: Option<&str>, operator: &str) -> Result<Order>;
    pub fn repay_credit(&self, auth: &AuthContext, order_id: &str, amount: i64, method: PaymentMethod,
                        operator: &str) -> Result<()>;
    pub fn return_sale(&self, auth: &AuthContext, order_id: &str, lines: Vec<ReturnSaleLine>,
                       refund_method: PaymentMethod, operator: &str) -> Result<SaleReturn>;
    pub fn void_sale(&self, auth: &AuthContext, order_id: &str, reason: &str, operator: &str) -> Result<()>;
}

impl PurchaseService {
    pub fn receive(&self, auth: &AuthContext, po_id: &str, lines: Vec<ReceiveLine>, operator: &str) -> Result<()>;
    pub fn return_purchase(&self, auth: &AuthContext, po_id: &str, lines: Vec<ReturnPurchaseLine>,
                           operator: &str) -> Result<PurchaseReturn>;
}
```

**统一规则**：

- 所有收付款统一写 `payments`（金额单位分、恒为正）：维修单 `ref_type='repair'`，零售单 `ref_type='sale'`；赊账开单不写收款流水，还款写 `credit_repay` 并累加 `orders.paid`（支付不足总额的差额自动挂账，`status='credit'`），付清后置 `paid`。
- 维修收款：累计实收 = Σ(`deposit` + `payment`) − Σ`refund`；首次达到或超过 `final_fee` 时置 `status='done'`、写 `paid_at` 并生成保修记录；定金收款不改变工单状态。
- 维修退款：未完成工单取消时已收款项必须全额退款并写 `refund` 流水；已完成工单退款仅管理员可操作并记审计（不自动恢复库存）。
- 维修退料：仅对 `OUT_REPAIR` 领料记录退料，`qty ≤ qty − returned_qty`；按原领料成本写 `IN_REPAIR_RETURN` 回库，减少 `returned_qty` 并冲减 `parts_cost`；取消工单前存在未退料记录时阻断并提示先退料。
- 零售退货：`qty ≤ 原明细数量 − 已退数量`，按原售价计算 `total_refund`，按原销售成本写 `IN_SALE_RETURN` 回库，写 `refund` 流水并冲减 `orders.paid`；全退置 `returned`，部分退货置 `partial_return`。
- 零售作废：仅允许 `status='credit'` 且 `paid=0` 的订单或尚未收款的错误单；对 `OUT_SALE` 流水逐条生成 `REVERSE` 冲销恢复库存，订单置 `void`，不产生退款流水。
- 采购退货：`qty ≤ 对应采购明细 received_qty − 已退数量`；按原采购单价写 `OUT_RETURN` 出库并生成采购退货单。

---

## 7. UI/UX 设计

### 7.1 设计语言

| 项     | 规范                                                         |
| ------ | ------------------------------------------------------------ |
| 风格   | 现代扁平 + 轻拟物；大圆角、柔和阴影、留白充足                |
| 主色   | 蓝 `#2563EB`（浅色）/ `#60A5FA`（深色）                      |
| 语义色 | 成功 `#16A34A`、警告 `#F59E0B`、危险 `#DC2626`、信息 `#0EA5E9` |
| 中性色 | 浅色：背景 `#F8FAFC`、卡片 `#FFFFFF`、边框 `#E2E8F0`、文字 `#0F172A` / 次要 `#64748B`；深色：背景 `#0F172A`、卡片 `#1E293B`、边框 `#334155`、文字 `#F1F5F9` / 次要 `#94A3B8` |
| 圆角   | 卡片 12px，按钮/输入框 8px，徽章 999px                       |
| 间距   | 4 的倍数：4/8/12/16/24/32；页面内边距 24                     |
| 字号   | 标题 20/16，正文 14，辅助 12，数字等宽                       |
| 动效   | 弹窗/抽屉 150ms ease-out；hover 背景过渡 100ms               |
| 图标   | 线性图标，16/20px，与文字间距 6px                            |

### 7.2 全局布局

```
┌───────────────────────────────────────────────────────────────────────┐
│ ⬛ FixStock    🔍 全局搜索(Ctrl+K)          🔔 3  🌙  👤 张店长 ▾      │ 56px 顶栏
├──────────┬────────────────────────────────────────────────────────────┤
│ 📊 工作台 │  页面标题                        [次要操作] [主操作按钮]     │
│ 🔧 工单   │ ┌──────────────────────────────────────────────────────┐ │
│ 📦 库存   │ │                                                      │ │
│ 🛒 采购   │ │                  内容区（卡片/表格/图表）              │ │
│ 💰 收银   │ │                                                      │ │
│ 👥 客户   │ │                                                      │ │
│ 📈 报表   │ │                                                      │ │
│ ⚙️ 设置   │ └──────────────────────────────────────────────────────┘ │
│          │                                                      │
│ [折叠]    │  状态栏：数据库已连接 · 上次备份 10:00 · v1.0.0           │ 28px
└──────────┴────────────────────────────────────────────────────────────┘
  220px（可折叠至 64px）
```

- 顶栏固定 56px，左侧 Logo + 全局搜索，右侧通知/主题/用户菜单。
- 侧边栏 220px，选中项为主色浅底 + 主色文字 + 左侧 3px 指示条；折叠后仅图标。
- 内容区可滚动，最大宽度不限，卡片式分区。
- 右侧抽屉宽 420px，用于详情/表单编辑，带遮罩。
- 全局 Toast 右上角堆叠，3 秒自动消失。
- 快捷键：`Ctrl+K` 搜索、`N` 新建、`Esc` 关闭弹窗、`Ctrl+S` 保存、`Enter` 提交。

### 7.3 关键页面线框

**工作台 Dashboard**

```
┌──────────────┐┌──────────────┐┌──────────────┐┌──────────────┐
│ 今日营收      ││ 今日工单      ││ 待取机        ││ 库存预警      │
│ ¥3,280       ││ 12           ││ 5            ││ 8            │
│ ↑12% 较昨日   ││ 完成 8 / 进行 4││ 超时 1       ││ 点击查看 ›    │
└──────────────┘└──────────────┘└──────────────┘└──────────────┘
┌────────────────────────────────────────┐┌────────────────────────┐
│ 近 7 日营收趋势（折线/柱状图）            ││ 工单状态分布（柱状图）   │
│                                        ││                        │
└────────────────────────────────────────┘└────────────────────────┘
┌────────────────────────────────────────────┐┌──────────────────────┐
│ 待处理工单（前 6 条，行点击跳转）             ││ 低库存 Top 5          │
└────────────────────────────────────────────┘└──────────────────────┘
```

**工单列表页**

```
工单                                        [+ 新建工单] [导出]
┌─ 筛选：[状态 ▾] [技师 ▾] [日期 ▾] [🔍 搜索单号/手机/IMEI] ────────┐
│ 单号      客户    设备          故障       状态      金额    技师  │
│ RP00012  王先生  iPhone 13 屏  屏幕碎裂    🔵维修中  ¥380   李  │
│ RP00011  李女士  Mate 60 电池  电池鼓包    🟢待取机  ¥199   王  │
│ RP00010  赵先生  iPhone 12     无法开机    ⚪待检测  —      —   │
└──────────────────────────────────────────────────────────────────┘
                                        « 1 2 3 ... 12 »  共 118 条
```

状态徽章色彩：待检测 灰、检测中 蓝、待确认 橙、维修中 蓝紫、待取机 青、已完成 绿、已取消 灰、无法修复 红、转寄修 紫。

**工单详情抽屉**

```
┌─ 工单 RP00012 ──────────────────────── ✕ ┐
│ 状态时间线：创建 → 检测 → 报价 → 维修 → 完工 │
│ 客户：王先生 138****1234  设备：iPhone 13  │
│ 故障：屏幕碎裂，触控失灵                    │
│ ── 费用明细 ──────────────────────────── │
│ 屏幕总成(原装)  ×1   ¥320  成本 ¥210       │
│ 工时费          ×1   ¥60                  │
│ 合计 ¥380  成本 ¥210  毛利 ¥170           │
│ ── 操作 ──────────────────────────────── │
│ [领料] [报价] [更新进度] [收款] [打印]      │
└──────────────────────────────────────────┘
```

**库存页**

```
库存                           [+ 新增配件] [盘点] [导出]
┌─ 分类：[全部|屏幕|电池|摄像头|主板|外壳|耗材] [仅低库存 ☐] ──────┐
│ SKU      名称              兼容机型       库存  成本   售价  操作  │
│ SP-001   iPhone13 屏幕总成  iPhone13     3 ⚠️  ¥210  ¥320  ⋯    │
└──────────────────────────────────────────────────────────────────┘
```

**收银页（左商品右购物车）**

```
┌─ 商品搜索/分类网格 ──────────┐┌─ 购物车 ────────────────────┐
│ [🔍 扫码或搜索]              ││ 屏幕保护膜 ×2      ¥40       │
│ ┌────┐┌────┐┌────┐┌────┐   ││ 数据线 ×1          ¥25       │
│ │商品││商品││商品││商品│   ││ ─────────────────────────── │
│ └────┘└────┘└────┘└────┘   ││ 合计：¥65                   │
│                              ││ [现金][微信][支付宝][银行卡]  │
│                              ││ [        确认收款        ]   │
└──────────────────────────────┘└─────────────────────────────┘
```

### 7.4 组件规范

| 组件            | 说明                                                         |
| --------------- | ------------------------------------------------------------ |
| `StatCard`      | 标题 12px 次要色、数值 28px 等宽加粗、环比徽章               |
| `DataTable`     | 表头吸顶、斑马纹、行 hover 高亮、点击行选中、双击/回车打开详情、列宽可拖拽、支持虚拟滚动 |
| `StatusBadge`   | 圆角胶囊，背景为语义色 12% 透明度，文字为语义色              |
| `Drawer`        | 右侧滑入，含标题栏、可滚动内容、底部固定操作栏               |
| `Modal`         | 居中，最大宽 560px，遮罩 40% 黑                              |
| `FormField`     | 标签在上、输入在下、错误红字 12px、必填星号                  |
| `Toast`         | 右上，成功/警告/错误三种，可堆叠                             |
| `ConfirmDialog` | 危险操作二次确认，主按钮为危险色                             |
| `EmptyState`    | 图标 + 文案 + 主操作按钮                                     |
| `SearchBox`     | 带 `Ctrl+K` 提示、防抖 200ms                                 |
| `Pagination`    | 每页 20/50/100 可选                                          |

### 7.5 主题实现骨架

```rust
// src/theme.rs
use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};

pub struct Palette {
    pub is_dark: bool,
    pub bg: Color32,
    pub surface: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub primary: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
}

impl Palette {
    pub fn light() -> Self { /* 见 7.1，is_dark: false */ }
    pub fn dark() -> Self { /* 见 7.1，is_dark: true */ }
}

pub fn apply(ctx: &egui::Context, p: &Palette) {
    let mut visuals = if p.is_dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.surface;
    visuals.extreme_bg_color = p.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    visuals.selection.bg_fill = p.primary.gamma_multiply(0.18);
    visuals.selection.stroke = Stroke::new(1.0, p.primary);
    // 不设置 visuals.override_text_color：它会覆盖语义色文字，状态/警告文本请显式着色

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.text_styles = [
        (TextStyle::Heading, FontId::new(20.0, FontFamily::Proportional)),
        (TextStyle::Body,    FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Button,  FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Small,   FontId::new(12.0, FontFamily::Proportional)),
    ].into();
    ctx.set_style(style);
}

pub fn install_fonts(ctx: &egui::Context) {
    use std::sync::Arc;
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "noto_sc".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/NotoSansSC-Regular.ttf"))),
    );
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "noto_sc".into());
    fonts.families.entry(FontFamily::Monospace).or_default().push("noto_sc".into());
    ctx.set_fonts(fonts);
}
```

**卡片容器辅助函数**：

```rust
pub fn card<R>(ui: &mut Ui, p: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(16))
        .show(ui, add).inner
}
```

### 7.6 交互细节

- 所有危险操作（删除、取消工单、冲销）弹 `ConfirmDialog`，文案说明后果。
- 表单字段失焦即校验，错误显示在字段下方；提交时滚动到首个错误字段。
- 保存类操作进行中按钮显示 spinner 并禁用，防重复提交。
- 列表加载时显示骨架屏（灰色条）而非空白。
- 空状态给出引导（"还没有工单，点击新建开始第一单"）。
- 金额输入统一右对齐、显示两位小数、千分位；单位（¥）前置。
- 日期选择器默认范围：工单列表默认本月；报表默认近 7 天。
- 表格行支持右键菜单（快速操作：复制单号、打印、取消）。

---

## 8. 关键业务流程与状态机

### 8.1 工单状态机

```
                    ┌──────────┐
       创建 ──────▶ │ 待检测    │
                    └────┬─────┘
                         │ 开始检测
                         ▼
                    ┌──────────┐
                    │ 检测中    │
                    └────┬─────┘
                         │ 提交报价
                         ▼
                    ┌──────────┐  客户拒绝   ┌──────────┐
                    │ 待确认报价 │ ─────────▶ │ 已取消    │
                    └────┬─────┘              └──────────┘
                         │ 客户确认
                         ▼
                    ┌──────────┐
                    │ 维修中    │ ── 无法修复 ──▶ 无法修复 / 转寄修
                    └────┬─────┘
                         │ 完工
                         ▼
                    ┌──────────┐
                    │ 待取机    │
                    └────┬─────┘
                         │ 收款并取机
                         ▼
                    ┌──────────┐
                    │ 已完成    │ ── 生成质保
                    └──────────┘
```

**状态迁移校验表**（服务层强制）：

| 当前状态        | 允许动作                                                     |
| --------------- | ------------------------------------------------------------ |
| 待检测          | 开始检测、取消                                               |
| 检测中          | 提交报价、取消、标记无法修复                                 |
| 待确认报价      | 客户确认、客户拒绝（→取消）、修改报价、收定金（不改状态）    |
| 维修中          | 领料、退料、完工、转寄修、标记无法修复                       |
| 待取机          | 分次收款（累计付清→已完成）、重新打开（→维修中）             |
| 已完成          | 查看、打印、退款（管理员，仅写流水与审计）、质保内返修（新建关联工单） |
| 已取消/无法修复 | 查看、重新打开（管理员）；取消前已领料必须先退料，已收款项全额退款 |

每次迁移写 `repair_logs`，并记录 `audit_logs`。定金收款不改变工单状态；收款/退款写 `payments`，累计实收达到 `final_fee` 时置 `done`、写 `paid_at` 并生成保修记录。质保内返修不复用原工单状态：新建关联工单并填写 `parent_order_id` / `warranty_id`，原工单保持 `done`。

### 8.2 采购入库流程

```
草稿 ──提交──▶ 已下单 ──部分到货──▶ 部分到货 ──全部到货──▶ 已入库
                  │                                            │
                  └──────── 取消 ──▶ 已取消                    └─ 更新成本
```

部分到货时：`received_qty` 累加，`qty * unit_cost` 按实收计算入库金额，`purchase_orders.total` 按实收重算（或保留原价，以实收为准记应付）。

### 8.3 库存变更入口汇总

| 业务     | move_type         | 影响成本                                                     |
| -------- | ----------------- | ------------------------------------------------------------ |
| 采购入库 | `IN_PURCHASE`     | 按采购单价入，重算平均成本                                   |
| 采购退货 | `OUT_RETURN`      | 按原采购单价扣减数量与金额（不按当前均价）                   |
| 工单领料 | `OUT_REPAIR`      | 按均价出，计入工单 `parts_cost`（清空库存时按剩余金额出库）  |
| 工单退料 | `IN_REPAIR_RETURN`| 按原领料成本回库，冲减工单 `parts_cost`                      |
| 零售出库 | `OUT_SALE`        | 按均价出，计入销售成本                                       |
| 零售退货 | `IN_SALE_RETURN`  | 按原销售成本回库                                             |
| 盘点调整 | `ADJUST`          | 盈：按当前均价入；亏：按均价出                               |
| 报废     | `OUT_SCRAP`       | 按均价出，记损失                                             |
| 错误冲销 | `REVERSE`         | `qty/amount` 取反冲销原流水，`reversal_of` 指向原流水        |

所有 `IN_* / OUT_* / ADJUST` 均在同一事务内更新 `inventory` 并写 `stock_moves`（含 `amount`）；退货类入库按原单成本入账，具体取整规则见 5.3。

---

## 9. 关键技术实现

### 9.1 数据库初始化与迁移

```rust
// src/repo/db.rs
pub fn init_pool(db_path: &Path) -> Result<SqlitePool> {
    let manager = r2d2_sqlite::SqliteConnectionManager::file(db_path)
        .with_init(|c| {
            c.execute_batch(
                "PRAGMA journal_mode=WAL;
                 PRAGMA synchronous=NORMAL;
                 PRAGMA foreign_keys=ON;
                 PRAGMA busy_timeout=5000;"
            )
        });
    let pool = r2d2::Pool::builder().max_size(4).build(manager)?;
    run_migrations(&pool)?;
    Ok(pool)
}

fn run_migrations(pool: &SqlitePool) -> Result<()> {
    let conn = pool.get()?;
    conn.execute_batch("CREATE TABLE IF NOT EXISTS schema_migrations(version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);")?;
    for (ver, sql) in MIGRATIONS {
        let applied: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version=?1)",
            [ver], |r| r.get(0))?;
        if !applied {
            let tx = conn.unchecked_transaction()?;
            tx.execute_batch(sql)?;
            tx.execute("INSERT INTO schema_migrations VALUES(?1, ?2)",
                rusqlite::params![ver, now_str()])?;
            tx.commit()?;
        }
    }
    Ok(())
}

const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../../migrations/001_init.sql")),
    (2, include_str!("../../migrations/002_indexes.sql")),
    (3, include_str!("../../migrations/003_seed.sql")),
];
```

> `003_seed.sql` 只写机型字典等基础数据；默认管理员在首次启动时由应用运行时生成 Argon2 密码哈希并写入 `users`，迁移脚本中不保留固定密码哈希。
### 9.2 金额类型

```rust
// src/domain/money.rs
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use std::str::FromStr;

/// 金额文本 → 分（四舍五入保留 2 位小数）
pub fn parse_money_cents(s: &str) -> Option<i64> {
    let t = s.trim().replace(',', "").replace('¥', "");
    let d = Decimal::from_str(&t).ok()?.round_dp(2);
    (d * Decimal::from(100)).to_i64()
}

/// 分 → 展示字符串（UI 层可再叠加千分位）
pub fn fmt_money(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let v = cents.abs();
    format!("{sign}¥{}.{:02}", v / 100, v % 100)
}
```

数据库金额统一用 `INTEGER` 存储：金额为分、成本单价/均价为万分之一元（见 5.3），避免 SQLite REAL 浮点误差，同时保证 SQL `SUM/ORDER BY` 语义正确；`Decimal` 仅用于输入解析与换算。

### 9.3 库存事务（核心）

```rust
// src/repo/stock_repo.rs
/// 读取库存：(数量, 均价[万分之一元], 库存金额[分])
pub fn load_inventory(tx: &Transaction, part_id: &str) -> Result<(i64, i64, i64)> {
    tx.query_row(
        "SELECT qty, avg_cost, total_amount FROM inventory WHERE part_id=?1",
        [part_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .with_context(|| format!("库存记录不存在: {part_id}"))
}

/// 出库：返回 (本次出库成本[分], stock_moves.id)
pub fn apply_out(tx: &Transaction, part_id: &str, qty: i64,
                 mt: MoveType, ref_type: &str, ref_id: &str, op: &str) -> Result<(i64, String)> {
    let (old_qty, avg4, old_amount) = load_inventory(tx, part_id)?;
    ensure!(qty > 0 && old_qty >= qty, "库存不足或数量非法");
    let cost_cents = if qty == old_qty {
        old_amount                                   // 清空库存：按剩余金额出库，尾差不丢失
    } else {
        (avg4 * qty + 50) / 100                      // round_half_up(qty * 均价4dp / 100) → 分
    };
    let new_amount = old_amount - cost_cents;
    ensure!(new_amount >= 0, "库存金额异常");
    tx.execute(
        "UPDATE inventory SET qty = qty - ?2, total_amount = ?3, updated_at = ?4 WHERE part_id = ?1",
        params![part_id, qty, new_amount, now_str()])?;
    let move_id = insert_move(tx, part_id, mt, -qty, avg4, -cost_cents, ref_type, ref_id, op)?;
    Ok((cost_cents, move_id))
}
```

> 入库（`apply_in`）按 5.3 公式：入账金额 `in_amount = round_half_up(qty * unit_cost_4dp / 100)`，再重算 `avg_cost = round_half_up(new_amount * 100 / new_qty)`；`insert_move` 需返回新生成的 `stock_moves.id` 供冲销与领料记录关联。

### 9.4 后台任务与 UI 通信

```rust
// src/task.rs
pub fn spawn_backend(pool: SqlitePool, ctx: egui::Context) -> (Sender<Task>, Receiver<TaskResult>) {
    let (task_tx, task_rx) = std::sync::mpsc::channel::<Task>();
    let (res_tx, res_rx) = std::sync::mpsc::channel::<TaskResult>();

    std::thread::spawn(move || {
        // 单后台 DB 线程串行执行全部任务：写操作天然串行，事务内仍需做业务校验
        while let Ok(task) = task_rx.recv() {
            let res = handle(task, &pool); // rusqlite 同步调用
            if res_tx.send(res).is_ok() {
                ctx.request_repaint(); // 唤醒 UI，即使当前没有输入事件
            }
        }
    });
    (task_tx, res_rx)
}
```

在 `App::update` 中排空结果：

```rust
while let Ok(res) = self.res_rx.try_recv() {
    self.apply_result(res);
}
```

> 结果到达后后台线程已调用 `ctx.request_repaint()`，UI 空闲时也会被唤醒并处理；任务队列为单线程 FIFO，超时/耗时查询（如报表）不会并发访问 SQLite。

### 9.5 打印

- 接机单/取机单/小票使用 `askama` HTML 模板（`assets/templates/`），写入临时文件后用 `open` crate 调系统默认浏览器或 `lp`/`start /print` 打印。
- 小票尺寸 58mm/80mm，用 CSS `@page { size: 80mm auto; margin: 0 }` 控制。
- 模板文件放 `assets/templates/`，支持门店在设置中替换 Logo 与抬头。
- v1.0 验收口径为“生成正确的打印预览并调起系统打印流程”；静默直打（免弹窗）列入 v1.1。

### 9.6 备份与恢复

- 启动时检查 `backups/` 中最近备份是否超过 24h；应用常驻期间由后台定时任务每 24h 触发一次，退出前若距上次备份 > 24h 也补一次。执行 `VACUUM INTO 'backups/fixstock_YYYYMMDD_HHMMSS.db'`（SQLite 3.27+ 原生备份，WAL 安全）。
- 保留最近 7 份，超出删除最旧。
- 恢复：校验目标文件 `PRAGMA integrity_check`，关闭连接池，替换主库文件并删除同目录遗留的 `-wal` / `-shm` 文件（避免旧 WAL 覆盖恢复库），重启应用。
- 设置页提供"立即备份""打开备份目录""从备份恢复"。

### 9.7 全局搜索（Ctrl+K）

- 聚合搜索：工单号、客户手机号、设备 IMEI、配件名称/SKU/条码。
- 输入防抖 200ms，每条 SQL `LIMIT 5`，结果按类型分组展示，回车跳转对应详情。

### 9.8 性能要点

- 列表查询使用 `LIMIT/OFFSET` 分页 + 覆盖索引；工单列表默认仅查近 90 天，历史走筛选。
- `DataTable` 使用虚拟滚动，只渲染可见行。
- 详情抽屉按需加载关联明细，不随列表预加载。
- 写操作批量提交，避免逐条事务。
- 图表数据在服务层按天聚合后返回，不在 UI 层遍历原始流水。

---

## 10. 安全与权限

### 10.1 认证

- 密码使用 `argon2` 哈希，加盐存储。
- 首次启动若 `users` 为空，由应用创建默认管理员 `admin`（运行时生成 Argon2 密码哈希写库，迁移脚本不含固定哈希），强制首次登录修改密码。
- 可选"记住登录"：本地仅存刷新令牌（随机 256bit，存于配置文件，权限 600），不存密码。
- 空闲 30 分钟自动锁定（可配置）。

### 10.2 权限矩阵

| 功能          | admin | manager | clerk  | technician | stock    |
| ------------- | ----- | ------- | ------ | ---------- | -------- |
| 工单创建/编辑 | ✅     | ✅       | ✅      | 仅自己     | ❌        |
| 报价/改价     | ✅     | ✅       | ✅      | ❌          | ❌        |
| 领料          | ✅     | ✅       | ❌      | ✅          | ✅        |
| 收款/退款     | ✅     | ✅       | ✅      | ❌          | ❌        |
| 库存调整/盘点 | ✅     | ✅       | ❌      | ❌          | ✅        |
| 采购          | ✅     | ✅       | ❌      | ❌          | ✅        |
| 报表          | ✅     | ✅       | 仅日结 | 仅个人绩效 | 库存报表 |
| 用户管理/设置 | ✅     | 部分    | ❌      | ❌          | ❌        |
| 备份/恢复     | ✅     | ❌       | ❌      | ❌          | ❌        |

权限在服务层校验：每个服务方法接收 `AuthContext`（见 6.1），先做功能权限校验，再按角色注入行级过滤条件：

| 角色        | 行级 / 报表范围                                                     |
| ----------- | ------------------------------------------------------------------ |
| admin       | 全部门店数据（v1.0 单店）                                          |
| manager     | 全部门店数据；用户管理为“部分”（不可修改 admin 与备份设置）        |
| clerk       | 工单可查看全量但仅可编辑自己创建；报表仅当日 `payments` 日结      |
| technician  | 工单列表/详情仅 `technician = auth.user_id`；报表仅个人绩效       |
| stock       | 仅库存/采购相关操作；报表仅库存报表                                |

SQL 构造时统一通过 scope 参数拼接 `WHERE` 条件；UI 隐藏按钮只作为体验优化，不作为安全边界。

### 10.3 审计

- 所有写操作写 `audit_logs`（操作人、动作、实体、详情、时间）。
- 关键金额变更（改价、退款、库存调整）记录前后值。
- 库存流水不可删除，只可生成反向流水冲销。

### 10.4 数据安全

- 数据库文件位于应用数据目录，Windows 默认 `%APPDATA%\FixStock\`，macOS `~/Library/Application Support/FixStock/`，Linux `~/.local/share/fixstock/`。
- 备份文件不加密（门店本地），文档提示物理安全；可选后续加 SQLCipher 支持。

---

## 11. 测试计划

| 层级         | 范围                                                         | 工具                                                         | 示例                                                         |
| ------------ | ------------------------------------------------------------ | ------------------------------------------------------------ | ------------------------------------------------------------ |
| 单元测试     | 金额分/万分之一元换算、单号生成、成本取整与尾差、状态迁移校验 | `cargo test`                                                 | 进 10@100 + 10@200 → 均价 150；清空库存按剩余金额出库         |
| 服务集成测试 | 工单全流程（定金/分次收款/退款/退料）、采购入库与退货、零售退货/作废、盘点调整 | `rusqlite` 临时文件库，或共享内存 URI `file:memdb?mode=memory&cache=shared` 且连接池 `max_size(1)` | 领料后库存与工单成本一致；`SUM(stock_moves.amount) = inventory.total_amount` |
| 并发测试     | 多线程提交任务同时扣减同一 SKU                               | `std::thread` + 临时文件 SQLite                              | 单后台写线程串行执行，不出现负库存；保留 `BEGIN IMMEDIATE` 供多写者场景 |
| UI 快照      | 关键页面布局（可选）                                         | `egui_kittest`                                               | —                                                            |
| 性能基准     | 10 万工单/流水下的首屏、查询与启动耗时                       | 自写 harness + `cargo test --release` 或 `criterion`        | 首屏 <100ms、查询 <200ms、启动 <1s（对应 2.4 非功能需求）    |
| 手工验收     | 各角色全流程、中文输入、高 DPI、打印                         | 检查清单                                                     | 见下                                                         |

**核心验收清单**：

1. 新建工单 → 检测 → 报价 → 客户确认 → 领料 → 完工 → 收款 → 生成质保，全流程无阻断。
2. 领料时库存不足给出明确提示且不产生任何数据变更。
3. 采购分批到货，成本与库存金额正确。
4. 盘点差异生成调整流水，库存金额与数量同步变化。
5. 取消工单不扣库存；已领料工单取消需先退料（提示），退料后按原领料成本回库并冲减工单成本。
6. 深/浅色主题切换，所有页面文字可读、对比度达标。
7. 100% / 150% / 200% 缩放下布局不重叠。
8. 中文输入法输入客户名、故障描述正常提交。
9. 备份后恢复，数据完整。
10. 异常断电后重启，数据库可打开且无损坏。
11. 报价明细（`repair_quote_items`）与领料记录（`repair_part_usages`）互不覆盖；自带件不扣库存且成本为 0；质保免单可区分。
12. 定金/分次收款/退款写 `payments` 流水，累计实收不足 `final_fee` 不进入已完成；赊账可还款，付清转 `paid`；采购退货按原进价出库、零售退货按原销售成本回库、作废通过 `REVERSE` 恢复库存。

**边界用例**：金额 0 元工单、免费维修、自带配件、负数折扣（加价）、跨月质保、IMEI 重复、同一客户多设备、库存为 0 时出库、并发两单同时领最后一个配件、最后一件库存出库尾差、清空库存后重新入库、赊账部分还款、部分退货、同一流水重复冲销被拒（`reversal_of` 唯一约束）。

---

## 12. 打包与发布

| 平台    | 产物                    | 方式                                             |
| ------- | ----------------------- | ------------------------------------------------ |
| Windows | `.exe` + `.msi`（可选） | `cargo build --release`；`cargo-wix` 生成 MSI    |
| macOS   | `.app` + `.dmg`         | `cargo-bundle`；需 `codesign` 与公证（分发需要） |
| Linux   | 二进制 + `.AppImage`    | `cargo build --release`；`appimagetool`          |

- 使用 `cargo-dist` 统一生成多平台发布流水线（GitHub Actions）。
- 版本号遵循 SemVer，`main.rs` 中 `env!("CARGO_PKG_VERSION")` 显示在状态栏与"关于"。
- 发布前检查：`cargo clippy -- -D warnings`、`cargo fmt --check`、`cargo test`。
- 安装包内置字体与默认打印模板，无需外部依赖。

---

## 13. 开发计划与里程碑

| 阶段            | 周期   | 交付物                                                       |
| --------------- | ------ | ------------------------------------------------------------ |
| M0 项目骨架     | 1 周   | Cargo 工程、主题系统、主布局（顶栏/侧栏/内容区）、字体加载、任务通道 |
| M1 数据层       | 1 周   | 迁移脚本、连接池、Repo 基础、金额与单号工具、单元测试        |
| M2 基础档案     | 1 周   | 客户、设备、配件、供应商 CRUD 页面与抽屉表单                 |
| M3 库存核心     | 2 周   | 库存查询、流水、入库/出库事务、盘点、低库存预警              |
| M4 工单闭环     | 2 周   | 工单列表/详情/新建向导、状态机、报价、领料、收款、打印       |
| M5 采购与零售   | 1.5 周 | 采购单与分批入库、收银页、支付方式、小票                     |
| M6 报表与工作台 | 1.5 周 | 图表、营收/毛利/绩效/库存报表、CSV 导出、Dashboard           |
| M7 权限与设置   | 1 周   | 登录、角色权限、设置页、备份恢复、审计                       |
| M8 测试与打磨   | 1.5 周 | 集成测试、性能优化、UI 细节、多平台打包                      |
| M9 试点上线     | 1 周   | 门店试运行、问题修复、使用手册                               |

**总计约 15–16 周**（单人全职，含 3–4 周缓冲，用于 egui 细节、IME/打印回归与多平台打包）。关键路径：M1 → M3 → M4，建议优先打通"配件入库 → 工单领料 → 收款"最小闭环后再扩展。若工期压缩到 12 周，建议将 macOS/Linux 打包、原生 xlsx 导出、UI 快照测试移至 v1.1。

---

## 14. 风险与演进规划

### 14.1 风险与对策

| 风险                      | 影响         | 对策                                                         |
| ------------------------- | ------------ | ------------------------------------------------------------ |
| egui 表格编辑体验不足     | 录入效率低   | 采用"抽屉表单"而非内联编辑；支持键盘 Tab 流与快捷键          |
| 中文 IME 与 egui 交互问题 | 输入异常     | 固定 egui 版本并做 IME 回归测试；必要时升级到修复版本        |
| 即时模式每帧重算导致卡顿  | 大数据量卡   | 列表虚拟滚动、查询结果缓存、避免在 `update` 中做重计算       |
| 并发扣库存导致负库存      | 数据错误     | 单后台写线程串行执行所有 DB 任务；事务内校验库存并在不足时整体回滚；写事务统一使用 `TransactionBehavior::Immediate`，为后续多终端留出扩展空间 |
| 用户误删数据              | 数据丢失     | 软删除 + 审计日志 + 自动备份 + 危险操作二次确认              |
| 打印兼容性                | 小票格式错乱 | 提供 58/80mm 两套模板，允许用户调整；v1.0 验收到打印预览/系统打印流程，静默直打留待 v1.1 |
| 多门店需求                | 架构变更     | v1.0 单店且不落 `store_id` 字段；v1.2 通过迁移统一为业务表添加 `store_id`（默认 1）并重做唯一约束，见 14.2 |

### 14.2 后续演进

- **v1.1**：二手回收与整机销售（序列号/IMEI 级库存）、会员与积分（含会员价）、原生 xlsx 导出、含税金额计算、短信通知、静默直打。
- **v1.2**：本地局域网多终端（SQLite 改 PostgreSQL / 或轻量同步服务），多门店数据汇总；通过迁移统一添加 `store_id`（默认 1），并改造客户手机号、IMEI、单号序列等唯一约束按门店隔离。
- **v2.0**：云端同步与移动端查询（扫码查库存、技师手机看工单）、微信小程序预约。
- **其他**：维修前后对比图（v1.0 仅记录设备外观照片路径）、AI 故障诊断建议、供应商比价、财务凭证导出。

---

## 附录 A：核心数据结构示例

```rust
// src/domain/repair.rs
// 金额字段统一为 i64（单位：分），成本单价为 i64（单位：万分之一元）
#[derive(Clone, Debug)]
pub struct RepairOrder {
    pub id: String,
    pub order_no: String,
    pub customer_id: String,
    pub device_id: Option<String>,
    pub parent_order_id: Option<String>,  // 质保返修指向原工单
    pub warranty_id: Option<String>,      // 关联原保修记录
    pub fault_desc: String,
    pub status: RepairStatus,
    pub quoted_fee: i64,      // 报价总额（分）
    pub final_fee: i64,       // 完工结算应收总额（含定金，分）
    pub parts_cost: i64,      // 未退料成本合计（分）
    pub deposit: i64,         // 已收定金累计（分）
    pub technician: Option<String>,
    pub created_at: chrono::DateTime<chrono::Local>,
    pub finished_at: Option<chrono::DateTime<chrono::Local>>, // 完工（进入待取机）
    pub paid_at: Option<chrono::DateTime<chrono::Local>>,     // 收款完成并取机（进入已完成）
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepairStatus {
    Pending, Inspect, Quoted, Repairing, Ready,
    Done, Cancelled, Unrepairable, Outsourced,
}

impl RepairStatus {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Pending => "待检测",
            Self::Inspect => "检测中",
            Self::Quoted => "待确认报价",
            Self::Repairing => "维修中",
            Self::Ready => "待取机",
            Self::Done => "已完成",
            Self::Cancelled => "已取消",
            Self::Unrepairable => "无法修复",
            Self::Outsourced => "转寄修",
        }
    }
    pub fn can_transition_to(&self, next: Self) -> bool {
        use RepairStatus::*;
        matches!((self, next),
            (Pending, Inspect) | (Pending, Cancelled) |
            (Inspect, Quoted) | (Inspect, Cancelled) | (Inspect, Unrepairable) |
            (Quoted, Repairing) | (Quoted, Cancelled) |
            (Repairing, Ready) | (Repairing, Unrepairable) | (Repairing, Outsourced) |
            (Outsourced, Repairing) | (Outsourced, Unrepairable) |
            (Ready, Done) | (Ready, Repairing) |
            (Cancelled, Pending) | (Unrepairable, Pending) /* 管理员重开 */
        )
    }
}
```

## 附录 B：UI 页面清单（供验收对照）

| 编号 | 页面          | 关键元素                                       |
| ---- | ------------- | ---------------------------------------------- |
| P01  | 登录          | 账号、密码、记住登录、错误提示                 |
| P02  | 工作台        | 4 个统计卡、营收图、状态分布柱状图、待办列表、低库存 |
| P03  | 工单列表      | 筛选栏、表格、分页、新建按钮、批量导出         |
| P04  | 工单详情抽屉  | 时间线、客户设备、费用明细（报价/领料分栏）、操作按钮（领料/退料/报价/定金/收款/退款/打印） |
| P05  | 新建工单向导  | 客户选择/新建 → 设备登记 → 故障描述 → 完成     |
| P06  | 报价弹窗      | 配件选择、工时费、折扣、总价、保存             |
| P07  | 领料弹窗      | 配件搜索、数量、库存校验、成本预览、自带件/质保免单 |
| P08  | 库存列表      | 分类筛选、低库存开关、表格、编辑抽屉           |
| P09  | 库存流水      | 类型筛选、日期范围、参考单号、冲销入口         |
| P10  | 盘点          | 新建盘点、录入实盘、差异确认                   |
| P11  | 采购列表/详情 | 状态流转、分批入库弹窗、采购退货弹窗           |
| P12  | 收银          | 商品网格、购物车、混合支付/赊账、还款入口、退货/作废入口、完成 |
| P13  | 客户列表/详情 | 搜索、设备列表、历史工单                       |
| P14  | 报表          | 营收、毛利、技师绩效、库存、导出               |
| P15  | 设置          | 门店、用户、主题、备份、关于                   |
| P16  | 全局搜索面板  | 分组结果、键盘导航                             |

---

**文档结束**。本设计以"离线可用、单二进制、现代桌面体验"为核心约束，围绕手机维修行业的工单—领料—成本—质保闭环组织功能与数据模型；实现时建议按第 13 节里程碑逐步交付，优先跑通最小业务闭环，再完善报表与体验细节。

