use crate::db::{hash_password, now_str, verify_password, SqlitePool};
use crate::domain::*;
use crate::error::{ensure, AppError, Result};
use crate::repo;
use rusqlite::{params, OptionalExtension, TransactionBehavior};

#[allow(clippy::too_many_arguments)]
fn add_payment(
    tx: &rusqlite::Transaction,
    ref_type: &str,
    ref_id: &str,
    kind: &str,
    method: PaymentMethod,
    amount: Cents,
    operator: &str,
    note: &str,
) -> Result<()> {
    let shift_id: Option<String> = tx
        .query_row(
            "SELECT id FROM cashier_shifts WHERE status='open' ORDER BY opened_at DESC, id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    tx.execute(
        "INSERT INTO payments(id,ref_type,ref_id,kind,method,amount,operator,note,created_at,shift_id) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![new_id(), ref_type, ref_id, kind, method.as_str(), amount, operator, note, now_str(), shift_id],
    )?;
    Ok(())
}

fn validate_tenders(payments: &[(PaymentMethod, Cents)]) -> Result<Cents> {
    let mut total = 0i64;
    for (_, amount) in payments {
        ensure(*amount >= 0, "支付金额不能为负")?;
        total = total.checked_add(*amount).ok_or_else(|| AppError::msg("支付金额过大"))?;
    }
    Ok(total)
}

fn tender_text(payments: &[(PaymentMethod, Cents)]) -> String {
    let parts: Vec<String> = payments
        .iter()
        .filter(|(_, amount)| *amount > 0)
        .map(|(method, amount)| format!("{}{}", method.label(), amount_to_yuan(*amount)))
        .collect();
    if parts.is_empty() { "未收款".into() } else { parts.join(" + ") }
}

fn amount_to_yuan(cents: Cents) -> String {
    format!("{:.2}", cents as f64 / 100.0)
}

fn setting_get(conn: &rusqlite::Connection, key: &str, default: &str) -> String {
    conn.query_row(
        "SELECT value FROM settings WHERE key=?1",
        [key],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .ok()
    .flatten()
    .unwrap_or_else(|| default.to_string())
}

fn setting_set(tx: &rusqlite::Transaction, key: &str, value: &str) -> Result<()> {
    tx.execute(
        "INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![key, value],
    )?;
    Ok(())
}

fn ensure_own_order(
    tx: &rusqlite::Transaction,
    auth: &AuthContext,
    order_id: &str,
) -> Result<()> {
    if auth.role == Role::Technician {
        let tech = repo::technician_of(tx, order_id)?;
        ensure(tech.as_deref() == Some(auth.user_id.as_str()), "仅可操作自己的工单")?;
    }
    Ok(())
}

fn require_trace_maintainer(auth: &AuthContext) -> Result<()> {
    ensure(
        matches!(auth.role, Role::Admin | Role::Technician),
        "仅工程师或管理员可维护过程留痕"
    )?;
    Ok(())
}

fn db_base_dir(pool: &SqlitePool) -> Result<std::path::PathBuf> {
    let conn = pool.get()?;
    let mut stmt = conn.prepare("PRAGMA database_list")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let name: String = row.get(1)?;
        if name == "main" {
            let file: String = row.get(2)?;
            if !file.is_empty() {
                if let Some(parent) = std::path::Path::new(&file).parent() {
                    return Ok(parent.to_path_buf());
                }
            }
            break;
        }
    }
    Ok(crate::db::data_dir())
}

fn attachments_root(pool: &SqlitePool) -> Result<std::path::PathBuf> {
    Ok(db_base_dir(pool)?.join("attachments").join("repair"))
}

fn ensure_order_access_conn(
    conn: &rusqlite::Connection,
    auth: &AuthContext,
    order_id: &str,
) -> Result<()> {
    let tech: Option<Option<String>> = conn
        .query_row(
            "SELECT technician FROM repair_orders WHERE id=?1",
            [order_id],
            |r| r.get(0),
        )
        .optional()?;
    let tech = tech.ok_or_else(|| AppError::msg("工单不存在"))?;
    if auth.role == Role::Technician {
        ensure(tech.as_deref() == Some(auth.user_id.as_str()), "仅可操作自己的工单")?;
    }
    Ok(())
}

