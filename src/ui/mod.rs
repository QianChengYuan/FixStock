use crate::db::SqlitePool;
use crate::domain::*;
use crate::task::{Backend, ResultData, Task, TaskResult};
use chrono::{Duration, Local};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::*;
use std::collections::HashMap;

mod model;
mod state;
mod shared;
mod shell;
mod pages;
mod dialogs;

pub(crate) use model::*;
pub(crate) use state::*;
pub(crate) use shared::*;

// ---------------------------------------------------------------------------
// Page / palette
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Dashboard,
    Repairs,
    Inventory,
    Purchase,
    Sale,
    Customers,
    Suppliers,
    Finance,
    Recycle,
    Reports,
    Dictionary,
    Settings,
}

impl Page {
    fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "经营总览",
            Self::Repairs => "维修工单",
            Self::Inventory => "配件库存",
            Self::Purchase => "采购进货",
            Self::Sale => "销售开单",
            Self::Customers => "客户管理",
            Self::Suppliers => "供应商管理",
            Self::Finance => "收支管理",
            Self::Recycle => "回收单",
            Self::Reports => "数据报表",
            Self::Dictionary => "基础资料",
            Self::Settings => "设置",
        }
    }
    /// 侧栏导航统一使用 Lucide 细线图标，不再用字体字符代替图标。
    fn icon(self) -> gpui_kit::assets::IconName {
        use gpui_kit::assets::IconName;
        match self {
            Self::Dashboard => IconName::LayoutDashboard,
            Self::Repairs => IconName::Wrench,
            Self::Inventory => IconName::Package,
            Self::Purchase => IconName::ShoppingCart,
            Self::Sale => IconName::ReceiptText,
            Self::Customers => IconName::UsersRound,
            Self::Suppliers => IconName::Truck,
            Self::Finance => IconName::Wallet,
            Self::Recycle => IconName::Recycle,
            Self::Reports => IconName::ChartColumn,
            Self::Dictionary => IconName::BookOpen,
            Self::Settings => IconName::Settings,
        }
    }
    const ALL: [Page; 12] = [
        Page::Dashboard,
        Page::Repairs,
        Page::Inventory,
        Page::Purchase,
        Page::Sale,
        Page::Customers,
        Page::Suppliers,
        Page::Finance,
        Page::Recycle,
        Page::Reports,
        Page::Dictionary,
        Page::Settings,
    ];
}

/// 业务状态的语义色调。页面、胶囊、Toast、看板、图表只消费这里的语义，
/// 不再各自决定「完成应该是什么颜色」。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tone {
    Neutral,
    Info,
    Success,
    Warning,
    Danger,
}

#[derive(Clone, Copy)]
pub(crate) struct Palette {
    ink: Hsla,
    primary: Hsla,
    cyan: Hsla,
    success: Hsla,
    warning: Hsla,
    danger: Hsla,
    bg: Hsla,
    surface: Hsla,
    border: Hsla,
    text: Hsla,
    muted: Hsla,
    soft: Hsla,
    /// 浅主色底（soft）上的强调文字，深色主题下改用浅蓝保证对比度
    soft_text: Hsla,
    /// 主色/深色底上的文字与图标颜色（两种主题下均为白）
    on_accent: Hsla,
    /// 全屏遮罩
    overlay: Hsla,
    /// 弹窗内部的次级遮罩
    overlay_soft: Hsla,
}

fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

