// ---------------------------------------------------------------------------
// Page / feature UI state
// ---------------------------------------------------------------------------

use crate::domain::*;
use crate::domain::Role as AppRole;
use gpui_kit::*;

use super::model::*;

/// 登录会话状态
pub(crate) struct SessionUi {
    pub(crate) auth: Option<AuthContext>,
    pub(crate) show_password: bool,
    pub(crate) remember_me: bool,
    pub(crate) last_user: Option<String>,
    pub(crate) remembered_password: Option<String>,
    pub(crate) login_prefilled: bool,
    pub(crate) login_subs: Vec<Subscription>,
}

impl Default for SessionUi {
    fn default() -> Self {
        Self {
            auth: None,
            show_password: false,
            remember_me: true,
            last_user: None,
            remembered_password: None,
            login_prefilled: false,
            login_subs: Vec::new(),
        }
    }
}

/// 提示条语义类型；渲染颜色只由它决定，不靠文案猜测。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ToastKind {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

/// 顶部提示消息状态
#[derive(Default)]
pub(crate) struct ToastUi {
    pub(crate) message: Option<String>,
    pub(crate) shown: Option<String>,
    pub(crate) kind: ToastKind,
    pub(crate) seq: u64,
}

impl ToastUi {
    fn set(&mut self, kind: ToastKind, message: impl Into<String>) {
        self.kind = kind;
        self.message = Some(message.into());
    }
    pub(crate) fn info(&mut self, message: impl Into<String>) {
        self.set(ToastKind::Info, message);
    }
    pub(crate) fn success(&mut self, message: impl Into<String>) {
        self.set(ToastKind::Success, message);
    }
    pub(crate) fn warning(&mut self, message: impl Into<String>) {
        self.set(ToastKind::Warning, message);
    }
    pub(crate) fn error(&mut self, message: impl Into<String>) {
        self.set(ToastKind::Error, message);
    }
    pub(crate) fn clear(&mut self) {
        self.message = None;
        self.shown = None;
    }
}

/// 正在修改的领料记录
#[derive(Clone)]
pub(crate) struct ConsumeEdit {
    pub(crate) usage_id: String,
    pub(crate) part_id: String,
    pub(crate) remaining: i64,
}

/// 维修工单相关状态（详情、筛选、新建/报价/领料/收款弹窗）
pub(crate) struct RepairUi {
    pub(crate) detail: Option<RepairDetail>,
    pub(crate) detail_open: bool,
    pub(crate) selected_repair: Option<String>,
    pub(crate) repair_status: Option<RepairStatus>,
    pub(crate) repair_engineer: String,
    pub(crate) repair_date: usize,
    pub(crate) repair_tab: usize,
    pub(crate) repair_kw_sub: Option<Subscription>,
    pub(crate) show_repair: bool,
    pub(crate) show_repair_customer_picker: bool,
    pub(crate) repair_cust_pick_sub: Option<Subscription>,
    pub(crate) show_repair_device_picker: bool,
    pub(crate) repair_dev_pick_sub: Option<Subscription>,
    pub(crate) show_quote: bool,
    pub(crate) show_quote_part_picker: bool,
    pub(crate) show_quote_project_picker: bool,
    pub(crate) show_quote_labor: bool,
    pub(crate) quote_pick_sub: Option<Subscription>,
    pub(crate) quote_discount_sub: Option<Subscription>,
    pub(crate) show_consume: bool,
    pub(crate) consume_part_kw_sub: Option<Subscription>,
    pub(crate) show_payment: bool,
    pub(crate) show_attachment: bool,
    pub(crate) attachment_stage: AttachmentStage,
    pub(crate) show_manual_log: bool,
    pub(crate) show_inspection: bool,
    /// 管理员在已完成工单上修正已封存验机记录。
    pub(crate) inspection_admin_edit: bool,
    /// 管理员作废时间轴痕迹的二次确认（保存事件 id）。
    pub(crate) void_event_id: Option<String>,
    pub(crate) inspection_selection: Vec<Option<InspectionResult>>,
    pub(crate) repair_step: usize,
    pub(crate) repair_form_model_idx: usize,
    pub(crate) repair_customer_type: String,
    pub(crate) repair_channel: String,
    pub(crate) quote_rows: Vec<QuoteRow>,
    pub(crate) consume_part: usize,
    pub(crate) consume_charge: ChargeType,
    pub(crate) consume_edit: Option<ConsumeEdit>,
    pub(crate) pay_method: PaymentMethod,
    pub(crate) pay_method2: PaymentMethod,
}

