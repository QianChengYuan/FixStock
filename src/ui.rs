use crate::db::{db_path, SqlitePool};
use crate::domain::*;
use crate::task::{Backend, ResultData, Task, TaskResult};
use crate::theme::{self, Palette};
use eframe::egui;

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
            Self::Dashboard => "工作台",
            Self::Repairs => "维修工单",
            Self::Inventory => "配件库存",
            Self::Purchase => "采购管理",
            Self::Sale => "零售收银",
            Self::Customers => "客户档案",
            Self::Reports => "数据报表",
            Self::Settings => "系统设置",
        }
    }
}

#[derive(Clone, Debug, Default)]
struct QuoteRow {
    name: String,
    qty: i64,
    price: String,
}
#[derive(Clone, Debug, Default)]
struct PurchaseRowForm {
    part_id: String,
    qty: i64,
    cost: String,
}
#[derive(Clone, Debug, Default)]
struct CartItem {
    part_id: String,
    price: String,
    qty: i64,
}

pub struct App {
    backend: Backend,
    auth: Option<AuthContext>,
    page: Page,
    dark: bool,
    login_user: String,
    login_pass: String,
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
    part_keyword: String,
    repair_keyword: String,
    repair_status: Option<RepairStatus>,
    sale_keyword: String,
    show_part: bool,
    show_repair: bool,
    show_quote: bool,
    show_consume: bool,
    show_payment: bool,
    show_purchase: bool,
    show_customer: bool,
    part_form: PartForm,
    repair_form: RepairForm,
    quote_rows: Vec<QuoteRow>,
    consume_part: usize,
    consume_qty: String,
    consume_charge: ChargeType,
    pay_amount: String,
    pay_method: PaymentMethod,
    purchase_supplier: String,
    purchase_lines: Vec<PurchaseRowForm>,
    sale_cart: Vec<CartItem>,
    sale_paid: String,
    sale_method: PaymentMethod,
    customer_name: String,
    customer_phone: String,
    pending: Vec<TaskResult>,
}

