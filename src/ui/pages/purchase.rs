use crate::task::Task;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex, Sizable};

use crate::ui::*;
use crate::ui::App;

impl App {
    // -- purchase -----------------------------------------------------------

    pub(crate) fn purchase_view(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let head = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(page_title(&p, "采购进货", "供应商 · 采购单 · 入库核验"))
            .child(div().flex_1())
            .child(
                Button::new("pur-new")
                    .primary()
                    .label("＋ 新建采购单")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_purchase_dialog(window, cx);
                    })),
            )
            .child(
                Button::new("pur-import")
                    .secondary()
                    .label("批量导入")
                    .on_click(cx.listener(|this, _, _, cx| {
            this.toast.warning("批量导入请通过新建采购单逐笔录入");
                        cx.notify();
                    })),
            );

        let orders = self.data.purchases.clone();
        let pending = orders
            .iter()
            .filter(|x| x.status != "received" && x.status != "cancelled")
            .count();
        let amount: i64 = orders.iter().map(|x| x.display_total()).sum();
        let suppliers: std::collections::BTreeSet<String> = orders.iter().map(|x| x.supplier.clone()).collect();
        let kpis = h_flex()
            .w_full()
            .gap(px(16.))
            .child(kpi_card(&p, "采购总额", &fmt_money(amount), p.primary, &[]))
            .child(kpi_card(&p, "待入库单数", &pending.to_string(), p.warning, &[]))
            .child(kpi_card(&p, "部分到货", &orders.iter().filter(|x| x.status == "partial").count().to_string(), p.cyan, &[]))
            .child(kpi_card(&p, "涉及供应商", &suppliers.len().to_string(), p.success, &[]));

        let tabs = ["全部", "待下单", "部分到货", "已入库", "已取消"];
        let mut tab_row = h_flex().items_center().gap(px(4.));
        for (idx, label) in tabs.iter().enumerate() {
            let i = idx;
            let active = self.purchase.purchase_tab == idx;
            tab_row = tab_row.child(underline_tab(&p, label, active, cx.listener(move |this, _, _, cx| {
                this.purchase.purchase_tab = i;
                cx.notify();
            })));
        }

        let mut table = v_flex().gap(px(2.));
        table = table.child(table_header(
            &p,
            &["采购单号", "供应商", "配件明细", "数量", "采购金额", "下单日期", "到货状态", "操作"],
            &[84., 0., 0., 40., 100., 84., 76., 48.],
        ));
        let mut shown = 0usize;
        for po in orders.iter().filter(|x| match self.purchase.purchase_tab {
            1 => x.status == "draft",
            2 => x.status == "partial",
            3 => x.status == "received",
            4 => x.status == "cancelled",
            _ => true,
        }) {
            shown += 1;
            let label = purchase_status_label(&po.status);
            let qty = if po.total_qty > 0 { po.total_qty.to_string() } else { "—".into() };
            let po_id = po.id.clone();
            let cells = vec![
                text_cell(&p, po.order_no.clone(), 84., p.primary),
                text_cell(&p, po.supplier.clone(), 0., p.text),
                text_cell(&p, po.item_summary.clone(), 0., p.text),
                text_cell(&p, qty, 40., p.text),
                div()
                    .w(px(100.))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(Label::new(fmt_money(po.display_total())).text_size(px(TEXT_AUX)).text_color(p.text))
                    .child(
                        Label::new(if matches!(po.status.as_str(), "received" | "partial") {
                            if po.unpaid_amount > 0 {
                                format!("未付 {}", fmt_money(po.unpaid_amount))
                            } else {
                                "已付清".to_string()
                            }
                        } else {
                            String::new()
                        })
                        .text_size(px(TEXT_MICRO))
                        .text_color(if po.status == "received" || po.status == "partial" {
                            if po.unpaid_amount > 0 { p.warning } else { p.success }
                        } else {
                            p.muted
                        }),
                    )
                    .into_any_element(),
                text_cell(&p, po.created_at.chars().take(10).collect(), 84., p.muted),
                pill_cell(&p, label, 76., p.text_tone(&po.status)),
                div().w(px(48.)).flex_shrink_0().child(
                    Button::new(format!("view-po-{}", po.id))
                        .ghost()
                        .small()
                        .label("查看")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.inputs.retain(|k, _| !k.starts_with("recv_") && !k.starts_with("ret_"));
                            let id = po_id.clone();
                            this.with_auth(|a| Task::PurchaseDetail { auth: a.clone(), id });
                            cx.notify();
                        })),
                )
                .into_any_element(),
            ];
            table = table.child(table_row(&p, cells, false));
        }
        if shown == 0 {
            table = table.child(placeholder(&p, "暂无符合条件的采购单"));
        }

        let mut pending_list = v_flex().gap(px(6.));
        let pending_orders: Vec<_> = orders
            .iter()
            .filter(|x| x.status != "received" && x.status != "cancelled")
            .take(6)
            .collect();
        for po in &pending_orders {
            pending_list = pending_list.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_shrink_0().w(px(6.)).h(px(6.)).rounded_full().bg(p.warning))
                    .child(
                        Label::new(po.supplier.clone())
                            .text_size(px(TEXT_AUX))
                            .text_color(p.text)
                            .flex_1()
                            .min_w(px(0.))
                            .truncate(),
                    )
                    .child(Label::new(fmt_money(po.display_total())).text_size(px(TEXT_MICRO)).text_color(p.muted)),
            );
        }
        if pending_orders.is_empty() {
            pending_list = pending_list.child(Label::new("全部采购单已入库").text_size(px(TEXT_AUX)).text_color(p.success));
        }
        pending_list = pending_list.child(
            Button::new("side-new-po")
                .secondary()
                .label("新建采购单")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_purchase_dialog(window, cx);
                })),
        );

        use std::collections::BTreeMap;
        let mut by_supplier: BTreeMap<String, i64> = BTreeMap::new();
        for po in &orders {
            let value = po.display_total();
            if value > 0 {
                *by_supplier.entry(po.supplier.clone()).or_default() += value;
            }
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
            .gap(px(16.))
            .child(head)
            .child(kpis)
            .child(
                h_flex()
                    .w_full()
                    .gap(px(16.))
                    .items_start()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .child(panel(
                                &p,
                                "采购单列表",
                                v_flex()
                                    .w_full()
                                    .gap(px(8.))
                                    .child(tab_row)
                                    .child(table_scroll_min(table, 700.)),
                            )),
                    )
                    .child(
                        v_flex()
                            .w(px(340.))
                            .flex_shrink_0()
                            .gap(px(16.))
                            .child(panel(&p, "待入库核验", pending_list))
                            .child(panel(&p, "供应商采购占比", share)),
                    ),
            )
    }
}
