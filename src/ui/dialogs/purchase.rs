use crate::task::Task;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex, Sizable};
use gpui_kit::InteractiveElement;

use crate::ui::*;
use crate::ui::App;

impl App {
    pub(crate) fn open_purchase_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) {
        self.purchase.purchase_lines.clear();
        self.purchase.purchase_next_line = 0;
        self.purchase.purchase_subs.clear();
        self.purchase.pur_pick_sub = None;
        self.purchase.show_purchase_picker = false;
        self.partner.show_supplier_picker = false;
        self.partner.sup_pick_sub = None;
        self.inputs.retain(|k, _| !k.starts_with("pur_"));
        self.set_text("supplier", "", window, cx);
        self.purchase.show_purchase = true;
        cx.notify();
    }

    pub(crate) fn add_purchase_line(
        &mut self,
        part: &PartRow,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        if self.purchase.purchase_lines.iter().any(|l| l.part_id == part.id) {
            return;
        }
        let lid = self.purchase.purchase_next_line;
        self.purchase.purchase_next_line += 1;
        let ref_cost = if part.cost_price > 0 {
            part.cost_price as f64 / 100.0
        } else {
            part.avg_cost as f64 / 10000.0
        };
        let cost_text = format!("{:.2}", ref_cost);
        let qty_key = format!("pur_qty_{lid}");
        let cost_key = format!("pur_cost_{lid}");
        self.ensure_input(&qty_key, "1", "1", false, window, cx);
        self.ensure_input(&cost_key, "0.00", &cost_text, false, window, cx);
        self.set_text(&qty_key, "1", window, cx);
        self.set_text(&cost_key, &cost_text, window, cx);
        for key in [qty_key, cost_key] {
            if let Some(state) = self.inputs.get(&key).cloned() {
                let sub = cx.subscribe(
                    &state,
                    |_this: &mut App, _, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            cx.notify();
                        }
                    },
                );
                self.purchase.purchase_subs.push(sub);
            }
        }
        self.purchase.purchase_lines.push(PurchaseLineRow {
            line_id: lid,
            part_id: part.id.clone(),
            part_name: part.name.clone(),
            part_sku: part.sku.clone(),
            part_category: part.category.clone(),
        });
    }

    pub(crate) fn purchase_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let mut body = v_flex().w_full().gap(px(12.));

        // 供应商 + 常用供应商快捷选择
        let mut supplier_block = v_flex().w_full().gap(px(6.)).child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(10.))
                .child(Label::new("供应商").text_size(px(12.)).text_color(p.muted).w(px(70.)))
                .child(div().flex_1().min_w(px(0.)).child(self.input_el("supplier")))
                .child(
                    Button::new("pur-supplier-search")
                        .ghost()
                        .label("查找")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.purchase.show_purchase_picker = false;
                            this.ensure_input(
                                "pur_sup_kw",
                                "搜索供应商名称 / 电话 / 联系人",
                                "",
                                false,
                                window,
                                cx,
                            );
                            this.set_text("pur_sup_kw", "", window, cx);
                            if let Some(state) = this.inputs.get("pur_sup_kw").cloned() {
                                let sub = cx.subscribe(
                                    &state,
                                    |_this: &mut App, _, event: &InputEvent, cx| {
                                        if matches!(event, InputEvent::Change) {
                                            cx.notify();
                                        }
                                    },
                                );
                                this.partner.sup_pick_sub = Some(sub);
                            }
                            this.send(Task::ListSuppliers);
                            this.partner.show_supplier_picker = true;
                            cx.notify();
                        })),
                ),
        );
        let mut known: Vec<String> = self
            .data.purchases
            .iter()
            .map(|x| x.supplier.clone())
            .filter(|s| !s.trim().is_empty())
            .collect();
        known.sort();
        known.dedup();
        if !known.is_empty() {
            let mut chips = h_flex()
                .w_full()
                .items_center()
                .gap(px(6.))
                .flex_wrap()
                .child(Label::new("常用").text_size(px(11.)).text_color(p.muted));
            for name in known.into_iter().take(8) {
                let picked = name.clone();
                chips = chips.child(
                    div()
                        .px(px(9.))
                        .py(px(3.))
                        .rounded_full()
                        .border_1()
                        .border_color(p.border)
                        .bg(p.bg)
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                this.set_text("supplier", &picked, window, cx);
                                cx.notify();
                            }),
                        )
                        .child(Label::new(name).text_size(px(11.)).text_color(p.muted)),
                );
            }
            supplier_block = supplier_block.child(chips);
        }
        body = body.child(supplier_block);

        // 明细工具栏
        body = body.child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .child(
                    Label::new(format!("采购明细（{} 项）", self.purchase.purchase_lines.len()))
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text),
                )
                .child(div().flex_1())
                .child(
                    Button::new("pur-add-part")
                        .primary()
                        .label("＋ 添加配件")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.partner.show_supplier_picker = false;
                            this.ensure_input("pur_pick_kw", "搜索配件名称 / 编码", "", false, window, cx);
                            this.set_text("pur_pick_kw", "", window, cx);
                            if let Some(state) = this.inputs.get("pur_pick_kw").cloned() {
                                let sub = cx.subscribe(
                                    &state,
                                    |_this: &mut App, _, event: &InputEvent, cx| {
                                        if matches!(event, InputEvent::Change) {
                                            cx.notify();
                                        }
                                    },
                                );
                                this.purchase.pur_pick_sub = Some(sub);
                            }
                            this.purchase.show_purchase_picker = true;
                            cx.notify();
                        })),
                ),
        );

        let mut total_cents: i64 = 0;
        if self.purchase.purchase_lines.is_empty() {
            body = body.child(
                div()
                    .w_full()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.bg)
                    .p(px(18.))
                    .child(
                        v_flex()
                            .w_full()
                            .items_center()
                            .gap(px(4.))
                            .child(Label::new("尚未添加配件").text_size(px(13.)).text_color(p.text))
                            .child(
                                Label::new("点击右上角「＋ 添加配件」从配件库搜索选择，可一次选择多个配件")
                                    .text_size(px(11.))
                                    .text_color(p.muted),
                            ),
                    ),
            );
        } else {
            body = body.child(table_header(
                &p,
                &["配件", "数量", "采购单价（元）", "小计", "操作"],
                &[0., 88., 120., 86., 52.],
            ));
            for line in &self.purchase.purchase_lines {
                let k_qty = format!("pur_qty_{}", line.line_id);
                let k_cost = format!("pur_cost_{}", line.line_id);
                let qty: i64 = self.text(&k_qty, cx).trim().parse().unwrap_or(0);
                let cost = parse_money_cents(&self.text(&k_cost, cx)).unwrap_or(0);
                let sub = qty.max(0).saturating_mul(cost);
                total_cents += sub;
                let lid = line.line_id;
                let name = line.part_name.clone();
                let sku = line.part_sku.clone();
                let cat = if line.part_category.trim().is_empty() {
                    "未分类".to_string()
                } else {
                    line.part_category.clone()
                };
                body = body.child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(8.))
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(8.))
                        .bg(p.bg)
                        .child(
                            div().flex_1().min_w(px(0.)).child(
                                v_flex()
                                    .gap(px(2.))
                                    .child(
                                        Label::new(name)
                                            .text_size(px(12.))
                                            .text_color(p.text)
                                            .truncate(),
                                    )
                                    .child(
                                        Label::new(format!("{} · {}", sku, cat))
                                            .text_size(px(10.))
                                            .text_color(p.muted)
                                            .truncate(),
                                    ),
                            ),
                        )
                        .child(div().w(px(88.)).flex_shrink_0().child(self.input_el(&k_qty)))
                        .child(div().w(px(120.)).flex_shrink_0().child(self.input_el(&k_cost)))
                        .child(
                            div().w(px(86.)).flex_shrink_0().child(
                                Label::new(fmt_money(sub))
                                    .text_size(px(12.))
                                    .text_color(p.text),
                            ),
                        )
                        .child(
                            div().w(px(52.)).flex_shrink_0().child(
                                Button::new(format!("pur-del-{lid}"))
                                    .ghost()
                                    .small()
                                    .label("移除")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(pos) =
                                            this.purchase.purchase_lines.iter().position(|x| x.line_id == lid)
                                        {
                                            this.purchase.purchase_lines.remove(pos);
                                        }
                                        cx.notify();
                                    })),
                            ),
                        ),
                );
            }
            body = body.child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .items_center()
                    .gap(px(8.))
                    .pt(px(4.))
                    .child(
                        Label::new(format!("共 {} 项", self.purchase.purchase_lines.len()))
                            .text_size(px(12.))
                            .text_color(p.muted),
                    )
                    .child(
                        Label::new("预计采购金额")
                            .text_size(px(12.))
                            .text_color(p.muted),
                    )
                    .child(
                        Label::new(fmt_money(total_cents))
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.primary),
                    ),
            );
        }

        let item_count = self.purchase.purchase_lines.len();
        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new(format!("共 {} 项 · 预计 {}", item_count, fmt_money(total_cents)))
                    .text_size(px(12.))
                    .text_color(p.muted),
            )
            .child(div().flex_1())
            .child(
                Button::new("pur-cancel")
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.purchase.show_purchase = false;
                        this.purchase.show_purchase_picker = false;
                        this.partner.show_supplier_picker = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("pur-save")
                    .primary()
                    .label("保存采购单")
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.purchase.purchase_lines.is_empty() {
                            this.toast.message = Some("请先添加采购明细".into());
                            cx.notify();
                            return;
                        }
                        let supplier = this.text("supplier", cx).trim().to_string();
                        if supplier.is_empty() {
                            this.toast.message = Some("请填写供应商名称".into());
                            cx.notify();
                            return;
                        }
                        let mut lines: Vec<ReceiveLine> = Vec::new();
                        for (idx, row) in this.purchase.purchase_lines.iter().enumerate() {
                            let qty: i64 = this
                                .text(&format!("pur_qty_{}", row.line_id), cx)
                                .trim()
                                .parse()
                                .unwrap_or(0);
                            if qty <= 0 {
                                this.toast.message = Some(format!("第 {} 行数量必须大于 0", idx + 1));
                                cx.notify();
                                return;
                            }
                            let cost_s = this.text(&format!("pur_cost_{}", row.line_id), cx);
                            let Some(unit_cost) = parse_money_cents(&cost_s) else {
                                this.toast.message = Some(format!("第 {} 行采购单价格式不正确", idx + 1));
                                cx.notify();
                                return;
                            };
                            if unit_cost < 0 {
                                this.toast.message = Some(format!("第 {} 行采购单价不能为负", idx + 1));
                                cx.notify();
                                return;
                            }
                            lines.push(ReceiveLine {
                                part_id: row.part_id.clone(),
                                qty,
                                unit_cost,
                            });
                        }
                        this.purchase.show_purchase = false;
                        this.purchase.show_purchase_picker = false;
                        this.partner.show_supplier_picker = false;
                        this.purchase.purchase_lines.clear();
                        this.purchase.purchase_subs.clear();
                        this.purchase.pur_pick_sub = None;
                        this.partner.sup_pick_sub = None;
                        this.inputs.retain(|k, _| !k.starts_with("pur_"));
                        this.with_auth(|a| Task::CreatePurchase {
                            auth: a.clone(),
                            supplier,
                            lines,
                        });
                        let _ = window;
                        cx.notify();
                    })),
            );
        let modal = self
            .modal_frame(cx, "新建采购单", "选择供应商与配件，填写数量与采购单价", body, footer)
            .into_any_element();
        let picker = if self.partner.show_supplier_picker {
            Some(self.supplier_picker_dialog(window, cx))
        } else if self.purchase.show_purchase_picker {
            Some(self.purchase_part_picker_dialog(window, cx))
        } else {
            None
        };
        if let Some(picker) = picker {
            div()
                .relative()
                .w_full()
                .h_full()
                .child(
                    div()
                        .absolute()
                        .inset(px(0.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(modal),
                )
                .child(
                    div()
                        .absolute()
                        .inset(px(0.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(rgb(0x0f172a).alpha(0.35))
                        .child(picker),
                )
                .into_any_element()
        } else {
            modal
        }
    }

    pub(crate) fn supplier_picker_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input("pur_sup_kw", "搜索供应商名称 / 电话 / 联系人", "", false, window, cx);
        let kw = self.text("pur_sup_kw", cx).trim().to_lowercase();
        let suppliers: Vec<SupplierRow> = self
            .data.suppliers
            .iter()
            .filter(|s| {
                kw.is_empty()
                    || s.name.to_lowercase().contains(&kw)
                    || s.phone.to_lowercase().contains(&kw)
                    || s.contact_person.to_lowercase().contains(&kw)
                    || s.category.to_lowercase().contains(&kw)
            })
            .cloned()
            .collect();
        let empty = suppliers.is_empty();
        let current = self.text("supplier", cx);
        let mut list = v_flex().w_full().gap(px(2.));
        for sup in suppliers {
            let selected = sup.name.trim() == current.trim();
            let picked = sup.name.clone();
            let mut info: Vec<String> = Vec::new();
            if !sup.category.trim().is_empty() {
                info.push(sup.category.clone());
            }
            if !sup.contact_person.trim().is_empty() {
                info.push(format!("联系人：{}", sup.contact_person));
            }
            if !sup.phone.trim().is_empty() {
                info.push(sup.phone.clone());
            }
            let sub_line = if info.is_empty() {
                "暂无联系方式".to_string()
            } else {
                info.join(" · ")
            };
            list = list.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(px(8.))
                    .bg(if selected { p.soft } else { p.surface })
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            this.set_text("supplier", &picked, window, cx);
                            this.partner.show_supplier_picker = false;
                            cx.notify();
                        }),
                    )
                    .child(
                        div().w(px(14.)).child(
                            Label::new(if selected { "✓" } else { "○" })
                                .text_size(px(12.))
                                .text_color(if selected { p.primary } else { p.muted }),
                        ),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(2.))
                            .child(
                                Label::new(sup.name.clone())
                                    .text_size(px(12.))
                                    .text_color(if selected { p.primary } else { p.text })
                                    .truncate(),
                            )
                            .child(
                                Label::new(sub_line)
                                    .text_size(px(10.))
                                    .text_color(p.muted)
                                    .truncate(),
                            ),
                    ),
            );
        }
        if empty {
            list = list.child(
                div().px(px(10.)).py(px(14.)).child(
                    Label::new("暂无匹配供应商，可直接在输入框填写新供应商名称")
                        .text_size(px(12.))
                        .text_color(p.muted),
                ),
            );
        }
        let header = h_flex()
            .w_full()
            .items_start()
            .child(
                v_flex()
                    .gap(px(4.))
                    .child(
                        Label::new("选择供应商")
                            .text_size(px(18.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("按名称、电话或联系人搜索，点击即可选用")
                            .text_size(px(12.))
                            .text_color(p.muted),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("supplier-picker-close")
                    .ghost()
                    .label("×")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.partner.show_supplier_picker = false;
                        cx.notify();
                    })),
            );
        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new(format!("共 {} 家供应商", self.data.suppliers.len()))
                    .text_size(px(12.))
                    .text_color(p.muted),
            )
            .child(div().flex_1())
            .child(
                Button::new("supplier-picker-done")
                    .ghost()
                    .label("关闭")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.partner.show_supplier_picker = false;
                        cx.notify();
                    })),
            );
        v_flex()
            .w_full()
            .max_w(px(520.))
            .max_h(px(600.))
            .rounded(px(18.))
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_lg()
            .p(px(22.))
            .gap(px(14.))
            .child(header)
            .child(div().w_full().child(self.input_el("pur_sup_kw")))
            .child(
                div()
                    .w_full()
                    .max_h(px(340.))
                    .overflow_scrollbar()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(p.border)
                    .p(px(4.))
                    .child(list),
            )
            .child(footer)
            .into_any_element()
    }

    pub(crate) fn purchase_part_picker_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input("pur_pick_kw", "搜索配件名称 / 编码", "", false, window, cx);
        let kw = self.text("pur_pick_kw", cx).trim().to_lowercase();
        let added: Vec<String> = self
            .purchase.purchase_lines
            .iter()
            .map(|x| x.part_id.clone())
            .collect();
        let parts: Vec<PartRow> = self
            .data.parts
            .iter()
            .filter(|x| {
                kw.is_empty()
                    || x.name.to_lowercase().contains(&kw)
                    || x.sku.to_lowercase().contains(&kw)
                    || x.category.to_lowercase().contains(&kw)
                    || x.compat.to_lowercase().contains(&kw)
            })
            .cloned()
            .collect();
        let empty = parts.is_empty();
        let mut list = v_flex().w_full().gap(px(2.));
        for part in parts {
            let already = added.iter().any(|id| id == &part.id);
            let display_cost = if part.cost_price > 0 {
                part.cost_price as f64 / 100.0
            } else {
                part.avg_cost as f64 / 10000.0
            };
            let part_click = part.clone();
            let sub_line = if part.compat.trim().is_empty() {
                format!("{} · {}", part.sku, part.category)
            } else {
                format!("{} · {}", part.sku, part.compat)
            };
            let (tag, tone) = if already {
                ("已添加", p.primary)
            } else {
                ("添加", p.success)
            };
            let mut row = h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .py(px(7.))
                .rounded(px(8.))
                .bg(if already { p.soft } else { p.surface })
                .child(
                    div().w(px(14.)).child(
                        Label::new(if already { "✓" } else { "＋" })
                            .text_size(px(12.))
                            .text_color(if already { p.primary } else { p.muted }),
                    ),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(2.))
                        .child(
                            Label::new(part.name.clone())
                                .text_size(px(12.))
                                .text_color(if already { p.muted } else { p.text })
                                .truncate(),
                        )
                        .child(
                            Label::new(sub_line)
                                .text_size(px(10.))
                                .text_color(p.muted)
                                .truncate(),
                        ),
                )
                .child(
                    Label::new(format!("¥{:.2}", display_cost))
                        .text_size(px(12.))
                        .text_color(p.muted),
                )
                .child(pill(&p, tag, tone));
            if !already {
                row = row.cursor_pointer().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.add_purchase_line(&part_click, window, cx);
                        cx.notify();
                    }),
                );
            }
            list = list.child(row);
        }
        if empty {
            list = list.child(
                div().px(px(10.)).py(px(14.)).child(
                    Label::new("暂无匹配配件，可先到「配件库存」新增配件档案")
                        .text_size(px(12.))
                        .text_color(p.muted),
                ),
            );
        }
        let header = h_flex()
            .w_full()
            .items_start()
            .child(
                v_flex()
                    .gap(px(4.))
                    .child(
                        Label::new("添加采购配件")
                            .text_size(px(18.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("搜索并点击配件加入采购明细，可连续添加多个")
                            .text_size(px(12.))
                            .text_color(p.muted),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("pur-picker-close")
                    .ghost()
                    .label("×")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.purchase.show_purchase_picker = false;
                        cx.notify();
                    })),
            );
        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new(format!("已添加 {} 项", self.purchase.purchase_lines.len()))
                    .text_size(px(12.))
                    .text_color(p.muted),
            )
            .child(div().flex_1())
            .child(
                Button::new("pur-picker-done")
                    .primary()
                    .label("完成")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.purchase.show_purchase_picker = false;
                        cx.notify();
                    })),
            );
        v_flex()
            .w_full()
            .max_w(px(560.))
            .max_h(px(600.))
            .rounded(px(18.))
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_lg()
            .p(px(22.))
            .gap(px(14.))
            .child(header)
            .child(div().w_full().child(self.input_el("pur_pick_kw")))
            .child(
                div()
                    .w_full()
                    .max_h(px(340.))
                    .overflow_scrollbar()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(p.border)
                    .p(px(4.))
                    .child(list),
            )
            .child(footer)
            .into_any_element()
    }
}
