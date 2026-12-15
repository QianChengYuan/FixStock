use crate::db::{now_str, verify_password, SqlitePool};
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
    tx.execute(
        "INSERT INTO payments(id,ref_type,ref_id,kind,method,amount,operator,note,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![new_id(), ref_type, ref_id, kind, method.as_str(), amount, operator, note, now_str()],
    )?;
    Ok(())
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
                COALESCE((SELECT group_concat(m.brand||' '||m.name,' / ') FROM part_compat pc JOIN models m ON m.id=pc.model_id WHERE pc.part_id=p.id),'')
         FROM parts p LEFT JOIN inventory i ON i.part_id=p.id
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
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

pub fn save_part(
    pool: &SqlitePool,
    auth: &AuthContext,
    draft: &PartDraft,
    part_id: Option<&str>,
) -> Result<()> {
    auth.require(Permission::Inventory)?;
    ensure(
        !draft.sku.trim().is_empty() && !draft.name.trim().is_empty(),
        "SKU 与名称必填",
    )?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let id = part_id.map(|s| s.to_string()).unwrap_or_else(new_id);
    let created = now_str();
    if part_id.is_some() {
        tx.execute(
            "UPDATE parts SET sku=?2,name=?3,category=?4,brand=?5,sale_price=?6,min_qty=?7 WHERE id=?1",
            params![id, draft.sku.trim(), draft.name.trim(), draft.category, draft.brand, draft.sale_price, draft.min_qty],
        )?;
    } else {
        tx.execute(
            "INSERT INTO parts(id,sku,name,category,brand,unit,sale_price,min_qty,active,created_at) VALUES(?1,?2,?3,?4,?5,'个',?6,?7,1,?8)",
            params![id, draft.sku.trim(), draft.name.trim(), draft.category, draft.brand, draft.sale_price, draft.min_qty, created],
        )?;
        tx.execute(
            "INSERT INTO inventory(part_id,qty,avg_cost,total_amount,updated_at) VALUES(?1,0,0,0,?2)",
            params![id, created],
        )?;
    }
    tx.execute("DELETE FROM part_compat WHERE part_id=?1", [&id])?;
    for model_id in &draft.compat_models {
        tx.execute(
            "INSERT OR IGNORE INTO part_compat(part_id,model_id) VALUES(?1,?2)",
            params![id, model_id],
        )?;
    }
    repo::audit(&tx, &auth.user_id, "save_part", "parts", &id, &draft.name)?;
    tx.commit()?;
    Ok(())
}

