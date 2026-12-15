use crate::db::{db_path, SqlitePool};
use crate::domain::*;
use crate::task::{Backend, ResultData, Task, TaskResult};
use chrono::{Duration, Local};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use gpui_kit::InteractiveElement;
use std::collections::HashMap;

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
    Reports,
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
            Self::Reports => "数据报表",
            Self::Settings => "设置",
        }
    }
    fn glyph(self) -> &'static str {
        match self {
            Self::Dashboard => "⌂",
            Self::Repairs => "▤",
            Self::Inventory => "◇",
            Self::Purchase => "□",
            Self::Sale => "▣",
            Self::Customers => "◉",
            Self::Reports => "▧",
            Self::Settings => "⚙",
        }
    }
    const ALL: [Page; 8] = [
        Page::Dashboard,
        Page::Repairs,
        Page::Inventory,
        Page::Purchase,
        Page::Sale,
        Page::Customers,
        Page::Reports,
        Page::Settings,
    ];
}

#[derive(Clone, Copy)]
struct Palette {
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
            }
        }
    }

    fn status(self, status: RepairStatus) -> Hsla {
        match status {
            RepairStatus::Pending => self.muted,
            RepairStatus::Inspect | RepairStatus::Repairing | RepairStatus::Outsourced => {
                self.primary
            }
            RepairStatus::Quoted => self.warning,
            RepairStatus::Ready | RepairStatus::Done => self.success,
            RepairStatus::Unrepairable | RepairStatus::Cancelled => self.danger,
        }
    }

    fn text_tone(self, text: &str) -> Hsla {
        match text {
            "received" | "paid" | "done" | "ready" => self.success,
            "partial" | "credit" | "quoted" | "repairing" | "inspect" => self.warning,
            "void" | "cancelled" | "returned" | "partial_return" => self.danger,
            _ => self.muted,
        }
    }
}

// ---------------------------------------------------------------------------
// Form row helpers (only the mutable counters live here; text lives in `inputs`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
struct QuoteRow {
    qty: i64,
}
#[derive(Clone, Debug, Default)]
struct PurchaseLineRow {
    qty: i64,
}
#[derive(Clone, Debug, Default)]
struct CartItem {
    part_id: String,
    price: String,
    qty: i64,
}

// Static input registry: (key, placeholder, default, masked)
const FIELDS: &[(&str, &str, &str, bool)] = &[
    ("user", "手机号 / 账号", "admin", false),
    ("pass", "请输入密码", "", true),
    ("search", "搜索工单 / 配件 / IMEI", "", false),
    ("repair_kw", "工单号 / 机型 / 故障", "", false),
    ("part_kw", "配件名称 / 编码", "", false),
    ("sale_kw", "扫码 / 搜索配件", "", false),
    ("discount", "0.00", "", false),
    ("part_sku", "请输入 SKU", "", false),
    ("part_name", "请输入配件名称", "", false),
    ("part_cat", "如：屏幕", "", false),
    ("part_brand", "请输入品牌", "", false),
    ("part_price", "0.00", "", false),
    ("part_min", "0", "", false),
    ("part_compat", "机型ID，逗号分隔", "", false),
    ("rep_customer", "请输入客户姓名", "", false),
    ("rep_phone", "手机号 / 座机", "", false),
    ("rep_imei", "请输入 IMEI", "", false),
    ("rep_fault", "请描述故障现象与客户诉求", "", false),
    ("pay_amount", "0.00", "", false),
    ("consume_qty", "1", "1", false),
    ("supplier", "请输入供应商名称", "", false),
    ("cust_name", "请输入客户姓名", "", false),
    ("cust_phone", "请输入手机号", "", false),
];

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

pub struct App {
    backend: Backend,
    auth: Option<AuthContext>,
    page: Page,
    dark: bool,
    show_password: bool,
    remember_me: bool,
    toast: Option<String>,
    models: Vec<Model>,
    parts: Vec<PartRow>,
    repairs: Vec<RepairRow>,
    purchases: Vec<PurchaseRow>,
    sales: Vec<SaleRow>,
    customers: Vec<CustomerRow>,
    dashboard: DashboardData,
    reports: ReportData,
    detail: Option<RepairDetail>,
    detail_open: bool,
    selected_repair: Option<String>,
    repair_status: Option<RepairStatus>,
    repair_engineer: String,
    repair_date: usize,
    repair_tab: usize,
    inventory_tab: usize,
    purchase_tab: usize,
    sale_category: usize,
    show_part: bool,
    show_repair: bool,
    show_quote: bool,
    show_consume: bool,
    show_payment: bool,
    show_purchase: bool,
    show_customer: bool,
    part_form_id: Option<String>,
    repair_step: usize,
    repair_form_model_idx: usize,
    repair_customer_type: String,
    repair_channel: String,
    quote_rows: Vec<QuoteRow>,
    consume_part: usize,
    consume_charge: ChargeType,
    pay_method: PaymentMethod,
    purchase_lines: Vec<PurchaseLineRow>,
    sale_cart: Vec<CartItem>,
    sale_method: PaymentMethod,
    sale_customer_id: String,
    inputs: HashMap<String, Entity<InputState>>,
}

impl App {
    pub fn new(cx: &mut gpui_kit::Context<Self>, pool: SqlitePool) -> Self {
        let _ = cx;
        let mut app = Self {
            backend: Backend::new(pool),
            auth: None,
            page: Page::Dashboard,
            dark: false,
            show_password: false,
            remember_me: true,
            toast: None,
            models: Vec::new(),
            parts: Vec::new(),
            repairs: Vec::new(),
            purchases: Vec::new(),
            sales: Vec::new(),
            customers: Vec::new(),
            dashboard: DashboardData::default(),
            reports: ReportData::default(),
            detail: None,
            detail_open: false,
            selected_repair: None,
            repair_status: None,
            repair_engineer: String::new(),
            repair_date: 0,
            repair_tab: 0,
            inventory_tab: 0,
            purchase_tab: 0,
            sale_category: 0,
            show_part: false,
            show_repair: false,
            show_quote: false,
            show_consume: false,
            show_payment: false,
            show_purchase: false,
            show_customer: false,
            part_form_id: None,
            repair_step: 0,
            repair_form_model_idx: 0,
            repair_customer_type: "个人".into(),
            repair_channel: "到店".into(),
            quote_rows: Vec::new(),
            consume_part: 0,
            consume_charge: ChargeType::Normal,
            pay_method: PaymentMethod::Cash,
            purchase_lines: Vec::new(),
            sale_cart: Vec::new(),
            sale_method: PaymentMethod::Cash,
            sale_customer_id: String::new(),
            inputs: HashMap::new(),
        };
        app.send(Task::LoadModels);
        app
    }

    // -- backend bridge -----------------------------------------------------

    fn send(&mut self, task: Task) {
        let result = self.backend.execute(task);
        self.apply_result(result);
    }

    fn apply_result(&mut self, r: TaskResult) {
        match r.result {
            Ok(data) => match data {
                ResultData::LoggedIn(auth) => {
                    self.auth = Some(auth);
                    self.toast = None;
                    self.refresh();
                }
                ResultData::Models(v) => self.models = v,
                ResultData::Parts(v) => self.parts = v,
                ResultData::Repairs(v) => self.repairs = v,
                ResultData::RepairDetail(v) => {
                    self.detail = Some(v);
                    self.detail_open = true;
                }
                ResultData::Purchases(v) => self.purchases = v,
                ResultData::Sales(v) => self.sales = v,
                ResultData::Customers(v) => self.customers = v,
                ResultData::Dashboard(v) => self.dashboard = v,
                ResultData::Reports(v) => self.reports = v,
                ResultData::Text(s) => self.toast = Some(format!("已完成: {s}")),
                ResultData::Unit => {
                    self.toast = Some("保存成功".into());
                    self.refresh();
                }
            },
            Err(e) => self.toast = Some(e),
        }
    }

    fn refresh(&mut self) {
        let Some(auth) = self.auth.clone() else { return };
        self.send(Task::Dashboard { auth: auth.clone() });
        self.send(Task::ListRepairs {
            auth: auth.clone(),
            keyword: String::new(),
            status: self.repair_status,
        });
        self.send(Task::ListParts {
            keyword: String::new(),
        });
        self.send(Task::PurchaseList { auth: auth.clone() });
        self.send(Task::SaleList { auth: auth.clone() });
        self.send(Task::Customers {
            auth,
            keyword: String::new(),
        });
        if self.page == Page::Reports {
            if let Some(auth) = self.auth.clone() {
                self.send(Task::Reports { auth });
            }
        }
    }

    fn with_auth<F: FnOnce(&AuthContext) -> Task>(&mut self, f: F) {
        if let Some(auth) = self.auth.clone() {
            self.send(f(&auth));
        }
    }

    // -- input helpers ------------------------------------------------------