impl Palette {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                ink: color(0x0b1220),
                primary: color(0x3b82f6),
                cyan: color(0x22d3ee),
                success: color(0x34d399),
                warning: color(0xfbbf24),
                danger: color(0xf87171),
                bg: color(0x111827),
                surface: color(0x1e293b),
                border: color(0x334155),
                text: color(0xe2e8f0),
                muted: color(0x94a3b8),
                soft: color(0x1e3a8a),
                soft_text: color(0xbfdbfe),
                on_accent: color(0xffffff),
                overlay: color(0x020617).alpha(0.6),
                overlay_soft: color(0x020617).alpha(0.42),
            }
        } else {
            Self {
                ink: color(0x0f172a),
                primary: color(0x2563eb),
                cyan: color(0x06b6d4),
                success: color(0x10b981),
                warning: color(0xf59e0b),
                danger: color(0xef4444),
                bg: color(0xf6f8fb),
                surface: color(0xffffff),
                border: color(0xe5e9f0),
                text: color(0x0f172a),
                muted: color(0x64748b),
                soft: color(0xeff6ff),
                soft_text: color(0x1d4ed8),
                on_accent: color(0xffffff),
                overlay: color(0x0f172a).alpha(0.5),
                overlay_soft: color(0x0f172a).alpha(0.35),
            }
        }
    }

    /// 状态语义到颜色的唯一入口。
    pub(crate) fn tone(self, tone: Tone) -> Hsla {
        match tone {
            Tone::Neutral => self.muted,
            Tone::Info => self.primary,
            Tone::Success => self.success,
            Tone::Warning => self.warning,
            Tone::Danger => self.danger,
        }
    }

    /// 侧栏等深墨底上的白色文字/分隔线；淡色由 alpha 控制。
    pub(crate) fn on_ink(self, alpha: f32) -> Hsla {
        color(0xffffff).alpha(alpha)
    }

    /// 维修工单状态 → 语义色调。
    /// 规范：未开始/已取消为灰，进行中为蓝，待确认/预警为橙，完结为绿。
    pub(crate) fn repair_tone(status: RepairStatus) -> Tone {
        match status {
            RepairStatus::Pending | RepairStatus::Cancelled => Tone::Neutral,
            RepairStatus::Inspect | RepairStatus::Repairing | RepairStatus::Outsourced => Tone::Info,
            RepairStatus::Quoted => Tone::Warning,
            RepairStatus::Ready | RepairStatus::Done => Tone::Success,
            RepairStatus::Unrepairable => Tone::Danger,
        }
    }

    fn status(self, status: RepairStatus) -> Hsla {
        self.tone(Self::repair_tone(status))
    }

    /// 采购单 / 零售单等文本状态 → 语义色调。
    pub(crate) fn text_tone_raw(text: &str) -> Tone {
        match text {
            "received" | "paid" | "done" | "ready" => Tone::Success,
            "partial" | "credit" | "partial_return" | "quoted" => Tone::Warning,
            "repairing" | "inspect" | "in_progress" => Tone::Info,
            "void" | "cancelled" | "returned" | "draft" | "unpaid" => Tone::Neutral,
            _ => Tone::Neutral,
        }
    }

    fn text_tone(self, text: &str) -> Hsla {
        self.tone(Self::text_tone_raw(text))
    }

    /// 图表分类色序：固定顺序，不在业务页面里自行拼颜色。
    pub(crate) fn chart_series(self) -> [Hsla; 6] {
        [self.primary, self.cyan, self.success, self.warning, self.muted, self.danger]
    }
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

pub struct App {
    backend: Backend,
    page: Page,
    dark: bool,
    session: SessionUi,
    toast: ToastUi,
    repair: RepairUi,
    inventory: InventoryUi,
    purchase: PurchaseUi,
    sale: SaleUi,
    partner: PartnerUi,
    finance: FinanceUi,
    dictionary: DictUi,
    settings_ui: SettingsUi,
    data: DataCache,
    inputs: HashMap<String, Entity<InputState>>,
    print_preview: Option<PrintReady>,
    attachment_preview: Option<AttachmentPreview>,
    shift: ShiftUi,
}

