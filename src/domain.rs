use crate::error::{AppError, Result};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use std::str::FromStr;
use uuid::Uuid;

pub type Cents = i64;
pub type Cost4 = i64;

pub fn new_id() -> String {
    Uuid::now_v7().to_string()
}

/// 金额文本 → 分（四舍五入保留 2 位小数）
pub fn parse_money_cents(s: &str) -> Option<Cents> {
    let t = s.trim().replace([',', '¥', '￥'], "");
    let d = Decimal::from_str(&t).ok()?.round_dp(2);
    (d * Decimal::from(100)).to_i64()
}

/// 分 → ¥0.00
pub fn fmt_money(cents: Cents) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let v = cents.abs();
    format!("{sign}¥{}.{:02}", v / 100, v % 100)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Admin,
    Manager,
    Clerk,
    Technician,
    Stock,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Manager => "manager",
            Self::Clerk => "clerk",
            Self::Technician => "technician",
            Self::Stock => "stock",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Admin => "管理员",
            Self::Manager => "店长",
            Self::Clerk => "接单员",
            Self::Technician => "技师",
            Self::Stock => "库管",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "manager" => Self::Manager,
            "clerk" => Self::Clerk,
            "technician" => Self::Technician,
            "stock" => Self::Stock,
            _ => Self::Admin,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    ManageUsers,
    Backup,
    RepairCreate,
    RepairEdit,
    Quote,
    Consume,
    ReturnParts,
    Collect,
    Inventory,
    Purchase,
    ReportAll,
    ReportDay,
    ReportOwn,
    ReportStock,
}

#[derive(Clone, Debug)]
pub struct AuthContext {
    pub user_id: String,
    pub username: String,
    pub role: Role,
}

