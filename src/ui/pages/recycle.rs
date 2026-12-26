use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::{h_flex, v_flex, Sizable};

use crate::ui::*;
use crate::ui::App;

impl App {
    // -- recycle ------------------------------------------------------------

    pub(crate) fn open_recycle_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        for (key, placeholder, default, masked) in [
            ("rec_customer", "回收客户姓名", "", false),
            ("rec_phone", "手机号", "", false),
            ("rec_serial", "设备序列号 / IMEI", "", false),
            ("rec_qty", "回收数量", "1", false),
            ("rec_price", "回收单价（元）", "0.00", false),
            ("rec_remarks", "备注", "", false),
        ] {
            self.ensure_input(key, placeholder, default, masked, window, cx);
            self.set_text(key, default, window, cx);
        }
        self.finance.recycle_part_id = self
            .data
            .parts
            .first()
            .map(|p| p.id.clone())
            .unwrap_or_default();
        self.finance.recycle_method_idx = 0;
        self.finance.recycle_store_idx = 0;
        self.finance.show_recycle_part_picker = false;
        self.finance.show_recycle_customer_picker = false;
        if let Some(state) = self.inputs.get("rec_qty").cloned() {
            let sub = cx.subscribe(&state, |_this: &mut App, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            });
            self.finance.recycle_qty_sub = Some(sub);
        }
        if let Some(state) = self.inputs.get("rec_price").cloned() {
            let sub = cx.subscribe(&state, |_this: &mut App, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            });
            self.finance.recycle_price_sub = Some(sub);
        }
        self.finance.show_recycle = true;
        cx.notify();
    }

    pub(crate) fn open_recycle_void(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        self.ensure_input(
            "rec_void_reason",
            "请输入撤销原因（必填）",
            "",
            false,
            window,
            cx,
        );
        self.set_text("rec_void_reason", "", window, cx);
        self.finance.recycle_void = Some(id.to_string());
        cx.notify();
    }

    pub(crate) fn recycle_view(
        &mut self,
        _window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> impl IntoElement {
        let p = Palette::new(self.dark);
        if self.finance.recycle_kw_sub.is_none() {
            if let Some(state) = self.inputs.get("recycle_kw").cloned() {
                let sub = cx.subscribe(&state, |_this: &mut App, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        cx.notify();
                    }
                });
                self.finance.recycle_kw_sub = Some(sub);
            }
        }
        let can = self
            .session
            .auth
            .as_ref()
            .map(|a| a.can(Permission::Inventory))
            .unwrap_or(false);
        let head = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(page_title(&p, "回收单", "旧机与配件回收入库 · 回收支出与库存冲回"))
            .child(div().flex_1())
            .child(
                Button::new("recycle-new")
                    .primary()
                    .label("＋ 新建回收")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_recycle_dialog(window, cx);
                    })),
            );

        let normal: Vec<&RecycleRow> = self.data.recycles.iter().filter(|r| !r.is_void()).collect();
        let qty_total: i64 = normal.iter().map(|r| r.quantity).sum();
        let amount_total: i64 = normal.iter().map(|r| r.total()).sum();
        let mut kinds: Vec<&str> = Vec::new();
        for r in &normal {
            if !r.part_name.is_empty() && !kinds.contains(&r.part_name.as_str()) {
                kinds.push(r.part_name.as_str());
            }
        }
        let kpis = h_flex()
            .w_full()
            .gap(px(16.))
            .child(kpi_card(&p, "有效回收单", &normal.len().to_string(), p.primary, &[]))
            .child(kpi_card(&p, "有效回收数量", &qty_total.to_string(), p.cyan, &[]))
            .child(kpi_card(&p, "有效回收金额", &fmt_money(amount_total), p.warning, &[]))
            .child(kpi_card(&p, "回收配件种类", &kinds.len().to_string(), p.success, &[]));

        let kw = self.text("recycle_kw", cx).trim().to_lowercase();
        let tab = self.finance.recycle_tab.min(2);
        let mut tab_row = h_flex().items_center().gap(px(2.));
        for (i, label) in ["全部", "已入库", "已撤销"].iter().enumerate() {
            let idx = i;
            let active = tab == idx;
            tab_row = tab_row.child(underline_tab(
                &p,
                label,
                active,
                cx.listener(move |this, _, _, cx| {
                    this.finance.recycle_tab = idx;
                    cx.notify();
                }),
            ));
        }
        let filter_row = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(tab_row)
            .child(div().flex_1())
            .child(div().w(px(300.)).child(self.input_el("recycle_kw")));

        let visible: Vec<&RecycleRow> = self
            .data
            .recycles
            .iter()
            .filter(|r| match tab {
                1 => !r.is_void(),
                2 => r.is_void(),
                _ => true,
            })
            .filter(|r| {
                kw.is_empty()
                    || r.recycle_no.to_lowercase().contains(&kw)
                    || r.customer.to_lowercase().contains(&kw)
                    || r.phone.to_lowercase().contains(&kw)
                    || r.serial_number.to_lowercase().contains(&kw)
                    || r.part_name.to_lowercase().contains(&kw)
                    || r.part_sku.to_lowercase().contains(&kw)
                    || r.method_name.to_lowercase().contains(&kw)
                    || r.store_name.to_lowercase().contains(&kw)
                    || r.recycler.to_lowercase().contains(&kw)
            })
            .collect();

        let mut table = v_flex().gap(px(2.));
        table = table.child(table_header(
            &p,
            &[
                "回收单号", "客户", "配件", "数量", "回收金额", "门店", "付款方式", "状态", "操作",
            ],
            &[108., 0., 0., 50., 90., 84., 76., 82., 112.],
        ));
        for r in &visible {
            let muted = r.is_void();
            let main_color = if muted { p.muted } else { p.text };
            let empty = |s: &str| {
                if s.trim().is_empty() {
                    "—".to_string()
                } else {
                    s.to_string()
                }
            };
            let detail_id = r.id.clone();
            let void_id = r.id.clone();
            let normal = !r.is_void();
            let mut actions = h_flex().w(px(112.)).items_center().gap(px(4.)).flex_shrink_0();
            actions = actions.child(
                Button::new(format!("view-recycle-{}", r.id))
                    .ghost()
                    .small()
                    .label("详情")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.finance.recycle_detail_id = Some(detail_id.clone());
                        cx.notify();
                    })),
            );
            if normal {
                actions = actions.child(
                    Button::new(format!("void-recycle-{}", r.id))
                        .danger()
                        .small()
                        .label("撤销")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.finance.recycle_detail_id = None;
                            this.open_recycle_void(&void_id, window, cx);
                        })),
                );
            }
            let cells = vec![
                text_cell(
                    &p,
                    r.recycle_no.clone(),
                    108.,
                    if muted { p.muted } else { p.primary },
                ),
                text_cell(&p, empty(&r.customer), 0., main_color),
                text_cell(&p, empty(&r.part_name), 0., main_color),
                text_cell(&p, r.quantity.to_string(), 50., main_color),
                text_cell(&p, fmt_money(r.total()), 90., main_color),
                text_cell(&p, empty(&r.store_name), 84., p.muted),
                text_cell(&p, empty(&r.method_name), 76., p.muted),
                pill_cell(
                    &p,
                    r.status_label(),
                    82.,
                    if muted { p.muted } else { p.success },
                ),
                actions.into_any_element(),
            ];
            table = table.child(table_row(&p, cells, false));
        }
        if visible.is_empty() {
            let hint = if !can {
                "当前账号无回收单查看权限（需要库存权限）"
            } else if self.data.recycles.is_empty() {
                "暂无回收单，点击右上角「＋ 新建回收」登记"
            } else {
                "暂无符合条件的回收单"
            };
            table = table.child(placeholder(&p, hint));
        }

        let list = v_flex().w_full().gap(px(10.)).child(filter_row).child(table_scroll(table));
        v_flex()
            .w_full()
            .gap(px(16.))
            .child(head)
            .child(kpis)
            .child(panel(&p, "回收单列表", list))
    }
}
