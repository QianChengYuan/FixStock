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

fn complete_inspection(pool: &SqlitePool, auth: &AuthContext, order_id: &str) {
    let items: Vec<InspectionItemInput> = INSPECTION_ITEMS
        .iter()
        .map(|(key, _)| InspectionItemInput {
            key: (*key).to_string(),
            result: InspectionResult::Pass,
            note: String::new(),
        })
        .collect();
    service::save_repair_inspection(pool, auth, order_id, &items, "").unwrap();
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
            barcode: String::new(),
            name: "iPhone 13 屏幕".into(),
            category: "屏幕".into(),
            brand: "Apple".into(),
            sale_price: 32000,
            min_qty: 1,
            compat_models: vec![model.id.clone()],
            cost_price: 0,
            specification: String::new(),
            initial_stock: 0,
            expiry_date: 90,
            remarks: String::new(),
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
                part_id: Some(part_id.clone()),
                name: "屏幕总成".into(),
                qty: 1,
                unit_price: 32000,
                is_labor: false,
            },
            QuoteItem {
                part_id: None,
                name: "工时费".into(),
                qty: 1,
                unit_price: 6000,
                is_labor: true,
            },
        ],
    )
    .unwrap();
    let row = service::list_repairs(&pool, &auth, "", None)
        .unwrap()
        .into_iter()
        .find(|r| r.id == order)
        .expect("repair should be listed");
    assert_eq!(row.imei, "IMEI001");
    assert_eq!(row.quoted_fee, 38000);
    assert_eq!(row.final_fee, 0);
    assert_eq!(row.display_fee(), 38000);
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
    let row = service::list_repairs(&pool, &auth, "", None)
        .unwrap()
        .into_iter()
        .find(|r| r.id == order)
        .expect("repair should be listed");
    assert_eq!(row.display_fee(), 38000);
    service::pay_repair(&pool, &auth, &order, 38000, PaymentMethod::Wechat).unwrap();
    complete_inspection(&pool, &auth, &order);
    service::pickup_repair(&pool, &auth, &order).unwrap();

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
fn repair_zero_fee_finish_requires_pickup() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let model = service::list_models(&pool)
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    let draft = RepairDraft {
        customer_name: "保修客户".into(),
        phone: "13800000099".into(),
        model_id: model.id,
        imei: "IMEI-FREE-001".into(),
        fault_desc: "保修期检测".into(),
    };
    let order = service::create_repair(&pool, &auth, &draft).unwrap();
    service::start_inspect(&pool, &auth, &order).unwrap();
    service::set_quote(
        &pool,
        &auth,
        &order,
        &[QuoteItem {
            part_id: None,
            name: "保内工时".into(),
            qty: 1,
            unit_price: 0,
            is_labor: true,
        }],
    )
    .unwrap();
    service::confirm_quote(&pool, &auth, &order).unwrap();
    service::finish_repair(&pool, &auth, &order, 0).unwrap();
    let detail = service::repair_detail(&pool, &auth, &order).unwrap();
    assert_eq!(detail.status, RepairStatus::Ready);
    assert_eq!(detail.final_fee, 0);
    assert_eq!(detail.paid, 0);
    complete_inspection(&pool, &auth, &order);
    service::pickup_repair(&pool, &auth, &order).unwrap();
    let detail = service::repair_detail(&pool, &auth, &order).unwrap();
    assert_eq!(detail.status, RepairStatus::Done);
    assert!(detail.warranty_end.is_some());
    let _ = std::fs::remove_file(path);
}

#[test]
fn repair_auto_outbound_and_pickup_flow() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let model = service::list_models(&pool)
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    let part_id = {
        let draft = PartDraft {
            sku: "AUTO-001".into(),
            barcode: String::new(),
            name: "电池总成".into(),
            category: "电池".into(),
            brand: "Apple".into(),
            sale_price: 12000,
            min_qty: 1,
            compat_models: vec![model.id.clone()],
            cost_price: 0,
            specification: String::new(),
            initial_stock: 0,
            expiry_date: 90,
            remarks: String::new(),
        };
        service::save_part(&pool, &auth, &draft, None).unwrap();
        service::list_parts(&pool, "AUTO-001").unwrap().remove(0).id
    };
    let po = service::create_purchase(
        &pool,
        &auth,
        "自动出库供应商",
        &[ReceiveLine {
            part_id: part_id.clone(),
            qty: 5,
            unit_cost: 8000,
        }],
    )
    .unwrap();
    service::receive_purchase(
        &pool,
        &auth,
        &po,
        &[ReceiveLine {
            part_id: part_id.clone(),
            qty: 5,
            unit_cost: 8000,
        }],
    )
    .unwrap();

    let draft = RepairDraft {
        customer_name: "自动出库客户".into(),
        phone: "13800000200".into(),
        model_id: model.id,
        imei: "IMEI-AUTO-001".into(),
        fault_desc: "更换电池".into(),
    };
    let order = service::create_repair(&pool, &auth, &draft).unwrap();
    service::start_inspect(&pool, &auth, &order).unwrap();
    service::set_quote(
        &pool,
        &auth,
        &order,
        &[
            QuoteItem {
                part_id: Some(part_id.clone()),
                name: "电池总成".into(),
                qty: 1,
                unit_price: 12000,
                is_labor: false,
            },
            QuoteItem {
                part_id: None,
                name: "工时费".into(),
                qty: 1,
                unit_price: 1000,
                is_labor: true,
            },
        ],
    )
    .unwrap();
    service::confirm_quote(&pool, &auth, &order).unwrap();
    let before = service::list_parts(&pool, "AUTO-001").unwrap()[0].qty;
    assert_eq!(before, 5);

    service::finish_repair(&pool, &auth, &order, 13000).unwrap();
    let detail = service::repair_detail(&pool, &auth, &order).unwrap();
    assert_eq!(detail.status, RepairStatus::Ready);
    assert_eq!(detail.parts_cost, 8000);
    assert_eq!(detail.usages.len(), 1);
    let after = service::list_parts(&pool, "AUTO-001").unwrap()[0].qty;
    assert_eq!(after, 4);
    assert!(detail.warranty_end.is_none());

    assert!(service::pickup_repair(&pool, &auth, &order).is_err());
    service::pay_repair(&pool, &auth, &order, 13000, PaymentMethod::Cash).unwrap();
    assert_eq!(
        service::repair_detail(&pool, &auth, &order).unwrap().status,
        RepairStatus::Ready
    );
    complete_inspection(&pool, &auth, &order);
    service::pickup_repair(&pool, &auth, &order).unwrap();
    let detail = service::repair_detail(&pool, &auth, &order).unwrap();
    assert_eq!(detail.status, RepairStatus::Done);
    assert!(detail.warranty_end.is_some());
    let _ = std::fs::remove_file(path);
}

#[test]
fn repair_list_includes_unassigned_for_admin() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let model = service::list_models(&pool)
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    let draft = RepairDraft {
        customer_name: "新工单客户".into(),
        phone: "13800000100".into(),
        model_id: model.id,
        imei: "IMEI-NEW-001".into(),
        fault_desc: "新机检测".into(),
    };
    let order = service::create_repair(&pool, &auth, &draft).unwrap();
    let rows = service::list_repairs(&pool, &auth, "", None).unwrap();
    assert!(rows.iter().any(|r| r.id == order));
    let pending = service::list_repairs(&pool, &auth, "", Some(RepairStatus::Pending)).unwrap();
    assert!(pending.iter().any(|r| r.id == order));
    let _ = std::fs::remove_file(path);
}

#[test]
fn sale_credit_repay_and_void() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let draft = PartDraft {
        sku: "CABLE-001".into(),
        barcode: String::new(),
        name: "数据线".into(),
        category: "耗材".into(),
        brand: String::new(),
        sale_price: 2500,
        min_qty: 0,
        compat_models: vec![],
        cost_price: 0,
        specification: String::new(),
        initial_stock: 0,
        expiry_date: 90,
        remarks: String::new(),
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
        0,
        None,
    )
    .unwrap();
    service::repay_credit(&pool, &auth, &sale, 2500, PaymentMethod::Cash).unwrap();
    let sales = service::list_sales(&pool, &auth).unwrap();
    assert_eq!(sales[0].status, "paid");
    let _ = std::fs::remove_file(path);
}

fn add_part(pool: &SqlitePool, auth: &AuthContext, sku: &str, price: Cents) -> String {
    let draft = PartDraft {
        sku: sku.into(),
        barcode: String::new(),
        name: format!("测试配件 {sku}"),
        category: "屏幕".into(),
        brand: "Apple".into(),
        sale_price: price,
        min_qty: 1,
        compat_models: vec![],
        cost_price: 0,
        specification: String::new(),
        initial_stock: 0,
        expiry_date: 90,
        remarks: String::new(),
    };
    service::save_part(pool, auth, &draft, None).unwrap();
    service::list_parts(pool, sku).unwrap().remove(0).id
}

fn stock_in(pool: &SqlitePool, auth: &AuthContext, part_id: &str, qty: i64, cost: Cents) -> String {
    let po = service::create_purchase(
        pool,
        auth,
        "测试供应商",
        &[ReceiveLine {
            part_id: part_id.to_string(),
            qty,
            unit_cost: cost,
        }],
    )
    .unwrap();
    service::receive_purchase(
        pool,
        auth,
        &po,
        &[ReceiveLine {
            part_id: part_id.to_string(),
            qty,
            unit_cost: cost,
        }],
    )
    .unwrap();
    po
}

#[test]
fn settings_passwords_and_users() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    assert!(service::change_password(&pool, &auth, "wrong", "newpass123").is_err());
    service::change_password(&pool, &auth, "admin123", "newpass123").unwrap();
    assert!(service::login(&pool, "admin", "admin123").is_err());
    assert!(service::login(&pool, "admin", "newpass123").is_ok());

    let s = StoreSettings {
        store_name: "测试门店".into(),
        warranty_days: 30,
        warranty_terms: "保修 30 天".into(),
        store_phone: "0755-88886666".into(),
        store_address: "深圳市南山区测试路 1 号".into(),
        store_logo: String::new(),
        paper_width: 80,
    };
    service::save_settings(&pool, &auth, &s).unwrap();
    let loaded = service::load_settings(&pool).unwrap();
    assert_eq!(loaded.store_name, "测试门店");
    assert_eq!(loaded.warranty_days, 30);
    assert_eq!(loaded.warranty_terms, "保修 30 天");

    let draft = UserDraft {
        username: "tech01".into(),
        display_name: "技师一".into(),
        password: "tech123".into(),
        role: Role::Technician,
        commission_rate: 1000,
        active: true,
        email: String::new(),
        phone: String::new(),
    };
    service::save_user(&pool, &auth, None, &draft).unwrap();
    let users = service::list_users(&pool, &auth).unwrap();
    assert!(users
        .iter()
        .any(|u| u.username == "tech01" && u.role == Role::Technician && u.active));
    assert!(service::login(&pool, "tech01", "tech123").is_ok());

    let admin_row = users.into_iter().find(|u| u.username == "admin").unwrap();
    let disable_self = UserDraft {
        username: admin_row.username.clone(),
        display_name: admin_row.display_name.clone(),
        password: String::new(),
        role: Role::Admin,
        commission_rate: 0,
        active: false,
        email: String::new(),
        phone: String::new(),
    };
    assert!(service::save_user(&pool, &auth, Some(&admin_row.id), &disable_self).is_err());
    let _ = std::fs::remove_file(path);
}

#[test]
fn stock_adjust_scrap_reverse_stocktake() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let part = add_part(&pool, &auth, "STK-001", 2500);
    stock_in(&pool, &auth, &part, 10, 1000);

    service::adjust_stock(&pool, &auth, &part, 5, "盘盈补齐").unwrap();
    service::adjust_stock(&pool, &auth, &part, -3, "修正数量").unwrap();
    service::scrap_stock(&pool, &auth, &part, 2, "损坏报废").unwrap();
    assert_eq!(service::list_parts(&pool, "STK-001").unwrap()[0].qty, 10);

    let moves = service::list_stock_moves(&pool, &auth, Some(&part), "").unwrap();
    assert!(moves.iter().any(|m| m.move_type == "ADJUST"));
    let scrap_id = moves
        .iter()
        .find(|m| m.move_type == "OUT_SCRAP")
        .unwrap()
        .id
        .clone();
    service::reverse_stock_move(&pool, &auth, &scrap_id, "误报废冲销").unwrap();
    assert_eq!(service::list_parts(&pool, "STK-001").unwrap()[0].qty, 12);
    assert!(service::reverse_stock_move(&pool, &auth, &scrap_id, "重复冲销").is_err());
    assert!(service::adjust_stock(&pool, &auth, &part, -100, "超量出库").is_err());

    let st = service::create_stocktake(&pool, &auth).unwrap();
    assert!(service::create_stocktake(&pool, &auth).is_err());
    let items = service::stocktake_detail(&pool, &auth, &st).unwrap();
    let item = items.iter().find(|i| i.part_id == part).unwrap();
    assert_eq!(item.system_qty, 12);
    assert_eq!(item.current_qty, 12);
    service::confirm_stocktake(&pool, &auth, &st, &[(part.clone(), 8)]).unwrap();
    assert_eq!(service::list_parts(&pool, "STK-001").unwrap()[0].qty, 8);
    assert!(service::confirm_stocktake(&pool, &auth, &st, &[(part.clone(), 8)]).is_err());
    let list = service::list_stocktakes(&pool, &auth).unwrap();
    assert_eq!(list[0].status, "confirmed");
    let _ = std::fs::remove_file(path);
}