    /// The only `App` field that borrows GPUI input state. States are created
    /// on first render, when a `Window` is available.
    fn ensure_input(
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

    fn ensure_static_inputs(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) {
        for (key, placeholder, default, masked) in FIELDS {
            self.ensure_input(key, placeholder, default, *masked, window, cx);
        }
    }

    fn text(&self, key: &str, cx: &gpui_kit::App) -> String {
        self.inputs
            .get(key)
            .map(|s| s.read(cx).value().to_string())
            .unwrap_or_default()
    }

    fn set_text(&self, key: &str, value: &str, window: &mut Window, cx: &mut gpui_kit::App) {
        if let Some(state) = self.inputs.get(key) {
            state.update(cx, |s, cx| s.set_value(value, window, cx));
        }
    }

    fn input_el(&self, key: &str) -> AnyElement {
        match self.inputs.get(key) {
            Some(state) => Input::new(state).into_any_element(),
            None => div().into_any_element(),
        }
    }

    // -- derived data -------------------------------------------------------

    /// 近 N 天真实零售营收序列（元），用于趋势图
    fn revenue_series(&self, days: usize) -> (Vec<f32>, Vec<String>) {
        let today = Local::now().date_naive();
        let dates: Vec<_> = (0..days)
            .map(|i| today - Duration::days((days - 1 - i) as i64))
            .collect();
        let labels: Vec<String> = dates.iter().map(|d| d.format("%m/%d").to_string()).collect();
        let mut values = vec![0.0_f32; days];
        for sale in &self.sales {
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

    fn kanban_column(status: RepairStatus) -> usize {
        match status {
            RepairStatus::Pending | RepairStatus::Inspect | RepairStatus::Quoted => 0,
            RepairStatus::Repairing | RepairStatus::Outsourced => 1,
            RepairStatus::Ready => 2,
            _ => 3,
        }
    }

    fn in_date_range(&self, created_at: &str) -> bool {
        if self.repair_date == 0 || created_at.len() < 10 {
            return true;
        }
        let today = Local::now().date_naive();
        let from = if self.repair_date == 1 {
            today
        } else {
            today - Duration::days(6)
        };
        created_at[..10].to_string() >= from.format("%Y-%m-%d").to_string()
    }

    fn part_in_category(part: &PartRow, tab: usize) -> bool {
        match tab {
            1 => part.category.contains("屏"),
            2 => part.category.contains("电池"),
            3 => part.category.contains("摄像头"),
            4 => part.category.contains("排线"),
            5 => part.category.contains("壳") || part.category.contains("外"),
            _ => true,
        }
    }

    // -----------------------------------------------------------------------
    // Root render
    // -----------------------------------------------------------------------

    fn root_view(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        self.ensure_static_inputs(window, cx);
        if self.auth.is_none() {
            self.login_view(window, cx).into_any_element()
        } else {
            self.shell_view(window, cx).into_any_element()
        }
    }

    // -- login --------------------------------------------------------------

    fn login_view(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let brand = v_flex()
            .w(relative(0.55))
            .h_full()
            .bg(p.ink)
            .justify_center()
            .items_center()
            .child(
                v_flex()
                    .items_center()
                    .gap(px(14.))
                    .child(
                        div()
                            .w(px(64.))
                            .h(px(64.))
                            .rounded(px(16.))
                            .bg(p.primary)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Label::new("FS")
                                    .text_size(px(24.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0xffffff)),
                            ),
                    )
                    .child(
                        Label::new("FixStock")
                            .text_size(px(42.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xffffff)),
                    )
                    .child(
                        Label::new("手机维修 · 进销存一体化")
                            .text_size(px(24.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff).alpha(0.88)),
                    )
                    .child(
                        Label::new("工单、配件、客户、营收，一屏掌控")
                            .text_size(px(14.))
                            .text_color(rgb(0xffffff).alpha(0.62)),
                    )
                    .child(
                        div()
                            .mt(px(24.))
                            .w(px(220.))
                            .h(px(2.))
                            .bg(p.cyan.alpha(0.7)),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(24.))
                    .child(
                        Label::new("FixStock · 智慧门店管理系统")
                            .text_size(px(12.))
                            .text_color(rgb(0xffffff).alpha(0.45)),
                    ),
            );

        let card = v_flex()
            .w(px(420.))
            .rounded(px(18.))
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_sm()
            .p(px(28.))
            .gap(px(14.))
            .child(
                v_flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        Label::new("欢迎回来")
                            .text_size(px(26.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("登录 FixStock 工作台")
                            .text_size(px(13.))
                            .text_color(p.muted),
                    ),
            )
            .child(self.login_field("账号", "user", window, cx))
            .child(self.password_field(window, cx))
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(self.check_button("记住我", self.remember_me, cx.listener(
                        |this, _, _, cx| {
                            this.remember_me = !this.remember_me;
                            cx.notify();
                        },
                    )))
                    .child(
                        Button::new("forgot")
                            .link()
                            .label("忘记密码？")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toast = Some("请联系管理员重置密码".into());
                                cx.notify();
                            })),
                    ),
            )
            .child(
                Button::new("login-submit")
                    .primary()
                    .label("登 录")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let username = this.text("user", cx);
                        let password = this.text("pass", cx);
                        this.send(Task::Login { username, password });
                        cx.notify();
                    })),
            )
            .child(self.toast_banner(&p, cx));

        let footer = v_flex()
            .items_center()
            .gap(px(10.))
            .child(div().w_full().h(px(1.)).bg(p.border))
            .child(Label::new("其他登录方式").text_size(px(12.)).text_color(p.muted))
            .child(
                h_flex()
                    .gap(px(10.))
                    .child(
                        Button::new("sms-login")
                            .ghost()
                            .label("验证码登录")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toast = Some("验证码登录暂未开放，请使用账号密码".into());
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("wechat-login")
                            .ghost()
                            .label("企业微信")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toast = Some("企业微信登录暂未开放，请使用账号密码".into());
                                cx.notify();
                            })),
                    ),
            )
            .child(
                Label::new("还没有账号？申请试用")
                    .text_size(px(12.))
                    .text_color(p.primary),
            );

        h_flex()
            .w_full()
            .h_full()
            .bg(p.bg)
            .child(brand)
            .child(
                v_flex()
                    .flex_1()
                    .h_full()
                    .items_center()
                    .justify_center()
                    .gap(px(18.))
                    .child(card)
                    .child(footer),
            )
    }

    fn login_field(
        &self,
        title: &str,
        key: &str,
        _window: &mut Window,
        _cx: &mut gpui_kit::Context<Self>,
    ) -> impl IntoElement {
        let p = Palette::new(self.dark);
        h_flex()
            .items_center()
            .gap(px(10.))
            .child(
                Label::new(title)
                    .text_size(px(13.))
                    .text_color(p.muted)
                    .w(px(52.)),
            )
            .child(div().flex_1().child(self.input_el(key)))
    }

    fn password_field(
        &mut self,
        _window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let show = self.show_password;
        h_flex()
            .items_center()
            .gap(px(10.))
            .child(
                Label::new("密码")
                    .text_size(px(13.))
                    .text_color(p.muted)
                    .w(px(52.)),
            )
            .child(div().flex_1().child(self.input_el("pass")))
            .child(
                Button::new("toggle-pass")
                    .ghost()
                    .label(if show { "隐藏" } else { "显示" })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.show_password = !this.show_password;
                        let masked = !this.show_password;
                        if let Some(state) = this.inputs.get("pass") {
                            state.update(cx, |s, cx| s.set_masked(masked, window, cx));
                        }
                        cx.notify();
                    })),
            )
    }

    fn check_button(
        &self,
        label: &str,
        checked: bool,
        on_click: impl Fn(&gpui_kit::MouseDownEvent, &mut Window, &mut gpui_kit::App) + 'static,
    ) -> impl IntoElement {
        let p = Palette::new(self.dark);
        h_flex()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .on_mouse_down(gpui_kit::MouseButton::Left, on_click)
            .child(
                div()
                    .w(px(16.))
                    .h(px(16.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(if checked { p.primary } else { p.border })
                    .bg(if checked { p.primary } else { p.surface })
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Label::new(if checked { "✓" } else { "" })
                            .text_size(px(11.))
                            .text_color(rgb(0xffffff)),
                    ),
            )
            .child(Label::new(label).text_size(px(13.)).text_color(p.muted))
    }

    // -- shell --------------------------------------------------------------

    fn shell_view(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        h_flex()
            .w_full()
            .h_full()
            .bg(p.bg)
            .child(self.side_bar(cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .child(self.top_bar(window, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_scrollbar()
                            .bg(p.bg)
                            .p(px(20.))
                            .child(self.page_view(window, cx))
                            .child(div().h(px(16.))),
                    )
                    .child(self.status_bar()),
            )
    }

    fn side_bar(&self, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let mut items = v_flex().w(px(208.)).h_full().bg(p.ink).p(px(14.)).gap(px(4.));
        items = items
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(4.))
                    .pb(px(16.))
                    .child(
                        div()
                            .w(px(34.))
                            .h(px(34.))
                            .rounded(px(10.))
                            .bg(p.primary)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Label::new("FS")
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0xffffff)),
                            ),
                    )
                    .child(
                        Label::new("FixStock")
                            .text_size(px(17.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xffffff)),
                    ),
            )
            .child(div().h(px(1.)).bg(rgb(0xffffff).alpha(0.12)))
            .child(div().h(px(8.)));

        for page in Page::ALL {
            let active = self.page == page;
            let pg = page;
            items = items.child(
                div()
                    .w_full()
                    .px(px(12.))
                    .py(px(11.))
                    .rounded(px(10.))
                    .bg(if active { p.primary.opacity(0.32) } else { Hsla::transparent_black() })
                    .cursor_pointer()
                    .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(move |this, _, _, cx| {
                        this.page = pg;
                        if pg == Page::Reports {
                            this.with_auth(|a| Task::Reports { auth: a.clone() });
                        }
                        cx.notify();
                    }))
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                Label::new(pg.glyph())
                                    .text_size(px(16.))
                                    .text_color(if active {
                                        rgb(0xffffff)
                                    } else {
                                        rgb(0xffffff).alpha(0.62)
                                    })
                                    .w(px(20.)),
                            )
                            .child(
                                Label::new(pg.label())
                                    .text_size(px(13.))
                                    .font_weight(if active {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if active {
                                        rgb(0xffffff)
                                    } else {
                                        rgb(0xffffff).alpha(0.72)
                                    }),
                            ),
                    ),
            );
        }

        items.child(div().flex_1()).child(
            v_flex()
                .gap(px(4.))
                .px(px(12.))
                .py(px(12.))
                .child(div().h(px(1.)).bg(rgb(0xffffff).alpha(0.12)).mb(px(6.)))
                .child(Label::new("本地数据").text_size(px(11.)).text_color(rgb(0xffffff).alpha(0.5)))
                .child(
                    Label::new(db_path().display().to_string())
                        .text_size(px(10.))
                        .text_color(rgb(0xffffff).alpha(0.35)),
                ),
        )
    }

    fn top_bar(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let user = self.auth.as_ref().map(|a| a.username.clone()).unwrap_or_default();
        let initial = user.chars().next().unwrap_or('F').to_string();
        h_flex()
            .w_full()
            .h(px(64.))
            .bg(p.surface)
            .border_b_1()
            .border_color(p.border)
            .px(px(20.))
            .gap(px(12.))
            .items_center()
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(Label::new("FixStock").text_size(px(13.)).text_color(p.muted))
                    .child(Label::new("/").text_size(px(13.)).text_color(p.muted))
                    .child(
                        Label::new(self.page.label())
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text),
                    ),
            )
            .child(
                div()
                    .ml(px(16.))
                    .w(px(250.))
                    .child(self.input_el("search")),
            )
            .child(
                Button::new("global-search")
                    .ghost()
                    .label("搜索")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let kw = this.text("search", cx);
                        if !kw.trim().is_empty() {
                            this.set_text("repair_kw", &kw, window, cx);
                            this.set_text("part_kw", &kw, window, cx);
                            this.page = Page::Repairs;
                            this.refresh();
                        }
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .child(
                Button::new("backup")
                    .ghost()
                    .label("备份")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.with_auth(|a| Task::Backup { auth: a.clone() });
                        cx.notify();
                    })),
            )
            .child(
                Button::new("theme")
                    .ghost()
                    .label(if self.dark { "浅色" } else { "深色" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dark = !this.dark;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("logout")
                    .ghost()
                    .label("退出")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.auth = None;
                        this.detail = None;
                        this.detail_open = false;
                        cx.notify();
                    })),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .items_center()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(20.))
                    .bg(p.soft)
                    .child(
                        div()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded_full()
                            .bg(p.primary)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Label::new(initial)
                                    .text_size(px(12.))
                                    .text_color(rgb(0xffffff)),
                            ),
                    )
                    .child(Label::new(user).text_size(px(13.)).text_color(p.text)),
            )
    }

    fn status_bar(&self) -> impl IntoElement {
        let p = Palette::new(self.dark);
        h_flex()
            .w_full()
            .h(px(30.))
            .bg(p.surface)
            .border_t_1()
            .border_color(p.border)
            .px(px(20.))
            .items_center()
            .gap(px(8.))
            .child(Label::new("●").text_size(px(9.)).text_color(p.success))
            .child(
                Label::new(format!(
                    "本地运行 · 工单 {} · 配件 {} · 低库存 {}",
                    self.repairs.len(),
                    self.parts.len(),
                    self.dashboard.low_stock_count
                ))
                .text_size(px(11.))
                .text_color(p.muted),
            )
            .child(div().flex_1())
            .child(Label::new("v1.0.0").text_size(px(11.)).text_color(p.muted))
    }

    fn page_view(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        match self.page {
            Page::Dashboard => self.dashboard_view(window, cx).into_any_element(),
            Page::Repairs => self.repairs_view(window, cx).into_any_element(),
            Page::Inventory => self.inventory_view(window, cx).into_any_element(),
            Page::Purchase => self.purchase_view(window, cx).into_any_element(),
            Page::Sale => self.sale_view(window, cx).into_any_element(),
            Page::Customers => self.customers_view(window, cx).into_any_element(),
            Page::Reports => self.reports_view(window, cx).into_any_element(),
            Page::Settings => self.settings_view(window, cx).into_any_element(),
        }
    }

    // -- dashboard ----------------------------------------------------------

    fn dashboard_view(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let (series, _labels) = self.revenue_series(7);
        let repairing = self.repairs.iter().filter(|r| r.status == RepairStatus::Repairing).count();

        let head = h_flex()
            .w_full()
            .items_center()
            .child(page_title(&p, "经营总览", "手机维修 · 进销存一体化"))
            .child(div().flex_1())
            .child(
                Button::new("dash-new-repair")
                    .primary()
                    .label("＋ 新建维修单")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair_step = 0;
                        this.show_repair = true;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("dash-filter")
                    .ghost()
                    .label("新单筛选")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = Page::Repairs;
                        cx.notify();
                    })),
            );

        let kpis = h_flex()
            .w_full()
            .gap(px(12.))
            .child(kpi_card(&p, "今日维修单", &self.dashboard.today_repair_count.to_string(), p.primary, &[]))
            .child(kpi_card(&p, "维修中工单", &repairing.to_string(), p.cyan, &[]))
            .child(kpi_card(&p, "库存预警配件", &self.dashboard.low_stock_count.to_string(), p.warning, &[]))
            .child(kpi_card(&p, "今日营收", &fmt_money(self.dashboard.today_revenue), p.success, &series));

        // kanban
        let mut kanban = v_flex().gap(px(8.));
        let titles = ["待检测", "维修中", "待取机", "已完结"];
        let tones = [p.muted, p.primary, p.warning, p.success];
        let mut columns = h_flex().w_full().gap(px(10.));
        for (col, title) in titles.iter().enumerate() {
            let mut cell = v_flex().flex_1().min_w(px(0.)).gap(px(6.));
            cell = cell.child(pill(&p, title, tones[col]));
            let items: Vec<_> = self
                .repairs
                .iter()
                .filter(|r| Self::kanban_column(r.status) == col)
                .take(4)
                .collect();
            if items.is_empty() {
                cell = cell.child(placeholder(&p, "暂无工单"));
            }
            for r in items {
                cell = cell.child(
                    v_flex()
                        .rounded(px(10.))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .p(px(10.))
                        .gap(px(3.))
                        .child(
                            h_flex()
                                .gap(px(6.))
                                .child(Label::new("▤").text_size(px(12.)).text_color(p.primary))
                                .child(Label::new("●").text_size(px(9.)).text_color(tones[col])),
                        )
                        .child(Label::new(r.device.clone()).text_size(px(12.)).text_color(p.text))
                        .child(Label::new(r.customer_name.clone()).text_size(px(11.)).text_color(p.muted))
                        .child(Label::new(r.order_no.clone()).text_size(px(10.)).text_color(p.muted)),
                );
            }
            columns = columns.child(cell);
        }
        kanban = kanban.child(columns);

        // parts glance table
        let mut part_rows = self.parts.clone();
        part_rows.sort_by_key(|part| (part.qty > part.min_qty, part.qty));
        let mut glance = v_flex().gap(px(6.));
        glance = glance.child(table_header(
            &p,
            &["配件名称", "适用机型", "库存", "在途", "状态"],
            &[130., 130., 50., 40., 60.],
        ));
        for part in part_rows.into_iter().take(6) {
            let cells = vec![
                text_cell(&p, part.name, 130., p.text),
                text_cell(&p, part.compat, 130., p.muted),
                text_cell(&p, part.qty.to_string(), 50., p.text),
                text_cell(&p, "—".into(), 40., p.muted),
                pill_cell(&p, if part.qty <= part.min_qty { "预警" } else { "正常" }, 60.,
                    if part.qty <= part.min_qty { p.warning } else { p.success }),
            ];
            glance = glance.child(table_row(&p, cells, false));
        }

        let (chart_values, chart_labels) = self.revenue_series(7);
        let trend = trend_chart(&p, &chart_values, &chart_labels, p.cyan);

        let status_counts = self.dashboard.status_counts.clone();
        let mut share_items: Vec<(String, f32, Hsla)> = status_counts
            .iter()
            .map(|(s, c)| (RepairStatus::parse(s).label().to_string(), *c as f32, self_palette_status(&p, s)))
            .collect();
        if share_items.is_empty() {
            share_items.push(("暂无进行中工单".into(), 1.0, p.border));
        }
        let donut = share_chart(&p, &share_items);

        v_flex()
            .w_full()
            .gap(px(12.))
            .child(head)
            .child(kpis)
            .child(
                h_flex()
                    .w_full()
                    .gap(px(14.))
                    .items_start()
                    .child(div().flex_1().min_w(px(0.)).child(panel(&p, "维修工单进度", kanban)))
                    .child(div().w(px(380.)).child(panel(&p, "配件进销存", glance))),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap(px(14.))
                    .items_start()
                    .child(div().flex_1().min_w(px(0.)).child(panel(&p, "近 7 天营收趋势（元）", trend)))
                    .child(div().w(px(380.)).child(panel(&p, "工单状态占比", donut))),
            )
    }

    // -- repairs ------------------------------------------------------------

    fn repairs_view(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let head = h_flex()
            .w_full()
            .items_center()
            .child(page_title(&p, "维修工单", "全流程跟踪 · 检测 / 维修 / 取机"))
            .child(div().flex_1())
            .child(
                Button::new("rep-new")
                    .primary()
                    .label("＋ 新建维修单")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair_step = 0;
                        this.show_repair = true;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("rep-refresh")
                    .ghost()
                    .label("刷新")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.refresh();
                        cx.notify();
                    })),
            );

        let tabs = ["全部", "待检测", "维修中", "待取机", "已完结"];
        let mut tab_row = h_flex().items_center().gap(px(4.));
        for (idx, label) in tabs.iter().enumerate() {
            let active = self.repair_tab == idx;
            let i = idx;
            tab_row = tab_row.child(
                div()
                    .px(px(12.))
                    .py(px(8.))
                    .cursor_pointer()
                    .border_b_2()
                    .border_color(if active { p.primary } else { p.border })
                    .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(move |this, _, _, cx| {
                        this.repair_tab = i;
                        cx.notify();
                    }))
                    .child(
                        Label::new(*label)
                            .text_size(px(13.))
                            .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                            .text_color(if active { p.primary } else { p.muted }),
                    ),
            );
        }

        let mut engineers: Vec<String> = self
            .repairs
            .iter()
            .map(|r| r.technician_name.clone())
            .filter(|n| !n.is_empty())
            .collect();
        engineers.sort();
        engineers.dedup();
        let engineer = self.repair_engineer.clone();
        let filter_row = h_flex()
            .w_full()
            .items_center()
            .gap(px(10.))
            .child(tab_row)
            .child(div().flex_1())
            .child(div().w(px(180.)).child(self.input_el("repair_kw")))
            .child(cycle_button(
                &p,
                format!("日期:{}", ["全部", "今日", "近7天"][self.repair_date]),
                cx.listener(move |this, _, _, cx| {
                    this.repair_date = (this.repair_date + 1) % 3;
                    cx.notify();
                }),
            ))
            .child(cycle_button(
                &p,
                if engineer.is_empty() { "工程师:全部".into() } else { format!("工程师:{}", engineer) },
                cx.listener(move |this, _, _, cx| {
                    let names: Vec<String> = {
                        let mut n: Vec<String> = this
                            .repairs
                            .iter()
                            .map(|r| r.technician_name.clone())
                            .filter(|x| !x.is_empty())
                            .collect();
                        n.sort();
                        n.dedup();
                        n
                    };
                    let current = this.repair_engineer.clone();
                    this.repair_engineer = match names.iter().position(|n| *n == current) {
                        Some(i) if i + 1 < names.len() => names[i + 1].clone(),
                        _ => String::new(),
                    };
                    cx.notify();
                }),
            ));

        let keyword = self.text("repair_kw", cx);
        let selected = self.selected_repair.clone();
        let repairs: Vec<RepairRow> = self
            .repairs
            .iter()
            .filter(|r| match self.repair_tab {
                1 => matches!(r.status, RepairStatus::Pending | RepairStatus::Inspect | RepairStatus::Quoted),
                2 => matches!(r.status, RepairStatus::Repairing | RepairStatus::Outsourced),
                3 => r.status == RepairStatus::Ready,
                4 => r.status == RepairStatus::Done,
                _ => true,
            })
            .filter(|r| self.repair_engineer.is_empty() || r.technician_name == self.repair_engineer)
            .filter(|r| {
                keyword.is_empty()
                    || r.order_no.contains(&keyword)
                    || r.device.contains(&keyword)
                    || r.fault_desc.contains(&keyword)
            })
            .filter(|r| self.in_date_range(&r.created_at))
            .cloned()
            .collect();

        let mut table = v_flex().gap(px(2.));
        table = table.child(table_header(
            &p,
            &["工单号", "机型/IMEI", "故障描述", "客户", "工程师", "状态", "金额", "操作"],
            &[110., 120., 160., 70., 70., 80., 70., 60.],
        ));
        for r in &repairs {
            let id = r.id.clone();
            let order = r.order_no.clone();
            let fee = format!("{:.2}", r.final_fee as f64 / 100.0);
            let active = selected.as_deref() == Some(r.id.as_str());
            let cells = vec![
                text_cell(&p, r.order_no.clone(), 110., if active { p.primary } else { p.text }),
                text_cell(&p, r.device.clone(), 120., p.text),
                text_cell(&p, r.fault_desc.clone(), 160., p.muted),
                text_cell(&p, r.customer_name.clone(), 70., p.text),
                text_cell(&p, r.technician_name.clone(), 70., p.text),
                pill_cell(&p, r.status.label(), 80., p.status(r.status)),
                text_cell(&p, fmt_money(r.final_fee), 70., p.text),
                div().w(px(60.)).child(
                    Button::new(format!("view-{}", r.id))
                        .ghost()
                        .label(if active { "已选" } else { "查看" })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.selected_repair = Some(id.clone());
                            this.set_text("pay_amount", &fee, window, cx);
                            let rid = id.clone();
                            this.with_auth(|a| Task::RepairDetail { auth: a.clone(), id: rid });
                            cx.notify();
                        })),
                )
                .into_any_element(),
            ];
            table = table.child(table_row(&p, cells, active));
            let _ = &order;
        }
        if repairs.is_empty() {
            table = table.child(placeholder(&p, "暂无符合条件的工单"));
        }

        let detail = self.detail.clone();
        let detail_panel = self.repair_detail_panel(window, cx, &repairs, detail.as_ref());

        v_flex()
            .w_full()
            .gap(px(12.))
            .child(head)
            .child(filter_row)
            .child(
                h_flex()
                    .w_full()
                    .gap(px(14.))
                    .items_start()
                    .child(div().flex_1().min_w(px(0.)).child(panel(&p, "工单列表", table)))
                    .child(div().w(px(360.)).child(detail_panel)),
            )
    }

    fn repair_detail_panel(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
        repairs: &[RepairRow],
        detail: Option<&RepairDetail>,
    ) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let id = self.selected_repair.clone();
        let row = repairs.iter().find(|r| Some(r.id.as_str()) == id.as_deref());
        let mut body = v_flex().gap(px(8.));
        let Some(r) = row else {
            body = body.child(placeholder(&p, "请选择左侧工单查看详情"));
            return panel(&p, "工单详情", body);
        };
        body = body
            .child(Label::new("机型型号 · IMEI").text_size(px(11.)).text_color(p.muted))
            .child(Label::new(r.device.clone()).text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text))
            .child(placeholder(&p, "＋ 故障照片"))
            .child(Label::new("检测结论").text_size(px(11.)).text_color(p.muted))
            .child(Label::new(r.fault_desc.clone()).text_size(px(13.)).text_color(p.text))
            .child(Label::new("维修配件清单").text_size(px(11.)).text_color(p.muted));
        if let Some(d) = detail {
            for (name, qty, cost, _) in &d.usages {
                body = body.child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .child(Label::new(name.clone()).text_size(px(12.)).text_color(p.text))
                        .child(
                            Label::new(format!("×{qty}  {}", fmt_money(*cost)))
                                .text_size(px(11.))
                                .text_color(p.muted),
                        ),
                );
            }
            if d.usages.is_empty() {
                body = body.child(Label::new("暂未领料").text_size(px(12.)).text_color(p.muted));
            }
            body = body.child(Label::new("费用明细").text_size(px(11.)).text_color(p.muted));
            for (name, qty, price) in &d.quote {
                body = body.child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .child(Label::new(name.clone()).text_size(px(12.)).text_color(p.text))
                        .child(
                            Label::new(format!("×{qty}  {}", fmt_money(*price)))
                                .text_size(px(11.))
                                .text_color(p.muted),
                        ),
                );
            }
            body = body.child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .child(Label::new("应收合计").text_size(px(13.)).text_color(p.text))
                    .child(
                        Label::new(fmt_money(d.final_fee))
                            .text_size(px(18.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.primary),
                    ),
            );
            body = body.child(Label::new("进度时间轴").text_size(px(11.)).text_color(p.muted));
            for (from, to, note) in d.logs.iter().rev().take(5) {
                body = body.child(
                    h_flex()
                        .gap(px(6.))
                        .child(Label::new("●").text_size(px(9.)).text_color(p.primary))
                        .child(
                            Label::new(format!("{from} → {to} · {note}"))
                                .text_size(px(11.))
                                .text_color(p.muted),
                        ),
                );
            }
        } else {
            body = body.child(Label::new("点击「详情」加载费用与时间轴").text_size(px(12.)).text_color(p.muted));
        }

        if let Some(id) = id {
            let rid = id.clone();
            body = body.child(
                h_flex()
                    .gap(px(8.))
                    .child(
                        Button::new("finish-repair")
                            .primary()
                            .label("完成维修")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let amount = parse_money_cents(&this.text("pay_amount", cx)).unwrap_or(0);
                                let rid = rid.clone();
                                this.with_auth(|a| Task::Finish {
                                    auth: a.clone(),
                                    id: rid,
                                    final_fee: amount,
                                });
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("notify-pickup")
                            .ghost()
                            .label("通知取机")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toast = Some("已通知客户取机".into());
                                cx.notify();
                            })),
                    ),
            );
            let actions = ["详情", "开始检测", "报价", "客户确认", "领料", "定金/收款", "退款", "取消"];
            let mut action_row = h_flex().gap(px(6.)).flex_wrap();
            for action in actions {
                let a = action;
                let rid = id.clone();
                action_row = action_row.child(
                    Button::new(format!("act-{}", action))
                        .ghost()
                        .label(action)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            match a {
                                "详情" => this.with_auth(|auth| Task::RepairDetail { auth: auth.clone(), id: rid.clone() }),
                                "开始检测" => this.with_auth(|auth| Task::StartInspect { auth: auth.clone(), id: rid.clone() }),
                                "报价" => this.show_quote = true,
                                "客户确认" => this.with_auth(|auth| Task::ConfirmQuote { auth: auth.clone(), id: rid.clone() }),
                                "领料" => this.show_consume = true,
                                "定金/收款" | "退款" => this.show_payment = true,
                                "取消" => this.with_auth(|auth| Task::CancelRepair {
                                    auth: auth.clone(), id: rid.clone(), reason: "门店取消".into(),
                                }),
                                _ => {}
                            }
                            cx.notify();
                        })),
                );
            }
            body = body.child(action_row);
        }
        let _ = window;
        panel(&p, "工单详情", body)
    }

    // -- inventory ----------------------------------------------------------

    fn inventory_view(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let head = h_flex()
            .w_full()
            .items_center()
            .child(page_title(&p, "配件库存", "多门店 · 实时库存与预警"))
            .child(div().flex_1())
            .child(
                Button::new("inv-new")
                    .primary()
                    .label("＋ 配件入库")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.part_form_id = None;
                        for (k, _, d, _) in FIELDS {
                            if k.starts_with("part_") {
                                this.set_text(k, d, window, cx);
                            }
                        }
                        this.show_part = true;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("inv-out")
                    .ghost()
                    .label("出库登记")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toast = Some("出库请在维修工单中领料，或到销售开单登记".into());
                        cx.notify();
                    })),
            );

        let parts = self.parts.clone();
        let low_count = parts.iter().filter(|x| x.qty <= x.min_qty).count();
        let stock_cost: i64 = parts.iter().map(|x| x.qty * x.avg_cost).sum();
        let kpis = h_flex()
            .w_full()
            .gap(px(12.))
            .child(kpi_card(&p, "SKU 总数", &parts.len().to_string(), p.primary, &[]))
            .child(kpi_card(&p, "库存总成本", &format!("¥{:.2}", stock_cost as f64 / 10000.0), p.cyan, &[]))
            .child(kpi_card(&p, "低库存预警", &low_count.to_string(), p.warning, &[]))
            .child(kpi_card(&p, "零售出库单", &self.reports.sale_count.to_string(), p.success, &[]));

        let cats = ["全部", "屏幕", "电池", "摄像头", "排线", "外壳"];
        let mut cat_row = h_flex().items_center().gap(px(4.));
        for (idx, label) in cats.iter().enumerate() {
            let i = idx;
            let active = self.inventory_tab == idx;
            cat_row = cat_row.child(
                div()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .bg(if active { p.soft } else { Hsla::transparent_black() })
                    .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(move |this, _, _, cx| {
                        this.inventory_tab = i;
                        cx.notify();
                    }))
                    .child(
                        Label::new(*label)
                            .text_size(px(12.))
                            .text_color(if active { p.primary } else { p.muted }),
                    ),
            );
        }
        cat_row = cat_row.child(div().flex_1()).child(div().w(px(150.)).child(self.input_el("part_kw")));

        let keyword = self.text("part_kw", cx);
        let mut table = v_flex().gap(px(2.));
        table = table.child(table_header(
            &p,
            &["配件编码", "配件名称", "适用机型", "仓库", "成本价", "销售价", "库存", "在途", "状态/操作"],
            &[90., 120., 110., 50., 60., 60., 45., 40., 90.],
        ));
        for part in parts
            .iter()
            .filter(|x| Self::part_in_category(x, self.inventory_tab))
            .filter(|x| keyword.is_empty() || x.name.contains(&keyword) || x.sku.contains(&keyword))
        {
            let id = part.id.clone();
            let sku = part.sku.clone();
            let name = part.name.clone();
            let cat = part.category.clone();
            let price = format!("{:.2}", part.sale_price as f64 / 100.0);
            let min = part.min_qty.to_string();
            let compat = part.compat.clone();
            let low = part.qty <= part.min_qty;
            let cells = vec![
                text_cell(&p, part.sku.clone(), 90., p.primary),
                text_cell(&p, part.name.clone(), 120., p.text),
                text_cell(&p, part.compat.clone(), 110., p.muted),
                text_cell(&p, "主仓".into(), 50., p.muted),
                text_cell(&p, format!("{:.4}", part.avg_cost as f64 / 10000.0), 60., p.text),
                text_cell(&p, fmt_money(part.sale_price), 60., p.text),
                text_cell(&p, part.qty.to_string(), 45., if low { p.danger } else { p.text }),
                text_cell(&p, "—".into(), 40., p.muted),
                div()
                    .w(px(90.))
                    .child(
                        h_flex()
                            .gap(px(4.))
                            .child(pill(&p, if low { "预警" } else { "正常" }, if low { p.warning } else { p.success }))
                            .child(
                                Button::new(format!("edit-part-{}", part.id))
                                    .ghost()
                                    .label("编辑")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.part_form_id = Some(id.clone());
                                        this.set_text("part_sku", &sku, window, cx);
                                        this.set_text("part_name", &name, window, cx);
                                        this.set_text("part_cat", &cat, window, cx);
                                        this.set_text("part_brand", "", window, cx);
                                        this.set_text("part_price", &price, window, cx);
                                        this.set_text("part_min", &min, window, cx);
                                        this.set_text("part_compat", &compat, window, cx);
                                        this.show_part = true;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .into_any_element(),
            ];
            table = table.child(table_row(&p, cells, false));
        }

        // side panels
        let mut warn = v_flex().gap(px(6.));
        let low: Vec<_> = parts.iter().filter(|x| x.qty <= x.min_qty).take(5).collect();
        for part in &low {
            warn = warn.child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .child(Label::new("●").text_size(px(9.)).text_color(p.warning))
                    .child(Label::new(part.name.clone()).text_size(px(12.)).text_color(p.text))
                    .child(
                        Label::new(format!("{} / {}", part.qty, part.min_qty))
                            .text_size(px(11.))
                            .text_color(p.warning),
                    ),
            );
        }
        if low.is_empty() {
            warn = warn.child(Label::new("库存水位正常").text_size(px(12.)).text_color(p.success));
        }
        warn = warn.child(
            Button::new("go-purchase")
                .ghost()
                .label("前往补货")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.page = Page::Purchase;
                    cx.notify();
                })),
        );

        let mut activity = v_flex().gap(px(6.));
        for sale in self.sales.iter().take(3) {
            activity = activity.child(
                h_flex()
                    .gap(px(6.))
                    .child(Label::new("●").text_size(px(9.)).text_color(p.success))
                    .child(
                        Label::new(format!("销售单 {}  {}", sale.order_no, fmt_money(sale.total)))
                            .text_size(px(11.))
                            .text_color(p.text),
                    ),
            );
        }
        for repair in self.repairs.iter().take(2) {
            activity = activity.child(
                h_flex()
                    .gap(px(6.))
                    .child(Label::new("●").text_size(px(9.)).text_color(p.primary))
                    .child(
                        Label::new(format!("工单 {}  {}", repair.order_no, repair.status.label()))
                            .text_size(px(11.))
                            .text_color(p.text),
                    ),
            );
        }
        if self.sales.is_empty() && self.repairs.is_empty() {
            activity = activity.child(Label::new("暂无近期业务记录").text_size(px(12.)).text_color(p.muted));
        }

        let labels = ["屏幕", "电池", "摄像头", "排线", "其他"];
        let colors = [p.primary, p.cyan, p.success, p.warning, p.muted];
        let mut share_items: Vec<(String, f32, Hsla)> = Vec::new();
        for (label, color) in labels.iter().zip(colors.iter()) {
            let v: f32 = parts
                .iter()
                .filter(|x| {
                    if *label == "其他" {
                        !labels[..4].iter().any(|l| x.category.contains(l))
                    } else {
                        x.category.contains(label)
                    }
                })
                .map(|x| x.qty.max(0) as f32)
                .sum();
            share_items.push((label.to_string(), v, *color));
        }
        let share = share_chart(&p, &share_items);

        v_flex()
            .w_full()
            .gap(px(12.))
            .child(head)
            .child(kpis)
            .child(
                h_flex()
                    .w_full()
                    .gap(px(14.))
                    .items_start()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(8.))
                            .child(cat_row)
                            .child(panel(&p, "配件列表", table)),
                    )
                    .child(
                        v_flex()
                            .w(px(340.))
                            .gap(px(12.))
                            .child(panel(&p, "库存预警", warn))
                            .child(panel(&p, "近期业务动态", activity))
                            .child(panel(&p, "品类库存占比", share)),
                    ),
            )
    }

    // -- purchase -----------------------------------------------------------

    fn purchase_view(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let head = h_flex()
            .w_full()
            .items_center()
            .child(page_title(&p, "采购进货", "供应商 · 采购单 · 入库核验"))
            .child(div().flex_1())
            .child(
                Button::new("pur-new")
                    .primary()
                    .label("＋ 新建采购单")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.purchase_lines.clear();
                        this.set_text("supplier", "", window, cx);
                        this.show_purchase = true;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("pur-import")
                    .ghost()
                    .label("批量导入")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toast = Some("批量导入请通过新建采购单逐笔录入".into());
                        cx.notify();
                    })),
            );

        let orders = self.purchases.clone();
        let pending = orders.iter().filter(|x| x.status != "received").count();
        let amount: i64 = orders.iter().map(|x| x.total).sum();
        let suppliers: std::collections::BTreeSet<String> = orders.iter().map(|x| x.supplier.clone()).collect();
        let kpis = h_flex()
            .w_full()
            .gap(px(12.))
            .child(kpi_card(&p, "采购总额", &fmt_money(amount), p.primary, &[]))
            .child(kpi_card(&p, "待入库单数", &pending.to_string(), p.warning, &[]))
            .child(kpi_card(&p, "部分到货", &orders.iter().filter(|x| x.status == "partial").count().to_string(), p.cyan, &[]))
            .child(kpi_card(&p, "供应商数", &suppliers.len().to_string(), p.success, &[]));

        let tabs = ["全部", "待审核", "采购中", "待入库", "已完成"];
        let mut tab_row = h_flex().gap(px(4.));
        for (idx, label) in tabs.iter().enumerate() {
            let i = idx;
            let active = self.purchase_tab == idx;
            tab_row = tab_row.child(
                div()
                    .px(px(10.))
                    .py(px(7.))
                    .cursor_pointer()
                    .border_b_2()
                    .border_color(if active { p.primary } else { p.border })
                    .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(move |this, _, _, cx| {
                        this.purchase_tab = i;
                        cx.notify();
                    }))
                    .child(Label::new(*label).text_size(px(12.)).text_color(if active { p.primary } else { p.muted })),
            );
        }

        let mut table = v_flex().gap(px(2.));
        table = table.child(table_header(
            &p,
            &["采购单号", "供应商", "配件明细", "数量", "采购金额", "下单日期", "到货状态", "操作"],
            &[120., 110., 90., 50., 80., 110., 80., 50.],
        ));
        for po in orders.iter().filter(|x| match self.purchase_tab {
            1 => x.status == "draft",
            2 | 3 => x.status == "partial",
            4 => x.status == "received",
            _ => true,
        }) {
            let label = match po.status.as_str() {
                "draft" => "待审核",
                "partial" => "部分到货",
                "received" => "已完成",
                other => other,
            };
            let ono = po.order_no.clone();
            let sup = po.supplier.clone();
            let cells = vec![
                text_cell(&p, po.order_no.clone(), 120., p.primary),
                text_cell(&p, po.supplier.clone(), 110., p.text),
                text_cell(&p, "—".into(), 90., p.muted),
                text_cell(&p, "—".into(), 50., p.muted),
                text_cell(&p, fmt_money(po.total), 80., p.text),
                text_cell(&p, po.created_at.clone(), 110., p.muted),
                pill_cell(&p, label, 80., p.text_tone(label)),
                div().w(px(50.)).child(
                    Button::new(format!("view-po-{}", po.id))
                        .ghost()
                        .label("查看")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toast = Some(format!("采购单 {} · {}", ono, sup));
                            cx.notify();
                        })),
                )
                .into_any_element(),
            ];
            table = table.child(table_row(&p, cells, false));
        }

        let mut pending_list = v_flex().gap(px(6.));
        let pending_orders: Vec<_> = orders.iter().filter(|x| x.status != "received").take(6).collect();
        for po in &pending_orders {
            pending_list = pending_list.child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .child(Label::new("●").text_size(px(9.)).text_color(p.warning))
                    .child(Label::new(po.supplier.clone()).text_size(px(12.)).text_color(p.text))
                    .child(Label::new(fmt_money(po.total)).text_size(px(11.)).text_color(p.muted)),
            );
        }
        if pending_orders.is_empty() {
            pending_list = pending_list.child(Label::new("全部采购单已入库").text_size(px(12.)).text_color(p.success));
        }
        pending_list = pending_list.child(
            Button::new("side-new-po")
                .ghost()
                .label("新建采购单")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.show_purchase = true;
                    cx.notify();
                })),
        );

        use std::collections::BTreeMap;
        let mut by_supplier: BTreeMap<String, i64> = BTreeMap::new();
        for po in &orders {
            *by_supplier.entry(po.supplier.clone()).or_default() += po.total;
        }
        let colors = [p.primary, p.cyan, p.success, p.warning, p.muted, p.primary];
        let share_items: Vec<(String, f32, Hsla)> = by_supplier
            .iter()
            .zip(colors.iter().cycle())
            .map(|((name, v), c)| (name.clone(), *v as f32, *c))
            .collect();
        let share = share_chart(&p, &share_items);

        v_flex()
            .w_full()
            .gap(px(12.))
            .child(head)
            .child(kpis)
            .child(
                h_flex()
                    .w_full()
                    .gap(px(14.))
                    .items_start()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(8.))
                            .child(tab_row)
                            .child(panel(&p, "采购单列表", table)),
                    )
                    .child(
                        v_flex()
                            .w(px(340.))
                            .gap(px(12.))
                            .child(panel(&p, "待入库核验", pending_list))
                            .child(panel(&p, "供应商采购占比", share)),
                    ),
            )
    }

    // -- sale ---------------------------------------------------------------

    fn sale_view(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let head = h_flex()
            .w_full()
            .items_center()
            .child(page_title(&p, "销售开单", "扫码开单 · 快速结算"))
            .child(div().flex_1())
            .child(Label::new("新单").text_size(px(12.)).text_color(p.muted));

        let cats = [(0usize, "全部"), (1, "屏幕"), (2, "电池"), (4, "排线"), (5, "壳件")];
        let mut cat_row = h_flex().gap(px(4.)).flex_wrap();
        for (idx, label) in cats {
            let i = idx;
            let active = self.sale_category == idx;
            cat_row = cat_row.child(
                div()
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .bg(if active { p.soft } else { Hsla::transparent_black() })
                    .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(move |this, _, _, cx| {
                        this.sale_category = i;
                        cx.notify();
                    }))
                    .child(Label::new(label).text_size(px(11.)).text_color(if active { p.primary } else { p.muted })),
            );
        }

        let keyword = self.text("sale_kw", cx);
        let mut part_list = v_flex().gap(px(4.));
        for part in self
            .parts
            .iter()
            .filter(|x| Self::part_in_category(x, self.sale_category))
            .filter(|x| keyword.is_empty() || x.name.contains(&keyword) || x.sku.contains(&keyword))
            .take(30)
        {
            let pid = part.id.clone();
            let price = format!("{:.2}", part.sale_price as f64 / 100.0);
            part_list = part_list.child(
                v_flex()
                    .rounded(px(8.))
                    .bg(p.bg)
                    .p(px(8.))
                    .gap(px(4.))
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .child(Label::new("◇").text_size(px(12.)).text_color(p.primary))
                            .child(
                                v_flex()
                                    .child(Label::new(part.name.clone()).text_size(px(12.)).text_color(p.text))
                                    .child(Label::new(part.compat.clone()).text_size(px(10.)).text_color(p.muted)),
                            ),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .child(Label::new(fmt_money(part.sale_price)).text_size(px(12.)).text_color(p.text))
                            .child(
                                h_flex()
                                    .gap(px(6.))
                                    .child(Label::new(format!("库存 {}", part.qty)).text_size(px(10.)).text_color(p.muted))
                                    .child(
                                        Button::new(format!("add-cart-{}", part.id))
                                            .ghost()
                                            .label("＋ 加入")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.sale_cart.push(CartItem {
                                                    part_id: pid.clone(),
                                                    price: price.clone(),
                                                    qty: 1,
                                                });
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    ),
            );
        }
        let left = v_flex()
            .gap(px(8.))
            .child(Label::new("配件选择").text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text))
            .child(div().w_full().child(self.input_el("sale_kw")))
            .child(cat_row)
            .child(part_list);

        // middle: cart
        let mut cart = v_flex().gap(px(4.));
        cart = cart.child(table_header(&p, &["配件", "单价", "数量", "小计", "操作"], &[130., 70., 70., 80., 50.]));
        for (i, item) in self.sale_cart.iter().enumerate() {
            let name = self
                .parts
                .iter()
                .find(|x| x.id == item.part_id)
                .map(|x| x.name.clone())
                .unwrap_or_else(|| item.part_id.clone());
            let pid = item.part_id.clone();
            let pid_minus = pid.clone();
            let pid_plus = pid.clone();
            let price = item.price.clone();
            let qty_up = item.qty;
            let cells = vec![
                text_cell(&p, name, 130., p.text),
                text_cell(&p, price.clone(), 70., p.text),
                div().w(px(70.)).child(
                    h_flex()
                        .gap(px(4.))
                        .child(
                            Button::new(format!("qty-minus-{}", i))
                                .ghost()
                                .label("−")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(it) = this.sale_cart.iter_mut().find(|x| x.part_id == pid_minus) {
                                        it.qty = (it.qty - 1).max(1);
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(Label::new(qty_up.to_string()).text_size(px(12.)).text_color(p.text))
                        .child(
                            Button::new(format!("qty-plus-{}", i))
                                .ghost()
                                .label("＋")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(it) = this.sale_cart.iter_mut().find(|x| x.part_id == pid_plus) {
                                        it.qty += 1;
                                    }
                                    cx.notify();
                                })),
                        ),
                ).into_any_element(),
                text_cell(&p, fmt_money(parse_money_cents(&item.price).unwrap_or(0) * item.qty), 80., p.text),
                div().w(px(50.)).child(
                    Button::new(format!("remove-cart-{}", i))
                        .ghost()
                        .label("移除")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(pos) = this.sale_cart.iter().position(|x| x.part_id == pid) {
                                this.sale_cart.remove(pos);
                            }
                            cx.notify();
                        })),
                ).into_any_element(),
            ];
            cart = cart.child(table_row(&p, cells, false));
        }
        if self.sale_cart.is_empty() {
            cart = cart.child(placeholder(&p, "扫码或搜索配件加入清单"));
        }
        let mid = v_flex()
            .gap(px(8.))
            .child(page_title(&p, "本次开单明细", "单据：新单"))
            .child(panel(&p, "开单明细", cart));

        // right: settlement
        let subtotal: i64 = self
            .sale_cart
            .iter()
            .map(|x| parse_money_cents(&x.price).unwrap_or(0) * x.qty)
            .sum();
        let discount = parse_money_cents(&self.text("discount", cx)).unwrap_or(0);
        let payable = (subtotal - discount).max(0);
        let customer_name = self
            .customers
            .iter()
            .find(|c| c.id == self.sale_customer_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "散客".into());
        let cust = self.sale_customer_id.clone();
        let customer_button = cycle_button(
            &p,
            format!("客户:{}", customer_name),
            cx.listener(move |this, _, _, cx| {
                let ids: Vec<String> = this.customers.iter().map(|c| c.id.clone()).collect();
                let current = this.sale_customer_id.clone();
                this.sale_customer_id = match ids.iter().position(|i| *i == current) {
                    Some(i) if i + 1 < ids.len() => ids[i + 1].clone(),
                    _ => String::new(),
                };
                cx.notify();
            }),
        );
        let _ = cust;

        let methods = [
            PaymentMethod::Wechat,
            PaymentMethod::Alipay,
            PaymentMethod::Cash,
            PaymentMethod::Card,
        ];
        let mut method_row = h_flex().gap(px(6.)).flex_wrap();
        for method in methods {
            let m = method;
            let active = self.sale_method == method;
            method_row = method_row.child(
                div()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .bg(if active { p.soft } else { p.surface })
                    .border_1()
                    .border_color(if active { p.primary } else { p.border })
                    .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(move |this, _, _, cx| {
                        this.sale_method = m;
                        cx.notify();
                    }))
                    .child(Label::new(method.label()).text_size(px(12.)).text_color(if active { p.primary } else { p.muted })),
            );
        }

        let settle = v_flex()
            .gap(px(10.))
            .child(Label::new("结算信息").text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text))
            .child(customer_button)
            .child(
                h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(Label::new("优惠减免").text_size(px(12.)).text_color(p.muted))
                    .child(div().w(px(100.)).child(self.input_el("discount")))
                    .child(Label::new("元").text_size(px(12.)).text_color(p.muted)),
            )
            .child(Label::new("应收金额").text_size(px(12.)).text_color(p.muted))
            .child(Label::new(fmt_money(payable)).text_size(px(28.)).font_weight(FontWeight::BOLD).text_color(p.primary))
            .child(Label::new("支付方式").text_size(px(11.)).text_color(p.muted))
            .child(method_row)
            .child(
                Button::new("confirm-sale")
                    .primary()
                    .label("确认开单")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let items: Vec<SaleItem> = this
                            .sale_cart
                            .iter()
                            .filter_map(|x| {
                                let part = this.parts.iter().find(|part| part.id == x.part_id)?;
                                Some(SaleItem {
                                    part_id: x.part_id.clone(),
                                    name: part.name.clone(),
                                    qty: x.qty,
                                    unit_price: parse_money_cents(&x.price)?,
                                })
                            })
                            .collect();
                        let discount = parse_money_cents(&this.text("discount", cx)).unwrap_or(0);
                        let total: i64 = this
                            .sale_cart
                            .iter()
                            .map(|x| parse_money_cents(&x.price).unwrap_or(0) * x.qty)
                            .sum();
                        if let Some(auth) = this.auth.clone() {
                            let method = this.sale_method;
                            let customer_id = if this.sale_customer_id.is_empty() {
                                None
                            } else {
                                Some(this.sale_customer_id.clone())
                            };
                            this.send(Task::CreateSale {
                                auth,
                                items,
                                method,
                                paid: (total - discount).max(0),
                                customer_id,
                            });
                            this.sale_cart.clear();
                            this.set_text("discount", "", window, cx);
                        }
                        cx.notify();
                    })),
            );

        let mut recent = v_flex().gap(px(6.));
        for sale in self.sales.iter().take(5) {
            recent = recent.child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .child(Label::new(sale.order_no.clone()).text_size(px(11.)).text_color(p.primary))
                    .child(Label::new(fmt_money(sale.total)).text_size(px(11.)).text_color(p.muted)),
            );
        }
        if self.sales.is_empty() {
            recent = recent.child(Label::new("暂无单据").text_size(px(12.)).text_color(p.muted));
        }

        v_flex()
            .w_full()
            .gap(px(12.))
            .child(head)
            .child(
                h_flex()
                    .w_full()
                    .gap(px(14.))
                    .items_start()
                    .child(div().w(px(270.)).child(panel(&p, "配件选择", left)))
                    .child(div().flex_1().min_w(px(0.)).child(mid))
                    .child(
                        v_flex()
                            .w(px(300.))
                            .gap(px(12.))
                            .child(panel(&p, "结算信息", settle))
                            .child(panel(&p, "最近单据", recent)),
                    ),
            )
    }

    // -- customers ----------------------------------------------------------

    fn customers_view(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let head = h_flex()
            .w_full()
            .items_center()
            .child(page_title(&p, "客户管理", "客户资料与联系方式"))
            .child(div().flex_1())
            .child(
                Button::new("cust-new")
                    .primary()
                    .label("＋ 新建客户")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.set_text("cust_name", "", window, cx);
                        this.set_text("cust_phone", "", window, cx);
                        this.show_customer = true;
                        cx.notify();
                    })),
            );
        let kpis = h_flex()
            .w_full()
            .gap(px(12.))
            .child(kpi_card(&p, "客户总数", &self.customers.len().to_string(), p.primary, &[]))
            .child(kpi_card(&p, "工单客户", &self.repairs.len().to_string(), p.cyan, &[]));

        let mut table = v_flex().gap(px(2.));
        table = table.child(table_header(&p, &["姓名", "手机号", "备注"], &[180., 200., 420.]));
        for c in &self.customers {
            table = table.child(table_row(
                &p,
                vec![
                    text_cell(&p, c.name.clone(), 180., p.text),
                    text_cell(&p, c.phone.clone(), 200., p.primary),
                    text_cell(&p, c.note.clone(), 420., p.muted),
                ],
                false,
            ));
        }
        if self.customers.is_empty() {
            table = table.child(placeholder(&p, "暂无客户资料"));
        }

        v_flex()
            .w_full()
            .gap(px(12.))
            .child(head)
            .child(kpis)
            .child(panel(&p, "客户列表", table))
    }

    // -- reports ------------------------------------------------------------

    fn reports_view(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let head = h_flex()
            .w_full()
            .items_center()
            .child(page_title(&p, "数据报表", "经营分析 · 近 30 天"))
            .child(div().flex_1())
            .child(
                Button::new("report-export")
                    .ghost()
                    .label("导出报表")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toast = Some("报表导出功能将在后续版本开放".into());
                        cx.notify();
                    })),
            )
            .child(
                Button::new("report-refresh")
                    .ghost()
                    .label("刷新报表")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.with_auth(|a| Task::Reports { auth: a.clone() });
                        cx.notify();
                    })),
            );
        let kpis = h_flex()
            .w_full()
            .gap(px(12.))
            .child(kpi_card(&p, "总营收", &fmt_money(self.reports.revenue), p.primary, &[]))
            .child(kpi_card(&p, "维修毛利", &fmt_money(self.reports.gross_profit), p.success, &[]))
            .child(kpi_card(&p, "完结工单", &self.reports.repair_count.to_string(), p.cyan, &[]))
            .child(kpi_card(&p, "零售单数", &self.reports.sale_count.to_string(), p.warning, &[]));

        let (series, labels) = self.revenue_series(30);
        let trend = trend_chart(&p, &series, &labels, p.primary);
        let commissions = self.reports.commissions.clone();
        let colors = [p.primary, p.cyan, p.success, p.warning, p.muted, p.primary];
        let share_items: Vec<(String, f32, Hsla)> = commissions
            .iter()
            .zip(colors.iter().cycle())
            .map(|((name, v), c)| (name.clone(), *v as f32, *c))
            .collect();
        let share = share_chart(&p, &share_items);

        let mut ranked: Vec<_> = self.parts.iter().collect();
        ranked.sort_by_key(|x| std::cmp::Reverse(x.sale_price));
        let mut top = v_flex().gap(px(6.));
        for (i, part) in ranked.iter().take(5).enumerate() {
            top = top.child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .child(Label::new(format!("{:>2}", i + 1)).text_size(px(12.)).text_color(p.primary))
                    .child(Label::new(part.name.clone()).text_size(px(12.)).text_color(p.text))
                    .child(Label::new(fmt_money(part.sale_price)).text_size(px(11.)).text_color(p.muted)),
            );
        }
        if ranked.is_empty() {
            top = top.child(placeholder(&p, "暂无配件销售明细"));
        }

        let mut perf = v_flex().gap(px(2.));
        perf = perf.child(table_header(&p, &["姓名", "完成单数", "提成金额"], &[180., 120., 180.]));
        for (name, amount) in commissions.iter().take(6) {
            perf = perf.child(table_row(
                &p,
                vec![
                    text_cell(&p, name.clone(), 180., p.text),
                    text_cell(&p, "—".into(), 120., p.muted),
                    text_cell(&p, fmt_money(*amount), 180., p.text),
                ],
                false,
            ));
        }
        if commissions.is_empty() {
            perf = perf.child(placeholder(&p, "暂无业绩记录"));
        }

        v_flex()
            .w_full()
            .gap(px(12.))
            .child(head)
            .child(kpis)
            .child(
                h_flex()
                    .w_full()
                    .gap(px(14.))
                    .items_start()
                    .child(div().flex_1().min_w(px(0.)).child(panel(&p, "营收趋势 · 近 30 天", trend)))
                    .child(div().w(px(340.)).child(panel(&p, "技师提成占比", share))),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap(px(14.))
                    .items_start()
                    .child(div().flex_1().min_w(px(0.)).child(panel(&p, "配件售价 TOP5", top)))
                    .child(div().w(px(340.)).child(panel(&p, "工程师业绩", perf))),
            )
    }

    // -- settings -----------------------------------------------------------

    fn settings_view(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let head = page_title(&p, "设置", "账号、数据与默认参数");
        let mut account = v_flex().gap(px(10.));
        if let Some(auth) = &self.auth {
            account = account.child(
                h_flex()
                    .gap(px(10.))
                    .child(Label::new(auth.username.clone()).text_size(px(14.)).text_color(p.primary))
                    .child(pill(&p, auth.role.label(), p.primary)),
            );
        }
        account = account.child(
            Button::new("backup-settings")
                .primary()
                .label("立即备份数据库")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.with_auth(|a| Task::Backup { auth: a.clone() });
                    cx.notify();
                })),
        );

        let data = v_flex()
            .gap(px(10.))
            .child(Label::new("数据位置").text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text))
            .child(Label::new(db_path().display().to_string()).text_size(px(12.)).text_color(p.muted))
            .child(Label::new("业务默认值").text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text))
            .child(
                Label::new("保修 90 天 · 备份保留 7 份 · 金额精度 0.01 元 · 成本精度 0.0001 元")
                    .text_size(px(12.)),
            );

        v_flex()
            .w_full()
            .gap(px(12.))
            .child(head)
            .child(
                h_flex()
                    .w_full()
                    .gap(px(14.))
                    .child(div().flex_1().child(panel(&p, "当前账号", account)))
                    .child(div().flex_1().child(panel(&p, "数据与默认值", data))),
            )
    }

    // -- toast --------------------------------------------------------------

    fn toast_banner(&self, p: &Palette, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let Some(toast) = self.toast.clone() else {
            return div().into_any_element();
        };
        h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .rounded(px(9.))
            .bg(p.danger.opacity(0.08))
            .p(px(10.))
            .child(Label::new("●").text_size(px(9.)).text_color(p.primary))
            .child(div().flex_1().child(Label::new(toast).text_size(px(12.)).text_color(p.text)))
            .child(
                Button::new("toast-close")
                    .ghost()
                    .label("知道了")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toast = None;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    // -----------------------------------------------------------------------
    // Dialogs
    // -----------------------------------------------------------------------

    fn dialogs_view(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let dialog = if self.show_repair {
            Some(self.repair_dialog(window, cx))
        } else if self.show_part {
            Some(self.part_dialog(window, cx))
        } else if self.show_quote {
            Some(self.quote_dialog(window, cx))
        } else if self.show_consume {
            Some(self.consume_dialog(window, cx))
        } else if self.show_payment {
            Some(self.payment_dialog(window, cx))
        } else if self.show_purchase {
            Some(self.purchase_dialog(window, cx))
        } else if self.show_customer {
            Some(self.customer_dialog(window, cx))
        } else if self.detail_open && self.detail.is_some() {
            Some(self.detail_dialog(cx))
        } else {
            None
        };

        let mut overlay = div().absolute().inset(px(0.)).bg(rgb(0x0f172a).alpha(0.45));
        if let Some(d) = dialog {
            overlay = overlay.flex().items_center().justify_center().child(d);
            return overlay.into_any_element();
        }
        // in-page toast when no modal is open
        div()
            .absolute()
            .top(px(72.))
            .right(px(20.))
            .w(px(340.))
            .child(self.toast_banner(&p, cx))
            .into_any_element()
    }

    fn modal_frame(
        &self,
        cx: &mut gpui_kit::Context<Self>,
        title: &str,
        subtitle: &str,
        body: impl IntoElement,
        footer: impl IntoElement,
    ) -> impl IntoElement {
        let p = Palette::new(self.dark);
        v_flex()
            .w(px(680.))
            .max_h(px(620.))
            .rounded(px(18.))
            .bg(p.surface)
            .shadow_lg()
            .p(px(24.))
            .gap(px(16.))
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .child(
                        v_flex()
                            .child(Label::new(title).text_size(px(22.)).font_weight(FontWeight::BOLD).text_color(p.text))
                            .child(Label::new(subtitle).text_size(px(12.)).text_color(p.muted)),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new(format!("close-{}", title))
                            .ghost()
                            .label("×")
                            .on_click(cx.listener(|this: &mut App, _, _, cx| {
                                this.show_repair = false;
                                this.show_part = false;
                                this.show_quote = false;
                                this.show_consume = false;
                                this.show_payment = false;
                                this.show_purchase = false;
                                this.show_customer = false;
                                this.detail_open = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(body)
            .child(div().h(px(1.)).w_full().bg(p.border))
            .child(footer)
    }

    fn repair_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        // dynamic fields
        self.ensure_input("rep_customer", "请输入客户姓名", "", false, window, cx);
        self.ensure_input("rep_phone", "手机号 / 座机", "", false, window, cx);
        self.ensure_input("rep_imei", "请输入 IMEI", "", false, window, cx);
        self.ensure_input("rep_fault", "请描述故障现象与客户诉求", "", false, window, cx);

        let steps = ["客户信息", "设备与故障", "费用确认"];
        let mut step_row = h_flex().w_full().items_center().gap(px(10.));
        for (i, label) in steps.iter().enumerate() {
            let active = self.repair_step == i;
            let done = self.repair_step > i;
            let color = if active || done { p.primary } else { p.border };
            step_row = step_row
                .child(Label::new(if done { "✓" } else { "●" }).text_size(px(13.)).text_color(color))
                .child(
                    Label::new(*label)
                        .text_size(px(12.))
                        .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                        .text_color(if active { p.primary } else { p.muted }),
                );
            if i < steps.len() - 1 {
                step_row = step_row.child(div().w(px(50.)).h(px(2.)).bg(if done { p.primary } else { p.border }));
            }
        }

        let mut body = v_flex().gap(px(12.));
        body = body.child(step_row);
        match self.repair_step {
            0 => {
                let ctype = self.repair_customer_type.clone();
                let channel = self.repair_channel.clone();
                body = body.child(
                    h_flex()
                        .w_full()
                        .gap(px(16.))
                        .child(
                            v_flex()
                                .flex_1()
                                .gap(px(10.))
                                .child(Label::new("客户姓名").text_size(px(12.)).text_color(p.muted))
                                .child(self.input_el("rep_customer"))
                                .child(Label::new("联系电话").text_size(px(12.)).text_color(p.muted))
                                .child(self.input_el("rep_phone")),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .gap(px(10.))
                                .child(Label::new("客户类型").text_size(px(12.)).text_color(p.muted))
                                .child(cycle_button(&p, ctype, cx.listener(|this, _, _, cx| {
                                    let opts = ["个人", "企业", "老客户"];
                                    let cur = this.repair_customer_type.clone();
                                    this.repair_customer_type = match opts.iter().position(|x| *x == cur) {
                                        Some(i) if i + 1 < opts.len() => opts[i + 1].into(),
                                        _ => opts[0].into(),
                                    };
                                    cx.notify();
                                })))
                                .child(Label::new("送修渠道").text_size(px(12.)).text_color(p.muted))
                                .child(cycle_button(&p, channel, cx.listener(|this, _, _, cx| {
                                    let opts = ["到店", "预约", "线上"];
                                    let cur = this.repair_channel.clone();
                                    this.repair_channel = match opts.iter().position(|x| *x == cur) {
                                        Some(i) if i + 1 < opts.len() => opts[i + 1].into(),
                                        _ => opts[0].into(),
                                    };
                                    cx.notify();
                                }))),
                        ),
                );
            }
            1 => {
                let model = self
                    .models
                    .get(self.repair_form_model_idx)
                    .map(|m| format!("{} {}", m.brand, m.name))
                    .unwrap_or_else(|| "请选择机型".into());
                let idx = self.repair_form_model_idx;
                let models_len = self.models.len();
                body = body
                    .child(Label::new("手机品牌 / 机型").text_size(px(12.)).text_color(p.muted))
                    .child(cycle_button(&p, model, cx.listener(move |this, _, _, cx| {
                        if models_len > 0 {
                            this.repair_form_model_idx = (idx + 1) % models_len;
                        }
                        cx.notify();
                    })))
                    .child(Label::new("IMEI / 序列号").text_size(px(12.)).text_color(p.muted))
                    .child(div().w(px(320.)).child(self.input_el("rep_imei")))
                    .child(Label::new("故障描述").text_size(px(12.)).text_color(p.muted))
                    .child(div().h(px(90.)).child(self.input_el("rep_fault")))
                    .child(placeholder(&p, "＋ 点击上传故障照片（本地演示）"));
            }
            _ => {
                let model = self
                    .models
                    .get(self.repair_form_model_idx)
                    .map(|m| format!("{} {}", m.brand, m.name))
                    .unwrap_or_else(|| "未选择".into());
                body = body
                    .child(Label::new("请确认送修信息").text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text));
                let pairs = [
                    ("客户", self.text("rep_customer", cx)),
                    ("电话", self.text("rep_phone", cx)),
                    ("机型", model),
                    ("IMEI", self.text("rep_imei", cx)),
                    ("故障", self.text("rep_fault", cx)),
                ];
                for (label, value) in pairs {
                    body = body.child(
                        h_flex()
                            .gap(px(10.))
                            .child(Label::new(label).text_size(px(12.)).text_color(p.muted).w(px(60.)))
                            .child(Label::new(value).text_size(px(12.)).text_color(p.text)),
                    );
                }
                body = body.child(
                    Label::new("工单创建后进入待检测状态，费用将在检测报价环节确认。")
                        .text_size(px(11.))
                        .text_color(p.muted),
                );
            }
        }

        let step = self.repair_step;
        let mut footer = h_flex().w_full().items_center();
        footer = footer.child(
            Button::new("draft-repair")
                .ghost()
                .label("存为草稿")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toast = Some("表单内容已保留，可稍后继续填写".into());
                    cx.notify();
                })),
        );
        footer = footer.child(div().flex_1());
        if step > 0 {
            footer = footer.child(
                Button::new("prev-step")
                    .ghost()
                    .label("上一步")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair_step = this.repair_step.saturating_sub(1);
                        cx.notify();
                    })),
            );
        }
        footer = footer.child(
            Button::new("cancel-repair")
                .ghost()
                .label("取消")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.show_repair = false;
                    cx.notify();
                })),
        );
        if step < 2 {
            let next_label = ["下一步：客户信息", "下一步：设备与故障", "下一步：费用确认"][step + 1];
            footer = footer.child(
                Button::new("next-step")
                    .primary()
                    .label(next_label)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair_step = (this.repair_step + 1).min(2);
                        cx.notify();
                    })),
            );
        } else {
            footer = footer.child(
                Button::new("create-repair")
                    .primary()
                    .label("创建工单")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let model = this.models.get(this.repair_form_model_idx).cloned();
                        if let (Some(auth), Some(m)) = (this.auth.clone(), model) {
                            let draft = RepairDraft {
                                customer_name: this.text("rep_customer", cx),
                                phone: this.text("rep_phone", cx),
                                model_id: m.id,
                                imei: this.text("rep_imei", cx),
                                fault_desc: this.text("rep_fault", cx),
                            };
                            this.send(Task::CreateRepair { auth, draft });
                            this.show_repair = false;
                        } else {
                            this.toast = Some("请选择机型后再创建工单".into());
                        }
                        cx.notify();
                    })),
            );
        }
        self.modal_frame(cx, "新建维修单", "登记送修信息 · 生成工单号", body, footer)
            .into_any_element()
    }

    fn part_dialog(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let mut body = v_flex().gap(px(10.));
        let rows = [
            ("SKU", "part_sku"),
            ("名称", "part_name"),
            ("分类", "part_cat"),
            ("品牌", "part_brand"),
            ("售价（元）", "part_price"),
            ("低库存阈值", "part_min"),
            ("兼容机型ID", "part_compat"),
        ];
        for (label, key) in rows {
            body = body.child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(Label::new(label).text_size(px(12.)).text_color(p.muted).w(px(90.)))
                    .child(div().flex_1().child(self.input_el(key))),
            );
        }
        let pid = self.part_form_id.clone();
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("part-cancel")
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_part = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("part-save")
                    .primary()
                    .label("保存")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let compat: Vec<String> = this
                            .text("part_compat", cx)
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        let cat = this.text("part_cat", cx);
                        let draft = PartDraft {
                            sku: this.text("part_sku", cx),
                            name: this.text("part_name", cx),
                            category: if cat.is_empty() { "其他".into() } else { cat },
                            brand: this.text("part_brand", cx),
                            sale_price: parse_money_cents(&this.text("part_price", cx)).unwrap_or(0),
                            min_qty: this.text("part_min", cx).parse().unwrap_or(0),
                            compat_models: compat,
                        };
                        let id = pid.clone();
                        this.with_auth(|a| Task::SavePart { auth: a.clone(), draft, part_id: id });
                        this.show_part = false;
                        let _ = window;
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, "配件档案", "新增或编辑配件资料", body, footer)
            .into_any_element()
    }

    fn quote_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        for i in 0..self.quote_rows.len() {
            let k1 = format!("quote_name_{i}");
            let k2 = format!("quote_price_{i}");
            self.ensure_input(&k1, "项目 / 工时", "", false, window, cx);
            self.ensure_input(&k2, "0.00", "0", false, window, cx);
        }
        let mut body = v_flex().gap(px(8.));
        body = body.child(table_header(&p, &["项目", "数量", "单价（元）"], &[260., 80., 140.]));
        for i in 0..self.quote_rows.len() {
            let k1 = format!("quote_name_{i}");
            let k2 = format!("quote_price_{i}");
            let qty = self.quote_rows[i].qty;
            let iq = i;
            body = body.child(
                h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().w(px(260.)).child(self.input_el(&k1)))
                    .child(
                        h_flex()
                            .w(px(80.))
                            .gap(px(4.))
                            .child(
                                Button::new(format!("quote-minus-{i}"))
                                    .ghost()
                                    .label("−")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(row) = this.quote_rows.get_mut(iq) {
                                            row.qty = (row.qty - 1).max(1);
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(Label::new(qty.to_string()).text_size(px(12.)).text_color(p.text))
                            .child(
                                Button::new(format!("quote-plus-{i}"))
                                    .ghost()
                                    .label("＋")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(row) = this.quote_rows.get_mut(iq) {
                                            row.qty += 1;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(div().w(px(140.)).child(self.input_el(&k2))),
            );
        }
        body = body.child(
            Button::new("add-quote")
                .ghost()
                .label("增加一行")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.quote_rows.push(QuoteRow { qty: 1 });
                    cx.notify();
                })),
        );
        let id = self.selected_repair.clone();
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("quote-cancel")
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_quote = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("quote-save")
                    .primary()
                    .label("保存报价")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let items: Vec<QuoteItem> = this
                            .quote_rows
                            .iter()
                            .enumerate()
                            .map(|(i, r)| {
                                let name = this.text(&format!("quote_name_{i}"), cx);
                                QuoteItem {
                                    is_labor: name.contains("工时"),
                                    name,
                                    qty: r.qty,
                                    unit_price: parse_money_cents(&this.text(&format!("quote_price_{i}"), cx)).unwrap_or(0),
                                }
                            })
                            .collect();
                        if let (Some(auth), Some(id)) = (this.auth.clone(), id.clone()) {
                            this.send(Task::SetQuote { auth, id, items });
                            this.show_quote = false;
                        }
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, "工单报价", "登记维修项目与费用", body, footer)
            .into_any_element()
    }

    fn consume_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input("consume_qty", "1", "1", false, window, cx);
        let part_name = self
            .parts
            .get(self.consume_part)
            .map(|x| x.name.clone())
            .unwrap_or_else(|| "请选择".into());
        let parts_len = self.parts.len();
        let idx = self.consume_part;
        let charge = self.consume_charge;
        let mut body = v_flex().gap(px(12.));
        body = body
            .child(Label::new("配件").text_size(px(12.)).text_color(p.muted))
            .child(cycle_button(&p, part_name, cx.listener(move |this, _, _, cx| {
                if parts_len > 0 {
                    this.consume_part = (idx + 1) % parts_len;
                }
                cx.notify();
            })))
            .child(Label::new("数量").text_size(px(12.)).text_color(p.muted))
            .child(div().w(px(160.)).child(self.input_el("consume_qty")))
            .child(Label::new("类型").text_size(px(12.)).text_color(p.muted))
            .child(cycle_button(&p, charge.label(), cx.listener(move |this, _, _, cx| {
                this.consume_charge = match this.consume_charge {
                    ChargeType::Normal => ChargeType::SelfSupplied,
                    ChargeType::SelfSupplied => ChargeType::WarrantyFree,
                    ChargeType::WarrantyFree => ChargeType::Normal,
                };
                cx.notify();
            })));
        let id = self.selected_repair.clone();
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("consume-cancel")
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_consume = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("consume-save")
                    .primary()
                    .label("领料")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let part = this.parts.get(this.consume_part).cloned();
                        if let (Some(auth), Some(id), Some(part)) = (this.auth.clone(), id.clone(), part) {
                            let items = vec![ConsumeItem {
                                part_id: part.id.clone(),
                                name: part.name.clone(),
                                qty: this.text("consume_qty", cx).parse().unwrap_or(0),
                                charge_type: this.consume_charge,
                            }];
                            this.send(Task::Consume { auth, id, items });
                            this.show_consume = false;
                        }
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, "工单领料", "选择配件与计费方式", body, footer)
            .into_any_element()
    }

    fn payment_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input("pay_amount", "0.00", "", false, window, cx);
        let method = self.pay_method;
        let mut body = v_flex().gap(px(12.));
        body = body
            .child(Label::new("金额（元）").text_size(px(12.)).text_color(p.muted))
            .child(div().w(px(240.)).child(self.input_el("pay_amount")))
            .child(Label::new("支付方式").text_size(px(12.)).text_color(p.muted))
            .child(cycle_button(&p, method.label(), cx.listener(move |this, _, _, cx| {
                this.pay_method = match this.pay_method {
                    PaymentMethod::Cash => PaymentMethod::Wechat,
                    PaymentMethod::Wechat => PaymentMethod::Alipay,
                    PaymentMethod::Alipay => PaymentMethod::Card,
                    PaymentMethod::Card => PaymentMethod::Cash,
                };
                cx.notify();
            })));
        let id = self.selected_repair.clone();
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("pay-cancel")
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_payment = false;
                        cx.notify();
                    })),
            );
        let mut footer = footer;
        if let Some(id) = id {
            let rid_deposit = id.clone();
            footer = footer.child(
                Button::new("add-deposit")
                    .ghost()
                    .label("收定金")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let amount = parse_money_cents(&this.text("pay_amount", cx)).unwrap_or(0);
                        let method = this.pay_method;
                        let rid = rid_deposit.clone();
                        this.with_auth(|a| Task::AddDeposit { auth: a.clone(), id: rid, amount, method });
                        this.show_payment = false;
                        cx.notify();
                    })),
            );
            let rid_refund = id.clone();
            footer = footer.child(
                Button::new("refund-pay")
                    .ghost()
                    .label("退款")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let amount = parse_money_cents(&this.text("pay_amount", cx)).unwrap_or(0);
                        let method = this.pay_method;
                        let rid = rid_refund.clone();
                        this.with_auth(|a| Task::Refund { auth: a.clone(), id: rid, amount, method });
                        this.show_payment = false;
                        cx.notify();
                    })),
            );
            let rid_pay = id.clone();
            footer = footer.child(
                Button::new("do-pay")
                    .primary()
                    .label("收款")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let amount = parse_money_cents(&this.text("pay_amount", cx)).unwrap_or(0);
                        let method = this.pay_method;
                        let rid = rid_pay.clone();
                        this.with_auth(|a| Task::Pay { auth: a.clone(), id: rid, amount, method });
                        this.show_payment = false;
                        cx.notify();
                    })),
            );
        }
        self.modal_frame(cx, "收款 / 退款", "登记收退款金额与方式", body, footer)
            .into_any_element()
    }

    fn purchase_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        for i in 0..self.purchase_lines.len() {
            let k1 = format!("pur_part_{i}");
            let k2 = format!("pur_cost_{i}");
            self.ensure_input(&k1, "配件ID", "", false, window, cx);
            self.ensure_input(&k2, "0.00", "0", false, window, cx);
        }
        let mut body = v_flex().gap(px(10.));
        body = body.child(
            h_flex()
                .items_center()
                .gap(px(10.))
                .child(Label::new("供应商").text_size(px(12.)).text_color(p.muted).w(px(70.)))
                .child(div().flex_1().child(self.input_el("supplier"))),
        );
        body = body.child(table_header(&p, &["配件ID", "数量", "成本价（元）"], &[220., 80., 140.]));
        for i in 0..self.purchase_lines.len() {
            let k1 = format!("pur_part_{i}");
            let k2 = format!("pur_cost_{i}");
            let qty = self.purchase_lines[i].qty;
            let iq = i;
            body = body.child(
                h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().w(px(220.)).child(self.input_el(&k1)))
                    .child(
                        h_flex()
                            .w(px(80.))
                            .gap(px(4.))
                            .child(
                                Button::new(format!("pur-minus-{i}"))
                                    .ghost()
                                    .label("−")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(row) = this.purchase_lines.get_mut(iq) {
                                            row.qty = (row.qty - 1).max(1);
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(Label::new(qty.to_string()).text_size(px(12.)).text_color(p.text))
                            .child(
                                Button::new(format!("pur-plus-{i}"))
                                    .ghost()
                                    .label("＋")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(row) = this.purchase_lines.get_mut(iq) {
                                            row.qty += 1;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(div().w(px(140.)).child(self.input_el(&k2))),
            );
        }
        body = body.child(
            Button::new("add-pur-line")
                .ghost()
                .label("增加明细")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.purchase_lines.push(PurchaseLineRow { qty: 1 });
                    cx.notify();
                })),
        );
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("pur-cancel")
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_purchase = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("pur-save")
                    .primary()
                    .label("保存")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let lines: Vec<ReceiveLine> = this
                            .purchase_lines
                            .iter()
                            .enumerate()
                            .map(|(i, r)| ReceiveLine {
                                part_id: this.text(&format!("pur_part_{i}"), cx),
                                qty: r.qty,
                                unit_cost: parse_money_cents(&this.text(&format!("pur_cost_{i}"), cx)).unwrap_or(0),
                            })
                            .collect();
                        let supplier = this.text("supplier", cx);
                        this.with_auth(|a| Task::CreatePurchase { auth: a.clone(), supplier, lines });
                        this.show_purchase = false;
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, "新建采购单", "登记供应商与采购明细", body, footer)
            .into_any_element()
    }

    fn customer_dialog(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let mut body = v_flex().gap(px(10.));
        for (label, key) in [("姓名", "cust_name"), ("手机", "cust_phone")] {
            body = body.child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(Label::new(label).text_size(px(12.)).text_color(p.muted).w(px(60.)))
                    .child(div().flex_1().child(self.input_el(key))),
            );
        }
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("cust-cancel")
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_customer = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("cust-save")
                    .primary()
                    .label("保存")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let name = this.text("cust_name", cx);
                        let phone = this.text("cust_phone", cx);
                        this.with_auth(|a| Task::CreateCustomer { auth: a.clone(), name, phone });
                        this.show_customer = false;
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, "新建客户", "登记客户资料", body, footer)
            .into_any_element()
    }

    fn detail_dialog(&mut self, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let d = self.detail.clone().unwrap();
        let mut body = v_flex().gap(px(8.));
        body = body
            .child(
                Label::new(format!("客户：{} 设备：{}", d.customer, d.device))
                    .text_size(px(13.)).text_color(p.text),
            )
            .child(
                Label::new(format!("状态：{} 故障：{}", d.status.label(), d.fault_desc))
                    .text_size(px(12.)).text_color(p.muted),
            )
            .child(Label::new("费用明细（报价）").text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text));
        for (name, qty, price) in &d.quote {
            body = body.child(
                Label::new(format!("{} ×{} {}", name, qty, fmt_money(*price)))
                    .text_size(px(12.)).text_color(p.text),
            );
        }
        body = body.child(Label::new("领料成本").text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text));
        for (name, qty, cost, ct) in &d.usages {
            body = body.child(
                Label::new(format!("{} ×{} {} {}", name, qty, fmt_money(*cost), ct.label()))
                    .text_size(px(12.)).text_color(p.text),
            );
        }
        body = body.child(
            Label::new(format!(
                "报价 {} · 应收 {} · 成本 {} · 定金 {}",
                fmt_money(d.quoted_fee), fmt_money(d.final_fee), fmt_money(d.parts_cost), fmt_money(d.deposit)
            ))
            .text_size(px(13.)).text_color(p.primary),
        );
        body = body.child(Label::new("状态日志").text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text));
        for (from, to, note) in &d.logs {
            body = body.child(
                Label::new(format!("{} → {} ({})", from, to, note))
                    .text_size(px(11.)).text_color(p.muted),
            );
        }
        let footer = h_flex()
            .w_full()
            .justify_end()
            .child(
                Button::new("detail-close")
                    .primary()
                    .label("知道了")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.detail_open = false;
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, &format!("工单 {}", d.order_no), "费用与状态记录", body, footer)
            .into_any_element()
    }
}