#[derive(Default)]
struct PartForm {
    id: Option<String>,
    sku: String,
    name: String,
    category: String,
    brand: String,
    price: String,
    min_qty: String,
    compat: String,
}
#[derive(Default)]
struct RepairForm {
    customer: String,
    phone: String,
    model_idx: usize,
    imei: String,
    fault: String,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, pool: SqlitePool) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, &Palette::light(), false);
        let backend = crate::task::spawn_backend(pool, cc.egui_ctx.clone());
        let mut app = Self {
            backend,
            auth: None,
            page: Page::Dashboard,
            dark: false,
            login_user: "admin".into(),
            login_pass: String::new(),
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
            part_keyword: String::new(),
            repair_keyword: String::new(),
            repair_status: None,
            sale_keyword: String::new(),
            show_part: false,
            show_repair: false,
            show_quote: false,
            show_consume: false,
            show_payment: false,
            show_purchase: false,
            show_customer: false,
            part_form: PartForm::default(),
            repair_form: RepairForm::default(),
            quote_rows: Vec::new(),
            consume_part: 0,
            consume_qty: "1".into(),
            consume_charge: ChargeType::Normal,
            pay_amount: String::new(),
            pay_method: PaymentMethod::Cash,
            purchase_supplier: String::new(),
            purchase_lines: Vec::new(),
            sale_cart: Vec::new(),
            sale_paid: String::new(),
            sale_method: PaymentMethod::Cash,
            customer_name: String::new(),
            customer_phone: String::new(),
            pending: Vec::new(),
        };
        app.send(Task::LoadModels);
        app
    }

    fn send(&mut self, task: Task) {
        if let Err(e) = self.backend.send(task) {
            self.toast = Some(e.to_string());
        }
    }

    fn refresh(&mut self) {
        let Some(auth) = self.auth.clone() else {
            return;
        };
        self.send(Task::Dashboard { auth: auth.clone() });
        self.send(Task::ListRepairs {
            auth: auth.clone(),
            keyword: self.repair_keyword.clone(),
            status: self.repair_status,
        });
        self.send(Task::ListParts {
            keyword: self.part_keyword.clone(),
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

    fn with_auth<F: FnOnce(&AuthContext) -> Task>(&mut self, f: F) {
        if let Some(auth) = self.auth.clone() {
            self.send(f(&auth));
        }
    }

    fn palette(&self) -> Palette {
        if self.dark {
            Palette::dark()
        } else {
            Palette::light()
        }
    }

    fn page_header(&self, ui: &mut egui::Ui, title: &str, subtitle: &str) {
        let p = self.palette();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.heading(egui::RichText::new(title).size(20.0).strong());
                ui.colored_label(p.muted, subtitle);
            });
        });
        ui.add_space(10.0);
    }

    fn status_tone(status: RepairStatus) -> egui::Color32 {
        let p = Palette::light();
        match status {
            RepairStatus::Pending => p.muted,
            RepairStatus::Inspect => p.primary,
            RepairStatus::Quoted => p.warning,
            RepairStatus::Repairing => p.primary,
            RepairStatus::Ready => p.success,
            RepairStatus::Done => p.success,
            RepairStatus::Unrepairable => p.danger,
            RepairStatus::Outsourced => p.primary,
            RepairStatus::Cancelled => p.danger,
        }
    }

    fn text_tone(text: &str) -> egui::Color32 {
        let p = Palette::light();
        match text {
            "received" | "paid" | "done" | "ready" => p.success,
            "partial" | "credit" | "quoted" | "repairing" | "inspect" => p.warning,
            "void" | "cancelled" | "returned" | "partial_return" => p.danger,
            _ => p.muted,
        }
    }

    fn money_field(ui: &mut egui::Ui, label: &str, value: &mut String) {
        ui.horizontal(|ui| {
            ui.label(label);
            ui.text_edit_singleline(value);
            ui.label("元");
        });
    }

    fn method_combo(ui: &mut egui::Ui, method: &mut PaymentMethod) {
        egui::ComboBox::from_label("支付方式")
            .selected_text(method.label())
            .show_ui(ui, |ui| {
                for m in [
                    PaymentMethod::Cash,
                    PaymentMethod::Wechat,
                    PaymentMethod::Alipay,
                    PaymentMethod::Card,
                ] {
                    ui.selectable_value(method, m, m.label());
                }
            });
    }

    fn login_ui(&mut self, ctx: &egui::Context) {
        let p = self.palette();
        theme::apply(ctx, &p, self.dark);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(56.0);
                        theme::card(&p).show(ui, |ui| {
                            ui.set_min_width(380.0);
                            ui.vertical_centered(|ui| {
                                egui::Frame::new()
                                    .fill(p.primary)
                                    .corner_radius(egui::CornerRadius::same(12))
                                    .inner_margin(egui::Margin::symmetric(14, 10))
                                    .show(ui, |ui| {
                                        ui.colored_label(
                                            egui::Color32::WHITE,
                                            egui::RichText::new("FS").size(22.0).strong(),
                                        );
                                    });
                                ui.add_space(14.0);
                                ui.heading("FixStock");
                                ui.colored_label(p.muted, "手机维修进销存 · 本地离线版");
                                ui.add_space(20.0);
                            });
                            ui.horizontal(|ui| {
                                ui.label("账号");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.login_user)
                                        .desired_width(240.0)
                                        .hint_text("请输入账号"),
                                );
                            });
                            ui.add_space(8.0);
                            let mut password_lost_focus = false;
                            ui.horizontal(|ui| {
                                ui.label("密码");
                                let response = ui.add(
                                    egui::TextEdit::singleline(&mut self.login_pass)
                                        .password(true)
                                        .desired_width(240.0)
                                        .hint_text("请输入密码"),
                                );
                                password_lost_focus = response.lost_focus();
                            });
                            ui.add_space(18.0);
                            let enter_pressed = password_lost_focus
                                && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            let login_clicked = ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("登录")
                                            .color(egui::Color32::WHITE)
                                            .strong(),
                                    )
                                    .fill(p.primary)
                                    .min_size(egui::vec2(240.0, 34.0)),
                                )
                                .clicked();
                            if login_clicked || enter_pressed {
                                self.send(Task::Login {
                                    username: self.login_user.clone(),
                                    password: self.login_pass.clone(),
                                });
                            }
                            ui.add_space(14.0);
                            ui.colored_label(p.muted, "首次启动默认账号 admin / admin123");
                            if let Some(toast) = self.toast.clone() {
                                ui.add_space(10.0);
                                egui::Frame::new()
                                    .fill(p.danger)
                                    .corner_radius(egui::CornerRadius::same(8))
                                    .inner_margin(egui::Margin::symmetric(12, 8))
                                    .show(ui, |ui| {
                                        ui.colored_label(egui::Color32::WHITE, toast);
                                    });
                            }
                        });
                        ui.add_space(48.0);
                    });
                });
            });
    }

    fn shell(&mut self, ctx: &egui::Context) {
        let palette = self.palette();
        theme::apply(ctx, &palette, self.dark);

        egui::TopBottomPanel::top("top")
            .exact_height(58.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.surface)
                    .inner_margin(egui::Margin::symmetric(18, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    egui::Frame::new()
                        .fill(palette.primary)
                        .corner_radius(egui::CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(9, 6))
                        .show(ui, |ui| {
                            ui.colored_label(
                                egui::Color32::WHITE,
                                egui::RichText::new("FS").strong(),
                            );
                        });
                    ui.add_space(8.0);
                    ui.heading("FixStock");
                    ui.colored_label(palette.muted, "/");
                    ui.colored_label(palette.muted, self.page.label());
                    let auth_label = self
                        .auth
                        .as_ref()
                        .map(|a| format!("{} · {}", a.username, a.role.label()))
                        .unwrap_or_default();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::ghost_button(ui, &palette, "退出") {
                            self.auth = None;
                            self.detail = None;
                        }
                        if theme::ghost_button(ui, &palette, "备份") {
                            self.with_auth(|a| Task::Backup { auth: a.clone() });
                        }
                        if theme::ghost_button(
                            ui,
                            &palette,
                            if self.dark { "浅色" } else { "深色" },
                        ) {
                            self.dark = !self.dark;
                        }
                        if !auth_label.is_empty() {
                            egui::Frame::new()
                                .fill(palette.surface_alt)
                                .corner_radius(egui::CornerRadius::same(18))
                                .inner_margin(egui::Margin::symmetric(12, 5))
                                .show(ui, |ui| {
                                    ui.colored_label(palette.text, auth_label);
                                });
                        }
                    });
                });
            });

        egui::SidePanel::left("side")
            .resizable(false)
            .default_width(208.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.surface)
                    .stroke(egui::Stroke::new(1.0_f32, palette.border))
                    .inner_margin(egui::Margin::symmetric(12, 16)),
            )
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.colored_label(
                    palette.muted,
                    egui::RichText::new("主菜单").small().strong(),
                );
                ui.add_space(8.0);
                for page in [
                    Page::Dashboard,
                    Page::Repairs,
                    Page::Inventory,
                    Page::Purchase,
                    Page::Sale,
                    Page::Customers,
                    Page::Reports,
                    Page::Settings,
                ] {
                    let active = self.page == page;
                    let color = if active {
                        egui::Color32::WHITE
                    } else {
                        palette.text
                    };
                    let button =
                        egui::Button::new(egui::RichText::new(page.label()).color(color).strong())
                            .fill(if active {
                                palette.primary
                            } else {
                                egui::Color32::TRANSPARENT
                            })
                            .min_size(egui::vec2(0.0, 36.0));
                    if ui.add(button).clicked() {
                        self.page = page;
                        if page == Page::Reports {
                            self.with_auth(|a| Task::Reports { auth: a.clone() });
                        }
                    }
                    ui.add_space(3.0);
                }
                ui.add_space(18.0);
                ui.separator();
                ui.add_space(8.0);
                ui.colored_label(palette.muted, egui::RichText::new("本地数据").small());
                ui.colored_label(
                    palette.muted,
                    egui::RichText::new(db_path().display().to_string()).small(),
                );
            });

        egui::TopBottomPanel::bottom("status")
            .exact_height(30.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.surface)
                    .inner_margin(egui::Margin::symmetric(18, 5)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(palette.success, "●");
                    ui.colored_label(
                        palette.muted,
                        egui::RichText::new(format!(
                            "本地运行 · 工单 {} · 配件 {} · 低库存 {}",
                            self.repairs.len(),
                            self.parts.len(),
                            self.dashboard.low_stock_count
                        ))
                        .small(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.colored_label(palette.muted, egui::RichText::new("v1.0.0").small());
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(palette.bg))
            .show(ctx, |ui| {
                egui::ScrollArea::both().show(ui, |ui| {
                    ui.add_space(18.0);
                    match self.page {
                        Page::Dashboard => self.dashboard_ui(ui),
                        Page::Repairs => self.repair_ui(ui),
                        Page::Inventory => self.inventory_ui(ui),
                        Page::Purchase => self.purchase_ui(ui),
                        Page::Sale => self.sale_ui(ui),
                        Page::Customers => self.customer_ui(ui),
                        Page::Reports => self.report_ui(ui),
                        Page::Settings => self.settings_ui(ui),
                    }
                    ui.add_space(24.0);
                });
            });

        self.dialogs(ctx);
        if let Some(toast) = self.toast.clone() {
            let p = self.palette();
            egui::Window::new("提示")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-18.0, 68.0))
                .show(ctx, |ui| {
                    theme::section(&p).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.colored_label(p.primary, "●");
                            ui.label(&toast);
                        });
                        ui.add_space(8.0);
                        if theme::primary_button(ui, &p, "知道了") {
                            self.toast = None;
                        }
                    });
                });
        }
    }

    fn dashboard_ui(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        self.page_header(ui, "工作台", "今日经营概览与待办事项");

        ui.horizontal_wrapped(|ui| {
            for (title, value, tone) in [
                (
                    "今日实收",
                    fmt_money(self.dashboard.today_revenue),
                    p.success,
                ),
                (
                    "今日工单",
                    self.dashboard.today_repair_count.to_string(),
                    p.primary,
                ),
                ("待取机", self.dashboard.ready_count.to_string(), p.warning),
                (
                    "库存预警",
                    self.dashboard.low_stock_count.to_string(),
                    p.danger,
                ),
            ] {
                theme::card(&p).show(ui, |ui| {
                    ui.set_min_width(178.0);
                    ui.horizontal(|ui| {
                        ui.colored_label(tone, "●");
                        ui.colored_label(p.muted, egui::RichText::new(title).small());
                    });
                    ui.add_space(8.0);
                    ui.heading(egui::RichText::new(value).size(22.0).strong());
                });
            }
        });

        theme::section(&p).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong("工单状态分布");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.colored_label(p.muted, egui::RichText::new("实时").small());
                });
            });
            ui.add_space(10.0);
            let max = self
                .dashboard
                .status_counts
                .iter()
                .map(|(_, c)| *c)
                .max()
                .unwrap_or(1)
                .max(1) as f32;
            if self.dashboard.status_counts.is_empty() {
                ui.colored_label(p.muted, "暂无进行中的工单");
            }
            for (status, count) in &self.dashboard.status_counts {
                ui.horizontal(|ui| {
                    ui.set_min_width(88.0);
                    ui.colored_label(p.text, status);
                    ui.add(
                        egui::ProgressBar::new(*count as f32 / max)
                            .desired_width(260.0)
                            .fill(p.primary),
                    );
                    ui.colored_label(p.muted, format!("{count}"));
                });
            }
        });

        theme::section(&p).show(ui, |ui| {
            ui.strong("最近工单");
            ui.add_space(8.0);
            for r in self.dashboard.recent_repairs.iter().take(8) {
                ui.horizontal(|ui| {
                    ui.set_min_width(120.0);
                    ui.colored_label(p.primary, &r.order_no);
                    ui.label(&r.customer_name);
                    ui.colored_label(p.muted, &r.device);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(fmt_money(r.final_fee));
                        theme::badge(ui, &p, r.status.label(), Self::status_tone(r.status));
                    });
                });
                ui.add_space(4.0);
            }
        });
    }

    fn repair_ui(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        self.page_header(ui, "维修工单", "创建、报价、领料与收款全流程");
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::primary_button(ui, &p, "＋ 新建工单") {
                    self.show_repair = true;
                }
                if theme::ghost_button(ui, &p, "刷新") {
                    self.refresh();
                }
            });
        });
        theme::section(&p).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("搜索");
                ui.text_edit_singleline(&mut self.repair_keyword);
                egui::ComboBox::from_label("状态")
                    .selected_text(
                        self.repair_status
                            .map(|s| s.label().to_string())
                            .unwrap_or_else(|| "全部".into()),
                    )
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(&mut self.repair_status, None, "全部")
                            .clicked()
                        {
                            self.refresh();
                        }
                        for s in [
                            RepairStatus::Pending,
                            RepairStatus::Inspect,
                            RepairStatus::Quoted,
                            RepairStatus::Repairing,
                            RepairStatus::Ready,
                            RepairStatus::Done,
                        ] {
                            if ui
                                .selectable_value(&mut self.repair_status, Some(s), s.label())
                                .clicked()
                            {
                                self.refresh();
                            }
                        }
                    });
                if theme::primary_button(ui, &p, "查询") {
                    self.refresh();
                }
            });
        });
        if let Some(id) = self.selected_repair.clone() {
            theme::section(&p).show(ui, |ui| {
                ui.colored_label(p.muted, egui::RichText::new("工单操作").small().strong());
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if theme::ghost_button(ui, &p, "详情") {
                        self.with_auth(|a| Task::RepairDetail {
                            auth: a.clone(),
                            id: id.clone(),
                        });
                    }
                    if theme::ghost_button(ui, &p, "开始检测") {
                        self.with_auth(|a| Task::StartInspect {
                            auth: a.clone(),
                            id: id.clone(),
                        });
                    }
                    if theme::ghost_button(ui, &p, "报价") {
                        self.show_quote = true;
                    }
                    if theme::ghost_button(ui, &p, "客户确认") {
                        self.with_auth(|a| Task::ConfirmQuote {
                            auth: a.clone(),
                            id: id.clone(),
                        });
                    }
                    if theme::ghost_button(ui, &p, "领料") {
                        self.show_consume = true;
                    }
                    if theme::primary_button(ui, &p, "完工") {
                        let fee = parse_money_cents(&self.pay_amount).unwrap_or(0);
                        self.with_auth(|a| Task::Finish {
                            auth: a.clone(),
                            id: id.clone(),
                            final_fee: fee,
                        });
                    }
                    if theme::ghost_button(ui, &p, "定金") {
                        self.show_payment = true;
                    }
                    if theme::ghost_button(ui, &p, "收款") {
                        self.show_payment = true;
                    }
                    if theme::ghost_button(ui, &p, "退款") {
                        self.show_payment = true;
                    }
                    if theme::ghost_button(ui, &p, "取消") {
                        self.with_auth(|a| Task::CancelRepair {
                            auth: a.clone(),
                            id: id.clone(),
                            reason: "门店取消".into(),
                        });
                    }
                });
            });
        }
        theme::section(&p).show(ui, |ui| {
            egui::Grid::new("repairs_grid")
                .striped(true)
                .show(ui, |ui| {
                    ui.strong("单号");
                    ui.strong("客户");
                    ui.strong("设备");
                    ui.strong("故障");
                    ui.strong("状态");
                    ui.strong("金额");
                    ui.strong("技师");
                    ui.strong("");
                    ui.end_row();
                    for r in &self.repairs {
                        ui.colored_label(p.primary, &r.order_no);
                        ui.label(&r.customer_name);
                        ui.label(&r.device);
                        ui.colored_label(p.muted, &r.fault_desc);
                        theme::badge(ui, &p, r.status.label(), Self::status_tone(r.status));
                        ui.label(fmt_money(r.final_fee));
                        ui.label(&r.technician_name);
                        if theme::ghost_button(ui, &p, "选择") {
                            self.selected_repair = Some(r.id.clone());
                            self.pay_amount = format!("{:.2}", r.final_fee as f64 / 100.0);
                        }
                        ui.end_row();
                    }
                });
        });
    }

    fn inventory_ui(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        self.page_header(ui, "配件库存", "SKU、成本与库存水位");
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::primary_button(ui, &p, "＋ 新增配件") {
                    self.part_form = PartForm::default();
                    self.show_part = true;
                }
            });
        });
        theme::section(&p).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("搜索");
                ui.text_edit_singleline(&mut self.part_keyword);
                if theme::primary_button(ui, &p, "查询") {
                    self.refresh();
                }
            });
            ui.add_space(10.0);
            egui::Grid::new("parts_grid").striped(true).show(ui, |ui| {
                ui.strong("SKU");
                ui.strong("名称");
                ui.strong("分类");
                ui.strong("兼容机型");
                ui.strong("库存");
                ui.strong("均价");
                ui.strong("售价");
                ui.strong("");
                ui.end_row();
                for part in &self.parts {
                    ui.label(&part.sku);
                    ui.label(&part.name);
                    ui.label(&part.category);
                    ui.colored_label(p.muted, &part.compat);
                    if part.qty <= part.min_qty {
                        theme::badge(ui, &p, "低库存", p.danger);
                        ui.colored_label(p.danger, format!("{}", part.qty));
                    } else {
                        ui.label(part.qty.to_string());
                    }
                    ui.label(format!("{:.4}", part.avg_cost as f64 / 10000.0));
                    ui.label(fmt_money(part.sale_price));
                    if theme::ghost_button(ui, &p, "编辑") {
                        self.part_form = PartForm {
                            id: Some(part.id.clone()),
                            sku: part.sku.clone(),
                            name: part.name.clone(),
                            category: part.category.clone(),
                            brand: String::new(),
                            price: format!("{:.2}", part.sale_price as f64 / 100.0),
                            min_qty: part.min_qty.to_string(),
                            compat: part.compat.clone(),
                        };
                        self.show_part = true;
                    }
                    ui.end_row();
                }
            });
        });
    }

    fn purchase_ui(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        self.page_header(ui, "采购管理", "采购单与入库记录");
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::primary_button(ui, &p, "＋ 新建采购单") {
                    self.show_purchase = true;
                }
            });
        });
        theme::section(&p).show(ui, |ui| {
            egui::Grid::new("po_grid").striped(true).show(ui, |ui| {
                ui.strong("单号");
                ui.strong("供应商");
                ui.strong("状态");
                ui.strong("金额");
                ui.strong("创建时间");
                ui.end_row();
                for po in &self.purchases {
                    ui.colored_label(p.primary, &po.order_no);
                    ui.label(&po.supplier);
                    theme::badge(ui, &p, &po.status, Self::text_tone(&po.status));
                    ui.label(fmt_money(po.total));
                    ui.colored_label(p.muted, &po.created_at);
                    ui.end_row();
                }
            });
        });
    }

    fn sale_ui(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        self.page_header(ui, "零售收银", "选择配件、核对数量并完成收款");

        theme::section(&p).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("搜索配件");
                ui.text_edit_singleline(&mut self.sale_keyword);
                if theme::primary_button(ui, &p, "查询") {
                    self.refresh();
                }
            });
        });

        ui.horizontal(|ui| {
            theme::section(&p).show(ui, |ui| {
                ui.set_min_width(370.0);
                ui.strong("可选配件");
                ui.add_space(6.0);
                for part in self
                    .parts
                    .iter()
                    .filter(|part| {
                        self.sale_keyword.is_empty()
                            || part.name.contains(&self.sale_keyword)
                            || part.sku.contains(&self.sale_keyword)
                    })
                    .take(20)
                {
                    ui.horizontal(|ui| {
                        ui.set_min_width(250.0);
                        ui.colored_label(p.primary, &part.sku);
                        ui.label(&part.name);
                        ui.colored_label(p.muted, format!("库存 {}", part.qty));
                        if theme::ghost_button(ui, &p, "加入") {
                            self.sale_cart.push(CartItem {
                                part_id: part.id.clone(),
                                price: format!("{:.2}", part.sale_price as f64 / 100.0),
                                qty: 1,
                            });
                        }
                    });
                }
            });

            ui.add_space(12.0);

            theme::section(&p).show(ui, |ui| {
                ui.set_min_width(370.0);
                ui.strong("购物车");
                ui.add_space(6.0);
                let mut total = 0i64;
                let mut remove_idx = None;
                for (i, item) in self.sale_cart.iter_mut().enumerate() {
                    let price = parse_money_cents(&item.price).unwrap_or(0);
                    total += price * item.qty;
                    ui.horizontal(|ui| {
                        ui.set_min_width(150.0);
                        ui.label(&item.price);
                        ui.add(egui::DragValue::new(&mut item.qty).speed(1));
                        ui.label(fmt_money(price * item.qty));
                        if theme::ghost_button(ui, &p, "移除") {
                            remove_idx = Some(i);
                        }
                    });
                }
                if let Some(i) = remove_idx {
                    self.sale_cart.remove(i);
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.colored_label(p.muted, "合计");
                    ui.heading(egui::RichText::new(fmt_money(total)).size(20.0).strong());
                });
                Self::money_field(ui, "实收", &mut self.sale_paid);
                Self::method_combo(ui, &mut self.sale_method);
                ui.add_space(10.0);
                if theme::primary_button(ui, &p, "确认收款") {
                    let items: Vec<SaleItem> = self
                        .sale_cart
                        .iter()
                        .filter_map(|x| {
                            let part = self.parts.iter().find(|part| part.id == x.part_id)?;
                            Some(SaleItem {
                                part_id: x.part_id.clone(),
                                name: part.name.clone(),
                                qty: x.qty,
                                unit_price: parse_money_cents(&x.price)?,
                            })
                        })
                        .collect();
                    let paid = parse_money_cents(&self.sale_paid).unwrap_or(0);
                    let auth = self.auth.clone();
                    if let Some(auth) = auth {
                        self.send(Task::CreateSale {
                            auth,
                            items,
                            method: self.sale_method,
                            paid,
                            customer_id: None,
                        });
                        self.sale_cart.clear();
                    }
                }
            });
        });
    }

    fn customer_ui(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        self.page_header(ui, "客户档案", "客户资料与联系方式");
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::primary_button(ui, &p, "＋ 新建客户") {
                    self.show_customer = true;
                }
            });
        });
        theme::section(&p).show(ui, |ui| {
            egui::Grid::new("customers_grid")
                .striped(true)
                .show(ui, |ui| {
                    ui.strong("姓名");
                    ui.strong("手机号");
                    ui.strong("备注");
                    ui.end_row();
                    for c in &self.customers {
                        ui.strong(&c.name);
                        ui.colored_label(p.primary, &c.phone);
                        ui.colored_label(p.muted, &c.note);
                        ui.end_row();
                    }
                });
        });
    }

    fn report_ui(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        self.page_header(ui, "数据报表", "营收、毛利与技术提成");
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::ghost_button(ui, &p, "刷新报表") {
                    self.with_auth(|a| Task::Reports { auth: a.clone() });
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            for (title, value, tone) in [
                ("今日权责营收", fmt_money(self.reports.revenue), p.primary),
                ("今日实收现金流", fmt_money(self.reports.cash_in), p.success),
                (
                    "累计工单毛利",
                    fmt_money(self.reports.gross_profit),
                    p.warning,
                ),
                ("库存金额", fmt_money(self.reports.stock_amount), p.muted),
            ] {
                theme::card(&p).show(ui, |ui| {
                    ui.set_min_width(178.0);
                    ui.colored_label(tone, egui::RichText::new(title).small());
                    ui.add_space(8.0);
                    ui.heading(egui::RichText::new(value).size(20.0).strong());
                });
            }
        });
        theme::section(&p).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong("技师提成");
                ui.colored_label(p.muted, "按工时费计算");
            });
            ui.add_space(8.0);
            if self.reports.commissions.is_empty() {
                ui.colored_label(p.muted, "暂无提成记录");
            }
            for (name, amount) in &self.reports.commissions {
                ui.horizontal(|ui| {
                    ui.set_min_width(140.0);
                    ui.label(name);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(fmt_money(*amount));
                    });
                });
            }
        });
        theme::section(&p).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.colored_label(p.muted, "工单数");
                ui.strong(self.reports.repair_count.to_string());
                ui.add_space(16.0);
                ui.colored_label(p.muted, "零售单数");
                ui.strong(self.reports.sale_count.to_string());
            });
        });
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        self.page_header(ui, "系统设置", "账号、数据与默认参数");
        theme::section(&p).show(ui, |ui| {
            ui.strong("当前账号");
            ui.add_space(8.0);
            if let Some(auth) = &self.auth {
                ui.horizontal(|ui| {
                    ui.colored_label(p.primary, &auth.username);
                    theme::badge(ui, &p, auth.role.label(), p.primary);
                });
            }
            ui.add_space(14.0);
            if theme::primary_button(ui, &p, "立即备份数据库") {
                self.with_auth(|a| Task::Backup { auth: a.clone() });
            }
        });
        theme::section(&p).show(ui, |ui| {
            ui.strong("数据位置");
            ui.add_space(8.0);
            ui.colored_label(p.muted, db_path().display().to_string());
        });
        theme::section(&p).show(ui, |ui| {
            ui.strong("业务默认值");
            ui.add_space(8.0);
            ui.colored_label(
                p.muted,
                "保修 90 天 · 备份保留 7 份 · 金额精度 0.01 元 · 成本精度 0.0001 元",
            );
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let p = self.palette();
        if self.show_repair {
            let mut open = self.show_repair;
            let mut close_requested = false;
            egui::Window::new("新建工单")
                .open(&mut open)
                .min_width(420.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("客户");
                        ui.text_edit_singleline(&mut self.repair_form.customer);
                    });
                    ui.horizontal(|ui| {
                        ui.label("手机");
                        ui.text_edit_singleline(&mut self.repair_form.phone);
                    });
                    egui::ComboBox::from_label("机型")
                        .selected_text(
                            self.models
                                .get(self.repair_form.model_idx)
                                .map(|m| format!("{} {}", m.brand, m.name))
                                .unwrap_or_else(|| "请选择".into()),
                        )
                        .show_ui(ui, |ui| {
                            for (i, m) in self.models.iter().enumerate() {
                                ui.selectable_value(
                                    &mut self.repair_form.model_idx,
                                    i,
                                    format!("{} {}", m.brand, m.name),
                                );
                            }
                        });
                    ui.horizontal(|ui| {
                        ui.label("IMEI");
                        ui.text_edit_singleline(&mut self.repair_form.imei);
                    });
                    ui.horizontal(|ui| {
                        ui.label("故障");
                        ui.text_edit_singleline(&mut self.repair_form.fault);
                    });
                    if theme::primary_button(ui, &p, "保存") {
                        if let (Some(auth), Some(m)) = (
                            self.auth.clone(),
                            self.models.get(self.repair_form.model_idx),
                        ) {
                            let draft = RepairDraft {
                                customer_name: self.repair_form.customer.clone(),
                                phone: self.repair_form.phone.clone(),
                                model_id: m.id.clone(),
                                imei: self.repair_form.imei.clone(),
                                fault_desc: self.repair_form.fault.clone(),
                            };
                            self.send(Task::CreateRepair { auth, draft });
                            close_requested = true;
                        }
                    }
                });
            self.show_repair = open && !close_requested;
        }
        if self.show_part {
            let mut open = self.show_part;
            let mut close_requested = false;
            egui::Window::new("配件档案")
                .open(&mut open)
                .min_width(420.0)
                .show(ctx, |ui| {
                    let f = &mut self.part_form;
                    ui.horizontal(|ui| {
                        ui.label("SKU");
                        ui.text_edit_singleline(&mut f.sku);
                    });
                    ui.horizontal(|ui| {
                        ui.label("名称");
                        ui.text_edit_singleline(&mut f.name);
                    });
                    ui.horizontal(|ui| {
                        ui.label("分类");
                        ui.text_edit_singleline(&mut f.category);
                    });
                    ui.horizontal(|ui| {
                        ui.label("品牌");
                        ui.text_edit_singleline(&mut f.brand);
                    });
                    Self::money_field(ui, "售价", &mut f.price);
                    ui.horizontal(|ui| {
                        ui.label("低库存阈值");
                        ui.text_edit_singleline(&mut f.min_qty);
                    });
                    ui.horizontal(|ui| {
                        ui.label("兼容机型ID");
                        ui.text_edit_singleline(&mut f.compat);
                    });
                    if theme::primary_button(ui, &p, "保存") {
                        let compat: Vec<String> = f
                            .compat
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        let draft = PartDraft {
                            sku: f.sku.clone(),
                            name: f.name.clone(),
                            category: if f.category.is_empty() {
                                "其他".into()
                            } else {
                                f.category.clone()
                            },
                            brand: f.brand.clone(),
                            sale_price: parse_money_cents(&f.price).unwrap_or(0),
                            min_qty: f.min_qty.parse().unwrap_or(0),
                            compat_models: compat,
                        };
                        let id = f.id.clone();
                        self.with_auth(|a| Task::SavePart {
                            auth: a.clone(),
                            draft,
                            part_id: id,
                        });
                        close_requested = true;
                    }
                });
            self.show_part = open && !close_requested;
        }
        if self.show_quote {
            let id = self.selected_repair.clone();
            let mut open = self.show_quote;
            let mut close_requested = false;
            egui::Window::new("工单报价")
                .open(&mut open)
                .min_width(420.0)
                .show(ctx, |ui| {
                    for row in &mut self.quote_rows {
                        ui.horizontal(|ui| {
                            ui.text_edit_singleline(&mut row.name);
                            ui.add(egui::DragValue::new(&mut row.qty).speed(1));
                            ui.text_edit_singleline(&mut row.price);
                        });
                    }
                    if theme::ghost_button(ui, &p, "增加一行") {
                        self.quote_rows.push(QuoteRow {
                            name: String::new(),
                            qty: 1,
                            price: "0".into(),
                        });
                    }
                    if ui.button("保存报价").clicked() {
                        let items: Vec<QuoteItem> = self
                            .quote_rows
                            .iter()
                            .map(|r| QuoteItem {
                                name: r.name.clone(),
                                qty: r.qty,
                                unit_price: parse_money_cents(&r.price).unwrap_or(0),
                                is_labor: r.name.contains("工时"),
                            })
                            .collect();
                        if let (Some(auth), Some(id)) = (self.auth.clone(), id) {
                            self.send(Task::SetQuote { auth, id, items });
                            close_requested = true;
                        }
                    }
                });
            self.show_quote = open && !close_requested;
        }
        if self.show_consume {
            let id = self.selected_repair.clone();
            let mut open = self.show_consume;
            let mut close_requested = false;
            egui::Window::new("工单领料")
                .open(&mut open)
                .min_width(420.0)
                .show(ctx, |ui| {
                    egui::ComboBox::from_label("配件")
                        .selected_text(
                            self.parts
                                .get(self.consume_part)
                                .map(|p| p.name.clone())
                                .unwrap_or_else(|| "请选择".into()),
                        )
                        .show_ui(ui, |ui| {
                            for (i, p) in self.parts.iter().enumerate() {
                                ui.selectable_value(
                                    &mut self.consume_part,
                                    i,
                                    format!("{} · 库存 {}", p.name, p.qty),
                                );
                            }
                        });
                    ui.horizontal(|ui| {
                        ui.label("数量");
                        ui.text_edit_singleline(&mut self.consume_qty);
                    });
                    egui::ComboBox::from_label("类型")
                        .selected_text(self.consume_charge.label())
                        .show_ui(ui, |ui| {
                            for c in [
                                ChargeType::Normal,
                                ChargeType::SelfSupplied,
                                ChargeType::WarrantyFree,
                            ] {
                                ui.selectable_value(&mut self.consume_charge, c, c.label());
                            }
                        });
                    if theme::primary_button(ui, &p, "领料") {
                        if let (Some(auth), Some(id), Some(p)) =
                            (self.auth.clone(), id, self.parts.get(self.consume_part))
                        {
                            let items = vec![ConsumeItem {
                                part_id: p.id.clone(),
                                name: p.name.clone(),
                                qty: self.consume_qty.parse().unwrap_or(0),
                                charge_type: self.consume_charge,
                            }];
                            self.send(Task::Consume { auth, id, items });
                            close_requested = true;
                        }
                    }
                });
            self.show_consume = open && !close_requested;
        }
        if self.show_payment {
            let id = self.selected_repair.clone();
            let mut open = self.show_payment;
            let mut close_requested = false;
            egui::Window::new("收款 / 退款")
                .open(&mut open)
                .min_width(420.0)
                .show(ctx, |ui| {
                    Self::money_field(ui, "金额", &mut self.pay_amount);
                    Self::method_combo(ui, &mut self.pay_method);
                    let amount = parse_money_cents(&self.pay_amount).unwrap_or(0);
                    let method = self.pay_method;
                    ui.horizontal(|ui| {
                        if let (Some(auth), Some(id)) = (self.auth.clone(), id.clone()) {
                            if theme::ghost_button(ui, &p, "收定金") {
                                self.send(Task::AddDeposit {
                                    auth: auth.clone(),
                                    id: id.clone(),
                                    amount,
                                    method,
                                });
                                close_requested = true;
                            }
                            if theme::primary_button(ui, &p, "收款") {
                                self.send(Task::Pay {
                                    auth: auth.clone(),
                                    id: id.clone(),
                                    amount,
                                    method,
                                });
                                close_requested = true;
                            }
                            if theme::ghost_button(ui, &p, "退款") {
                                self.send(Task::Refund {
                                    auth,
                                    id,
                                    amount,
                                    method,
                                });
                                close_requested = true;
                            }
                        }
                    });
                });
            self.show_payment = open && !close_requested;
        }
        if self.show_purchase {
            let mut open = self.show_purchase;
            let mut close_requested = false;
            egui::Window::new("新建采购单")
                .open(&mut open)
                .min_width(420.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("供应商");
                        ui.text_edit_singleline(&mut self.purchase_supplier);
                    });
                    for row in &mut self.purchase_lines {
                        ui.horizontal(|ui| {
                            ui.text_edit_singleline(&mut row.part_id);
                            ui.add(egui::DragValue::new(&mut row.qty).speed(1));
                            ui.text_edit_singleline(&mut row.cost);
                        });
                    }
                    if theme::ghost_button(ui, &p, "增加明细") {
                        self.purchase_lines.push(PurchaseRowForm {
                            part_id: String::new(),
                            qty: 1,
                            cost: "0".into(),
                        });
                    }
                    if theme::primary_button(ui, &p, "保存") {
                        let lines: Vec<ReceiveLine> = self
                            .purchase_lines
                            .iter()
                            .map(|r| ReceiveLine {
                                part_id: r.part_id.clone(),
                                qty: r.qty,
                                unit_cost: parse_money_cents(&r.cost).unwrap_or(0),
                            })
                            .collect();
                        let supplier = self.purchase_supplier.clone();
                        self.with_auth(|a| Task::CreatePurchase {
                            auth: a.clone(),
                            supplier,
                            lines,
                        });
                        close_requested = true;
                    }
                });
            self.show_purchase = open && !close_requested;
        }
        if self.show_customer {
            let mut open = self.show_customer;
            let mut close_requested = false;
            egui::Window::new("新建客户")
                .open(&mut open)
                .min_width(420.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("姓名");
                        ui.text_edit_singleline(&mut self.customer_name);
                    });
                    ui.horizontal(|ui| {
                        ui.label("手机");
                        ui.text_edit_singleline(&mut self.customer_phone);
                    });
                    if theme::primary_button(ui, &p, "保存") {
                        let name = self.customer_name.clone();
                        let phone = self.customer_phone.clone();
                        self.with_auth(|a| Task::CreateCustomer {
                            auth: a.clone(),
                            name,
                            phone,
                        });
                        close_requested = true;
                    }
                });
            self.show_customer = open && !close_requested;
        }
        if self.detail_open {
            if let Some(d) = self.detail.clone() {
                egui::Window::new(format!("工单 {}", d.order_no))
                    .open(&mut self.detail_open)
                    .show(ctx, |ui| {
                        ui.label(format!("客户：{} 设备：{}", d.customer, d.device));
                        ui.label(format!("状态：{} 故障：{}", d.status.label(), d.fault_desc));
                        ui.separator();
                        ui.label("费用明细（报价）");
                        for (name, qty, price) in &d.quote {
                            ui.label(format!("{} ×{} {}", name, qty, fmt_money(*price)));
                        }
                        ui.label("领料成本");
                        for (name, qty, cost, ct) in &d.usages {
                            ui.label(format!(
                                "{} ×{} {} {}",
                                name,
                                qty,
                                fmt_money(*cost),
                                ct.label()
                            ));
                        }
                        ui.label(format!(
                            "报价 {} · 应收 {} · 成本 {} · 定金 {}",
                            fmt_money(d.quoted_fee),
                            fmt_money(d.final_fee),
                            fmt_money(d.parts_cost),
                            fmt_money(d.deposit)
                        ));
                        ui.separator();
                        ui.label("状态日志");
                        for (from, to, note) in &d.logs {
                            ui.label(format!("{} → {} ({})", from, to, note));
                        }
                    });
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(res) = self.backend.try_recv() {
            self.pending.push(res);
        }
        let pending = std::mem::take(&mut self.pending);
        for r in pending {
            self.apply_result(r);
        }
        if let Some(toast) = self.toast.clone() {
            if toast == "保存成功" && self.pending.is_empty() {
                // toast 保留直到用户关闭
            }
        }
        if self.auth.is_none() {
            self.login_ui(ctx);
        } else {
            self.shell(ctx);
        }
    }
}
