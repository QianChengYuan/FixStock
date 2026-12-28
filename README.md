# FixStock

[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](LICENSE)

手机维修行业进销存桌面系统（Rust + GPUI Kit + SQLite）。

## 官网与文档

- 官网：<https://qianchengyuan.github.io/FixStock/>
- 下载、功能特性、更新日志与使用文档均可在官网查看。
- 官网源码位于 [`website/`](website/README.md)，使用 VitePress 构建，推送 `website/**` 变更后由 GitHub Actions 自动部署到 GitHub Pages。

## 运行

```bash
cargo run
```

首次启动会创建默认管理员 `admin` / `admin123`，登录后请立即修改密码。

## 功能范围

当前实现覆盖开发文档的核心闭环：客户/设备/配件档案、机型字典、移动加权平均库存、采购入库/付款/退货与低库存补货、维修工单（报价折扣/质保免单/领料/退料/混合收款/退款/质保/过程留痕/交机验机）、零售收银（组合支付/赊账/自动原路退款/作废）、收银班次与日结、回收单、单据打印与软件内轻量预览（A4 + 58/80mm 热敏小票）、权限、报表、备份与在线升级。

## 数据

默认数据目录为软件安装目录（可执行文件所在目录），数据库为 `fixstock.db`，WAL 模式，每日自动备份到 `backups/`；维修过程照片托管在 `attachments/repair/<工单ID>/`，备份与数据目录迁移会同步附件目录。可在“设置 → 数据位置”自定义数据目录并迁移数据库（重启后生效）；配置保存在安装目录的 `fixstock.config`，登录密码使用 Windows DPAPI 加密保存。

## 在线升级

发布仓库：<https://github.com/QianChengYuan/FixStock>。

- 设置页“软件更新”可检查最新 Release，下载 `FixStock.exe` 并校验 `.sha256` 后自动替换并重启。
- 命令行诊断：`FixStock.exe --version`、`FixStock.exe --check-update`、`FixStock.exe --download-update <目录>`。
- 发布新版本：修改 `Cargo.toml` 版本号并提交，打 tag（如 `v1.4.0`）并推送，GitHub Actions 会自动构建并发布 Release 附件 `FixStock.exe` 与 `FixStock.exe.sha256`。

```bash
git tag v1.4.0
git push origin v1.4.0
```

界面基于 GPUI Kit 1.0（依赖自带配套的 GPUI 0.3 运行时），中文字体与输入法由系统平台渲染层处理。

## 开源许可

本项目基于 [Apache License 2.0](LICENSE) 开源，版权归 QianChengYuan 及 FixStock 贡献者所有。

- 允许商业使用、修改、分发与闭源集成；分发时需保留许可证及相关声明。
- 包含明确的专利授权条款；如修改了项目源码，请按许可证要求说明修改内容。
- 完整条款与免责声明见 [`LICENSE`](LICENSE)，版权与归属声明见 [`NOTICE`](NOTICE)。
- 第三方依赖遵循其自身许可证，详见 `Cargo.lock` 与 `website/package-lock.json` 中的依赖清单。

GitHub：<https://github.com/QianChengYuan/FixStock>  
GitCode：<https://gitcode.com/yuan_1992/FixStock>
