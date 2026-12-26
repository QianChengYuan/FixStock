use crate::task::Task;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex, Sizable};

use crate::ui::*;
use crate::ui::App;

impl App {
    // -- inventory ----------------------------------------------------------

    pub(crate) fn inventory_view(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let head = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(page_title(&p, "配件库存", "多门店 · 实时库存与预警"))
            .child(div().flex_1())
            .child(
                Button::new("inv-new")
                    .primary()
                    .label("＋ 配件入库")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.inventory.part_form_id = None;
                        this.inventory.part_category = String::new();
                        this.inventory.part_brand = String::new();
                        this.inventory.part_cat_open = false;
                        this.inventory.part_brand_open = false;
                        this.inventory.show_model_picker = false;
                        for (k, _, d, _) in FIELDS {
                            if k.starts_with("part_") {
                                this.set_text(k, d, window, cx);
                            }
                        }
                        this.inventory.show_part = true;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("inv-moves")
                    .secondary()
                    .label("库存流水")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.inventory.show_moves = true;
                        let kw = this.text("move_kw", cx);
                        this.with_auth(|a| Task::ListMoves {
                            auth: a.clone(),
                            part_id: None,
                            keyword: kw,
                        });
                        cx.notify();
                    })),
            )
            .child(
                Button::new("inv-stocktake")
                    .secondary()
                    .label("库存盘点")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.inputs.retain(|k, _| !k.starts_with("stk_"));
                        if let Some(open) = this.data.stocktakes.iter().find(|s| s.status == "open").cloned() {
                            this.with_auth(|a| Task::StocktakeDetail {
                                auth: a.clone(),
                                stocktake_id: open.id.clone(),
                            });
                        } else {
                            this.with_auth(|a| Task::CreateStocktake { auth: a.clone() });
                        }
                        cx.notify();
                    })),
            )
            .child(
                Button::new("inv-adjust")
                    .secondary()
                    .label("调整/报废")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.inventory.adjust_part = 0;
                        this.set_text("stock_delta", "0", window, cx);
                        this.set_text("scrap_qty", "0", window, cx);
                        this.set_text("stock_reason", "", window, cx);
                        this.inventory.show_adjust = true;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("inv-out")
                    .secondary()
                    .label("出库登记")
                    .on_click(cx.listener(|this, _, _, cx| {
            this.toast.warning("出库请在维修工单中领料，或到销售开单登记");
                        cx.notify();
                    })),
            );

        let parts = self.data.parts.clone();
        let low_count = parts.iter().filter(|x| x.qty <= x.min_qty).count();
        let stock_cost: i64 = parts.iter().map(|x| x.qty * x.avg_cost).sum();
        let kpis = h_flex()
            .w_full()
            .gap(px(16.))
            .child(kpi_card(&p, "SKU 总数", &parts.len().to_string(), p.primary, &[]))
            .child(kpi_card(&p, "库存总成本", &format!("¥{:.2}", stock_cost as f64 / 10000.0), p.cyan, &[]))
            .child(kpi_card(&p, "低库存预警", &low_count.to_string(), p.warning, &[]))
            .child(kpi_card(&p, "零售出库单", &self.data.reports.sale_count.to_string(), p.success, &[]));

        let categories: Vec<String> = self
            .dictionary.dicts
            .product_categories
            .iter()
            .map(|(_, n)| n.clone())
            .collect();
        let mut cats: Vec<String> = vec!["全部".into()];
        cats.extend(categories.iter().cloned());
        let mut tabs_box = h_flex()
            .flex_1()
            .min_w(px(0.))
            .items_center()
            .gap(px(4.))
            .flex_wrap();
        for (idx, label) in cats.iter().enumerate() {
            let i = idx;
            let active = self.inventory.inventory_tab == idx;
            tabs_box = tabs_box.child(tonal_chip(&p, label, active, cx.listener(move |this, _, _, cx| {
                this.inventory.inventory_tab = i;
                cx.notify();
            })));
        }
        let cat_row = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(tabs_box)
            .child(div().w(px(220.)).flex_shrink_0().child(self.input_el("part_kw")));

        let keyword = self.text("part_kw", cx);
        let needle = keyword.trim().to_lowercase();
        let mut table = v_flex().gap(px(2.));
        table = table.child(table_header(
            &p,
            &["配件编码", "配件名称", "适用机型", "仓库", "成本价", "销售价", "库存", "在途", "状态/操作"],
            &[82., 0., 0., 44., 58., 58., 40., 38., 100.],
        ));
        let mut shown = 0usize;
        for part in parts
            .iter()
            .filter(|x| Self::part_in_category(x, &categories, self.inventory.inventory_tab))
            .filter(|x| {
                needle.is_empty()
                    || [
                        x.name.as_str(),
                        x.sku.as_str(),
                        x.barcode.as_str(),
                        x.compat.as_str(),
                        x.brand.as_str(),
                        x.specification.as_str(),
                        x.category.as_str(),
                    ]
                    .iter()
                    .any(|value| value.to_lowercase().contains(&needle))
            })
        {
            shown += 1;
            let id = part.id.clone();
            let sku = part.sku.clone();
            let barcode = part.barcode.clone();
            let name = part.name.clone();
            let cat = part.category.clone();
            let brand = part.brand.clone();
            let price = format!("{:.2}", part.sale_price as f64 / 100.0);
            let min = part.min_qty.to_string();
            let compat = part.compat.clone();
            let spec = part.specification.clone();
            let cost = format!("{:.2}", part.cost_price as f64 / 100.0);
            let expiry = part.expiry_date.to_string();
            let init = part.initial_stock.to_string();
            let remarks = part.remarks.clone();
            let low = part.qty <= part.min_qty;
            let cells = vec![
                text_cell(&p, part.sku.clone(), 82., p.primary),
                text_cell(&p, part.name.clone(), 0., p.text),
                text_cell(&p, part.compat.clone(), 0., p.muted),
                text_cell(&p, "主仓".into(), 44., p.muted),
                text_cell(&p, format!("{:.4}", part.avg_cost as f64 / 10000.0), 58., p.text),
                text_cell(&p, fmt_money(part.sale_price), 58., p.text),
                text_cell(&p, part.qty.to_string(), 40., if low { p.danger } else { p.text }),
                text_cell(&p, "—".into(), 38., p.muted),
                div()
                    .w(px(100.))
                    .flex_shrink_0()
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(4.))
                            .child(pill(&p, if low { "预警" } else { "正常" }, if low { p.warning } else { p.success }))
                            .child(
                                Button::new(format!("edit-part-{}", part.id))
                                    .ghost()
                                    .small()
                                    .label("编辑")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.inventory.part_form_id = Some(id.clone());
                                        this.inventory.part_category = if cat.is_empty() { "其他".into() } else { cat.clone() };
                                        this.inventory.part_brand = brand.clone();
                                        this.inventory.part_cat_open = false;
                                        this.inventory.part_brand_open = false;
                                        this.inventory.show_model_picker = false;
                                        this.set_text("part_sku", &sku, window, cx);
                                        this.set_text("part_barcode", &barcode, window, cx);
                                        this.set_text("part_name", &name, window, cx);
                                        this.set_text("part_price", &price, window, cx);
                                        this.set_text("part_min", &min, window, cx);
                                        this.set_text("part_compat", &compat.replace(" / ", ", "), window, cx);
                                        this.set_text("part_spec", &spec, window, cx);
                                        this.set_text("part_cost", &cost, window, cx);
                                        this.set_text("part_expiry", &expiry, window, cx);
                                        this.set_text("part_init", &init, window, cx);
                                        this.set_text("part_remarks", &remarks, window, cx);
                                        this.inventory.show_part = true;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .into_any_element(),
            ];
            table = table.child(table_row(&p, cells, false));
        }
        if shown == 0 {
            table = table.child(placeholder(&p, "暂无符合条件的配件"));
        }

        // side panels
        let mut warn = v_flex().gap(px(6.));
        let low: Vec<_> = parts.iter().filter(|x| x.qty <= x.min_qty).take(5).collect();
        for part in &low {
            let restock_id = part.id.clone();
            warn = warn.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .cursor_pointer()
                    .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(move |this, _, window, cx| {
                        let Some(part) = this.data.parts.iter().find(|x| x.id == restock_id).cloned() else {
                            return;
                        };
                        this.open_purchase_dialog(window, cx);
                        this.add_purchase_line(&part, window, cx);
                        cx.notify();
                    }))
                    .child(div().flex_shrink_0().w(px(6.)).h(px(6.)).rounded_full().bg(p.warning))
                    .child(
                        Label::new(part.name.clone())
                            .text_size(px(TEXT_AUX))
                            .text_color(p.text)
                            .flex_1()
                            .min_w(px(0.))
                            .truncate(),
                    )
                    .child(
                        Label::new(format!("{} / {}", part.qty, part.min_qty))
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.warning),
                    )
                    .child(
                        Label::new("补货 →")
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.primary),
                    ),
            );
        }
        if low.is_empty() {
            warn = warn.child(Label::new("库存水位正常").text_size(px(TEXT_AUX)).text_color(p.success));
        }
        warn = warn.child(
            Button::new("go-purchase")
                .secondary()
                .label("前往补货")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.page = Page::Purchase;
                    cx.notify();
                })),
        );

        let mut activity = v_flex().gap(px(6.));
        for sale in self.data.sales.iter().take(3) {
            activity = activity.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_shrink_0().w(px(6.)).h(px(6.)).rounded_full().bg(p.success))
                    .child(
                        Label::new(format!("销售单 {}  {}", sale.order_no, fmt_money(sale.total)))
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.text)
                            .flex_1()
                            .min_w(px(0.))
                            .truncate(),
                    ),
            );
        }
        for repair in self.data.repairs.iter().take(2) {
            activity = activity.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_shrink_0().w(px(6.)).h(px(6.)).rounded_full().bg(p.primary))
                    .child(
                        Label::new(format!("工单 {}  {}", repair.order_no, repair.status.label()))
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.text)
                            .flex_1()
                            .min_w(px(0.))
                            .truncate(),
                    ),
            );
        }
        if self.data.sales.is_empty() && self.data.repairs.is_empty() {
            activity = activity.child(Label::new("暂无近期业务记录").text_size(px(TEXT_AUX)).text_color(p.muted));
        }

        let colors = p.chart_series();
        let mut share_items: Vec<(String, f32, Hsla)> = Vec::new();
        let mut other_qty: f32 = 0.0;
        for (i, name) in categories.iter().enumerate() {
            let v: f32 = parts
                .iter()
                .filter(|x| x.category.trim() == name.trim())
                .map(|x| x.qty.max(0) as f32)
                .sum();
            share_items.push((name.clone(), v, colors[i % colors.len()]));
        }
        for part in &parts {
            if !categories
                .iter()
                .any(|n| n.trim() == part.category.trim())
            {
                other_qty += part.qty.max(0) as f32;
            }
        }
        if other_qty > 0.0 || categories.is_empty() {
            if let Some(item) = share_items.iter_mut().find(|(n, _, _)| n == "其他") {
                item.1 += other_qty;
            } else {
                let color = colors[share_items.len() % colors.len()];
                share_items.push(("其他".into(), other_qty, color));
            }
        }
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
                                "配件列表",
                                v_flex()
                                    .w_full()
                                    .gap(px(8.))
                                    .child(cat_row)
                                    .child(table_scroll_min(table, 690.)),
                            )),
                    )
                    .child(
                        v_flex()
                            .w(px(340.))
                            .flex_shrink_0()
                            .gap(px(16.))
                            .child(panel(&p, "库存预警", warn))
                            .child(panel(&p, "近期业务动态", activity))
                            .child(panel(&p, "品类库存占比", share)),
                    ),
            )
    }
}