impl Render for App {
    fn render(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        self.ensure_static_inputs(window, cx);
        let p = Palette::new(self.dark);
        let content = self.root_view(window, cx);
        let overlay = self.dialogs_view(window, cx);
        div()
            .relative()
            .w_full()
            .h_full()
            .bg(p.bg)
            .text_size(px(13.))
            .text_color(p.text)
            .child(content)
            .child(overlay)
    }
}

// ---------------------------------------------------------------------------
// Shared visual helpers
// ---------------------------------------------------------------------------

fn self_palette_status(p: &Palette, status: &str) -> Hsla {
    p.status(RepairStatus::parse(status))
}

fn page_title(p: &Palette, title: &str, subtitle: &str) -> impl IntoElement {
    v_flex()
        .gap(px(4.))
        .child(
            Label::new(title)
                .text_size(px(24.))
                .font_weight(FontWeight::BOLD)
                .text_color(p.text),
        )
        .child(Label::new(subtitle).text_size(px(12.)).text_color(p.muted))
}

fn panel(p: &Palette, title: &str, body: impl IntoElement) -> impl IntoElement {
    v_flex()
        .w_full()
        .rounded(px(14.))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_sm()
        .p(px(16.))
        .gap(px(12.))
        .child(
            Label::new(title)
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text),
        )
        .child(body)
}

