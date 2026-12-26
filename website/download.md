---
title: 下载
description: 下载 FixStock Windows 桌面客户端，查看系统要求、安装步骤、SHA-256 校验与升级方式。
---

# 下载 FixStock

<ReleasePanel />

## 系统要求

| 项目 | 要求 |
| --- | --- |
| 操作系统 | Windows 10 / Windows 11（64 位） |
| 磁盘空间 | 建议预留 200 MB 以上用于程序、数据库与备份 |
| 网络 | 离线可用；检查更新、在线升级与网页文档需要网络 |
| 下载来源 | 仅从 [GitHub Releases](https://github.com/QianChengYuan/FixStock/releases/latest) 下载 |

## 安装与首次启动

1. 下载 `FixStock.exe`，放到一个固定且可写的目录，例如 `D:\FixStock\`。
2. 双击运行。首次启动会在程序目录创建数据库与默认管理员账号。
3. 默认账号为 `admin`，默认密码为 `admin123`。
4. 登录后请立即进入 **设置 → 账号安全** 修改密码。
5. 建议在 **设置 → 数据位置** 确认数据目录，并点击 **立即备份数据库** 做第一次备份。

> [!IMPORTANT]
> 请勿将程序放在只读目录或临时目录。默认情况下，数据库 `fixstock.db` 与备份目录 `backups/` 位于 `FixStock.exe` 所在目录。

## 校验下载文件

发布页同时提供 `FixStock.exe.sha256` 校验文件与哈希值。下载后可在 PowerShell 中校验：

```powershell
Get-FileHash .\FixStock.exe -Algorithm SHA256
Get-Content .\FixStock.exe.sha256
```

两处哈希值一致即表示文件完整。

## 升级方式

- **应用内更新（推荐）：** 设置 → 软件更新 → 检查更新。应用会检查 GitHub Releases 最新版本，下载 `FixStock.exe` 与校验文件，校验通过后自动替换并重启。
- **手动升级：** 退出 FixStock，备份 `fixstock.db` 与 `backups/`，用新版 `FixStock.exe` 覆盖旧程序，再启动确认数据正常。

升级程序不会删除数据库、配置与备份。若需要回滚，请先退出应用，再使用旧版本程序与升级前备份的数据库。

## 历史版本

所有版本、更新说明与校验文件均可在 [GitHub Releases](https://github.com/QianChengYuan/FixStock/releases) 查看。