impl App {
    pub fn new(cx: &mut gpui_kit::Context<Self>, pool: SqlitePool) -> Self {
        let _ = cx;
        let mut session = SessionUi::default();
        let cfg = crate::config::AppConfig::load();
        session.remembered_password = cfg.saved_password();
        session.last_user = cfg.last_user;
        let mut app = Self {
            backend: Backend::new(pool),
            page: Page::Dashboard,
            dark: false,
            session,
            toast: ToastUi::default(),
            repair: RepairUi::default(),
            inventory: InventoryUi::default(),
            purchase: PurchaseUi::default(),
            sale: SaleUi::default(),
            partner: PartnerUi::default(),
            finance: FinanceUi::default(),
            dictionary: DictUi::default(),
            settings_ui: SettingsUi::default(),
            data: DataCache::default(),
            inputs: HashMap::new(),
            print_preview: None,
            attachment_preview: None,
            shift: ShiftUi::default(),
        };
        app.send(Task::LoadModels);
        app.send(Task::LoadSettings);
        app.send(Task::ListDictionaries);
        app
    }

    // -- backend bridge -----------------------------------------------------

    pub(crate) fn send(&mut self, task: Task) {
        let result = self.backend.execute(task);
        self.apply_result(result);
    }

    pub(crate) fn apply_result(&mut self, r: TaskResult) {
        match r.result {
            Ok(data) => match data {
                ResultData::LoggedIn(auth) => {
                    self.session.auth = Some(auth);
                    self.toast.clear();
                    self.refresh();
                }
                ResultData::Models(v) => self.data.models = v,
                ResultData::Suppliers(v) => self.data.suppliers = v,
                ResultData::Parts(v) => self.data.parts = v,
                ResultData::Repairs(v) => self.data.repairs = v,
                ResultData::RepairDetail(v) => {
                    self.repair.detail = Some(v);
                }
                ResultData::Purchases(v) => self.data.purchases = v,
                ResultData::Sales(v) => self.data.sales = v,
                ResultData::Customers(v) => self.data.customers = v,
                ResultData::Dashboard(v) => self.data.dashboard = v,
                ResultData::Reports(v) => self.data.reports = v,
                ResultData::Users(v) => self.data.users = v,
                ResultData::Settings(v) => self.data.settings = v,
                ResultData::Moves(v) => self.data.moves = v,
                ResultData::Stocktakes(v) => self.data.stocktakes = v,
                ResultData::StocktakeItems(id, items) => {
                    self.inventory.stocktake_id = Some(id);
                    self.inventory.stocktake_items = items;
                    self.inventory.show_stocktake = true;
                }
                ResultData::PurchaseDetail(v) => {
                    self.purchase.purchase_detail = Some(v);
                    self.purchase.show_purchase_detail = true;
                }
                ResultData::SaleDetail(v) => {
                    self.sale.sale_detail = Some(v);
                    self.sale.show_sale_detail = true;
                }
                ResultData::Dictionaries(v) => self.dictionary.dicts = v,
                ResultData::Expenses(v) => self.data.expenses = v,
                ResultData::Recycles(v) => self.data.recycles = v,
                ResultData::AttachmentPreview(preview) => {
                    self.toast.clear();
                    self.attachment_preview = Some(preview);
                }
                ResultData::PrintPreview(ready) => {
                    self.toast.clear();
                    self.print_preview = Some(ready);
                }
                ResultData::Shift(v) => {
                    self.shift.current = v;
                    self.shift.closed = None;
                }
                ResultData::Shifts(v) => self.shift.history = v,
                ResultData::ShiftClosed(v) => {
                    self.shift.current = None;
                    self.shift.closed = Some(v);
                    self.toast.success("日结完成，已完成交班");
                }
            ResultData::DataReset(message) => {
                // 大范围数据变更后，清掉可能指向已删除记录的临时表单/购物车状态。
                self.settings_ui.show_demo_seed = false;
                self.settings_ui.show_clear_data = false;
                self.sale.sale_cart.clear();
                self.sale.sale_customer_id.clear();
                self.sale.show_sale_customer_picker = false;
                self.sale.show_sale_detail = false;
                self.purchase.purchase_lines.clear();
                self.purchase.show_purchase = false;
                self.purchase.show_purchase_picker = false;
                self.purchase.show_purchase_detail = false;
                self.purchase.show_purchase_pay = false;
                self.repair.show_repair = false;
                self.repair.show_repair_customer_picker = false;
                self.repair.show_repair_device_picker = false;
                self.repair.show_quote = false;
                self.repair.show_quote_part_picker = false;
                self.repair.show_quote_project_picker = false;
                self.repair.show_consume = false;
                self.repair.show_payment = false;
                self.repair.detail_open = false;
                self.inventory.show_part = false;
                self.inventory.show_moves = false;
                self.inventory.show_adjust = false;
                self.inventory.show_stocktake = false;
                self.partner.show_customer = false;
                self.partner.show_supplier_form = false;
                self.partner.show_supplier_picker = false;
                self.finance.show_expense = false;
                self.finance.show_recycle = false;
                self.finance.show_recycle_part_picker = false;
                self.finance.show_recycle_customer_picker = false;
                self.finance.recycle_detail_id = None;
                self.finance.recycle_void = None;
                self.print_preview = None;
                self.attachment_preview = None;
                self.repair.void_event_id = None;
                self.toast.success(message);
                self.refresh();
            }
            ResultData::Text(s) => self.toast.success(format!("已完成: {s}")),
                ResultData::Unit => {
                    self.toast.success("操作成功");
                    self.refresh();
                }
            },
            Err(e) => self.toast.error(e),
        }
    }