impl Default for RepairUi {
    fn default() -> Self {
        Self {
            detail: None,
            detail_open: false,
            selected_repair: None,
            repair_status: None,
            repair_engineer: String::new(),
            repair_date: 0,
            repair_tab: 0,
            repair_kw_sub: None,
            show_repair: false,
            show_repair_customer_picker: false,
            repair_cust_pick_sub: None,
            show_repair_device_picker: false,
            repair_dev_pick_sub: None,
            show_quote: false,
            show_quote_part_picker: false,
            show_quote_project_picker: false,
            show_quote_labor: false,
            quote_pick_sub: None,
            quote_discount_sub: None,
            show_consume: false,
            consume_part_kw_sub: None,
            show_payment: false,
            show_attachment: false,
            attachment_stage: AttachmentStage::IntakeAppearance,
            show_manual_log: false,
            show_inspection: false,
            inspection_admin_edit: false,
            void_event_id: None,
            inspection_selection: vec![None; INSPECTION_ITEMS.len()],
            repair_step: 0,
            repair_form_model_idx: 0,
            repair_customer_type: "个人".into(),
            repair_channel: "到店".into(),
            quote_rows: Vec::new(),
            consume_part: 0,
            consume_charge: ChargeType::Normal,
            consume_edit: None,
            pay_method: PaymentMethod::Cash,
            pay_method2: PaymentMethod::Wechat,
        }
    }
}

/// 配件库存相关状态（配件表单、适配机型、库存流水/调整/盘点、退料）
#[derive(Default)]
pub(crate) struct InventoryUi {
    pub(crate) inventory_tab: usize,
    pub(crate) show_part: bool,
    pub(crate) part_form_id: Option<String>,
    pub(crate) part_category: String,
    pub(crate) part_brand: String,
    pub(crate) part_cat_open: bool,
    pub(crate) part_brand_open: bool,
    pub(crate) show_model_picker: bool,
    pub(crate) pick_sub: Option<Subscription>,
    pub(crate) show_moves: bool,
    pub(crate) show_adjust: bool,
    pub(crate) show_stocktake: bool,
    pub(crate) show_return_parts: bool,
    pub(crate) stocktake_id: Option<String>,
    pub(crate) stocktake_items: Vec<StocktakeItemRow>,
    pub(crate) adjust_part: usize,
}

/// 采购进货相关状态
#[derive(Default)]
pub(crate) struct PurchaseUi {
    pub(crate) purchase_tab: usize,
    pub(crate) show_purchase: bool,
    pub(crate) purchase_lines: Vec<PurchaseLineRow>,
    pub(crate) purchase_next_line: usize,
    pub(crate) purchase_subs: Vec<Subscription>,
    pub(crate) show_purchase_picker: bool,
    pub(crate) pur_pick_sub: Option<Subscription>,
    pub(crate) purchase_detail: Option<PurchaseDetail>,
    pub(crate) show_purchase_detail: bool,
    pub(crate) show_purchase_pay: bool,
    pub(crate) purchase_pay_id: String,
    pub(crate) purchase_pay_method: PaymentMethod,
}

/// 销售管理相关状态
pub(crate) struct SaleUi {
    pub(crate) sale_category: usize,
    pub(crate) sale_cart: Vec<CartItem>,
    pub(crate) sale_method: PaymentMethod,
    pub(crate) sale_customer_id: String,
    pub(crate) sale_subs: Vec<Subscription>,
    pub(crate) show_sale_customer_picker: bool,
    pub(crate) sale_cust_pick_sub: Option<Subscription>,
    pub(crate) sale_detail: Option<SaleDetail>,
    pub(crate) show_sale_detail: bool,
    pub(crate) sale_split: bool,
    pub(crate) sale_method2: PaymentMethod,
}

