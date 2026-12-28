use crate::db::now_str;
use crate::domain::{new_id, Cents, Cost4, MoveType, RepairStatus};
use crate::error::{ensure, AppError, Result};
use rusqlite::{params, OptionalExtension, Transaction};

pub fn next_no(tx: &Transaction, name: &str) -> Result<String> {
    let (prefix, current, width): (String, i64, i64) = tx.query_row(
        "SELECT prefix, current, width FROM sequences WHERE name=?1",
        [name],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let next = current + 1;
    tx.execute(
        "UPDATE sequences SET current=?2 WHERE name=?1",
        params![name, next],
    )?;
    Ok(format!(
        "{}{:0width$}",
        prefix,
        next,
        width = width as usize
    ))
}

pub fn load_inventory(tx: &Transaction, part_id: &str) -> Result<(i64, Cost4, Cents)> {
    tx.query_row(
        "SELECT qty, avg_cost, total_amount FROM inventory WHERE part_id=?1",
        [part_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .optional()?
    .ok_or_else(|| AppError::msg(format!("库存记录不存在: {part_id}")))
}

#[allow(clippy::too_many_arguments)]
fn insert_move(
    tx: &Transaction,
    part_id: &str,
    mt: MoveType,
    qty: i64,
    unit_cost: Cost4,
    amount: Cents,
    ref_type: &str,
    ref_id: &str,
    note: &str,
    operator: &str,
) -> Result<String> {
    let id = new_id();
    tx.execute(
        "INSERT INTO stock_moves(id, part_id, move_type, qty, unit_cost, amount, ref_type, ref_id, reversal_of, note, operator, created_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,NULL,?9,?10,?11)",
        params![id, part_id, mt.as_str(), qty, unit_cost, amount, ref_type, ref_id, note, operator, now_str()],
    )?;
    Ok(id)
}

/// 入库：unit_cost4 为万分之一元；返回 stock_moves.id
#[allow(clippy::too_many_arguments)]
pub fn apply_in(
    tx: &Transaction,
    part_id: &str,
    qty: i64,
    unit_cost4: Cost4,
    mt: MoveType,
    ref_type: &str,
    ref_id: &str,
    note: &str,
    operator: &str,
) -> Result<String> {
    ensure(qty > 0, "入库数量必须大于 0")?;
    let (old_qty, _, old_amount) = load_inventory(tx, part_id)?;
    let in_amount = (qty * unit_cost4 + 50) / 100;
    let new_amount = old_amount + in_amount;
    let new_qty = old_qty + qty;
    let new_avg = if new_qty > 0 {
        (new_amount * 100 + new_qty / 2) / new_qty
    } else {
        0
    };
    tx.execute(
        "UPDATE inventory SET qty=?2, avg_cost=?3, total_amount=?4, updated_at=?5,
         stock_status=CASE WHEN ?2 <= COALESCE((SELECT min_qty FROM parts WHERE id=?1),0) THEN 'alert' ELSE 'normal' END
         WHERE part_id=?1",
        params![part_id, new_qty, new_avg, new_amount, now_str()],
    )?;
    insert_move(
        tx, part_id, mt, qty, unit_cost4, in_amount, ref_type, ref_id, note, operator,
    )
}

/// 出库：返回 (成本分, stock_moves.id)
#[allow(clippy::too_many_arguments)]
pub fn apply_out(
    tx: &Transaction,
    part_id: &str,
    qty: i64,
    mt: MoveType,
    ref_type: &str,
    ref_id: &str,
    note: &str,
    operator: &str,
) -> Result<(Cents, String)> {
    ensure(qty > 0, "出库数量必须大于 0")?;
    let (old_qty, avg4, old_amount) = load_inventory(tx, part_id)?;
    ensure(old_qty >= qty, "库存不足")?;
    let cost = if qty == old_qty {
        old_amount
    } else {
        (avg4 * qty + 50) / 100
    };
    let new_amount = old_amount - cost;
    ensure(new_amount >= 0, "库存金额异常")?;
    tx.execute(
        "UPDATE inventory SET qty=?2, total_amount=?3, updated_at=?4,
         stock_status=CASE WHEN ?2 <= COALESCE((SELECT min_qty FROM parts WHERE id=?1),0) THEN 'alert' ELSE 'normal' END
         WHERE part_id=?1",
        params![part_id, old_qty - qty, new_amount, now_str()],
    )?;
    let move_id = insert_move(
        tx, part_id, mt, -qty, avg4, -cost, ref_type, ref_id, note, operator,
    )?;
    Ok((cost, move_id))
}

/// 冲销：新增 REVERSE 反向流水并恢复库存（原流水不可变）
/// 按指定单位成本出库（采购退货按原进价），返回 stock_moves.id
#[allow(clippy::too_many_arguments)]
pub fn apply_out_at_cost(
    tx: &Transaction,
    part_id: &str,
    qty: i64,
    unit_cost_cents: Cents,
    mt: MoveType,
    ref_type: &str,
    ref_id: &str,
    note: &str,
    operator: &str,
) -> Result<String> {
    ensure(qty > 0, "退货数量必须大于 0")?;
    let (old_qty, avg4, old_amount) = load_inventory(tx, part_id)?;
    ensure(old_qty >= qty, "库存不足")?;
    let cost = qty * unit_cost_cents;
    let new_amount = old_amount - cost;
    ensure(new_amount >= 0, "库存金额不足，无法按原进价退货")?;
    tx.execute(
        "UPDATE inventory SET qty=?2, total_amount=?3, updated_at=?4,
         stock_status=CASE WHEN ?2 <= COALESCE((SELECT min_qty FROM parts WHERE id=?1),0) THEN 'alert' ELSE 'normal' END
         WHERE part_id=?1",
        params![part_id, old_qty - qty, new_amount, now_str()],
    )?;
    insert_move(
        tx, part_id, mt, -qty, avg4, -cost, ref_type, ref_id, note, operator,
    )
}

pub fn reverse_move(tx: &Transaction, move_id: &str, operator: &str) -> Result<()> {
    let (part_id, qty, unit_cost, amount, ref_type, ref_id, move_type): (String, i64, Cost4, Cents, String, String, String) = tx.query_row(
        "SELECT part_id, qty, unit_cost, amount, COALESCE(ref_type,''), COALESCE(ref_id,''), move_type FROM stock_moves WHERE id=?1",
        [move_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
    )?;
    ensure(move_type != "REVERSE", "冲销流水不可再次冲销")?;
    let reversed: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM stock_moves WHERE reversal_of=?1)",
        [move_id],
        |r| r.get(0),
    )?;
    ensure(!reversed, "该流水已冲销")?;
    let (old_qty, _avg4, old_amount) = load_inventory(tx, &part_id)?;
    let new_qty = old_qty - qty;
    let new_amount = old_amount - amount;
    ensure(new_qty >= 0, "冲销后库存数量不能为负")?;
    ensure(new_amount >= 0, "冲销后库存金额不能为负")?;
    let new_avg = if new_qty > 0 {
        (new_amount * 100 + new_qty / 2) / new_qty
    } else {
        0
    };
    let id = new_id();
    tx.execute(
        "INSERT INTO stock_moves(id, part_id, move_type, qty, unit_cost, amount, ref_type, ref_id, reversal_of, note, operator, created_at)
         VALUES(?1,?2,'REVERSE',?3,?4,?5,?6,?7,?8,'冲销',?9,?10)",
        params![id, part_id, -qty, unit_cost, -amount, ref_type, ref_id, move_id, operator, now_str()],
    )?;
    tx.execute(
        "UPDATE inventory SET qty=?2, avg_cost=?3, total_amount=?4, updated_at=?5,
         stock_status=CASE WHEN ?2 <= COALESCE((SELECT min_qty FROM parts WHERE id=?1),0) THEN 'alert' ELSE 'normal' END
         WHERE part_id=?1",
        params![part_id, new_qty, new_avg, new_amount, now_str()],
    )?;
    Ok(())
}

pub fn audit(
    tx: &Transaction,
    user_id: &str,
    action: &str,
    entity: &str,
    entity_id: &str,
    detail: &str,
) -> Result<()> {
    tx.execute(
        "INSERT INTO audit_logs(id,user_id,action,entity,entity_id,detail,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7)",
        params![new_id(), user_id, action, entity, entity_id, detail, now_str()],
    )?;
    Ok(())
}

pub fn repair_event(
    tx: &Transaction,
    order_id: &str,
    kind: &str,
    action: &str,
    content: &str,
    operator: &str,
) -> Result<()> {
    tx.execute(
        "INSERT INTO repair_events(id,order_id,kind,action,content,operator,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7)",
        params![new_id(), order_id, kind, action, content, operator, now_str()],
    )?;
    Ok(())
}

pub fn load_status(tx: &Transaction, order_id: &str) -> Result<RepairStatus> {
    let s: String = tx.query_row(
        "SELECT status FROM repair_orders WHERE id=?1",
        [order_id],
        |r| r.get(0),
    )?;
    Ok(RepairStatus::parse(&s))
}

pub fn technician_of(tx: &Transaction, order_id: &str) -> Result<Option<String>> {
    tx.query_row(
        "SELECT technician FROM repair_orders WHERE id=?1",
        [order_id],
        |r| r.get(0),
    )
    .optional()
    .map(|v| v.flatten())
    .map_err(Into::into)
}

pub fn set_status(
    tx: &Transaction,
    order_id: &str,
    to: RepairStatus,
    operator: &str,
    note: &str,
    check_transition: bool,
) -> Result<()> {
    let from = load_status(tx, order_id)?;
    if check_transition {
        ensure(from.can_transition_to(to), "当前工单状态不允许该操作")?;
    }
    tx.execute(
        "UPDATE repair_orders SET status=?2, updated_at=?3 WHERE id=?1",
        params![order_id, to.as_str(), now_str()],
    )?;
    tx.execute(
        "INSERT INTO repair_logs(id,order_id,from_status,to_status,operator,note,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7)",
        params![new_id(), order_id, from.as_str(), to.as_str(), operator, note, now_str()],
    )?;
    tx.execute(
        "INSERT INTO audit_logs(id,user_id,action,entity,entity_id,detail,created_at) VALUES(?1,?2,'repair_status','repair_orders',?3,?4,?5)",
        params![new_id(), operator, order_id, format!("{} → {} {}", from.as_str(), to.as_str(), note), now_str()],
    )?;
    Ok(())
}

pub fn part_name(tx: &Transaction, part_id: &str) -> Result<String> {
    tx.query_row("SELECT name FROM parts WHERE id=?1", [part_id], |r| {
        r.get(0)
    })
    .map_err(Into::into)
}

pub fn customer_name(tx: &Transaction, customer_id: &str) -> Result<String> {
    tx.query_row(
        "SELECT name FROM customers WHERE id=?1",
        [customer_id],
        |r| r.get(0),
    )
    .map_err(Into::into)
}
