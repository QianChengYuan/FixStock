use crate::task::Task;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex, Sizable};
use gpui_kit::InteractiveElement;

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
                    .ghost()
                    .label("批量导入")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toast.message = Some("批量导入请通过新建采购单逐笔录入".into());
                        cx.notify();
                    })),
            );

        let orders = self.data.purchases.clone();
        let pending = orders.iter().filter(|x| x.status != "received").count();
        let amount: i64 = orders.iter().map(|x| x.total).sum();
        let suppliers: std::collections::BTreeSet<String> = orders.iter().map(|x| x.supplier.clone()).collect();
        let kpis = h_flex()
            .w_full()
            .gap(px(16.))
            .child(kpi_card(&p, "采购总额", &fmt_money(amount), p.primary, &[]))
            .child(kpi_card(&p, "待入库单数", &pending.to_string(), p.warning, &[]))
            .child(kpi_card(&p, "部分到货", &orders.iter().filter(|x| x.status == "partial").count().to_string(), p.cyan, &[]))
            .child(kpi_card(&p, "供应商数", &suppliers.len().to_string(), p.success, &[]));

        let tabs = ["全部", "待审核", "采购中", "待入库", "已完成"];
        let mut tab_row = h_flex().items_center().gap(px(4.));
        for (idx, label) in tabs.iter().enumerate() {
            let i = idx;
            let active = self.purchase.purchase_tab == idx;
            tab_row = tab_row.child(
                div()
                    .px(px(12.))
                    .py(px(8.))
                    .cursor_pointer()
                    .border_b_2()
                    .border_color(if active { p.primary } else { p.border })
                    .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(move |this, _, _, cx| {
                        this.purchase.purchase_tab = i;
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

        let mut table = v_flex().gap(px(2.));
        table = table.child(table_header(
            &p,
            &["采购单号", "供应商", "配件明细", "数量", "采购金额", "下单日期", "到货状态", "操作"],
            &[84., 0., 0., 40., 82., 88., 76., 48.],
        ));
        let mut shown = 0usize;
        for po in orders.iter().filter(|x| match self.purchase.purchase_tab {
            1 => x.status == "draft",
            2 | 3 => x.status == "partial",
            4 => x.status == "received",
            _ => true,
        }) {
            shown += 1;
            let label = match po.status.as_str() {
                "draft" => "待审核",
                "partial" => "部分到货",
                "received" => "已完成",
                other => other,
            };
            let po_id = po.id.clone();
            let cells = vec![
                text_cell(&p, po.order_no.clone(), 84., p.primary),
                text_cell(&p, po.supplier.clone(), 0., p.text),
                text_cell(&p, "—".into(), 0., p.muted),
                text_cell(&p, "—".into(), 40., p.muted),
                text_cell(&p, fmt_money(po.total), 82., p.text),
                text_cell(&p, po.created_at.chars().take(10).collect(), 88., p.muted),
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
        let pending_orders: Vec<_> = orders.iter().filter(|x| x.status != "received").take(6).collect();
        for po in &pending_orders {
            pending_list = pending_list.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_shrink_0().w(px(6.)).h(px(6.)).rounded_full().bg(p.warning))
                    .child(
                        Label::new(po.supplier.clone())
                            .text_size(px(12.))
                            .text_color(p.text)
                            .flex_1()
                            .min_w(px(0.))
                            .truncate(),
                    )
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
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_purchase_dialog(window, cx);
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