impl Default for SaleUi {
    fn default() -> Self {
        Self {
            sale_category: 0,
            sale_cart: Vec::new(),
            sale_method: PaymentMethod::Cash,
            sale_customer_id: String::new(),
            sale_subs: Vec::new(),
            show_sale_customer_picker: false,
            sale_cust_pick_sub: None,
            sale_detail: None,
            show_sale_detail: false,
            sale_split: false,
            sale_method2: PaymentMethod::Alipay,
        }
    }
}

/// 客户与供应商相关状态
#[derive(Default)]
pub(crate) struct PartnerUi {
    pub(crate) show_customer: bool,
    pub(crate) customer_edit_id: Option<String>,
    pub(crate) customer_delete: Option<(String, String)>,
    pub(crate) show_supplier_picker: bool,
    pub(crate) sup_pick_sub: Option<Subscription>,
    pub(crate) show_supplier_form: bool,
    pub(crate) supplier_edit_id: Option<String>,
    pub(crate) supplier_category: String,
    pub(crate) supplier_cat_open: bool,
    pub(crate) supplier_delete: Option<(String, String)>,
    pub(crate) sup_kw_sub: Option<Subscription>,
}

/// 收支与回收相关状态
#[derive(Default)]
pub(crate) struct FinanceUi {
    pub(crate) show_expense: bool,
    pub(crate) expense_kind: bool,
    pub(crate) expense_item_idx: usize,
    pub(crate) expense_method_idx: usize,
    pub(crate) expense_store_idx: usize,
    pub(crate) show_recycle: bool,
    pub(crate) recycle_part_id: String,
    pub(crate) recycle_method_idx: usize,
    pub(crate) recycle_store_idx: usize,
    pub(crate) show_recycle_part_picker: bool,
    pub(crate) recycle_part_kw_sub: Option<Subscription>,
    pub(crate) show_recycle_customer_picker: bool,
    pub(crate) recycle_cust_kw_sub: Option<Subscription>,
    pub(crate) recycle_detail_id: Option<String>,
    pub(crate) recycle_void: Option<String>,
    pub(crate) recycle_tab: usize,
    pub(crate) recycle_kw_sub: Option<Subscription>,
    pub(crate) recycle_qty_sub: Option<Subscription>,
    pub(crate) recycle_price_sub: Option<Subscription>,
}

#[derive(Default)]
pub(crate) struct ShiftUi {
    pub(crate) show: bool,
    pub(crate) current: Option<ShiftSummary>,
    pub(crate) history: Vec<ShiftSummary>,
    pub(crate) closed: Option<ShiftSummary>,
}

/// 基础资料首页的分类入口；点击后在对话框内完成该类资料的管理。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DictHub {
    Dict(usize),
    FundsAccount,
    Customers,
    Suppliers,
}

impl DictHub {
    pub(crate) fn title(self) -> &'static str {
        match self {
            DictHub::Dict(3) => "门店",
            DictHub::Dict(4) => "仓库",
            DictHub::Dict(8) => "维修机型",
            DictHub::Dict(11) => "维修项目",
            DictHub::Dict(13) => "收支项目",
            DictHub::Dict(14) => "短信模板",
            DictHub::Dict(_) => "基础资料",
            DictHub::FundsAccount => "资金账户",
            DictHub::Customers => "客户",
            DictHub::Suppliers => "供应商",
        }
    }

    pub(crate) fn subtitle(self) -> &'static str {
        match self {
            DictHub::Dict(3) => "门店管理 / 新增 / 修改 / 删除",
            DictHub::Dict(4) => "仓库管理 / 新增 / 修改 / 删除",
            DictHub::Dict(8) => "维修机型资料 / 新增 / 修改 / 删除",
            DictHub::Dict(11) => "维修项目 / 新增 / 修改 / 删除",
            DictHub::Dict(13) => "日常收支项目 / 新增 / 修改 / 删除",
            DictHub::Dict(14) => "系统短信通知发送模板",
            DictHub::Dict(_) => "基础资料维护",
            DictHub::FundsAccount => "收付款方式 / 新增 / 修改 / 删除",
            DictHub::Customers => "客户资料 / 新增 / 修改 / 删除",
            DictHub::Suppliers => "供应商资料 / 新增 / 修改 / 删除",
        }
    }

    pub(crate) fn dict_section(self) -> Option<usize> {
        match self {
            DictHub::Dict(sec) => Some(sec),
            DictHub::FundsAccount => Some(5),
            _ => None,
        }
    }
}