pub fn list_customers(pool: &SqlitePool, keyword: &str) -> Result<Vec<CustomerRow>> {
    let conn = pool.get()?;
    let kw = format!("%{}%", keyword.trim());
    let mut stmt = conn.prepare(
        "SELECT id,name,phone,COALESCE(note,'') FROM customers WHERE ?1='' OR name LIKE ?1 OR phone LIKE ?1 ORDER BY created_at DESC LIMIT 500",
    )?;
    let rows = stmt.query_map([&kw], |r| {
        Ok(CustomerRow {
            id: r.get(0)?,
            name: r.get(1)?,
            phone: r.get(2)?,
            note: r.get(3)?,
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
    tx.execute(
        "INSERT INTO customers(id,name,phone,note,created_at) VALUES(?1,?2,?3,'',?4)",
        params![id, name, phone, now_str()],
    )?;
    Ok(id)
}

pub fn create_customer(
    pool: &SqlitePool,
    auth: &AuthContext,
    name: &str,
    phone: &str,
) -> Result<String> {
    auth.require(Permission::RepairCreate)?;
    ensure(
        !name.trim().is_empty() && !phone.trim().is_empty(),
        "姓名与手机号必填",
    )?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let id = find_or_create_customer(&tx, name.trim(), phone.trim())?;
    tx.commit()?;
    Ok(id)
}

pub fn create_repair(pool: &SqlitePool, auth: &AuthContext, draft: &RepairDraft) -> Result<String> {
    auth.require(Permission::RepairCreate)?;
    ensure(
        !draft.customer_name.trim().is_empty() && !draft.fault_desc.trim().is_empty(),
        "客户与故障描述必填",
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
    let device_id = if draft.imei.trim().is_empty() {
        None
    } else {
        let existing: Option<String> = tx
            .query_row(
                "SELECT id FROM devices WHERE imei=?1",
                [draft.imei.trim()],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = existing {
            Some(id)
        } else {
            let id = new_id();
            tx.execute(
                "INSERT INTO devices(id,customer_id,brand,model_id,imei) VALUES(?1,?2,?3,?4,?5)",
                params![id, customer_id, brand, model_id, draft.imei.trim()],
            )?;
            Some(id)
        }
    };
    let id = new_id();
    let no = repo::next_no(&tx, "repair")?;
    tx.execute(
        "INSERT INTO repair_orders(id,order_no,customer_id,device_id,fault_desc,status,technician,created_at,updated_at)
         VALUES(?1,?2,?3,?4,?5,'pending',?6,?7,?7)",
        params![id, no, customer_id, device_id, draft.fault_desc.trim(), auth.user_id, now_str()],
    )?;
    repo::audit(
        &tx,
        &auth.user_id,
        "create_repair",
        "repair_orders",
        &id,
        &draft.fault_desc,
    )?;
    tx.commit()?;
    Ok(id)
}

pub fn start_inspect(pool: &SqlitePool, auth: &AuthContext, order_id: &str) -> Result<()> {
    auth.require(Permission::RepairEdit)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    repo::set_status(
        &tx,
        order_id,
        RepairStatus::Inspect,
        &auth.user_id,
        "开始检测",
        true,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn set_quote(
    pool: &SqlitePool,
    auth: &AuthContext,
    order_id: &str,
    items: &[QuoteItem],
) -> Result<()> {
    auth.require(Permission::Quote)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status = repo::load_status(&tx, order_id)?;
    ensure(
        status == RepairStatus::Inspect || status == RepairStatus::Quoted,
        "仅检测中或待报价可修改报价",
    )?;
    tx.execute(
        "DELETE FROM repair_quote_items WHERE order_id=?1",
        [order_id],
    )?;
    let mut total = 0i64;
    for it in items {
        let amount = it.qty * it.unit_price;
        total += amount;
        tx.execute(
            "INSERT INTO repair_quote_items(id,order_id,item_type,name,qty,unit_price,discount) VALUES(?1,?2,?3,?4,?5,?6,0)",
            params![new_id(), order_id, if it.is_labor { "labor" } else { "part" }, it.name, it.qty, it.unit_price],
        )?;
    }
    let _ = amount_unused();
    tx.execute(
        "UPDATE repair_orders SET quoted_fee=?2, updated_at=?3 WHERE id=?1",
        params![order_id, total, now_str()],
    )?;
    if status == RepairStatus::Inspect {
        repo::set_status(
            &tx,
            order_id,
            RepairStatus::Quoted,
            &auth.user_id,
            "提交报价",
            true,
        )?;
    }
    repo::audit(
        &tx,
        &auth.user_id,
        "set_quote",
        "repair_orders",
        order_id,
        &format!("{} 元", total),
    )?;
    tx.commit()?;
    Ok(())
}

fn amount_unused() -> i64 {
    0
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
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let status = repo::load_status(&tx, order_id)?;
    ensure(
        matches!(status, RepairStatus::Quoted | RepairStatus::Repairing),
        "当前状态不可领料",
    )?;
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
            )?;
            (avg4, cost, Some(move_id))
        };
        tx.execute(
            "INSERT INTO repair_part_usages(id,order_id,part_id,name,qty,unit_cost,cost_amount,charge_type,stock_move_id,note,created_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,'',?10)",
            params![new_id(), order_id, if it.charge_type == ChargeType::SelfSupplied { None::<&str> } else { Some(it.part_id.as_str()) }, it.name, it.qty, unit4, cost, it.charge_type.as_str(), move_id, now_str()],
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
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut total = 0i64;
    for it in items {
        let (part_id, name, qty, returned, unit_cost): (Option<String>, String, i64, i64, Cost4) = tx.query_row(
            "SELECT part_id,name,qty,returned_qty,unit_cost FROM repair_part_usages WHERE id=?1 AND order_id=?2",
            params![it.usage_id, order_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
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
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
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
    let start = chrono::Local::now();
    tx.execute(
        "INSERT INTO warranties(id,order_id,device_id,start_at,end_at,terms) VALUES(?1,?2,?3,?4,?5,'保修 90 天')",
        params![new_id(), order_id, device_id, start.to_rfc3339(), (start + chrono::Duration::days(90)).to_rfc3339()],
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
    auth.require(Permission::Collect)?;
    ensure(amount >= 0, "金额不能为负")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    add_payment(
        &tx,
        "repair",
        order_id,
        "deposit",
        method,
        amount,
        &auth.user_id,
        "定金",
    )?;
    tx.execute(
        "UPDATE repair_orders SET deposit=deposit+?2, updated_at=?3 WHERE id=?1",
        params![order_id, amount, now_str()],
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
    auth.require(Permission::Collect)?;
    ensure(amount >= 0, "金额不能为负")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    add_payment(
        &tx,
        "repair",
        order_id,
        "payment",
        method,
        amount,
        &auth.user_id,
        "尾款",
    )?;
    let (final_fee, paid): (Cents, Cents) = tx.query_row(
        "SELECT final_fee, COALESCE((SELECT SUM(amount) FROM payments WHERE ref_type='repair' AND ref_id=?1 AND kind IN ('deposit','payment')),0)
                - COALESCE((SELECT SUM(amount) FROM payments WHERE ref_type='repair' AND ref_id=?1 AND kind='refund'),0)
         FROM repair_orders WHERE id=?1",
        [order_id], |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let status = repo::load_status(&tx, order_id)?;
    if paid >= final_fee && status == RepairStatus::Ready {
        tx.execute(
            "UPDATE repair_orders SET paid_at=?2, updated_at=?2 WHERE id=?1",
            params![order_id, now_str()],
        )?;
        repo::set_status(
            &tx,
            order_id,
            RepairStatus::Done,
            &auth.user_id,
            "收款完成",
            true,
        )?;
        ensure_warranty(&tx, order_id)?;
    }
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
    let status = {
        let c = pool.get()?;
        let s: String = c.query_row(
            "SELECT status FROM repair_orders WHERE id=?1",
            [order_id],
            |r| r.get(0),
        )?;
        RepairStatus::parse(&s)
    };
    if status == RepairStatus::Done {
        ensure(auth.role == Role::Admin, "已完成工单退款仅管理员可操作")?;
    }
    ensure(amount > 0, "退款金额必须大于 0")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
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
        &format!("{} 分", amount),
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
    let unreturned: i64 = tx.query_row(
        "SELECT COUNT(*) FROM repair_part_usages WHERE order_id=?1 AND qty>returned_qty",
        [order_id],
        |r| r.get(0),
    )?;
    ensure(unreturned == 0, "请先退料后再取消工单")?;
    let (paid, refunded): (Cents, Cents) = tx.query_row(
        "SELECT COALESCE((SELECT SUM(amount) FROM payments WHERE ref_type='repair' AND ref_id=?1 AND kind IN ('deposit','payment')),0),
                COALESCE((SELECT SUM(amount) FROM payments WHERE ref_type='repair' AND ref_id=?1 AND kind='refund'),0)",
        [order_id], |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if paid > refunded {
        add_payment(
            &tx,
            "repair",
            order_id,
            "refund",
            PaymentMethod::Cash,
            paid - refunded,
            &auth.user_id,
            "取消退款",
        )?;
    }
    repo::set_status(
        &tx,
        order_id,
        RepairStatus::Cancelled,
        &auth.user_id,
        reason,
        true,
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
    let sql = "SELECT r.id,r.order_no,COALESCE(c.name,''),COALESCE(m.brand||' '||m.name,''),r.fault_desc,r.status,r.final_fee,COALESCE(u.display_name,''),r.created_at
               FROM repair_orders r LEFT JOIN customers c ON c.id=r.customer_id
               LEFT JOIN devices d ON d.id=r.device_id LEFT JOIN models m ON m.id=d.model_id
               LEFT JOIN users u ON u.id=r.technician
               WHERE (?1='' OR r.order_no LIKE ?1 OR c.phone LIKE ?1 OR c.name LIKE ?1 OR d.imei LIKE ?1)
                 AND (?2='' OR r.status=?2)
                 AND (?3 OR r.technician=?4)
               ORDER BY r.created_at DESC LIMIT 1000";
    let mut stmt = conn.prepare(sql)?;
    let own_only = auth.role == Role::Technician;
    let rows = stmt.query_map(params![&kw, &status_str, own_only, &auth.user_id], |r| {
        Ok(RepairRow {
            id: r.get(0)?,
            order_no: r.get(1)?,
            customer_name: r.get(2)?,
            device: r.get(3)?,
            fault_desc: r.get(4)?,
            status: RepairStatus::parse(&r.get::<_, String>(5)?),
            final_fee: r.get(6)?,
            technician_name: r.get(7)?,
            created_at: r.get(8)?,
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
    let (order_no, customer, device, status, fault, quoted, final_fee, parts_cost, deposit): (String,String,String,String,String,Cents,Cents,Cents,Cents) = conn.query_row(
        "SELECT r.order_no,COALESCE(c.name,''),COALESCE(m.brand||' '||m.name,''),r.status,r.fault_desc,r.quoted_fee,r.final_fee,r.parts_cost,r.deposit
         FROM repair_orders r LEFT JOIN customers c ON c.id=r.customer_id LEFT JOIN devices d ON d.id=r.device_id LEFT JOIN models m ON m.id=d.model_id WHERE r.id=?1",
        [order_id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?,r.get(7)?,r.get(8)?)))?;
    let mut quote = Vec::new();
    {
        let mut s = conn.prepare(
            "SELECT name,qty,unit_price FROM repair_quote_items WHERE order_id=?1 ORDER BY id",
        )?;
        for row in s.query_map([order_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))? {
            quote.push(row?);
        }
    }
    let mut usages = Vec::new();
    {
        let mut s=conn.prepare("SELECT name,qty,cost_amount,charge_type FROM repair_part_usages WHERE order_id=?1 ORDER BY created_at")?;
        for row in s.query_map([order_id], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                ChargeType::parse(&r.get::<_, String>(3)?),
            ))
        })? {
            usages.push(row?);
        }
    }
    let mut logs = Vec::new();
    {
        let mut s=conn.prepare("SELECT COALESCE(from_status,''),to_status,COALESCE(note,'') FROM repair_logs WHERE order_id=?1 ORDER BY created_at")?;
        for row in s.query_map([order_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))? {
            logs.push(row?);
        }
    }
    Ok(RepairDetail {
        id: order_id.to_string(),
        order_no,
        customer,
        device,
        status: RepairStatus::parse(&status),
        fault_desc: fault,
        quoted_fee: quoted,
        final_fee,
        parts_cost,
        deposit,
        quote,
        usages,
        logs,
    })
}

pub fn list_purchases(pool: &SqlitePool, auth: &AuthContext) -> Result<Vec<PurchaseRow>> {
    auth.require(Permission::Purchase)?;
    let conn = pool.get()?;
    let mut s=conn.prepare("SELECT p.id,p.order_no,COALESCE(s.name,''),p.status,p.total,p.created_at FROM purchase_orders p LEFT JOIN suppliers s ON s.id=p.supplier_id ORDER BY p.created_at DESC LIMIT 500")?;
    let rows = s.query_map([], |r| {
        Ok(PurchaseRow {
            id: r.get(0)?,
            order_no: r.get(1)?,
            supplier: r.get(2)?,
            status: r.get(3)?,
            total: r.get(4)?,
            created_at: r.get(5)?,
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
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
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
                "INSERT INTO suppliers(id,name) VALUES(?1,?2)",
                params![id, supplier.trim()],
            )?;
            Some(id)
        }
    };
    let id = new_id();
    let no = repo::next_no(&tx, "purchase")?;
    tx.execute("INSERT INTO purchase_orders(id,order_no,supplier_id,status,created_at) VALUES(?1,?2,?3,'draft',?4)",params![id,no,supplier_id,now_str()])?;
    for l in lines {
        tx.execute("INSERT INTO purchase_items(id,order_id,part_id,qty,received_qty,unit_cost) VALUES(?1,?2,?3,?4,0,?5)",params![new_id(),id,l.part_id,l.qty,l.unit_cost])?;
    }
    tx.commit()?;
    Ok(id)
}

pub fn receive_purchase(
    pool: &SqlitePool,
    auth: &AuthContext,
    po_id: &str,
    lines: &[ReceiveLine],
) -> Result<()> {
    auth.require(Permission::Purchase)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM purchase_orders WHERE id=?1)",
        [po_id],
        |r| r.get(0),
    )?;
    ensure(exists, "采购单不存在")?;
    let mut total_add = 0i64;
    for l in lines {
        let (item_id, ordered, received): (String, i64, i64) = tx.query_row(
            "SELECT id,qty,received_qty FROM purchase_items WHERE order_id=?1 AND part_id=?2",
            params![po_id, l.part_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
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
    tx.execute("UPDATE purchase_orders SET total=total+?2, received_at=?3, status=CASE WHEN (SELECT COUNT(*) FROM purchase_items WHERE order_id=?1 AND received_qty<qty)=0 THEN 'received' ELSE 'partial' END WHERE id=?1",params![po_id,total_add,now_str()])?;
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
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let no = repo::next_no(&tx, "purchase_return")?;
    let ret_id = new_id();
    let mut total = 0i64;
    tx.execute("INSERT INTO purchase_returns(id,return_no,order_id,total,operator,created_at) VALUES(?1,?2,?3,0,?4,?5)",params![ret_id,no,po_id,auth.user_id,now_str()])?;
    for l in lines {
        let (received, returned, unit_cost): (i64,i64,Cents)=tx.query_row("SELECT received_qty,COALESCE((SELECT SUM(qty) FROM purchase_return_items pri JOIN purchase_returns pr ON pr.id=pri.return_id WHERE pr.order_id=?1 AND pri.part_id=?2),0),unit_cost FROM purchase_items WHERE order_id=?1 AND part_id=?2",params![po_id,l.part_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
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
    tx.commit()?;
    Ok(())
}

pub fn create_sale(
    pool: &SqlitePool,
    auth: &AuthContext,
    items: &[SaleItem],
    method: PaymentMethod,
    paid: Cents,
    customer_id: Option<&str>,
) -> Result<String> {
    auth.require(Permission::Collect)?;
    ensure(!items.is_empty(), "购物车为空")?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let id = new_id();
    let no = repo::next_no(&tx, "sale")?;
    let total: Cents = items.iter().map(|it| it.qty * it.unit_price).sum();
    let status = if paid >= total { "paid" } else { "credit" };
    tx.execute("INSERT INTO orders(id,order_no,customer_id,total,paid,status,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![id,no,customer_id,total,paid,status,now_str()])?;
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
        )?;
        let unit_cost: Cost4 = tx.query_row(
            "SELECT unit_cost FROM stock_moves WHERE id=?1",
            [move_id],
            |r| r.get(0),
        )?;
        tx.execute("INSERT INTO order_items(id,order_id,part_id,name,qty,unit_price,unit_cost) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![new_id(),id,it.part_id,it.name,it.qty,it.unit_price,unit_cost])?;
    }
    if paid > 0 {
        add_payment(
            &tx,
            "sale",
            &id,
            "payment",
            method,
            paid,
            &auth.user_id,
            "零售收款",
        )?;
    }
    repo::audit(
        &tx,
        &auth.user_id,
        "create_sale",
        "orders",
        &id,
        &format!("{} 分", total),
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
    auth.require(Permission::Collect)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    add_payment(
        &tx,
        "sale",
        order_id,
        "credit_repay",
        method,
        amount,
        &auth.user_id,
        "赊账还款",
    )?;
    tx.execute("UPDATE orders SET paid=paid+?2, status=CASE WHEN paid+?2>=total THEN 'paid' ELSE status END WHERE id=?1",params![order_id,amount])?;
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
    auth.require(Permission::Collect)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let no = repo::next_no(&tx, "sale_return")?;
    let ret_id = new_id();
    let mut refund = 0i64;
    tx.execute("INSERT INTO sales_returns(id,return_no,order_id,total_refund,operator,created_at) VALUES(?1,?2,?3,0,?4,?5)",params![ret_id,no,order_id,auth.user_id,now_str()])?;
    for (item_id, qty) in lines {
        let (part_id,name,unit_price,unit_cost,ordered,returned): (String,String,Cents,Cost4,i64,i64)=tx.query_row("SELECT oi.part_id,oi.name,oi.unit_price,oi.unit_cost,oi.qty,COALESCE((SELECT SUM(qty) FROM sales_return_items WHERE order_item_id=oi.id),0) FROM order_items oi WHERE oi.id=?1 AND oi.order_id=?2",params![item_id,order_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?)))?;
        ensure(*qty > 0 && returned + *qty <= ordered, "退货数量超限")?;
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
        let _ = name;
    }
    tx.execute(
        "UPDATE sales_returns SET total_refund=?2 WHERE id=?1",
        params![ret_id, refund],
    )?;
    add_payment(
        &tx,
        "sale",
        order_id,
        "refund",
        method,
        refund,
        &auth.user_id,
        "零售退款",
    )?;
    tx.execute("UPDATE orders SET paid=MAX(0,paid-?2), status=CASE WHEN ?2>=total THEN 'returned' ELSE 'partial_return' END WHERE id=?1",params![order_id,refund])?;
    tx.commit()?;
    Ok(())
}

pub fn void_sale(pool: &SqlitePool, auth: &AuthContext, order_id: &str) -> Result<()> {
    auth.require(Permission::Collect)?;
    let mut conn = pool.get()?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (paid, status): (Cents, String) = tx.query_row(
        "SELECT paid,status FROM orders WHERE id=?1",
        [order_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    ensure(paid == 0 && status == "credit", "仅未付款赊账单可作废")?;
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

pub fn dashboard(pool: &SqlitePool, auth: &AuthContext) -> Result<DashboardData> {
    auth.require(Permission::ReportDay)?;
    let conn = pool.get()?;
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let mut d = DashboardData {
        today_revenue: conn.query_row(
            "SELECT COALESCE(SUM(CASE WHEN kind='refund' THEN -amount ELSE amount END),0) FROM payments WHERE substr(created_at,1,10)=?1",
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
        let mut s=conn.prepare("SELECT r.id,r.order_no,COALESCE(c.name,''),COALESCE(m.brand||' '||m.name,''),r.fault_desc,r.status,r.final_fee,COALESCE(u.display_name,''),r.created_at FROM repair_orders r LEFT JOIN customers c ON c.id=r.customer_id LEFT JOIN devices d ON d.id=r.device_id LEFT JOIN models m ON m.id=d.model_id LEFT JOIN users u ON u.id=r.technician ORDER BY r.created_at DESC LIMIT 8")?;
        for row in s.query_map([], |r| {
            Ok(RepairRow {
                id: r.get(0)?,
                order_no: r.get(1)?,
                customer_name: r.get(2)?,
                device: r.get(3)?,
                fault_desc: r.get(4)?,
                status: RepairStatus::parse(&r.get::<_, String>(5)?),
                final_fee: r.get(6)?,
                technician_name: r.get(7)?,
                created_at: r.get(8)?,
            })
        })? {
            d.recent_repairs.push(row?);
        }
    }
    {
        let mut s=conn.prepare("SELECT p.id,p.sku,p.name,p.category,COALESCE(i.qty,0),COALESCE(i.avg_cost,0),p.sale_price,p.min_qty,COALESCE((SELECT group_concat(m.brand||' '||m.name,' / ') FROM part_compat pc JOIN models m ON m.id=pc.model_id WHERE pc.part_id=p.id),'') FROM parts p LEFT JOIN inventory i ON i.part_id=p.id WHERE p.active=1 AND COALESCE(i.qty,0)<=p.min_qty ORDER BY COALESCE(i.qty,0) LIMIT 8")?;
        for row in s.query_map([], |r| {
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
    let mut r = ReportData::default();
    let repair_revenue: Cents = conn.query_row("SELECT COALESCE(SUM(final_fee),0) FROM repair_orders WHERE status='done' AND substr(COALESCE(paid_at,created_at),1,10)=strftime('%Y-%m-%d','now','localtime')",[],|r|r.get(0))?;
    let sale_revenue: Cents = conn.query_row("SELECT COALESCE(SUM(total),0) FROM orders WHERE status<>'void' AND substr(created_at,1,10)=strftime('%Y-%m-%d','now','localtime')",[],|r|r.get(0))?;
    r.revenue = repair_revenue + sale_revenue;
    r.cash_in=conn.query_row("SELECT COALESCE(SUM(CASE WHEN kind='refund' THEN -amount ELSE amount END),0) FROM payments WHERE substr(created_at,1,10)=strftime('%Y-%m-%d','now','localtime')",[],|r|r.get(0))?;
    r.gross_profit = conn.query_row(
        "SELECT COALESCE(SUM(final_fee-parts_cost),0) FROM repair_orders WHERE status='done'",
        [],
        |r| r.get(0),
    )?;
    r.stock_amount = conn.query_row(
        "SELECT COALESCE(SUM(total_amount),0) FROM inventory",
        [],
        |r| r.get(0),
    )?;
    r.repair_count = conn.query_row("SELECT COUNT(*) FROM repair_orders", [], |r| r.get(0))?;
    r.sale_count = conn.query_row(
        "SELECT COUNT(*) FROM orders WHERE status<>'void'",
        [],
        |r| r.get(0),
    )?;
    {
        let mut s=conn.prepare("SELECT COALESCE(u.display_name,'未分配'),CAST(COALESCE(SUM(CASE WHEN qi.item_type='labor' THEN qi.qty*qi.unit_price ELSE 0 END),0)*COALESCE(u.commission_rate,0)/10000 AS INTEGER) FROM repair_orders r LEFT JOIN users u ON u.id=r.technician LEFT JOIN repair_quote_items qi ON qi.order_id=r.id WHERE r.status='done' GROUP BY r.technician")?;
        for row in s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Cents>(1)?)))? {
            r.commissions.push(row?);
        }
    }
    Ok(r)
}

pub fn backup_now(pool: &SqlitePool) -> Result<String> {
    let dir = crate::db::data_dir().join("backups");
    std::fs::create_dir_all(&dir)?;
    let name = format!(
        "fixstock_{}.db",
        chrono::Local::now().format("%Y%m%d_%H%M%S")
    );
    let path = dir.join(&name);
    let conn = pool.get()?;
    let sql = format!(
        "VACUUM INTO '{}'",
        path.to_string_lossy().replace('\'', "''")
    );
    conn.execute_batch(&sql)?;
    let mut files: Vec<_> = std::fs::read_dir(&dir)?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().map(|x| x == "db").unwrap_or(false))
        .collect();
    files.sort_by_key(|e| e.file_name());
    while files.len() > 7 {
        let old = files.remove(0);
        let _ = std::fs::remove_file(old.path());
    }
    Ok(name)
}
