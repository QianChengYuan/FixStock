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
    pub(crate) fn quote_part_picker_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input("quote_part_kw", "搜索配件名称 / 编码 / 机型", "", false, window, cx);
        let kw = self.text("quote_part_kw", cx).trim().to_lowercase();
        let existing_names: Vec<String> = (0..self.repair.quote_rows.len())
            .map(|i| self.text(&format!("quote_name_{i}"), cx).trim().to_string())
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
                    || x.brand.to_lowercase().contains(&kw)
            })
            .cloned()
            .collect();
        let empty = parts.is_empty();
        let mut list = v_flex().w_full().gap(px(2.));
        for part in parts {
            let existing_idx = existing_names.iter().position(|n| n == &part.name);
            let already = existing_idx.is_some();
            let part_name = part.name.clone();
            let part_id = part.id.clone();
            let sale_price = format!("{:.2}", part.sale_price as f64 / 100.0);
            let mut sub_line = format!("{} · 库存 {}", part.sku, part.qty);
            if !part.compat.trim().is_empty() {
                sub_line.push_str(&format!(" · {}", part.compat));
            }
            let (tag, tone) = if already {
                ("已有 +1", p.primary)
            } else {
                ("添加", p.success)
            };
            let row = h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .py(px(7.))
                .rounded(px(8.))
                .bg(if already { p.soft } else { p.surface })
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        if let Some(i) = existing_idx {
                            if let Some(row) = this.repair.quote_rows.get_mut(i) {
                                row.qty += 1;
                                if row.part_id.is_none() {
                                    row.part_id = Some(part_id.clone());
                                }
                            }
                        } else {
                            let i = this.repair.quote_rows.len();
                            this.repair.quote_rows.push(QuoteRow {
                                qty: 1,
                                part_id: Some(part_id.clone()),
                                is_labor: false,
                            });
                            let name_key = format!("quote_name_{i}");
                            let price_key = format!("quote_price_{i}");
                            this.ensure_input(&name_key, "项目 / 工时", "", false, window, cx);
                            this.ensure_input(&price_key, "0.00", "0", false, window, cx);
                            this.set_text(&name_key, &part_name, window, cx);
                            this.set_text(&price_key, &sale_price, window, cx);
                        }
                        cx.notify();
                    }),
                )
                .child(
                    div().w(px(14.)).child(
                        Label::new(if already { "✓" } else { "＋" })
                            .text_size(px(TEXT_AUX))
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
                                .text_size(px(TEXT_AUX))
                                .text_color(if already { p.muted } else { p.text })
                                .truncate(),
                        )
                        .child(
                            Label::new(sub_line)
                                .text_size(px(TEXT_MICRO))
                                .text_color(p.muted)
                                .truncate(),
                        ),
                )
                .child(
                    Label::new(fmt_money(part.sale_price))
                        .text_size(px(TEXT_AUX))
                        .text_color(p.text),
                )
                .child(pill(&p, tag, tone));
            list = list.child(row);
        }
        if empty {
            list = list.child(
                div().px(px(10.)).py(px(14.)).child(
                    Label::new("暂无匹配配件，可先到「配件库存」新增配件档案")
                        .text_size(px(TEXT_AUX))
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
                        Label::new("选择报价配件")
                            .text_size(px(TEXT_MODAL_TITLE))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("搜索并点击配件加入报价；已有项目再次点击数量 +1")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("quote-picker-close")
                    .ghost()
                    .label("×")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.show_quote_part_picker = false;
                        cx.notify();
                    })),
            );
        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new(format!("当前报价 {} 行", self.repair.quote_rows.len()))
                    .text_size(px(TEXT_AUX))
                    .text_color(p.muted),
            )
            .child(div().flex_1())
            .child(
                Button::new("quote-picker-done")
                    .primary()
                    .label("返回报价")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.show_quote_part_picker = false;
                        cx.notify();
                    })),
            );
        dialog_card(&p, 560., 600.)
            .child(header)
            .child(div().w_full().child(self.input_el("quote_part_kw")))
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

    pub(crate) fn quote_project_picker_dialog(
        &mut self,
        _window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        let projects: Vec<(String, String, Cents)> = self.dictionary.dicts.repair_projects.clone();
        let existing_names: Vec<String> = (0..self.repair.quote_rows.len())
            .map(|i| self.text(&format!("quote_name_{i}"), cx).trim().to_string())
            .collect();
        let empty = projects.is_empty();
        let mut list = v_flex().w_full().gap(px(2.));
        for (_, project_name, labor_cost) in projects {
            let existing_idx = existing_names.iter().position(|n| n == &project_name);
            let already = existing_idx.is_some();
            let name_for_add = project_name.clone();
            let price_for_add = format!("{:.2}", labor_cost as f64 / 100.0);
            let (tag, tone) = if already {
                ("已有 +1", p.primary)
            } else {
                ("添加", p.success)
            };
            let row = h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .py(px(8.))
                .rounded(px(8.))
                .bg(if already { p.soft } else { p.surface })
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        if let Some(i) = existing_idx {
                            if let Some(row) = this.repair.quote_rows.get_mut(i) {
                                row.qty += 1;
                                row.is_labor = true;
                            }
                        } else {
                            let i = this.repair.quote_rows.len();
                            this.repair.quote_rows.push(QuoteRow {
                                qty: 1,
                                part_id: None,
                                is_labor: true,
                            });
                            let name_key = format!("quote_name_{i}");
                            let price_key = format!("quote_price_{i}");
                            this.ensure_input(&name_key, "项目 / 工时", "", false, window, cx);
                            this.ensure_input(&price_key, "0.00", "0", false, window, cx);
                            this.set_text(&name_key, &name_for_add, window, cx);
                            this.set_text(&price_key, &price_for_add, window, cx);
                        }
                        cx.notify();
                    }),
                )
                .child(
                    div().w(px(14.)).child(
                        Label::new(if already { "✓" } else { "＋" })
                            .text_size(px(TEXT_AUX))
                            .text_color(if already { p.primary } else { p.muted }),
                    ),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(2.))
                        .child(
                            Label::new(project_name.clone())
                                .text_size(px(TEXT_AUX))
                                .text_color(if already { p.muted } else { p.text })
                                .truncate(),
                        )
                        .child(
                            Label::new("按字典标准工时费带入")
                                .text_size(px(TEXT_MICRO))
                                .text_color(p.muted),
                        ),
                )
                .child(
                    Label::new(fmt_money(labor_cost))
                        .text_size(px(TEXT_AUX))
                        .text_color(p.text),
                )
                .child(pill(&p, tag, tone));
            list = list.child(row);
        }
        if empty {
            list = list.child(
                div().px(px(10.)).py(px(14.)).child(
                    Label::new("暂无维修项目，可先到「字典管理 → 维修项目」维护")
                        .text_size(px(TEXT_AUX))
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
                        Label::new("选择维修项目")
                            .text_size(px(TEXT_MODAL_TITLE))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("点击维修项目加入报价并带入标准工时费；已有项目再次点击数量 +1")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("quote-project-picker-close")
                    .ghost()
                    .label("×")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.show_quote_project_picker = false;
                        cx.notify();
                    })),
            );
        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new(format!("当前报价 {} 行", self.repair.quote_rows.len()))
                    .text_size(px(TEXT_AUX))
                    .text_color(p.muted),
            )
            .child(div().flex_1())
            .child(
                Button::new("quote-project-picker-done")
                    .primary()
                    .label("返回报价")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.show_quote_project_picker = false;
                        cx.notify();
                    })),
            );
        dialog_card(&p, 560., 600.)
            .child(header)
            .child(
                div()
                    .w_full()
                    .max_h(px(360.))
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

    pub(crate) fn quote_labor_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        for (key, ph, default) in [
            ("quote_labor_name", "工时项目名称", "工时费"),
            ("quote_labor_hours", "工时数", "1"),
            ("quote_labor_rate", "工时单价（元）", ""),
        ] {
            self.ensure_input(key, ph, default, false, window, cx);
        }
        let hours: i64 = self
            .text("quote_labor_hours", cx)
            .trim()
            .parse::<i64>()
            .unwrap_or(0);
        let rate = parse_money_cents(&self.text("quote_labor_rate", cx)).unwrap_or(0).max(0);
        let preview = hours.max(0) * rate;
        let body = v_flex()
            .w_full()
            .gap(px(10.))
            .child(Label::new("工时项目名称").text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(div().w_full().child(self.input_el("quote_labor_name")))
            .child(
                h_flex()
                    .w_full()
                    .gap(px(12.))
                    .items_start()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(6.))
                            .child(Label::new("工时数").text_size(px(TEXT_AUX)).text_color(p.muted))
                            .child(self.input_el("quote_labor_hours")),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(6.))
                            .child(
                                Label::new("工时单价（元）")
                                    .text_size(px(TEXT_AUX))
                                    .text_color(p.muted),
                            )
                            .child(self.input_el("quote_labor_rate")),
                    ),
            )
            .child(
                Label::new(format!("工时合计 {}", fmt_money(preview)))
                    .text_size(px(TEXT_BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.primary),
            )
            .child(
                Label::new("工时数将作为数量、工时单价作为单价计入报价")
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.muted),
            );
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("quote-labor-cancel")
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.show_quote_labor = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("quote-labor-save")
                    .primary()
                    .label("添加工时")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let name = this.text("quote_labor_name", cx).trim().to_string();
                        if name.is_empty() {
                            this.toast.error("工时项目名称必填");
                            cx.notify();
                            return;
                        }
                        let hours_text = this.text("quote_labor_hours", cx).trim().to_string();
                        let hours = match hours_text.parse::<i64>() {
                            Ok(h) if h > 0 => h,
                            _ => {
                                this.toast.error("工时数必须为大于 0 的整数");
                                cx.notify();
                                return;
                            }
                        };
                        let rate_text = this.text("quote_labor_rate", cx);
                        let Some(rate) = parse_money_cents(&rate_text) else {
                            this.toast.error("工时单价格式不正确");
                            cx.notify();
                            return;
                        };
                        if rate < 0 {
                            this.toast.error("工时单价不能为负");
                            cx.notify();
                            return;
                        }
                        let i = this.repair.quote_rows.len();
                        this.repair.quote_rows.push(QuoteRow {
                            qty: hours,
                            part_id: None,
                            is_labor: true,
                        });
                        let name_key = format!("quote_name_{i}");
                        let price_key = format!("quote_price_{i}");
                        this.ensure_input(&name_key, "项目 / 工时", "", false, window, cx);
                        this.ensure_input(&price_key, "0.00", "0", false, window, cx);
                        this.set_text(&name_key, &name, window, cx);
                        this.set_text(
                            &price_key,
                            &format!("{:.2}", rate as f64 / 100.0),
                            window,
                            cx,
                        );
                        this.repair.show_quote_labor = false;
                        cx.notify();
                    })),
            );
        let header = h_flex()
            .w_full()
            .items_start()
            .child(
                v_flex()
                    .gap(px(4.))
                    .child(
                        Label::new("添加工时")
                            .text_size(px(20.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("登记维修工时与费用")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("quote-labor-close")
                    .ghost()
                    .label("×")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.show_quote_labor = false;
                        cx.notify();
                    })),
            );
        let mut frame = dialog_card(&p, 520., 720.)
            .child(header);
        if self.toast.message.is_some() {
            frame = frame.child(self.toast_banner(&p, cx));
        }
        frame
            .child(body)
            .child(div().h(px(1.)).w_full().bg(p.border))
            .child(footer)
            .into_any_element()
    }

    pub(crate) fn quote_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        for i in 0..self.repair.quote_rows.len() {
            let k1 = format!("quote_name_{i}");
            let k2 = format!("quote_price_{i}");
            let k3 = format!("quote_disc_{i}");
            self.ensure_input(&k1, "项目 / 工时", "", false, window, cx);
            self.ensure_input(&k2, "0.00", "0", false, window, cx);
            self.ensure_input(&k3, "0.00", "0", false, window, cx);
        }
        let mut body = v_flex().w_full().gap(px(8.));
        body = body.child(table_header(
            &p,
            &["项目", "数量", "单价（元）", "优惠（元）", ""],
            &[0., 88., 104., 94., 32.],
        ));
        for i in 0..self.repair.quote_rows.len() {
            let k1 = format!("quote_name_{i}");
            let k2 = format!("quote_price_{i}");
            let k3 = format!("quote_disc_{i}");
            let qty = self.repair.quote_rows[i].qty;
            let iq = i;
            body = body.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .py(px(6.))
                    .child(div().flex_1().min_w(px(0.)).child(self.input_el(&k1)))
                    .child(
                        h_flex()
                            .w(px(88.))
                            .flex_shrink_0()
                            .items_center()
                            .justify_between()
                            .child(
                                Button::new(format!("quote-minus-{i}"))
                                    .ghost()
                                    .small()
                                    .label("−")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(row) = this.repair.quote_rows.get_mut(iq) {
                                            row.qty = (row.qty - 1).max(1);
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(Label::new(qty.to_string()).text_size(px(TEXT_AUX)).text_color(p.text))
                            .child(
                                Button::new(format!("quote-plus-{i}"))
                                    .ghost()
                                    .small()
                                    .label("＋")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(row) = this.repair.quote_rows.get_mut(iq) {
                                            row.qty += 1;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(div().w(px(104.)).flex_shrink_0().child(self.input_el(&k2)))
                    .child(div().w(px(94.)).flex_shrink_0().child(self.input_el(&k3)))
                    .child(
                        div().w(px(32.)).flex_shrink_0().child(
                            Button::new(format!("quote-del-{i}"))
                                .ghost()
                                .small()
                                .label("×")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if iq >= this.repair.quote_rows.len() {
                                        return;
                                    }
                                    let mut values: Vec<(
                                        String,
                                        i64,
                                        String,
                                        String,
                                        Option<String>,
                                        bool,
                                    )> = Vec::new();
                                    for j in 0..this.repair.quote_rows.len() {
                                        values.push((
                                            this.text(&format!("quote_name_{j}"), cx),
                                            this.repair.quote_rows[j].qty,
                                            this.text(&format!("quote_price_{j}"), cx),
                                            this.text(&format!("quote_disc_{j}"), cx),
                                            this.repair.quote_rows[j].part_id.clone(),
                                            this.repair.quote_rows[j].is_labor,
                                        ));
                                    }
                                    values.remove(iq);
                                    if values.is_empty() {
                                        values.push((String::new(), 1, String::new(), String::new(), None, false));
                                    }
                                    this.repair.quote_rows = values
                                        .iter()
                                        .map(|v| QuoteRow {
                                            qty: v.1,
                                            part_id: v.4.clone(),
                                            is_labor: v.5,
                                        })
                                        .collect();
                                    this.inputs.retain(|k, _| !k.starts_with("quote_"));
                                    for (j, (name, _, price, discount, _, _)) in values.iter().enumerate() {
                                        let nk = format!("quote_name_{j}");
                                        let pk = format!("quote_price_{j}");
                                        let dk = format!("quote_disc_{j}");
                                        this.ensure_input(&nk, "项目 / 工时", "", false, window, cx);
                                        this.ensure_input(&pk, "0.00", "0", false, window, cx);
                                        this.ensure_input(&dk, "0.00", "0", false, window, cx);
                                        this.set_text(&nk, name, window, cx);
                                        this.set_text(&pk, price, window, cx);
                                        this.set_text(&dk, discount, window, cx);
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
                .items_center()
                .gap(px(8.))
                .child(
                    Button::new("add-quote")
                        .secondary()
                        .small()
                        .label("＋ 新增空白行")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.repair.quote_rows.push(QuoteRow {
                                qty: 1,
                                part_id: None,
                                is_labor: false,
                            });
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("quote-pick-part")
                        .secondary()
                        .small()
                        .label("＋ 从配件库选择")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.ensure_input(
                                "quote_part_kw",
                                "搜索配件名称 / 编码 / 机型",
                                "",
                                false,
                                window,
                                cx,
                            );
                            this.set_text("quote_part_kw", "", window, cx);
                            if let Some(state) = this.inputs.get("quote_part_kw").cloned() {
                                let sub = cx.subscribe(
                                    &state,
                                    |_this: &mut App, _, event: &InputEvent, cx| {
                                        if matches!(event, InputEvent::Change) {
                                            cx.notify();
                                        }
                                    },
                                );
                                this.repair.quote_pick_sub = Some(sub);
                            }
                            this.repair.show_quote_part_picker = true;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("quote-pick-project")
                        .secondary()
                        .small()
                        .label("＋ 维修项目")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.repair.show_quote_project_picker = true;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("quote-open-labor")
                        .secondary()
                        .small()
                        .label("＋ 工时")
                        .on_click(cx.listener(|this, _, window, cx| {
                            for (key, ph, default) in [
                                ("quote_labor_name", "工时项目名称", "工时费"),
                                ("quote_labor_hours", "工时数", "1"),
                                ("quote_labor_rate", "工时单价（元）", ""),
                            ] {
                                this.ensure_input(key, ph, default, false, window, cx);
                                this.set_text(key, default, window, cx);
                            }
                            this.repair.show_quote_labor = true;
                            cx.notify();
                        })),
                )
                .child(div().flex_1())
                .child(
                    Label::new(format!(
                        "配件 {} 项 · 维修项目 {} 项",
                        self.data.parts.len(),
                        self.dictionary.dicts.repair_projects.len()
                    ))
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.muted),
                ),
        );
        body = body.child(
            Label::new("「维修项目」「工时」及名称包含「工时」的项目按工时归类；未填写的空行会被忽略")
                .text_size(px(TEXT_MICRO))
                .text_color(p.muted),
        );
        let id = self.repair.selected_repair.clone();
        let warranty_free = self
            .repair
            .detail
            .as_ref()
            .filter(|d| id.as_ref().map_or(false, |rid| &d.id == rid))
            .map(|d| d.warranty_free)
            .unwrap_or(false);
        let parent_order_no = self
            .repair
            .detail
            .as_ref()
            .filter(|d| id.as_ref().map_or(false, |rid| &d.id == rid))
            .and_then(|d| d.parent_order_no.clone());
        if warranty_free {
            let linked = parent_order_no
                .as_ref()
                .map(|no| format!(" · 原工单 {no}"))
                .unwrap_or_default();
            body = body.child(
                div()
                    .w_full()
                    .rounded(px(8.))
                    .px(px(10.))
                    .py(px(8.))
                    .bg(p.success.opacity(0.1))
                    .child(
                        Label::new(format!("质保期内返修{linked} · 本单自动 0 元免单"))
                            .text_size(px(TEXT_AUX))
                            .text_color(p.success),
                    ),
            );
        } else {
            body = body.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Label::new("整单优惠（元）")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.text),
                    )
                    .child(
                        div()
                            .w(px(120.))
                            .child(self.input_el("quote_order_discount")),
                    )
                    .child(
                        Label::new("逐项优惠填在明细行；整单优惠不能超过折后小计")
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.muted),
                    ),
            );
        }
        let mut subtotal: Cents = 0;
        let mut gross_total: Cents = 0;
        for i in 0..self.repair.quote_rows.len() {
            let Some(price) = parse_money_cents(&self.text(&format!("quote_price_{i}"), cx)) else {
                continue;
            };
            if price < 0 {
                continue;
            }
            let gross = price.saturating_mul(self.repair.quote_rows[i].qty);
            gross_total += gross;
            let discount = parse_money_cents(&self.text(&format!("quote_disc_{i}"), cx))
                .unwrap_or(0)
                .clamp(0, gross);
            subtotal += gross - discount;
        }
        let requested_order_discount =
            parse_money_cents(&self.text("quote_order_discount", cx)).unwrap_or(0).max(0);
        let order_discount = if warranty_free {
            subtotal
        } else {
            requested_order_discount.min(subtotal)
        };
        let total = (subtotal - order_discount).max(0);
        let total_discount = (gross_total - total).max(0);
        let total_label = if warranty_free {
            "质保免单 · 应收 ¥0.00".to_string()
        } else if total_discount > 0 {
            format!(
                "已优惠 {} · 应收 {}",
                fmt_money(total_discount),
                fmt_money(total)
            )
        } else {
            format!("报价合计 {}", fmt_money(total))
        };
        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new(total_label)
                    .text_size(px(TEXT_BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.primary),
            )
            .child(div().flex_1())
            .child(
                Button::new("quote-cancel")
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.show_quote = false;
                        this.repair.show_quote_part_picker = false;
                        this.repair.show_quote_project_picker = false;
                        this.repair.show_quote_labor = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("quote-save")
                    .primary()
                    .label("保存报价")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let mut items: Vec<QuoteItem> = Vec::new();
                        let mut line_discounts: Vec<Cents> = Vec::new();
                        let mut error: Option<String> = None;
                        for (i, r) in this.repair.quote_rows.iter().enumerate() {
                            let name = this.text(&format!("quote_name_{i}"), cx).trim().to_string();
                            let price_text = this.text(&format!("quote_price_{i}"), cx);
                            if name.is_empty() && price_text.trim().is_empty() {
                                continue;
                            }
                            if name.is_empty() {
                                error = Some(format!("第 {} 行报价项目名称必填", i + 1));
                                break;
                            }
                            let Some(unit_price) = parse_money_cents(&price_text) else {
                                error = Some(format!("第 {} 行报价单价格式不正确", i + 1));
                                break;
                            };
                            if unit_price < 0 {
                                error = Some(format!("第 {} 行报价单价不能为负", i + 1));
                                break;
                            }
                            let discount_text = this.text(&format!("quote_disc_{i}"), cx);
                            let discount_value = if discount_text.trim().is_empty() {
                                Some(0)
                            } else {
                                parse_money_cents(&discount_text)
                            };
                            let Some(line_discount) = discount_value else {
                                error = Some(format!("第 {} 行优惠金额格式不正确", i + 1));
                                break;
                            };
                            if line_discount < 0 {
                                error = Some(format!("第 {} 行优惠金额不能为负", i + 1));
                                break;
                            }
                            if line_discount > unit_price.saturating_mul(r.qty) {
                                error = Some(format!("第 {} 行优惠金额不能超过该项小计", i + 1));
                                break;
                            }
                            let labor = r.is_labor || name.contains("工时");
                            items.push(QuoteItem {
                                part_id: if labor { None } else { r.part_id.clone() },
                                is_labor: labor,
                                name,
                                qty: r.qty,
                                unit_price,
                            });
                            line_discounts.push(line_discount);
                        }
                        if error.is_none() && items.is_empty() {
                            error = Some("请至少填写一条报价明细".into());
                        }
                        if let Some(msg) = error {
                            this.toast.error(msg);
                            cx.notify();
                            return;
                        }
                        let order_discount_value = if warranty_free {
                            0
                        } else {
                            let text = this.text("quote_order_discount", cx);
                            let parsed = if text.trim().is_empty() {
                                Some(0)
                            } else {
                                parse_money_cents(&text)
                            };
                            let Some(value) = parsed else {
                                this.toast.error("整单优惠金额格式不正确，请输入如 10 或 10.50");
                                cx.notify();
                                return;
                            };
                            if value < 0 {
                                this.toast.error("整单优惠不能为负");
                                cx.notify();
                                return;
                            }
                            let after_lines: Cents = items
                                .iter()
                                .zip(line_discounts.iter())
                                .map(|(item, d)| item.qty.saturating_mul(item.unit_price) - *d)
                                .sum();
                            if value > after_lines {
                                this.toast.error("整单优惠不能超过折后小计");
                                cx.notify();
                                return;
                            }
                            value
                        };
                        if let (Some(auth), Some(id)) = (this.session.auth.clone(), id.clone()) {
                            this.send(Task::SetQuote {
                                auth,
                                id,
                                items,
                                line_discounts,
                                order_discount: order_discount_value,
                            });
                            this.repair.show_quote = false;
                            this.repair.show_quote_part_picker = false;
                            this.repair.show_quote_project_picker = false;
                            this.repair.show_quote_labor = false;
                            this.reload_selected_detail(window, cx);
                            this.sync_repair_fee(window, cx);
                        }
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, "工单报价", "登记维修项目与费用", body, footer)
            .into_any_element()
    }
}