/// 基础资料字典相关状态
#[derive(Default)]
pub(crate) struct DictUi {
    pub(crate) dicts: Dictionaries,
    pub(crate) dict_hub: Option<DictHub>,
    pub(crate) dict_section: Option<usize>,
    /// “全部字典”分组总览是否打开；分组页返回时保留该标记。
    pub(crate) dict_all: bool,
    pub(crate) show_dict_add: bool,
    pub(crate) dict_add_section: usize,
    pub(crate) dict_add_type_idx: usize,
    /// 维修项目新增/编辑时选中的分类名称；新增分类后自动回填。
    pub(crate) dict_rp_category: String,
    pub(crate) dict_rp_cat_open: bool,
    /// 维修项目表单内展开的“新建分类”输入区。
    pub(crate) dict_new_cat_open: bool,
    /// 最近通过界面创建的分类/品牌：(分区, 名称)。
    /// 导航会把它置顶，确保创建后自动选中时能立即看到。
    pub(crate) dict_recent_category: Option<(usize, String)>,
    pub(crate) dict_edit_id: Option<String>,
    pub(crate) dict_delete: Option<(usize, String, String)>,
    pub(crate) dict_kw_sub: Option<Subscription>,
    pub(crate) dict_active: Option<usize>,
    pub(crate) dict_category: usize,
    pub(crate) dict_page: usize,
    pub(crate) dict_page_size: usize,
    pub(crate) dict_selected_id: Option<String>,
}

/// 设置与账号管理相关状态
/// 在线升级状态
pub(crate) enum UpdateState {
    Idle,
    Checking,
    Available(crate::update::UpdateInfo),
    UpToDate { latest: String },
    Downloading,
    Error(String),
}

impl Default for UpdateState {
    fn default() -> Self {
        Self::Idle
    }
}

pub(crate) struct SettingsUi {
    pub(crate) settings_synced: bool,
    pub(crate) show_user: bool,
    pub(crate) show_demo_seed: bool,
    pub(crate) show_clear_data: bool,
    pub(crate) clear_scope: ClearDataScope,
    pub(crate) user_edit_id: Option<String>,
    pub(crate) user_role: AppRole,
    pub(crate) user_active: bool,
    pub(crate) update_state: UpdateState,
}

impl Default for SettingsUi {
    fn default() -> Self {
        Self {
            settings_synced: false,
            show_user: false,
            show_demo_seed: false,
            show_clear_data: false,
            clear_scope: ClearDataScope::default(),
            user_edit_id: None,
            user_role: AppRole::Admin,
            user_active: true,
            update_state: UpdateState::Idle,
        }
    }
}

/// 后端加载的业务数据缓存
#[derive(Default)]
pub(crate) struct DataCache {
    pub(crate) models: Vec<Model>,
    pub(crate) suppliers: Vec<SupplierRow>,
    pub(crate) parts: Vec<PartRow>,
    pub(crate) repairs: Vec<RepairRow>,
    pub(crate) purchases: Vec<PurchaseRow>,
    pub(crate) sales: Vec<SaleRow>,
    pub(crate) customers: Vec<CustomerRow>,
    pub(crate) dashboard: DashboardData,
    pub(crate) reports: ReportData,
    pub(crate) settings: StoreSettings,
    pub(crate) users: Vec<UserRow>,
    pub(crate) moves: Vec<StockMoveRow>,
    pub(crate) stocktakes: Vec<StocktakeRow>,
    pub(crate) expenses: Vec<IncomeExpenseRow>,
    pub(crate) recycles: Vec<RecycleRow>,
}