fn validate_attachment_part(original_name: &str, bytes: &[u8]) -> Result<(String, String, String)> {
    ensure(!bytes.is_empty(), "附件文件不能为空")?;
    if bytes.len() > MAX_ATTACHMENT_BYTES {
        return Err(AppError::msg(format!(
            "附件大小超过上限（{} MB）",
            MAX_ATTACHMENT_BYTES / 1024 / 1024
        )));
    }
    let file_name = std::path::Path::new(original_name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .trim()
        .to_string();
    ensure(!file_name.is_empty(), "附件文件名不能为空")?;
    let ext = file_name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    let (normalized_ext, mime) = match ext.as_str() {
        "jpg" | "jpeg" => ("jpg", "image/jpeg"),
        "png" => ("png", "image/png"),
        "webp" => ("webp", "image/webp"),
        _ => return Err(AppError::msg("仅支持 JPG / PNG / WebP 图片附件")),
    };
    let magic_ok = match normalized_ext {
        "jpg" => bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF,
        "png" => bytes.len() >= 8 && bytes[..8] == [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A],
        "webp" => {
            bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP"
        }
        _ => false,
    };
    ensure(magic_ok, "文件内容与扩展名不一致或不是有效图片")?;
    Ok((normalized_ext.to_string(), mime.to_string(), file_name))
}

fn load_attachments(
    conn: &rusqlite::Connection,
    order_id: &str,
) -> Result<Vec<RepairAttachment>> {
    let mut stmt = conn.prepare(
        "SELECT a.id,a.order_id,a.stage,a.rel_path,a.original_name,a.mime_type,a.size_bytes,
                COALESCE(a.note,''),COALESCE(a.uploaded_by,''),COALESCE(u.display_name,a.uploaded_by,''),a.uploaded_at
         FROM repair_attachments a LEFT JOIN users u ON u.id=a.uploaded_by
         WHERE a.order_id=?1 ORDER BY a.uploaded_at, a.id",
    )?;
    let rows = stmt.query_map([order_id], |r| {
        let stage_s: String = r.get(2)?;
        Ok(RepairAttachment {
            id: r.get(0)?,
            order_id: r.get(1)?,
            stage: AttachmentStage::parse(&stage_s).unwrap_or(AttachmentStage::IntakeAppearance),
            rel_path: r.get(3)?,
            original_name: r.get(4)?,
            mime_type: r.get(5)?,
            size_bytes: r.get(6)?,
            note: r.get(7)?,
            uploaded_by: r.get(8)?,
            uploaded_by_name: r.get(9)?,
            uploaded_at: r.get(10)?,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

fn load_repair_timeline(
    conn: &rusqlite::Connection,
    order_id: &str,
) -> Result<Vec<TimelineEntry>> {
    let mut entries: Vec<TimelineEntry> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT e.id,e.kind,e.action,e.content,COALESCE(u.display_name,e.operator,''),e.created_at,
                    CASE WHEN e.voided_at IS NULL THEN 0 ELSE 1 END
             FROM repair_events e LEFT JOIN users u ON u.id=e.operator
             WHERE e.order_id=?1",
        )?;
        for row in stmt.query_map([order_id], |r| {
            Ok(TimelineEntry {
                id: r.get(0)?,
                kind: r.get(1)?,
                action: r.get(2)?,
                content: r.get(3)?,
                operator: r.get(4)?,
                created_at: r.get(5)?,
                voided: r.get::<_, i64>(6)? != 0,
            })
        })? {
            entries.push(row?);
        }
    }
    {
        let mut stmt = conn.prepare(
            "SELECT l.id,COALESCE(l.from_status,''),l.to_status,COALESCE(l.note,''),
                    COALESCE(u.display_name,l.operator,''),l.created_at
             FROM repair_logs l LEFT JOIN users u ON u.id=l.operator
             WHERE l.order_id=?1",
        )?;
        for row in stmt.query_map([order_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
            ))
        })? {
            let (id, from, to, note, operator, created_at) = row?;
            let from_label = if from.is_empty() {
                "新建".to_string()
            } else {
                RepairStatus::parse(&from).label().to_string()
            };
            let mut content = format!("{} → {}", from_label, RepairStatus::parse(&to).label());
            if !note.trim().is_empty() {
                content.push_str(&format!(" · {}", note.trim()));
            }
            entries.push(TimelineEntry {
                id,
                kind: "legacy".to_string(),
                action: "status_change".to_string(),
                content,
                operator,
                created_at,
                voided: false,
            });
        }
    }
    entries.sort_by(|a, b| {
        a.created_at
            .cmp(&b.created_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(entries)
}

fn validate_inspection_items(items: &[InspectionItemInput]) -> Result<Vec<InspectionItemRow>> {
    for it in items {
        if !INSPECTION_ITEMS.iter().any(|(k, _)| *k == it.key) {
            return Err(AppError::msg(format!("存在未知的验机项：{}", it.key)));
        }
    }
    let mut normalized = Vec::new();
    let mut missing: Vec<&str> = Vec::new();
    for (key, label) in INSPECTION_ITEMS {
        let matched: Vec<&InspectionItemInput> = items.iter().filter(|i| i.key == *key).collect();
        if matched.is_empty() {
            missing.push(label);
            continue;
        }
        if matched.len() != 1 {
            return Err(AppError::msg(format!("验机项「{}」重复", label)));
        }
        let it = matched[0];
        let note = it.note.trim();
        if it.result == InspectionResult::Fail && note.is_empty() {
            return Err(AppError::msg(format!("验机项「{}」不通过须填写说明", label)));
        }
        normalized.push(InspectionItemRow {
            key: (*key).to_string(),
            label: (*label).to_string(),
            result: it.result,
            note: note.to_string(),
        });
    }
    if !missing.is_empty() {
        return Err(AppError::msg(format!(
            "请完成全部必验项，缺失：{}",
            missing.join("、")
        )));
    }
    Ok(normalized)
}

fn inspection_overall(items: &[InspectionItemRow]) -> &'static str {
    if items.iter().any(|i| i.result == InspectionResult::Fail) {
        "fail"
    } else {
        "pass"
    }
}

fn load_inspection_snapshot(
    conn: &rusqlite::Connection,
    order_id: &str,
) -> Result<Option<InspectionSnapshot>> {
    let head: Option<(String, String, String, String, String, String, i64)> = conn
        .query_row(
            "SELECT i.id,COALESCE(i.inspector,''),COALESCE(u.display_name,i.inspector,''),
                    COALESCE(i.inspected_at,''),i.result,COALESCE(i.remark,''),i.sealed
             FROM repair_inspections i LEFT JOIN users u ON u.id=i.inspector
             WHERE i.order_id=?1",
            [order_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get::<_, i64>(6)?,
                ))
            },
        )
        .optional()?;
    let Some((inspection_id, inspector, inspector_name, inspected_at, result, remark, sealed)) =
        head
    else {
        return Ok(None);
    };
    let mut stmt = conn.prepare(
        "SELECT item_key,item_label,result,COALESCE(note,'') FROM repair_inspection_items
         WHERE inspection_id=?1 ORDER BY sort_order",
    )?;
    let items = stmt
        .query_map([&inspection_id], |r| {
            let result_s: String = r.get(2)?;
            Ok(InspectionItemRow {
                key: r.get(0)?,
                label: r.get(1)?,
                result: InspectionResult::parse(&result_s)
                    .unwrap_or(InspectionResult::NotApplicable),
                note: r.get(3)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(Some(InspectionSnapshot {
        id: inspection_id,
        order_id: order_id.to_string(),
        inspector,
        inspector_name,
        inspected_at,
        result,
        remark,
        sealed: sealed != 0,
        items,
    }))
}

/// 上传工单过程照片：校验类型/魔数/大小，写临时文件后事务写库，失败清理临时文件与记录。
#[allow(clippy::too_many_arguments)]
pub fn add_repair_attachment(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    stage: AttachmentStage,
    original_name: &str,
    bytes: &[u8],
    note: &str,
) -> Result<String> {
    require_trace_maintainer(auth)?;
    auth.require(Permission::RepairEdit)?;
    let (ext, mime, file_name) = validate_attachment_part(original_name, bytes)?;
    let mut conn = pool.get()?;
    {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        ensure_own_order(&tx, auth, order_id)?;
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM repair_orders WHERE id=?1)",
            [order_id],
            |r| r.get(0),
        )?;
        ensure(exists, "工单不存在")?;
    }
    let root = attachments_root(pool)?;
    let dir = root.join(order_id);
    let id = new_id();
    let final_name = format!("{id}.{ext}");
    let rel_path = format!("attachments/repair/{order_id}/{final_name}");
    let final_path = dir.join(&final_name);
    let tmp_path = dir.join(format!(".tmp-{id}"));
    let write_result = (|| -> Result<()> {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        ensure_own_order(&tx, auth, order_id)?;
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM repair_orders WHERE id=?1)",
            [order_id],
            |r| r.get(0),
        )?;
        ensure(exists, "工单不存在")?;
        // 文件在事务提交之前写入最终位置：写入失败时事务回滚，提交失败时由外层清理文件。
        std::fs::create_dir_all(&dir)?;
        std::fs::write(&tmp_path, bytes)?;
        std::fs::rename(&tmp_path, &final_path)?;
        tx.execute(
            "INSERT INTO repair_attachments(id,order_id,stage,rel_path,original_name,mime_type,size_bytes,note,uploaded_by,uploaded_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![
                id,
                order_id,
                stage.as_str(),
                rel_path,
                file_name,
                mime,
                bytes.len() as i64,
                note.trim(),
                auth.user_id,
                now_str()
            ],
        )?;
        repo::repair_event(
            &tx,
            order_id,
            "auto",
            "attachment_add",
            &format!("上传{}附件：{}", stage.label(), file_name),
            &auth.user_id,
        )?;
        repo::audit(
            &tx,
            &auth.user_id,
            "add_repair_attachment",
            "repair_attachments",
            &id,
            &format!("{} {}（{} 字节）", stage.as_str(), file_name, bytes.len()),
        )?;
        tx.commit().map_err(AppError::from)
    })();
    if write_result.is_err() {
        let _ = std::fs::remove_file(&tmp_path);
        let _ = std::fs::remove_file(&final_path);
    }
    write_result.map(|_| id)
}

pub fn list_repair_attachments(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
) -> Result<Vec<RepairAttachment>> {
    auth.require(Permission::RepairCreate)?;
    let conn = pool.get()?;
    ensure_order_access_conn(&conn, auth, order_id)?;
    load_attachments(&conn, order_id)
}

/// 预览附件：校验附件归属当前工单，返回受控的本地路径并写入预览审计。
pub fn preview_repair_attachment(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    attachment_id: &str,
) -> Result<std::path::PathBuf> {
    auth.require(Permission::RepairCreate)?;
    let mut conn = pool.get()?;
    ensure_order_access_conn(&conn, auth, order_id)?;
    let rel_path: Option<String> = conn
        .query_row(
            "SELECT rel_path FROM repair_attachments WHERE id=?1 AND order_id=?2",
            params![attachment_id, order_id],
            |r| r.get(0),
        )
        .optional()?;
    let rel_path = rel_path.ok_or_else(|| AppError::msg("附件不存在或不属于当前工单"))?;
    ensure(
        rel_path.starts_with(&format!("attachments/repair/{order_id}/"))
            && !rel_path.contains(".."),
        "附件路径非法"
    )?;
    let full = db_base_dir(pool)?.join(&rel_path);
    ensure(full.is_file(), "附件文件不存在")?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    repo::audit(
        &tx,
        &auth.user_id,
        "preview_repair_attachment",
        "repair_attachments",
        attachment_id,
        &rel_path,
    )?;
    tx.commit()?;
    Ok(full)
}

/// 原生预览所需的附件资料：沿用 `preview_repair_attachment` 的归属/路径校验与预览审计。
pub fn repair_attachment_preview(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    attachment_id: &str,
) -> Result<AttachmentPreview> {
    let full = preview_repair_attachment(pool, auth, order_id, attachment_id)?;
    let conn = pool.get()?;
    let row = conn
        .query_row(
            "SELECT o.order_no, a.stage, a.original_name, a.mime_type, a.size_bytes, a.note,
                    COALESCE(NULLIF(TRIM(u.display_name), ''), a.uploaded_by, '—'), a.uploaded_at
             FROM repair_attachments a
             JOIN repair_orders o ON o.id = a.order_id
             LEFT JOIN users u ON u.id = a.uploaded_by
             WHERE a.id=?1 AND a.order_id=?2",
            params![attachment_id, order_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::msg("附件不存在或不属于当前工单"))?;
    Ok(AttachmentPreview {
        attachment_id: attachment_id.to_string(),
        order_no: row.0,
        stage: AttachmentStage::parse(&row.1).unwrap_or(AttachmentStage::IntakeAppearance),
        original_name: row.2,
        mime_type: row.3,
        size_bytes: row.4,
        note: row.5,
        uploaded_by_name: row.6,
        uploaded_at: row.7,
        path: full.to_string_lossy().into_owned(),
    })
}

/// 删除附件：仅管理员可删除，同时移除文件并写入审计与时间轴事件。
pub fn delete_repair_attachment(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    attachment_id: &str,
) -> Result<()> {
    ensure(auth.role == Role::Admin, "仅管理员可删除附件")?;
    let mut conn = pool.get()?;
    let root = db_base_dir(pool)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let found: Option<(String, String, String)> = tx
        .query_row(
            "SELECT rel_path,stage,original_name FROM repair_attachments WHERE id=?1 AND order_id=?2",
            params![attachment_id, order_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let (rel_path, stage_s, original_name) =
        found.ok_or_else(|| AppError::msg("附件不存在或不属于当前工单"))?;
    ensure(
        rel_path.starts_with(&format!("attachments/repair/{order_id}/"))
            && !rel_path.contains(".."),
        "附件路径非法"
    )?;
    let full = root.join(&rel_path);
    tx.execute(
        "DELETE FROM repair_attachments WHERE id=?1 AND order_id=?2",
        params![attachment_id, order_id],
    )?;
    let stage_label = AttachmentStage::parse(&stage_s)
        .map(|s| s.label())
        .unwrap_or(&stage_s);
    repo::repair_event(
        &tx,
        order_id,
        "auto",
        "attachment_delete",
        &format!("删除{}附件：{}", stage_label, original_name),
        &auth.user_id,
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "delete_repair_attachment",
        "repair_attachments",
        attachment_id,
        &format!("{} {} {}", stage_s, original_name, rel_path),
    )?;
    tx.commit()?;
    // 只在数据库记录已成功提交、确实删除之后移除文件；删除文件失败不逆转已审计的业务结果。
    if full.exists() {
        let _ = std::fs::remove_file(&full);
    }
    Ok(())
}

/// 手工追加维修日志（不可篡改，仅支持追加/管理员作废留审计）。
pub fn add_manual_repair_log(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    content: &str,
) -> Result<String> {
    require_trace_maintainer(auth)?;
    auth.require(Permission::RepairEdit)?;
    let content = content.trim();
    ensure(!content.is_empty(), "手工日志内容不能为空")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure_own_order(&tx, auth, order_id)?;
    let exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM repair_orders WHERE id=?1)",
        [order_id],
        |r| r.get(0),
    )?;
    ensure(exists, "工单不存在")?;
    let id = new_id();
    tx.execute(
        "INSERT INTO repair_events(id,order_id,kind,action,content,operator,created_at)
         VALUES(?1,?2,'manual','manual',?3,?4,?5)",
        params![id, order_id, content, auth.user_id, now_str()],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "add_manual_repair_log",
        "repair_orders",
        order_id,
        content,
    )?;
    tx.commit()?;
    Ok(id)
}

/// 作废日志：不物理删除，保留原始内容并标记作废人/时间，全程审计（仅管理员）。
pub fn void_repair_event(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    event_id: &str,
) -> Result<()> {
    ensure(auth.role == Role::Admin, "仅管理员可作废日志")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let found: Option<(String, Option<String>)> = tx
        .query_row(
            "SELECT content,voided_at FROM repair_events WHERE id=?1 AND order_id=?2",
            params![event_id, order_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (content, voided_at) = found.ok_or_else(|| AppError::msg("日志记录不存在"))?;
    ensure(voided_at.is_none(), "该日志已作废")?;
    let now = now_str();
    tx.execute(
        "UPDATE repair_events SET voided_at=?2, voided_by=?3 WHERE id=?1",
        params![event_id, now, auth.user_id],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "void_repair_event",
        "repair_events",
        event_id,
        &content,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn repair_timeline(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
) -> Result<Vec<TimelineEntry>> {
    auth.require(Permission::RepairCreate)?;
    let conn = pool.get()?;
    ensure_order_access_conn(&conn, auth, order_id)?;
    load_repair_timeline(&conn, order_id)
}

/// 保存交机验机清单（草稿）；取机时由 pickup_repair 校验并固化封存。
pub fn save_repair_inspection(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    items: &[InspectionItemInput],
    remark: &str,
) -> Result<()> {
    require_trace_maintainer(auth)?;
    auth.require(Permission::RepairEdit)?;
    let normalized = validate_inspection_items(items)?;
    let overall = inspection_overall(&normalized);
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure_own_order(&tx, auth, order_id)?;
    let status_s: Option<String> = tx
        .query_row(
            "SELECT status FROM repair_orders WHERE id=?1",
            [order_id],
            |r| r.get(0),
        )
        .optional()?;
    let status = RepairStatus::parse(&status_s.ok_or_else(|| AppError::msg("工单不存在"))?);
    let existing: Option<(String, i64)> = tx
        .query_row(
            "SELECT id,sealed FROM repair_inspections WHERE order_id=?1",
            [order_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((inspection_id, sealed)) = existing {
        if sealed != 0 && auth.role != Role::Admin {
            return Err(AppError::forbidden("已封存的验机记录仅管理员可修改"));
        }
        ensure(
            status == RepairStatus::Ready || (sealed != 0 && status == RepairStatus::Done),
            "仅待取机工单可填写交机验机清单"
        )?;
        tx.execute(
            "UPDATE repair_inspections SET result=?2, remark=?3, updated_at=?4 WHERE id=?1",
            params![inspection_id, overall, remark.trim(), now_str()],
        )?;
        tx.execute(
            "DELETE FROM repair_inspection_items WHERE inspection_id=?1",
            [&inspection_id],
        )?;
        insert_inspection_items(&tx, &inspection_id, &normalized)?;
        repo::audit(
            &tx,
            &auth.user_id,
            if sealed != 0 {
                "modify_sealed_inspection"
            } else {
                "save_repair_inspection"
            },
            "repair_inspections",
            &inspection_id,
            &format!(
                "验机结论：{}（{} 项）{}",
                if overall == "fail" { "不通过" } else { "通过" },
                normalized.len(),
                remark.trim()
            ),
        )?;
    } else {
        ensure(status == RepairStatus::Ready, "仅待取机工单可填写交机验机清单")?;
        let inspection_id = new_id();
        tx.execute(
            "INSERT INTO repair_inspections(id,order_id,result,remark,sealed,updated_at)
             VALUES(?1,?2,?3,?4,0,?5)",
            params![inspection_id, order_id, overall, remark.trim(), now_str()],
        )?;
        insert_inspection_items(&tx, &inspection_id, &normalized)?;
        repo::audit(
            &tx,
            &auth.user_id,
            "save_repair_inspection",
            "repair_inspections",
            &inspection_id,
            &format!("验机结论：{}（{} 项）", if overall == "fail" { "不通过" } else { "通过" }, normalized.len()),
        )?;
        repo::repair_event(
            &tx,
            order_id,
            "auto",
            "inspection_save",
            &format!(
                "保存交机验机清单（{}）",
                if overall == "fail" { "不通过" } else { "通过" }
            ),
            &auth.user_id,
        )?;
    }
    tx.commit()?;
    Ok(())
}

fn insert_inspection_items(
    tx: &rusqlite::Transaction,
    inspection_id: &str,
    items: &[InspectionItemRow],
) -> Result<()> {
    for (idx, it) in items.iter().enumerate() {
        tx.execute(
            "INSERT INTO repair_inspection_items(id,inspection_id,item_key,item_label,result,note,sort_order)
             VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                new_id(),
                inspection_id,
                it.key,
                it.label,
                it.result.as_str(),
                it.note,
                idx as i64
            ],
        )?;
    }
    Ok(())
}

fn repair_net_paid(tx: &rusqlite::Transaction, order_id: &str) -> Result<Cents> {
    tx.query_row(
        "SELECT COALESCE((SELECT SUM(amount) FROM payments WHERE ref_type='repair' AND ref_id=?1 AND kind IN ('deposit','payment')),0)
                - COALESCE((SELECT SUM(amount) FROM payments WHERE ref_type='repair' AND ref_id=?1 AND kind='refund'),0)",
        [order_id],
        |r| r.get(0),
    )
    .map_err(Into::into)
}

fn load_payments(
    conn: &rusqlite::Connection,
    ref_type: &str,
    ref_id: &str,
) -> Result<Vec<PaymentRow>> {
    let mut s = conn.prepare(
        "SELECT kind,method,amount,COALESCE(operator,''),COALESCE(note,''),created_at FROM payments WHERE ref_type=?1 AND ref_id=?2 ORDER BY created_at",
    )?;
    let rows = s.query_map(params![ref_type, ref_id], |r| {
        Ok(PaymentRow {
            kind: r.get(0)?,
            method: r.get(1)?,
            amount: r.get(2)?,
            operator: r.get(3)?,
            note: r.get(4)?,
            created_at: r.get(5)?,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

pub fn login(pool: &SqlitePool, username: &str, password: &str) -> Result<AuthContext> {
    let conn = pool.get()?;
    let (id, role, hash): (String, String, String) = conn
        .query_row(
            "SELECT id, role, password_hash FROM users WHERE username=?1 AND active=1",
            [username],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::msg("账号或密码错误"))?;
    ensure(verify_password(&hash, password), "账号或密码错误")?;
    Ok(AuthContext {
        user_id: id,
        username: username.to_string(),
        role: Role::parse(&role),
    })
}

pub fn change_password(
    pool: &SqlitePool,
    auth: &AuthContext,
    old_password: &str,
    new_password: &str,
) -> Result<()> {
    ensure(new_password.chars().count() >= 6, "新密码至少 6 位")?;
    ensure(old_password != new_password, "新密码不能与原密码相同")?;
    let conn = pool.get()?;
    let hash: String = conn.query_row(
        "SELECT password_hash FROM users WHERE id=?1",
        [&auth.user_id],
        |r| r.get(0),
    )?;
    ensure(verify_password(&hash, old_password), "原密码错误")?;
    let new_hash = hash_password(new_password)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE users SET password_hash=?2 WHERE id=?1",
        params![auth.user_id, new_hash],
    )?;
    repo::audit(&tx, &auth.user_id, "change_password", "users", &auth.user_id, "")?;
    tx.commit()?;
    Ok(())
}

// ───────────────────────── 收银交接班 / 日结 ─────────────────────────

fn shift_summary(conn: &rusqlite::Connection, id: &str) -> Result<ShiftSummary> {
    let mut s = ShiftSummary::default();
    let row = conn.query_row(
        "SELECT s.id,s.shift_no,s.status,s.opened_at,s.opening_cash,s.closed_at,s.counted_cash,COALESCE(s.note,''),
                COALESCE(ou.display_name,ou.username,''),COALESCE(cu.display_name,cu.username,'')
         FROM cashier_shifts s LEFT JOIN users ou ON ou.id=s.opened_by LEFT JOIN users cu ON cu.id=s.closed_by
         WHERE s.id=?1",
        [id],
        |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,Cents>(4)?,r.get::<_,Option<String>>(5)?,r.get::<_,Cents>(6)?,r.get::<_,String>(7)?,r.get::<_,String>(8)?,r.get::<_,String>(9)?)),
    )?;
    s.id=row.0; s.shift_no=row.1; s.status=row.2; s.opened_at=row.3; s.opening_cash=row.4;
    s.closed_at=row.5.unwrap_or_default(); s.counted_cash=row.6; s.note=row.7; s.opened_by=row.8; s.closed_by=row.9;
    let mut stmt = conn.prepare(
        "SELECT method,kind,COALESCE(SUM(amount),0),COUNT(*) FROM payments WHERE shift_id=?1 GROUP BY method,kind ORDER BY method,kind",
    )?;
    let rows = stmt.query_map([id], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,Cents>(2)?,r.get::<_,i64>(3)?)))?;
    for row in rows {
        let (method,kind,amount,count) = row?;
        let line = if let Some(x)=s.methods.iter_mut().find(|x| x.method==method) { x } else {
            s.methods.push(ShiftMethodLine{method:method.clone(),..Default::default()});
            s.methods.last_mut().unwrap()
        };
        if kind == "refund" { line.refund += amount; s.total_refund += amount; }
        else { line.inflow += amount; s.total_inflow += amount; }
        line.count += count;
    }
    s.expected_cash = s.opening_cash + s.methods.iter().filter(|x| x.method=="cash").map(|x| x.inflow-x.refund).sum::<Cents>();
    s.cash_diff = if s.status=="closed" { s.counted_cash - s.expected_cash } else { 0 };
    Ok(s)
}

pub fn current_shift(pool: &SqlitePool) -> Result<Option<ShiftSummary>> {
    let conn=pool.get()?;
    let id: Option<String>=conn.query_row("SELECT id FROM cashier_shifts WHERE status='open' ORDER BY opened_at DESC,id DESC LIMIT 1",[],|r|r.get(0)).optional()?;
    match id { Some(id)=>Ok(Some(shift_summary(&conn,&id)?)), None=>Ok(None) }
}

pub fn latest_closed_shift(pool: &SqlitePool) -> Result<Option<ShiftSummary>> {
    let conn=pool.get()?;
    let id: Option<String>=conn.query_row("SELECT id FROM cashier_shifts WHERE status='closed' ORDER BY closed_at DESC,id DESC LIMIT 1",[],|r|r.get(0)).optional()?;
    match id { Some(id)=>Ok(Some(shift_summary(&conn,&id)?)), None=>Ok(None) }
}

pub fn open_shift(pool: &SqlitePool, auth: &AuthContext, opening_cash: Cents) -> Result<String> {
    auth.require(Permission::Collect)?;
    ensure(opening_cash>=0,"备用金不能为负")?;
    let mut conn=pool.get()?; let tx=conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let open:i64=tx.query_row("SELECT COUNT(*) FROM cashier_shifts WHERE status='open'",[],|r|r.get(0))?;
    ensure(open==0,"已有未交接的班次，请先日结")?;
    let no=repo::next_no(&tx,"shift")?; let id=new_id();
    tx.execute("INSERT INTO cashier_shifts(id,shift_no,status,opened_by,opened_at,opening_cash) VALUES(?1,?2,'open',?3,?4,?5)",params![id,no,auth.user_id,now_str(),opening_cash])?;
    repo::audit(&tx,&auth.user_id,"open_shift","cashier_shifts",&id,&format!("开班 {}，备用金 {} 分",no,opening_cash))?;
    tx.commit()?; Ok(id)
}

pub fn close_shift(pool: &SqlitePool, auth: &AuthContext, counted_cash: Cents, note: &str) -> Result<ShiftSummary> {
    auth.require(Permission::Collect)?;
    ensure(counted_cash>=0,"实点现金不能为负")?;
    let mut conn=pool.get()?; let tx=conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let id:String=tx.query_row("SELECT id FROM cashier_shifts WHERE status='open' ORDER BY opened_at DESC,id DESC LIMIT 1",[],|r|r.get(0)).optional()?.ok_or_else(||AppError::msg("当前没有进行中的班次"))?;
    let s=shift_summary(&tx,&id)?; let note=note.trim();
    ensure(note.chars().count()>=2,"请输入交接备注（至少 2 个字）")?;
    tx.execute("UPDATE cashier_shifts SET status='closed',closed_by=?2,closed_at=?3,counted_cash=?4,note=?5 WHERE id=?1",params![id,auth.user_id,now_str(),counted_cash,note])?;
    repo::audit(&tx,&auth.user_id,"close_shift","cashier_shifts",&id,&format!("日结 {}：收款 {} 分，退款 {} 分，系统应存现金 {} 分，实点 {} 分，差异 {} 分；{}",s.shift_no,s.total_inflow,s.total_refund,s.expected_cash,counted_cash,counted_cash-s.expected_cash,note))?;
    tx.commit()?;
    let conn=pool.get()?; shift_summary(&conn,&id)
}

pub fn list_shifts(pool: &SqlitePool) -> Result<Vec<ShiftSummary>> {
    let conn=pool.get()?;
    let mut st=conn.prepare("SELECT id FROM cashier_shifts ORDER BY opened_at DESC LIMIT 60")?;
    let ids=st.query_map([],|r|r.get::<_,String>(0))?.collect::<std::result::Result<Vec<_>,_>>()?;
    ids.iter().map(|id|shift_summary(&conn,id)).collect()
}

// ───────────────────────── 采购应付 ─────────────────────────

pub fn pay_purchase(pool: &SqlitePool, auth: &AuthContext, order_id: &str, amount: Cents, method: PaymentMethod, note: &str) -> Result<Cents> {
    auth.require(Permission::Collect)?;
    ensure(amount>0,"付款金额必须大于 0")?;
    let mut conn=pool.get()?; let tx=conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (supplier_id,status,total):(Option<String>,String,Cents)=tx.query_row("SELECT supplier_id,status,total FROM purchase_orders WHERE id=?1",[order_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    ensure(status=="received"||status=="partial"||status=="received_partial","仅已入库/部分到货的采购单可登记付款")?;
    let paid:Cents=tx.query_row("SELECT COALESCE(SUM(amount),0) FROM purchase_payments WHERE order_id=?1",[order_id],|r|r.get(0))?;
    ensure(paid+amount<=total,"付款金额不能超过应付余额")?;
    let id=new_id(); let now=now_str();
    tx.execute("INSERT INTO purchase_payments(id,order_id,supplier_id,method,amount,operator,note,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![id,order_id,supplier_id,method.as_str(),amount,auth.user_id,note.trim(),now])?;
    repo::audit(&tx,&auth.user_id,"pay_purchase","purchase_orders",order_id,&format!("采购付款 {} 分（{}），累计付款 {} 分",amount,method.label(),paid+amount))?;
    tx.commit()?; Ok(paid+amount)
}

pub fn list_users(pool: &SqlitePool, auth: &AuthContext) -> Result<Vec<UserRow>> {
    auth.require(Permission::ManageUsers)?;
    let conn = pool.get()?;
    let mut s = conn.prepare(
        "SELECT id,username,display_name,role,commission_rate,active,created_at,COALESCE(email,''),COALESCE(phone,''),COALESCE(entry_time,created_at) FROM users ORDER BY created_at, username",
    )?;
    let rows = s.query_map([], |r| {
        Ok(UserRow {
            id: r.get(0)?,
            username: r.get(1)?,
            display_name: r.get(2)?,
            role: Role::parse(&r.get::<_, String>(3)?),
            commission_rate: r.get(4)?,
            active: r.get::<_, i64>(5)? != 0,
            created_at: r.get(6)?,
            email: r.get(7)?,
            phone: r.get(8)?,
            entry_time: r.get(9)?,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

pub fn save_user(
    pool: &SqlitePool,
    auth: &AuthContext,
    user_id: Option<&str>,
    draft: &UserDraft,
) -> Result<()> {
    auth.require(Permission::ManageUsers)?;
    ensure(
        !draft.username.trim().is_empty() && !draft.display_name.trim().is_empty(),
        "账号与姓名必填"
    )?;
    ensure(
        (0..=10000).contains(&draft.commission_rate),
        "提成比例需在 0~10000 之间（万分比）"
    )?;
    if user_id.is_none() {
        ensure(draft.password.chars().count() >= 6, "密码至少 6 位")?;
    } else if !draft.password.is_empty() {
        ensure(draft.password.chars().count() >= 6, "密码至少 6 位")?;
    }
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let dup: Option<String> = tx
        .query_row(
            "SELECT id FROM users WHERE username=?1 AND id<>COALESCE(?2, '')",
            params![draft.username.trim(), user_id],
            |r| r.get(0),
        )
        .optional()?;
    ensure(dup.is_none(), "账号已存在")?;
    if let Some(uid) = user_id {
        let existing: Option<(String, i64)> = tx
            .query_row(
                "SELECT role,active FROM users WHERE id=?1",
                [uid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (role, active) = existing.ok_or_else(|| AppError::msg("用户不存在"))?;
        if uid == auth.user_id {
            ensure(
                draft.active && draft.role == Role::Admin,
                "不可停用或降级当前登录管理员"
            )?;
        }
        if role == "admin" && active != 0 && (draft.role != Role::Admin || !draft.active) {
            let others: i64 = tx.query_row(
                "SELECT COUNT(*) FROM users WHERE role='admin' AND active=1 AND id<>?1",
                [uid],
                |r| r.get(0),
            )?;
            ensure(others > 0, "至少保留一个启用的管理员")?;
        }
        tx.execute(
            "UPDATE users SET username=?2,display_name=?3,role=?4,commission_rate=?5,active=?6,email=?7,phone=?8,updated_at=?9 WHERE id=?1",
            params![
                uid,
                draft.username.trim(),
                draft.display_name.trim(),
                draft.role.as_str(),
                draft.commission_rate,
                if draft.active { 1 } else { 0 },
                draft.email.trim(),
                draft.phone.trim(),
                now_str()
            ],
        )?;
        if !draft.password.is_empty() {
            let hash = hash_password(&draft.password)?;
            tx.execute(
                "UPDATE users SET password_hash=?2 WHERE id=?1",
                params![uid, hash],
            )?;
        }
        repo::audit(&tx, &auth.user_id, "update_user", "users", uid, &draft.username)?;
    } else {
        let id = new_id();
        let hash = hash_password(&draft.password)?;
        let now = now_str();
        tx.execute(
            "INSERT INTO users(id,username,display_name,password_hash,role,commission_rate,active,created_at,email,phone,entry_time,updated_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?8,?8)",
            params![
                id,
                draft.username.trim(),
                draft.display_name.trim(),
                hash,
                draft.role.as_str(),
                draft.commission_rate,
                if draft.active { 1 } else { 0 },
                now,
                draft.email.trim(),
                draft.phone.trim()
            ],
        )?;
        repo::audit(&tx, &auth.user_id, "create_user", "users", &id, &draft.username)?;
    }
    tx.commit()?;
    Ok(())
}

pub fn load_settings(pool: &SqlitePool) -> Result<StoreSettings> {
    let conn = pool.get()?;
    let d = StoreSettings::default();
    let days = setting_get(&conn, "warranty_days", &d.warranty_days.to_string())
        .parse::<i64>()
        .unwrap_or(d.warranty_days)
        .clamp(1, 3650);
    Ok(StoreSettings {
        store_name: setting_get(&conn, "store_name", &d.store_name),
        warranty_days: days,
        warranty_terms: setting_get(&conn, "warranty_terms", &d.warranty_terms),
        store_phone: setting_get(&conn, "store_phone", &d.store_phone),
        store_address: setting_get(&conn, "store_address", &d.store_address),
        store_logo: setting_get(&conn, "store_logo", &d.store_logo),
        paper_width: setting_get(&conn, "paper_width", &d.paper_width.to_string())
            .parse::<i64>()
            .ok()
            .filter(|w| *w == 58 || *w == 80)
            .unwrap_or(d.paper_width),
    })
}

pub fn save_settings(
    pool: &SqlitePool,
    auth: &AuthContext,
    s: &StoreSettings,
) -> Result<()> {
    auth.require(Permission::ManageSettings)?;
    ensure(!s.store_name.trim().is_empty(), "门店名称必填")?;
    ensure((1..=3650).contains(&s.warranty_days), "保修天数需在 1~3650 之间")?;
    ensure(!s.warranty_terms.trim().is_empty(), "质保条款不能为空")?;
    ensure(
        s.paper_width == 58 || s.paper_width == 80,
        "小票纸张仅支持 58mm 或 80mm",
    )?;
    ensure(
        s.store_phone.trim().chars().count() <= 40,
        "门店电话不能超过 40 个字符",
    )?;
    ensure(
        s.store_address.trim().chars().count() <= 120,
        "门店地址不能超过 120 个字符",
    )?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    setting_set(&tx, "store_name", s.store_name.trim())?;
    setting_set(&tx, "warranty_days", &s.warranty_days.to_string())?;
    setting_set(&tx, "warranty_terms", s.warranty_terms.trim())?;
    setting_set(&tx, "store_phone", s.store_phone.trim())?;
    setting_set(&tx, "store_address", s.store_address.trim())?;
    setting_set(&tx, "store_logo", s.store_logo.trim())?;
    setting_set(&tx, "paper_width", &s.paper_width.to_string())?;
    repo::audit(&tx, &auth.user_id, "save_settings", "settings", "global", &s.store_name)?;
    tx.commit()?;
    Ok(())
}

pub fn list_models(pool: &SqlitePool) -> Result<Vec<Model>> {
    let conn = pool.get()?;
    let mut stmt = conn.prepare("SELECT id, brand, name FROM models ORDER BY brand, name")?;
    let rows = stmt.query_map([], |r| {
        Ok(Model {
            id: r.get(0)?,
            brand: r.get(1)?,
            name: r.get(2)?,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

pub fn list_parts(pool: &SqlitePool, keyword: &str) -> Result<Vec<PartRow>> {
    let conn = pool.get()?;
    let kw = format!("%{}%", keyword.trim());
    let mut stmt = conn.prepare(
        "SELECT p.id,p.sku,p.name,p.category,COALESCE(i.qty,0),COALESCE(i.avg_cost,0),p.sale_price,p.min_qty,
                COALESCE((SELECT group_concat(m.brand||' '||m.name,' / ') FROM part_compat pc JOIN models m ON m.id=pc.model_id WHERE pc.part_id=p.id),''),
                COALESCE(ps.specification_name,''),p.cost_price,p.expiry_date,p.initial_stock,COALESCE(p.remarks,''),COALESCE(p.brand,''),COALESCE(p.barcode,'')
         FROM parts p LEFT JOIN inventory i ON i.part_id=p.id
              LEFT JOIN product_specifications ps ON ps.id=p.specification_id
         WHERE p.active=1 AND (?1='' OR p.sku LIKE ?1 OR p.name LIKE ?1 OR p.barcode LIKE ?1)
         ORDER BY p.name LIMIT 1000",
    )?;
    let rows = stmt.query_map([&kw], |r| {
        Ok(PartRow {
            id: r.get(0)?,
            sku: r.get(1)?,
            name: r.get(2)?,
            category: r.get(3)?,
            qty: r.get(4)?,
            avg_cost: r.get(5)?,
            sale_price: r.get(6)?,
            min_qty: r.get(7)?,
            compat: r.get(8)?,
            specification: r.get(9)?,
            cost_price: r.get(10)?,
            expiry_date: r.get(11)?,
            initial_stock: r.get(12)?,
            remarks: r.get(13)?,
            brand: r.get(14)?,
            barcode: r.get(15)?,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

fn dict_lookup_or_insert(
    tx: &rusqlite::Transaction,
    table: &str,
    name_col: &str,
    prefix: &str,
    name: &str,
) -> Result<Option<String>> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(None);
    }
    let existing: Option<String> = tx
        .query_row(
            &format!("SELECT id FROM {table} WHERE {name_col}=?1"),
            [name],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = existing {
        return Ok(Some(id));
    }
    let id = format!("{prefix}_{}", new_id());
    tx.execute(
        &format!("INSERT INTO {table}(id,{name_col}) VALUES(?1,?2)"),
        params![id, name],
    )?;
    Ok(Some(id))
}

/// 解析适配机型：支持传机型 ID、`品牌 型号` 或 `型号`，未匹配到则自动补建机型档案。
fn resolve_compat_model(tx: &rusqlite::Transaction, token: &str) -> Result<Option<String>> {
    let t = token.trim();
    if t.is_empty() {
        return Ok(None);
    }
    if let Some(id) = tx
        .query_row("SELECT id FROM models WHERE id=?1", [t], |r| r.get::<_, String>(0))
        .optional()?
    {
        return Ok(Some(id));
    }
    if let Some(id) = tx
        .query_row(
            "SELECT id FROM models WHERE (brand||' '||name)=?1 COLLATE NOCASE OR name=?1 COLLATE NOCASE ORDER BY (brand||' '||name)=?1 COLLATE NOCASE DESC LIMIT 1",
            [t],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    {
        return Ok(Some(id));
    }
    let (brand, name) = match t.split_once(|c: char| c.is_whitespace()) {
        Some((b, n)) if !b.trim().is_empty() && !n.trim().is_empty() => {
            (b.trim().to_string(), n.trim().to_string())
        }
        _ => ("其他".to_string(), t.to_string()),
    };
    tx.execute(
        "INSERT OR IGNORE INTO models(id,brand,name) VALUES(?1,?2,?3)",
        params![format!("m_{}", new_id()), brand, name],
    )?;
    let id: String = tx.query_row(
        "SELECT id FROM models WHERE brand=?1 AND name=?2",
        params![brand, name],
        |r| r.get(0),
    )?;
    Ok(Some(id))
}

pub fn save_part(
    pool: &SqlitePool,
    auth: &AuthContext,
    draft: &PartDraft,
    part_id: Option<&str>,
) -> Result<()> {
    auth.require(Permission::Inventory)?;
    ensure(!draft.name.trim().is_empty(), "名称必填")?;
    ensure(
        draft.sale_price >= 0 && draft.cost_price >= 0,
        "售价与参考进价不能为负",
    )?;
    ensure(draft.min_qty >= 0, "低库存阈值不能为负")?;
    ensure(draft.initial_stock >= 0, "初始库存不能为负")?;
    let expiry = if draft.expiry_date <= 0 { 90 } else { draft.expiry_date };
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let spec_id = dict_lookup_or_insert(
        &tx,
        "product_specifications",
        "specification_name",
        "ps",
        &draft.specification,
    )?;
    let id = part_id.map(|s| s.to_string()).unwrap_or_else(new_id);
    let created = now_str();
    let sku = if part_id.is_some() {
        if draft.sku.trim().is_empty() {
            let old: Option<String> = tx
                .query_row("SELECT sku FROM parts WHERE id=?1", [&id], |r| r.get(0))
                .optional()?;
            old.unwrap_or_else(|| format!("PT{}", new_id()))
        } else {
            draft.sku.trim().to_string()
        }
    } else if draft.sku.trim().is_empty() {
        repo::next_no(&tx, "part")?
    } else {
        draft.sku.trim().to_string()
    };
    if part_id.is_some() {
        let barcode = draft.barcode.trim();
        if !barcode.is_empty() {
            let dup: Option<String> = tx
                .query_row(
                    "SELECT id FROM parts WHERE barcode=?1 AND id<>?2",
                    params![barcode, id],
                    |r| r.get(0),
                )
                .optional()?;
            ensure(dup.is_none(), "条形码已被其他配件使用")?;
        }
        tx.execute(
            "UPDATE parts SET sku=?2,name=?3,category=?4,brand=?5,sale_price=?6,min_qty=?7,cost_price=?8,specification_id=?9,expiry_date=?10,remarks=?11,updated_at=?12,barcode=?13 WHERE id=?1",
            params![
                id,
                sku,
                draft.name.trim(),
                draft.category,
                draft.brand,
                draft.sale_price,
                draft.min_qty,
                draft.cost_price,
                spec_id,
                expiry,
                draft.remarks.trim(),
                created,
                barcode
            ],
        )?;
    } else {
        let barcode = draft.barcode.trim();
        if !barcode.is_empty() {
            let dup: Option<String> = tx
                .query_row(
                    "SELECT id FROM parts WHERE barcode=?1 AND id<>?2",
                    params![barcode, id],
                    |r| r.get(0),
                )
                .optional()?;
            ensure(dup.is_none(), "条形码已被其他配件使用")?;
        }
        tx.execute(
            "INSERT INTO parts(id,sku,name,category,brand,unit,cost_price,sale_price,min_qty,active,specification_id,initial_stock,expiry_date,remarks,created_at,updated_at,barcode)
             VALUES(?1,?2,?3,?4,?5,'个',?6,?7,?8,1,?9,?10,?11,?12,?13,?13,?14)",
            params![
                id,
                sku,
                draft.name.trim(),
                draft.category,
                draft.brand,
                draft.cost_price,
                draft.sale_price,
                draft.min_qty,
                spec_id,
                draft.initial_stock,
                expiry,
                draft.remarks.trim(),
                created,
                barcode
            ],
        )?;
        tx.execute(
            "INSERT INTO inventory(part_id,qty,avg_cost,total_amount,updated_at,warehouse_id,store_id,stock_status) VALUES(?1,0,0,0,?2,'wh_central','store_main','alert')",
            params![id, created],
        )?;
        if draft.initial_stock > 0 {
            repo::apply_in(
                &tx,
                &id,
                draft.initial_stock,
                draft.cost_price * 100,
                MoveType::Opening,
                "part",
                &id,
                "期初库存",
                &auth.user_id,
            )?;
        }
    }
    tx.execute("DELETE FROM part_compat WHERE part_id=?1", [&id])?;
    for token in &draft.compat_models {
        if let Some(model_id) = resolve_compat_model(&tx, token)? {
            tx.execute(
                "INSERT OR IGNORE INTO part_compat(part_id,model_id) VALUES(?1,?2)",
                params![id, model_id],
            )?;
        }
    }
    repo::audit(&tx, &auth.user_id, "save_part", "parts", &id, &draft.name)?;
    tx.commit()?;
    Ok(())
}

/// 按维修机型名称查找或补建机型档案，供基础资料维修机型带入维修单使用。
pub fn ensure_model(pool: &SqlitePool, name: &str) -> Result<Model> {
    let display = name.trim();
    ensure(!display.is_empty(), "维修机型不能为空")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let id = resolve_compat_model(&tx, display)?
        .ok_or_else(|| AppError::msg("维修机型不能为空"))?;
    let model = tx.query_row(
        "SELECT id, brand, name FROM models WHERE id=?1",
        [&id],
        |r| {
            Ok(Model {
                id: r.get(0)?,
                brand: r.get(1)?,
                name: r.get(2)?,
            })
        },
    )?;
    tx.commit()?;
    Ok(model)
}

pub fn list_customers(pool: &SqlitePool, keyword: &str) -> Result<Vec<CustomerRow>> {
    let conn = pool.get()?;
    let kw = format!("%{}%", keyword.trim());
    let mut stmt = conn.prepare(
        "SELECT c.id,c.name,c.phone,COALESCE(c.note,''),COALESCE(cc.category_name,''),COALESCE(cl.level_name,''),
                COALESCE(c.contact_person,''),COALESCE(c.email,''),COALESCE(c.address,'')
         FROM customers c
         LEFT JOIN customer_categories cc ON cc.id=c.customer_type
         LEFT JOIN customer_levels cl ON cl.id=c.level_id
         WHERE ?1='' OR c.name LIKE ?1 OR c.phone LIKE ?1
         ORDER BY c.created_at DESC LIMIT 500",
    )?;
    let rows = stmt.query_map([&kw], |r| {
        Ok(CustomerRow {
            id: r.get(0)?,
            name: r.get(1)?,
            phone: r.get(2)?,
            note: r.get(3)?,
            category: r.get(4)?,
            level: r.get(5)?,
            contact_person: r.get(6)?,
            email: r.get(7)?,
            address: r.get(8)?,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

fn find_or_create_customer(tx: &rusqlite::Transaction, name: &str, phone: &str) -> Result<String> {
    let existing: Option<String> = tx
        .query_row("SELECT id FROM customers WHERE phone=?1", [phone], |r| {
            r.get(0)
        })
        .optional()?;
    if let Some(id) = existing {
        return Ok(id);
    }
    let id = new_id();
    let cat = dict_lookup_or_insert(tx, "customer_categories", "category_name", "cc", "个人客户")?;
    let lvl = dict_lookup_or_insert(tx, "customer_levels", "level_name", "cl", "普通客户")?;
    tx.execute(
        "INSERT INTO customers(id,name,phone,note,customer_type,level_id,contact_person,created_at)
         VALUES(?1,?2,?3,'',?4,?5,?2,?6)",
        params![id, name, phone, cat, lvl, now_str()],
    )?;
    Ok(id)
}

pub fn create_customer(
    pool: &SqlitePool,
    auth: &AuthContext,
    name: &str,
    phone: &str,
) -> Result<String> {
    let draft = CustomerDraft {
        name: name.to_string(),
        phone: phone.to_string(),
        note: String::new(),
        category: String::new(),
        level: String::new(),
        contact_person: String::new(),
        email: String::new(),
        address: String::new(),
    };
    save_customer(pool, auth, &draft)
}

pub fn save_customer(
    pool: &SqlitePool,
    auth: &AuthContext,
    draft: &CustomerDraft,
) -> Result<String> {
    auth.require(Permission::RepairCreate)?;
    ensure(
        !draft.name.trim().is_empty() && !draft.phone.trim().is_empty(),
        "姓名与手机号必填",
    )?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let category = if draft.category.trim().is_empty() {
        "个人客户"
    } else {
        draft.category.trim()
    };
    let level = if draft.level.trim().is_empty() {
        "普通客户"
    } else {
        draft.level.trim()
    };
    let cat_id = dict_lookup_or_insert(&tx, "customer_categories", "category_name", "cc", category)?;
    let lvl_id = dict_lookup_or_insert(&tx, "customer_levels", "level_name", "cl", level)?;
    let contact = if draft.contact_person.trim().is_empty() {
        draft.name.trim()
    } else {
        draft.contact_person.trim()
    };
    let existing: Option<String> = tx
        .query_row(
            "SELECT id FROM customers WHERE phone=?1",
            [draft.phone.trim()],
            |r| r.get(0),
        )
        .optional()?;
    let id = if let Some(id) = existing {
        tx.execute(
            "UPDATE customers SET name=?2,note=?3,customer_type=?4,level_id=?5,contact_person=?6,email=?7,address=?8 WHERE id=?1",
            params![
                id,
                draft.name.trim(),
                draft.note.trim(),
                cat_id,
                lvl_id,
                contact,
                draft.email.trim(),
                draft.address.trim()
            ],
        )?;
        id
    } else {
        let id = new_id();
        tx.execute(
            "INSERT INTO customers(id,name,phone,note,customer_type,level_id,contact_person,email,address,created_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![
                id,
                draft.name.trim(),
                draft.phone.trim(),
                draft.note.trim(),
                cat_id,
                lvl_id,
                contact,
                draft.email.trim(),
                draft.address.trim(),
                now_str()
            ],
        )?;
        id
    };
    repo::audit(&tx, &auth.user_id, "save_customer", "customers", &id, draft.name.trim())?;
    tx.commit()?;
    Ok(id)
}

pub fn update_customer(
    pool: &SqlitePool,
    auth: &AuthContext,
    id: &str,
    draft: &CustomerDraft,
) -> Result<()> {
    auth.require(Permission::RepairCreate)?;
    ensure(
        !draft.name.trim().is_empty() && !draft.phone.trim().is_empty(),
        "姓名与手机号必填",
    )?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM customers WHERE id=?1)",
        [id],
        |r| r.get(0),
    )?;
    ensure(exists, "客户不存在")?;
    let dup: Option<String> = tx
        .query_row(
            "SELECT id FROM customers WHERE phone=?1 AND id<>?2",
            params![draft.phone.trim(), id],
            |r| r.get(0),
        )
        .optional()?;
    ensure(dup.is_none(), "该手机号已被其他客户使用")?;
    let category = if draft.category.trim().is_empty() {
        "个人客户"
    } else {
        draft.category.trim()
    };
    let level = if draft.level.trim().is_empty() {
        "普通客户"
    } else {
        draft.level.trim()
    };
    let cat_id = dict_lookup_or_insert(&tx, "customer_categories", "category_name", "cc", category)?;
    let lvl_id = dict_lookup_or_insert(&tx, "customer_levels", "level_name", "cl", level)?;
    let contact = if draft.contact_person.trim().is_empty() {
        draft.name.trim()
    } else {
        draft.contact_person.trim()
    };
    tx.execute(
        "UPDATE customers SET name=?2,phone=?3,note=?4,customer_type=?5,level_id=?6,contact_person=?7,email=?8,address=?9 WHERE id=?1",
        params![
            id,
            draft.name.trim(),
            draft.phone.trim(),
            draft.note.trim(),
            cat_id,
            lvl_id,
            contact,
            draft.email.trim(),
            draft.address.trim()
        ],
    )?;
    repo::audit(&tx, &auth.user_id, "update_customer", "customers", id, draft.name.trim())?;
    tx.commit()?;
    Ok(())
}

pub fn delete_customer(pool: &SqlitePool, auth: &AuthContext, id: &str) -> Result<()> {
    auth.require(Permission::RepairCreate)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let refs: i64 = tx.query_row(
        "SELECT (SELECT COUNT(*) FROM repair_orders WHERE customer_id=?1)
              + (SELECT COUNT(*) FROM devices WHERE customer_id=?1)
              + (SELECT COUNT(*) FROM orders WHERE customer_id=?1)
              + (SELECT COUNT(*) FROM recycle_orders WHERE customer_id=?1)",
        [id],
        |r| r.get(0),
    )?;
    ensure(refs == 0, "该客户已有工单、销售单或回收单记录，无法删除")?;
    let name: String = tx
        .query_row("SELECT name FROM customers WHERE id=?1", [id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| AppError::msg("客户不存在"))?;
    tx.execute("DELETE FROM customers WHERE id=?1", [id])?;
    repo::audit(&tx, &auth.user_id, "delete_customer", "customers", id, &name)?;
    tx.commit()?;
    Ok(())
}

pub fn create_repair(pool: &SqlitePool, auth: &AuthContext, draft: &RepairDraft) -> Result<String> {
    auth.require(Permission::RepairCreate)?;
    ensure(
        !draft.customer_name.trim().is_empty()
            && !draft.phone.trim().is_empty()
            && !draft.fault_desc.trim().is_empty(),
        "客户、手机号与故障描述必填",
    )?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let customer_id = find_or_create_customer(&tx, draft.customer_name.trim(), draft.phone.trim())?;
    let model: Option<(String, String)> = tx
        .query_row(
            "SELECT id, brand FROM models WHERE id=?1",
            [&draft.model_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (model_id, brand) = model.ok_or_else(|| AppError::msg("请选择有效机型"))?;
    let imei = draft.imei.trim();
    let device_id = if imei.is_empty() {
        let id = new_id();
        tx.execute(
            "INSERT INTO devices(id,customer_id,brand,model_id,imei) VALUES(?1,?2,?3,?4,NULL)",
            params![id, customer_id, brand, model_id],
        )?;
        id
    } else {
        let existing: Option<(String, String)> = tx
            .query_row(
                "SELECT id, customer_id FROM devices WHERE imei=?1",
                [imei],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match existing {
            Some((id, owner)) => {
                ensure(owner == customer_id, "该 IMEI 已登记在其他客户名下")?;
                id
            }
            None => {
                let id = new_id();
                tx.execute(
                    "INSERT INTO devices(id,customer_id,brand,model_id,imei) VALUES(?1,?2,?3,?4,?5)",
                    params![id, customer_id, brand, model_id, imei],
                )?;
                id
            }
        }
    };
    let id = new_id();
    let no = repo::next_no(&tx, "repair")?;
    let technician: Option<String> = if auth.role == Role::Technician {
        Some(auth.user_id.clone())
    } else {
        None
    };
    let now = now_str();
    // 同一设备仍在历史质保期内：关联原工单与原质保单，整单标记为质保免单。
    let active_warranty: Option<(String, String)> = tx
        .query_row(
            "SELECT w.id, w.order_id FROM warranties w
             WHERE w.device_id=?1 AND w.start_at<=?2 AND w.end_at>=?2
             ORDER BY w.end_at DESC, w.start_at DESC LIMIT 1",
            params![device_id, &now],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (parent_order_id, warranty_id, warranty_free) = match active_warranty {
        Some((wid, oid)) => (Some(oid), Some(wid), 1i64),
        None => (None, None, 0i64),
    };
    tx.execute(
        "INSERT INTO repair_orders(id,order_no,customer_id,device_id,parent_order_id,warranty_id,warranty_free,fault_desc,status,technician,serial_number,created_at,updated_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,'pending',?9,?10,?11,?11)",
        params![
            id,
            no,
            customer_id,
            device_id,
            parent_order_id,
            warranty_id,
            warranty_free,
            draft.fault_desc.trim(),
            technician,
            if imei.is_empty() { None } else { Some(imei) },
            &now
        ],
    )?;
    tx.execute(
        "INSERT INTO repair_logs(id,order_id,from_status,to_status,operator,note,created_at) VALUES(?1,?2,NULL,'pending',?3,'创建工单',?4)",
        params![new_id(), id, auth.user_id, now_str()],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "create_repair",
        "repair_orders",
        &id,
        &draft.fault_desc,
    )?;
    repo::repair_event(
        &tx,
        &id,
        "auto",
        "create",
        &format!("创建工单：{}", draft.fault_desc.trim()),
        &auth.user_id,
    )?;
    tx.commit()?;
    Ok(id)
}

pub fn update_fault(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    fault_desc: &str,
) -> Result<()> {
    auth.require(Permission::RepairEdit)?;
    ensure(!fault_desc.trim().is_empty(), "故障描述不能为空")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status = repo::load_status(&tx, order_id)?;
    ensure(
        !matches!(
            status,
            RepairStatus::Done | RepairStatus::Cancelled | RepairStatus::Unrepairable
        ),
        "当前状态不可修改故障描述",
    )?;
    ensure_own_order(&tx, auth, order_id)?;
    tx.execute(
        "UPDATE repair_orders SET fault_desc=?2, updated_at=?3 WHERE id=?1",
        params![order_id, fault_desc.trim(), now_str()],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "update_fault",
        "repair_orders",
        order_id,
        fault_desc.trim(),
    )?;
    repo::repair_event(
        &tx,
        order_id,
        "auto",
        "update_fault",
        &format!("修改故障描述：{}", fault_desc.trim()),
        &auth.user_id,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn assign_technician(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    technician_id: &str,
) -> Result<()> {
    auth.require(Permission::RepairEdit)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status = repo::load_status(&tx, order_id)?;
    ensure(
        matches!(
            status,
            RepairStatus::Pending
                | RepairStatus::Inspect
                | RepairStatus::Quoted
                | RepairStatus::Repairing
        ),
        "当前状态不可分配技师",
    )?;
    let active: Option<i64> = tx
        .query_row(
            "SELECT active FROM users WHERE id=?1",
            [technician_id],
            |r| r.get(0),
        )
        .optional()?;
    let active = active.ok_or_else(|| AppError::msg("技师账号不存在"))?;
    ensure(active != 0, "技师账号已停用")?;
    let current: Option<String> = repo::technician_of(&tx, order_id)?;
    if auth.role == Role::Technician {
        ensure(
            current.as_deref().is_none() || current.as_deref() == Some(auth.user_id.as_str()),
            "仅可操作自己的工单",
        )?;
    }
    tx.execute(
        "UPDATE repair_orders SET technician=?2, updated_at=?3 WHERE id=?1",
        params![order_id, technician_id, now_str()],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "assign_technician",
        "repair_orders",
        order_id,
        technician_id,
    )?;
    repo::repair_event(
        &tx,
        order_id,
        "auto",
        "assign_technician",
        &format!("分配技师：{}", technician_id),
        &auth.user_id,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn start_inspect(pool: &SqlitePool, auth: &AuthContext, order_id: &str) -> Result<()> {
    auth.require(Permission::RepairEdit)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure_own_order(&tx, auth, order_id)?;
    let tech = repo::technician_of(&tx, order_id)?;
    if tech.is_none() && auth.role != Role::Technician {
        tx.execute(
            "UPDATE repair_orders SET technician=?2 WHERE id=?1",
            params![order_id, auth.user_id],
        )?;
    }
    repo::set_status(
        &tx,
        order_id,
        RepairStatus::Inspect,
        &auth.user_id,
        "开始检测",
        true,
    )?;
    repo::repair_event(&tx, order_id, "auto", "inspect", "开始检测", &auth.user_id)?;
    tx.commit()?;
    Ok(())
}

pub fn mark_unrepairable(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    reason: &str,
) -> Result<()> {
    auth.require(Permission::RepairEdit)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure_own_order(&tx, auth, order_id)?;
    repo::set_status(
        &tx,
        order_id,
        RepairStatus::Unrepairable,
        &auth.user_id,
        if reason.trim().is_empty() { "无法修复" } else { reason.trim() },
        true,
    )?;
    repo::repair_event(
        &tx,
        order_id,
        "auto",
        "unrepairable",
        if reason.trim().is_empty() { "无法修复" } else { reason.trim() },
        &auth.user_id,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn mark_outsourced(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    note: &str,
) -> Result<()> {
    auth.require(Permission::RepairEdit)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure_own_order(&tx, auth, order_id)?;
    repo::set_status(
        &tx,
        order_id,
        RepairStatus::Outsourced,
        &auth.user_id,
        if note.trim().is_empty() { "转寄修" } else { note.trim() },
        true,
    )?;
    repo::repair_event(
        &tx,
        order_id,
        "auto",
        "outsourced",
        if note.trim().is_empty() { "转寄修" } else { note.trim() },
        &auth.user_id,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn resume_repair(pool: &SqlitePool, auth: &AuthContext, order_id: &str) -> Result<()> {
    auth.require(Permission::RepairEdit)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure_own_order(&tx, auth, order_id)?;
    repo::set_status(
        &tx,
        order_id,
        RepairStatus::Repairing,
        &auth.user_id,
        "寄修返回",
        true,
    )?;
    repo::repair_event(&tx, order_id, "auto", "resume", "寄修返回", &auth.user_id)?;
    tx.commit()?;
    Ok(())
}

pub fn reopen_repair(pool: &SqlitePool, auth: &AuthContext, order_id: &str) -> Result<()> {
    auth.require(Permission::RepairEdit)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status = repo::load_status(&tx, order_id)?;
    match status {
        RepairStatus::Ready => {
            ensure_own_order(&tx, auth, order_id)?;
            repo::set_status(
                &tx,
                order_id,
                RepairStatus::Repairing,
                &auth.user_id,
                "重新打开工单",
                true,
            )?;
        }
        RepairStatus::Cancelled | RepairStatus::Unrepairable => {
            ensure(auth.role == Role::Admin, "重新打开已取消/无法修复工单仅管理员可操作")?;
            repo::set_status(
                &tx,
                order_id,
                RepairStatus::Pending,
                &auth.user_id,
                "重新打开工单",
                true,
            )?;
        }
        _ => return Err(AppError::msg("当前工单状态不可重新打开")),
    }
    repo::repair_event(&tx, order_id, "auto", "reopen", "重新打开工单", &auth.user_id)?;
    tx.commit()?;
    Ok(())
}

pub fn set_quote(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    items: &[QuoteItem],
) -> Result<()> {
    let discounts = vec![0; items.len()];
    set_quote_discounted(pool, auth, order_id, items, &discounts, 0)
}

/// 保存报价：支持逐项优惠和整单优惠；质保期内返修的工单自动按 0 元免单。
pub fn set_quote_discounted(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    items: &[QuoteItem],
    line_discounts: &[Cents],
    order_discount: Cents,
) -> Result<()> {
    auth.require(Permission::Quote)?;
    ensure(!items.is_empty(), "报价明细不能为空")?;
    ensure(
        line_discounts.len() == items.len(),
        "报价明细与优惠数量不一致",
    )?;
    ensure(order_discount >= 0, "整单优惠不能为负")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status = repo::load_status(&tx, order_id)?;
    ensure(
        status == RepairStatus::Inspect || status == RepairStatus::Quoted,
        "仅检测中或待报价可修改报价",
    )?;
    let net_paid = repair_net_paid(&tx, order_id)?;
    for (idx, it) in items.iter().enumerate() {
        ensure(!it.name.trim().is_empty(), "报价项目名称必填")?;
        ensure(it.qty > 0, "报价数量必须大于 0")?;
        ensure(it.unit_price >= 0, "报价单价不能为负")?;
        let gross = it.qty.saturating_mul(it.unit_price);
        ensure(
            line_discounts[idx] >= 0 && line_discounts[idx] <= gross,
            &format!("第 {} 行优惠不能超过该项小计", idx + 1),
        )?;
    }
    let warranty_free: i64 = tx.query_row(
        "SELECT COALESCE(warranty_free,0) FROM repair_orders WHERE id=?1",
        [order_id],
        |r| r.get(0),
    )?;
    tx.execute(
        "DELETE FROM repair_quote_items WHERE order_id=?1",
        [order_id],
    )?;
    let mut subtotal_after_lines = 0i64;
    for (idx, it) in items.iter().enumerate() {
        let gross = it.qty.saturating_mul(it.unit_price);
        let line_discount = line_discounts[idx];
        subtotal_after_lines += gross - line_discount;
        tx.execute(
            "INSERT INTO repair_quote_items(id,order_id,item_type,part_id,name,qty,unit_price,discount) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![new_id(), order_id, if it.is_labor { "labor" } else { "part" }, it.part_id, it.name.trim(), it.qty, it.unit_price, line_discount],
        )?;
    }
    if warranty_free != 0 {
        // 质保免单：保留原价明细，整单优惠等于折后小计，应收固定 0。
        let effective_discount = subtotal_after_lines;
        ensure(net_paid == 0, "该工单已有收款，请先退款后再调整为质保免单")?;
        tx.execute(
            "UPDATE repair_orders SET quoted_fee=0, quote_discount=?2, updated_at=?3 WHERE id=?1",
            params![order_id, effective_discount, now_str()],
        )?;
        audit_quote_status(&tx, auth, order_id, status, "质保免单")?;
        tx.commit()?;
        return Ok(());
    }
    ensure(
        order_discount <= subtotal_after_lines,
        "整单优惠不能超过折后小计",
    )?;
    let total = subtotal_after_lines - order_discount;
    // 已收定金/部分款不能高于折后应收，避免出现负的待收余额。
    ensure(
        net_paid <= total,
        "已收款项超过新报价应收，请先退款后再修改报价",
    )?;
    tx.execute(
        "UPDATE repair_orders SET quoted_fee=?2, quote_discount=?3, updated_at=?4 WHERE id=?1",
        params![order_id, total, order_discount, now_str()],
    )?;
    let detail = if order_discount > 0 {
        format!("{} 元（整单优惠 {} 元）", total / 100, order_discount / 100)
    } else {
        format!("{} 元", total / 100)
    };
    audit_quote_status(&tx, auth, order_id, status, &detail)?;
    tx.commit()?;
    Ok(())
}

fn audit_quote_status(
    tx: &rusqlite::Transaction,
    auth: &AuthContext,
    order_id: &str,
    status: RepairStatus,
    detail: &str,
) -> Result<()> {
    if status == RepairStatus::Inspect {
        repo::set_status(
            tx,
            order_id,
            RepairStatus::Quoted,
            &auth.user_id,
            "提交报价",
            true,
        )?;
    }
    repo::audit(
        tx,
        &auth.user_id,
        "set_quote",
        "repair_orders",
        order_id,
        detail,
    )?;
    repo::repair_event(
        tx,
        order_id,
        "auto",
        "quote",
        &format!("保存报价：{}", detail),
        &auth.user_id,
    )?;
    Ok(())
}

pub fn confirm_quote(pool: &SqlitePool, auth: &AuthContext, order_id: &str) -> Result<()> {
    auth.require(Permission::Quote)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    repo::set_status(
        &tx,
        order_id,
        RepairStatus::Repairing,
        &auth.user_id,
        "客户确认报价",
        true,
    )?;
    repo::repair_event(
        &tx,
        order_id,
        "auto",
        "confirm_quote",
        "客户确认报价",
        &auth.user_id,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn consume_parts(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    items: &[ConsumeItem],
) -> Result<()> {
    auth.require(Permission::Consume)?;
    ensure(!items.is_empty(), "领料明细不能为空")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status = repo::load_status(&tx, order_id)?;
    ensure(
        matches!(status, RepairStatus::Quoted | RepairStatus::Repairing),
        "当前状态不可领料",
    )?;
    ensure_own_order(&tx, auth, order_id)?;
    for it in items {
        ensure(it.qty > 0, "领料数量必须大于 0")?;
        if it.charge_type != ChargeType::SelfSupplied {
            ensure(!it.part_id.trim().is_empty(), "请选择领料配件")?;
            let active: Option<i64> = tx
                .query_row(
                    "SELECT active FROM parts WHERE id=?1",
                    [&it.part_id],
                    |r| r.get(0),
                )
                .optional()?;
            ensure(active == Some(1), "配件不存在或已停用")?;
        }
    }
    let mut total = 0i64;
    for it in items {
        let (unit4, cost, move_id) = if it.charge_type == ChargeType::SelfSupplied {
            (0i64, 0i64, None)
        } else {
            let (_, avg4, _) = repo::load_inventory(&tx, &it.part_id)?;
            let (cost, move_id) = repo::apply_out(
                &tx,
                &it.part_id,
                it.qty,
                MoveType::OutRepair,
                "repair",
                order_id,
                "领料",
                &auth.user_id,
            )
            .map_err(|e| AppError::msg(format!("{}：{}", it.name, e)))?;
            (avg4, cost, Some(move_id))
        };
        let name = if it.name.trim().is_empty() {
            if it.part_id.is_empty() {
                "自带件".to_string()
            } else {
                repo::part_name(&tx, &it.part_id)?
            }
        } else {
            it.name.trim().to_string()
        };
        tx.execute(
            "INSERT INTO repair_part_usages(id,order_id,part_id,name,qty,unit_cost,cost_amount,charge_type,stock_move_id,note,created_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,'',?10)",
            params![new_id(), order_id, if it.charge_type == ChargeType::SelfSupplied { None::<&str> } else { Some(it.part_id.as_str()) }, name, it.qty, unit4, cost, it.charge_type.as_str(), move_id, now_str()],
        )?;
        total += cost;
    }
    tx.execute(
        "UPDATE repair_orders SET parts_cost=parts_cost+?2, updated_at=?3 WHERE id=?1",
        params![order_id, total, now_str()],
    )?;
    if status == RepairStatus::Quoted {
        repo::set_status(
            &tx,
            order_id,
            RepairStatus::Repairing,
            &auth.user_id,
            "领料",
            true,
        )?;
    }
    repo::audit(
        &tx,
        &auth.user_id,
        "consume_parts",
        "repair_orders",
        order_id,
        &format!("成本 {} 分", total),
    )?;
    repo::repair_event(
        &tx,
        order_id,
        "auto",
        "consume_parts",
        &format!("领料 {} 项，成本 {} 分", items.len(), total),
        &auth.user_id,
    )?;
    tx.commit()?;
    Ok(())
}

/// 修改已领料记录：退回旧领料（剩余未退部分）并按新配件重新出库，原子更新库存与工单成本
pub fn replace_consumed_part(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    usage_id: &str,
    item: &ConsumeItem,
) -> Result<()> {
    auth.require(Permission::Consume)?;
    auth.require(Permission::ReturnParts)?;
    ensure(item.qty > 0, "领料数量必须大于 0")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status = repo::load_status(&tx, order_id)?;
    ensure(
        matches!(status, RepairStatus::Quoted | RepairStatus::Repairing),
        "当前状态不可修改领料"
    )?;
    ensure_own_order(&tx, auth, order_id)?;
    if item.charge_type != ChargeType::SelfSupplied {
        ensure(!item.part_id.trim().is_empty(), "请选择领料配件")?;
        let active: Option<i64> = tx
            .query_row(
                "SELECT active FROM parts WHERE id=?1",
                [&item.part_id],
                |r| r.get(0),
            )
            .optional()?;
        ensure(active == Some(1), "配件不存在或已停用")?;
    }
    let found: Option<(Option<String>, String, i64, i64, Cost4)> = tx
        .query_row(
            "SELECT part_id,name,qty,returned_qty,unit_cost FROM repair_part_usages WHERE id=?1 AND order_id=?2",
            params![usage_id, order_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    let (old_part_id, old_name, old_qty, old_returned, old_unit4) =
        found.ok_or_else(|| AppError::msg("领料记录不存在"))?;
    let old_remain = old_qty - old_returned;
    ensure(old_remain > 0, "该领料记录已全部退料，无需修改")?;
    let mut cost_delta: Cents = 0;
    if let Some(part_id) = &old_part_id {
        repo::apply_in(
            &tx,
            part_id,
            old_remain,
            old_unit4,
            MoveType::InRepairReturn,
            "repair",
            order_id,
            "修改领料退回旧配件",
            &auth.user_id,
        )?;
        cost_delta -= (old_remain * old_unit4 + 50) / 100;
    }
    let (unit4, cost, move_id) = if item.charge_type == ChargeType::SelfSupplied {
        (0i64, 0i64, None)
    } else {
        let (_, avg4, _) = repo::load_inventory(&tx, &item.part_id)?;
        let (cost, move_id) = repo::apply_out(
            &tx,
            &item.part_id,
            item.qty,
            MoveType::OutRepair,
            "repair",
            order_id,
            "修改领料",
            &auth.user_id,
        )
        .map_err(|e| AppError::msg(format!("{}：{}", item.name, e)))?;
        (avg4, cost, Some(move_id))
    };
    let name = if item.name.trim().is_empty() {
        if item.part_id.is_empty() {
            "自带件".to_string()
        } else {
            repo::part_name(&tx, &item.part_id)?
        }
    } else {
        item.name.trim().to_string()
    };
    let new_part_id: Option<&str> = if item.charge_type == ChargeType::SelfSupplied {
        None
    } else {
        Some(item.part_id.as_str())
    };
    tx.execute(
        "UPDATE repair_part_usages SET part_id=?2,name=?3,qty=?4,returned_qty=0,unit_cost=?5,cost_amount=?6,charge_type=?7,stock_move_id=?8,note='' WHERE id=?1",
        params![usage_id, new_part_id, name, item.qty, unit4, cost, item.charge_type.as_str(), move_id],
    )?;
    cost_delta += cost;
    tx.execute(
        "UPDATE repair_orders SET parts_cost=MAX(0,parts_cost+?2), updated_at=?3 WHERE id=?1",
        params![order_id, cost_delta, now_str()],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "replace_consumed_part",
        "repair_orders",
        order_id,
        &format!("{} ×{} -> {} ×{}", old_name, old_remain, name, item.qty),
    )?;
    repo::repair_event(
        &tx,
        order_id,
        "auto",
        "replace_consumed_part",
        &format!("修改领料：{} ×{} -> {} ×{}", old_name, old_remain, name, item.qty),
        &auth.user_id,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn return_parts(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    items: &[ReturnItem],
) -> Result<()> {
    auth.require(Permission::ReturnParts)?;
    ensure(!items.is_empty(), "退料明细不能为空")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure_own_order(&tx, auth, order_id)?;
    let status = repo::load_status(&tx, order_id)?;
    ensure(
        matches!(
            status,
            RepairStatus::Quoted
                | RepairStatus::Repairing
                | RepairStatus::Ready
                | RepairStatus::Unrepairable
                | RepairStatus::Outsourced
                | RepairStatus::Cancelled
        ),
        "当前状态不可退料",
    )?;
    let mut total = 0i64;
    for it in items {
        let found: Option<(Option<String>, String, i64, i64, Cost4)> = tx
            .query_row(
                "SELECT part_id,name,qty,returned_qty,unit_cost FROM repair_part_usages WHERE id=?1 AND order_id=?2",
                params![it.usage_id, order_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;
        let (part_id, name, qty, returned, unit_cost) =
            found.ok_or_else(|| AppError::msg("领料记录不存在"))?;
        let part_id = part_id.ok_or_else(|| AppError::msg("自带件无需退料"))?;
        let remain = qty - returned;
        ensure(it.qty > 0 && it.qty <= remain, "退料数量超限")?;
        let _move_id = repo::apply_in(
            &tx,
            &part_id,
            it.qty,
            unit_cost,
            MoveType::InRepairReturn,
            "repair",
            order_id,
            "退料",
            &auth.user_id,
        )?;
        let amount = (it.qty * unit_cost + 50) / 100;
        tx.execute("UPDATE repair_part_usages SET returned_qty=returned_qty+?2, cost_amount=MAX(0,cost_amount-?3) WHERE id=?1", params![it.usage_id, it.qty, amount])?;
        total += amount;
        let _ = name;
    }
    tx.execute(
        "UPDATE repair_orders SET parts_cost=MAX(0,parts_cost-?2), updated_at=?3 WHERE id=?1",
        params![order_id, total, now_str()],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "return_parts",
        "repair_orders",
        order_id,
        &format!("退料成本 {} 分", total),
    )?;
    repo::repair_event(
        &tx,
        order_id,
        "auto",
        "return_parts",
        &format!("退料成本 {} 分", total),
        &auth.user_id,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn finish_repair(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    final_fee: Cents,
) -> Result<()> {
    auth.require(Permission::RepairEdit)?;
    ensure(final_fee >= 0, "应收金额不能为负")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure_own_order(&tx, auth, order_id)?;
    let status = repo::load_status(&tx, order_id)?;
    ensure(
        status == RepairStatus::Repairing,
        "仅维修中的工单可完工",
    )?;
    let warranty_free: i64 = tx.query_row(
        "SELECT COALESCE(warranty_free,0) FROM repair_orders WHERE id=?1",
        [order_id],
        |r| r.get(0),
    )?;
    // 质保期内返修免单，完工应收固定为 0（忽略手工填写的金额）。
    let final_fee = if warranty_free != 0 { 0 } else { final_fee };
    // 报价中关联了库存配件的项目，完工时自动出库并登记领料成本
    let mut quoted_parts: Vec<(String, i64)> = Vec::new();
    {
        let mut s = tx.prepare(
            "SELECT qi.part_id, SUM(qi.qty)
             FROM repair_quote_items qi
             JOIN parts p ON p.id=qi.part_id AND p.active=1
             WHERE qi.order_id=?1 AND qi.part_id IS NOT NULL AND qi.item_type!='labor'
             GROUP BY qi.part_id",
        )?;
        for row in s.query_map([order_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })? {
            quoted_parts.push(row?);
        }
    }
    let mut auto_cost = 0i64;
    for (part_id, qty) in quoted_parts {
        if qty <= 0 {
            continue;
        }
        let pname = repo::part_name(&tx, &part_id)?;
        let already: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM repair_part_usages WHERE order_id=?1 AND (part_id=?2 OR (charge_type='self_supplied' AND name=?3)))",
            params![order_id, part_id, pname],
            |r| r.get(0),
        )?;
        if already {
            continue;
        }
        let (_, avg4, _) = repo::load_inventory(&tx, &part_id)?;
        let (cost, move_id) = repo::apply_out(
            &tx,
            &part_id,
            qty,
            MoveType::OutRepair,
            "repair",
            order_id,
            "完工自动出库",
            &auth.user_id,
        )
        .map_err(|e| AppError::msg(format!("{}：{}", pname, e)))?;
        tx.execute(
            "INSERT INTO repair_part_usages(id,order_id,part_id,name,qty,unit_cost,cost_amount,charge_type,stock_move_id,note,created_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,'normal',?8,'完工自动出库',?9)",
            params![new_id(), order_id, part_id, pname, qty, avg4, cost, move_id, now_str()],
        )?;
        auto_cost += cost;
    }
    if auto_cost > 0 {
        tx.execute(
            "UPDATE repair_orders SET parts_cost=parts_cost+?2, updated_at=?3 WHERE id=?1",
            params![order_id, auto_cost, now_str()],
        )?;
    }
    tx.execute(
        "UPDATE repair_orders SET final_fee=?2, finished_at=?3, updated_at=?3 WHERE id=?1",
        params![order_id, final_fee, now_str()],
    )?;
    repo::set_status(
        &tx,
        order_id,
        RepairStatus::Ready,
        &auth.user_id,
        "完工待取机",
        true,
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "finish_repair",
        "repair_orders",
        order_id,
        &format!("应收 {} 分", final_fee),
    )?;
    repo::repair_event(
        &tx,
        order_id,
        "auto",
        "finish",
        &format!("完成维修，应收 {} 分", final_fee),
        &auth.user_id,
    )?;
    tx.commit()?;
    Ok(())
}

fn ensure_warranty(tx: &rusqlite::Transaction, order_id: &str) -> Result<()> {
    let exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM warranties WHERE order_id=?1)",
        [order_id],
        |r| r.get(0),
    )?;
    if exists {
        return Ok(());
    }
    let device_id: Option<String> = tx
        .query_row(
            "SELECT device_id FROM repair_orders WHERE id=?1",
            [order_id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let days = setting_get(tx, "warranty_days", "90")
        .parse::<i64>()
        .unwrap_or(90)
        .clamp(1, 3650);
    let terms = setting_get(tx, "warranty_terms", &format!("保修 {days} 天"));
    let start = chrono::Local::now();
    tx.execute(
        "INSERT INTO warranties(id,order_id,device_id,start_at,end_at,terms) VALUES(?1,?2,?3,?4,?5,?6)",
        params![new_id(), order_id, device_id, start.to_rfc3339(), (start + chrono::Duration::days(days)).to_rfc3339(), terms],
    )?;
    Ok(())
}

pub fn add_deposit(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    amount: Cents,
    method: PaymentMethod,
) -> Result<()> {
    add_deposit_mixed(pool, auth, order_id, &[(method, amount)])
}

pub fn add_deposit_mixed(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    payments: &[(PaymentMethod, Cents)],
) -> Result<()> {
    auth.require(Permission::Collect)?;
    let amount = validate_tenders(payments)?;
    ensure(amount > 0, "定金金额必须大于 0")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status = repo::load_status(&tx, order_id)?;
    ensure(
        !matches!(
            status,
            RepairStatus::Done
                | RepairStatus::Cancelled
                | RepairStatus::Unrepairable
                | RepairStatus::Outsourced
        ),
        "当前工单状态不可收定金",
    )?;
    let warranty_free: i64 = tx.query_row(
        "SELECT COALESCE(warranty_free,0) FROM repair_orders WHERE id=?1",
        [order_id],
        |r| r.get(0),
    )?;
    ensure(warranty_free == 0, "质保免单工单无需收取定金")?;
    for (method, part) in payments {
        if *part > 0 {
            add_payment(&tx, "repair", order_id, "deposit", *method, *part, &auth.user_id, "定金")?;
        }
    }
    tx.execute(
        "UPDATE repair_orders SET deposit=deposit+?2, updated_at=?3 WHERE id=?1",
        params![order_id, amount, now_str()],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "add_deposit",
        "repair_orders",
        order_id,
        &format!("定金 {} 分（{}）", amount, tender_text(payments)),
    )?;
    repo::repair_event(
        &tx,
        order_id,
        "auto",
        "add_deposit",
        &format!("收定金 {} 分（{}）", amount, tender_text(payments)),
        &auth.user_id,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn pay_repair(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    amount: Cents,
    method: PaymentMethod,
) -> Result<()> {
    pay_repair_mixed(pool, auth, order_id, &[(method, amount)])
}

pub fn pay_repair_mixed(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    payments: &[(PaymentMethod, Cents)],
) -> Result<()> {
    auth.require(Permission::Collect)?;
    let amount = validate_tenders(payments)?;
    ensure(amount > 0, "收款金额必须大于 0")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status = repo::load_status(&tx, order_id)?;
    ensure(
        status == RepairStatus::Ready,
        "仅待取机工单可收尾款，请先完成维修",
    )?;
    let final_fee: Cents = tx.query_row(
        "SELECT final_fee FROM repair_orders WHERE id=?1",
        [order_id],
        |r| r.get(0),
    )?;
    let paid_before = repair_net_paid(&tx, order_id)?;
    let due = (final_fee - paid_before).max(0);
    ensure(due > 0, "该工单已收清款项")?;
    ensure(amount <= due, "收款金额超过应收余额")?;
    for (method, part) in payments {
        if *part > 0 {
            add_payment(&tx, "repair", order_id, "payment", *method, *part, &auth.user_id, "尾款")?;
        }
    }
    let paid = paid_before + amount;
    tx.execute(
        "UPDATE repair_orders SET updated_at=?2 WHERE id=?1",
        params![order_id, now_str()],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "pay_repair",
        "repair_orders",
        order_id,
        &format!("收款 {} 分（{}），累计 {} 分", amount, tender_text(payments), paid),
    )?;
    repo::repair_event(
        &tx,
        order_id,
        "auto",
        "pay_repair",
        &format!("收款 {} 分（{}），累计 {} 分", amount, tender_text(payments), paid),
        &auth.user_id,
    )?;
    tx.commit()?;
    Ok(())
}

/// 确认取机（领走）：收清尾款后将待取机工单结单，记录取机时间并生成质保
pub fn pickup_repair(pool: &SqlitePool, auth: &AuthContext, order_id: &str) -> Result<()> {
    auth.require(Permission::Collect)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status = repo::load_status(&tx, order_id)?;
    ensure(status == RepairStatus::Ready, "仅待取机工单可确认取机")?;
    let final_fee: Cents = tx.query_row(
        "SELECT final_fee FROM repair_orders WHERE id=?1",
        [order_id],
        |r| r.get(0),
    )?;
    let paid = repair_net_paid(&tx, order_id)?;
    ensure(
        paid >= final_fee,
        "尚有未收尾款，请先收清后再确认取机",
    )?;
    let snapshot = load_inspection_snapshot(&tx, order_id)?
        .ok_or_else(|| AppError::msg("取机前请完成交机验机确认并保存验机清单"))?;
    let inputs: Vec<InspectionItemInput> = snapshot
        .items
        .iter()
        .map(|it| InspectionItemInput {
            key: it.key.clone(),
            result: it.result,
            note: it.note.clone(),
        })
        .collect();
    let normalized = validate_inspection_items(&inputs)
        .map_err(|e| AppError::msg(format!("交机验机未完成：{}", e)))?;
    let inspection_result = inspection_overall(&normalized);
    let inspection_remark = snapshot.remark.clone();
    let now = now_str();
    tx.execute(
        "UPDATE repair_inspections SET inspector=?2,inspected_at=?3,result=?4,remark=?5,
                sealed=1,sealed_by=?2,sealed_at=?3,updated_at=?3 WHERE order_id=?1",
        params![
            order_id,
            auth.user_id,
            now,
            inspection_result,
            inspection_remark
        ],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "pickup_inspection",
        "repair_inspections",
        &snapshot.id,
        &format!(
            "交机验机确认：{}（验机人 {}，{} 项）{}",
            if inspection_result == "fail" { "不通过" } else { "通过" },
            auth.user_id,
            normalized.len(),
            inspection_remark.trim()
        ),
    )?;
    tx.execute(
        "UPDATE repair_orders SET paid_at=COALESCE(paid_at, ?2), updated_at=?2 WHERE id=?1",
        params![order_id, now],
    )?;
    repo::set_status(
        &tx,
        order_id,
        RepairStatus::Done,
        &auth.user_id,
        "确认取机",
        true,
    )?;
    ensure_warranty(&tx, order_id)?;
    repo::audit(
        &tx,
        &auth.user_id,
        "pickup_repair",
        "repair_orders",
        order_id,
        "确认取机",
    )?;
    repo::repair_event(
        &tx,
        order_id,
        "auto",
        "pickup",
        &format!(
            "确认取机，交机验机结论：{}",
            if inspection_result == "fail" { "不通过" } else { "通过" }
        ),
        &auth.user_id,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn refund_repair(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    amount: Cents,
    method: PaymentMethod,
) -> Result<()> {
    auth.require(Permission::Collect)?;
    ensure(amount > 0, "退款金额必须大于 0")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status = repo::load_status(&tx, order_id)?;
    if status == RepairStatus::Done {
        ensure(auth.role == Role::Admin, "已完成工单退款仅管理员可操作")?;
    }
    let net_paid = repair_net_paid(&tx, order_id)?;
    ensure(net_paid > 0, "该工单尚未收款，无法退款")?;
    ensure(amount <= net_paid, "退款金额超过已收净额")?;
    add_payment(
        &tx,
        "repair",
        order_id,
        "refund",
        method,
        amount,
        &auth.user_id,
        "退款",
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "refund_repair",
        "repair_orders",
        order_id,
        &format!("退款 {} 分，退款前净收 {} 分", amount, net_paid),
    )?;
    repo::repair_event(
        &tx,
        order_id,
        "auto",
        "refund_repair",
        &format!("退款 {} 分，退款前净收 {} 分", amount, net_paid),
        &auth.user_id,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn cancel_repair(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    reason: &str,
) -> Result<()> {
    auth.require(Permission::RepairEdit)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure_own_order(&tx, auth, order_id)?;
    let unreturned: i64 = tx.query_row(
        "SELECT COUNT(*) FROM repair_part_usages WHERE order_id=?1 AND qty>returned_qty",
        [order_id],
        |r| r.get(0),
    )?;
    ensure(unreturned == 0, "请先退料后再取消工单")?;
    let credit: Cents = tx.query_row(
        "SELECT COALESCE(SUM(amount),0) FROM payments WHERE ref_type='repair' AND ref_id=?1 AND kind IN ('deposit','payment')",
        [order_id],
        |r| r.get(0),
    )?;
    let refunded: Cents = tx.query_row(
        "SELECT COALESCE(SUM(amount),0) FROM payments WHERE ref_type='repair' AND ref_id=?1 AND kind='refund'",
        [order_id],
        |r| r.get(0),
    )?;
    if credit > refunded {
        add_payment(
            &tx,
            "repair",
            order_id,
            "refund",
            PaymentMethod::Cash,
            credit - refunded,
            &auth.user_id,
            "取消退款",
        )?;
    }
    repo::set_status(
        &tx,
        order_id,
        RepairStatus::Cancelled,
        &auth.user_id,
        if reason.trim().is_empty() { "取消工单" } else { reason.trim() },
        true,
    )?;
    repo::repair_event(
        &tx,
        order_id,
        "auto",
        "cancel",
        if reason.trim().is_empty() { "取消工单" } else { reason.trim() },
        &auth.user_id,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn list_repairs(
    pool: &SqlitePool,
    auth: &AuthContext,
    keyword: &str,
    status_filter: Option<RepairStatus>,
) -> Result<Vec<RepairRow>> {
    auth.require(Permission::RepairCreate)?;
    let conn = pool.get()?;
    let kw = format!("%{}%", keyword.trim());
    let status_str = status_filter
        .map(|s| s.as_str().to_string())
        .unwrap_or_default();
    let sql = "SELECT r.id,r.order_no,COALESCE(c.name,''),COALESCE(m.brand||' '||m.name,''),COALESCE(d.imei,''),r.fault_desc,r.status,r.quoted_fee,r.final_fee,COALESCE(u.display_name,''),r.created_at,COALESCE(r.warranty_free,0)
               FROM repair_orders r LEFT JOIN customers c ON c.id=r.customer_id
               LEFT JOIN devices d ON d.id=r.device_id LEFT JOIN models m ON m.id=d.model_id
               LEFT JOIN users u ON u.id=r.technician
               WHERE (?1='' OR r.order_no LIKE ?1 OR c.phone LIKE ?1 OR c.name LIKE ?1 OR d.imei LIKE ?1)
                 AND (?2='' OR r.status=?2)
                 AND (?3 = 0 OR r.technician=?4)
               ORDER BY r.created_at DESC LIMIT 1000";
    let mut stmt = conn.prepare(sql)?;
    let own_only = auth.role == Role::Technician;
    let rows = stmt.query_map(params![&kw, &status_str, own_only, &auth.user_id], |r| {
        Ok(RepairRow {
            id: r.get(0)?,
            order_no: r.get(1)?,
            customer_name: r.get(2)?,
            device: r.get(3)?,
            imei: r.get(4)?,
            fault_desc: r.get(5)?,
            status: RepairStatus::parse(&r.get::<_, String>(6)?),
            quoted_fee: r.get(7)?,
            final_fee: r.get(8)?,
            technician_name: r.get(9)?,
            created_at: r.get(10)?,
            warranty_free: r.get::<_, i64>(11)? != 0,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

pub fn repair_detail(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
) -> Result<RepairDetail> {
    auth.require(Permission::RepairCreate)?;
    let conn = pool.get()?;
    let row = conn
        .query_row(
            "SELECT r.order_no,COALESCE(c.name,''),COALESCE(m.brand||' '||m.name,''),r.status,r.fault_desc,r.quoted_fee,r.final_fee,r.parts_cost,r.deposit,r.technician,COALESCE(r.quote_discount,0),COALESCE(r.warranty_free,0),COALESCE(r.parent_order_id,'')
             FROM repair_orders r LEFT JOIN customers c ON c.id=r.customer_id LEFT JOIN devices d ON d.id=r.device_id LEFT JOIN models m ON m.id=d.model_id WHERE r.id=?1",
            [order_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, Cents>(5)?,
                    r.get::<_, Cents>(6)?,
                    r.get::<_, Cents>(7)?,
                    r.get::<_, Cents>(8)?,
                    r.get::<_, Option<String>>(9)?,
                    r.get::<_, Cents>(10)?,
                    r.get::<_, i64>(11)?,
                    r.get::<_, String>(12)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::msg("工单不存在"))?;
    let (
        order_no,
        customer,
        device,
        status,
        fault,
        quoted,
        final_fee,
        parts_cost,
        deposit,
        technician,
        quote_discount,
        warranty_free,
        parent_order_id,
    ) = row;
    if auth.role == Role::Technician && technician.as_deref() != Some(auth.user_id.as_str()) {
        return Err(AppError::forbidden("仅可查看自己的工单"));
    }
    let paid: Cents = conn.query_row(
        "SELECT COALESCE((SELECT SUM(amount) FROM payments WHERE ref_type='repair' AND ref_id=?1 AND kind IN ('deposit','payment')),0)
                - COALESCE((SELECT SUM(amount) FROM payments WHERE ref_type='repair' AND ref_id=?1 AND kind='refund'),0)",
        [order_id],
        |r| r.get(0),
    )?;
    let payments = load_payments(&conn, "repair", order_id)?;
    let warranty_end: Option<String> = conn
        .query_row(
            "SELECT end_at FROM warranties WHERE order_id=?1",
            [order_id],
            |r| r.get(0),
        )
        .optional()?;
    let (parent_order_no, parent_warranty_end) = if parent_order_id.trim().is_empty() {
        (None, None)
    } else {
        let linked: Option<(String, String)> = conn
            .query_row(
                "SELECT r.order_no, COALESCE((SELECT end_at FROM warranties WHERE order_id=r.id),'')
                 FROM repair_orders r WHERE r.id=?1",
                [&parent_order_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match linked {
            Some((no, end)) => (Some(no), if end.is_empty() { None } else { Some(end) }),
            None => (None, None),
        }
    };
    let mut quote = Vec::new();
    {
        let mut s = conn.prepare(
            "SELECT name,qty,unit_price,part_id,item_type,COALESCE(discount,0) FROM repair_quote_items WHERE order_id=?1 ORDER BY id",
        )?;
        for row in s.query_map([order_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, Cents>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, String>(4)? == "labor",
                r.get::<_, Cents>(5)?,
            ))
        })? {
            quote.push(row?);
        }
    }
    let mut usages = Vec::new();
    let mut usage_ids = Vec::new();
    let mut usage_details = Vec::new();
    {
        let mut s=conn.prepare("SELECT id,part_id,name,qty,returned_qty,cost_amount,charge_type FROM repair_part_usages WHERE order_id=?1 ORDER BY created_at")?;
        for row in s.query_map([order_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, Cents>(5)?,
                ChargeType::parse(&r.get::<_, String>(6)?),
            ))
        })? {
            let (uid, part_id, name, qty, returned_qty, cost, ct) = row?;
            usage_ids.push(uid.clone());
            usages.push((name.clone(), qty, cost, ct));
            usage_details.push(PartUsageRow {
                id: uid,
                part_id,
                name,
                qty,
                returned_qty,
                cost,
                charge_type: ct,
            });
        }
    }
    let mut logs = Vec::new();
    {
        let mut s=conn.prepare("SELECT COALESCE(from_status,''),to_status,COALESCE(note,'') FROM repair_logs WHERE order_id=?1 ORDER BY created_at")?;
        for row in s.query_map([order_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))? {
            logs.push(row?);
        }
    }
    let attachments = load_attachments(&conn, order_id)?;
    let timeline = load_repair_timeline(&conn, order_id)?;
    let inspection = load_inspection_snapshot(&conn, order_id)?;
    Ok(RepairDetail {
        id: order_id.to_string(),
        order_no,
        customer,
        device,
        status: RepairStatus::parse(&status),
        fault_desc: fault,
        quoted_fee: quoted,
        final_fee,
        quote_discount,
        warranty_free: warranty_free != 0,
        parent_order_no,
        parent_warranty_end,
        parts_cost,
        deposit,
        paid,
        quote,
        usages,
        usage_ids,
        usage_details,
        payments,
        warranty_end,
        logs,
        attachments,
        timeline,
        inspection,
    })
}

pub fn list_suppliers(pool: &SqlitePool) -> Result<Vec<SupplierRow>> {
    let conn = pool.get()?;
    let mut s = conn.prepare(
        "SELECT s.id,s.name,COALESCE(s.phone,''),COALESCE(s.contact_person,''),COALESCE(sc.category_name,''),COALESCE(s.address,''),COALESCE(s.note,'')
         FROM suppliers s LEFT JOIN supplier_categories sc ON sc.id=s.category_id
         ORDER BY s.name LIMIT 500",
    )?;
    let rows = s.query_map([], |r| {
        Ok(SupplierRow {
            id: r.get(0)?,
            name: r.get(1)?,
            phone: r.get(2)?,
            contact_person: r.get(3)?,
            category: r.get(4)?,
            address: r.get(5)?,
            note: r.get(6)?,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

pub fn save_supplier(
    pool: &SqlitePool,
    auth: &AuthContext,
    draft: &SupplierDraft,
    supplier_id: Option<&str>,
) -> Result<String> {
    auth.require(Permission::Purchase)?;
    let name = draft.name.trim();
    ensure(!name.is_empty(), "供应商名称必填")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let dup: Option<String> = match supplier_id {
        Some(id) => tx
            .query_row(
                "SELECT id FROM suppliers WHERE name=?1 AND id<>?2",
                params![name, id],
                |r| r.get(0),
            )
            .optional()?,
        None => tx
            .query_row("SELECT id FROM suppliers WHERE name=?1", [name], |r| r.get(0))
            .optional()?,
    };
    ensure(dup.is_none(), "供应商名称已存在")?;
    let category = if draft.category.trim().is_empty() {
        "其他"
    } else {
        draft.category.trim()
    };
    let cat_id = dict_lookup_or_insert(&tx, "supplier_categories", "category_name", "sc", category)?;
    let id = match supplier_id {
        Some(id) => {
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM suppliers WHERE id=?1)",
                [id],
                |r| r.get(0),
            )?;
            ensure(exists, "供应商不存在")?;
            tx.execute(
                "UPDATE suppliers SET name=?2,phone=?3,category_id=?4,contact_person=?5,address=?6,note=?7 WHERE id=?1",
                params![
                    id,
                    name,
                    draft.phone.trim(),
                    cat_id,
                    draft.contact_person.trim(),
                    draft.address.trim(),
                    draft.note.trim()
                ],
            )?;
            id.to_string()
        }
        None => {
            let new_id_ = new_id();
            tx.execute(
                "INSERT INTO suppliers(id,name,phone,category_id,contact_person,address,note,created_at)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                params![
                    new_id_,
                    name,
                    draft.phone.trim(),
                    cat_id,
                    draft.contact_person.trim(),
                    draft.address.trim(),
                    draft.note.trim(),
                    now_str()
                ],
            )?;
            new_id_
        }
    };
    repo::audit(&tx, &auth.user_id, "save_supplier", "suppliers", &id, name)?;
    tx.commit()?;
    Ok(id)
}

pub fn delete_supplier(pool: &SqlitePool, auth: &AuthContext, id: &str) -> Result<()> {
    auth.require(Permission::Purchase)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let orders: i64 = tx.query_row(
        "SELECT COUNT(*) FROM purchase_orders WHERE supplier_id=?1",
        [id],
        |r| r.get(0),
    )?;
    let returns: i64 = tx.query_row(
        "SELECT COUNT(*) FROM purchase_returns WHERE supplier_id=?1",
        [id],
        |r| r.get(0),
    )?;
    ensure(orders == 0 && returns == 0, "该供应商已被采购单引用，无法删除")?;
    let name: String = tx
        .query_row("SELECT name FROM suppliers WHERE id=?1", [id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| AppError::msg("供应商不存在"))?;
    tx.execute("DELETE FROM suppliers WHERE id=?1", [id])?;
    repo::audit(&tx, &auth.user_id, "delete_supplier", "suppliers", id, &name)?;
    tx.commit()?;
    Ok(())
}

pub fn list_purchases(pool: &SqlitePool, auth: &AuthContext) -> Result<Vec<PurchaseRow>> {
    auth.require(Permission::Purchase)?;
    let conn = pool.get()?;
    let mut s=conn.prepare(
        "SELECT p.id,p.order_no,COALESCE(s.name,''),p.status,p.total,p.created_at,
                COALESCE((SELECT SUM(pi.qty) FROM purchase_items pi WHERE pi.order_id=p.id),0),
                COALESCE((SELECT SUM(pi.qty*pi.unit_cost) FROM purchase_items pi WHERE pi.order_id=p.id),0),
                COALESCE((SELECT COALESCE(pt.name,'未知配件') FROM purchase_items pi LEFT JOIN parts pt ON pt.id=pi.part_id WHERE pi.order_id=p.id ORDER BY pi.rowid LIMIT 1),''),
                (SELECT COUNT(*) FROM purchase_items pi WHERE pi.order_id=p.id),
                COALESCE((SELECT SUM(pp.amount) FROM purchase_payments pp WHERE pp.order_id=p.id),0)
         FROM purchase_orders p LEFT JOIN suppliers s ON s.id=p.supplier_id
         ORDER BY p.created_at DESC LIMIT 500",
    )?;
    let rows = s.query_map([], |r| {
        let total_qty: i64 = r.get(6)?;
        let expected_total: Cents = r.get(7)?;
        let first_name: String = r.get(8)?;
        let item_count: i64 = r.get(9)?;
        let item_summary = if item_count == 0 {
            "—".to_string()
        } else if item_count == 1 {
            format!("{} ×{}", first_name, total_qty)
        } else {
            format!("{} 等{}项", first_name, item_count)
        };
        let total: Cents = r.get(4)?;
        let status: String = r.get(3)?;
        let paid_amount: Cents = r.get(10)?;
        let unpaid_amount = if status == "received" || status == "partial" || status == "received_partial" {
            (total - paid_amount).max(0)
        } else { 0 };
        Ok(PurchaseRow {
            id: r.get(0)?,
            order_no: r.get(1)?,
            supplier: r.get(2)?,
            status,
            total,
            expected_total,
            total_qty,
            item_summary,
            created_at: r.get(5)?,
            paid_amount,
            unpaid_amount,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

pub fn create_purchase(
    pool: &SqlitePool,
    auth: &AuthContext,
    supplier: &str,
    lines: &[ReceiveLine],
) -> Result<String> {
    auth.require(Permission::Purchase)?;
    ensure(!lines.is_empty(), "采购明细不能为空")?;
    let mut seen = std::collections::HashSet::new();
    for l in lines {
        ensure(l.qty > 0, "采购数量必须大于 0")?;
        ensure(l.unit_cost >= 0, "采购单价不能为负")?;
        ensure(seen.insert(l.part_id.clone()), "采购明细中配件重复")?;
    }
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for l in lines {
        let active: Option<i64> = tx
            .query_row("SELECT active FROM parts WHERE id=?1", [&l.part_id], |r| r.get(0))
            .optional()?;
        ensure(active == Some(1), "采购配件不存在或已停用")?;
    }
    let supplier_id = if supplier.trim().is_empty() {
        None
    } else {
        let existing: Option<String> = tx
            .query_row(
                "SELECT id FROM suppliers WHERE name=?1",
                [supplier.trim()],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = existing {
            Some(id)
        } else {
            let id = new_id();
            tx.execute(
                "INSERT INTO suppliers(id,name,category_id,created_at) VALUES(?1,?2,'sc_other',?3)",
                params![id, supplier.trim(), now_str()],
            )?;
            Some(id)
        }
    };
    let id = new_id();
    let no = repo::next_no(&tx, "purchase")?;
    tx.execute(
        "INSERT INTO purchase_orders(id,order_no,supplier_id,status,created_at,purchaser_id,payment_method_id,warehouse_id,store_id,payment_status,current_debt,total_debt)
         VALUES(?1,?2,?3,'draft',?4,?5,'cash','wh_central','store_main','unpaid',0,0)",
        params![id, no, supplier_id, now_str(), auth.user_id],
    )?;
    for l in lines {
        tx.execute("INSERT INTO purchase_items(id,order_id,part_id,qty,received_qty,unit_cost) VALUES(?1,?2,?3,?4,0,?5)",params![new_id(),id,l.part_id,l.qty,l.unit_cost])?;
    }
    repo::audit(
        &tx,
        &auth.user_id,
        "create_purchase",
        "purchase_orders",
        &id,
        &format!("{} 项明细", lines.len()),
    )?;
    tx.commit()?;
    Ok(id)
}

pub fn purchase_detail(
    pool: &SqlitePool,
    auth: &AuthContext,
    po_id: &str,
) -> Result<PurchaseDetail> {
    auth.require(Permission::Purchase)?;
    let conn = pool.get()?;
    let head = conn
        .query_row(
            "SELECT p.id,p.order_no,COALESCE(s.name,''),p.status,p.total,p.paid,COALESCE(p.note,''),p.created_at,COALESCE(p.received_at,'')
             FROM purchase_orders p LEFT JOIN suppliers s ON s.id=p.supplier_id WHERE p.id=?1",
            [po_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Cents>(4)?,
                    r.get::<_, Cents>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, String>(8)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::msg("采购单不存在"))?;
    let mut items = Vec::new();
    {
        let mut s = conn.prepare(
            "SELECT pi.id,pi.part_id,COALESCE(pt.sku,''),COALESCE(pt.name,''),pi.qty,pi.received_qty,
                    COALESCE((SELECT SUM(pri.qty) FROM purchase_return_items pri JOIN purchase_returns pr ON pr.id=pri.return_id WHERE pr.order_id=pi.order_id AND pri.part_id=pi.part_id),0),
                    pi.unit_cost
             FROM purchase_items pi LEFT JOIN parts pt ON pt.id=pi.part_id
             WHERE pi.order_id=?1 ORDER BY pi.rowid",
        )?;
        for row in s.query_map([po_id], |r| {
            Ok(PurchaseItemRow {
                id: r.get(0)?,
                part_id: r.get(1)?,
                sku: r.get(2)?,
                name: r.get(3)?,
                qty: r.get(4)?,
                received_qty: r.get(5)?,
                returned_qty: r.get(6)?,
                unit_cost: r.get(7)?,
            })
        })? {
            items.push(row?);
        }
    }
    let (id, order_no, supplier, status, total, paid, note, created_at, received_at) = head;
    Ok(PurchaseDetail {
        id,
        order_no,
        supplier,
        status,
        total,
        paid,
        note,
        created_at,
        received_at,
        items,
    })
}

pub fn receive_purchase(
    pool: &SqlitePool,
    auth: &AuthContext,
    po_id: &str,
    lines: &[ReceiveLine],
) -> Result<()> {
    auth.require(Permission::Purchase)?;
    ensure(!lines.is_empty(), "入库明细不能为空")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status: Option<String> = tx
        .query_row(
            "SELECT status FROM purchase_orders WHERE id=?1",
            [po_id],
            |r| r.get(0),
        )
        .optional()?;
    let status = status.ok_or_else(|| AppError::msg("采购单不存在"))?;
    ensure(
        matches!(status.as_str(), "draft" | "partial"),
        "当前采购单状态不可入库"
    )?;
    let mut seen = std::collections::HashSet::new();
    for l in lines {
        ensure(l.qty > 0, "入库数量必须大于 0")?;
        ensure(l.unit_cost >= 0, "采购单价不能为负")?;
        ensure(seen.insert(l.part_id.clone()), "入库明细中配件重复")?;
    }
    let mut total_add = 0i64;
    for l in lines {
        let item: Option<(String, i64, i64, Cents)> = tx
            .query_row(
                "SELECT id,qty,received_qty,unit_cost FROM purchase_items WHERE order_id=?1 AND part_id=?2",
                params![po_id, l.part_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let (item_id, ordered, received, _ordered_cost) =
            item.ok_or_else(|| AppError::msg("采购明细中不存在该配件"))?;
        ensure(received + l.qty <= ordered, "到货数量超过采购数量")?;
        let cost4 = l.unit_cost * 100;
        repo::apply_in(
            &tx,
            &l.part_id,
            l.qty,
            cost4,
            MoveType::InPurchase,
            "purchase",
            po_id,
            "采购入库",
            &auth.user_id,
        )?;
        tx.execute(
            "UPDATE purchase_items SET received_qty=received_qty+?2 WHERE id=?1",
            params![item_id, l.qty],
        )?;
        total_add += l.qty * l.unit_cost;
    }
    tx.execute("UPDATE purchase_orders SET total=total+?2, received_at=?3, status=CASE WHEN (SELECT COUNT(*) FROM purchase_items WHERE order_id=?1 AND received_qty<qty)=0 THEN 'received' ELSE 'partial' END, current_debt=CASE WHEN paid < total+?2 THEN total+?2-paid ELSE 0 END, total_debt=CASE WHEN paid < total+?2 THEN total+?2-paid ELSE 0 END, payment_status=CASE WHEN paid<=0 AND total+?2>0 THEN 'unpaid' WHEN paid>=total+?2 THEN 'paid' ELSE 'partial' END WHERE id=?1",params![po_id,total_add,now_str()])?;
    repo::audit(
        &tx,
        &auth.user_id,
        "receive_purchase",
        "purchase_orders",
        po_id,
        &format!("入库 {} 分", total_add),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn return_purchase(
    pool: &SqlitePool,
    auth: &AuthContext,
    po_id: &str,
    lines: &[ReceiveLine],
) -> Result<()> {
    auth.require(Permission::Purchase)?;
    ensure(!lines.is_empty(), "退货明细不能为空")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let po_exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM purchase_orders WHERE id=?1)",
        [po_id],
        |r| r.get(0),
    )?;
    ensure(po_exists, "采购单不存在")?;
    let mut seen = std::collections::HashSet::new();
    for l in lines {
        ensure(l.qty > 0, "退货数量必须大于 0")?;
        ensure(seen.insert(l.part_id.clone()), "退货明细中配件重复")?;
    }
    let no = repo::next_no(&tx, "purchase_return")?;
    let ret_id = new_id();
    let mut total = 0i64;
    tx.execute("INSERT INTO purchase_returns(id,return_no,order_id,total,operator,created_at) VALUES(?1,?2,?3,0,?4,?5)",params![ret_id,no,po_id,auth.user_id,now_str()])?;
    for l in lines {
        let item: Option<(String, i64, i64, Cents)> = tx
            .query_row(
                "SELECT id,received_qty,COALESCE((SELECT SUM(qty) FROM purchase_return_items pri JOIN purchase_returns pr ON pr.id=pri.return_id WHERE pr.order_id=?1 AND pri.part_id=?2),0),unit_cost FROM purchase_items WHERE order_id=?1 AND part_id=?2",
                params![po_id, l.part_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let (_item_id, received, returned, unit_cost) =
            item.ok_or_else(|| AppError::msg("采购明细中不存在该配件"))?;
        ensure(l.qty > 0 && returned + l.qty <= received, "退货数量超限")?;
        repo::apply_out_at_cost(
            &tx,
            &l.part_id,
            l.qty,
            unit_cost,
            MoveType::OutReturn,
            "purchase_return",
            &ret_id,
            "采购退货",
            &auth.user_id,
        )?;
        tx.execute("INSERT INTO purchase_return_items(id,return_id,part_id,qty,unit_cost) VALUES(?1,?2,?3,?4,?5)",params![new_id(),ret_id,l.part_id,l.qty,unit_cost])?;
        total += l.qty * unit_cost;
    }
    tx.execute(
        "UPDATE purchase_returns SET total=?2 WHERE id=?1",
        params![ret_id, total],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "return_purchase",
        "purchase_returns",
        &ret_id,
        &format!("退货 {} 分", total),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn cancel_purchase(pool: &SqlitePool, auth: &AuthContext, po_id: &str) -> Result<()> {
    auth.require(Permission::Purchase)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status: String = tx.query_row(
        "SELECT status FROM purchase_orders WHERE id=?1",
        [po_id],
        |r| r.get(0),
    )?;
    let received: i64 = tx.query_row(
        "SELECT COALESCE(SUM(received_qty),0) FROM purchase_items WHERE order_id=?1",
        [po_id],
        |r| r.get(0),
    )?;
    ensure(status == "draft" && received == 0, "仅未到货的采购单可取消")?;
    tx.execute(
        "UPDATE purchase_orders SET status='cancelled' WHERE id=?1",
        [po_id],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "cancel_purchase",
        "purchase_orders",
        po_id,
        "取消采购单",
    )?;
    tx.commit()?;
    Ok(())
}

pub fn create_sale(
    pool: &SqlitePool,
    auth: &AuthContext,
    items: &[SaleItem],
    method: PaymentMethod,
    paid: Cents,
    discount: Cents,
    customer_id: Option<&str>,
) -> Result<String> {
    let tenders = if paid > 0 { vec![(method, paid)] } else { Vec::new() };
    create_sale_mixed(pool, auth, items, &tenders, discount, customer_id)
}

pub fn create_sale_mixed(
    pool: &SqlitePool,
    auth: &AuthContext,
    items: &[SaleItem],
    payments: &[(PaymentMethod, Cents)],
    discount: Cents,
    customer_id: Option<&str>,
) -> Result<String> {
    auth.require(Permission::Collect)?;
    ensure(!items.is_empty(), "购物车为空")?;
    ensure(discount >= 0, "优惠金额不能为负")?;
    for it in items {
        ensure(it.qty > 0, "销售数量必须大于 0")?;
        ensure(it.unit_price >= 0, "销售单价不能为负")?;
    }
    let subtotal: Cents = items.iter().map(|it| it.qty * it.unit_price).sum();
    ensure(discount <= subtotal, "优惠金额不能超过商品合计")?;
    let total = subtotal - discount;
    let paid = validate_tenders(payments)?;
    ensure(paid <= total, "实收金额不能超过应收金额")?;
    // 订单表只保存主支付方式（外键指向 payment_methods）；组合支付的各渠道明细以 payments 流水为准。
    let payment_method_key = payments.iter().find(|(_, a)| *a > 0).map(|(m, _)| m.as_str().to_string()).unwrap_or_else(|| "cash".to_string());
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for it in items {
        let active: Option<i64> = tx
            .query_row("SELECT active FROM parts WHERE id=?1", [&it.part_id], |r| r.get(0))
            .optional()?;
        ensure(active == Some(1), "销售配件不存在或已停用")?;
    }
    if let Some(cid) = customer_id {
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM customers WHERE id=?1)",
            [cid],
            |r| r.get(0),
        )?;
        ensure(exists, "客户不存在")?;
    }
    let id = new_id();
    let no = repo::next_no(&tx, "sale")?;
    let status = if paid >= total { "paid" } else { "credit" };
    let payment_status = if paid >= total {
        "paid"
    } else if paid > 0 {
        "partial"
    } else {
        "unpaid"
    };
    let debt = (total - paid).max(0);
    tx.execute(
        "INSERT INTO orders(id,order_no,customer_id,total,discount,paid,status,created_at,salesperson_id,payment_method_id,round_off_amount,current_debt,total_debt,payment_status,warehouse_id,store_id)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?5,?11,?11,?12,'wh_central','store_main')",
        params![id, no, customer_id, total, discount, paid, status, now_str(), auth.user_id, payment_method_key, debt, payment_status],
    )?;
    for it in items {
        let (_, move_id) = repo::apply_out(
            &tx,
            &it.part_id,
            it.qty,
            MoveType::OutSale,
            "sale",
            &id,
            "零售出库",
            &auth.user_id,
        )
        .map_err(|e| AppError::msg(format!("{}：{}", it.name, e)))?;
        let unit_cost: Cost4 = tx.query_row(
            "SELECT unit_cost FROM stock_moves WHERE id=?1",
            [&move_id],
            |r| r.get(0),
        )?;
        let name = if it.name.trim().is_empty() {
            repo::part_name(&tx, &it.part_id)?
        } else {
            it.name.trim().to_string()
        };
        tx.execute("INSERT INTO order_items(id,order_id,part_id,name,qty,unit_price,unit_cost) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![new_id(),id,it.part_id,name,it.qty,it.unit_price,unit_cost])?;
    }
    for (method, amount) in payments {
        if *amount > 0 {
            add_payment(&tx, "sale", &id, "payment", *method, *amount, &auth.user_id, "零售收款")?;
        }
    }
    repo::audit(
        &tx,
        &auth.user_id,
        "create_sale",
        "orders",
        &id,
        &format!("应收 {} 分，优惠 {} 分，实收 {} 分（{}）", total, discount, paid, tender_text(payments)),
    )?;
    tx.commit()?;
    Ok(id)
}

pub fn repay_credit(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    amount: Cents,
    method: PaymentMethod,
) -> Result<()> {
    repay_credit_mixed(pool, auth, order_id, &[(method, amount)])
}

pub fn repay_credit_mixed(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    payments: &[(PaymentMethod, Cents)],
) -> Result<()> {
    auth.require(Permission::Collect)?;
    let amount = validate_tenders(payments)?;
    ensure(amount > 0, "还款金额必须大于 0")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let order: Option<(Cents, Cents, String)> = tx
        .query_row(
            "SELECT total,paid,status FROM orders WHERE id=?1",
            [order_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let (total, paid, status) = order.ok_or_else(|| AppError::msg("零售单不存在"))?;
    ensure(status == "credit", "仅赊账订单可还款")?;
    ensure(paid + amount <= total, "还款金额超过未付金额")?;
    let new_paid = paid + amount;
    for (method, part) in payments {
        if *part > 0 {
            add_payment(&tx, "sale", order_id, "credit_repay", *method, *part, &auth.user_id, "赊账还款")?;
        }
    }
    let new_status = if new_paid >= total { "paid" } else { "credit" };
    let new_payment_status = if new_paid >= total {
        "paid"
    } else if new_paid > 0 {
        "partial"
    } else {
        "unpaid"
    };
    let new_debt = (total - new_paid).max(0);
    tx.execute(
        "UPDATE orders SET paid=?2, status=?3, payment_status=?4, current_debt=?5, total_debt=?5 WHERE id=?1",
        params![order_id, new_paid, new_status, new_payment_status, new_debt],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "repay_credit",
        "orders",
        order_id,
        &format!("还款 {} 分（{}），累计 {} 分", amount, tender_text(payments), new_paid),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn return_sale(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    lines: &[(String, i64)],
    method: PaymentMethod,
) -> Result<()> {
    return_sale_inner(pool, auth, order_id, lines, Some(method))
}

pub fn return_sale_auto(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    lines: &[(String, i64)],
) -> Result<()> {
    return_sale_inner(pool, auth, order_id, lines, None)
}

fn return_sale_inner(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    lines: &[(String, i64)],
    method: Option<PaymentMethod>,
) -> Result<()> {
    auth.require(Permission::Collect)?;
    ensure(!lines.is_empty(), "退货明细不能为空")?;
    for (_, qty) in lines {
        ensure(*qty > 0, "退货数量必须大于 0")?;
    }
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let order: Option<(Cents, Cents, String)> = tx
        .query_row(
            "SELECT total,paid,status FROM orders WHERE id=?1",
            [order_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let (total, paid, status) = order.ok_or_else(|| AppError::msg("零售单不存在"))?;
    ensure(
        !matches!(status.as_str(), "void" | "returned"),
        "已作废或已全退的订单不可退货"
    )?;
    let prev_refund: Cents = tx.query_row(
        "SELECT COALESCE(SUM(total_refund),0) FROM sales_returns WHERE order_id=?1",
        [order_id],
        |r| r.get(0),
    )?;
    let no = repo::next_no(&tx, "sale_return")?;
    let ret_id = new_id();
    let mut refund = 0i64;
    tx.execute("INSERT INTO sales_returns(id,return_no,order_id,total_refund,operator,created_at) VALUES(?1,?2,?3,0,?4,?5)",params![ret_id,no,order_id,auth.user_id,now_str()])?;
    for (item_id, qty) in lines {
        let item: Option<(String, String, Cents, Cost4, i64, i64)> = tx
            .query_row(
                "SELECT oi.part_id,oi.name,oi.unit_price,oi.unit_cost,oi.qty,COALESCE((SELECT SUM(qty) FROM sales_return_items WHERE order_item_id=oi.id),0) FROM order_items oi WHERE oi.id=?1 AND oi.order_id=?2",
                params![item_id, order_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .optional()?;
        let (part_id, _name, unit_price, unit_cost, ordered, returned) =
            item.ok_or_else(|| AppError::msg("退货明细不存在"))?;
        ensure(returned + *qty <= ordered, "退货数量超限")?;
        repo::apply_in(
            &tx,
            &part_id,
            *qty,
            unit_cost,
            MoveType::InSaleReturn,
            "sale_return",
            &ret_id,
            "零售退货",
            &auth.user_id,
        )?;
        tx.execute("INSERT INTO sales_return_items(id,return_id,order_item_id,part_id,qty,unit_price,unit_cost) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![new_id(),ret_id,item_id,part_id,qty,unit_price,unit_cost])?;
        refund += *qty * unit_price;
    }
    // 有整单优惠时，累计退款不超过订单应收金额
    let refund = refund.min((total - prev_refund).max(0));
    tx.execute(
        "UPDATE sales_returns SET total_refund=?2 WHERE id=?1",
        params![ret_id, refund],
    )?;
    let cash_refund = refund.min(paid);
    if cash_refund > 0 {
        if let Some(m) = method {
            add_payment(&tx, "sale", order_id, "refund", m, cash_refund, &auth.user_id, "零售退款")?;
        } else {
            // 混合支付：按原支付流水顺序，将退款退回到仍有余额的原始支付方式。
            let mut balances: Vec<(PaymentMethod, Cents)> = Vec::new();
            let mut stmt = tx.prepare(
                "SELECT method, kind, amount FROM payments WHERE ref_type='sale' AND ref_id=?1 ORDER BY created_at, id",
            )?;
            let rows = stmt.query_map([order_id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Cents>(2)?))
            })?;
            for row in rows {
                let (m, kind, amount) = row?;
                let pm = PaymentMethod::parse(&m);
                if let Some(slot) = balances.iter_mut().find(|(x, _)| *x == pm) {
                    if kind == "refund" { slot.1 -= amount; } else if kind == "payment" || kind == "credit_repay" { slot.1 += amount; }
                } else if kind == "payment" || kind == "credit_repay" {
                    balances.push((pm, amount));
                }
            }
            let mut remaining = cash_refund;
            for (pm, balance) in balances {
                if remaining <= 0 { break; }
                let take = remaining.min(balance.max(0));
                if take > 0 {
                    add_payment(&tx, "sale", order_id, "refund", pm, take, &auth.user_id, "零售退款")?;
                    remaining -= take;
                }
            }
            if remaining > 0 {
                add_payment(&tx, "sale", order_id, "refund", PaymentMethod::Cash, remaining, &auth.user_id, "零售退款")?;
            }
        }
    }
    let new_paid = paid - cash_refund;
    let new_status = if prev_refund + refund >= total {
        "returned"
    } else {
        "partial_return"
    };
    tx.execute(
        "UPDATE orders SET paid=?2, status=?3 WHERE id=?1",
        params![order_id, new_paid, new_status],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "return_sale",
        "orders",
        order_id,
        &format!("退货 {} 分，现金退款 {} 分", refund, cash_refund),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn void_sale(pool: &SqlitePool, auth: &AuthContext, order_id: &str) -> Result<()> {
    auth.require(Permission::Collect)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let order: Option<(Cents, String)> = tx
        .query_row(
            "SELECT paid,status FROM orders WHERE id=?1",
            [order_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (paid, status) = order.ok_or_else(|| AppError::msg("零售单不存在"))?;
    ensure(paid == 0 && status == "credit", "仅未付款赊账单可作废")?;
    let has_returns: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM sales_returns WHERE order_id=?1)",
        [order_id],
        |r| r.get(0),
    )?;
    ensure(!has_returns, "已发生退货的订单不可作废")?;
    let move_ids: Vec<String> = {
        let mut s=tx.prepare("SELECT id FROM stock_moves WHERE ref_type='sale' AND ref_id=?1 AND reversal_of IS NULL")?;
        let rows = s.query_map([order_id], |r| r.get(0))?;
        let mut v = Vec::new();
        for x in rows {
            v.push(x?);
        }
        v
    };
    for m in move_ids {
        repo::reverse_move(&tx, &m, &auth.user_id)?;
    }
    tx.execute("UPDATE orders SET status='void' WHERE id=?1", [order_id])?;
    repo::audit(
        &tx,
        &auth.user_id,
        "void_sale",
        "orders",
        order_id,
        "作废赊账单并冲销出库",
    )?;
    tx.commit()?;
    Ok(())
}

pub fn list_sales(pool: &SqlitePool, auth: &AuthContext) -> Result<Vec<SaleRow>> {
    auth.require(Permission::ReportDay)?;
    let conn = pool.get()?;
    let mut s=conn.prepare("SELECT o.id,o.order_no,COALESCE(c.name,''),o.total,o.paid,o.status,o.created_at FROM orders o LEFT JOIN customers c ON c.id=o.customer_id ORDER BY o.created_at DESC LIMIT 500")?;
    let rows = s.query_map([], |r| {
        Ok(SaleRow {
            id: r.get(0)?,
            order_no: r.get(1)?,
            customer: r.get(2)?,
            total: r.get(3)?,
            paid: r.get(4)?,
            status: r.get(5)?,
            created_at: r.get(6)?,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

pub fn sale_detail(pool: &SqlitePool, auth: &AuthContext, order_id: &str) -> Result<SaleDetail> {
    auth.require(Permission::ReportDay)?;
    let conn = pool.get()?;
    let head = conn
        .query_row(
            "SELECT o.id,o.order_no,COALESCE(c.name,''),o.total,o.discount,o.paid,o.status,o.created_at
             FROM orders o LEFT JOIN customers c ON c.id=o.customer_id WHERE o.id=?1",
            [order_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Cents>(3)?,
                    r.get::<_, Cents>(4)?,
                    r.get::<_, Cents>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::msg("零售单不存在"))?;
    let mut items = Vec::new();
    {
        let mut s = conn.prepare(
            "SELECT oi.id,oi.part_id,oi.name,oi.qty,
                    COALESCE((SELECT SUM(qty) FROM sales_return_items WHERE order_item_id=oi.id),0),
                    oi.unit_price,oi.unit_cost
             FROM order_items oi WHERE oi.order_id=?1 ORDER BY oi.rowid",
        )?;
        for row in s.query_map([order_id], |r| {
            Ok(SaleItemRow {
                id: r.get(0)?,
                part_id: r.get(1)?,
                name: r.get(2)?,
                qty: r.get(3)?,
                returned_qty: r.get(4)?,
                unit_price: r.get(5)?,
                unit_cost: r.get(6)?,
            })
        })? {
            items.push(row?);
        }
    }
    let payments = load_payments(&conn, "sale", order_id)?;
    let (id, order_no, customer, total, discount, paid, status, created_at) = head;
    Ok(SaleDetail {
        id,
        order_no,
        customer,
        total,
        discount,
        paid,
        status,
        created_at,
        items,
        payments,
    })
}

pub fn list_stock_moves(
    pool: &SqlitePool,
    auth: &AuthContext,
    part_id: Option<&str>,
    keyword: &str,
) -> Result<Vec<StockMoveRow>> {
    auth.require(Permission::Inventory)?;
    let conn = pool.get()?;
    let kw = format!("%{}%", keyword.trim());
    let pid = part_id.unwrap_or("");
    let mut s = conn.prepare(
        "SELECT sm.id,sm.part_id,COALESCE(p.name,''),COALESCE(p.sku,''),sm.move_type,sm.qty,sm.unit_cost,sm.amount,
                COALESCE(sm.ref_type,''),COALESCE(sm.ref_id,''),COALESCE(sm.reversal_of,''),COALESCE(sm.note,''),
                COALESCE(u.display_name, sm.operator, ''),sm.created_at
         FROM stock_moves sm
         LEFT JOIN parts p ON p.id=sm.part_id
         LEFT JOIN users u ON u.id=sm.operator
         WHERE (?1='' OR sm.part_id=?1)
           AND (?2='' OR p.name LIKE ?2 OR p.sku LIKE ?2 OR sm.note LIKE ?2 OR sm.move_type LIKE ?2)
         ORDER BY sm.created_at DESC, sm.rowid DESC LIMIT 500",
    )?;
    let rows = s.query_map(params![pid, kw], |r| {
        Ok(StockMoveRow {
            id: r.get(0)?,
            part_id: r.get(1)?,
            part_name: r.get(2)?,
            sku: r.get(3)?,
            move_type: r.get(4)?,
            qty: r.get(5)?,
            unit_cost: r.get(6)?,
            amount: r.get(7)?,
            ref_type: r.get(8)?,
            ref_id: r.get(9)?,
            reversal_of: r.get(10)?,
            note: r.get(11)?,
            operator: r.get(12)?,
            created_at: r.get(13)?,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

pub fn adjust_stock(
    pool: &SqlitePool,
    auth: &AuthContext,
    part_id: &str,
    delta: i64,
    reason: &str,
) -> Result<()> {
    auth.require(Permission::Inventory)?;
    ensure(delta != 0, "调整数量不能为 0")?;
    ensure(!reason.trim().is_empty(), "请填写调整原因")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (before_qty, avg4, _before_amount) = repo::load_inventory(&tx, part_id)?;
    if delta > 0 {
        let cost4 = if avg4 > 0 { avg4 } else { 0 };
        let move_id = repo::apply_in(
            &tx,
            part_id,
            delta,
            cost4,
            MoveType::Adjust,
            "adjust",
            "",
            reason.trim(),
            &auth.user_id,
        )?;
        let _ = move_id;
    } else {
        let _ = repo::apply_out(
            &tx,
            part_id,
            -delta,
            MoveType::Adjust,
            "adjust",
            "",
            reason.trim(),
            &auth.user_id,
        )?;
    }
    repo::audit(
        &tx,
        &auth.user_id,
        "adjust_stock",
        "parts",
        part_id,
        &format!("{} → {}（{}）", before_qty, before_qty + delta, reason.trim()),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn scrap_stock(
    pool: &SqlitePool,
    auth: &AuthContext,
    part_id: &str,
    qty: i64,
    reason: &str,
) -> Result<()> {
    auth.require(Permission::Inventory)?;
    ensure(qty > 0, "报废数量必须大于 0")?;
    ensure(!reason.trim().is_empty(), "请填写报废原因")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (before_qty, _, _) = repo::load_inventory(&tx, part_id)?;
    let (cost, _move_id) = repo::apply_out(
        &tx,
        part_id,
        qty,
        MoveType::OutScrap,
        "scrap",
        "",
        reason.trim(),
        &auth.user_id,
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "scrap_stock",
        "parts",
        part_id,
        &format!("{} → {}，损失 {} 分（{}）", before_qty, before_qty - qty, cost, reason.trim()),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn reverse_stock_move(
    pool: &SqlitePool,
    auth: &AuthContext,
    move_id: &str,
    reason: &str,
) -> Result<()> {
    auth.require(Permission::Inventory)?;
    ensure(!reason.trim().is_empty(), "请填写冲销原因")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM stock_moves WHERE id=?1)",
        [move_id],
        |r| r.get(0),
    )?;
    ensure(exists, "库存流水不存在")?;
    repo::reverse_move(&tx, move_id, &auth.user_id)?;
    repo::audit(
        &tx,
        &auth.user_id,
        "reverse_stock_move",
        "stock_moves",
        move_id,
        reason.trim(),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn create_stocktake(pool: &SqlitePool, auth: &AuthContext) -> Result<String> {
    auth.require(Permission::Inventory)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let open: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM stocktakes WHERE status='open')",
        [],
        |r| r.get(0),
    )?;
    ensure(!open, "存在未确认的盘点单，请先确认或作废")?;
    let id = new_id();
    tx.execute(
        "INSERT OR IGNORE INTO sequences(name,prefix,current,width) VALUES('stocktake','ST',0,5)",
        [],
    )?;
    let no = repo::next_no(&tx, "stocktake")?;
    tx.execute(
        "INSERT INTO stocktakes(id,stocktake_no,status,created_at) VALUES(?1,?2,'open',?3)",
        params![id, no, now_str()],
    )?;
    let items: Vec<(String, i64)> = {
        let mut s = tx.prepare(
            "SELECT p.id, COALESCE(i.qty,0) FROM parts p LEFT JOIN inventory i ON i.part_id=p.id WHERE p.active=1 ORDER BY p.name",
        )?;
        let rows = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let mut v = Vec::new();
        for row in rows {
            v.push(row?);
        }
        v
    };
    for (part_id, system_qty) in items {
        tx.execute(
            "INSERT INTO stocktake_items(id,stocktake_id,part_id,system_qty,actual_qty,diff) VALUES(?1,?2,?3,?4,?4,0)",
            params![new_id(), id, part_id, system_qty],
        )?;
    }
    repo::audit(
        &tx,
        &auth.user_id,
        "create_stocktake",
        "stocktakes",
        &id,
        &no,
    )?;
    tx.commit()?;
    Ok(id)
}

pub fn list_stocktakes(pool: &SqlitePool, auth: &AuthContext) -> Result<Vec<StocktakeRow>> {
    auth.require(Permission::Inventory)?;
    let conn = pool.get()?;
    let mut s = conn.prepare(
        "SELECT s.id,s.stocktake_no,s.status,s.created_at,COALESCE(s.confirmed_at,''),
                (SELECT COUNT(*) FROM stocktake_items si WHERE si.stocktake_id=s.id)
         FROM stocktakes s ORDER BY s.created_at DESC LIMIT 100",
    )?;
    let rows = s.query_map([], |r| {
        Ok(StocktakeRow {
            id: r.get(0)?,
            stocktake_no: r.get(1)?,
            status: r.get(2)?,
            created_at: r.get(3)?,
            confirmed_at: r.get(4)?,
            item_count: r.get(5)?,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

pub fn stocktake_detail(
    pool: &SqlitePool,
    auth: &AuthContext,
    stocktake_id: &str,
) -> Result<Vec<StocktakeItemRow>> {
    auth.require(Permission::Inventory)?;
    let conn = pool.get()?;
    let mut s = conn.prepare(
        "SELECT si.part_id,COALESCE(p.sku,''),COALESCE(p.name,''),si.system_qty,si.actual_qty,si.diff,COALESCE(i.qty,0)
         FROM stocktake_items si
         LEFT JOIN parts p ON p.id=si.part_id
         LEFT JOIN inventory i ON i.part_id=si.part_id
         WHERE si.stocktake_id=?1 ORDER BY p.name",
    )?;
    let rows = s.query_map([stocktake_id], |r| {
        Ok(StocktakeItemRow {
            part_id: r.get(0)?,
            sku: r.get(1)?,
            name: r.get(2)?,
            system_qty: r.get(3)?,
            actual_qty: r.get(4)?,
            diff: r.get(5)?,
            current_qty: r.get(6)?,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

pub fn confirm_stocktake(
    pool: &SqlitePool,
    auth: &AuthContext,
    stocktake_id: &str,
    actuals: &[(String, i64)],
) -> Result<()> {
    auth.require(Permission::Inventory)?;
    ensure(!actuals.is_empty(), "请录入门店实盘数量")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status: Option<String> = tx
        .query_row(
            "SELECT status FROM stocktakes WHERE id=?1",
            [stocktake_id],
            |r| r.get(0),
        )
        .optional()?;
    let status = status.ok_or_else(|| AppError::msg("盘点单不存在"))?;
    ensure(status == "open", "该盘点单已确认")?;
    let mut seen = std::collections::HashSet::new();
    let mut changes = 0i64;
    for (part_id, actual) in actuals {
        ensure(*actual >= 0, "实盘数量不能为负")?;
        ensure(seen.insert(part_id.clone()), "盘点明细中配件重复")?;
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM stocktake_items WHERE stocktake_id=?1 AND part_id=?2)",
            params![stocktake_id, part_id],
            |r| r.get(0),
        )?;
        ensure(exists, "盘点明细中不存在该配件")?;
        let (_, avg4, _) = repo::load_inventory(&tx, part_id)?;
        let current: i64 = tx.query_row(
            "SELECT qty FROM inventory WHERE part_id=?1",
            [part_id],
            |r| r.get(0),
        )?;
        let diff = *actual - current;
        if diff > 0 {
            let cost4 = if avg4 > 0 { avg4 } else { 0 };
            repo::apply_in(
                &tx,
                part_id,
                diff,
                cost4,
                MoveType::Adjust,
                "stocktake",
                stocktake_id,
                "盘盈调整",
                &auth.user_id,
            )?;
        } else if diff < 0 {
            repo::apply_out(
                &tx,
                part_id,
                -diff,
                MoveType::Adjust,
                "stocktake",
                stocktake_id,
                "盘亏调整",
                &auth.user_id,
            )?;
        }
        tx.execute(
            "UPDATE stocktake_items SET actual_qty=?3, diff=?4 WHERE stocktake_id=?1 AND part_id=?2",
            params![stocktake_id, part_id, actual, diff],
        )?;
        if diff != 0 {
            changes += 1;
        }
    }
    tx.execute(
        "UPDATE stocktakes SET status='confirmed', confirmed_at=?2 WHERE id=?1",
        params![stocktake_id, now_str()],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "confirm_stocktake",
        "stocktakes",
        stocktake_id,
        &format!("调整 {} 个 SKU", changes),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn cancel_stocktake(pool: &SqlitePool, auth: &AuthContext, stocktake_id: &str) -> Result<()> {
    auth.require(Permission::Inventory)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status: Option<String> = tx
        .query_row(
            "SELECT status FROM stocktakes WHERE id=?1",
            [stocktake_id],
            |r| r.get(0),
        )
        .optional()?;
    ensure(
        status.as_deref() == Some("open"),
        "仅未确认的盘点单可作废"
    )?;
    tx.execute(
        "UPDATE stocktakes SET status='cancelled' WHERE id=?1",
        [stocktake_id],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "cancel_stocktake",
        "stocktakes",
        stocktake_id,
        "作废盘点单",
    )?;
    tx.commit()?;
    Ok(())
}

fn dict_pairs(conn: &rusqlite::Connection, sql: &str) -> Result<Vec<(String, String)>> {
    let mut s = conn.prepare(sql)?;
    let rows = s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

pub fn list_dictionaries(pool: &SqlitePool) -> Result<Dictionaries> {
    let conn = pool.get()?;
    let mut d = Dictionaries::default();
    d.customer_categories =
        dict_pairs(&conn, "SELECT id,category_name FROM customer_categories ORDER BY category_name")?;
    d.customer_levels =
        dict_pairs(&conn, "SELECT id,level_name FROM customer_levels ORDER BY level_name")?;
    d.supplier_categories =
        dict_pairs(&conn, "SELECT id,category_name FROM supplier_categories ORDER BY category_name")?;
    d.stores = dict_pairs(
        &conn,
        "SELECT id,store_name FROM stores ORDER BY CASE WHEN status='active' THEN 0 ELSE 1 END, store_name",
    )?;
    d.warehouses =
        dict_pairs(&conn, "SELECT id,warehouse_name FROM warehouses ORDER BY warehouse_name")?;
    d.payment_methods = dict_pairs(
        &conn,
        "SELECT id,method_name FROM payment_methods WHERE is_active=1 ORDER BY is_default DESC, method_name",
    )?;
    d.product_categories =
        dict_pairs(&conn, "SELECT id,category_name FROM product_categories ORDER BY category_name")?;
    d.product_brands =
        dict_pairs(&conn, "SELECT id,brand_name FROM product_brands ORDER BY brand_name")?;
    d.product_models =
        dict_pairs(&conn, "SELECT id,model_name FROM product_models ORDER BY model_name")?;
    d.product_model_brands = dict_pairs(
        &conn,
        "SELECT pm.id, COALESCE(m.brand,'其他') FROM product_models pm
         LEFT JOIN models m ON pm.id = 'pm_' || m.id",
    )?;
    d.repair_model_brands =
        dict_pairs(&conn, "SELECT id,brand_name FROM repair_model_brands ORDER BY brand_name")?;
    d.product_specifications = dict_pairs(
        &conn,
        "SELECT id,specification_name FROM product_specifications ORDER BY specification_name",
    )?;
    d.repair_project_categories = dict_pairs(
        &conn,
        "SELECT id,category_name FROM repair_project_categories ORDER BY category_name",
    )?;
    d.repair_progresses =
        dict_pairs(&conn, "SELECT id,progress_name FROM repair_progresses ORDER BY progress_code")?;
    {
        let mut s = conn.prepare(
            "SELECT id,project_name,labor_cost FROM repair_projects ORDER BY category_id, project_name",
        )?;
        let rows = s.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Cents>(2)?))
        })?;
        for row in rows {
            d.repair_projects.push(row?);
        }
    }
    {
        let mut s = conn.prepare(
            "SELECT id, COALESCE(category_id,''), COALESCE(repair_plan,'') FROM repair_projects",
        )?;
        let rows = s.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        for row in rows {
            d.repair_project_meta.push(row?);
        }
    }
    {
        let mut s = conn.prepare(
            "SELECT id,item_name,item_type FROM income_expense_items ORDER BY item_type, item_name",
        )?;
        let rows = s.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
        })?;
        for row in rows {
            d.income_expense_items.push(row?);
        }
    }
    d.notification_templates = {
        let mut s = conn.prepare(
            "SELECT id,template_name,template_content FROM notification_templates ORDER BY template_name",
        )?;
        let rows = s.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()?
    };
    {
        let mut s = conn.prepare(
            "SELECT l.created_at, COALESCE(u.display_name, COALESCE(l.user_id,'')), l.action, COALESCE(l.detail,'')
             FROM audit_logs l LEFT JOIN users u ON u.id=l.user_id
             ORDER BY l.created_at DESC LIMIT 100",
        )?;
        let rows = s.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?))
        })?;
        for row in rows {
            d.operation_logs.push(row?);
        }
    }
    Ok(d)
}

fn dict_add_exists(
    tx: &rusqlite::Transaction,
    table: &str,
    name_col: &str,
    name: &str,
) -> Result<bool> {
    let exists: bool = tx.query_row(
        &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE {name_col}=?1)"),
        [name],
        |r| r.get(0),
    )?;
    Ok(exists)
}

/// 新增基础资料字典项；`section` 与基础资料子页面序号一致。
/// `value`：维修项目为工时费（元），收支项目为 income/expense/both，短信模板为模板内容。
/// `category_id`：新增维修项目时为分类 ID，新增维修机型时为品牌名称。
pub fn add_dictionary_item(
    pool: &SqlitePool,
    auth: &AuthContext,
    section: usize,
    name: &str,
    value: &str,
    category_id: &str,
) -> Result<()> {
    auth.require(Permission::ManageSettings)?;
    let name = name.trim();
    ensure(!name.is_empty(), "名称不能为空")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let id = new_id();
    let mut audit_id = id.clone();
    let now = now_str();
    let label: &str = match section {
        0 => "客户类别",
        1 => "客户等级",
        2 => "供应商类别",
        3 => "门店",
        4 => "仓库",
        5 => "收付款方式",
        6 => "配件分类",
        7 => "配件品牌",
        8 => "维修机型",
        9 => "配件规格",
        10 => "维修项目类别",
        11 => "维修项目",
        12 => "维修进度",
        13 => "收支项目",
        14 => "短信模板",
        15 => return Err(AppError::msg("操作日志不支持添加")),
        16 => "维修机型品牌",
        _ => return Err(AppError::msg("未知的基础资料分类")),
    };
    match section {
        0 | 1 | 2 | 6 | 7 | 9 | 10 => {
            let (table, col) = match section {
                0 => ("customer_categories", "category_name"),
                1 => ("customer_levels", "level_name"),
                2 => ("supplier_categories", "category_name"),
                6 => ("product_categories", "category_name"),
                7 => ("product_brands", "brand_name"),
                9 => ("product_specifications", "specification_name"),
                _ => ("repair_project_categories", "category_name"),
            };
            ensure(!dict_add_exists(&tx, table, col, name)?, "该名称已存在")?;
            tx.execute(
                &format!("INSERT INTO {table}(id,{col}) VALUES(?1,?2)"),
                params![id, name],
            )?;
        }
        8 => {
            let brand = category_id.trim();
            ensure(!brand.is_empty(), "请选择机型品牌")?;
            ensure(
                model_brand_available(&tx, brand)?,
                "所选机型品牌不存在，请重新选择",
            )?;
            let (display_name, short_name) = model_names(name, brand);
            ensure(
                !dict_add_exists(&tx, "product_models", "model_name", &display_name)?,
                "该品牌下已存在相同机型",
            )?;
            let duplicate_model: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM models WHERE brand=?1 AND name=?2)",
                params![brand, short_name],
                |r| r.get(0),
            )?;
            ensure(!duplicate_model, "该品牌下已存在相同机型")?;
            let model_id = format!("m_{}", id);
            let product_model_id = format!("pm_{}", model_id);
            tx.execute(
                "INSERT INTO models(id,brand,name) VALUES(?1,?2,?3)",
                params![model_id, brand, short_name],
            )?;
            tx.execute(
                "INSERT INTO product_models(id,model_name) VALUES(?1,?2)",
                params![product_model_id, display_name],
            )?;
            audit_id = product_model_id;
        }
        3 => {
            ensure(
                !dict_add_exists(&tx, "stores", "store_name", name)?,
                "门店名称已存在",
            )?;
            tx.execute(
                "INSERT INTO stores(id,store_name,created_at,updated_at) VALUES(?1,?2,?3,?4)",
                params![id, name, now, now],
            )?;
        }
        4 => {
            ensure(
                !dict_add_exists(&tx, "warehouses", "warehouse_name", name)?,
                "仓库名称已存在",
            )?;
            tx.execute(
                "INSERT INTO warehouses(id,warehouse_name,created_at,updated_at) VALUES(?1,?2,?3,?4)",
                params![id, name, now, now],
            )?;
        }
        5 => {
            ensure(
                !dict_add_exists(&tx, "payment_methods", "method_name", name)?,
                "收付款方式已存在",
            )?;
            tx.execute(
                "INSERT INTO payment_methods(id,method_name,is_default,is_active) VALUES(?1,?2,0,1)",
                params![id, name],
            )?;
        }
        11 => {
            ensure(
                !dict_add_exists(&tx, "repair_projects", "project_name", name)?,
                "维修项目已存在",
            )?;
            let category_id = category_id.trim();
            ensure(!category_id.is_empty(), "请选择维修项目分类")?;
            ensure(
                dict_table_has(&tx, "repair_project_categories", "id", category_id)?,
                "所选维修项目分类不存在，请重新选择",
            )?;
            let cost = if value.trim().is_empty() {
                0
            } else {
                parse_money_cents(value).ok_or_else(|| AppError::msg("工时费格式不正确"))?
            };
            ensure(cost >= 0, "工时费不能为负")?;
            tx.execute(
                "INSERT INTO repair_projects(id,category_id,project_name,labor_cost) VALUES(?1,?2,?3,?4)",
                params![id, category_id, name, cost],
            )?;
        }
        12 => {
            ensure(
                !dict_add_exists(&tx, "repair_progresses", "progress_name", name)?,
                "维修进度已存在",
            )?;
            let code = format!("custom_{}", &id[..8]);
            tx.execute(
                "INSERT INTO repair_progresses(id,progress_code,progress_name) VALUES(?1,?2,?3)",
                params![id, code, name],
            )?;
        }
        13 => {
            let item_type = match value.trim() {
                "income" | "expense" | "both" => value.trim(),
                "" => "both",
                _ => return Err(AppError::msg("收支类型无效")),
            };
            ensure(
                !dict_add_exists(&tx, "income_expense_items", "item_name", name)?,
                "收支项目已存在",
            )?;
            tx.execute(
                "INSERT INTO income_expense_items(id,item_name,item_type) VALUES(?1,?2,?3)",
                params![id, name, item_type],
            )?;
        }
        14 => {
            ensure(
                !dict_add_exists(&tx, "notification_templates", "template_name", name)?,
                "短信模板已存在",
            )?;
            let content = value.trim();
            ensure(!content.is_empty(), "请输入模板内容")?;
            tx.execute(
                "INSERT INTO notification_templates(id,template_name,template_content) VALUES(?1,?2,?3)",
                params![id, name, content],
            )?;
        }
        16 => {
            ensure(
                !dict_add_exists(&tx, "repair_model_brands", "brand_name", name)?
                    && !dict_table_has(&tx, "models", "brand", name)?,
                "该品牌已存在",
            )?;
            let brand_id = format!("rmb_{}", id);
            tx.execute(
                "INSERT INTO repair_model_brands(id,brand_name) VALUES(?1,?2)",
                params![brand_id, name],
            )?;
            audit_id = brand_id;
        }
        _ => return Err(AppError::msg("未知的基础资料分类")),
    }
    repo::audit(
        &tx,
        &auth.user_id,
        "add_dictionary_item",
        "dictionary",
        &audit_id,
        &format!("新增{}：{}", label, name),
    )?;
    tx.commit()?;
    Ok(())
}

fn dict_table_col(section: usize) -> Option<(&'static str, &'static str)> {
    match section {
        0 => Some(("customer_categories", "category_name")),
        1 => Some(("customer_levels", "level_name")),
        2 => Some(("supplier_categories", "category_name")),
        3 => Some(("stores", "store_name")),
        4 => Some(("warehouses", "warehouse_name")),
        5 => Some(("payment_methods", "method_name")),
        6 => Some(("product_categories", "category_name")),
        7 => Some(("product_brands", "brand_name")),
        8 => Some(("product_models", "model_name")),
        9 => Some(("product_specifications", "specification_name")),
        10 => Some(("repair_project_categories", "category_name")),
        11 => Some(("repair_projects", "project_name")),
        12 => Some(("repair_progresses", "progress_name")),
        13 => Some(("income_expense_items", "item_name")),
        14 => Some(("notification_templates", "template_name")),
        16 => Some(("repair_model_brands", "brand_name")),
        _ => None,
    }
}

fn dict_section_label(section: usize) -> &'static str {
    match section {
        0 => "客户类别",
        1 => "客户等级",
        2 => "供应商类别",
        3 => "门店",
        4 => "仓库",
        5 => "收付款方式",
        6 => "配件分类",
        7 => "配件品牌",
        8 => "维修机型",
        9 => "配件规格",
        10 => "维修项目类别",
        11 => "维修项目",
        12 => "维修进度",
        13 => "收支项目",
        14 => "短信模板",
        16 => "维修机型品牌",
        _ => "基础资料",
    }
}

fn dict_table_has(
    tx: &rusqlite::Transaction,
    table: &str,
    col: &str,
    value: &str,
) -> Result<bool> {
    let exists: bool = tx.query_row(
        &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE {col}=?1)"),
        [value],
        |r| r.get(0),
    )?;
    Ok(exists)
}

/// 新增/编辑维修机型时可选的品牌：注册过的品牌、已有 models 记录中的品牌，
/// 以及历史孤儿记录仍在使用的「其他」。
fn model_brand_available(tx: &rusqlite::Transaction, brand: &str) -> Result<bool> {
    if brand == "其他" {
        return Ok(true);
    }
    Ok(dict_table_has(tx, "repair_model_brands", "brand_name", brand)?
        || dict_table_has(tx, "models", "brand", brand)?)
}

/// 返回 `(维修机型显示名, models.name)`。
/// 用户输入里已带品牌前缀时去掉重复前缀；未带时自动补全，
/// 让 product_models 中的名称与历史数据（如「华为 Mate 90」）保持一致。
fn strip_brand_prefix<'a>(name: &'a str, brand: &str) -> &'a str {
    let name = name.trim();
    let brand = brand.trim();
    if !brand.is_empty()
        && name.len() > brand.len()
        && name.is_char_boundary(brand.len())
        && name[..brand.len()].eq_ignore_ascii_case(brand)
        && name[brand.len()..]
            .chars()
            .next()
            .map(|c| c.is_whitespace())
            .unwrap_or(false)
    {
        let rest = name[brand.len()..].trim();
        if !rest.is_empty() {
            return rest;
        }
    }
    name
}

fn model_names(name: &str, brand: &str) -> (String, String) {
    let brand = brand.trim();
    let short = strip_brand_prefix(name.trim(), brand);
    (format!("{brand} {short}"), short.to_string())
}

fn linked_model_id(
    tx: &rusqlite::Transaction,
    product_model_id: &str,
) -> Result<Option<String>> {
    Ok(tx
        .query_row(
            "SELECT id FROM models WHERE 'pm_' || id = ?1",
            [product_model_id],
            |r| r.get(0),
        )
        .optional()?)
}

/// 编辑基础资料字典项；`id` 为对应子页面中的记录主键。
pub fn update_dictionary_item(
    pool: &SqlitePool,
    auth: &AuthContext,
    section: usize,
    id: &str,
    name: &str,
    value: &str,
    category_id: &str,
) -> Result<()> {
    auth.require(Permission::ManageSettings)?;
    let (table, col) = dict_table_col(section)
        .ok_or_else(|| AppError::msg("操作日志不支持编辑"))?;
    let label = dict_section_label(section);
    let name = name.trim();
    let id = id.trim();
    ensure(!name.is_empty(), "名称不能为空")?;
    ensure(!id.is_empty(), "记录不存在或已被删除")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let exists: bool = tx.query_row(
        &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id=?1)"),
        [id],
        |r| r.get(0),
    )?;
    ensure(exists, "记录不存在或已被删除")?;
    if section != 8 {
        let duplicate: bool = tx.query_row(
            &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE {col}=?1 AND id<>?2)"),
            params![name, id],
            |r| r.get(0),
        )?;
        ensure(
            !duplicate,
            if section == 16 { "该品牌已存在" } else { "该名称已存在" },
        )?;
    }
    match section {
        3 | 4 => {
            let now = now_str();
            tx.execute(
                &format!("UPDATE {table} SET {col}=?2, updated_at=?3 WHERE id=?1"),
                params![id, name, now],
            )?;
        }
        8 => {
            let brand = category_id.trim();
            ensure(!brand.is_empty(), "请选择机型品牌")?;
            ensure(
                model_brand_available(&tx, brand)?,
                "所选机型品牌不存在，请重新选择",
            )?;
            let linked_model = linked_model_id(&tx, id)?;
            // 编辑时表单回显的是带旧品牌前缀的全名；换品牌后先去掉旧前缀，
            // 避免出现「新品牌 旧品牌 机型名」这样的重复名称。
            let mut effective_name = name.trim().to_string();
            if let Some(model_id) = linked_model.as_deref() {
                let old_brand: String = tx.query_row(
                    "SELECT brand FROM models WHERE id=?1",
                    [model_id],
                    |r| r.get(0),
                )?;
                if old_brand != brand {
                    let stripped = strip_brand_prefix(&effective_name, &old_brand);
                    if stripped != effective_name {
                        effective_name = stripped.trim().to_string();
                    }
                }
            }
            let (display_name, short_name) = model_names(&effective_name, brand);
            let duplicate_display: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM product_models WHERE model_name=?1 AND id<>?2)",
                params![display_name, id],
                |r| r.get(0),
            )?;
            ensure(!duplicate_display, "该品牌下已存在相同机型")?;
            if let Some(model_id) = linked_model {
                let duplicate_model: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM models WHERE brand=?1 AND name=?2 AND id<>?3)",
                    params![brand, short_name, model_id],
                    |r| r.get(0),
                )?;
                ensure(!duplicate_model, "该品牌下已存在相同机型")?;
                tx.execute(
                    "UPDATE models SET brand=?2, name=?3 WHERE id=?1",
                    params![model_id, brand, short_name],
                )?;
                tx.execute(
                    "UPDATE product_models SET model_name=?2 WHERE id=?1",
                    params![id, display_name],
                )?;
            } else {
                // 兼容旧版本只写 product_models 的孤儿记录：补齐 models 并迁移引用。
                let duplicate_model: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM models WHERE brand=?1 AND name=?2)",
                    params![brand, short_name],
                    |r| r.get(0),
                )?;
                ensure(!duplicate_model, "该品牌下已存在相同机型")?;
                let model_id = format!("m_{}", id);
                let new_product_model_id = format!("pm_{}", model_id);
                tx.execute(
                    "INSERT INTO models(id,brand,name) VALUES(?1,?2,?3)",
                    params![model_id, brand, short_name],
                )?;
                tx.execute(
                    "UPDATE product_models SET id=?2, model_name=?3 WHERE id=?1",
                    params![id, new_product_model_id, display_name],
                )?;
                tx.execute(
                    "UPDATE parts SET model_id=?2 WHERE model_id=?1",
                    params![id, new_product_model_id],
                )?;
            }
        }
        11 => {
            let cost = if value.trim().is_empty() {
                0
            } else {
                parse_money_cents(value).ok_or_else(|| AppError::msg("工时费格式不正确"))?
            };
            ensure(cost >= 0, "工时费不能为负")?;
            let category_id = category_id.trim();
            ensure(!category_id.is_empty(), "请选择维修项目分类")?;
            ensure(
                dict_table_has(&tx, "repair_project_categories", "id", category_id)?,
                "所选维修项目分类不存在，请重新选择",
            )?;
            tx.execute(
                "UPDATE repair_projects SET category_id=?2, project_name=?3, labor_cost=?4 WHERE id=?1",
                params![id, category_id, name, cost],
            )?;
        }
        13 => {
            let item_type = match value.trim() {
                "income" | "expense" | "both" => value.trim(),
                "" => "both",
                _ => return Err(AppError::msg("收支类型无效")),
            };
            tx.execute(
                "UPDATE income_expense_items SET item_name=?2, item_type=?3 WHERE id=?1",
                params![id, name, item_type],
            )?;
        }
        14 => {
            let content = value.trim();
            ensure(!content.is_empty(), "请输入模板内容")?;
            tx.execute(
                "UPDATE notification_templates SET template_name=?2, template_content=?3 WHERE id=?1",
                params![id, name, content],
            )?;
        }
        16 => {
            let old_brand: String = tx.query_row(
                "SELECT brand_name FROM repair_model_brands WHERE id=?1",
                [id],
                |r| r.get(0),
            )?;
            if old_brand != name {
                ensure(
                    !dict_table_has(&tx, "models", "brand", name)?,
                    "该品牌已存在",
                )?;
                tx.execute(
                    "UPDATE models SET brand=?2 WHERE brand=?1",
                    params![old_brand, name],
                )?;
                tx.execute(
                    "UPDATE repair_model_brands SET brand_name=?2 WHERE id=?1",
                    params![id, name],
                )?;
            }
        }
        _ => {
            tx.execute(
                &format!("UPDATE {table} SET {col}=?2 WHERE id=?1"),
                params![id, name],
            )?;
        }
    }
    repo::audit(
        &tx,
        &auth.user_id,
        "update_dictionary_item",
        "dictionary",
        id,
        &format!("编辑{}：{}", label, name),
    )?;
    tx.commit()?;
    Ok(())
}

/// 删除基础资料字典项；被业务数据引用的记录会给出明确提示并拒绝删除。
pub fn delete_dictionary_item(
    pool: &SqlitePool,
    auth: &AuthContext,
    section: usize,
    id: &str,
) -> Result<()> {
    auth.require(Permission::ManageSettings)?;
    let (table, col) = dict_table_col(section)
        .ok_or_else(|| AppError::msg("操作日志不支持删除"))?;
    let label = dict_section_label(section);
    let id = id.trim();
    ensure(!id.is_empty(), "记录不存在或已被删除")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let name: Option<String> = tx
        .query_row(
            &format!("SELECT {col} FROM {table} WHERE id=?1"),
            [id],
            |r| r.get(0),
        )
        .optional()?;
    let name = name.ok_or_else(|| AppError::msg("记录不存在或已被删除"))?;
    let linked_model = if section == 8 {
        linked_model_id(&tx, id)?
    } else {
        None
    };
    if let Some(model_id) = &linked_model {
        for (ref_table, ref_col) in [("devices", "model_id"), ("part_compat", "model_id")] {
            ensure(
                !dict_table_has(&tx, ref_table, ref_col, model_id)?,
                "该维修机型已被业务数据引用，无法删除",
            )?;
        }
    }
    if section == 16 {
        ensure(
            !dict_table_has(&tx, "models", "brand", &name)?,
            "该品牌下仍有维修机型，无法删除",
        )?;
    }
    match section {
        6 => ensure(
            !dict_table_has(&tx, "parts", "category", &name)?,
            "该配件分类已被配件档案引用，无法删除",
        )?,
        7 => ensure(
            !dict_table_has(&tx, "parts", "brand", &name)?,
            "该配件品牌已被配件档案引用，无法删除",
        )?,
        _ => {}
    }
    let refs: &[(&str, &str)] = match section {
        0 => &[("customers", "customer_type")],
        1 => &[("customers", "level_id")],
        2 => &[("suppliers", "category_id")],
        3 => &[
            ("purchase_orders", "store_id"),
            ("orders", "store_id"),
            ("inventory", "store_id"),
            ("income_expenses", "store_id"),
            ("recycle_orders", "store_id"),
        ],
        4 => &[
            ("purchase_orders", "warehouse_id"),
            ("orders", "warehouse_id"),
            ("inventory", "warehouse_id"),
        ],
        5 => &[
            ("purchase_orders", "payment_method_id"),
            ("orders", "payment_method_id"),
            ("income_expenses", "payment_method_id"),
            ("recycle_orders", "payment_method_id"),
        ],
        8 => &[("parts", "model_id")],
        9 => &[("parts", "specification_id")],
        10 => &[("repair_projects", "category_id")],
        11 => &[("repair_orders", "repair_project_id")],
        13 => &[("income_expenses", "item_id")],
        _ => &[],
    };
    for (ref_table, ref_col) in refs {
        ensure(
            !dict_table_has(&tx, ref_table, ref_col, id)?,
            &format!("该{label}已被业务数据引用，无法删除"),
        )?;
    }
    tx.execute(&format!("DELETE FROM {table} WHERE id=?1"), params![id])
        .map_err(|e| AppError::msg(format!("{label}删除失败：{e}")))?;
    if let Some(model_id) = &linked_model {
        tx.execute("DELETE FROM models WHERE id=?1", params![model_id])?;
    }
    repo::audit(
        &tx,
        &auth.user_id,
        "delete_dictionary_item",
        "dictionary",
        id,
        &format!("删除{}：{}", label, name),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn list_income_expenses(pool: &SqlitePool, auth: &AuthContext) -> Result<Vec<IncomeExpenseRow>> {
    auth.require(Permission::ReportAll)?;
    let conn = pool.get()?;
    let mut s = conn.prepare(
        "SELECT ie.id,ie.income_expense_time,ie.type,COALESCE(ii.item_name,''),COALESCE(st.store_name,''),
                COALESCE(pm.method_name,''),ie.amount,COALESCE(u.display_name,''),COALESCE(ie.remarks,'')
         FROM income_expenses ie
         LEFT JOIN income_expense_items ii ON ii.id=ie.item_id
         LEFT JOIN stores st ON st.id=ie.store_id
         LEFT JOIN payment_methods pm ON pm.id=ie.payment_method_id
         LEFT JOIN users u ON u.id=ie.operator_id
         ORDER BY ie.income_expense_time DESC LIMIT 500",
    )?;
    let rows = s.query_map([], |r| {
        Ok(IncomeExpenseRow {
            id: r.get(0)?,
            occurred_at: r.get(1)?,
            kind: r.get(2)?,
            item_name: r.get(3)?,
            store_name: r.get(4)?,
            method_name: r.get(5)?,
            amount: r.get(6)?,
            operator: r.get(7)?,
            remarks: r.get(8)?,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

#[allow(clippy::too_many_arguments)]
pub fn create_income_expense(
    pool: &SqlitePool,
    auth: &AuthContext,
    kind: &str,
    item_id: &str,
    amount: Cents,
    method_id: &str,
    store_id: &str,
    remarks: &str,
) -> Result<()> {
    auth.require(Permission::ReportAll)?;
    ensure(kind == "income" || kind == "expense", "收支类型无效")?;
    ensure(amount > 0, "收支金额必须大于 0")?;
    ensure(!item_id.trim().is_empty(), "请选择收支项目")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let item: Option<(String, String)> = tx
        .query_row(
            "SELECT item_name,item_type FROM income_expense_items WHERE id=?1",
            [item_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (item_name, item_type) = item.ok_or_else(|| AppError::msg("收支项目不存在"))?;
    ensure(
        item_type == kind || item_type == "both",
        "收支项目与收支类型不匹配",
    )?;
    let method_ok: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM payment_methods WHERE id=?1 AND is_active=1)",
        [method_id],
        |r| r.get(0),
    )?;
    ensure(method_ok, "收付款方式不存在或已停用")?;
    let store_ok: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM stores WHERE id=?1)",
        [store_id],
        |r| r.get(0),
    )?;
    ensure(store_ok, "门店不存在")?;
    let id = new_id();
    tx.execute(
        "INSERT INTO income_expenses(id,income_expense_time,store_id,item_id,payment_method_id,amount,type,operator_id,remarks)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![id, now_str(), store_id, item_id, method_id, amount, kind, auth.user_id, remarks.trim()],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "create_income_expense",
        "income_expenses",
        &id,
        &format!("{} {} 分", item_name, amount),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn list_recycle_orders(pool: &SqlitePool, auth: &AuthContext) -> Result<Vec<RecycleRow>> {
    auth.require(Permission::Inventory)?;
    let conn = pool.get()?;
    let mut s = conn.prepare(
        "SELECT ro.id,ro.recycle_no,COALESCE(c.name,''),COALESCE(c.phone,''),COALESCE(ro.serial_number,''),
                COALESCE(p.name,''),COALESCE(p.sku,''),ro.quantity,ro.price,COALESCE(u.display_name,''),
                ro.recycle_time,COALESCE(ro.remarks,''),COALESCE(pm.method_name,''),COALESCE(st.store_name,''),
                COALESCE(ro.status,'normal'),COALESCE(ro.reversed_at,''),COALESCE(ro.reverse_reason,'')
         FROM recycle_orders ro
         LEFT JOIN customers c ON c.id=ro.customer_id
         LEFT JOIN parts p ON p.id=ro.product_id
         LEFT JOIN users u ON u.id=ro.recycler_id
         LEFT JOIN payment_methods pm ON pm.id=ro.payment_method_id
         LEFT JOIN stores st ON st.id=ro.store_id
         ORDER BY ro.recycle_time DESC, ro.id DESC LIMIT 500",
    )?;
    let rows = s.query_map([], |r| {
        Ok(RecycleRow {
            id: r.get(0)?,
            recycle_no: r.get(1)?,
            customer: r.get(2)?,
            phone: r.get(3)?,
            serial_number: r.get(4)?,
            part_name: r.get(5)?,
            part_sku: r.get(6)?,
            quantity: r.get(7)?,
            price: r.get(8)?,
            recycler: r.get(9)?,
            recycle_time: r.get(10)?,
            remarks: r.get(11)?,
            method_name: r.get(12)?,
            store_name: r.get(13)?,
            status: r.get(14)?,
            reversed_at: r.get(15)?,
            reverse_reason: r.get(16)?,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

#[allow(clippy::too_many_arguments)]
pub fn create_recycle_order(
    pool: &SqlitePool,
    auth: &AuthContext,
    customer_name: &str,
    phone: &str,
    serial_number: &str,
    part_id: &str,
    qty: i64,
    price: Cents,
    method_id: &str,
    store_id: &str,
    remarks: &str,
) -> Result<String> {
    auth.require(Permission::Inventory)?;
    ensure(
        !customer_name.trim().is_empty() && !phone.trim().is_empty(),
        "回收客户姓名与手机号必填",
    )?;
    ensure(qty > 0, "回收数量必须大于 0")?;
    ensure(price >= 0, "回收单价不能为负")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let part_info: Option<(i64, String, String)> = tx
        .query_row(
            "SELECT active,name,sku FROM parts WHERE id=?1",
            [part_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let (active, part_name, part_sku) =
        part_info.ok_or_else(|| AppError::msg("回收配件不存在或已停用"))?;
    ensure(active == 1, "回收配件不存在或已停用")?;
    let method_ok: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM payment_methods WHERE id=?1 AND is_active=1)",
        [method_id],
        |r| r.get(0),
    )?;
    ensure(method_ok, "收付款方式不存在或已停用")?;
    let store_ok: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM stores WHERE id=?1)",
        [store_id],
        |r| r.get(0),
    )?;
    ensure(store_ok, "门店不存在")?;
    let customer_id = find_or_create_customer(&tx, customer_name.trim(), phone.trim())?;
    let id = new_id();
    let no = repo::next_no(&tx, "recycle")?;
    let now = now_str();
    let move_id = repo::apply_in(
        &tx,
        part_id,
        qty,
        price * 100,
        MoveType::InRecycle,
        "recycle",
        &id,
        "回收入库",
        &auth.user_id,
    )?;
    let total = price.saturating_mul(qty);
    let expense_id = if total > 0 {
        let exp_id = new_id();
        tx.execute(
            "INSERT INTO income_expenses(id,income_expense_time,store_id,item_id,payment_method_id,amount,type,operator_id,remarks)
             VALUES(?1,?2,?3,'iei_recycle_expense',?4,?5,'expense',?6,?7)",
            params![
                exp_id,
                now,
                store_id,
                method_id,
                total,
                auth.user_id,
                format!("回收单 {} · {} ×{}", no, part_name, qty)
            ],
        )?;
        Some(exp_id)
    } else {
        None
    };
    tx.execute(
        "INSERT INTO recycle_orders(id,recycle_no,customer_id,serial_number,product_id,quantity,price,recycler_id,recycle_time,remarks,
         payment_method_id,store_id,status,expense_id,stock_move_id)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,'normal',?13,?14)",
        params![
            id,
            no,
            customer_id,
            serial_number.trim(),
            part_id,
            qty,
            price,
            auth.user_id,
            now,
            remarks.trim(),
            method_id,
            store_id,
            expense_id,
            move_id
        ],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "create_recycle_order",
        "recycle_orders",
        &id,
        &format!("{} {} 数量 {} 单价 {} 分", no, part_sku, qty, price),
    )?;
    tx.commit()?;
    Ok(id)
}

/// 撤销回收单：冲回库存、删除原回收支出，并在单据上保留撤销痕迹。
pub fn void_recycle_order(
    pool: &SqlitePool,
    auth: &AuthContext,
    recycle_id: &str,
    reason: &str,
) -> Result<()> {
    auth.require(Permission::Inventory)?;
    let reason = reason.trim();
    ensure(!reason.is_empty(), "请填写撤销原因")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let row: Option<(String, String, i64, String, String, String)> = tx
        .query_row(
            "SELECT recycle_no,COALESCE(product_id,''),quantity,COALESCE(status,'normal'),
                    COALESCE(stock_move_id,''),COALESCE(expense_id,'')
             FROM recycle_orders WHERE id=?1",
            [recycle_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .optional()?;
    let (no, part_id, quantity, status, move_id, expense_id) =
        row.ok_or_else(|| AppError::msg("回收单不存在或已被删除"))?;
    ensure(status == "normal", "该回收单已撤销，不能重复撤销")?;
    ensure(!part_id.trim().is_empty() && quantity > 0, "回收单数据异常，无法撤销")?;
    let move_id = if move_id.trim().is_empty() {
        tx.query_row(
            "SELECT id FROM stock_moves
             WHERE ref_type='recycle' AND ref_id=?1 AND move_type='IN_RECYCLE' AND reversal_of IS NULL
             ORDER BY created_at LIMIT 1",
            [recycle_id],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    } else {
        Some(move_id)
    };
    let move_id =
        move_id.ok_or_else(|| AppError::msg("未找到回收入库流水，无法撤销该回收单"))?;
    let matched: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM stock_moves WHERE id=?1 AND part_id=?2 AND qty=?3 AND move_type='IN_RECYCLE')",
        params![move_id, part_id, quantity],
        |r| r.get(0),
    )?;
    ensure(matched, "回收入库流水与回收单不一致，无法撤销")?;
    repo::reverse_move(&tx, &move_id, &auth.user_id).map_err(|e| {
        AppError::msg(format!(
            "无法撤销：{}（对应配件可能已被领用或销售，请先退回后再试）",
            e
        ))
    })?;
    if !expense_id.trim().is_empty() {
        tx.execute("DELETE FROM income_expenses WHERE id=?1", [expense_id])?;
    }
    tx.execute(
        "UPDATE recycle_orders
         SET status='void',reversed_at=?2,reversed_by=?3,reverse_reason=?4
         WHERE id=?1",
        params![recycle_id, now_str(), auth.user_id, reason],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "void_recycle_order",
        "recycle_orders",
        recycle_id,
        &format!("撤销回收单 {}：{}", no, reason),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn dashboard(pool: &SqlitePool, auth: &AuthContext) -> Result<DashboardData> {
    auth.require(Permission::ReportDay)?;
    let conn = pool.get()?;
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let mut d = DashboardData {
        today_revenue: conn.query_row(
            "SELECT COALESCE((SELECT SUM(final_fee) FROM repair_orders WHERE status='done' AND substr(COALESCE(paid_at,created_at),1,10)=?1),0)
                  + COALESCE((SELECT SUM(total) FROM orders WHERE status<>'void' AND substr(created_at,1,10)=?1),0)
                  - COALESCE((SELECT SUM(total_refund) FROM sales_returns WHERE substr(created_at,1,10)=?1),0)",
            [&today],
            |r| r.get(0),
        )?,
        today_repair_count: conn.query_row(
            "SELECT COUNT(*) FROM repair_orders WHERE substr(created_at,1,10)=?1",
            [&today],
            |r| r.get(0),
        )?,
        ready_count: conn.query_row(
            "SELECT COUNT(*) FROM repair_orders WHERE status='ready'",
            [],
            |r| r.get(0),
        )?,
        low_stock_count: conn.query_row(
            "SELECT COUNT(*) FROM parts p LEFT JOIN inventory i ON i.part_id=p.id WHERE p.active=1 AND COALESCE(i.qty,0)<=p.min_qty",
            [],
            |r| r.get(0),
        )?,
        ..Default::default()
    };
    {
        let mut s=conn.prepare("SELECT status,COUNT(*) FROM repair_orders WHERE status NOT IN ('done','cancelled') GROUP BY status")?;
        for row in s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
            d.status_counts.push(row?);
        }
    }
    {
        let mut s=conn.prepare("SELECT r.id,r.order_no,COALESCE(c.name,''),COALESCE(m.brand||' '||m.name,''),COALESCE(d.imei,''),r.fault_desc,r.status,r.quoted_fee,r.final_fee,COALESCE(u.display_name,''),r.created_at,COALESCE(r.warranty_free,0) FROM repair_orders r LEFT JOIN customers c ON c.id=r.customer_id LEFT JOIN devices d ON d.id=r.device_id LEFT JOIN models m ON m.id=d.model_id LEFT JOIN users u ON u.id=r.technician ORDER BY r.created_at DESC LIMIT 8")?;
        for row in s.query_map([], |r| {
            Ok(RepairRow {
                id: r.get(0)?,
                order_no: r.get(1)?,
                customer_name: r.get(2)?,
                device: r.get(3)?,
                imei: r.get(4)?,
                fault_desc: r.get(5)?,
                status: RepairStatus::parse(&r.get::<_, String>(6)?),
                quoted_fee: r.get(7)?,
                final_fee: r.get(8)?,
                technician_name: r.get(9)?,
                created_at: r.get(10)?,
                warranty_free: r.get::<_, i64>(11)? != 0,
            })
        })? {
            d.recent_repairs.push(row?);
        }
    }
    {
        let mut s=conn.prepare("SELECT p.id,p.sku,p.name,p.category,COALESCE(i.qty,0),COALESCE(i.avg_cost,0),p.sale_price,p.min_qty,COALESCE((SELECT group_concat(m.brand||' '||m.name,' / ') FROM part_compat pc JOIN models m ON m.id=pc.model_id WHERE pc.part_id=p.id),''),COALESCE(p.brand,'') FROM parts p LEFT JOIN inventory i ON i.part_id=p.id WHERE p.active=1 AND COALESCE(i.qty,0)<=p.min_qty ORDER BY COALESCE(i.qty,0) LIMIT 8")?;
        for row in s.query_map([], |r| {
            Ok(PartRow {
                id: r.get(0)?,
                sku: r.get(1)?,
                name: r.get(2)?,
                category: r.get(3)?,
                brand: r.get(9)?,
                qty: r.get(4)?,
                avg_cost: r.get(5)?,
                sale_price: r.get(6)?,
                min_qty: r.get(7)?,
                compat: r.get(8)?,
                specification: String::new(),
                cost_price: 0,
                expiry_date: 0,
                initial_stock: 0,
                remarks: String::new(),
                barcode: String::new(),
            })
        })? {
            d.low_stock.push(row?);
        }
    }
    Ok(d)
}

pub fn reports(pool: &SqlitePool, auth: &AuthContext) -> Result<ReportData> {
    auth.require(Permission::ReportAll)?;
    let conn = pool.get()?;
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let mut r = ReportData::default();
    let repair_revenue: Cents = conn.query_row(
        "SELECT COALESCE(SUM(final_fee),0) FROM repair_orders WHERE status='done' AND substr(COALESCE(paid_at,created_at),1,10)=?1",
        [&today],
        |x| x.get(0),
    )?;
    let repair_cost: Cents = conn.query_row(
        "SELECT COALESCE(SUM(parts_cost),0) FROM repair_orders WHERE status='done' AND substr(COALESCE(paid_at,created_at),1,10)=?1",
        [&today],
        |x| x.get(0),
    )?;
    let sale_gross: Cents = conn.query_row(
        "SELECT COALESCE(SUM(total),0) FROM orders WHERE status<>'void' AND substr(created_at,1,10)=?1",
        [&today],
        |x| x.get(0),
    )?;
    let sale_returns_today: Cents = conn.query_row(
        "SELECT COALESCE(SUM(total_refund),0) FROM sales_returns WHERE substr(created_at,1,10)=?1",
        [&today],
        |x| x.get(0),
    )?;
    let sale_cost: Cents = conn.query_row(
        "SELECT COALESCE(SUM((oi.qty*oi.unit_cost+50)/100),0) FROM order_items oi JOIN orders o ON o.id=oi.order_id WHERE o.status<>'void' AND substr(o.created_at,1,10)=?1",
        [&today],
        |x| x.get(0),
    )?;
    let return_cost: Cents = conn.query_row(
        "SELECT COALESCE(SUM((sri.qty*sri.unit_cost+50)/100),0) FROM sales_return_items sri JOIN sales_returns sr ON sr.id=sri.return_id WHERE substr(sr.created_at,1,10)=?1",
        [&today],
        |x| x.get(0),
    )?;
    let sale_revenue = sale_gross - sale_returns_today;
    r.repair_revenue = repair_revenue;
    r.sale_revenue = sale_revenue;
    r.revenue = repair_revenue + sale_revenue;
    r.repair_profit = repair_revenue - repair_cost;
    r.sale_profit = sale_revenue - (sale_cost - return_cost);
    r.gross_profit = r.repair_profit + r.sale_profit;
    r.cash_in = conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN kind='refund' THEN -amount ELSE amount END),0) FROM payments WHERE kind IN ('deposit','payment','credit_repay','refund') AND substr(created_at,1,10)=?1",
        [&today],
        |x| x.get(0),
    )?;
    r.stock_amount = conn.query_row(
        "SELECT COALESCE(SUM(total_amount),0) FROM inventory",
        [],
        |x| x.get(0),
    )?;
    r.repair_count = conn.query_row(
        "SELECT COUNT(*) FROM repair_orders WHERE status='done' AND substr(COALESCE(paid_at,created_at),1,10)=?1",
        [&today],
        |x| x.get(0),
    )?;
    r.sale_count = conn.query_row(
        "SELECT COUNT(*) FROM orders WHERE status<>'void' AND substr(created_at,1,10)=?1",
        [&today],
        |x| x.get(0),
    )?;
    {
        let mut s = conn.prepare(
            "SELECT COALESCE(u.display_name,'未分配'),
                    COUNT(*),
                    COALESCE(SUM((SELECT COALESCE(SUM(CASE WHEN qi.item_type='labor' THEN qi.qty*qi.unit_price ELSE 0 END),0) FROM repair_quote_items qi WHERE qi.order_id=r.id)),0),
                    COALESCE(SUM(r.final_fee),0),
                    COALESCE(SUM(r.final_fee-r.parts_cost),0),
                    COALESCE(u.commission_rate,0)
             FROM repair_orders r LEFT JOIN users u ON u.id=r.technician
             WHERE r.status='done'
             GROUP BY r.technician
             ORDER BY COUNT(*) DESC",
        )?;
        for row in s.query_map([], |x| {
            Ok((
                x.get::<_, String>(0)?,
                x.get::<_, i64>(1)?,
                x.get::<_, Cents>(2)?,
                x.get::<_, Cents>(3)?,
                x.get::<_, Cents>(4)?,
                x.get::<_, i64>(5)?,
            ))
        })? {
            let (name, orders, labor_fee, revenue, profit, rate) = row?;
            let commission = labor_fee * rate / 10000;
            r.tech_perf.push(TechPerf {
                name,
                orders,
                labor_fee,
                revenue,
                profit,
                commission,
            });
        }
    }
    {
        let mut s = conn.prepare(
            "SELECT p.id,p.sku,p.name,p.category,COALESCE(i.qty,0),COALESCE(i.avg_cost,0),p.sale_price,p.min_qty,
                    COALESCE((SELECT group_concat(m.brand||' '||m.name,' / ') FROM part_compat pc JOIN models m ON m.id=pc.model_id WHERE pc.part_id=p.id),''),COALESCE(p.brand,'')
             FROM parts p LEFT JOIN inventory i ON i.part_id=p.id
             WHERE p.active=1 AND COALESCE(i.qty,0)>0
               AND NOT EXISTS (SELECT 1 FROM stock_moves sm WHERE sm.part_id=p.id AND sm.qty<0 AND sm.move_type LIKE 'OUT_%' AND substr(sm.created_at,1,10)>=date('now','localtime','-90 days'))
             ORDER BY COALESCE(i.total_amount,0) DESC LIMIT 100",
        )?;
        for row in s.query_map([], |x| {
            Ok(PartRow {
                id: x.get(0)?,
                sku: x.get(1)?,
                name: x.get(2)?,
                category: x.get(3)?,
                brand: x.get(9)?,
                qty: x.get(4)?,
                avg_cost: x.get(5)?,
                sale_price: x.get(6)?,
                min_qty: x.get(7)?,
                compat: x.get(8)?,
                specification: String::new(),
                cost_price: 0,
                expiry_date: 0,
                initial_stock: 0,
                remarks: String::new(),
                barcode: String::new(),
            })
        })? {
            r.dead_stock.push(row?);
        }
    }
    Ok(r)
}

fn csv_field(v: &str) -> String {
    if v.contains(',') || v.contains('"') || v.contains('\n') || v.contains('\r') {
        format!("\"{}\"", v.replace('"', "\"\""))
    } else {
        v.to_string()
    }
}

pub fn export_report_csv(pool: &SqlitePool, auth: &AuthContext) -> Result<String> {
    auth.require(Permission::ReportAll)?;
    let r = reports(pool, auth)?;
    let settings = load_settings(pool)?;
    let dir = crate::db::data_dir().join("exports");
    std::fs::create_dir_all(&dir)?;
    let name = format!(
        "report_{}.csv",
        chrono::Local::now().format("%Y%m%d_%H%M%S")
    );
    let path = dir.join(&name);
    let mut lines: Vec<String> = Vec::new();
    lines.push(csv_field(&format!(
        "门店,{}",
        settings.store_name
    )));
    lines.push(csv_field(&format!(
        "导出时间,{}",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
    )));
    lines.push("指标,金额(分),金额(元)".to_string());
    for (label, val) in [
        ("今日营收", r.revenue),
        ("维修收入", r.repair_revenue),
        ("零售净收入", r.sale_revenue),
        ("今日实收(现金)", r.cash_in),
        ("今日毛利", r.gross_profit),
        ("维修毛利", r.repair_profit),
        ("零售毛利", r.sale_profit),
        ("库存金额", r.stock_amount),
    ] {
        lines.push(format!("{},{},{:.2}", csv_field(label), val, val as f64 / 100.0));
    }
    lines.push(String::new());
    lines.push("技师,完成工单数,工时费(分),工单收入(分),工单毛利(分),提成(分)".to_string());
    for t in &r.tech_perf {
        lines.push(format!(
            "{},{},{},{},{},{}",
            csv_field(&t.name),
            t.orders,
            t.labor_fee,
            t.revenue,
            t.profit,
            t.commission
        ));
    }
    lines.push(String::new());
    lines.push("滞销配件(SKU),名称,当前库存,售价(分)".to_string());
    for p in &r.dead_stock {
        lines.push(format!(
            "{},{},{},{}",
            csv_field(&p.sku),
            csv_field(&p.name),
            p.qty,
            p.sale_price
        ));
    }
    let mut content = String::from("\u{feff}");
    content.push_str(&lines.join("\r\n"));
    std::fs::write(&path, content)?;
    Ok(path.display().to_string())
}

fn copy_dir_recursive(src: &std::path::Path, dst: &std::path::Path) -> Result<()> {
    if !src.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &to)?;
        } else if ty.is_file() {
            std::fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

pub fn backup_now(pool: &SqlitePool) -> Result<String> {
    // 备份始终落在当前数据库文件所在目录，保证测试库和自定义数据目录都不会
    // 误写到软件安装目录，也不会清掉其它数据库的旧备份。
    let dir = {
        let conn = pool.get()?;
        let mut stmt = conn.prepare("PRAGMA database_list")?;
        let mut rows = stmt.query([])?;
        let mut path = std::path::PathBuf::new();
        while let Some(row) = rows.next()? {
            let name: String = row.get(1)?;
            if name == "main" {
                let file: String = row.get(2)?;
                if !file.is_empty() {
                    path = std::path::PathBuf::from(file);
                }
                break;
            }
        }
        path.parent()
            .map(|dir| dir.join("backups"))
            .unwrap_or_else(|| crate::db::data_dir().join("backups"))
    };
    std::fs::create_dir_all(&dir)?;
    let base = format!(
        "fixstock_{}",
        chrono::Local::now().format("%Y%m%d_%H%M%S")
    );
    let mut name = format!("{base}.db");
    let mut suffix = 1;
    while dir.join(&name).exists() {
        suffix += 1;
        name = format!("{base}_{suffix}.db");
    }
    let path = dir.join(&name);
    let conn = pool.get()?;
    let sql = format!(
        "VACUUM INTO '{}'",
        path.to_string_lossy().replace('\'', "''")
    );
    conn.execute_batch(&sql)?;
    // 数据库与附件分开存储：备份时把附件目录一并复制到同批次备份目录，保证可恢复。
    let src_attachments = db_base_dir(pool)?.join("attachments");
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("fixstock")
        .to_string();
    if src_attachments.exists() {
        copy_dir_recursive(&src_attachments, &dir.join(format!("{stem}_attachments")))?;
    }
    let mut files: Vec<_> = std::fs::read_dir(&dir)?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().map(|x| x == "db").unwrap_or(false))
        .collect();
    files.sort_by_key(|e| e.file_name());
    while files.len() > 7 {
        let old = files.remove(0);
        let _ = std::fs::remove_file(old.path());
        if let Some(old_stem) = old.path().file_stem().and_then(|s| s.to_str()) {
            let old_att = dir.join(format!("{old_stem}_attachments"));
            if old_att.exists() {
                let _ = std::fs::remove_dir_all(old_att);
            }
        }
    }
    Ok(name)
}

/// 迁移数据库到新的数据目录并写入配置文件，重启后生效。
pub fn migrate_data_dir(pool: &SqlitePool, auth: &AuthContext, target: &str) -> Result<String> {
    auth.require(Permission::Backup)?;
    let raw = target.trim();
    let dir = if raw.is_empty() {
        crate::config::install_dir()
    } else {
        let p = std::path::PathBuf::from(raw);
        if p.is_absolute() {
            p
        } else {
            crate::config::install_dir().join(p)
        }
    };
    let current = crate::db::data_dir();
    ensure(dir != current, "新数据位置与当前位置相同")?;
    std::fs::create_dir_all(&dir)?;
    let db_file = dir.join("fixstock.db");
    ensure(
        !db_file.exists(),
        "目标位置已存在数据库文件，请选择其他目录",
    )?;
    let conn = pool.get()?;
    let sql = format!(
        "VACUUM INTO '{}'",
        db_file.to_string_lossy().replace('\'', "''")
    );
    conn.execute_batch(&sql)?;
    // 附件随数据目录一起迁移，避免数据库迁移后照片丢失。
    copy_dir_recursive(
        &db_base_dir(pool)?.join("attachments"),
        &dir.join("attachments"),
    )?;
    let mut cfg = crate::config::AppConfig::load();
    cfg.data_dir = Some(dir);
    cfg.save()?;
    Ok(format!(
        "数据库与附件目录已迁移到 {}，重启软件后生效",
        db_file.display()
    ))
}

/// 启动时若最近一次备份超过 24 小时则自动备份
pub fn auto_backup_if_due(pool: &SqlitePool) -> Result<Option<String>> {
    let dir = crate::db::data_dir().join("backups");
    std::fs::create_dir_all(&dir)?;
    let now = std::time::SystemTime::now();
    let mut latest: Option<std::time::SystemTime> = None;
    for entry in std::fs::read_dir(&dir)?.flatten() {
        if entry.path().extension().map(|x| x == "db").unwrap_or(false) {
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    if latest.map(|t| modified > t).unwrap_or(true) {
                        latest = Some(modified);
                    }
                }
            }
        }
    }
    if let Some(t) = latest {
        if now.duration_since(t).map(|d| d.as_secs() < 86_400).unwrap_or(false) {
            return Ok(None);
        }
    }
    Ok(Some(backup_now(pool)?))
}

/// 判断当前是否已有业务数据（不含仅作审计用途的日志）。
fn business_data_exists(tx: &rusqlite::Transaction<'_>) -> Result<bool> {
    const TABLES: &[&str] = &[
        "customers",
        "devices",
        "suppliers",
        "parts",
        "inventory",
        "stock_moves",
        "stocktakes",
        "repair_orders",
        "purchase_orders",
        "orders",
        "recycle_orders",
        "income_expenses",
    ];
    for table in TABLES {
        let sql = format!("SELECT EXISTS(SELECT 1 FROM {table})");
        let exists: i64 = tx.query_row(&sql, [], |r| r.get(0))?;
        if exists != 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

/// 当前业务表的记录总数，供设置页判断是否允许载入测试数据。
pub fn business_data_count(pool: &SqlitePool) -> Result<i64> {
    let mut conn = pool.get()?;
    let tx = conn.transaction()?;
    let mut total = 0i64;
    for table in [
        "customers",
        "devices",
        "suppliers",
        "parts",
        "inventory",
        "stock_moves",
        "stocktakes",
        "repair_orders",
        "purchase_orders",
        "orders",
        "recycle_orders",
        "income_expenses",
    ] {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        total += tx.query_row(&sql, [], |r| r.get::<_, i64>(0))?;
    }
    Ok(total)
}

fn sql_has_rows(tx: &rusqlite::Transaction<'_>, sql: &str) -> Result<bool> {
    let v: i64 = tx.query_row(sql, [], |r| r.get(0))?;
    Ok(v != 0)
}

/// 按用户勾选的业务范围清理数据：先自动备份，再在单一事务中完成校验、删除与序号重置。
/// 账号、角色、门店、仓库、收付款方式、基础字典与机型库始终保留。
pub fn clear_business_data(
    pool: &SqlitePool,
    auth: &AuthContext,
    scope: &ClearDataScope,
) -> Result<String> {
    ensure(auth.role == Role::Admin, "仅管理员可清空数据")?;
    ensure(scope.any(), "请至少选择一个需要清空的数据范围")?;

    // 清空前先落一份完整备份；即使后续校验失败也不会丢失现有数据。
    let backup = backup_now(pool)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // 事务提交后只删除这次被清空工单名下的受管附件目录。
    // 不能直接删除整个 attachments/repair：同一数据目录下可能并存多个数据库（测试、备份恢复等），
    // 它们各自的工单附件并不属于本次清空范围。
    let mut repair_ids_to_clean: Vec<String> = Vec::new();

    if scope.customers {
        if !scope.repairs
            && sql_has_rows(&tx, "SELECT EXISTS(SELECT 1 FROM repair_orders)")?
        {
            return Err(AppError::msg(
                "客户与设备仍被维修工单引用，请同时勾选「维修工单」",
            ));
        }
        if !scope.sales
            && sql_has_rows(
                &tx,
                "SELECT EXISTS(SELECT 1 FROM orders WHERE customer_id IS NOT NULL)",
            )?
        {
            return Err(AppError::msg(
                "客户仍被销售单引用，请同时勾选「销售单」",
            ));
        }
        if !scope.recycles
            && sql_has_rows(&tx, "SELECT EXISTS(SELECT 1 FROM recycle_orders)")?
        {
            return Err(AppError::msg(
                "客户仍被回收单引用，请同时勾选「回收单」",
            ));
        }
    }
    if scope.suppliers
        && !scope.purchases
        && sql_has_rows(
            &tx,
            "SELECT EXISTS(SELECT 1 FROM purchase_orders) OR EXISTS(SELECT 1 FROM purchase_returns)",
        )?
    {
        return Err(AppError::msg(
            "供应商仍被采购单引用，请同时勾选「采购单」",
        ));
    }
    if scope.inventory {
        if !scope.repairs
            && sql_has_rows(
                &tx,
                "SELECT EXISTS(SELECT 1 FROM repair_quote_items WHERE part_id IS NOT NULL) OR EXISTS(SELECT 1 FROM repair_part_usages)",
            )?
        {
            return Err(AppError::msg(
                "配件仍被维修工单引用，请同时勾选「维修工单」",
            ));
        }
        if !scope.purchases
            && sql_has_rows(
                &tx,
                "SELECT EXISTS(SELECT 1 FROM purchase_items) OR EXISTS(SELECT 1 FROM purchase_returns) OR EXISTS(SELECT 1 FROM purchase_return_items)",
            )?
        {
            return Err(AppError::msg(
                "配件仍被采购单引用，请同时勾选「采购单」",
            ));
        }
        if !scope.sales
            && sql_has_rows(
                &tx,
                "SELECT EXISTS(SELECT 1 FROM order_items) OR EXISTS(SELECT 1 FROM sales_returns) OR EXISTS(SELECT 1 FROM sales_return_items)",
            )?
        {
            return Err(AppError::msg(
                "配件仍被销售单引用，请同时勾选「销售单」",
            ));
        }
        if !scope.recycles
            && sql_has_rows(&tx, "SELECT EXISTS(SELECT 1 FROM recycle_orders)")?
        {
            return Err(AppError::msg(
                "配件仍被回收单引用，请同时勾选「回收单」",
            ));
        }
    }

    // 删除顺序按外键依赖从子到父；未勾选的模块不做任何修改。
    if scope.repairs {
        {
            let mut stmt = tx.prepare("SELECT id FROM repair_orders")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
            for row in rows {
                repair_ids_to_clean.push(row?);
            }
        }
        tx.execute("UPDATE repair_orders SET warranty_id=NULL, parent_order_id=NULL", [])?;
        tx.execute("DELETE FROM repair_logs", [])?;
        tx.execute("DELETE FROM repair_part_usages", [])?;
        tx.execute("DELETE FROM repair_quote_items", [])?;
        tx.execute("DELETE FROM warranties", [])?;
        tx.execute("DELETE FROM repair_orders", [])?;
        tx.execute("DELETE FROM payments WHERE ref_type='repair'", [])?;
    }
    if scope.sales {
        tx.execute("DELETE FROM sales_return_items", [])?;
        tx.execute("DELETE FROM sales_returns", [])?;
        tx.execute("DELETE FROM order_items", [])?;
        tx.execute("DELETE FROM orders", [])?;
        tx.execute("DELETE FROM payments WHERE ref_type='sale'", [])?;
    }
    if scope.purchases {
        tx.execute("DELETE FROM purchase_return_items", [])?;
        tx.execute("DELETE FROM purchase_returns", [])?;
        tx.execute("DELETE FROM purchase_items", [])?;
        tx.execute("DELETE FROM purchase_orders", [])?;
    }
    if scope.recycles {
        tx.execute(
            "DELETE FROM income_expenses WHERE id IN (SELECT expense_id FROM recycle_orders WHERE expense_id IS NOT NULL)",
            [],
        )?;
        tx.execute("DELETE FROM recycle_orders", [])?;
    }
    if scope.finance {
        tx.execute("DELETE FROM income_expenses", [])?;
        tx.execute(
            "UPDATE recycle_orders SET expense_id=NULL WHERE expense_id IS NOT NULL",
            [],
        )?;
    }
    if scope.inventory {
        tx.execute("DELETE FROM stocktake_items", [])?;
        tx.execute("DELETE FROM stocktakes", [])?;
        tx.execute("UPDATE stock_moves SET reversal_of=NULL", [])?;
        tx.execute("DELETE FROM stock_moves", [])?;
        tx.execute("DELETE FROM inventory", [])?;
        tx.execute("DELETE FROM product_images", [])?;
        tx.execute("DELETE FROM part_compat", [])?;
        tx.execute("DELETE FROM parts", [])?;
        tx.execute(
            "UPDATE sequences SET current=0 WHERE name IN ('part','stocktake')",
            [],
        )?;
    }
    if scope.customers {
        tx.execute("DELETE FROM devices", [])?;
        tx.execute("DELETE FROM customers", [])?;
    }
    if scope.suppliers {
        tx.execute("DELETE FROM suppliers", [])?;
    }
    if scope.audit_logs {
        tx.execute("DELETE FROM audit_logs", [])?;
    }
    if scope.repairs {
        tx.execute("UPDATE sequences SET current=0 WHERE name='repair'", [])?;
    }
    if scope.purchases {
        tx.execute(
            "UPDATE sequences SET current=0 WHERE name IN ('purchase','purchase_return')",
            [],
        )?;
    }
    if scope.sales {
        tx.execute(
            "UPDATE sequences SET current=0 WHERE name IN ('sale','sale_return')",
            [],
        )?;
    }
    if scope.recycles {
        tx.execute("UPDATE sequences SET current=0 WHERE name='recycle'", [])?;
    }
    let labels = scope.selected_labels().join("、");
    repo::audit(
        &tx,
        &auth.user_id,
        "clear_business_data",
        "database",
        "business_data",
        &format!("清空范围：{labels}"),
    )?;
    tx.commit()?;
    if scope.repairs {
        // 附件走文件系统存储，不属于数据库事务；清空维修数据提交成功后再清理受管目录。
        // 仅删除本次被清空的工单自己的目录，其他数据库/工单的附件不受影响。
        let repair_root = db_base_dir(pool)?.join("attachments").join("repair");
        for order_id in &repair_ids_to_clean {
            if order_id.is_empty()
                || order_id.contains('/')
                || order_id.contains('\\')
                || order_id.contains("..")
            {
                continue;
            }
            let dir = repair_root.join(order_id);
            if dir.exists() {
                let _ = std::fs::remove_dir_all(&dir);
            }
        }
    }
    Ok(backup)
}

/// 向空业务库载入一套完整、可操作的演示数据；已有业务数据时必须先清空。
pub fn load_demo_data(pool: &SqlitePool, auth: &AuthContext) -> Result<()> {
    ensure(auth.role == Role::Admin, "仅管理员可载入测试数据")?;
    {
        let mut conn = pool.get()?;
        let tx = conn.transaction()?;
        ensure(
            !business_data_exists(&tx)?,
            "数据库中已有业务数据，请先在设置中清空全部业务数据后再载入测试数据"
        )?;
    }
    let dicts = list_dictionaries(pool)?;
    let store_main = dicts
        .stores
        .iter()
        .find(|(_, name)| name == "总店")
        .or_else(|| dicts.stores.first())
        .map(|(id, _)| id.clone())
        .ok_or_else(|| AppError::msg("缺少门店基础数据"))?;
    let cash_id = dicts
        .payment_methods
        .iter()
        .find(|(_, name)| name == "现金")
        .or_else(|| dicts.payment_methods.first())
        .map(|(id, _)| id.clone())
        .ok_or_else(|| AppError::msg("缺少付款方式基础数据"))?;
    let customer_category = dicts
        .customer_categories
        .first()
        .map(|(_, name)| name.clone())
        .unwrap_or_else(|| "个人客户".into());
    let customer_level = dicts
        .customer_levels
        .iter()
        .find(|(_, name)| name == "普通客户")
        .or_else(|| dicts.customer_levels.first())
        .map(|(_, name)| name.clone())
        .unwrap_or_else(|| "普通客户".into());
    let supplier_category = dicts
        .supplier_categories
        .first()
        .map(|(_, name)| name.clone())
        .unwrap_or_else(|| "配件批发商".into());
    let other_expense_id = dicts
        .income_expense_items
        .iter()
        .find(|(_, name, kind)| name == "其他支出" && kind == "expense")
        .map(|(id, _, _)| id.clone())
        .ok_or_else(|| AppError::msg("缺少「其他支出」收支项目"))?;
    let other_income_id = dicts
        .income_expense_items
        .iter()
        .find(|(_, name, kind)| name == "其他收入" && kind == "income")
        .map(|(id, _, _)| id.clone())
        .ok_or_else(|| AppError::msg("缺少「其他收入」收支项目"))?;

    // 1. 客户
    let c_zhang = save_customer(
        pool,
        auth,
        &CustomerDraft {
            name: "张伟".into(),
            phone: "13800138001".into(),
            note: "演示数据：个人客户".into(),
            category: customer_category.clone(),
            level: customer_level.clone(),
            contact_person: "张伟".into(),
            email: String::new(),
            address: "深圳市南山区科技园".into(),
        },
    )?;
    let c_li = save_customer(
        pool,
        auth,
        &CustomerDraft {
            name: "李娜".into(),
            phone: "13900139002".into(),
            note: "演示数据：个人客户".into(),
            category: customer_category.clone(),
            level: customer_level.clone(),
            contact_person: "李娜".into(),
            email: String::new(),
            address: "深圳市福田区华强北".into(),
        },
    )?;
    let c_company = save_customer(
        pool,
        auth,
        &CustomerDraft {
            name: "深圳星辰科技有限公司".into(),
            phone: "13700137003".into(),
            note: "演示数据：企业客户".into(),
            category: "企业客户".into(),
            level: customer_level.clone(),
            contact_person: "王经理".into(),
            email: "wang@example.com".into(),
            address: "深圳市宝安区新安街道".into(),
        },
    )?;

    // 2. 供应商
    save_supplier(
        pool,
        auth,
        &SupplierDraft {
            name: "华强北数码配件批发".into(),
            phone: "13612345678".into(),
            contact_person: "陈经理".into(),
            category: supplier_category.clone(),
            address: "深圳市福田区华强北路".into(),
            note: "演示数据：屏幕、电池".into(),
        },
        None,
    )?;
    save_supplier(
        pool,
        auth,
        &SupplierDraft {
            name: "精工配件厂".into(),
            phone: "13712345678".into(),
            contact_person: "刘厂长".into(),
            category: "配件厂商".into(),
            address: "东莞市长安镇工业区".into(),
            note: "演示数据：原装配件".into(),
        },
        None,
    )?;

    // 3. 机型与配件档案
    let models = list_models(pool)?;
    let find_model = |brand: &str, name: &str| -> Result<Model> {
        models
            .iter()
            .find(|m| {
                m.brand.eq_ignore_ascii_case(brand) && m.name.eq_ignore_ascii_case(name)
            })
            .cloned()
            .ok_or_else(|| AppError::msg(format!("缺少机型 {brand} {name}")))
    };
    let m_iphone14 = find_model("Apple", "iPhone 14")?;
    let m_iphone15 = find_model("Apple", "iPhone 15")?;
    let m_mate60 = find_model("Huawei", "Mate 60")?;
    let compat_14 = format!("{} {}", m_iphone14.brand, m_iphone14.name);
    let compat_15 = format!("{} {}", m_iphone15.brand, m_iphone15.name);
    let compat_mate = format!("{} {}", m_mate60.brand, m_mate60.name);

    let parts_draft = vec![
        PartDraft {
            sku: String::new(),
            barcode: String::new(),
            name: "iPhone 14 屏幕总成".into(),
            category: "屏幕总成".into(),
            brand: "Apple".into(),
            sale_price: 68000,
            min_qty: 2,
            compat_models: vec![compat_14.clone(), compat_15.clone()],
            cost_price: 42000,
            specification: "国产".into(),
            initial_stock: 5,
            expiry_date: 90,
            remarks: "演示数据：屏幕总成".into(),
        },
        PartDraft {
            sku: String::new(),
            barcode: String::new(),
            name: "iPhone 14 电池".into(),
            category: "电池".into(),
            brand: "Apple".into(),
            sale_price: 18000,
            min_qty: 10,
            compat_models: vec![compat_14.clone()],
            cost_price: 8000,
            specification: "国产".into(),
            initial_stock: 8,
            expiry_date: 180,
            remarks: "演示数据：电池（用于低库存预警）".into(),
        },
        PartDraft {
            sku: String::new(),
            barcode: String::new(),
            name: "华为 Mate 60 屏幕总成".into(),
            category: "屏幕总成".into(),
            brand: "Huawei".into(),
            sale_price: 98000,
            min_qty: 2,
            compat_models: vec![compat_mate.clone()],
            cost_price: 62000,
            specification: "原装".into(),
            initial_stock: 3,
            expiry_date: 90,
            remarks: "演示数据：原装屏幕".into(),
        },
        PartDraft {
            sku: String::new(),
            barcode: String::new(),
            name: "Type-C 充电口排线".into(),
            category: "排线".into(),
            brand: "其他".into(),
            sale_price: 8000,
            min_qty: 5,
            compat_models: vec![compat_14.clone(), compat_mate.clone()],
            cost_price: 2500,
            specification: "通用".into(),
            initial_stock: 10,
            expiry_date: 180,
            remarks: "演示数据：通用排线".into(),
        },
    ];
    for draft in &parts_draft {
        save_part(pool, auth, draft, None)?;
    }
    let parts = list_parts(pool, "")?;
    let part_id = |name: &str| -> String {
        parts
            .iter()
            .find(|p| p.name == name)
            .map(|p| p.id.clone())
            .unwrap_or_default()
    };
    let p_screen = part_id("iPhone 14 屏幕总成");
    let p_battery = part_id("iPhone 14 电池");
    let p_mate_screen = part_id("华为 Mate 60 屏幕总成");
    let p_cable = part_id("Type-C 充电口排线");

    // 4. 采购并入库：iPhone 14 屏幕总成 ×3，追加到期初库存
    let po = create_purchase(
        pool,
        auth,
        "华强北数码配件批发",
        &[ReceiveLine {
            part_id: p_screen.clone(),
            qty: 3,
            unit_cost: 42000,
        }],
    )?;
    receive_purchase(
        pool,
        auth,
        &po,
        &[ReceiveLine {
            part_id: p_screen.clone(),
            qty: 3,
            unit_cost: 42000,
        }],
    )?;

    // 5A. 维修工单：已完成、已收款、已取机并生成质保
    let r1 = create_repair(
        pool,
        auth,
        &RepairDraft {
            customer_name: "张伟".into(),
            phone: "13800138001".into(),
            model_id: m_iphone14.id.clone(),
            imei: "DEMO-IMEI-0001".into(),
            fault_desc: "屏幕摔碎，触控失灵".into(),
        },
    )?;
    start_inspect(pool, auth, &r1)?;
    set_quote(
        pool,
        auth,
        &r1,
        &[
            QuoteItem {
                part_id: None,
                name: "人工维修费".into(),
                qty: 1,
                unit_price: 12000,
                is_labor: true,
            },
            QuoteItem {
                part_id: Some(p_screen.clone()),
                name: "iPhone 14 屏幕总成".into(),
                qty: 1,
                unit_price: 68000,
                is_labor: false,
            },
        ],
    )?;
    confirm_quote(pool, auth, &r1)?;
    consume_parts(
        pool,
        auth,
        &r1,
        &[ConsumeItem {
            part_id: p_screen.clone(),
            name: "iPhone 14 屏幕总成".into(),
            qty: 1,
            charge_type: ChargeType::Normal,
        }],
    )?;
    finish_repair(pool, auth, &r1, 80000)?;
    pay_repair(pool, auth, &r1, 80000, PaymentMethod::Wechat)?;
    let demo_inspection: Vec<InspectionItemInput> = INSPECTION_ITEMS
        .iter()
        .map(|(key, _)| InspectionItemInput {
            key: (*key).to_string(),
            result: InspectionResult::Pass,
            note: String::new(),
        })
        .collect();
    save_repair_inspection(pool, auth, &r1, &demo_inspection, "演示数据验机通过")?;
    pickup_repair(pool, auth, &r1)?;

    // 5B. 维修工单：待取机（已收定金 ¥100，待收余额 ¥180）
    let r2 = create_repair(
        pool,
        auth,
        &RepairDraft {
            customer_name: "李娜".into(),
            phone: "13900139002".into(),
            model_id: m_iphone15.id.clone(),
            imei: "DEMO-IMEI-0002".into(),
            fault_desc: "电池续航短，掉电快".into(),
        },
    )?;
    start_inspect(pool, auth, &r2)?;
    set_quote(
        pool,
        auth,
        &r2,
        &[
            QuoteItem {
                part_id: None,
                name: "人工维修费".into(),
                qty: 1,
                unit_price: 10000,
                is_labor: true,
            },
            QuoteItem {
                part_id: Some(p_battery.clone()),
                name: "iPhone 14 电池".into(),
                qty: 1,
                unit_price: 18000,
                is_labor: false,
            },
        ],
    )?;
    confirm_quote(pool, auth, &r2)?;
    add_deposit(pool, auth, &r2, 10000, PaymentMethod::Wechat)?;
    consume_parts(
        pool,
        auth,
        &r2,
        &[ConsumeItem {
            part_id: p_battery.clone(),
            name: "iPhone 14 电池".into(),
            qty: 1,
            charge_type: ChargeType::Normal,
        }],
    )?;
    finish_repair(pool, auth, &r2, 28000)?;

    // 5C. 维修工单：维修中（已确认报价，尚未领料完工）
    let r3 = create_repair(
        pool,
        auth,
        &RepairDraft {
            customer_name: "深圳星辰科技有限公司".into(),
            phone: "13700137003".into(),
            model_id: m_mate60.id.clone(),
            imei: "DEMO-IMEI-0003".into(),
            fault_desc: "进水后无法开机".into(),
        },
    )?;
    start_inspect(pool, auth, &r3)?;
    set_quote(
        pool,
        auth,
        &r3,
        &[
            QuoteItem {
                part_id: None,
                name: "人工维修费".into(),
                qty: 1,
                unit_price: 20000,
                is_labor: true,
            },
            QuoteItem {
                part_id: Some(p_mate_screen.clone()),
                name: "华为 Mate 60 屏幕总成".into(),
                qty: 1,
                unit_price: 98000,
                is_labor: false,
            },
        ],
    )?;
    confirm_quote(pool, auth, &r3)?;

    // 6. 销售单：李娜购买 iPhone 14 电池 ×1，微信全额收款
    create_sale(
        pool,
        auth,
        &[SaleItem {
            part_id: p_battery.clone(),
            name: "iPhone 14 电池".into(),
            qty: 1,
            unit_price: 18000,
        }],
        PaymentMethod::Wechat,
        18000,
        0,
        Some(&c_li),
    )?;

    // 7. 回收单：回收 Type-C 充电口排线 ×2，现金支付并自动登记回收支出
    create_recycle_order(
        pool,
        auth,
        "李娜",
        "13900139002",
        "DEMO-RC-0001",
        &p_cable,
        2,
        3000,
        &cash_id,
        &store_main,
        "演示数据：回收旧配件",
    )?;

    // 8. 手工收支流水
    create_income_expense(
        pool,
        auth,
        "expense",
        &other_expense_id,
        12000,
        &cash_id,
        &store_main,
        "演示数据：门店日常耗材",
    )?;
    create_income_expense(
        pool,
        auth,
        "income",
        &other_income_id,
        20000,
        &cash_id,
        &store_main,
        "演示数据：旧机残值收入",
    )?;

    // 保留客户与工单的引用，确保测试数据生成完整。
    let _ = (&c_zhang, &c_company, &r1, &r2, &r3, &r3);
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    repo::audit(
        &tx,
        &auth.user_id,
        "load_demo_data",
        "database",
        "demo_data",
        "载入测试数据：客户 3、供应商 2、配件 4、采购 1、维修 3、销售 1、回收 1、收支 2",
    )?;
    tx.commit()?;
    Ok(())
}
