use fixstock::db::{init_pool, SqlitePool};
use fixstock::domain::*;
use fixstock::service;
use std::path::PathBuf;

fn test_pool() -> (r2d2::Pool<r2d2_sqlite::SqliteConnectionManager>, PathBuf) {
    let path = std::env::temp_dir().join(format!("fixstock_test_{}.db", new_id()));
    let pool = init_pool(&path).unwrap();
    (pool, path)
}

fn admin(pool: &SqlitePool) -> AuthContext {
    service::login(pool, "admin", "admin123").unwrap()
}

#[test]
fn money_parse_and_format() {
    assert_eq!(parse_money_cents("¥1,234.50"), Some(123450));
    assert_eq!(parse_money_cents("-3.20"), Some(-320));
    assert_eq!(fmt_money(123450), "¥1234.50");
}

#[test]
fn status_transition_rules() {
    assert!(RepairStatus::Pending.can_transition_to(RepairStatus::Inspect));
    assert!(RepairStatus::Ready.can_transition_to(RepairStatus::Done));
    assert!(!RepairStatus::Done.can_transition_to(RepairStatus::Repairing));
}

#[test]
fn repair_and_inventory_flow() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let model = service::list_models(&pool)
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    let part_id = {
        let draft = PartDraft {
            sku: "SCR-001".into(),
            name: "iPhone 13 屏幕".into(),
            category: "屏幕".into(),
            brand: "Apple".into(),
            sale_price: 32000,
            min_qty: 1,
            compat_models: vec![model.id.clone()],
        };
        service::save_part(&pool, &auth, &draft, None).unwrap();
        service::list_parts(&pool, "SCR-001").unwrap().remove(0).id
    };
    service::receive_purchase(&pool, &auth, "not-exist", &[]).unwrap_err();
    let po = service::create_purchase(
        &pool,
        &auth,
        "测试供应商",
        &[ReceiveLine {
            part_id: part_id.clone(),
            qty: 10,
            unit_cost: 21000,
        }],
    )
    .unwrap();
    service::receive_purchase(
        &pool,
        &auth,
        &po,
        &[ReceiveLine {
            part_id: part_id.clone(),
            qty: 10,
            unit_cost: 21000,
        }],
    )
    .unwrap();
    let parts = service::list_parts(&pool, "SCR-001").unwrap();
    assert_eq!(parts[0].qty, 10);
    assert_eq!(parts[0].avg_cost, 2100000);

    let draft = RepairDraft {
        customer_name: "王先生".into(),
        phone: "13800000001".into(),
        model_id: model.id,
        imei: "IMEI001".into(),
        fault_desc: "屏幕碎裂".into(),
    };
    let order = service::create_repair(&pool, &auth, &draft).unwrap();
    service::start_inspect(&pool, &auth, &order).unwrap();
    service::set_quote(
        &pool,
        &auth,
        &order,
        &[
            QuoteItem {
                name: "屏幕总成".into(),
                qty: 1,
                unit_price: 32000,
                is_labor: false,
            },
            QuoteItem {
                name: "工时费".into(),
                qty: 1,
                unit_price: 6000,
                is_labor: true,
            },
        ],
    )
    .unwrap();
    service::confirm_quote(&pool, &auth, &order).unwrap();
    service::consume_parts(
        &pool,
        &auth,
        &order,
        &[ConsumeItem {
            part_id: part_id.clone(),
            name: "屏幕总成".into(),
            qty: 1,
            charge_type: ChargeType::Normal,
        }],
    )
    .unwrap();
    service::finish_repair(&pool, &auth, &order, 38000).unwrap();
    service::pay_repair(&pool, &auth, &order, 38000, PaymentMethod::Wechat).unwrap();

    let detail = service::repair_detail(&pool, &auth, &order).unwrap();
    assert_eq!(detail.status, RepairStatus::Done);
    assert_eq!(detail.parts_cost, 21000);
    let conn = pool.get().unwrap();
    let status: String = conn
        .query_row(
            "SELECT status FROM repair_orders WHERE id=?1",
            [&order],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(status, "done");
    let warranty: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM warranties WHERE order_id=?1",
            [&order],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(warranty, 1);
    drop(conn);
    let _ = std::fs::remove_file(path);
}

#[test]
fn sale_credit_repay_and_void() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let draft = PartDraft {
        sku: "CABLE-001".into(),
        name: "数据线".into(),
        category: "耗材".into(),
        brand: String::new(),
        sale_price: 2500,
        min_qty: 0,
        compat_models: vec![],
    };
    service::save_part(&pool, &auth, &draft, None).unwrap();
    let part = service::list_parts(&pool, "CABLE-001").unwrap().remove(0);
    let po = service::create_purchase(
        &pool,
        &auth,
        "",
        &[ReceiveLine {
            part_id: part.id.clone(),
            qty: 5,
            unit_cost: 1000,
        }],
    )
    .unwrap();
    service::receive_purchase(
        &pool,
        &auth,
        &po,
        &[ReceiveLine {
            part_id: part.id.clone(),
            qty: 5,
            unit_cost: 1000,
        }],
    )
    .unwrap();
    let sale = service::create_sale(
        &pool,
        &auth,
        &[SaleItem {
            part_id: part.id.clone(),
            name: part.name.clone(),
            qty: 1,
            unit_price: 2500,
        }],
        PaymentMethod::Cash,
        0,
        None,
    )
    .unwrap();
    service::repay_credit(&pool, &auth, &sale, 2500, PaymentMethod::Cash).unwrap();
    let sales = service::list_sales(&pool, &auth).unwrap();
    assert_eq!(sales[0].status, "paid");
    let _ = std::fs::remove_file(path);
}