#[test]
fn purchase_validation_receive_return_cancel() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let part = add_part(&pool, &auth, "PO-001", 3000);
    assert!(service::create_purchase(&pool, &auth, "S", &[]).is_err());
    assert!(service::create_purchase(
        &pool,
        &auth,
        "S",
        &[ReceiveLine {
            part_id: part.clone(),
            qty: 0,
            unit_cost: 1000
        }]
    )
    .is_err());

    let po = service::create_purchase(
        &pool,
        &auth,
        "供应商A",
        &[ReceiveLine {
            part_id: part.clone(),
            qty: 5,
            unit_cost: 1000,
        }],
    )
    .unwrap();
    let row = service::list_purchases(&pool, &auth)
        .unwrap()
        .into_iter()
        .find(|x| x.id == po)
        .unwrap();
    assert_eq!(row.status, "draft");
    assert_eq!(row.total, 0);
    assert_eq!(row.expected_total, 5000);
    assert_eq!(row.total_qty, 5);
    assert_eq!(row.item_summary, "测试配件 PO-001 ×5");
    assert_eq!(row.display_total(), 5000);
    service::cancel_purchase(&pool, &auth, &po).unwrap();
    let row = service::list_purchases(&pool, &auth)
        .unwrap()
        .into_iter()
        .find(|x| x.id == po)
        .unwrap();
    assert_eq!(row.display_total(), 0);
    assert!(service::receive_purchase(
        &pool,
        &auth,
        &po,
        &[ReceiveLine {
            part_id: part.clone(),
            qty: 1,
            unit_cost: 1000
        }]
    )
    .is_err());

    let po2 = service::create_purchase(
        &pool,
        &auth,
        "供应商A",
        &[ReceiveLine {
            part_id: part.clone(),
            qty: 5,
            unit_cost: 1000,
        }],
    )
    .unwrap();
    let row = service::list_purchases(&pool, &auth)
        .unwrap()
        .into_iter()
        .find(|x| x.id == po2)
        .unwrap();
    assert_eq!(row.status, "draft");
    assert_eq!(row.expected_total, 5000);
    assert_eq!(row.total_qty, 5);
    assert_eq!(row.display_total(), 5000);
    service::receive_purchase(
        &pool,
        &auth,
        &po2,
        &[ReceiveLine {
            part_id: part.clone(),
            qty: 2,
            unit_cost: 1000,
        }],
    )
    .unwrap();
    let d = service::purchase_detail(&pool, &auth, &po2).unwrap();
    assert_eq!(d.status, "partial");
    assert_eq!(d.items[0].received_qty, 2);
    let row = service::list_purchases(&pool, &auth)
        .unwrap()
        .into_iter()
        .find(|x| x.id == po2)
        .unwrap();
    assert_eq!(row.status, "partial");
    assert_eq!(row.total, 2000);
    assert_eq!(row.total_qty, 5);
    assert_eq!(row.display_total(), 2000);
    assert!(service::receive_purchase(
        &pool,
        &auth,
        &po2,
        &[ReceiveLine {
            part_id: part.clone(),
            qty: 4,
            unit_cost: 1000
        }]
    )
    .is_err());
    service::receive_purchase(
        &pool,
        &auth,
        &po2,
        &[ReceiveLine {
            part_id: part.clone(),
            qty: 3,
            unit_cost: 1000,
        }],
    )
    .unwrap();
    let d = service::purchase_detail(&pool, &auth, &po2).unwrap();
    assert_eq!(d.status, "received");
    assert_eq!(d.total, 5000);
    let row = service::list_purchases(&pool, &auth)
        .unwrap()
        .into_iter()
        .find(|x| x.id == po2)
        .unwrap();
    assert_eq!(row.display_total(), 5000);
    assert!(service::cancel_purchase(&pool, &auth, &po2).is_err());

    service::return_purchase(
        &pool,
        &auth,
        &po2,
        &[ReceiveLine {
            part_id: part.clone(),
            qty: 2,
            unit_cost: 1000,
        }],
    )
    .unwrap();
    assert!(service::return_purchase(
        &pool,
        &auth,
        &po2,
        &[ReceiveLine {
            part_id: part.clone(),
            qty: 4,
            unit_cost: 1000
        }]
    )
    .is_err());
    let d = service::purchase_detail(&pool, &auth, &po2).unwrap();
    assert_eq!(d.items[0].returned_qty, 2);
    assert_eq!(service::list_parts(&pool, "PO-001").unwrap()[0].qty, 3);
    let _ = std::fs::remove_file(path);
}

#[test]
fn sale_discount_return_credit_void_rules() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let part = add_part(&pool, &auth, "SALE-001", 2500);
    stock_in(&pool, &auth, &part, 10, 1000);

    let sale = service::create_sale(
        &pool,
        &auth,
        &[SaleItem {
            part_id: part.clone(),
            name: "测试配件 SALE-001".into(),
            qty: 2,
            unit_price: 2500,
        }],
        PaymentMethod::Cash,
        4500,
        500,
        None,
    )
    .unwrap();
    let d = service::sale_detail(&pool, &auth, &sale).unwrap();
    assert_eq!(d.total, 4500);
    assert_eq!(d.discount, 500);
    assert_eq!(d.status, "paid");
    assert_eq!(service::list_parts(&pool, "SALE-001").unwrap()[0].qty, 8);
    assert!(service::create_sale(
        &pool,
        &auth,
        &[SaleItem {
            part_id: part.clone(),
            name: "x".into(),
            qty: 1,
            unit_price: 1000
        }],
        PaymentMethod::Cash,
        1000,
        2000,
        None
    )
    .is_err());
    assert!(service::create_sale(
        &pool,
        &auth,
        &[SaleItem {
            part_id: part.clone(),
            name: "x".into(),
            qty: 1,
            unit_price: 1000
        }],
        PaymentMethod::Cash,
        1200,
        0,
        None
    )
    .is_err());

    let item_id = d.items[0].id.clone();
    service::return_sale(&pool, &auth, &sale, &[(item_id.clone(), 1)], PaymentMethod::Cash).unwrap();
    let d = service::sale_detail(&pool, &auth, &sale).unwrap();
    assert_eq!(d.status, "partial_return");
    assert_eq!(d.paid, 2000);
    assert_eq!(service::list_parts(&pool, "SALE-001").unwrap()[0].qty, 9);
    service::return_sale(&pool, &auth, &sale, &[(item_id, 1)], PaymentMethod::Cash).unwrap();
    let d = service::sale_detail(&pool, &auth, &sale).unwrap();
    assert_eq!(d.status, "returned");
    assert_eq!(d.paid, 0);
    assert_eq!(service::list_parts(&pool, "SALE-001").unwrap()[0].qty, 10);
    assert!(service::return_sale(
        &pool,
        &auth,
        &sale,
        &[(d.items[0].id.clone(), 1)],
        PaymentMethod::Cash
    )
    .is_err());

    let credit = service::create_sale(
        &pool,
        &auth,
        &[SaleItem {
            part_id: part.clone(),
            name: "测试配件 SALE-001".into(),
            qty: 1,
            unit_price: 2500,
        }],
        PaymentMethod::Cash,
        0,
        0,
        None,
    )
    .unwrap();
    assert!(service::repay_credit(&pool, &auth, &credit, 0, PaymentMethod::Cash).is_err());
    service::repay_credit(&pool, &auth, &credit, 1000, PaymentMethod::Cash).unwrap();
    assert_eq!(service::sale_detail(&pool, &auth, &credit).unwrap().status, "credit");
    service::repay_credit(&pool, &auth, &credit, 1500, PaymentMethod::Cash).unwrap();
    assert_eq!(service::sale_detail(&pool, &auth, &credit).unwrap().status, "paid");
    assert!(service::repay_credit(&pool, &auth, &credit, 1, PaymentMethod::Cash).is_err());

    let qty_before = service::list_parts(&pool, "SALE-001").unwrap()[0].qty;
    let voidable = service::create_sale(
        &pool,
        &auth,
        &[SaleItem {
            part_id: part.clone(),
            name: "测试配件 SALE-001".into(),
            qty: 1,
            unit_price: 2500,
        }],
        PaymentMethod::Cash,
        0,
        0,
        None,
    )
    .unwrap();
    assert_eq!(service::list_parts(&pool, "SALE-001").unwrap()[0].qty, qty_before - 1);
    service::void_sale(&pool, &auth, &voidable).unwrap();
    assert_eq!(service::sale_detail(&pool, &auth, &voidable).unwrap().status, "void");
    assert_eq!(service::list_parts(&pool, "SALE-001").unwrap()[0].qty, qty_before);
    assert!(service::void_sale(&pool, &auth, &voidable).is_err());
    let _ = std::fs::remove_file(path);
}

#[test]
fn repair_guards_reports_and_export() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let s = StoreSettings {
        store_name: "测试门店".into(),
        warranty_days: 30,
        warranty_terms: "保修 30 天".into(),
        store_phone: String::new(),
        store_address: String::new(),
        store_logo: String::new(),
        paper_width: 58,
    };
    service::save_settings(&pool, &auth, &s).unwrap();
    let part = add_part(&pool, &auth, "REP-001", 3200);
    stock_in(&pool, &auth, &part, 5, 1000);
    let model = service::list_models(&pool).unwrap().remove(0);

    let bad = RepairDraft {
        customer_name: "王先生".into(),
        phone: String::new(),
        model_id: model.id.clone(),
        imei: String::new(),
        fault_desc: "屏幕碎裂".into(),
    };
    assert!(service::create_repair(&pool, &auth, &bad).is_err());

    let draft = RepairDraft {
        customer_name: "王先生".into(),
        phone: "13800000011".into(),
        model_id: model.id.clone(),
        imei: "IMEI-X1".into(),
        fault_desc: "屏幕碎裂".into(),
    };
    let order = service::create_repair(&pool, &auth, &draft).unwrap();
    let other_customer = RepairDraft {
        customer_name: "李女士".into(),
        phone: "13800000012".into(),
        model_id: model.id.clone(),
        imei: "IMEI-X1".into(),
        fault_desc: "无法开机".into(),
    };
    assert!(service::create_repair(&pool, &auth, &other_customer).is_err());

    service::start_inspect(&pool, &auth, &order).unwrap();
    assert!(service::set_quote(&pool, &auth, &order, &[]).is_err());
    service::set_quote(
        &pool,
        &auth,
        &order,
        &[
            QuoteItem {
                part_id: None,
                name: "屏幕总成".into(),
                qty: 1,
                unit_price: 3200,
                is_labor: false,
            },
            QuoteItem {
                part_id: None,
                name: "工时费".into(),
                qty: 1,
                unit_price: 1000,
                is_labor: true,
            },
        ],
    )
    .unwrap();
    service::confirm_quote(&pool, &auth, &order).unwrap();
    assert!(service::consume_parts(
        &pool,
        &auth,
        &order,
        &[ConsumeItem {
            part_id: part.clone(),
            name: "屏幕总成".into(),
            qty: 0,
            charge_type: ChargeType::Normal
        }]
    )
    .is_err());
    service::consume_parts(
        &pool,
        &auth,
        &order,
        &[ConsumeItem {
            part_id: part.clone(),
            name: "屏幕总成".into(),
            qty: 1,
            charge_type: ChargeType::Normal,
        }],
    )
    .unwrap();
    assert!(service::finish_repair(&pool, &auth, &order, -1).is_err());
    service::finish_repair(&pool, &auth, &order, 3000).unwrap();
    assert!(service::pay_repair(&pool, &auth, &order, 0, PaymentMethod::Cash).is_err());
    assert!(service::pay_repair(&pool, &auth, &order, 4000, PaymentMethod::Cash).is_err());
    service::pay_repair(&pool, &auth, &order, 1000, PaymentMethod::Cash).unwrap();
    assert_eq!(
        service::repair_detail(&pool, &auth, &order).unwrap().status,
        RepairStatus::Ready
    );
    service::pay_repair(&pool, &auth, &order, 2000, PaymentMethod::Cash).unwrap();
    assert_eq!(
        service::repair_detail(&pool, &auth, &order).unwrap().status,
        RepairStatus::Ready
    );
    complete_inspection(&pool, &auth, &order);
    service::pickup_repair(&pool, &auth, &order).unwrap();
    let detail = service::repair_detail(&pool, &auth, &order).unwrap();
    assert_eq!(detail.status, RepairStatus::Done);
    assert_eq!(detail.paid, 3000);
    assert!(detail.warranty_end.is_some());
    assert!(service::refund_repair(&pool, &auth, &order, 4000, PaymentMethod::Cash).is_err());
    service::refund_repair(&pool, &auth, &order, 500, PaymentMethod::Cash).unwrap();
    {
        let conn = pool.get().unwrap();
        let terms: String = conn
            .query_row(
                "SELECT terms FROM warranties WHERE order_id=?1",
                [&order],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(terms, "保修 30 天");
    }

    // 技师仅可操作自己的工单
    let tech_draft = |name: &str| UserDraft {
        username: name.into(),
        display_name: name.into(),
        password: "tech123".into(),
        role: Role::Technician,
        commission_rate: 1000,
        active: true,
        email: String::new(),
        phone: String::new(),
    };
    service::save_user(&pool, &auth, None, &tech_draft("t1")).unwrap();
    service::save_user(&pool, &auth, None, &tech_draft("t2")).unwrap();
    let t1 = service::login(&pool, "t1", "tech123").unwrap();
    let t2 = service::login(&pool, "t2", "tech123").unwrap();
    let t_order = service::create_repair(&pool, &t1, &draft).unwrap();
    assert!(service::start_inspect(&pool, &t2, &t_order).is_err());
    service::start_inspect(&pool, &t1, &t_order).unwrap();

    service::create_sale(
        &pool,
        &auth,
        &[SaleItem {
            part_id: part.clone(),
            name: "测试配件 REP-001".into(),
            qty: 1,
            unit_price: 2500,
        }],
        PaymentMethod::Cash,
        2500,
        0,
        None,
    )
    .unwrap();
    let reports = service::reports(&pool, &auth).unwrap();
    assert_eq!(reports.repair_count, 1);
    assert_eq!(reports.sale_count, 1);
    assert_eq!(reports.repair_revenue, 3000);
    assert_eq!(reports.sale_revenue, 2500);
    assert_eq!(reports.repair_profit, 2000);
    assert_eq!(reports.sale_profit, 1500);
    assert_eq!(reports.gross_profit, 3500);
    assert_eq!(reports.tech_perf.len(), 1);
    let export = service::export_report_csv(&pool, &auth).unwrap();
    let export_path = PathBuf::from(&export);
    assert!(export_path.exists());
    let content = std::fs::read_to_string(&export_path).unwrap();
    assert!(content.contains("今日营收"));
    let _ = std::fs::remove_file(export_path);
    let _ = std::fs::remove_file(path);
}