impl AuthContext {
    pub fn require(&self, p: Permission) -> Result<()> {
        let ok = match (self.role, p) {
            (Role::Admin, _) => true,
            (Role::Manager, Permission::Backup | Permission::ManageUsers) => false,
            (Role::Manager, _) => true,
            (
                Role::Clerk,
                Permission::RepairCreate
                | Permission::RepairEdit
                | Permission::Quote
                | Permission::Collect
                | Permission::ReportDay,
            ) => true,
            (
                Role::Technician,
                Permission::RepairCreate
                | Permission::RepairEdit
                | Permission::Consume
                | Permission::ReturnParts
                | Permission::ReportOwn,
            ) => true,
            (
                Role::Stock,
                Permission::Consume
                | Permission::Inventory
                | Permission::Purchase
                | Permission::ReportStock,
            ) => true,
            _ => false,
        };
        if ok {
            Ok(())
        } else {
            Err(AppError::forbidden(format!("当前角色无权执行: {:?}", p)))
        }
    }
    pub fn can(&self, p: Permission) -> bool {
        self.require(p).is_ok()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepairStatus {
    Pending,
    Inspect,
    Quoted,
    Repairing,
    Ready,
    Done,
    Cancelled,
    Unrepairable,
    Outsourced,
}

impl RepairStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Inspect => "inspect",
            Self::Quoted => "quoted",
            Self::Repairing => "repairing",
            Self::Ready => "ready",
            Self::Done => "done",
            Self::Cancelled => "cancelled",
            Self::Unrepairable => "unrepairable",
            Self::Outsourced => "outsourced",
        }
    }
    pub fn label(self) -> &'static str {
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
    pub fn parse(s: &str) -> Self {
        match s {
            "inspect" => Self::Inspect,
            "quoted" => Self::Quoted,
            "repairing" => Self::Repairing,
            "ready" => Self::Ready,
            "done" => Self::Done,
            "cancelled" => Self::Cancelled,
            "unrepairable" => Self::Unrepairable,
            "outsourced" => Self::Outsourced,
            _ => Self::Pending,
        }
    }
    pub fn can_transition_to(self, next: Self) -> bool {
        use RepairStatus::*;
        matches!(
            (self, next),
            (Pending, Inspect)
                | (Pending, Cancelled)
                | (Inspect, Quoted)
                | (Inspect, Cancelled)
                | (Inspect, Unrepairable)
                | (Quoted, Repairing)
                | (Quoted, Cancelled)
                | (Repairing, Ready)
                | (Repairing, Unrepairable)
                | (Repairing, Outsourced)
                | (Outsourced, Repairing)
                | (Outsourced, Unrepairable)
                | (Ready, Done)
                | (Ready, Repairing)
                | (Cancelled, Pending)
                | (Unrepairable, Pending)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveType {
    InPurchase,
    InRepairReturn,
    InSaleReturn,
    OutReturn,
    OutRepair,
    OutSale,
    OutScrap,
    Adjust,
    Reverse,
}
impl MoveType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InPurchase => "IN_PURCHASE",
            Self::InRepairReturn => "IN_REPAIR_RETURN",
            Self::InSaleReturn => "IN_SALE_RETURN",
            Self::OutReturn => "OUT_RETURN",
            Self::OutRepair => "OUT_REPAIR",
            Self::OutSale => "OUT_SALE",
            Self::OutScrap => "OUT_SCRAP",
            Self::Adjust => "ADJUST",
            Self::Reverse => "REVERSE",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChargeType {
    Normal,
    SelfSupplied,
    WarrantyFree,
}
impl ChargeType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::SelfSupplied => "self_supplied",
            Self::WarrantyFree => "warranty_free",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "self_supplied" => Self::SelfSupplied,
            "warranty_free" => Self::WarrantyFree,
            _ => Self::Normal,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::SelfSupplied => "自带件",
            Self::WarrantyFree => "质保免单",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaymentMethod {
    Cash,
    Wechat,
    Alipay,
    Card,
}
impl PaymentMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cash => "cash",
            Self::Wechat => "wechat",
            Self::Alipay => "alipay",
            Self::Card => "card",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Cash => "现金",
            Self::Wechat => "微信",
            Self::Alipay => "支付宝",
            Self::Card => "银行卡",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "wechat" => Self::Wechat,
            "alipay" => Self::Alipay,
            "card" => Self::Card,
            _ => Self::Cash,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Model {
    pub id: String,
    pub brand: String,
    pub name: String,
}
#[derive(Clone, Debug)]
pub struct CustomerRow {
    pub id: String,
    pub name: String,
    pub phone: String,
    pub note: String,
}
#[derive(Clone, Debug)]
pub struct PartRow {
    pub id: String,
    pub sku: String,
    pub name: String,
    pub category: String,
    pub qty: i64,
    pub avg_cost: Cost4,
    pub sale_price: Cents,
    pub min_qty: i64,
    pub compat: String,
}
#[derive(Clone, Debug)]
pub struct RepairRow {
    pub id: String,
    pub order_no: String,
    pub customer_name: String,
    pub device: String,
    pub fault_desc: String,
    pub status: RepairStatus,
    pub final_fee: Cents,
    pub technician_name: String,
    pub created_at: String,
}
#[derive(Clone, Debug)]
pub struct RepairDetail {
    pub id: String,
    pub order_no: String,
    pub customer: String,
    pub device: String,
    pub status: RepairStatus,
    pub fault_desc: String,
    pub quoted_fee: Cents,
    pub final_fee: Cents,
    pub parts_cost: Cents,
    pub deposit: Cents,
    pub quote: Vec<(String, i64, Cents)>,
    pub usages: Vec<(String, i64, Cents, ChargeType)>,
    pub logs: Vec<(String, String, String)>,
}
#[derive(Clone, Debug)]
pub struct PurchaseRow {
    pub id: String,
    pub order_no: String,
    pub supplier: String,
    pub status: String,
    pub total: Cents,
    pub created_at: String,
}
#[derive(Clone, Debug)]
pub struct SaleRow {
    pub id: String,
    pub order_no: String,
    pub customer: String,
    pub total: Cents,
    pub paid: Cents,
    pub status: String,
    pub created_at: String,
}
#[derive(Clone, Debug, Default)]
pub struct DashboardData {
    pub today_revenue: Cents,
    pub today_repair_count: i64,
    pub ready_count: i64,
    pub low_stock_count: i64,
    pub status_counts: Vec<(String, i64)>,
    pub recent_repairs: Vec<RepairRow>,
    pub low_stock: Vec<PartRow>,
}
#[derive(Clone, Debug, Default)]
pub struct ReportData {
    pub revenue: Cents,
    pub cash_in: Cents,
    pub gross_profit: Cents,
    pub stock_amount: Cents,
    pub repair_count: i64,
    pub sale_count: i64,
    pub commissions: Vec<(String, Cents)>,
}

#[derive(Clone, Debug)]
pub struct PartDraft {
    pub sku: String,
    pub name: String,
    pub category: String,
    pub brand: String,
    pub sale_price: Cents,
    pub min_qty: i64,
    pub compat_models: Vec<String>,
}
#[derive(Clone, Debug)]
pub struct RepairDraft {
    pub customer_name: String,
    pub phone: String,
    pub model_id: String,
    pub imei: String,
    pub fault_desc: String,
}
#[derive(Clone, Debug)]
pub struct QuoteItem {
    pub name: String,
    pub qty: i64,
    pub unit_price: Cents,
    pub is_labor: bool,
}
#[derive(Clone, Debug)]
pub struct ConsumeItem {
    pub part_id: String,
    pub name: String,
    pub qty: i64,
    pub charge_type: ChargeType,
}
#[derive(Clone, Debug)]
pub struct ReturnItem {
    pub usage_id: String,
    pub qty: i64,
}
#[derive(Clone, Debug)]
pub struct SaleItem {
    pub part_id: String,
    pub name: String,
    pub qty: i64,
    pub unit_price: Cents,
}
#[derive(Clone, Debug)]
pub struct ReceiveLine {
    pub part_id: String,
    pub qty: i64,
    pub unit_cost: Cents,
}
