use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::InteractiveElement;

use crate::ui::*;
use crate::ui::App;

mod repair;
mod quote;
mod consume_pay;
mod purchase;
mod partner;
mod inventory;
mod account;
mod base_hub;
mod recycle;
mod settings_data;
mod print_preview;
mod attachment_preview;
mod shift;

impl App {
    // -----------------------------------------------------------------------
    // Dialogs
    // -----------------------------------------------------------------------

    pub(crate) fn dialogs_view(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let dialog = if self.attachment_preview.is_some() {
            Some(self.attachment_preview_dialog(cx))
        } else if self.print_preview.is_some() {
            Some(self.print_preview_dialog(cx))
        } else if self.repair.void_event_id.is_some() {
            Some(self.void_event_dialog(cx))
        } else if self.shift.show {
            Some(self.shift_dialog(window, cx))
        } else if self.repair.show_repair_device_picker {
            Some(self.repair_device_picker_dialog(window, cx))
        } else if self.repair.show_repair_customer_picker {
            Some(self.repair_customer_picker_dialog(window, cx))
        } else if self.repair.show_repair {
            Some(self.repair_dialog(window, cx))
        } else if self.inventory.show_part {
            Some(self.part_dialog(window, cx))
        } else if self.repair.show_quote_part_picker {
            Some(self.quote_part_picker_dialog(window, cx))
        } else if self.repair.show_quote_project_picker {
            Some(self.quote_project_picker_dialog(window, cx))
        } else if self.repair.show_quote_labor {
            Some(self.quote_labor_dialog(window, cx))
        } else if self.repair.show_quote {
            Some(self.quote_dialog(window, cx))
        } else if self.repair.show_consume {
            Some(self.consume_dialog(window, cx))
        } else if self.repair.show_payment {
            Some(self.payment_dialog(window, cx))
        } else if self.repair.show_attachment {
            Some(self.attachment_dialog(window, cx))
        } else if self.repair.show_manual_log {
            Some(self.manual_log_dialog(window, cx))
        } else if self.repair.show_inspection {
            Some(self.inspection_dialog(window, cx))
        } else if self.purchase.show_purchase {
            Some(self.purchase_dialog(window, cx))
        } else if self.sale.show_sale_customer_picker {
            Some(self.sale_customer_picker_dialog(window, cx))
        } else if self.partner.show_customer {
            Some(self.customer_dialog(window, cx))
        } else if self.partner.customer_delete.is_some() {
            Some(self.customer_delete_dialog(cx))
        } else if self.partner.show_supplier_form {
            Some(self.supplier_form_dialog(window, cx))
        } else if self.partner.supplier_delete.is_some() {
            Some(self.supplier_delete_dialog(cx))
        } else if self.finance.show_expense {
            Some(self.expense_dialog(window, cx))
        } else if self.finance.show_recycle_part_picker {
            Some(self.recycle_part_picker_dialog(window, cx))
        } else if self.finance.show_recycle_customer_picker {
            Some(self.recycle_customer_picker_dialog(window, cx))
        } else if self.finance.recycle_void.is_some() {
            Some(self.recycle_void_dialog(window, cx))
        } else if self.finance.recycle_detail_id.is_some() {
            Some(self.recycle_detail_dialog(window, cx))
        } else if self.finance.show_recycle {
            Some(self.recycle_dialog(window, cx))
        } else if self.dictionary.show_dict_add {
            Some(self.dictionary_add_dialog(window, cx))
        } else if self.dictionary.dict_delete.is_some() {
            Some(self.dictionary_delete_dialog(cx))
        } else if self.dictionary.dict_hub.is_some() {
            Some(self.base_hub_dialog(window, cx))
        } else if self.inventory.show_moves {
            Some(self.moves_dialog(window, cx))
        } else if self.inventory.show_adjust {
            Some(self.adjust_dialog(window, cx))
        } else if self.inventory.show_stocktake {
            Some(self.stocktake_dialog(window, cx))
        } else if self.purchase.show_purchase_pay {
            Some(self.purchase_pay_dialog(window, cx))
        } else if self.purchase.show_purchase_detail {
            Some(self.purchase_detail_dialog(window, cx))
        } else if self.sale.show_sale_detail {
            Some(self.sale_detail_dialog(window, cx))
        } else if self.inventory.show_return_parts {
            Some(self.return_parts_dialog(window, cx))
        } else if self.settings_ui.show_demo_seed {
            Some(self.demo_seed_dialog(cx))
        } else if self.settings_ui.show_clear_data {
            Some(self.clear_data_dialog(cx))
        } else if self.settings_ui.show_user {
            Some(self.user_dialog(window, cx))
        } else if self.repair.detail_open && self.repair.detail.is_some() {
            Some(self.detail_dialog(cx))
        } else {
            None
        };

        let overlay = div()
            .absolute()
            .inset(px(0.))
            .occlude()
            .p(px(24.))
            .bg(p.overlay);
        if let Some(d) = dialog {
            return overlay
                .flex()
                .items_center()
                .justify_center()
                .child(d)
                .into_any_element();
        }
        // 登录页在卡片内自带提示条，避免重复渲染
        if self.session.auth.is_none() {
            return div().into_any_element();
        }
        // 页面提示放在内容区左下角，避免遮挡顶栏按钮和右侧工单操作区
        div()
            .absolute()
            .bottom(px(44.))
            .left(px(236.))
            .w(px(340.))
            .child(self.toast_banner(&p, cx))
            .into_any_element()
    }