#[test]
fn design_doc_schema_and_seed_data() {
    let (pool, path) = test_pool();
    let conn = pool.get().unwrap();

    let tables = [
        "employee_roles",
        "customer_categories",
        "customer_levels",
        "supplier_categories",
        "warehouses",
        "stores",
        "payment_methods",
        "product_categories",
        "product_brands",
        "product_models",
        "product_specifications",
        "product_images",
        "repair_project_categories",
        "repair_projects",
        "repair_progresses",
        "recycle_orders",
        "income_expense_items",
        "income_expenses",
        "notification_templates",
    ];
    for t in tables {
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [t],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "missing table {t}");
    }

    let views = [
        "product_stocks",
        "product_purchases",
        "product_sales",
        "repair_order_products",
        "operation_logs",
    ];
    for v in views {
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='view' AND name=?1",
                [v],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "missing view {v}");
    }

    let has_col = |table: &str, col: &str| -> bool {
        let mut stmt = conn
            .prepare(&format!("PRAGMA table_info({table})"))
            .unwrap();
        let mut rows = stmt.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            let name: String = row.get(1).unwrap();
            if name == col {
                return true;
            }
        }
        false
    };
    let required_cols = [
        ("users", "email"),
        ("users", "phone"),
        ("users", "entry_time"),
        ("users", "leave_time"),
        ("users", "updated_at"),
        ("customers", "customer_type"),
        ("customers", "level_id"),
        ("customers", "contact_person"),
        ("customers", "email"),
        ("customers", "address"),
        ("suppliers", "category_id"),
        ("suppliers", "contact_person"),
        ("suppliers", "address"),
        ("suppliers", "created_at"),
        ("parts", "model_id"),
        ("parts", "specification_id"),
        ("parts", "initial_stock"),
        ("parts", "expiry_date"),
        ("parts", "remarks"),
        ("purchase_orders", "purchaser_id"),
        ("purchase_orders", "payment_method_id"),
        ("purchase_orders", "payment_status"),
        ("purchase_orders", "warehouse_id"),
        ("purchase_orders", "store_id"),
        ("orders", "salesperson_id"),
        ("orders", "payment_method_id"),
        ("orders", "payment_status"),
        ("orders", "warehouse_id"),
        ("orders", "store_id"),
        ("inventory", "warehouse_id"),
        ("inventory", "store_id"),
        ("inventory", "stock_status"),
        ("repair_orders", "serial_number"),
        ("repair_orders", "repair_project_id"),
        ("repair_orders", "remarks"),
    ];
    for (table, col) in required_cols {
        assert!(has_col(table, col), "missing column {table}.{col}");
    }

    let seeded = [
        ("employee_roles", 5i64),
        ("customer_categories", 3),
        ("customer_levels", 4),
        ("supplier_categories", 4),
        ("warehouses", 2),
        ("stores", 2),
        ("payment_methods", 4),
        ("product_categories", 10),
        ("product_brands", 8),
        ("product_specifications", 9),
        ("repair_project_categories", 7),
        ("repair_projects", 10),
        ("repair_progresses", 9),
        ("income_expense_items", 10),
        ("notification_templates", 4),
    ];
    for (table, min) in seeded {
        let n: i64 = conn
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap();
        assert!(n >= min, "{table} seeded {n}, expect >= {min}");
    }
    let default_cash: i64 = conn
        .query_row(
            "SELECT is_default FROM payment_methods WHERE id='cash'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(default_cash, 1);
    let settings_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM settings", [], |r| r.get(0))
        .unwrap();
    assert!(settings_count >= 3);
    let models_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM models", [], |r| r.get(0))
        .unwrap();
    assert!(models_count >= 15);
    drop(conn);
    let _ = std::fs::remove_file(path);
}

#[test]
fn base_materials_imported() {
    let (pool, path) = test_pool();
    let conn = pool.get().unwrap();
    let count = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap() };

    assert_eq!(count("SELECT COUNT(*) FROM models WHERE id LIKE 'm_base_%'"), 100);
    assert_eq!(
        count("SELECT COUNT(*) FROM product_models WHERE id LIKE 'pm_m_base_%'"),
        100
    );
    assert!(
        count("SELECT COUNT(*) FROM models WHERE id LIKE 'm_full_%'") >= 2050,
        "完整机型未导入"
    );
    assert!(
        count("SELECT COUNT(*) FROM product_models WHERE id LIKE 'pm_m_full_%'") >= 2050,
        "完整机型手机型号字典未导入"
    );
    let first_full: String = conn
        .query_row(
            "SELECT name FROM models WHERE id='m_full_0001'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(first_full, "Mate 90");
    assert_eq!(
        count("SELECT COUNT(*) FROM repair_project_categories WHERE id LIKE 'rpc_base_%'"),
        19
    );
    assert_eq!(
        count("SELECT COUNT(*) FROM repair_projects WHERE id LIKE 'rpr_base_%'"),
        33
    );
    assert_eq!(
        count("SELECT COUNT(*) FROM repair_projects WHERE id LIKE 'rpr_full_%'"),
        69,
        "维修项目补充清单未完整导入"
    );
    assert_eq!(
        count("SELECT COUNT(*) FROM repair_projects"),
        113
    );
    assert_eq!(
        count("SELECT COUNT(*) FROM repair_project_categories"),
        26
    );
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM (SELECT project_name FROM repair_projects \
             GROUP BY project_name HAVING COUNT(*) > 1)"
        ),
        0,
        "维修项目存在重名"
    );
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM repair_projects \
             WHERE category_id IS NULL OR category_id NOT IN (SELECT id FROM repair_project_categories)"
        ),
        0,
        "维修项目存在未分类或无效分类"
    );
    let plan_open: String = conn
        .query_row(
            "SELECT repair_plan FROM repair_projects WHERE id='rpr_base_01'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(plan_open, "检测");
    let unlock: (String, i64) = conn
        .query_row(
            "SELECT repair_plan, labor_cost FROM repair_projects WHERE id='rpr_base_30'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(unlock, ("刷机".to_string(), 1000));
    let full_sample: (String, String, i64, String) = conn
        .query_row(
            "SELECT c.category_name, r.repair_plan, r.labor_cost, r.project_name \
             FROM repair_projects r JOIN repair_project_categories c ON c.id=r.category_id \
             WHERE r.id='rpr_full_005'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(
        full_sample,
        ("有锁".to_string(), "刷机".to_string(), 5000, "华为账户锁".to_string())
    );
    // 迁移脚本必须可重复执行，不产生重复项目或重复分类。
    conn.execute_batch(include_str!("../migrations/009_repair_projects_full.sql"))
        .unwrap();
    assert_eq!(count("SELECT COUNT(*) FROM repair_projects"), 113);
    assert_eq!(count("SELECT COUNT(*) FROM repair_project_categories"), 26);
    assert_eq!(
        count("SELECT COUNT(*) FROM income_expense_items WHERE id LIKE 'iei_base_%'"),
        9
    );

    let plan: String = conn
        .query_row(
            "SELECT repair_plan FROM repair_projects WHERE id='rpr_base_05'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(plan, "更换电池");
    let clean_vivo: String = conn
        .query_row(
            "SELECT model_name FROM product_models WHERE id='pm_m_base_074'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(clean_vivo, "VIVO Y53s t2");
    let income_type: String = conn
        .query_row(
            "SELECT item_type FROM income_expense_items WHERE item_name='贴膜'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(income_type, "income");

    drop(conn);
    let _ = std::fs::remove_file(path);
}

#[test]
fn finance_recycle_customer_and_part_extensions() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);

    let dicts = service::list_dictionaries(&pool).unwrap();
    assert!(!dicts.stores.is_empty());
    assert!(!dicts.payment_methods.is_empty());
    let income_item = dicts
        .income_expense_items
        .iter()
        .find(|(_, _, t)| t == "income" || t == "both")
        .unwrap()
        .0
        .clone();
    let expense_item = dicts
        .income_expense_items
        .iter()
        .find(|(_, _, t)| t == "expense" || t == "both")
        .unwrap()
        .0
        .clone();
    let method_id = dicts.payment_methods[0].0.clone();
    let store_id = dicts.stores[0].0.clone();

    service::create_income_expense(
        &pool, &auth, "income", &income_item, 50000, &method_id, &store_id, "测试收入",
    )
    .unwrap();
    service::create_income_expense(
        &pool, &auth, "expense", &expense_item, 12000, &method_id, &store_id, "测试支出",
    )
    .unwrap();
    let rows = service::list_income_expenses(&pool, &auth).unwrap();
    assert!(rows
        .iter()
        .any(|r| r.kind == "income" && r.amount == 50000 && r.remarks == "测试收入"));
    assert!(rows
        .iter()
        .any(|r| r.kind == "expense" && r.amount == 12000 && r.remarks == "测试支出"));
    assert!(service::create_income_expense(
        &pool, &auth, "income", &expense_item, 100, &method_id, &store_id, "",
    )
    .is_err());

    let draft = PartDraft {
        sku: "REC-001".into(),
        barcode: String::new(),
        name: "回收屏幕".into(),
        category: "屏幕".into(),
        brand: "Apple".into(),
        sale_price: 30000,
        min_qty: 1,
        compat_models: vec![],
        cost_price: 15000,
        specification: "原装拆机".into(),
        initial_stock: 2,
        expiry_date: 180,
        remarks: "期初两件".into(),
    };
    service::save_part(&pool, &auth, &draft, None).unwrap();
    let part = service::list_parts(&pool, "REC-001").unwrap().remove(0);
    assert_eq!(part.qty, 2);
    assert_eq!(part.specification, "原装拆机");
    assert_eq!(part.initial_stock, 2);
    assert_eq!(part.expiry_date, 180);
    assert_eq!(part.cost_price, 15000);
    assert!(service::list_dictionaries(&pool)
        .unwrap()
        .product_specifications
        .iter()
        .any(|(_, n)| n == "原装拆机"));

    service::add_dictionary_item(&pool, &auth, 0, "合作客户", "", "").unwrap();
    assert!(service::list_dictionaries(&pool)
        .unwrap()
        .customer_categories
        .iter()
        .any(|(_, n)| n == "合作客户"));
    assert!(service::add_dictionary_item(&pool, &auth, 0, "合作客户", "", "").is_err());
    let rp_cat = service::list_dictionaries(&pool).unwrap().repair_project_categories[0].0.clone();
    service::add_dictionary_item(&pool, &auth, 11, "自定义维修", "12.50", &rp_cat).unwrap();
    let dicts = service::list_dictionaries(&pool).unwrap();
    let custom_id = dicts
        .repair_projects
        .iter()
        .find(|(_, n, cost)| n == "自定义维修" && *cost == 1250)
        .map(|(id, _, _)| id.clone())
        .unwrap();
    assert!(dicts
        .repair_project_meta
        .iter()
        .any(|(id, cat, _)| id == &custom_id && cat == &rp_cat));
    service::add_dictionary_item(&pool, &auth, 13, "测试收入项", "income", "").unwrap();
    assert!(service::list_dictionaries(&pool)
        .unwrap()
        .income_expense_items
        .iter()
        .any(|(_, n, t)| n == "测试收入项" && t == "income"));
    service::add_dictionary_item(&pool, &auth, 14, "测试模板", "内容 {name}", "").unwrap();
    assert!(service::add_dictionary_item(&pool, &auth, 15, "日志", "", "").is_err());

    let rdicts = service::list_dictionaries(&pool).unwrap();
    let rec_method = rdicts.payment_methods[0].0.clone();
    let rec_method_name = rdicts.payment_methods[0].1.clone();
    let rec_store = rdicts.stores[0].0.clone();
    let rec_store_name = rdicts.stores[0].1.clone();
    assert!(service::create_recycle_order(
        &pool,
        &auth,
        "回收客户",
        "13800001111",
        "SN-BAD",
        &part.id,
        1,
        100,
        "missing-method",
        &rec_store,
        "",
    )
    .is_err());
    assert!(service::create_recycle_order(
        &pool,
        &auth,
        "回收客户",
        "13800001111",
        "SN-BAD",
        &part.id,
        1,
        100,
        &rec_method,
        "missing-store",
        "",
    )
    .is_err());
    let recycle_id = service::create_recycle_order(
        &pool,
        &auth,
        "回收客户",
        "13800001111",
        "SN-123",
        &part.id,
        2,
        5000,
        &rec_method,
        &rec_store,
        "旧屏回收",
    )
    .unwrap();
    assert!(!recycle_id.is_empty());
    let recycles = service::list_recycle_orders(&pool, &auth).unwrap();
    let rec = recycles
        .iter()
        .find(|r| r.id == recycle_id)
        .expect("回收单应可查询");
    assert_eq!(rec.customer, "回收客户");
    assert_eq!(rec.phone, "13800001111");
    assert_eq!(rec.part_sku, "REC-001");
    assert_eq!(rec.quantity, 2);
    assert_eq!(rec.price, 5000);
    assert_eq!(rec.total(), 10000);
    assert_eq!(rec.part_name, "回收屏幕");
    assert_eq!(rec.status, "normal");
    assert_eq!(rec.status_label(), "已入库");
    assert_eq!(rec.method_name, rec_method_name);
    assert_eq!(rec.store_name, rec_store_name);
    let part_after = service::list_parts(&pool, "REC-001").unwrap().remove(0);
    assert_eq!(part_after.qty, 4);
    let moves = service::list_stock_moves(&pool, &auth, None, "REC-001").unwrap();
    let in_move = moves
        .iter()
        .find(|m| m.move_type == "IN_RECYCLE" && m.qty == 2)
        .expect("应有回收入库流水");
    assert!(moves
        .iter()
        .any(|m| m.move_type == "IN_OPENING" && m.qty == 2));
    let expenses = service::list_income_expenses(&pool, &auth).unwrap();
    assert!(expenses.iter().any(|e| e.kind == "expense"
        && e.amount == 10000
        && e.item_name == "回收支出"
        && e.method_name == rec_method_name
        && e.store_name == rec_store_name
        && e.remarks.contains(&rec.recycle_no)
        && e.remarks.contains("回收屏幕")));

    // 撤销：库存、金额、平均成本、支出与流水全部冲回，单据保留标记为已撤销
    assert!(service::void_recycle_order(&pool, &auth, &recycle_id, "  ").is_err());
    service::void_recycle_order(&pool, &auth, &recycle_id, "录入有误").unwrap();
    let rec_void = service::list_recycle_orders(&pool, &auth)
        .unwrap()
        .into_iter()
        .find(|r| r.id == recycle_id)
        .unwrap();
    assert_eq!(rec_void.status, "void");
    assert!(rec_void.is_void());
    assert_eq!(rec_void.status_label(), "已撤销");
    assert!(!rec_void.reversed_at.is_empty());
    assert_eq!(rec_void.reverse_reason, "录入有误");
    assert!(service::void_recycle_order(&pool, &auth, &recycle_id, "再次撤销").is_err());
    let part_reverted = service::list_parts(&pool, "REC-001").unwrap().remove(0);
    assert_eq!(part_reverted.qty, 2);
    assert_eq!(part_reverted.avg_cost, 1_500_000);
    assert!(!service::list_income_expenses(&pool, &auth)
        .unwrap()
        .iter()
        .any(|e| e.remarks.contains(&rec.recycle_no)));
    let moves_after = service::list_stock_moves(&pool, &auth, None, "REC-001").unwrap();
    assert!(moves_after.iter().any(|m| m.move_type == "REVERSE"
        && m.qty == -2
        && m.reversal_of == in_move.id));

    let cust = CustomerDraft {
        name: "回收客户".into(),
        phone: "13800001111".into(),
        note: "重点客户".into(),
        category: "企业客户".into(),
        level: "VIP客户".into(),
        contact_person: "王经理".into(),
        email: "vip@example.com".into(),
        address: "测试路 1 号".into(),
    };
    service::save_customer(&pool, &auth, &cust).unwrap();
    let customers = service::list_customers(&pool, "13800001111").unwrap();
    let c = customers.iter().find(|c| c.phone == "13800001111").unwrap();
    assert_eq!(c.name, "回收客户");
    assert_eq!(c.category, "企业客户");
    assert_eq!(c.level, "VIP客户");
    assert_eq!(c.contact_person, "王经理");
    assert_eq!(c.email, "vip@example.com");
    assert_eq!(c.address, "测试路 1 号");
    let _ = std::fs::remove_file(path);
}

#[test]
fn dictionary_edit_and_delete() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);

    service::add_dictionary_item(&pool, &auth, 0, "待编辑类别", "", "").unwrap();
    let id = service::list_dictionaries(&pool)
        .unwrap()
        .customer_categories
        .into_iter()
        .find(|(_, n)| n == "待编辑类别")
        .unwrap()
        .0;
    service::update_dictionary_item(&pool, &auth, 0, &id, "已编辑类别", "", "").unwrap();
    assert!(service::list_dictionaries(&pool)
        .unwrap()
        .customer_categories
        .iter()
        .any(|(_, n)| n == "已编辑类别"));
    service::delete_dictionary_item(&pool, &auth, 0, &id).unwrap();
    assert!(!service::list_dictionaries(&pool)
        .unwrap()
        .customer_categories
        .iter()
        .any(|(_, n)| n == "已编辑类别"));

    service::add_dictionary_item(&pool, &auth, 10, "测试分类A", "", "").unwrap();
    assert!(service::add_dictionary_item(&pool, &auth, 10, "测试分类A", "", "").is_err());
    service::add_dictionary_item(&pool, &auth, 10, "测试分类B", "", "").unwrap();
    let dicts = service::list_dictionaries(&pool).unwrap();
    let cat_a = dicts
        .repair_project_categories
        .iter()
        .find(|(_, n)| n == "测试分类A")
        .map(|(id, _)| id.clone())
        .unwrap();
    let cat_b = dicts
        .repair_project_categories
        .iter()
        .find(|(_, n)| n == "测试分类B")
        .map(|(id, _)| id.clone())
        .unwrap();
    assert!(service::add_dictionary_item(&pool, &auth, 11, "无分类项目", "12.50", "").is_err());
    assert!(service::add_dictionary_item(&pool, &auth, 11, "无效分类项目", "12.50", "no-such-cat").is_err());
    service::add_dictionary_item(&pool, &auth, 11, "待编辑项目", "12.50", &cat_a).unwrap();
    let dicts = service::list_dictionaries(&pool).unwrap();
    let id = dicts
        .repair_projects
        .iter()
        .find(|(_, n, _)| n == "待编辑项目")
        .map(|(id, _, _)| id.clone())
        .unwrap();
    assert!(dicts
        .repair_project_meta
        .iter()
        .any(|(pid, cat, _)| pid == &id && cat == &cat_a));
    // 已有项目的分类不能被直接删除。
    assert!(service::delete_dictionary_item(&pool, &auth, 10, &cat_a).is_err());
    assert!(service::update_dictionary_item(&pool, &auth, 11, &id, "未选分类", "20.00", "").is_err());
    assert!(service::update_dictionary_item(&pool, &auth, 11, &id, "分类不存在", "20.00", "no-such-cat").is_err());
    service::update_dictionary_item(&pool, &auth, 11, &id, "已编辑项目", "20.00", &cat_b).unwrap();
    let dicts = service::list_dictionaries(&pool).unwrap();
    assert!(dicts
        .repair_projects
        .iter()
        .any(|(_, n, cost)| n == "已编辑项目" && *cost == 2000));
    assert!(dicts
        .repair_project_meta
        .iter()
        .any(|(pid, cat, _)| pid == &id && cat == &cat_b));
    service::delete_dictionary_item(&pool, &auth, 11, &id).unwrap();
    service::delete_dictionary_item(&pool, &auth, 10, &cat_a).unwrap();
    service::delete_dictionary_item(&pool, &auth, 10, &cat_b).unwrap();

    service::add_dictionary_item(&pool, &auth, 13, "待编辑收支", "income", "").unwrap();
    let id = service::list_dictionaries(&pool)
        .unwrap()
        .income_expense_items
        .into_iter()
        .find(|(_, n, _)| n == "待编辑收支")
        .unwrap()
        .0;
    service::update_dictionary_item(&pool, &auth, 13, &id, "已编辑收支", "expense", "").unwrap();
    assert!(service::list_dictionaries(&pool)
        .unwrap()
        .income_expense_items
        .iter()
        .any(|(_, n, t)| n == "已编辑收支" && t == "expense"));
    service::delete_dictionary_item(&pool, &auth, 13, &id).unwrap();

    service::add_dictionary_item(&pool, &auth, 14, "待编辑模板", "模板内容 A", "").unwrap();
    let id = service::list_dictionaries(&pool)
        .unwrap()
        .notification_templates
        .into_iter()
        .find(|(_, n, _)| n == "待编辑模板")
        .unwrap()
        .0;
    service::update_dictionary_item(&pool, &auth, 14, &id, "已编辑模板", "模板内容 B", "").unwrap();
    assert!(service::list_dictionaries(&pool)
        .unwrap()
        .notification_templates
        .iter()
        .any(|(_, n, c)| n == "已编辑模板" && c == "模板内容 B"));
    service::delete_dictionary_item(&pool, &auth, 14, &id).unwrap();

    service::add_dictionary_item(&pool, &auth, 0, "被引用类别", "", "").unwrap();
    let id = service::list_dictionaries(&pool)
        .unwrap()
        .customer_categories
        .into_iter()
        .find(|(_, n)| n == "被引用类别")
        .unwrap()
        .0;
    let draft = CustomerDraft {
        name: "字典引用客户".into(),
        phone: "13900002222".into(),
        note: String::new(),
        category: "被引用类别".into(),
        level: "普通客户".into(),
        contact_person: String::new(),
        email: String::new(),
        address: String::new(),
    };
    service::save_customer(&pool, &auth, &draft).unwrap();
    assert!(service::delete_dictionary_item(&pool, &auth, 0, &id).is_err());
    assert!(service::delete_dictionary_item(&pool, &auth, 15, "x").is_err());
    assert!(service::update_dictionary_item(&pool, &auth, 15, "x", "y", "", "").is_err());
    let _ = std::fs::remove_file(path);
}

