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
    ManageSettings,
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
    InRecycle,
    Opening,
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
            Self::InRecycle => "IN_RECYCLE",
            Self::Opening => "IN_OPENING",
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PaymentMethod {
    #[default]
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
    pub category: String,
    pub level: String,
    pub contact_person: String,
    pub email: String,
    pub address: String,
}
#[derive(Clone, Debug)]
pub struct PartRow {
    pub id: String,
    pub sku: String,
    pub name: String,
    pub category: String,
    pub brand: String,
    pub qty: i64,
    pub avg_cost: Cost4,
    pub sale_price: Cents,
    pub min_qty: i64,
    pub compat: String,
    pub specification: String,
    pub cost_price: Cents,
    pub expiry_date: i64,
    pub initial_stock: i64,
    pub remarks: String,
    pub barcode: String,
}
#[derive(Clone, Debug)]
pub struct RepairRow {
    pub id: String,
    pub order_no: String,
    pub customer_name: String,
    pub device: String,
    pub imei: String,
    pub fault_desc: String,
    pub status: RepairStatus,
    pub quoted_fee: Cents,
    pub final_fee: Cents,
    pub technician_name: String,
    pub created_at: String,
    /// 质保期内返修自动免单。
    pub warranty_free: bool,
}
impl RepairRow {
    /// 列表展示金额：完工/待取机用最终应收，否则用报价合计。
    pub fn display_fee(&self) -> Cents {
        if matches!(self.status, RepairStatus::Ready | RepairStatus::Done) || self.final_fee > 0 {
            self.final_fee
        } else {
            self.quoted_fee
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachmentStage {
    IntakeAppearance,
    FaultDisassembly,
    RepairProcess,
    CompletionHandover,
}
impl AttachmentStage {
    pub const ALL: [Self; 4] = [
        Self::IntakeAppearance,
        Self::FaultDisassembly,
        Self::RepairProcess,
        Self::CompletionHandover,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            Self::IntakeAppearance => "intake_appearance",
            Self::FaultDisassembly => "fault_disassembly",
            Self::RepairProcess => "repair_process",
            Self::CompletionHandover => "completion_handover",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::IntakeAppearance => "接机外观",
            Self::FaultDisassembly => "故障拆机",
            Self::RepairProcess => "维修过程",
            Self::CompletionHandover => "完工交机",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "intake_appearance" => Some(Self::IntakeAppearance),
            "fault_disassembly" => Some(Self::FaultDisassembly),
            "repair_process" => Some(Self::RepairProcess),
            "completion_handover" => Some(Self::CompletionHandover),
            _ => None,
        }
    }
}

pub const MAX_ATTACHMENT_BYTES: usize = 10 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct RepairAttachment {
    pub id: String,
    pub order_id: String,
    pub stage: AttachmentStage,
    pub rel_path: String,
    pub original_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub note: String,
    pub uploaded_by: String,
    pub uploaded_by_name: String,
    pub uploaded_at: String,
}

#[derive(Clone, Debug)]
pub struct TimelineEntry {
    pub id: String,
    pub kind: String,
    pub action: String,
    pub content: String,
    pub operator: String,
    pub created_at: String,
    pub voided: bool,
}

/// 原生附件预览所需的信息与已校验的本地绝对路径。
#[derive(Clone, Debug)]
pub struct AttachmentPreview {
    pub attachment_id: String,
    pub order_no: String,
    pub stage: AttachmentStage,
    pub original_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub note: String,
    pub uploaded_by_name: String,
    pub uploaded_at: String,
    /// 由服务层校验归属、路径合法性并写入预览审计后返回。
    pub path: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InspectionResult {
    Pass,
    Fail,
    NotApplicable,
}
impl InspectionResult {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::NotApplicable => "not_applicable",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Pass => "通过",
            Self::Fail => "不通过",
            Self::NotApplicable => "不适用",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "pass" => Some(Self::Pass),
            "fail" => Some(Self::Fail),
            "not_applicable" => Some(Self::NotApplicable),
            _ => None,
        }
    }
}

pub const INSPECTION_ITEMS: &[(&str, &str)] = &[
    ("appearance", "外观划痕"),
    ("screen", "屏幕显示/触控"),
    ("call_signal", "通话/信号"),
    ("charging_port", "充电/数据口"),
    ("buttons", "按键"),
    ("camera", "摄像头"),
    ("speaker", "扬声器/听筒"),
    ("wifi_bluetooth", "Wi-Fi/蓝牙"),
    ("account_logout", "账号退出/数据"),
    ("cleaning", "清洁"),
    ("accessories", "随机配件归还"),
];

#[derive(Clone, Debug)]
pub struct InspectionItemInput {
    pub key: String,
    pub result: InspectionResult,
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct InspectionItemRow {
    pub key: String,
    pub label: String,
    pub result: InspectionResult,
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct InspectionSnapshot {
    pub id: String,
    pub order_id: String,
    pub inspector: String,
    pub inspector_name: String,
    pub inspected_at: String,
    pub result: String,
    pub remark: String,
    pub sealed: bool,
    pub items: Vec<InspectionItemRow>,
}
impl InspectionSnapshot {
    /// 已封存且存在完整明细视为已完成验机，否则为历史未验机草稿。
    pub fn is_verified(&self) -> bool {
        self.sealed && self.items.len() == INSPECTION_ITEMS.len()
    }
    pub fn result_label(&self) -> &'static str {
        match self.result.as_str() {
            "pass" => "通过",
            "fail" => "不通过",
            _ => "未完成",
        }
    }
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
    /// 报价整单优惠（含质保免单金额）。
    pub quote_discount: Cents,
    /// 本单为历史质保期内返修，应收固定为 0。
    pub warranty_free: bool,
    /// 返修关联的原工单号与原质保到期时间。
    pub parent_order_no: Option<String>,
    pub parent_warranty_end: Option<String>,
    pub parts_cost: Cents,
    pub deposit: Cents,
    pub paid: Cents,
    /// (名称, 数量, 单价, 配件 ID, 是否工时, 行优惠金额)
    pub quote: Vec<(String, i64, Cents, Option<String>, bool, Cents)>,
    pub usages: Vec<(String, i64, Cents, ChargeType)>,
    pub usage_ids: Vec<String>,
    pub usage_details: Vec<PartUsageRow>,
    pub payments: Vec<PaymentRow>,
    pub warranty_end: Option<String>,
    pub logs: Vec<(String, String, String)>,
    pub attachments: Vec<RepairAttachment>,
    pub timeline: Vec<TimelineEntry>,
    pub inspection: Option<InspectionSnapshot>,
}
#[derive(Clone, Debug)]
pub struct PartUsageRow {
    pub id: String,
    pub part_id: Option<String>,
    pub name: String,
    pub qty: i64,
    pub returned_qty: i64,
    pub cost: Cents,
    pub charge_type: ChargeType,
}
#[derive(Clone, Debug)]
pub struct PaymentRow {
    pub kind: String,
    pub method: String,
    pub amount: Cents,
    pub operator: String,
    pub note: String,
    pub created_at: String,
}
#[derive(Clone, Debug)]
pub struct UserRow {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub role: Role,
    pub commission_rate: i64,
    pub active: bool,
    pub created_at: String,
    pub email: String,
    pub phone: String,
    pub entry_time: String,
}
#[derive(Clone, Debug)]
pub struct UserDraft {
    pub username: String,
    pub display_name: String,
    pub password: String,
    pub role: Role,
    pub commission_rate: i64,
    pub active: bool,
    pub email: String,
    pub phone: String,
}
#[derive(Clone, Debug)]
pub struct StoreSettings {
    pub store_name: String,
    pub warranty_days: i64,
    pub warranty_terms: String,
    /// 门店联系电话，打印在各类单据抬头。
    pub store_phone: String,
    /// 门店地址，打印在各类单据抬头。
    pub store_address: String,
    /// 小票 / 服务单 Logo 图片路径（PNG/JPG，可选）。
    pub store_logo: String,
    /// 热敏小票纸宽（毫米），仅支持 58 或 80。
    pub paper_width: i64,
}
impl Default for StoreSettings {
    fn default() -> Self {
        Self {
            store_name: "FixStock 手机维修".into(),
            warranty_days: 90,
            warranty_terms: "保修 90 天".into(),
            store_phone: String::new(),
            store_address: String::new(),
            store_logo: String::new(),
            paper_width: 80,
        }
    }
}

/// 可打印的业务单据。参数为对应业务记录的主键。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrintDocument {
    RepairIntake(String),
    RepairQuote(String),
    RepairPickup(String),
    SaleReceipt(String),
}

impl PrintDocument {
    pub fn title(&self) -> &'static str {
        match self {
            Self::RepairIntake(_) => "维修接机单",
            Self::RepairQuote(_) => "维修报价单",
            Self::RepairPickup(_) => "维修取机单 / 质保凭证",
            Self::SaleReceipt(_) => "零售收据",
        }
    }
}