fn pill(_p: &Palette, label: &str, color: Hsla) -> impl IntoElement {
    div()
        .px(px(8.))
        .py(px(3.))
        .rounded(px(10.))
        .bg(color.opacity(0.14))
        .child(Label::new(label).text_size(px(11.)).text_color(color))
}

fn placeholder(p: &Palette, text: &str) -> impl IntoElement {
    div()
        .w_full()
        .rounded(px(8.))
        .border_1()
        .border_dashed()
        .border_color(p.border)
        .p(px(14.))
        .flex()
        .items_center()
        .justify_center()
        .child(Label::new(text).text_size(px(12.)).text_color(p.muted))
}

fn kpi_card(p: &Palette, title: &str, value: &str, color: Hsla, series: &[f32]) -> impl IntoElement {
    v_flex()
        .flex_1()
        .min_w(px(160.))
        .rounded(px(14.))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_sm()
        .p(px(16.))
        .gap(px(8.))
        .child(Label::new(title).text_size(px(12.)).text_color(p.muted))
        .child(
            Label::new(value)
                .text_size(px(26.))
                .font_weight(FontWeight::BOLD)
                .text_color(p.text),
        )
        .child(mini_bars(p, series, color))
}

fn mini_bars(p: &Palette, values: &[f32], color: Hsla) -> impl IntoElement {
    let max = values.iter().copied().fold(1.0_f32, f32::max);
    let mut row = h_flex().items_end().gap(px(3.)).h(px(28.));
    if values.is_empty() {
        row = row.child(Label::new("—").text_size(px(11.)).text_color(p.muted));
    }
    for v in values {
        let h = (v / max * 24.0).max(2.0);
        row = row.child(
            div()
                .w(px(8.))
                .h(px(h))
                .rounded(px(2.))
                .bg(color.opacity(0.7)),
        );
    }
    row
}