    pub(crate) fn modal_frame(
        &self,
        cx: &mut gpui_kit::Context<Self>,
        title: &str,
        subtitle: &str,
        body: impl IntoElement,
        footer: impl IntoElement,
    ) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let mut frame = dialog_card(&p, 720., 720.)
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .child(
                        v_flex()
                            .gap(px(SPACE_1))
                            .child(Label::new(title).text_size(px(TEXT_MODAL_TITLE)).font_weight(FontWeight::BOLD).text_color(p.text))
                            .child(Label::new(subtitle).text_size(px(TEXT_AUX)).text_color(p.muted)),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new(format!("close-{}", title))
                            .ghost()
                            .label("×")
                            .on_click(cx.listener(|this: &mut App, _, _, cx| {
                                this.repair.show_repair = false;
                                this.repair.show_repair_customer_picker = false;
                                this.repair.show_repair_device_picker = false;
                                this.inventory.show_part = false;
                                this.inventory.part_cat_open = false;
                                this.inventory.part_brand_open = false;
                                this.inventory.show_model_picker = false;
                                this.repair.show_quote = false;
                                this.repair.show_quote_part_picker = false;
                                this.repair.show_quote_project_picker = false;
                                this.repair.show_quote_labor = false;
                                this.repair.show_consume = false;
                                this.repair.consume_edit = None;
                                this.repair.show_payment = false;
                                this.purchase.show_purchase = false;
                                this.purchase.show_purchase_picker = false;
                                this.partner.show_supplier_picker = false;
                                this.sale.show_sale_customer_picker = false;
                                this.partner.show_supplier_form = false;
                                this.partner.supplier_cat_open = false;
                                this.partner.supplier_edit_id = None;
                                this.partner.supplier_delete = None;
                                this.partner.show_customer = false;
                                this.partner.customer_edit_id = None;
                                this.partner.customer_delete = None;
                                this.finance.show_expense = false;
                                this.finance.show_recycle = false;
                                this.finance.show_recycle_part_picker = false;
                                this.finance.show_recycle_customer_picker = false;
                                this.finance.recycle_detail_id = None;
                                this.finance.recycle_void = None;
                                this.dictionary.show_dict_add = false;
                                this.dictionary.dict_hub = None;
                                this.dictionary.dict_edit_id = None;
                                this.dictionary.dict_delete = None;
                                this.dictionary.dict_rp_cat_open = false;
                                this.dictionary.dict_new_cat_open = false;
                                this.inventory.show_moves = false;
                                this.inventory.show_adjust = false;
                                this.inventory.show_stocktake = false;
                                this.purchase.show_purchase_detail = false;
                                this.sale.show_sale_detail = false;
                                this.inventory.show_return_parts = false;
                                this.settings_ui.show_user = false;
                                this.settings_ui.show_demo_seed = false;
                                this.settings_ui.show_clear_data = false;
                                this.attachment_preview = None;
                                this.repair.void_event_id = None;
                                this.repair.detail_open = false;
                                cx.notify();
                            })),
                    ),
            );
        if self.toast.message.is_some() {
            frame = frame.child(self.toast_banner(&p, cx));
        }
        frame
            .child(
                div()
                    .w_full()
                    .max_h(px(440.))
                    .overflow_scrollbar()
                    .child(body),
            )
            .child(div().h(px(1.)).w_full().bg(p.border))
            .child(footer)
    }
    /// 表单下拉框：点击展开选项列表，选项来自数据库字典
    pub(crate) fn dict_select_field(
        &mut self,
        p: &Palette,
        field: &'static str,
        value: &str,
        placeholder: &str,
        options: Vec<String>,
        is_open: bool,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let is_empty = value.trim().is_empty();
        let current = if is_empty {
            placeholder.to_string()
        } else {
            value.to_string()
        };
        let arrow = if is_open { "▴" } else { "▾" };
        let handle = h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .px(px(10.))
            .py(px(6.))
            .rounded(px(8.))
            .bg(p.bg)
            .border_1()
            .border_color(p.border)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    match field {
                        "cat" => {
                            this.inventory.part_cat_open = !this.inventory.part_cat_open;
                            this.inventory.part_brand_open = false;
                            this.partner.supplier_cat_open = false;
                            this.dictionary.dict_rp_cat_open = false;
                        }
                        "brand" => {
                            this.inventory.part_brand_open = !this.inventory.part_brand_open;
                            this.inventory.part_cat_open = false;
                            this.partner.supplier_cat_open = false;
                            this.dictionary.dict_rp_cat_open = false;
                        }
                        "rp_cat" => {
                            this.dictionary.dict_rp_cat_open = !this.dictionary.dict_rp_cat_open;
                            this.inventory.part_cat_open = false;
                            this.inventory.part_brand_open = false;
                            this.partner.supplier_cat_open = false;
                        }
                        _ => {
                            this.partner.supplier_cat_open = !this.partner.supplier_cat_open;
                            this.inventory.part_cat_open = false;
                            this.inventory.part_brand_open = false;
                            this.dictionary.dict_rp_cat_open = false;
                        }
                    }
                    cx.notify();
                }),
            )
            .child(
                Label::new(current)
                    .text_size(px(TEXT_AUX))
                    .text_color(if is_empty { p.muted } else { p.text })
                    .truncate(),
            )
            .child(
                Label::new(arrow)
                    .flex_shrink_0()
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.muted),
            );
        let mut wrap = v_flex().w_full().gap(px(4.)).child(handle);
        if is_open {
            let mut list = v_flex()
                .w_full()
                .max_h(px(168.))
                .overflow_scrollbar()
                .rounded(px(8.))
                .border_1()
                .border_color(p.border)
                .bg(p.surface);
            if options.is_empty() {
                list = list.child(
                    div().px(px(10.)).py(px(6.)).child(
                        Label::new("暂无选项，请先在基础资料维护")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    ),
                );
            }
            for opt in options {
                let selected = opt == value;
                let picked = opt.clone();
                list = list.child(
                    h_flex()
                        .w_full()
                        .px(px(10.))
                        .py(px(6.))
                        .bg(if selected { p.soft } else { p.surface })
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                match field {
                                    "cat" => {
                                        this.inventory.part_category = picked.clone();
                                        this.inventory.part_cat_open = false;
                                    }
                                    "brand" => {
                                        this.inventory.part_brand = picked.clone();
                                        this.inventory.part_brand_open = false;
                                    }
                                    "rp_cat" => {
                                        this.dictionary.dict_rp_category = picked.clone();
                                        this.dictionary.dict_rp_cat_open = false;
                                    }
                                    _ => {
                                        this.partner.supplier_category = picked.clone();
                                        this.partner.supplier_cat_open = false;
                                    }
                                }
                                cx.notify();
                            }),
                        )
                        .child(
                            Label::new(opt)
                                .text_size(px(TEXT_AUX))
                                .text_color(if selected { p.primary } else { p.text }),
                        ),
                );
            }
            wrap = wrap.child(list);
        }
        wrap.into_any_element()
    }
}
