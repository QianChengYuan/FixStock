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

/// 顶部提示消息状态
#[derive(Default)]
pub(crate) struct ToastUi {
    pub(crate) message: Option<String>,
    pub(crate) shown: Option<String>,
    pub(crate) seq: u64,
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
    pub(crate) show_consume: bool,
    pub(crate) consume_part_kw_sub: Option<Subscription>,
    pub(crate) show_payment: bool,
    pub(crate) repair_step: usize,
    pub(crate) repair_form_model_idx: usize,
    pub(crate) repair_customer_type: String,
    pub(crate) repair_channel: String,
    pub(crate) quote_rows: Vec<QuoteRow>,
    pub(crate) consume_part: usize,
    pub(crate) consume_charge: ChargeType,
    pub(crate) consume_edit: Option<ConsumeEdit>,
    pub(crate) pay_method: PaymentMethod,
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
            show_consume: false,
            consume_part_kw_sub: None,
            show_payment: false,
            repair_step: 0,
            repair_form_model_idx: 0,
            repair_customer_type: "个人".into(),
            repair_channel: "到店".into(),
            quote_rows: Vec::new(),
            consume_part: 0,
            consume_charge: ChargeType::Normal,
            consume_edit: None,
            pay_method: PaymentMethod::Cash,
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
    pub(crate) recycle_part_idx: usize,
}

/// 基础资料字典相关状态
#[derive(Default)]
pub(crate) struct DictUi {
    pub(crate) dicts: Dictionaries,
    pub(crate) dict_section: Option<usize>,
    pub(crate) show_dict_add: bool,
    pub(crate) dict_add_section: usize,
    pub(crate) dict_add_type_idx: usize,
    pub(crate) dict_edit_id: Option<String>,
    pub(crate) dict_delete: Option<(usize, String, String)>,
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