fn trend_chart(p: &Palette, values: &[f32], labels: &[String], color: Hsla) -> impl IntoElement {
    let max = values.iter().copied().fold(1.0_f32, f32::max);
    let mut chart = v_flex().w_full().gap(px(6.));
    let mut bars = h_flex().w_full().items_end().gap(px(4.)).h(px(120.));
    for (i, v) in values.iter().enumerate() {
        let h = (v / max * 104.0).max(2.0);
        bars = bars.child(
            v_flex()
                .flex_1()
                .min_w(px(0.))
                .items_center()
                .justify_end()
                .gap(px(4.))
                .child(
                    div()
                        .w_full()
                        .h(px(h))
                        .rounded_t(px(4.))
                        .bg(color.opacity(0.65)),
                )
                .child(
                    Label::new(labels.get(i).cloned().unwrap_or_default())
                        .text_size(px(9.))
                        .text_color(p.muted),
                ),
        );
    }
    chart = chart.child(bars);
    chart.child(
        h_flex()
            .gap(px(8.))
            .child(Label::new("●").text_size(px(9.)).text_color(color))
            .child(Label::new("营收（元）· 数据来自本地销售单").text_size(px(11.)).text_color(p.muted)),
    )
}

fn share_chart(p: &Palette, items: &[(String, f32, Hsla)]) -> impl IntoElement {
    let total: f32 = items.iter().map(|(_, v, _)| *v).sum();
    let mut bar = h_flex().w_full().h(px(14.)).rounded_full().overflow_hidden();
    if total > 0.0 {
        for (_, v, c) in items {
            if *v > 0.0 {
                bar = bar.child(div().w(relative(*v / total)).bg(*c));
            }
        }
    } else {
        bar = bar.child(div().w_full().bg(p.border));
    }
    let mut legend = v_flex().gap(px(5.));
    for (name, value, color) in items {
        legend = legend.child(
            h_flex()
                .w_full()
                .gap(px(6.))
                .child(Label::new("●").text_size(px(9.)).text_color(*color))
                .child(Label::new(name.clone()).text_size(px(11.)).text_color(p.muted))
                .child(div().flex_1())
                .child(Label::new(format!("{:.0}", value)).text_size(px(11.)).text_color(p.text)),
        );
    }
    v_flex().w_full().gap(px(10.)).child(bar).child(legend)
}