#[test]
fn repair_model_brand_required_and_synced() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);

    let dicts = service::list_dictionaries(&pool).unwrap();
    assert!(!dicts.repair_model_brands.is_empty());
    assert_eq!(
        dicts.repair_model_brands.len(),
        dicts.product_model_brands
            .iter()
            .map(|(_, brand)| brand.as_str())
            .collect::<std::collections::HashSet<_>>()
            .len()
    );

    // 新建品牌（section 16）后，即使还没有机型，品牌字典中也必须可查。
    service::add_dictionary_item(&pool, &auth, 16, "测试品牌A", "", "").unwrap();
    assert!(service::add_dictionary_item(&pool, &auth, 16, "测试品牌A", "", "").is_err());
    service::add_dictionary_item(&pool, &auth, 16, "测试品牌B", "", "").unwrap();
    let dicts = service::list_dictionaries(&pool).unwrap();
    let brand_a_id = dicts
        .repair_model_brands
        .iter()
        .find(|(_, n)| n == "测试品牌A")
        .map(|(id, _)| id.clone())
        .unwrap();
    let brand_b_id = dicts
        .repair_model_brands
        .iter()
        .find(|(_, n)| n == "测试品牌B")
        .map(|(id, _)| id.clone())
        .unwrap();
    assert!(brand_a_id.starts_with("rmb_"));

    // 新增机型时品牌必填且必须存在，不允许再落到无品牌状态。
    assert!(service::add_dictionary_item(&pool, &auth, 8, "无品牌机型", "", "").is_err());
    assert!(service::add_dictionary_item(&pool, &auth, 8, "无效品牌机型", "", "no-such-brand").is_err());

    // 未带品牌前缀时自动补全显示名，models.name 保持短名称。
    service::add_dictionary_item(&pool, &auth, 8, "Mate X9", "", "测试品牌A").unwrap();
    let dicts = service::list_dictionaries(&pool).unwrap();
    let id = dicts
        .product_models
        .iter()
        .find(|(_, n)| n == "测试品牌A Mate X9")
        .map(|(id, _)| id.clone())
        .unwrap();
    assert!(dicts
        .product_model_brands
        .iter()
        .any(|(pid, b)| pid == &id && b == "测试品牌A"));
    let (model_id, brand, short_name): (String, String, String) = {
        let conn = pool.get().unwrap();
        conn.query_row(
            "SELECT id,brand,name FROM models WHERE brand='测试品牌A' AND name='Mate X9'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap()
    };
    assert_eq!(id, format!("pm_{}", model_id));
    assert_eq!(brand, "测试品牌A");
    assert_eq!(short_name, "Mate X9");
    // 同品牌下裸名称与带品牌前缀的名称视为同一机型。
    assert!(service::add_dictionary_item(&pool, &auth, 8, "Mate X9", "", "测试品牌A").is_err());
    assert!(
        service::add_dictionary_item(&pool, &auth, 8, "测试品牌A Mate X9", "", "测试品牌A")
            .is_err()
    );

    // 用户输入已带品牌前缀时不会重复拼成「测试品牌A 测试品牌A ...」。
    service::add_dictionary_item(&pool, &auth, 8, "测试品牌A Mate X10", "", "测试品牌A").unwrap();
    let dicts = service::list_dictionaries(&pool).unwrap();
    assert!(dicts
        .product_models
        .iter()
        .any(|(_, n)| n == "测试品牌A Mate X10"));
    let model_x10: String = {
        let conn = pool.get().unwrap();
        conn.query_row(
            "SELECT id FROM models WHERE brand='测试品牌A' AND name='Mate X10'",
            [],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert!(dicts
        .product_models
        .iter()
        .any(|(id, n)| id == &format!("pm_{}", model_x10) && n == "测试品牌A Mate X10"));

    // 编辑时品牌必填；修改品牌/名称后两张表同步。
    assert!(service::update_dictionary_item(&pool, &auth, 8, &id, "Mate X8", "", "").is_err());
    assert!(
        service::update_dictionary_item(&pool, &auth, 8, &id, "Mate X8", "", "no-such-brand")
            .is_err()
    );
    // 编辑表单回显的是带旧品牌前缀的完整显示名；换品牌后不能把旧前缀带过去。
    service::update_dictionary_item(&pool, &auth, 8, &id, "测试品牌A Mate X9", "", "测试品牌B").unwrap();
    let dicts = service::list_dictionaries(&pool).unwrap();
    assert!(dicts
        .product_models
        .iter()
        .any(|(pid, n)| pid == &id && n == "测试品牌B Mate X9"));
    assert!(dicts
        .product_model_brands
        .iter()
        .any(|(pid, b)| pid == &id && b == "测试品牌B"));
    let (synced_brand, synced_name): (String, String) = {
        let conn = pool.get().unwrap();
        conn.query_row("SELECT brand,name FROM models WHERE id=?1", [&model_id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap()
    };
    assert_eq!(synced_brand, "测试品牌B");
    assert_eq!(synced_name, "Mate X9");

    // 品牌仍有锁定的机型时不可删除。
    assert!(service::delete_dictionary_item(&pool, &auth, 16, &brand_b_id).is_err());
    // 删除机型同时清理关联的 models 记录，随后空品牌可删除。
    service::delete_dictionary_item(&pool, &auth, 8, &id).unwrap();
    assert!(!service::list_dictionaries(&pool)
        .unwrap()
        .product_models
        .iter()
        .any(|(pid, _)| pid == &id));
    {
        let conn = pool.get().unwrap();
        let remaining: i64 = conn
            .query_row("SELECT COUNT(*) FROM models WHERE id=?1", [&model_id], |r| r.get(0))
            .unwrap();
        assert_eq!(remaining, 0);
    }
    service::delete_dictionary_item(&pool, &auth, 16, &brand_b_id).unwrap();

    // 兼容旧版本遗留的孤儿 product_models：编辑选品牌后自动补齐 models 关联。
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO product_models(id,model_name) VALUES('pm_legacy_orphan','孤儿机型')",
            [],
        )
        .unwrap();
    }
    service::update_dictionary_item(&pool, &auth, 8, "pm_legacy_orphan", "孤儿机型Pro", "", "测试品牌A")
        .unwrap();
    let dicts = service::list_dictionaries(&pool).unwrap();
    let migrated_id = dicts
        .product_models
        .iter()
        .find(|(_, n)| n == "测试品牌A 孤儿机型Pro")
        .map(|(pid, _)| pid.clone())
        .unwrap();
    assert!(dicts
        .product_model_brands
        .iter()
        .any(|(pid, b)| pid == &migrated_id && b == "测试品牌A"));
    {
        let conn = pool.get().unwrap();
        let (brand, name): (String, String) = conn
            .query_row(
                "SELECT brand,name FROM models WHERE 'pm_'||id=?1",
                [&migrated_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(brand, "测试品牌A");
        assert_eq!(name, "孤儿机型Pro");
    }

    // 清理测试品牌前先删除挂在品牌A下的机型。
    assert!(service::delete_dictionary_item(&pool, &auth, 16, &brand_a_id).is_err());
    service::delete_dictionary_item(&pool, &auth, 8, &migrated_id).unwrap();
    service::delete_dictionary_item(&pool, &auth, 8, &format!("pm_{}", model_x10)).unwrap();
    service::delete_dictionary_item(&pool, &auth, 16, &brand_a_id).unwrap();
    let dicts = service::list_dictionaries(&pool).unwrap();
    assert!(!dicts.repair_model_brands.iter().any(|(_, n)| n == "测试品牌A" || n == "测试品牌B"));
    let _ = std::fs::remove_file(path);
}

#[test]
fn part_auto_sku_and_compat_resolution() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let draft = PartDraft {
        sku: String::new(),
        barcode: "6901234567892".into(),
        name: "自动编码屏幕".into(),
        category: "屏幕总成".into(),
        brand: "Apple".into(),
        sale_price: 30000,
        min_qty: 1,
        compat_models: vec![
            "Apple iPhone 13".into(),
            "Mate 60".into(),
            "未知型号X".into(),
        ],
        cost_price: 20000,
        specification: "原装".into(),
        initial_stock: 0,
        expiry_date: 90,
        remarks: String::new(),
    };
    service::save_part(&pool, &auth, &draft, None).unwrap();
    let part = service::list_parts(&pool, "自动编码屏幕").unwrap().remove(0);
    assert_eq!(part.sku, "PT00001");
    assert_eq!(part.barcode, "6901234567892");
    assert_eq!(part.category, "屏幕总成");
    assert_eq!(part.brand, "Apple");
    assert!(part.compat.contains("Apple iPhone 13"));
    assert!(part.compat.contains("Huawei Mate 60"));
    assert!(part.compat.contains("未知型号X"));

    let mut draft2 = draft.clone();
    draft2.name = "自动编码电池".into();
    draft2.category = "电池".into();
    draft2.compat_models = vec![];
    assert!(service::save_part(&pool, &auth, &draft2, None).is_err());
    draft2.barcode = "6901234567893".into();
    service::save_part(&pool, &auth, &draft2, None).unwrap();
    let part2 = service::list_parts(&pool, "自动编码电池").unwrap().remove(0);
    assert_eq!(part2.sku, "PT00002");
    assert_eq!(part2.barcode, "6901234567893");

    let mut edit = draft2.clone();
    edit.sku = String::new();
    edit.name = "自动编码电池改".into();
    service::save_part(&pool, &auth, &edit, Some(&part2.id)).unwrap();
    let part2_after = service::list_parts(&pool, "自动编码电池改").unwrap().remove(0);
    assert_eq!(part2_after.sku, "PT00002");
    assert_eq!(part2_after.barcode, "6901234567893");
    let _ = std::fs::remove_file(path);
}

#[test]
fn supplier_management_crud() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let draft = SupplierDraft {
        name: "测试供应商".into(),
        phone: "13800003333".into(),
        contact_person: "张三".into(),
        category: "配件厂商".into(),
        address: "华强北 1 号".into(),
        note: "长期合作".into(),
    };
    let id = service::save_supplier(&pool, &auth, &draft, None).unwrap();
    assert!(service::save_supplier(&pool, &auth, &draft, None).is_err());
    let row = service::list_suppliers(&pool)
        .unwrap()
        .into_iter()
        .find(|s| s.id == id)
        .unwrap();
    assert_eq!(row.name, "测试供应商");
    assert_eq!(row.category, "配件厂商");
    assert_eq!(row.phone, "13800003333");
    assert_eq!(row.contact_person, "张三");
    assert_eq!(row.address, "华强北 1 号");
    assert_eq!(row.note, "长期合作");

    let mut edit = draft.clone();
    edit.name = "测试供应商（改）".into();
    edit.phone = "13900003333".into();
    edit.category = "配件批发商".into();
    service::save_supplier(&pool, &auth, &edit, Some(&id)).unwrap();
    let row = service::list_suppliers(&pool)
        .unwrap()
        .into_iter()
        .find(|s| s.id == id)
        .unwrap();
    assert_eq!(row.name, "测试供应商（改）");
    assert_eq!(row.phone, "13900003333");
    assert_eq!(row.category, "配件批发商");

    let part_draft = PartDraft {
        sku: String::new(),
        barcode: String::new(),
        name: "供应商测试配件".into(),
        category: "其他".into(),
        brand: "其他".into(),
        sale_price: 100,
        min_qty: 0,
        compat_models: vec![],
        cost_price: 50,
        specification: String::new(),
        initial_stock: 0,
        expiry_date: 90,
        remarks: String::new(),
    };
    service::save_part(&pool, &auth, &part_draft, None).unwrap();
    let part_id = service::list_parts(&pool, "供应商测试配件")
        .unwrap()
        .remove(0)
        .id;
    service::create_purchase(
        &pool,
        &auth,
        "测试供应商（改）",
        &[ReceiveLine {
            part_id,
            qty: 1,
            unit_cost: 100,
        }],
    )
    .unwrap();
    assert!(service::delete_supplier(&pool, &auth, &id).is_err());

    let other = SupplierDraft {
        name: "另一家供应商".into(),
        ..draft.clone()
    };
    let other_id = service::save_supplier(&pool, &auth, &other, None).unwrap();
    let mut dup = edit.clone();
    dup.name = "另一家供应商".into();
    assert!(service::save_supplier(&pool, &auth, &dup, Some(&id)).is_err());
    service::delete_supplier(&pool, &auth, &other_id).unwrap();
    let free_id = service::save_supplier(
        &pool,
        &auth,
        &SupplierDraft {
            name: "可删除供应商".into(),
            phone: String::new(),
            contact_person: String::new(),
            category: "其他".into(),
            address: String::new(),
            note: String::new(),
        },
        None,
    )
    .unwrap();
    service::delete_supplier(&pool, &auth, &free_id).unwrap();
    assert!(!service::list_suppliers(&pool)
        .unwrap()
        .iter()
        .any(|s| s.id == free_id));
    let _ = std::fs::remove_file(path);
}

#[test]
fn customer_update_and_delete() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let draft = CustomerDraft {
        name: "客户甲".into(),
        phone: "13811110000".into(),
        note: String::new(),
        category: "个人客户".into(),
        level: "普通客户".into(),
        contact_person: String::new(),
        email: String::new(),
        address: String::new(),
    };
    service::save_customer(&pool, &auth, &draft).unwrap();
    let cust = service::list_customers(&pool, "13811110000")
        .unwrap()
        .remove(0);
    let mut edit = draft.clone();
    edit.name = "客户甲改".into();
    edit.phone = "13811110001".into();
    edit.category = "企业客户".into();
    edit.contact_person = "李四".into();
    service::update_customer(&pool, &auth, &cust.id, &edit).unwrap();
    let after = service::list_customers(&pool, "13811110001")
        .unwrap()
        .remove(0);
    assert_eq!(after.id, cust.id);
    assert_eq!(after.name, "客户甲改");
    assert_eq!(after.category, "企业客户");
    assert_eq!(after.contact_person, "李四");
    assert!(service::list_customers(&pool, "13811110000")
        .unwrap()
        .is_empty());

    let mut draft2 = draft.clone();
    draft2.phone = "13811110002".into();
    service::save_customer(&pool, &auth, &draft2).unwrap();
    let mut dup = edit.clone();
    dup.phone = "13811110002".into();
    assert!(service::update_customer(&pool, &auth, &cust.id, &dup).is_err());
    service::delete_customer(&pool, &auth, &cust.id).unwrap();

    let mut free = draft.clone();
    free.name = "可删除客户".into();
    free.phone = "13811110003".into();
    service::save_customer(&pool, &auth, &free).unwrap();
    let free_row = service::list_customers(&pool, "13811110003")
        .unwrap()
        .remove(0);
    // 无业务引用时应先验证可更新、再删除
    let model = service::list_models(&pool)
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    let repair = RepairDraft {
        customer_name: "可删除客户".into(),
        phone: "13811110003".into(),
        model_id: model.id,
        imei: "IMEI-CUST-1".into(),
        fault_desc: "屏幕损坏".into(),
    };
    service::create_repair(&pool, &auth, &repair).unwrap();
    assert!(service::delete_customer(&pool, &auth, &free_row.id).is_err());

    let mut no_ref = draft.clone();
    no_ref.name = "无单据客户".into();
    no_ref.phone = "13811110004".into();
    service::save_customer(&pool, &auth, &no_ref).unwrap();
    let no_ref_row = service::list_customers(&pool, "13811110004")
        .unwrap()
        .remove(0);
    service::delete_customer(&pool, &auth, &no_ref_row.id).unwrap();
    assert!(service::list_customers(&pool, "13811110004")
        .unwrap()
        .is_empty());
    let _ = std::fs::remove_file(path);
}

#[test]
fn replace_consumed_part_updates_stock_and_cost() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let model = service::list_models(&pool)
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    let make_part = |sku: &str, name: &str, cost: i64| {
        let draft = PartDraft {
            sku: sku.into(),
            barcode: String::new(),
            name: name.into(),
            category: "配件".into(),
            brand: "Apple".into(),
            sale_price: 15000,
            min_qty: 1,
            compat_models: vec![model.id.clone()],
            cost_price: 0,
            specification: String::new(),
            initial_stock: 0,
            expiry_date: 90,
            remarks: String::new(),
        };
        service::save_part(&pool, &auth, &draft, None).unwrap();
        let id = service::list_parts(&pool, sku).unwrap().remove(0).id;
        let po = service::create_purchase(
            &pool,
            &auth,
            "修改领料供应商",
            &[ReceiveLine {
                part_id: id.clone(),
                qty: 5,
                unit_cost: cost,
            }],
        )
        .unwrap();
        service::receive_purchase(
            &pool,
            &auth,
            &po,
            &[ReceiveLine {
                part_id: id.clone(),
                qty: 5,
                unit_cost: cost,
            }],
        )
        .unwrap();
        id
    };
    let part_a = make_part("REPL-001", "旧配件", 8000);
    let part_b = make_part("REPL-002", "新配件", 5000);
    let draft = RepairDraft {
        customer_name: "修改领料客户".into(),
        phone: "13800000201".into(),
        model_id: model.id,
        imei: "IMEI-REPL-001".into(),
        fault_desc: "更换配件".into(),
    };
    let order = service::create_repair(&pool, &auth, &draft).unwrap();
    service::start_inspect(&pool, &auth, &order).unwrap();
    service::set_quote(
        &pool,
        &auth,
        &order,
        &[QuoteItem {
            part_id: Some(part_a.clone()),
            name: "旧配件".into(),
            qty: 2,
            unit_price: 30000,
            is_labor: false,
        }],
    )
    .unwrap();
    service::confirm_quote(&pool, &auth, &order).unwrap();
    service::consume_parts(
        &pool,
        &auth,
        &order,
        &[ConsumeItem {
            part_id: part_a.clone(),
            name: "旧配件".into(),
            qty: 2,
            charge_type: ChargeType::Normal,
        }],
    )
    .unwrap();
    let detail = service::repair_detail(&pool, &auth, &order).unwrap();
    assert_eq!(detail.parts_cost, 16000);
    let usage_id = detail.usage_details[0].id.clone();

    // 换成另一种配件：旧配件回库、新配件出库
    service::replace_consumed_part(
        &pool,
        &auth,
        &order,
        &usage_id,
        &ConsumeItem {
            part_id: part_b.clone(),
            name: "新配件".into(),
            qty: 2,
            charge_type: ChargeType::Normal,
        },
    )
    .unwrap();
    let detail = service::repair_detail(&pool, &auth, &order).unwrap();
    assert_eq!(detail.parts_cost, 10000);
    assert_eq!(detail.usage_details.len(), 1);
    assert_eq!(detail.usage_details[0].part_id.as_deref(), Some(part_b.as_str()));
    assert_eq!(detail.usage_details[0].qty, 2);
    assert_eq!(service::list_parts(&pool, "REPL-001").unwrap()[0].qty, 5);
    assert_eq!(service::list_parts(&pool, "REPL-002").unwrap()[0].qty, 3);

    // 同配件改数量：旧领料 2 件先退回，可改领 4 件
    service::replace_consumed_part(
        &pool,
        &auth,
        &order,
        &usage_id,
        &ConsumeItem {
            part_id: part_b.clone(),
            name: "新配件".into(),
            qty: 4,
            charge_type: ChargeType::Normal,
        },
    )
    .unwrap();
    let detail = service::repair_detail(&pool, &auth, &order).unwrap();
    assert_eq!(detail.parts_cost, 20000);
    assert_eq!(service::list_parts(&pool, "REPL-002").unwrap()[0].qty, 1);

    // 库存不足时失败且事务回滚，原领料保持不变
    assert!(service::replace_consumed_part(
        &pool,
        &auth,
        &order,
        &usage_id,
        &ConsumeItem {
            part_id: part_b.clone(),
            name: "新配件".into(),
            qty: 99,
            charge_type: ChargeType::Normal,
        },
    )
    .is_err());
    let detail = service::repair_detail(&pool, &auth, &order).unwrap();
    assert_eq!(detail.parts_cost, 20000);
    assert_eq!(detail.usage_details[0].part_id.as_deref(), Some(part_b.as_str()));
    assert_eq!(service::list_parts(&pool, "REPL-002").unwrap()[0].qty, 1);
    let _ = std::fs::remove_file(path);
}