#[derive(Clone, Debug)]
pub struct PrintReady {
    pub title: String,
    pub path: String,
    pub preview: PrintPreview,
}

/// 应用内轻量打印预览的数据模型；与 HTML/PDF 输出使用同一份业务数据。
#[derive(Clone, Debug, Default)]
pub struct PrintPreview {
    pub title: String,
    pub subtitle: String,
    pub thermal: bool,
    pub store_name: String,
    pub store_phone: String,
    pub store_address: String,
    pub fields: Vec<(String, String)>,
    pub tables: Vec<PrintPreviewTable>,
    pub summary: Vec<(String, String, bool)>,
    pub notes: Vec<String>,
    pub signatures: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct PrintPreviewTable {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}
#[derive(Clone, Debug)]
pub struct StockMoveRow {
    pub id: String,
    pub part_id: String,
    pub part_name: String,
    pub sku: String,
    pub move_type: String,
    pub qty: i64,
    pub unit_cost: Cost4,
    pub amount: Cents,
    pub ref_type: String,
    pub ref_id: String,
    pub reversal_of: String,
    pub note: String,
    pub operator: String,
    pub created_at: String,
}
#[derive(Clone, Debug)]
pub struct StocktakeRow {
    pub id: String,
    pub stocktake_no: String,
    pub status: String,
    pub created_at: String,
    pub confirmed_at: String,
    pub item_count: i64,
}
#[derive(Clone, Debug)]
pub struct StocktakeItemRow {
    pub part_id: String,
    pub sku: String,
    pub name: String,
    pub system_qty: i64,
    pub actual_qty: i64,
    pub diff: i64,
    pub current_qty: i64,
}
#[derive(Clone, Debug)]
pub struct SupplierRow {
    pub id: String,
    pub name: String,
    pub phone: String,
    pub contact_person: String,
    pub category: String,
    pub address: String,
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct SupplierDraft {
    pub name: String,
    pub phone: String,
    pub contact_person: String,
    pub category: String,
    pub address: String,
    pub note: String,
}
#[derive(Clone, Debug)]
pub struct PurchaseRow {
    pub id: String,
    pub order_no: String,
    pub supplier: String,
    pub status: String,
    pub total: Cents,
    /// 下单明细的预计采购金额（数量 × 单价），用于列表展示。
    pub expected_total: Cents,
    /// 下单明细总数量。
    pub total_qty: i64,
    /// 列表中的配件明细摘要，例如「Apple 16 屏幕总成 ×2」或「A 等3项」。
    pub item_summary: String,
    pub created_at: String,
    /// 已付货款（采购付款流水合计）。
    pub paid_amount: Cents,
    /// 未付货款（已入库/部分到货按实收金额减已付；草稿/取消为 0）。
    pub unpaid_amount: Cents,
}
impl PurchaseRow {
    /// 列表展示金额：草稿用预计采购金额，已入库/部分到货用实收金额，已取消不计。
    pub fn display_total(&self) -> Cents {
        match self.status.as_str() {
            "cancelled" => 0,
            "draft" => self.expected_total,
            _ => self.total,
        }
    }
}
#[derive(Clone, Debug)]
pub struct PurchaseDetail {
    pub id: String,
    pub order_no: String,
    pub supplier: String,
    pub status: String,
    pub total: Cents,
    pub paid: Cents,
    pub note: String,
    pub created_at: String,
    pub received_at: String,
    pub items: Vec<PurchaseItemRow>,
}
#[derive(Clone, Debug)]
pub struct PurchaseItemRow {
    pub id: String,
    pub part_id: String,
    pub sku: String,
    pub name: String,
    pub qty: i64,
    pub received_qty: i64,
    pub returned_qty: i64,
    pub unit_cost: Cents,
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
#[derive(Clone, Debug)]
pub struct SaleDetail {
    pub id: String,
    pub order_no: String,
    pub customer: String,
    pub total: Cents,
    pub discount: Cents,
    pub paid: Cents,
    pub status: String,
    pub created_at: String,
    pub items: Vec<SaleItemRow>,
    pub payments: Vec<PaymentRow>,
}
#[derive(Clone, Debug)]
pub struct SaleItemRow {
    pub id: String,
    pub part_id: String,
    pub name: String,
    pub qty: i64,
    pub returned_qty: i64,
    pub unit_price: Cents,
    pub unit_cost: Cost4,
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
pub struct TechPerf {
    pub name: String,
    pub orders: i64,
    pub labor_fee: Cents,
    pub revenue: Cents,
    pub profit: Cents,
    pub commission: Cents,
}
#[derive(Clone, Debug, Default)]
pub struct ReportData {
    pub revenue: Cents,
    pub cash_in: Cents,
    pub gross_profit: Cents,
    pub stock_amount: Cents,
    pub repair_revenue: Cents,
    pub sale_revenue: Cents,
    pub repair_profit: Cents,
    pub sale_profit: Cents,
    pub repair_count: i64,
    pub sale_count: i64,
    pub tech_perf: Vec<TechPerf>,
    pub dead_stock: Vec<PartRow>,
}

#[derive(Clone, Debug, Default)]
pub struct ShiftMethodLine {
    pub method: String,
    pub inflow: Cents,
    pub refund: Cents,
    pub count: i64,
}

#[derive(Clone, Debug, Default)]
pub struct ShiftSummary {
    pub id: String,
    pub shift_no: String,
    pub status: String,
    pub opened_by: String,
    pub opened_at: String,
    pub opening_cash: Cents,
    pub closed_by: String,
    pub closed_at: String,
    pub counted_cash: Cents,
    pub note: String,
    pub methods: Vec<ShiftMethodLine>,
    pub total_inflow: Cents,
    pub total_refund: Cents,
    pub expected_cash: Cents,
    pub cash_diff: Cents,
}

#[derive(Clone, Debug)]
pub struct PartDraft {
    pub sku: String,
    pub barcode: String,
    pub name: String,
    pub category: String,
    pub brand: String,
    pub sale_price: Cents,
    pub min_qty: i64,
    pub compat_models: Vec<String>,
    pub cost_price: Cents,
    pub specification: String,
    pub initial_stock: i64,
    pub expiry_date: i64,
    pub remarks: String,
}
#[derive(Clone, Debug)]
pub struct CustomerDraft {
    pub name: String,
    pub phone: String,
    pub note: String,
    pub category: String,
    pub level: String,
    pub contact_person: String,
    pub email: String,
    pub address: String,
}
#[derive(Clone, Debug)]
pub struct IncomeExpenseRow {
    pub id: String,
    pub occurred_at: String,
    pub kind: String,
    pub item_name: String,
    pub store_name: String,
    pub method_name: String,
    pub amount: Cents,
    pub operator: String,
    pub remarks: String,
}
#[derive(Clone, Debug)]
pub struct RecycleRow {
    pub id: String,
    pub recycle_no: String,
    pub customer: String,
    pub phone: String,
    pub serial_number: String,
    pub part_sku: String,
    pub part_name: String,
    pub quantity: i64,
    pub price: Cents,
    pub recycler: String,
    pub recycle_time: String,
    pub remarks: String,
    pub method_name: String,
    pub store_name: String,
    pub status: String,
    pub reversed_at: String,
    pub reverse_reason: String,
}

impl RecycleRow {
    pub fn total(&self) -> Cents {
        self.price.saturating_mul(self.quantity)
    }