fn table_header(p: &Palette, headers: &[&str], widths: &[f32]) -> impl IntoElement {
    let mut row = h_flex().w_full().items_center().gap(px(6.)).px(px(8.)).py(px(6.));
    for (i, h) in headers.iter().enumerate() {
        row = row.child(
            div()
                .w(px(*widths.get(i).unwrap_or(&80.)))
                .child(Label::new(*h).text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.muted)),
        );
    }
    row.bg(p.bg).rounded(px(6.))
}

fn table_row(p: &Palette, cells: Vec<AnyElement>, selected: bool) -> impl IntoElement {
    h_flex()
        .w_full()
        .items_center()
        .gap(px(6.))
        .px(px(8.))
        .py(px(6.))
        .rounded(px(6.))
        .bg(if selected { p.soft } else { p.surface })
        .border_b_1()
        .border_color(p.border.opacity(0.6))
        .children(cells)
}

fn text_cell(_p: &Palette, text: String, width: f32, color: Hsla) -> AnyElement {
    div()
        .w(px(width))
        .child(
            Label::new(text)
                .text_size(px(12.))
                .text_color(color),
        )
        .into_any_element()
}

fn pill_cell(p: &Palette, label: &str, width: f32, color: Hsla) -> AnyElement {
    div()
        .w(px(width))
        .child(pill(p, label, color))
        .into_any_element()
}

fn cycle_button(
    p: &Palette,
    label: impl Into<SharedString>,
    on_click: impl Fn(&gpui_kit::MouseDownEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    h_flex()
        .gap(px(6.))
        .px(px(10.))
        .py(px(6.))
        .rounded(px(8.))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .cursor_pointer()
        .on_mouse_down(gpui_kit::MouseButton::Left, on_click)
        .child(Label::new(label).text_size(px(12.)).text_color(p.text))
        .child(Label::new("▾").text_size(px(10.)).text_color(p.muted))
}