#[test]
fn demo_data_and_selective_clear_flow() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    assert_eq!(service::business_data_count(&pool).unwrap(), 0);

    service::load_demo_data(&pool, &auth).unwrap();
    assert!(service::business_data_count(&pool).unwrap() > 0);
    assert_eq!(service::list_customers(&pool, "").unwrap().len(), 3);
    assert_eq!(service::list_suppliers(&pool).unwrap().len(), 2);
    assert_eq!(service::list_parts(&pool, "").unwrap().len(), 4);
    assert_eq!(service::list_purchases(&pool, &auth).unwrap().len(), 1);
    assert_eq!(service::list_sales(&pool, &auth).unwrap().len(), 1);
    let repairs = service::list_repairs(&pool, &auth, "", None).unwrap();
    assert_eq!(repairs.len(), 3);
    assert_eq!(
        repairs
            .iter()
            .filter(|r| r.status == RepairStatus::Done)
            .count(),
        1
    );
    assert_eq!(
        repairs
            .iter()
            .filter(|r| r.status == RepairStatus::Ready)
            .count(),
        1
    );
    assert_eq!(
        repairs
            .iter()
            .filter(|r| r.status == RepairStatus::Repairing)
            .count(),
        1
    );
    let recycles = service::list_recycle_orders(&pool, &auth).unwrap();
    assert_eq!(recycles.len(), 1);
    assert_eq!(recycles[0].total(), 6000);
    assert_eq!(recycles[0].status, "normal");
    let expenses = service::list_income_expenses(&pool, &auth).unwrap();
    assert_eq!(expenses.len(), 3);
    assert_eq!(expenses.iter().filter(|e| e.kind == "income").count(), 1);
    assert_eq!(expenses.iter().filter(|e| e.kind == "expense").count(), 2);

    // 已有业务数据时不能再次载入演示数据。
    assert!(service::load_demo_data(&pool, &auth).is_err());

    // 空范围会被拒绝。
    assert!(service::clear_business_data(&pool, &auth, &ClearDataScope::default()).is_err());
    // 单独清客户时存在业务引用，必须拒绝。
    assert!(service::clear_business_data(
        &pool,
        &auth,
        &ClearDataScope {
            customers: true,
            ..Default::default()
        }
    )
    .is_err());
    // 单独清库存时存在维修/采购引用，必须拒绝。
    assert!(service::clear_business_data(
        &pool,
        &auth,
        &ClearDataScope {
            inventory: true,
            ..Default::default()
        }
    )
    .is_err());

    // 只清回收单：回收单与对应的回收支出消失，其它数据全部保留。
    let backup = service::clear_business_data(
        &pool,
        &auth,
        &ClearDataScope {
            recycles: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(path
        .parent()
        .unwrap()
        .join("backups")
        .join(&backup)
        .exists());
    assert!(service::list_recycle_orders(&pool, &auth).unwrap().is_empty());
    assert_eq!(service::list_income_expenses(&pool, &auth).unwrap().len(), 2);
    assert_eq!(service::list_repairs(&pool, &auth, "", None).unwrap().len(), 3);
    assert_eq!(service::list_parts(&pool, "").unwrap().len(), 4);

    // 再清收支流水：只影响手工收支，维修/销售/采购/库存均保持不变。
    service::clear_business_data(
        &pool,
        &auth,
        &ClearDataScope {
            finance: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(service::list_income_expenses(&pool, &auth).unwrap().is_empty());
    assert_eq!(service::list_purchases(&pool, &auth).unwrap().len(), 1);
    assert_eq!(service::list_sales(&pool, &auth).unwrap().len(), 1);
    assert_eq!(service::list_repairs(&pool, &auth, "", None).unwrap().len(), 3);
    assert_eq!(service::list_parts(&pool, "").unwrap().len(), 4);

    // 全选后业务数据归零，之后可以重新载入演示数据。
    service::clear_business_data(&pool, &auth, &ClearDataScope::all()).unwrap();
    assert_eq!(service::business_data_count(&pool).unwrap(), 0);
    service::load_demo_data(&pool, &auth).unwrap();
    assert_eq!(service::list_customers(&pool, "").unwrap().len(), 3);
    assert_eq!(service::list_repairs(&pool, &auth, "", None).unwrap().len(), 3);
    assert_eq!(service::list_income_expenses(&pool, &auth).unwrap().len(), 3);

    // 清空维修数据时，除数据库记录外，也要清理受管的过程照片目录。
    let repairs = service::list_repairs(&pool, &auth, "", None).unwrap();
    let repair_id = repairs[0].id.clone();
    let png: &[u8] = &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];
    service::add_repair_attachment(
        &pool,
        &auth,
        &repair_id,
        AttachmentStage::RepairProcess,
        "clear.png",
        png,
        "",
    )
    .unwrap();
    let attached_dir = path
        .parent()
        .unwrap()
        .join("attachments")
        .join("repair")
        .join(&repair_id);
    assert!(attached_dir.is_dir());
    // 只清维修工单：记录与受管附件目录一并清理，其他业务数据保留。
    service::clear_business_data(
        &pool,
        &auth,
        &ClearDataScope {
            repairs: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!attached_dir.exists());
    assert!(service::list_repairs(&pool, &auth, "", None).unwrap().is_empty());
    assert_eq!(service::list_customers(&pool, "").unwrap().len(), 3);
    assert_eq!(service::list_parts(&pool, "").unwrap().len(), 4);

    let _ = std::fs::remove_file(path);
}

#[test]
fn print_documents_render_business_data_and_store_header() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let logo_path = path.with_extension("logo.png");
    std::fs::write(&logo_path, include_bytes!("../assets/icon.png")).unwrap();
    let settings = StoreSettings {
        store_name: "打印<门店>&\"".into(),
        warranty_days: 90,
        warranty_terms: "非人为损坏保修 90 天".into(),
        store_phone: "0755-1234567".into(),
        store_address: "深圳市测试路 8 号".into(),
        store_logo: logo_path.display().to_string(),
        paper_width: 58,
    };
    service::save_settings(&pool, &auth, &settings).unwrap();
    let loaded = service::load_settings(&pool).unwrap();
    assert_eq!(loaded.store_phone, "0755-1234567");
    assert_eq!(loaded.store_address, "深圳市测试路 8 号");
    assert_eq!(loaded.paper_width, 58);
    assert_eq!(loaded.store_logo, logo_path.display().to_string());

    let part = add_part(&pool, &auth, "PRN-001", 32000);
    stock_in(&pool, &auth, &part, 5, 10000);
    let model = service::list_models(&pool).unwrap().remove(0);
    let order = service::create_repair(
        &pool,
        &auth,
        &RepairDraft {
            customer_name: "王<先生>".into(),
            phone: "13800000009".into(),
            model_id: model.id,
            imei: "IMEI-PRINT-001".into(),
            fault_desc: "屏幕<碎裂>&闪烁".into(),
        },
    )
    .unwrap();
    service::start_inspect(&pool, &auth, &order).unwrap();
    service::set_quote(
        &pool,
        &auth,
        &order,
        &[
            QuoteItem {
                part_id: Some(part.clone()),
                name: "打印测试屏幕".into(),
                qty: 1,
                unit_price: 32000,
                is_labor: false,
            },
            QuoteItem {
                part_id: None,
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
            part_id: part.clone(),
            name: "打印测试屏幕".into(),
            qty: 1,
            charge_type: ChargeType::Normal,
        }],
    )
    .unwrap();
    service::finish_repair(&pool, &auth, &order, 38000).unwrap();
    service::pay_repair(&pool, &auth, &order, 38000, PaymentMethod::Cash).unwrap();
    complete_inspection(&pool, &auth, &order);
    service::pickup_repair(&pool, &auth, &order).unwrap();

    let intake = fixstock::print::prepare_print(
        &pool,
        &auth,
        &loaded,
        &PrintDocument::RepairIntake(order.clone()),
    )
    .unwrap();
    let intake_html = std::fs::read_to_string(&intake.path).unwrap();
    assert!(intake.path.contains("repair-intake-"));
    assert!(intake_html.contains("维修接机单"));
    assert!(intake_html.contains("打印&lt;门店&gt;&amp;&quot;"));
    assert!(intake_html.contains("0755-1234567"));
    assert!(intake_html.contains("IMEI-PRINT-001"));
    assert!(intake_html.contains("屏幕&lt;碎裂&gt;&amp;闪烁"));
    assert!(intake_html.contains("data:image/png;base64,"));
    assert!(!intake_html.contains("<script>alert"));

    let quote = fixstock::print::prepare_print(
        &pool,
        &auth,
        &loaded,
        &PrintDocument::RepairQuote(order.clone()),
    )
    .unwrap();
    let quote_html = std::fs::read_to_string(&quote.path).unwrap();
    assert!(quote_html.contains("维修报价单"));
    assert!(quote_html.contains("打印测试屏幕"));
    assert!(quote_html.contains("¥380.00"));
    assert!(quote_html.contains("客户确认签字"));
    assert!(quote_html.contains("非人为损坏保修 90 天"));

    let pickup = fixstock::print::prepare_print(
        &pool,
        &auth,
        &loaded,
        &PrintDocument::RepairPickup(order.clone()),
    )
    .unwrap();
    let pickup_html = std::fs::read_to_string(&pickup.path).unwrap();
    assert!(pickup_html.contains("维修取机单 / 质保凭证"));
    assert!(pickup_html.contains("质保有效期至"));
    assert!(pickup_html.contains("非人为损坏保修 90 天"));
    assert!(pickup_html.contains("待收余额"));
    assert!(pickup_html.contains("¥0.00"));

    let sale = service::create_sale(
        &pool,
        &auth,
        &[SaleItem {
            part_id: part.clone(),
            name: "打印测试屏幕".into(),
            qty: 1,
            unit_price: 32000,
        }],
        PaymentMethod::Wechat,
        30000,
        2000,
        None,
    )
    .unwrap();
    let receipt = fixstock::print::prepare_print(
        &pool,
        &auth,
        &loaded,
        &PrintDocument::SaleReceipt(sale),
    )
    .unwrap();
    let receipt_html = std::fs::read_to_string(&receipt.path).unwrap();
    assert!(receipt_html.contains("零售收据"));
    assert!(receipt_html.contains("58mm auto"));
    assert!(receipt_html.contains("打印测试屏幕"));
    assert!(receipt_html.contains("¥300.00"));
    assert!(receipt_html.contains("优惠"));
    assert!(receipt_html.contains("微信"));
    assert!(receipt_html.contains("class=\"sale-item\""));
    assert!(receipt_html.contains("class=\"store-meta thermal-meta\""));
    assert!(receipt_html.contains("电话：0755-1234567<br/>地址：深圳市测试路 8 号"));

    // 销售小票属于收款查询权限，技师不应生成。
    let tech = AuthContext {
        user_id: auth.user_id.clone(),
        username: auth.username.clone(),
        role: Role::Technician,
    };
    let sale_id = service::list_sales(&pool, &auth).unwrap().remove(0).id;
    // 纸张偏好也支持 80mm 热敏纸。
    let mut wide = loaded.clone();
    wide.paper_width = 80;
    let receipt80 = fixstock::print::prepare_print(
        &pool,
        &auth,
        &wide,
        &PrintDocument::SaleReceipt(sale_id.clone()),
    )
    .unwrap();
    let receipt80_html = std::fs::read_to_string(&receipt80.path).unwrap();
    assert!(receipt80_html.contains("80mm auto"));
    assert!(receipt80_html.contains("width: 74mm"));
    assert!(receipt80_html.contains("class=\"sale-item\""));
    for html in [&intake_html, &quote_html, &pickup_html, &receipt_html, &receipt80_html] {
        assert!(!html.contains("¥¥"), "打印票据不应出现重复的人民币符号");
    }
    assert!(fixstock::print::prepare_print(
        &pool,
        &tech,
        &loaded,
        &PrintDocument::SaleReceipt(sale_id),
    )
    .is_err());

    // 应用内预览与 HTML 同源同数据：A4/热敏标记、字段、明细表、汇总都能直接渲染。
    assert_eq!(intake.preview.title, "维修接机单");
    assert!(!intake.preview.thermal);
    assert_eq!(intake.preview.store_phone, "0755-1234567");
    assert_eq!(intake.preview.store_address, "深圳市测试路 8 号");
    assert!(intake
        .preview
        .fields
        .iter()
        .any(|(k, v)| k == "状态" && v == "已完成"));
    assert!(intake
        .preview
        .fields
        .iter()
        .any(|(k, v)| k == "客户姓名" && v == "王<先生>"));
    assert!(intake.preview.signatures.contains(&"客户签字".to_string()));
    assert_eq!(quote.preview.title, "维修报价单");
    assert!(!quote.preview.thermal);
    // 报价明细：打印测试屏幕 380.00 + 工时费 60.00（历史 set_quote 兼容入口）。
    assert_eq!(quote.preview.tables.len(), 1);
    assert_eq!(quote.preview.tables[0].rows.len(), 2);
    assert_eq!(quote.preview.summary.last().unwrap().1, "¥380.00");
    assert_eq!(pickup.preview.title, "维修取机单 / 质保凭证");
    assert!(pickup
        .preview
        .summary
        .iter()
        .any(|(k, v, _)| k == "待收余额" && v == "¥0.00"));
    assert!(pickup
        .preview
        .notes
        .iter()
        .any(|n| n.contains("质保有效期至")));
    assert_eq!(receipt.preview.title, "零售收据");
    assert!(receipt.preview.thermal);
    assert_eq!(receipt.preview.tables[0].rows.len(), 1);
    assert_eq!(receipt.preview.tables[0].rows[0][0], "打印测试屏幕");
    assert_eq!(receipt.preview.tables[0].rows[0][3], "¥320.00");
    assert_eq!(receipt.preview.summary.last().unwrap().1, "¥300.00");
    assert_eq!(receipt80.preview.title, "零售收据");
    assert!(receipt80.preview.thermal);

    // 所有打印文件都落在当前数据库旁的 prints 目录，而不是软件安装目录。
    for ready in [&intake, &quote, &pickup, &receipt, &receipt80] {
        assert_eq!(
            std::path::Path::new(&ready.path).parent().unwrap(),
            path.parent().unwrap().join("prints")
        );
        let _ = std::fs::remove_file(&ready.path);
    }
    let _ = std::fs::remove_file(logo_path);
    let _ = std::fs::remove_file(path);
}

#[test]
fn quote_discount_and_warranty_free_flow() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let part = add_part(&pool, &auth, "DISC-001", 32000);
    stock_in(&pool, &auth, &part, 5, 10000);
    let model = service::list_models(&pool).unwrap().remove(0);
    let order = service::create_repair(
        &pool,
        &auth,
        &RepairDraft {
            customer_name: "折扣客户".into(),
            phone: "13800000011".into(),
            model_id: model.id.clone(),
            imei: "IMEI-DISC-001".into(),
            fault_desc: "屏幕碎裂".into(),
        },
    )
    .unwrap();
    service::start_inspect(&pool, &auth, &order).unwrap();
    let items = vec![
        QuoteItem {
            part_id: Some(part.clone()),
            name: "折扣测试屏幕".into(),
            qty: 1,
            unit_price: 32000,
            is_labor: false,
        },
        QuoteItem {
            part_id: None,
            name: "工时费".into(),
            qty: 2,
            unit_price: 5000,
            is_labor: true,
        },
    ];
    // 原价 420；行优惠 20；整单优惠 30；应收 370。
    service::set_quote_discounted(&pool, &auth, &order, &items, &[2000, 0], 3000).unwrap();
    let detail = service::repair_detail(&pool, &auth, &order).unwrap();
    assert_eq!(detail.quoted_fee, 37000);
    assert_eq!(detail.quote_discount, 3000);
    assert_eq!(detail.quote[0].5, 2000);
    assert_eq!(detail.quote[1].5, 0);
    assert!(!detail.warranty_free);
    // 超过折后小计或负数优惠在服务层也必须拒绝，且原报价不变。
    assert!(service::set_quote_discounted(&pool, &auth, &order, &items, &[0, 0], 999999).is_err());
    assert!(service::set_quote_discounted(&pool, &auth, &order, &items, &[32001, 0], 0).is_err());
    assert!(service::set_quote_discounted(&pool, &auth, &order, &items, &[0, 0], -1).is_err());
    assert_eq!(service::repair_detail(&pool, &auth, &order).unwrap().quoted_fee, 37000);
    // 列表在待确认报价阶段也显示折后金额，而不是原价或 0。
    let row = service::list_repairs(&pool, &auth, "", None)
        .unwrap()
        .into_iter()
        .find(|r| r.id == order)
        .unwrap();
    assert_eq!(row.display_fee(), 37000);
    // 打印 HTML 与原生预览都包含优惠信息及折后应收。
    let loaded = service::load_settings(&pool).unwrap();
    let quote = fixstock::print::prepare_print(
        &pool,
        &auth,
        &loaded,
        &PrintDocument::RepairQuote(order.clone()),
    )
    .unwrap();
    let html = std::fs::read_to_string(&quote.path).unwrap();
    assert!(html.contains("明细优惠") && html.contains("-¥20.00"));
    assert!(html.contains("整单优惠") && html.contains("-¥30.00"));
    assert!(html.contains("¥370.00"));
    assert!(quote
        .preview
        .summary
        .iter()
        .any(|(k, v, _)| k == "明细优惠" && v == "-¥20.00"));
    assert!(quote
        .preview
        .summary
        .iter()
        .any(|(k, v, _)| k == "整单优惠" && v == "-¥30.00"));
    assert_eq!(quote.preview.summary.last().unwrap().1, "¥370.00");
    let _ = std::fs::remove_file(&quote.path);

    // 改价前已收定金不能超过折后应收。
    let deposit_order = service::create_repair(
        &pool,
        &auth,
        &RepairDraft {
            customer_name: "定金客户".into(),
            phone: "13800000012".into(),
            model_id: model.id.clone(),
            imei: "IMEI-DISC-002".into(),
            fault_desc: "电池鼓包".into(),
        },
    )
    .unwrap();
    service::start_inspect(&pool, &auth, &deposit_order).unwrap();
    service::add_deposit(&pool, &auth, &deposit_order, 10000, PaymentMethod::Wechat).unwrap();
    let cheap = vec![QuoteItem {
        part_id: None,
        name: "工时费".into(),
        qty: 1,
        unit_price: 5000,
        is_labor: true,
    }];
    assert!(service::set_quote_discounted(&pool, &auth, &deposit_order, &cheap, &[0], 0).is_err());
    let valid = vec![QuoteItem {
        part_id: None,
        name: "工时费".into(),
        qty: 1,
        unit_price: 20000,
        is_labor: true,
    }];
    service::set_quote_discounted(&pool, &auth, &deposit_order, &valid, &[0], 0).unwrap();
    assert_eq!(service::repair_detail(&pool, &auth, &deposit_order).unwrap().quoted_fee, 20000);

    service::confirm_quote(&pool, &auth, &order).unwrap();
    service::finish_repair(&pool, &auth, &order, 37000).unwrap();
    service::pay_repair(&pool, &auth, &order, 37000, PaymentMethod::Cash).unwrap();
    complete_inspection(&pool, &auth, &order);
    service::pickup_repair(&pool, &auth, &order).unwrap();
    let done = service::repair_detail(&pool, &auth, &order).unwrap();
    assert!(done.warranty_end.is_some());
    let original_no = done.order_no.clone();

    // 同一设备在质保期内再次报修：自动关联原工单/质保，报价与完工应收均强制为 0。
    let warranty_order = service::create_repair(
        &pool,
        &auth,
        &RepairDraft {
            customer_name: "折扣客户".into(),
            phone: "13800000011".into(),
            model_id: model.id.clone(),
            imei: "IMEI-DISC-001".into(),
            fault_desc: "质保期内返修".into(),
        },
    )
    .unwrap();
    let wd = service::repair_detail(&pool, &auth, &warranty_order).unwrap();
    assert!(wd.warranty_free);
    assert_eq!(wd.parent_order_no.as_deref(), Some(original_no.as_str()));
    assert_eq!(wd.quoted_fee, 0);
    assert_eq!(wd.paid, 0);
    assert!(service::add_deposit(&pool, &auth, &warranty_order, 1000, PaymentMethod::Cash).is_err());
    service::start_inspect(&pool, &auth, &warranty_order).unwrap();
    let labor = vec![QuoteItem {
        part_id: None,
        name: "返修工时费".into(),
        qty: 1,
        unit_price: 5000,
        is_labor: true,
    }];
    service::set_quote_discounted(&pool, &auth, &warranty_order, &labor, &[0], 0).unwrap();
    let wq = service::repair_detail(&pool, &auth, &warranty_order).unwrap();
    assert!(wq.warranty_free);
    assert_eq!(wq.quoted_fee, 0);
    assert_eq!(wq.quote_discount, 5000);
    assert_eq!(wq.quote[0].5, 0);
    // 质保返修报价单明确显示原工单与免单提示。
    let free_quote = fixstock::print::prepare_print(
        &pool,
        &auth,
        &loaded,
        &PrintDocument::RepairQuote(warranty_order.clone()),
    )
    .unwrap();
    let free_html = std::fs::read_to_string(&free_quote.path).unwrap();
    assert!(free_html.contains("质保期内返修免单"));
    assert!(free_html.contains(&original_no));
    assert!(free_quote
        .preview
        .notes
        .iter()
        .any(|n| n.contains("质保期内返修免单") && n.contains(&original_no)));
    let _ = std::fs::remove_file(&free_quote.path);
    service::confirm_quote(&pool, &auth, &warranty_order).unwrap();
    // 即使完工时手工填入金额，服务层仍强制 0。
    service::finish_repair(&pool, &auth, &warranty_order, 50000).unwrap();
    let wf = service::repair_detail(&pool, &auth, &warranty_order).unwrap();
    assert_eq!(wf.final_fee, 0);
    assert_eq!(wf.paid, 0);
    assert!(service::pay_repair(&pool, &auth, &warranty_order, 100, PaymentMethod::Cash).is_err());
    complete_inspection(&pool, &auth, &warranty_order);
    service::pickup_repair(&pool, &auth, &warranty_order).unwrap();
    assert_eq!(
        service::repair_detail(&pool, &auth, &warranty_order).unwrap().status,
        RepairStatus::Done
    );
    let _ = std::fs::remove_file(path);
}

#[test]
fn mixed_payments_shift_close_and_purchase_payable() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let part = add_part(&pool, &auth, "MIX-001", 2500);
    let po = stock_in(&pool, &auth, &part, 5, 1000);
    let rows = service::list_purchases(&pool, &auth).unwrap();
    let row = rows.iter().find(|x| x.id == po).unwrap();
    assert_eq!(row.unpaid_amount, 5000);
    service::pay_purchase(&pool, &auth, &row.id, 3000, PaymentMethod::Cash, "首付").unwrap();
    let rows = service::list_purchases(&pool, &auth).unwrap();
    let row = rows.iter().find(|x| x.id == po).unwrap();
    assert_eq!(row.paid_amount, 3000);
    assert_eq!(row.unpaid_amount, 2000);
    assert!(service::pay_purchase(&pool, &auth, &row.id, 3000, PaymentMethod::Cash, "超付").is_err());

    let shift_id = service::open_shift(&pool, &auth, 10000).unwrap();
    assert!(service::open_shift(&pool, &auth, 0).is_err());
    let item = SaleItem { part_id: part.clone(), name: "混合支付配件".into(), qty: 1, unit_price: 2500 };
    let sale = service::create_sale_mixed(&pool, &auth, &[item.clone()],
        &[(PaymentMethod::Wechat, 1000), (PaymentMethod::Alipay, 1500)], 0, None).unwrap();
    let shift = service::current_shift(&pool).unwrap().unwrap();
    assert_eq!(shift.id, shift_id);
    assert_eq!(shift.total_inflow, 2500);
    assert_eq!(shift.expected_cash, 10000);
    assert_eq!(shift.methods.len(), 2);
    assert!(service::close_shift(&pool, &auth, 10000, "盘点一致").unwrap().cash_diff == 0);
    assert!(service::current_shift(&pool).unwrap().is_none());
    assert_eq!(service::list_shifts(&pool).unwrap().len(), 1);
    let _ = sale;

    service::open_shift(&pool, &auth, 0).unwrap();
    let sale2 = service::create_sale_mixed(&pool, &auth, &[item],
        &[(PaymentMethod::Cash, 1000), (PaymentMethod::Wechat, 1500)], 0, None).unwrap();
    let detail = service::sale_detail(&pool, &auth, &sale2).unwrap();
    let line = detail.items.first().unwrap();
    service::return_sale_auto(&pool, &auth, &sale2, &[(line.id.clone(), 1)]).unwrap();
    let conn = pool.get().unwrap();
    let (refund_total, refund_kinds): (Cents, i64) = conn.query_row(
        "SELECT COALESCE(SUM(amount),0), COUNT(*) FROM payments WHERE ref_type='sale' AND ref_id=?1 AND kind='refund'",
        [&sale2], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(refund_total, 2500);
    assert_eq!(refund_kinds, 2);
    let _ = std::fs::remove_file(path);
}

fn make_ready_order(pool: &SqlitePool, auth: &AuthContext, imei: &str, fee: Cents) -> String {
    let model = service::list_models(pool).unwrap().remove(0);
    let draft = RepairDraft {
        customer_name: "留痕测试客户".into(),
        phone: "13800001111".into(),
        model_id: model.id,
        imei: imei.into(),
        fault_desc: "过程留痕与验机测试".into(),
    };
    let id = service::create_repair(pool, auth, &draft).unwrap();
    service::start_inspect(pool, auth, &id).unwrap();
    service::set_quote(
        pool,
        auth,
        &id,
        &[QuoteItem {
            part_id: None,
            name: "工时费".into(),
            qty: 1,
            unit_price: fee,
            is_labor: true,
        }],
    )
    .unwrap();
    service::confirm_quote(pool, auth, &id).unwrap();
    service::finish_repair(pool, auth, &id, fee).unwrap();
    id
}

#[test]
fn repair_traceability_attachments_validation_preview_delete_and_restart() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let order = make_ready_order(&pool, &auth, "TRACE-ATT-001", 0);
    let png: &[u8] = &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];
    let jpg: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 4, 5, 6];
    let webp: &[u8] = b"RIFF\x10\x00\x00\x00WEBPVP8 1234";

    for (stage, name, bytes, note) in [
        (AttachmentStage::IntakeAppearance, "intake.png", png, "接机外观"),
        (AttachmentStage::FaultDisassembly, "fault.jpg", jpg, "拆机划痕"),
        (AttachmentStage::RepairProcess, "repair.webp", webp, "更换屏幕"),
        (AttachmentStage::CompletionHandover, "final.png", png, "完工交机"),
    ] {
        service::add_repair_attachment(&pool, &auth, &order, stage, name, bytes, note).unwrap();
    }
    let list = service::list_repair_attachments(&pool, &auth, &order).unwrap();
    assert_eq!(list.len(), 4);
    assert_eq!(list[0].stage, AttachmentStage::IntakeAppearance);
    assert!(list
        .iter()
        .all(|a| a.rel_path.starts_with(&format!("attachments/repair/{order}/")) && !a.rel_path.starts_with('/')));
    assert!(list.iter().any(|a| a.stage == AttachmentStage::CompletionHandover && a.note == "完工交机"));

    // 非法类型、伪造扩展名、空文件、超限文件均拒绝且无残留。
    assert!(service::add_repair_attachment(&pool, &auth, &order, AttachmentStage::RepairProcess, "a.gif", png, "").is_err());
    assert!(service::add_repair_attachment(&pool, &auth, &order, AttachmentStage::RepairProcess, "fake.png", jpg, "").is_err());
    assert!(service::add_repair_attachment(&pool, &auth, &order, AttachmentStage::RepairProcess, "empty.png", &[], "").is_err());
    let mut huge = vec![0u8; MAX_ATTACHMENT_BYTES + 1];
    huge[..8].copy_from_slice(&png[..8]);
    assert!(service::add_repair_attachment(&pool, &auth, &order, AttachmentStage::RepairProcess, "huge.png", &huge, "").is_err());
    assert_eq!(service::list_repair_attachments(&pool, &auth, &order).unwrap().len(), 4);

    // 预览写审计，返回受控路径；重启后仍可读取。
    let first = list[0].clone();
    let preview_path = service::preview_repair_attachment(&pool, &auth, &order, &first.id).unwrap();
    assert!(preview_path.is_file());
    // 原生预览复用受控路径校验，并返回展示所需的附件资料。
    let native = service::repair_attachment_preview(&pool, &auth, &order, &first.id).unwrap();
    assert_eq!(native.attachment_id, first.id);
    assert_eq!(native.original_name, "intake.png");
    assert_eq!(native.mime_type, "image/png");
    assert_eq!(native.stage, AttachmentStage::IntakeAppearance);
    assert_eq!(native.size_bytes, png.len() as i64);
    assert_eq!(native.path, preview_path.to_string_lossy());
    let other_order = make_ready_order(&pool, &auth, "TRACE-ATT-002", 0);
    assert!(service::preview_repair_attachment(&pool, &auth, &other_order, &first.id).is_err());
    assert!(service::repair_attachment_preview(&pool, &auth, &other_order, &first.id).is_err());
    assert!(service::delete_repair_attachment(&pool, &auth, &other_order, &first.id).is_err());

    // 权限：非工程师/管理员不可维护；仅管理员可删除附件。
    let clerk = AuthContext {
        user_id: auth.user_id.clone(),
        username: "clerk".into(),
        role: Role::Clerk,
    };
    assert!(service::add_repair_attachment(&pool, &clerk, &order, AttachmentStage::RepairProcess, "c.png", png, "").is_err());
    assert!(service::add_manual_repair_log(&pool, &clerk, &order, "越权日志").is_err());
    let tech = AuthContext {
        user_id: auth.user_id.clone(),
        username: "tech".into(),
        role: Role::Technician,
    };
    assert!(service::delete_repair_attachment(&pool, &tech, &order, &first.id).is_err());

    drop(pool);
    let pool2 = init_pool(&path).unwrap();
    let auth2 = admin(&pool2);
    let list2 = service::list_repair_attachments(&pool2, &auth2, &order).unwrap();
    assert_eq!(list2.len(), 4);
    assert!(service::preview_repair_attachment(&pool2, &auth2, &order, &first.id).unwrap().is_file());

    let audit_counts = |action: &str| -> i64 {
        let conn = pool2.get().unwrap();
        conn.query_row(
            "SELECT COUNT(*) FROM audit_logs WHERE action=?1",
            [action],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert!(audit_counts("add_repair_attachment") >= 4);
    assert!(audit_counts("preview_repair_attachment") >= 2);

    service::delete_repair_attachment(&pool2, &auth2, &order, &first.id).unwrap();
    assert_eq!(service::list_repair_attachments(&pool2, &auth2, &order).unwrap().len(), 3);
    assert!(!preview_path.exists());
    assert_eq!(audit_counts("delete_repair_attachment"), 1);
    let _ = std::fs::remove_dir_all(path.parent().unwrap().join("attachments/repair").join(&order));
    let _ = std::fs::remove_dir_all(path.parent().unwrap().join("attachments/repair").join(&other_order));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn repair_traceability_timeline_manual_log_and_void_audit() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let order = make_ready_order(&pool, &auth, "TRACE-LOG-001", 0);

    let timeline = service::repair_timeline(&pool, &auth, &order).unwrap();
    let actions: Vec<String> = timeline.iter().map(|e| e.action.clone()).collect();
    for expected in ["create", "inspect", "quote", "confirm_quote", "finish"] {
        assert!(actions.iter().any(|a| a == expected), "missing action {expected}");
    }
    assert!(timeline.iter().any(|e| e.kind == "legacy" && e.action == "status_change"));

    let log_id = service::add_manual_repair_log(&pool, &auth, &order, "手工记录：更换屏幕胶").unwrap();
    let manual = service::repair_timeline(&pool, &auth, &order)
        .unwrap()
        .into_iter()
        .find(|e| e.id == log_id)
        .unwrap();
    assert_eq!(manual.kind, "manual");
    assert_eq!(manual.content, "手工记录：更换屏幕胶");
    assert!(!manual.operator.is_empty() && !manual.created_at.is_empty());
    assert!(service::add_manual_repair_log(&pool, &auth, &order, "   ").is_err());

    let clerk = AuthContext {
        user_id: auth.user_id.clone(),
        username: "clerk".into(),
        role: Role::Clerk,
    };
    assert!(service::void_repair_event(&pool, &clerk, &order, &log_id).is_err());
    service::void_repair_event(&pool, &auth, &order, &log_id).unwrap();
    assert!(service::void_repair_event(&pool, &auth, &order, &log_id).is_err());
    let after = service::repair_timeline(&pool, &auth, &order)
        .unwrap()
        .into_iter()
        .find(|e| e.id == log_id)
        .unwrap();
    assert!(after.voided);
    assert_eq!(after.content, "手工记录：更换屏幕胶");
    let conn = pool.get().unwrap();
    let audit: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM audit_logs WHERE action='void_repair_event' AND entity_id=?1",
            [&log_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(audit, 1);
    drop(conn);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn repair_traceability_inspection_gate_snapshot_and_print() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let order = make_ready_order(&pool, &auth, "TRACE-INSP-001", 1000);
    service::pay_repair(&pool, &auth, &order, 1000, PaymentMethod::Cash).unwrap();

    // 未验机禁止取机。
    assert!(service::pickup_repair(&pool, &auth, &order).is_err());
    let full: Vec<InspectionItemInput> = INSPECTION_ITEMS
        .iter()
        .map(|(key, _)| InspectionItemInput {
            key: (*key).to_string(),
            result: InspectionResult::Pass,
            note: String::new(),
        })
        .collect();
    // 缺失必需项拒绝保存。
    assert!(service::save_repair_inspection(&pool, &auth, &order, &full[..5], "").is_err());
    // 不通过未填说明拒绝保存。
    let mut fail_no_note = full.clone();
    fail_no_note[0].result = InspectionResult::Fail;
    assert!(service::save_repair_inspection(&pool, &auth, &order, &fail_no_note, "").is_err());
    // 不通过填写说明后可保存，取机时固化封存。
    let mut items = full.clone();
    items[0].result = InspectionResult::Fail;
    items[0].note = "边框有划痕已拍照".into();
    items[10].result = InspectionResult::NotApplicable;
    service::save_repair_inspection(&pool, &auth, &order, &items, "客户现场确认").unwrap();
    let before = service::repair_detail(&pool, &auth, &order).unwrap();
    assert!(before.inspection.as_ref().map_or(false, |i| !i.is_verified()));
    service::pickup_repair(&pool, &auth, &order).unwrap();
    let done = service::repair_detail(&pool, &auth, &order).unwrap();
    let insp = done.inspection.unwrap();
    assert!(insp.is_verified());
    assert_eq!(insp.result, "fail");
    assert_eq!(insp.inspector, auth.user_id);
    assert_eq!(insp.items.len(), 11);
    assert_eq!(insp.remark, "客户现场确认");
    let conn = pool.get().unwrap();
    let audit: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM audit_logs WHERE action='pickup_inspection'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(audit, 1);
    drop(conn);

    let settings = service::load_settings(&pool).unwrap();
    let pickup = fixstock::print::prepare_print(
        &pool,
        &auth,
        &settings,
        &PrintDocument::RepairPickup(order.clone()),
    )
    .unwrap();
    let pickup_html = std::fs::read_to_string(&pickup.path).unwrap();
    assert!(pickup_html.contains("交机验机结论：不通过"));
    assert!(pickup_html.contains("外观划痕"));
    assert!(pickup_html.contains("边框有划痕已拍照"));

    // 已封存验机记录：工程师不可修改，管理员可修改且留审计。
    let tech = AuthContext {
        user_id: auth.user_id.clone(),
        username: "tech".into(),
        role: Role::Technician,
    };
    assert!(service::save_repair_inspection(&pool, &tech, &order, &full, "").is_err());
    service::save_repair_inspection(&pool, &auth, &order, &full, "管理员复核").unwrap();
    let conn = pool.get().unwrap();
    let modify_audit: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM audit_logs WHERE action='modify_sealed_inspection'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(modify_audit, 1);
    drop(conn);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn repair_traceability_backup_and_migrate_include_attachments() {
    let (pool, path) = test_pool();
    let auth = admin(&pool);
    let order = make_ready_order(&pool, &auth, "TRACE-BAK-001", 0);
    let png: &[u8] = &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 9, 9, 9];
    let att_id = service::add_repair_attachment(&pool, &auth, &order, AttachmentStage::RepairProcess, "bak.png", png, "备份测试").unwrap();
    let rel = service::list_repair_attachments(&pool, &auth, &order)
        .unwrap()
        .into_iter()
        .find(|a| a.id == att_id)
        .unwrap()
        .rel_path;
    let backup = service::backup_now(&pool).unwrap();
    let stem = backup.trim_end_matches(".db");
    let backup_att = path
        .parent()
        .unwrap()
        .join("backups")
        .join(format!("{stem}_attachments"))
        .join(rel.trim_start_matches("attachments/"));
    assert!(backup_att.is_file());

    let target = std::env::temp_dir().join(format!("fixstock_migrate_{}", new_id()));
    service::migrate_data_dir(&pool, &auth, target.to_string_lossy().as_ref()).unwrap();
    assert!(target.join("fixstock.db").is_file());
    assert!(target.join(&rel).is_file());
    let _ = std::fs::remove_dir_all(&target);
    let _ = std::fs::remove_dir_all(path.parent().unwrap().join("attachments/repair").join(&order));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn repair_traceability_migration_014_compatible_with_legacy_orders() {
    let path = std::env::temp_dir().join(format!("fixstock_legacy_{}.db", new_id()));
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations(version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);",
        )
        .unwrap();
        let migs: &[(i64, &str)] = &[
            (1, include_str!("../migrations/001_init.sql")),
            (2, include_str!("../migrations/002_indexes.sql")),
            (3, include_str!("../migrations/003_seed.sql")),
            (4, include_str!("../migrations/004_design_extend.sql")),
            (5, include_str!("../migrations/005_design_seed.sql")),
            (6, include_str!("../migrations/006_part_sequence.sql")),
            (7, include_str!("../migrations/007_base_materials.sql")),
            (8, include_str!("../migrations/008_full_models.sql")),
            (9, include_str!("../migrations/009_repair_projects_full.sql")),
            (10, include_str!("../migrations/010_repair_model_brands.sql")),
            (11, include_str!("../migrations/011_recycle_complete.sql")),
            (12, include_str!("../migrations/012_quote_discount_warranty.sql")),
            (13, include_str!("../migrations/013_shift_payable.sql")),
        ];
        for (v, sql) in migs {
            conn.execute_batch(sql).unwrap();
            conn.execute(
                "INSERT INTO schema_migrations(version,applied_at) VALUES(?1,'2026-01-01T00:00:00+08:00')",
                [v],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO customers(id,name,phone,created_at) VALUES('legacy-cust','历史客户','13800000000','2026-01-01T00:00:00+08:00')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO repair_orders(id,order_no,customer_id,fault_desc,status,quoted_fee,final_fee,created_at,updated_at)
             VALUES('legacy-order','LX0001','legacy-cust','历史工单','ready',0,0,'2026-01-01T00:00:00+08:00','2026-01-01T00:00:00+08:00')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO repair_logs(id,order_id,from_status,to_status,operator,note,created_at)
             VALUES('legacy-log','legacy-order','pending','ready',NULL,'历史完工','2026-01-02T00:00:00+08:00')",
            [],
        )
        .unwrap();
    }
    let pool = init_pool(&path).unwrap();
    let auth = admin(&pool);
    let conn = pool.get().unwrap();
    let v14: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version=14",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(v14, 1);
    for table in ["repair_attachments", "repair_events", "repair_inspections", "repair_inspection_items"] {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [table],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(exists, 1, "missing table {table}");
    }
    drop(conn);
    let detail = service::repair_detail(&pool, &auth, "legacy-order").unwrap();
    assert_eq!(detail.status, RepairStatus::Ready);
    assert!(detail.inspection.is_none());
    assert!(detail
        .timeline
        .iter()
        .any(|e| e.kind == "legacy" && e.content.contains("历史完工")));
    assert!(service::pickup_repair(&pool, &auth, "legacy-order").is_err());
    let _ = std::fs::remove_file(&path);
}
