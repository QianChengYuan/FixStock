# Plan: Issue #1 实施设计

1. 迁移 `migrations/014_repair_traceability.sql`：新增 `repair_attachments`、`repair_events`、`repair_inspections`、`repair_inspection_items`，在 `src/db.rs` 注册版本 14。
2. 领域模型 `src/domain.rs`：新增 `AttachmentStage`、`RepairAttachment`、`TimelineEntry`、`InspectionResult`、11 项验机常量、`InspectionSnapshot`，扩展 `RepairDetail`。
3. 附件服务 `src/service.rs`：
   - 数据目录按数据库所在目录解析附件根，落盘 `attachments/repair/<order_id>/<uuid>.<ext>`；
   - 三重校验（空/扩展名/魔数/大小上限 10MB），临时文件写盘 → 事务写库 → 失败清理；
   - 预览/删除写审计；删除仅管理员；附件查询带工单归属校验，防跨工单访问。
4. 日志/时间轴：`repo::repair_event` 辅助写入；关键动作事务内追加自动事件；`add_manual_repair_log`、`void_repair_event`（仅管理员，留原内容与审计）；`repair_timeline` 合并新事件与 `repair_logs` 兼容旧数据。
5. 验机：`save_repair_inspection` 校验 11 项完整性、不通过必填说明、已封存仅管理员可改；`pickup_repair` 强制加载并校验验机清单，缺失项逐项报错，固化快照与审计。
6. 打印：`src/print.rs` 的取机单 HTML/预览输出验机结论、验机人、时间、逐项结果与未验机提示。
7. 备份/迁移：`backup_now` 同步复制 `attachments` 到同批次 `_attachments` 目录并随轮转清理；`migrate_data_dir` 同步复制附件目录；设置页补充说明。
8. UI：`src/ui/pages/repairs.rs` 展示过程照片（预览/管理员删除）、验机状态与明细、过程时间轴；`src/ui/dialogs/repair.rs` 增加上传照片、手工日志、11 项验机清单弹窗；`src/task.rs` 增加对应后台任务。
9. 测试与文档：`tests/integration_tests.rs` 增补覆盖；更新 README、docs、website（版本 v1.4.0）。
