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
    // -- sale ---------------------------------------------------------------

    pub(crate) fn sale_view(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let avail_h = window.viewport_size().height - px(64.) - px(30.) - px(48.);

        // 搜索、优惠减免、实收金额输入变化时实时刷新列表与金额
        if self.sale.sale_subs.is_empty() {
            for key in ["sale_kw", "discount", "sale_paid", "sale_mix"] {
                if let Some(state) = self.inputs.get(key).cloned() {
                    let sub = cx.subscribe(&state, |_this: &mut App, _, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            cx.notify();
                        }
                    });
                    self.sale.sale_subs.push(sub);
                }
            }
        }

        let head = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(page_title(&p, "销售开单", "选配件 · 核库存 · 收款开单"))
            .child(div().flex_1())
            .child(
                Button::new("open-shift")
                    .secondary()
                    .label(if self.shift.current.is_some() { "交接班 / 日结" } else { "开班" })
                    .on_click(cx.listener(|this: &mut App, _, window, cx| {
                        this.shift.show = true;
                        this.shift.closed = None;
                        this.ensure_input("shift_open_cash", "0.00", "0.00", false, window, cx);
                        this.ensure_input("shift_counted", "0.00", "0.00", false, window, cx);
                        this.ensure_input("shift_note", "交接备注（至少 2 个字）", "", false, window, cx);
                        this.set_text("shift_open_cash", "0.00", window, cx);
                        this.set_text("shift_counted", "0.00", window, cx);
                        this.set_text("shift_note", "", window, cx);
                        this.send(Task::ShiftCurrent);
                        this.send(Task::ShiftList);
                        cx.notify();
                    })),
            )
            .child(
                Label::new(format!("累计零售单 {} 笔", self.data.reports.sale_count))
                    .text_size(px(TEXT_AUX))
                    .text_color(p.muted),
            );

        let categories: Vec<String> = self
            .dictionary.dicts
            .product_categories
            .iter()
            .map(|(_, n)| n.clone())
            .collect();
        let mut cats: Vec<String> = vec!["全部".into()];
        cats.extend(categories.iter().cloned());
        let mut cat_row = h_flex().items_center().gap(px(4.)).flex_wrap();
        for (idx, label) in cats.into_iter().enumerate() {
            let i = idx;
            let active = self.sale.sale_category == idx;
            cat_row = cat_row.child(tonal_chip(&p, &label, active, cx.listener(move |this, _, _, cx| {
                this.sale.sale_category = i;
                cx.notify();
            })));
        }

        let keyword = self.text("sale_kw", cx).trim().to_lowercase();
        let matched: Vec<PartRow> = self
            .data.parts
            .iter()
            .filter(|x| Self::part_in_category(x, &categories, self.sale.sale_category))
            .filter(|x| {
                keyword.is_empty()
                    || x.name.to_lowercase().contains(&keyword)
                    || x.sku.to_lowercase().contains(&keyword)
                    || x.barcode.to_lowercase().contains(&keyword)
                    || x.compat.to_lowercase().contains(&keyword)
            })
            .cloned()
            .collect();
        let match_count = matched.len();
        let filtered: Vec<PartRow> = matched.into_iter().take(40).collect();
        let mut part_list = v_flex().w_full().gap(px(6.));
        for part in &filtered {
            let pid = part.id.clone();
            let pname = part.name.clone();
            let price = format!("{:.2}", part.sale_price as f64 / 100.0);
            let stock = part.qty;
            let sold_out = stock <= 0;
            let low_stock = stock > 0 && stock <= part.min_qty;
            let in_cart = self
                .sale.sale_cart
                .iter()
                .find(|x| x.part_id == part.id)
                .map(|x| x.qty)
                .unwrap_or(0);
            let stock_text = if sold_out {
                "无库存".to_string()
            } else if low_stock {
                format!("库存 {} · 偏低", stock)
            } else {
                format!("库存 {}", stock)
            };
            let stock_color = if sold_out {
                p.danger
            } else if low_stock {
                p.warning
            } else {
                p.muted
            };
            let sub_line = if part.compat.trim().is_empty() {
                part.sku.clone()
            } else {
                format!("{} · {}", part.sku, part.compat)
            };
            let add_label = if sold_out {
                "已售罄".to_string()
            } else if in_cart > 0 {
                format!("已选 ×{}", in_cart)
            } else {
                "＋ 加入".to_string()
            };
            let mut card = h_flex()
                .w_full()
                .min_w(px(0.))
                .items_center()
                .gap(px(8.))
                .rounded(px(10.))
                .bg(if in_cart > 0 { p.soft } else { p.bg })
                .border_1()
                .border_color(if in_cart > 0 { p.primary } else { p.border })
                .px(px(10.))
                .py(px(8.))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(2.))
                        .child(
                            Label::new(part.name.clone())
                                .text_size(px(TEXT_AUX))
                                .text_color(if sold_out { p.muted } else { p.text })
                                .w_full()
                                .truncate(),
                        )
                        .child(
                            Label::new(sub_line)
                                .text_size(px(TEXT_MICRO))
                                .text_color(p.muted)
                                .w_full()
                                .truncate(),
                        ),
                )
                .child(
                    v_flex()
                        .flex_shrink_0()
                        .items_end()
                        .gap(px(2.))
                        .child(
                            Label::new(fmt_money(part.sale_price))
                                .text_size(px(TEXT_AUX))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if sold_out { p.muted } else { p.primary }),
                        )
                        .child(
                            Label::new(stock_text)
                                .text_size(px(TEXT_MICRO))
                                .text_color(stock_color),
                        ),
                )
                .child(
                    Label::new(add_label)
                        .text_size(px(TEXT_MICRO))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if sold_out {
                            p.muted
                        } else if in_cart > 0 {
                            p.primary
                        } else {
                            p.success
                        }),
                );
            if !sold_out {
                card = card.cursor_pointer().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        let stock = this
                            .data.parts
                            .iter()
                            .find(|x| x.id == pid)
                            .map(|x| x.qty)
                            .unwrap_or(0);
                        if stock <= 0 {
                            this.toast.error(format!("「{}」库存不足，无法加入清单", pname));
                        } else if let Some(item) = this.sale.sale_cart.iter_mut().find(|x| x.part_id == pid) {
                            if item.qty >= stock {
                                this.toast.error(format!("「{}」库存仅剩 {} 件", pname, stock));
                            } else {
                                item.qty += 1;
                            }
                        } else {
                            let price_key = format!("sale_price_{}", pid);
                            let is_new = !this.inputs.contains_key(&price_key);
                            this.ensure_input(&price_key, "0.00", &price, false, window, cx);
                            this.set_text(&price_key, &price, window, cx);
                            if is_new {
                                if let Some(state) = this.inputs.get(&price_key).cloned() {
                                    let sub = cx.subscribe(
                                        &state,
                                        |_this: &mut App, _, event: &InputEvent, cx| {
                                            if matches!(event, InputEvent::Change) {
                                                cx.notify();
                                            }
                                        },
                                    );
                                    this.sale.sale_subs.push(sub);
                                }
                            }
                            this.sale.sale_cart.push(CartItem {
                                part_id: pid.clone(),
                                qty: 1,
                            });
                        }
                        cx.notify();
                    }),
                );
            }
            part_list = part_list.child(card);
        }
        if match_count > filtered.len() {
            part_list = part_list.child(
                div().w_full().py(px(4.)).child(
                    Label::new(format!(
                        "共 {} 个匹配配件，仅显示前 {} 个，请用搜索缩小范围",
                        match_count,
                        filtered.len()
                    ))
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.muted),
                ),
            );
        }
        if filtered.is_empty() {
            part_list = part_list.child(placeholder(&p, "没有匹配的配件，请更换关键词或分类"));
        }
        let left = card_frame(&p)
            .w(px(340.))
            .flex_shrink_0()
            .h_full()
            .min_h(px(0.))
            .child(
                panel_header(
                    &p,
                    "选择配件",
                    Some(
                        Label::new(format!("{} 个匹配", match_count))
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted)
                            .into_any_element(),
                    ),
                ),
            )
            .child(div().w_full().child(self.input_el("sale_kw")))
            .child(cat_row)
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .min_w(px(0.))
                    .overflow_y_scrollbar()
                    .child(part_list),
            );

        // middle: cart
        let mut cart_lines = v_flex().w_full().gap(px(2.));
        cart_lines = cart_lines.child(table_header(
            &p,
            &["配件", "库存", "单价（元）", "数量", "小计", "操作"],
            &[0., 44., 82., 92., 76., 46.],
        ));
        let mut cart_qty: i64 = 0;
        let mut subtotal: i64 = 0;
        for (i, item) in self.sale.sale_cart.iter().enumerate() {
            cart_qty += item.qty;
            let part = self.data.parts.iter().find(|x| x.id == item.part_id);
            let name = part
                .map(|x| x.name.clone())
                .unwrap_or_else(|| item.part_id.clone());
            let stock = part.map(|x| x.qty).unwrap_or(0);
            let sku = part.map(|x| x.sku.clone()).unwrap_or_default();
            let low = item.qty > stock;
            let pid = item.part_id.clone();
            let pid_minus = pid.clone();
            let pid_plus = pid.clone();
            let pname_plus = name.clone();
            let price_key = format!("sale_price_{}", item.part_id);
            let unit_price = parse_money_cents(&self.text(&price_key, cx))
                .unwrap_or(0)
                .max(0);
            subtotal += unit_price * item.qty;
            let cells = vec![
                v_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(2.))
                    .child(
                        Label::new(name.clone())
                            .text_size(px(TEXT_AUX))
                            .text_color(p.text)
                            .w_full()
                            .truncate(),
                    )
                    .child(
                        Label::new(if sku.is_empty() {
                            format!("行 {}", i + 1)
                        } else {
                            sku
                        })
                        .text_size(px(TEXT_MICRO))
                        .text_color(p.muted)
                        .w_full()
                        .truncate(),
                    )
                    .into_any_element(),
                div()
                    .w(px(44.))
                    .flex_shrink_0()
                    .child(
                        Label::new(stock.to_string())
                            .text_size(px(TEXT_AUX))
                            .text_color(if low { p.danger } else { p.muted }),
                    )
                    .into_any_element(),
                div()
                    .w(px(82.))
                    .flex_shrink_0()
                    .child(self.input_el(&price_key))
                    .into_any_element(),
                div()
                    .w(px(92.))
                    .flex_shrink_0()
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(4.))
                            .child(
                                Button::new(format!("qty-minus-{}", i))
                                    .ghost()
                                    .small()
                                    .label("−")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(it) = this
                                            .sale.sale_cart
                                            .iter_mut()
                                            .find(|x| x.part_id == pid_minus)
                                        {
                                            it.qty = (it.qty - 1).max(1);
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(Label::new(item.qty.to_string()).text_size(px(TEXT_AUX)).text_color(p.text))
                            .child(
                                Button::new(format!("qty-plus-{}", i))
                                    .ghost()
                                    .small()
                                    .label("＋")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let stock = this
                                            .data.parts
                                            .iter()
                                            .find(|x| x.id == pid_plus)
                                            .map(|x| x.qty)
                                            .unwrap_or(i64::MAX);
                                        if let Some(it) = this
                                            .sale.sale_cart
                                            .iter_mut()
                                            .find(|x| x.part_id == pid_plus)
                                        {
                                            if it.qty >= stock {
                                                this.toast.error(format!(
                                                    "「{}」库存仅剩 {} 件",
                                                    pname_plus, stock
                                                ));
                                            } else {
                                                it.qty += 1;
                                            }
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                    .into_any_element(),
                text_cell(
                    &p,
                    fmt_money(unit_price * item.qty),
                    76.,
                    if low { p.danger } else { p.text },
                ),
                div()
                    .w(px(46.))
                    .flex_shrink_0()
                    .child(
                        Button::new(format!("remove-cart-{}", i))
                            .ghost()
                            .small()
                            .label("移除")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(pos) =
                                    this.sale.sale_cart.iter().position(|x| x.part_id == pid)
                                {
                                    this.sale.sale_cart.remove(pos);
                                }
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            ];
            cart_lines = cart_lines.child(table_row(&p, cells, false));
        }
        if self.sale.sale_cart.is_empty() {
            cart_lines = cart_lines.child(placeholder(&p, "点击左侧配件加入清单，支持按名称 / 编码 / 条形码搜索"));
        }
        let mid = card_frame(&p)
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .min_h(px(0.))
            .child(
                panel_header(
                    &p,
                    "购物清单",
                    Some(
                        h_flex()
                            .items_center()
                            .gap(px(SPACE_2))
                            .child(
                                Label::new(format!("共 {} 项 / {} 件", self.sale.sale_cart.len(), cart_qty))
                                    .text_size(px(TEXT_AUX))
                                    .text_color(p.muted),
                            )
                            .child(
                                Button::new("clear-sale-cart")
                                    .secondary()
                                    .small()
                                    .label("清空清单")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.sale.sale_cart.clear();
                                        this.set_text("discount", "", window, cx);
                                        this.set_text("sale_paid", "", window, cx);
                                        cx.notify();
                                    })),
                            )
                            .into_any_element(),
                    ),
                ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .min_w(px(0.))
                    .overflow_scrollbar()
                    .child(div().w_full().min_w(px(400.)).child(cart_lines)),
            );

        // right: settlement
        let discount_text = self.text("discount", cx);
        let discount_trim = discount_text.trim().to_string();
        let discount_parsed = if discount_trim.is_empty() {
            Some(0)
        } else {
            parse_money_cents(&discount_trim)
        };
        let discount_valid = matches!(discount_parsed, Some(d) if d >= 0);
        let discount = discount_parsed.filter(|d| *d >= 0).unwrap_or(0);
        let discount_too_large = discount > subtotal;
        let payable = (subtotal - discount).max(0);

        let mix_text = self.text("sale_mix", cx);
        let mix_trim = mix_text.trim().to_string();
        let mix_parsed: Option<i64> = if !self.sale.sale_split || mix_trim.is_empty() {
            Some(if self.sale.sale_split { 0 } else { 0 })
        } else {
            parse_money_cents(&mix_trim).filter(|v| *v >= 0)
        };
        let mix_valid = mix_parsed.is_some();
        let mix = mix_parsed.unwrap_or(0);
        let paid_text = self.text("sale_paid", cx);
        let paid_trim = paid_text.trim().to_string();
        let paid_parsed: Option<i64> = if paid_trim.is_empty() {
            Some(if self.sale.sale_split { (payable - mix).max(0) } else { payable })
        } else {
            parse_money_cents(&paid_trim).filter(|v| *v >= 0)
        };
        let paid_valid = paid_parsed.is_some();
        let paid = paid_parsed.unwrap_or(0);
        let total_paid = paid + mix;
        let over_paid = total_paid > payable;
        let debt = (payable - total_paid).max(0);

        let customer = self
            .data.customers
            .iter()
            .find(|c| c.id == self.sale.sale_customer_id)
            .cloned();
        let customer_name = customer
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "散客".into());
        let customer_meta = match &customer {
            Some(c) => {
                let mut info: Vec<String> = Vec::new();
                if !c.phone.trim().is_empty() {
                    info.push(c.phone.clone());
                }
                if !c.level.trim().is_empty() {
                    info.push(c.level.clone());
                } else if !c.category.trim().is_empty() {
                    info.push(c.category.clone());
                }
                if info.is_empty() {
                    "已关联客户档案".to_string()
                } else {
                    info.join(" · ")
                }
            }
            None => "未选择客户，点击选择".to_string(),
        };
        let customer_box = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .px(px(10.))
            .py(px(8.))
            .rounded(px(10.))
            .bg(p.bg)
            .border_1()
            .border_color(p.border)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if !this.inputs.contains_key("sale_cust_kw") {
                        this.ensure_input(
                            "sale_cust_kw",
                            "搜索客户姓名 / 电话 / 联系人",
                            "",
                            false,
                            window,
                            cx,
                        );
                    }
                    if this.sale.sale_cust_pick_sub.is_none() {
                        if let Some(state) = this.inputs.get("sale_cust_kw").cloned() {
                            let sub = cx.subscribe(
                                &state,
                                |_this: &mut App, _, event: &InputEvent, cx| {
                                    if matches!(event, InputEvent::Change) {
                                        cx.notify();
                                    }
                                },
                            );
                            this.sale.sale_cust_pick_sub = Some(sub);
                        }
                    }
                    this.set_text("sale_cust_kw", "", window, cx);
                    this.sale.show_sale_customer_picker = true;
                    cx.notify();
                }),
            )
            .child(Label::new("客户").text_size(px(TEXT_MICRO)).text_color(p.muted))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(2.))
                    .child(
                        Label::new(customer_name)
                            .text_size(px(TEXT_AUX))
                            .text_color(p.text)
                            .w_full()
                            .truncate(),
                    )
                    .child(
                        Label::new(customer_meta)
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.muted)
                            .w_full()
                            .truncate(),
                    ),
            )
            .child(Label::new("选择 ›").text_size(px(TEXT_MICRO)).text_color(p.primary));

        let methods = [
            PaymentMethod::Wechat,
            PaymentMethod::Alipay,
            PaymentMethod::Cash,
            PaymentMethod::Card,
        ];
        let mut method_row = h_flex().gap(px(6.)).flex_wrap();
        for method in methods {
            let m = method;
            let active = self.sale.sale_method == method;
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
                        this.sale.sale_method = m;
                        if this.sale.sale_method2 == m {
                            this.sale.sale_method2 = if m == PaymentMethod::Wechat { PaymentMethod::Alipay } else { PaymentMethod::Wechat };
                        }
                        cx.notify();
                    }))
                    .child(Label::new(method.label()).text_size(px(TEXT_AUX)).text_color(if active { p.primary } else { p.muted })),
            );
        }

        let mut settle = v_flex().w_full().gap(px(10.)).child(customer_box);
        settle = settle.child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .child(Label::new("优惠减免").text_size(px(TEXT_AUX)).text_color(p.muted))
                .child(div().flex_1())
                .child(div().w(px(120.)).child(self.input_el("discount")))
                .child(Label::new("元").text_size(px(TEXT_AUX)).text_color(p.muted)),
        );
        if !discount_valid {
            settle = settle.child(
                Label::new("优惠减免格式不正确，请输入非负金额")
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.danger),
            );
        } else if discount_too_large {
            settle = settle.child(
                Label::new("优惠减免不能超过商品小计")
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.danger),
            );
        }
        settle = settle.child(
            v_flex()
                .w_full()
                .gap(px(2.))
                .child(Label::new("应收金额").text_size(px(TEXT_AUX)).text_color(p.muted))
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            Label::new(fmt_money(payable))
                                .text_size(px(30.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.primary),
                        )
                        .child(div().flex_1())
                        .child(
                            Label::new(format!("小计 {}", fmt_money(subtotal)))
                                .text_size(px(TEXT_MICRO))
                                .text_color(p.muted),
                        ),
                ),
        );
        settle = settle.child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .child(Label::new("实收金额").text_size(px(TEXT_AUX)).text_color(p.muted))
                .child(div().flex_1())
                .child(div().w(px(140.)).child(self.input_el("sale_paid")))
                .child(
                    Button::new("sale-paid-full")
                        .ghost()
                        .small()
                        .label("全额")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.set_text("sale_paid", "", window, cx);
                            cx.notify();
                        })),
                ),
        );
        if !paid_valid || !mix_valid {
            settle = settle.child(
                Label::new("收款金额格式不正确，请输入非负金额")
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.danger),
            );
        } else if over_paid {
            settle = settle.child(
                Label::new(format!("实收合计高于应收 {}", fmt_money(total_paid - payable)))
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.danger),
            );
        } else if debt > 0 {
            settle = settle.child(
                Label::new(format!(
                    "赊账金额 {}（{}）",
                    fmt_money(debt),
                    if total_paid > 0 { "部分收款" } else { "全额赊账" }
                ))
                .text_size(px(TEXT_MICRO))
                .text_color(p.warning),
            );
            if customer.is_none() {
                settle = settle.child(
                    Label::new("当前为散客赊账，建议先选择客户以便后续对账与还款")
                        .text_size(px(TEXT_MICRO))
                        .text_color(p.warning),
                );
            }
        } else {
            settle = settle.child(
                Label::new(if self.sale.sale_split { format!("已全额收款：{} {} + {} {}", fmt_money(paid), self.sale.sale_method.label(), fmt_money(mix), self.sale.sale_method2.label()) } else { "已全额收款".to_string() }).text_size(px(TEXT_MICRO)).text_color(p.success),
            );
        }
        settle = settle
            .child(Label::new("支付方式").text_size(px(TEXT_MICRO)).text_color(p.muted))
            .child(method_row);
        if self.sale.sale_split {
            let mut second_row = h_flex().gap(px(6.)).flex_wrap();
            for m in methods {
                if m == self.sale.sale_method { continue; }
                let active = self.sale.sale_method2 == m;
                second_row = second_row.child(
                    div().px(px(10.)).py(px(6.)).rounded(px(8.)).cursor_pointer()
                        .bg(if active { p.soft } else { p.surface }).border_1()
                        .border_color(if active { p.primary } else { p.border })
                        .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(move |this, _, _, cx| {
                            this.sale.sale_method2 = m;
                            cx.notify();
                        }))
                        .child(Label::new(m.label()).text_size(px(TEXT_AUX)).text_color(if active { p.primary } else { p.muted })),
                );
            }
            settle = settle
                .child(Label::new(format!("组合支付 · 第二方式（{}）", self.sale.sale_method2.label())).text_size(px(TEXT_MICRO)).text_color(p.muted))
                .child(second_row)
                .child(Label::new(format!("{} 收 {} · {} 收 {}", self.sale.sale_method.label(), fmt_money(paid), self.sale.sale_method2.label(), fmt_money(mix))).text_size(px(TEXT_MICRO)).text_color(p.muted));
        }
        settle = settle
            .child(
                Button::new("sale-split-toggle")
                    .ghost()
                    .small()
                    .label(if self.sale.sale_split { "取消组合支付" } else { "+ 组合支付（两种方式）" })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.sale.sale_split = !this.sale.sale_split;
                        if !this.sale.sale_split { this.set_text("sale_mix", "", window, cx); }
                        else if this.sale.sale_method2 == this.sale.sale_method {
                            this.sale.sale_method2 = if this.sale.sale_method == PaymentMethod::Wechat { PaymentMethod::Alipay } else { PaymentMethod::Wechat };
                        }
                        cx.notify();
                    })),
            )
            .child(if self.sale.sale_split { div().w_full().child(self.input_el("sale_mix")).into_any_element() } else { div().into_any_element() })
            .child(
                Button::new("confirm-sale")
                    .primary()
                    .w_full()
                    .label("确认开单")
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.sale.sale_cart.is_empty() {
                            this.toast.error("请先选择配件加入购物清单");
                            cx.notify();
                            return;
                        }
                        let mut items: Vec<SaleItem> = Vec::new();
                        let mut subtotal: i64 = 0;
                        for (idx, x) in this.sale.sale_cart.iter().enumerate() {
                            let Some(part) = this.data.parts.iter().find(|part| part.id == x.part_id)
                            else {
                                this.toast.error("清单中存在已不存在的配件，请移除后重试");
                                cx.notify();
                                return;
                            };
                            let price_key = format!("sale_price_{}", x.part_id);
                            let price_text = this.text(&price_key, cx);
                            let Some(unit_price) = parse_money_cents(&price_text) else {
                                this.toast.error(format!("第 {} 行单价格式不正确", idx + 1));
                                cx.notify();
                                return;
                            };
                            if unit_price < 0 {
                                this.toast.error(format!("第 {} 行单价不能为负", idx + 1));
                                cx.notify();
                                return;
                            }
                            if x.qty > part.qty {
                                this.toast.error(format!(
                                    "「{}」库存不足，当前库存仅 {} 件",
                                    part.name, part.qty
                                ));
                                cx.notify();
                                return;
                            }
                            subtotal += unit_price * x.qty;
                            items.push(SaleItem {
                                part_id: x.part_id.clone(),
                                name: part.name.clone(),
                                qty: x.qty,
                                unit_price,
                            });
                        }
                        let discount_text = this.text("discount", cx);
                        let discount = if discount_text.trim().is_empty() {
                            0
                        } else {
                            match parse_money_cents(&discount_text) {
                                Some(d) if d >= 0 => d,
                                _ => {
                                    this.toast.error("优惠减免格式不正确，请输入非负金额");
                                    cx.notify();
                                    return;
                                }
                            }
                        };
                        if discount > subtotal {
                            this.toast.error("优惠减免不能超过商品小计");
                            cx.notify();
                            return;
                        }
                        let payable = (subtotal - discount).max(0);
                        let split = this.sale.sale_split;
                        let mix_text = this.text("sale_mix", cx);
                        let mix = if split && !mix_text.trim().is_empty() {
                            match parse_money_cents(&mix_text) {
                                Some(v) if v >= 0 => v,
                                _ => { this.toast.error("第二方式金额格式不正确，请输入非负金额"); cx.notify(); return; }
                            }
                        } else { 0 };
                        let paid_text = this.text("sale_paid", cx);
                        let paid = if paid_text.trim().is_empty() {
                            if split { (payable - mix).max(0) } else { payable }
                        } else {
                            match parse_money_cents(&paid_text) {
                                Some(v) if v >= 0 => v,
                                _ => {
                                    this.toast.error("实收金额格式不正确，请输入非负金额");
                                    cx.notify();
                                    return;
                                }
                            }
                        };
                        if paid + mix > payable {
                            this.toast.error("实收合计不能高于应收金额");
                            cx.notify();
                            return;
                        }
                        let Some(auth) = this.session.auth.clone() else {
                            return;
                        };
                        let method = this.sale.sale_method;
                        let method2 = this.sale.sale_method2;
                        if split && method2 == method {
                            this.toast.error("组合支付需选择两种不同的支付方式");
                            cx.notify();
                            return;
                        }
                        let customer_id = if this.sale.sale_customer_id.is_empty() {
                            None
                        } else {
                            Some(this.sale.sale_customer_id.clone())
                        };
                        if split && mix > 0 {
                            let mut payments = Vec::new();
                            if paid > 0 { payments.push((method, paid)); }
                            payments.push((method2, mix));
                            this.send(Task::CreateSaleMixed { auth, items, payments, discount, customer_id });
                        } else {
                            this.send(Task::CreateSale { auth, items, method, paid, discount, customer_id });
                        }
                        this.sale.sale_cart.clear();
                        this.set_text("discount", "", window, cx);
                        this.set_text("sale_paid", "", window, cx);
                        this.set_text("sale_mix", "", window, cx);
                        this.sale.sale_split = false;
                        this.set_text("sale_kw", "", window, cx);
                        this.sale.sale_customer_id.clear();
                        cx.notify();
                    })),
            );

        let mut recent = v_flex().gap(px(6.));
        for sale in self.data.sales.iter().take(8) {
            let sid = sale.id.clone();
            let status_label = match sale.status.as_str() {
                "paid" => "已付",
                "credit" => "赊账",
                "partial_return" => "部分退货",
                "returned" => "已退货",
                "void" => "已作废",
                other => other,
            };
            recent = recent.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(6.))
                    .child(Label::new(sale.order_no.clone()).text_size(px(TEXT_MICRO)).text_color(p.primary))
                    .child(Label::new(status_label).text_size(px(TEXT_AUX)).text_color(p.text_tone(&sale.status)))
                    .child(div().flex_1())
                    .child(Label::new(fmt_money(sale.total)).text_size(px(TEXT_MICRO)).text_color(p.muted))
                    .child(
                        Button::new(format!("view-sale-{}", sale.id))
                            .ghost()
                            .small()
                            .label("查看")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.inputs.retain(|k, _| !k.starts_with("sret_"));
                                let id = sid.clone();
                                this.with_auth(|a| Task::SaleDetail { auth: a.clone(), id });
                                cx.notify();
                            })),
                    ),
            );
        }
        if self.data.sales.is_empty() {
            recent = recent.child(Label::new("暂无单据").text_size(px(TEXT_AUX)).text_color(p.muted));
        }

        let settle_card = card_frame(&p)
            .w_full()
            .min_w(px(0.))
            .flex_shrink_0()
            .child(panel_header(&p, "结算信息", None))
            .child(settle);
        let recent_card = card_frame(&p)
            .w_full()
            .min_w(px(0.))
            .flex_1()
            .min_h(px(0.))
            .child(panel_header(&p, "最近单据", None))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .min_w(px(0.))
                    .overflow_y_scrollbar()
                    .child(recent),
            );

        v_flex()
            .w_full()
            .h(avail_h)
            .min_h(px(0.))
            .gap(px(16.))
            .child(head)
            .child(
                h_flex()
                    .w_full()
                    .flex_1()
                    .min_h(px(0.))
                    .gap(px(16.))
                    .items_stretch()
                    .child(left)
                    .child(mid)
                    .child(
                        v_flex()
                            .w(px(332.))
                            .flex_shrink_0()
                            .h_full()
                            .min_h(px(0.))
                            .gap(px(16.))
                            .child(settle_card)
                            .child(recent_card),
                    ),
            )
    }

    pub(crate) fn sale_customer_picker_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input("sale_cust_kw", "搜索客户姓名 / 电话 / 联系人", "", false, window, cx);
        let kw = self.text("sale_cust_kw", cx).trim().to_lowercase();
        let customers: Vec<CustomerRow> = self
            .data.customers
            .iter()
            .filter(|c| {
                kw.is_empty()
                    || c.name.to_lowercase().contains(&kw)
                    || c.phone.to_lowercase().contains(&kw)
                    || c.contact_person.to_lowercase().contains(&kw)
                    || c.category.to_lowercase().contains(&kw)
                    || c.level.to_lowercase().contains(&kw)
            })
            .cloned()
            .collect();
        let empty = customers.is_empty();
        let current = self.sale.sale_customer_id.clone();
        let mut list = v_flex().w_full().gap(px(2.));
        let walk_in_selected = current.is_empty();
        list = list.child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .py(px(8.))
                .rounded(px(8.))
                .bg(if walk_in_selected { p.soft } else { p.surface })
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                    this.sale.sale_customer_id.clear();
                    this.sale.show_sale_customer_picker = false;
                    cx.notify();
                }))
                .child(
                    div().w(px(14.)).child(
                        Label::new(if walk_in_selected { "✓" } else { "○" })
                            .text_size(px(TEXT_AUX))
                            .text_color(if walk_in_selected { p.primary } else { p.muted }),
                    ),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(2.))
                        .child(
                            Label::new("散客（不记名）")
                                .text_size(px(TEXT_AUX))
                                .text_color(if walk_in_selected { p.primary } else { p.text })
                                .truncate(),
                        )
                        .child(
                            Label::new("默认选项，不关联客户档案")
                                .text_size(px(TEXT_MICRO))
                                .text_color(p.muted)
                                .truncate(),
                        ),
                ),
        );
        for c in customers {
            let selected = c.id == current;
            let cid = c.id.clone();
            let mut info: Vec<String> = Vec::new();
            if !c.category.trim().is_empty() {
                info.push(c.category.clone());
            }
            if !c.level.trim().is_empty() {
                info.push(c.level.clone());
            }
            if !c.contact_person.trim().is_empty() {
                info.push(format!("联系人：{}", c.contact_person));
            }
            if !c.phone.trim().is_empty() {
                info.push(c.phone.clone());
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
                        cx.listener(move |this, _, _, cx| {
                            this.sale.sale_customer_id = cid.clone();
                            this.sale.show_sale_customer_picker = false;
                            cx.notify();
                        }),
                    )
                    .child(
                        div().w(px(14.)).child(
                            Label::new(if selected { "✓" } else { "○" })
                                .text_size(px(TEXT_AUX))
                                .text_color(if selected { p.primary } else { p.muted }),
                        ),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(2.))
                            .child(
                                Label::new(c.name.clone())
                                    .text_size(px(TEXT_AUX))
                                    .text_color(if selected { p.primary } else { p.text })
                                    .truncate(),
                            )
                            .child(
                                Label::new(sub_line)
                                    .text_size(px(TEXT_MICRO))
                                    .text_color(p.muted)
                                    .truncate(),
                            ),
                    ),
            );
        }
        if empty {
            list = list.child(
                div().px(px(10.)).py(px(14.)).child(
                    Label::new("暂无匹配客户，可到「客户管理」新增客户")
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
                        Label::new("选择客户")
                            .text_size(px(TEXT_MODAL_TITLE))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("按姓名、电话或联系人搜索，点击即可选用")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("sale-cust-picker-close")
                    .ghost()
                    .label("×")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sale.show_sale_customer_picker = false;
                        cx.notify();
                    })),
            );
        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new(format!("共 {} 位客户", self.data.customers.len()))
                    .text_size(px(TEXT_AUX))
                    .text_color(p.muted),
            )
            .child(div().flex_1())
            .child(
                Button::new("sale-cust-picker-done")
                    .secondary()
                    .label("关闭")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sale.show_sale_customer_picker = false;
                        cx.notify();
                    })),
            );
        let mut frame = dialog_card(&p, 520., 720.).child(header);
        frame = frame
            .child(div().w_full().child(self.input_el("sale_cust_kw")))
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
            .child(footer);
        frame.into_any_element()
    }
}
