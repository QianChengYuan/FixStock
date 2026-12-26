use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{h_flex, v_flex, Sizable};

use crate::task::Task;
use crate::ui::*;
use crate::ui::App;

impl App {
    fn clear_scope_row(
        &self,
        label: &str,
        description: &str,
        checked: bool,
        idx: usize,
        cx: &mut gpui_kit::Context<Self>,
    ) -> impl IntoElement {
        let p = Palette::new(self.dark);
        h_flex()
            .w_full()
            .items_start()
            .gap(px(9.))
            .px(px(10.))
            .py(px(8.))
            .rounded(px(RADIUS_CONTROL))
            .bg(if checked { p.primary.opacity(0.06) } else { p.bg })
            .border_1()
            .border_color(if checked { p.primary.opacity(0.45) } else { p.border })
            .cursor_pointer()
            .on_mouse_down(
                gpui_kit::MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    let s = &mut this.settings_ui.clear_scope;
                    match idx {
                        0 => s.customers = !s.customers,
                        1 => s.suppliers = !s.suppliers,
                        2 => s.inventory = !s.inventory,
                        3 => s.repairs = !s.repairs,
                        4 => s.purchases = !s.purchases,
                        5 => s.sales = !s.sales,
                        6 => s.recycles = !s.recycles,
                        7 => s.finance = !s.finance,
                        _ => s.audit_logs = !s.audit_logs,
                    }
                    cx.notify();
                }),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .mt(px(1.))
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
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.on_ink(1.0)),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(1.))
                    .child(
                        Label::new(label.to_string())
                            .text_size(px(TEXT_BODY))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text),
                    )
                    .child(
                        div()
                            .w_full()
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted)
                            .child(description.to_string()),
                    ),
            )
    }

    pub(crate) fn demo_seed_dialog(&mut self, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let intro = div()
            .w_full()
            .text_size(px(TEXT_BODY))
            .text_color(p.text)
            .child("向当前空数据库写入一套连贯、可操作的演示业务数据，方便体验完整流程。");
        let mut rows = v_flex().w_full().gap(px(8.));
        for (title, detail) in [
            (
                "客户与供应商",
                "客户 3 位：张伟、李娜、深圳星辰科技有限公司；供应商 2 家：华强北数码配件批发、精工配件厂。",
            ),
            (
                "配件与库存",
                "4 个配件档案：iPhone 14 屏幕总成、iPhone 14 电池、华为 Mate 60 屏幕总成、Type-C 充电口排线；含期初库存与低库存预警。",
            ),
            (
                "采购与销售",
                "1 张采购入库单；1 张零售单（李娜购买 iPhone 14 电池，微信收款 ¥180）。",
            ),
            (
                "维修工单",
                "3 张工单：已完成并已取机（含质保）1 张、待取机（已收定金 ¥100、待收 ¥180）1 张、维修中 1 张。",
            ),
            (
                "回收与收支",
                "1 张回收单（回收 Type-C 排线 ×2，自动登记回收支出 ¥60）；另含手工收支流水与完整操作日志。",
            ),
        ] {
            rows = rows.child(
                v_flex()
                    .w_full()
                    .gap(px(2.))
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(RADIUS_CONTROL))
                    .bg(p.bg)
                    .border_1()
                    .border_color(p.border)
                    .child(
                        Label::new(title)
                            .text_size(px(TEXT_BODY))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text),
                    )
                    .child(
                        div()
                            .w_full()
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted)
                            .child(detail),
                    ),
            );
        }
        let notice = div()
            .w_full()
            .text_size(px(TEXT_AUX))
            .text_color(p.warning)
            .child(
                "仅当当前没有业务数据时可载入，不会覆盖已有数据。演示数据会写入「演示数据」备注，不会修改账号、门店或机型字典，之后可在「清空数据」中按范围清理。",
            );

        let body = v_flex()
            .w(px(540.))
            .gap(px(10.))
            .child(intro)
            .child(rows)
            .child(notice);

        let header = h_flex()
            .w_full()
            .items_start()
            .child(
                v_flex()
                    .gap(px(SPACE_1))
                    .child(
                        Label::new("载入测试数据")
                            .text_size(px(TEXT_MODAL_TITLE))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("一键生成客户、配件、采购、维修、销售、回收与收支演示数据")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("close-demo-seed")
                    .ghost()
                    .label("×")
                    .on_click(cx.listener(|this: &mut App, _, _, cx| {
                        this.settings_ui.show_demo_seed = false;
                        cx.notify();
                    })),
            );

        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new("仅在空业务库中可用")
                    .text_size(px(TEXT_AUX))
                    .text_color(p.muted),
            )
            .child(div().flex_1())
            .child(
                Button::new("demo-seed-cancel")
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this: &mut App, _, _, cx| {
                        this.settings_ui.show_demo_seed = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("demo-seed-confirm")
                    .primary()
                    .label("确认载入")
                    .on_click(cx.listener(|this: &mut App, _, _, cx| {
                        let Some(auth) = this.session.auth.clone() else {
                            this.toast.error("请先登录");
                            cx.notify();
                            return;
                        };
                        this.send(Task::LoadDemoData { auth });
                        cx.notify();
                    })),
            );

        let mut card = dialog_card(&p, 600., 720.)
            .child(header);
        if self.toast.message.is_some() {
            card = card.child(self.toast_banner(&p, cx));
        }
        card.child(
            div()
                .w_full()
                .max_h(px(440.))
                .overflow_scrollbar()
                .child(body),
        )
        .child(div().h(px(1.)).w_full().bg(p.border))
        .child(footer)
        .into_any_element()
    }

    pub(crate) fn clear_data_dialog(&mut self, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let scope = self.settings_ui.clear_scope;
        let selected_count = scope.selected_labels().len();

        let header = h_flex()
            .w_full()
            .items_start()
            .child(
                v_flex()
                    .gap(px(SPACE_1))
                    .child(
                        Label::new("清空数据")
                            .text_size(px(TEXT_MODAL_TITLE))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("按需选择清空范围；执行前会自动备份完整数据库")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("close-clear-data")
                    .ghost()
                    .label("×")
                    .on_click(cx.listener(|this: &mut App, _, _, cx| {
                        this.settings_ui.show_clear_data = false;
                        cx.notify();
                    })),
            );

        let warning = h_flex()
            .w_full()
            .items_start()
            .gap(px(8.))
            .px(px(10.))
            .py(px(8.))
            .rounded(px(RADIUS_CONTROL))
            .bg(p.danger.opacity(0.07))
            .border_1()
            .border_color(p.danger.opacity(0.3))
            .child(
                Label::new("操作不可撤销")
                    .text_size(px(TEXT_AUX))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.danger),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_size(px(TEXT_AUX))
                    .text_color(p.text)
                    .child(
                        "账号、角色、门店、仓库、收付款方式、基础字典和机型库始终保留；业务单据之间如有引用关系，需要同时勾选相关模块。",
                    ),
            );

        let tools = h_flex()
            .w_full()
            .items_center()
            .gap(px(6.))
            .child(
                Label::new("清空范围")
                    .text_size(px(TEXT_BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text),
            )
            .child(div().flex_1())
            .child(
                Button::new("clear-select-all")
                    .secondary()
                    .small()
                    .label("全选")
                    .on_click(cx.listener(|this: &mut App, _, _, cx| {
                        this.settings_ui.clear_scope = ClearDataScope::all();
                        cx.notify();
                    })),
            )
            .child(
                Button::new("clear-select-none")
                    .ghost()
                    .small()
                    .label("全不选")
                    .on_click(cx.listener(|this: &mut App, _, _, cx| {
                        this.settings_ui.clear_scope = ClearDataScope::default();
                        cx.notify();
                    })),
            );

        let mut rows = v_flex().w_full().gap(px(6.)).child(tools);
        let entries = [
            (
                "客户与设备",
                "客户资料及名下设备。仍被维修工单、销售单或回收单引用时，需要同时勾选对应模块。",
                scope.customers,
            ),
            (
                "供应商",
                "供应商档案。仍被采购单引用时，需要同时勾选采购单。",
                scope.suppliers,
            ),
            (
                "库存与配件",
                "配件档案、库存、适配机型、库存流水与盘点记录。配件有业务引用时需同时勾选相应单据模块。",
                scope.inventory,
            ),
            (
                "维修工单",
                "维修工单、报价明细、领退料记录、质保与维修收款流水。",
                scope.repairs,
            ),
            (
                "采购单",
                "采购单、采购明细及采购退货记录。",
                scope.purchases,
            ),
            (
                "销售单",
                "销售单、销售明细、退货记录与销售收款流水。",
                scope.sales,
            ),
            (
                "回收单",
                "回收单及对应的回收支出记录；不影响其他手工收支。",
                scope.recycles,
            ),
            (
                "收支流水",
                "收支管理中的收入/支出记录。维修收款、销售收款和回收支出分别随各自单据处理。",
                scope.finance,
            ),
            (
                "操作日志",
                "审计日志。清空后会记录一条本次清空操作的审计记录。",
                scope.audit_logs,
            ),
        ];
        for (idx, (label, desc, checked)) in entries.into_iter().enumerate() {
            rows = rows.child(self.clear_scope_row(label, desc, checked, idx, cx));
        }

        let body = v_flex()
            .w(px(560.))
            .gap(px(10.))
            .child(warning)
            .child(rows);

        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new(if selected_count == 0 {
                    "尚未选择清空范围".to_string()
                } else {
                    format!("已选择 {selected_count} 项")
                })
                .text_size(px(TEXT_AUX))
                .text_color(if selected_count == 0 { p.muted } else { p.danger }),
            )
            .child(div().flex_1())
            .child(
                Button::new("clear-data-cancel")
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this: &mut App, _, _, cx| {
                        this.settings_ui.show_clear_data = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("clear-data-confirm")
                    .danger()
                    .label("确认清空所选数据")
                    .on_click(cx.listener(|this: &mut App, _, _, cx| {
                        let scope = this.settings_ui.clear_scope;
                        if !scope.any() {
                            this.toast.error("请至少选择一个需要清空的数据范围");
                            cx.notify();
                            return;
                        }
                        let Some(auth) = this.session.auth.clone() else {
                            this.toast.error("请先登录");
                            cx.notify();
                            return;
                        };
                        this.send(Task::ClearBusinessData { auth, scope });
                        cx.notify();
                    })),
            );

        let mut card = dialog_card(&p, 620., 720.).child(header);
        if self.toast.message.is_some() {
            card = card.child(self.toast_banner(&p, cx));
        }
        card.child(
            div()
                .w_full()
                .max_h(px(440.))
                .overflow_scrollbar()
                .child(body),
        )
        .child(div().h(px(1.)).w_full().bg(p.border))
        .child(footer)
        .into_any_element()
    }
}