    pub(crate) fn refresh(&mut self) {
        let Some(auth) = self.session.auth.clone() else { return };
        self.send(Task::LoadSettings);
        self.send(Task::ListDictionaries);
        self.send(Task::LoadModels);
        self.send(Task::ListSuppliers);
        if auth.can(Permission::Collect) {
            self.send(Task::ShiftCurrent);
            self.send(Task::ShiftList);
        }
        if auth.can(Permission::ReportDay) {
            self.send(Task::Dashboard { auth: auth.clone() });
            self.send(Task::SaleList { auth: auth.clone() });
        }
        if auth.can(Permission::ReportAll) {
            self.send(Task::ListIncomeExpenses { auth: auth.clone() });
        }
        if auth.can(Permission::Inventory) {
            self.send(Task::ListRecycleOrders { auth: auth.clone() });
        }
        if auth.can(Permission::RepairCreate) {
            self.send(Task::ListRepairs {
                auth: auth.clone(),
                keyword: String::new(),
                status: self.repair.repair_status,
            });
        }
        self.send(Task::ListParts {
            keyword: String::new(),
        });
        if auth.can(Permission::Purchase) {
            self.send(Task::PurchaseList { auth: auth.clone() });
        }
        if auth.can(Permission::ReportAll) {
            self.send(Task::Reports { auth: auth.clone() });
        }
        if auth.can(Permission::ManageUsers) {
            self.send(Task::ListUsers { auth: auth.clone() });
        }
        if auth.can(Permission::Inventory) {
            self.send(Task::ListStocktakes { auth: auth.clone() });
        }
        self.send(Task::Customers {
            auth,
            keyword: String::new(),
        });
    }

    pub(crate) fn with_auth<F: FnOnce(&AuthContext) -> Task>(&mut self, f: F) {
        if let Some(auth) = self.session.auth.clone() {
            self.send(f(&auth));
        }
    }

    // -- input helpers ------------------------------------------------------

    /// The only `App` field that borrows GPUI input state. States are created
    /// on first render, when a `Window` is available.
    pub(crate) fn ensure_input(
        &mut self,
        key: &str,
        placeholder: &str,
        default: &str,
        masked: bool,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        if self.inputs.contains_key(key) {
            return;
        }
        let state = cx.new(|cx| {
            let s = InputState::new(window, cx)
                .placeholder(placeholder)
                .default_value(default);
            if masked { s.masked(true) } else { s }
        });
        self.inputs.insert(key.to_string(), state);
    }

