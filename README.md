# FixStock

手机维修行业进销存桌面系统（Rust + egui/eframe + SQLite）。

## 运行

```bash
cargo run
```

首次启动会创建默认管理员 `admin` / `admin123`，登录后请立即修改密码。

## 功能范围

当前实现覆盖开发文档的核心闭环：客户/设备/配件档案、机型字典、移动加权平均库存、采购入库与退货、维修工单（报价/领料/退料/收款/退款/质保）、零售收银（混合支付/赊账/退货/作废）、权限、报表、备份恢复。

## 数据

默认数据库位于系统应用数据目录（Windows: `%APPDATA%\FixStock\fixstock.db`），WAL 模式，每日自动备份到 `backups/`。

中文字体优先加载系统字体（Windows 微软雅黑 / macOS PingFang / Linux Noto Sans CJK），若系统无中文字体则使用 egui 默认字体。