    pub fn is_void(&self) -> bool {
        self.status == "void"
    }

    pub fn status_label(&self) -> &'static str {
        if self.is_void() {
            "已撤销"
        } else {
            "已入库"
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct Dictionaries {
    pub customer_categories: Vec<(String, String)>,
    pub customer_levels: Vec<(String, String)>,
    pub supplier_categories: Vec<(String, String)>,
    pub stores: Vec<(String, String)>,
    pub warehouses: Vec<(String, String)>,
    pub payment_methods: Vec<(String, String)>,
    pub product_categories: Vec<(String, String)>,
    pub product_brands: Vec<(String, String)>,
    pub product_models: Vec<(String, String)>,
    pub product_model_brands: Vec<(String, String)>,
    /// 维修机型品牌字典（独立于机型记录，允许先创建品牌再添加机型）。
    pub repair_model_brands: Vec<(String, String)>,
    pub product_specifications: Vec<(String, String)>,
    pub repair_project_categories: Vec<(String, String)>,
    pub repair_projects: Vec<(String, String, Cents)>,
    pub repair_project_meta: Vec<(String, String, String)>,
    pub repair_progresses: Vec<(String, String)>,
    pub income_expense_items: Vec<(String, String, String)>,
    pub notification_templates: Vec<(String, String, String)>,
    pub operation_logs: Vec<(String, String, String, String)>,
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
    pub part_id: Option<String>,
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

/// 设置页「清空数据」允许按业务模块选择范围。
/// 只清理业务记录，账号、角色、门店、基础字典与机型库始终保留。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClearDataScope {
    pub customers: bool,
    pub suppliers: bool,
    pub inventory: bool,
    pub repairs: bool,
    pub purchases: bool,
    pub sales: bool,
    pub recycles: bool,
    pub finance: bool,
    pub audit_logs: bool,
}

impl ClearDataScope {
    pub fn all() -> Self {
        Self {
            customers: true,
            suppliers: true,
            inventory: true,
            repairs: true,
            purchases: true,
            sales: true,
            recycles: true,
            finance: true,
            audit_logs: true,
        }
    }

    pub fn any(&self) -> bool {
        self.customers
            || self.suppliers
            || self.inventory
            || self.repairs
            || self.purchases
            || self.sales
            || self.recycles
            || self.finance
            || self.audit_logs
    }

    pub fn selected_labels(&self) -> Vec<&'static str> {
        let mut labels = Vec::new();
        if self.customers {
            labels.push("客户与设备");
        }
        if self.suppliers {
            labels.push("供应商");
        }
        if self.inventory {
            labels.push("库存与配件");
        }
        if self.repairs {
            labels.push("维修工单");
        }
        if self.purchases {
            labels.push("采购单");
        }
        if self.sales {
            labels.push("销售单");
        }
        if self.recycles {
            labels.push("回收单");
        }
        if self.finance {
            labels.push("收支流水");
        }
        if self.audit_logs {
            labels.push("操作日志");
        }
        labels
    }
}