    pub(crate) fn ensure_static_inputs(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) {
        for (key, placeholder, default, masked) in FIELDS {
            self.ensure_input(key, placeholder, default, *masked, window, cx);
        }
    }

    pub(crate) fn text(&self, key: &str, cx: &gpui_kit::App) -> String {
        self.inputs
            .get(key)
            .map(|s| s.read(cx).value().to_string())
            .unwrap_or_default()
    }

    pub(crate) fn set_text(&self, key: &str, value: &str, window: &mut Window, cx: &mut gpui_kit::App) {
        if let Some(state) = self.inputs.get(key) {
            state.update(cx, |s, cx| s.set_value(value, window, cx));
        }
    }

    pub(crate) fn input_el(&self, key: &str) -> AnyElement {
        match self.inputs.get(key) {
            Some(state) => Input::new(state).into_any_element(),
            None => div().into_any_element(),
        }
    }

    pub(crate) fn set_input_placeholder(
        &self,
        key: &str,
        placeholder: &str,
        window: &mut Window,
        cx: &mut gpui_kit::App,
    ) {
        if let Some(state) = self.inputs.get(key) {
            state.update(cx, |s, cx| {
                s.set_placeholder(placeholder.to_string(), window, cx);
            });
        }
    }

    // -- derived data -------------------------------------------------------

    /// 近 N 天真实零售营收序列（元），用于趋势图
    pub(crate) fn revenue_series(&self, days: usize) -> (Vec<f32>, Vec<String>) {
        let today = Local::now().date_naive();
        let dates: Vec<_> = (0..days)
            .map(|i| today - Duration::days((days - 1 - i) as i64))
            .collect();
        let labels: Vec<String> = dates.iter().map(|d| d.format("%m/%d").to_string()).collect();
        let mut values = vec![0.0_f32; days];
        for sale in &self.data.sales {
            if sale.created_at.len() < 10 || matches!(sale.status.as_str(), "void" | "returned") {
                continue;
            }
            for (i, date) in dates.iter().enumerate() {
                if sale.created_at.starts_with(&date.format("%Y-%m-%d").to_string()) {
                    values[i] += sale.total as f32 / 100.0;
                }
            }
        }
        (values, labels)
    }

    pub(crate) fn kanban_column(status: RepairStatus) -> usize {
        match status {
            RepairStatus::Pending | RepairStatus::Inspect | RepairStatus::Quoted => 0,
            RepairStatus::Repairing | RepairStatus::Outsourced => 1,
            RepairStatus::Ready => 2,
            _ => 3,
        }
    }

    pub(crate) fn in_date_range(&self, created_at: &str) -> bool {
        if self.repair.repair_date == 0 || created_at.len() < 10 {
            return true;
        }
        let today = Local::now().date_naive();
        let from = if self.repair.repair_date == 1 {
            today
        } else {
            today - Duration::days(6)
        };
        created_at[..10].to_string() >= from.format("%Y-%m-%d").to_string()
    }

    pub(crate) fn part_in_category(part: &PartRow, categories: &[String], tab: usize) -> bool {
        if tab == 0 {
            return true;
        }
        categories
            .get(tab - 1)
            .map_or(true, |name| part.category.trim() == name.trim())
    }
}

impl Render for App {
    fn render(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        self.ensure_static_inputs(window, cx);
        self.sync_toast_auto_hide(cx);
        let p = Palette::new(self.dark);
        let content = self.root_view(window, cx);
        let overlay = self.dialogs_view(window, cx);
        div()
            .relative()
            .w_full()
            .h_full()
            .bg(p.bg)
            .text_size(px(TEXT_BODY))
            .text_color(p.text)
            .child(content)
            .child(overlay)
    }
}
