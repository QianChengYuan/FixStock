use chrono::Local;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex, Sizable};
use gpui_kit::InteractiveElement;

use crate::ui::*;
use crate::ui::App;

// ---------------------------------------------------------------------------
// Shared visual helpers
// ---------------------------------------------------------------------------

pub(crate) fn self_palette_status(p: &Palette, status: &str) -> Hsla {
    p.status(RepairStatus::parse(status))
}

pub(crate) fn move_type_label(t: &str) -> &'static str {
    match t {
        "IN_PURCHASE" => "采购入库",
        "IN_RECYCLE" => "回收入库",
        "IN_OPENING" => "期初库存",
        "IN_REPAIR_RETURN" => "工单退料",
        "IN_SALE_RETURN" => "零售退货",
        "OUT_RETURN" => "采购退货",
        "OUT_REPAIR" => "工单领料",
        "OUT_SALE" => "零售出库",
        "OUT_SCRAP" => "报废",
        "ADJUST" => "盘点/调整",
        "REVERSE" => "冲销",
        _ => "其他",
    }
}

pub(crate) fn purchase_status_label(s: &str) -> &'static str {
    match s {
        "draft" => "待下单",
        "partial" => "部分到货",
        "received" => "已入库",
        "cancelled" => "已取消",
        _ => "未知",
    }
}

pub(crate) fn sale_status_label(s: &str) -> &'static str {
    match s {
        "paid" => "已收清",
        "credit" => "赊账",
        "partial_return" => "部分退货",
        "returned" => "已退货",
        "void" => "已作废",
        _ => "未知",
    }
}

pub(crate) fn page_title(p: &Palette, title: &str, subtitle: &str) -> impl IntoElement {
    v_flex()
        .gap(px(4.))
        .child(
            Label::new(title)
                .text_size(px(26.))
                .font_weight(FontWeight::BOLD)
                .text_color(p.text),
        )
        .child(Label::new(subtitle).text_size(px(13.)).text_color(p.muted))
}

pub(crate) fn panel(p: &Palette, title: &str, body: impl IntoElement) -> impl IntoElement {
    v_flex()
        .w_full()
        .rounded(px(14.))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_sm()
        .p(px(16.))
        .gap(px(12.))
        .child(
            Label::new(title)
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text),
        )
        .child(body)
}

pub(crate) const DICT_GROUPS: &[(&str, &str, &[usize])] = &[
    ("客户与门店", "客户类别、客户等级、供应商类别、门店", &[0, 1, 2, 3]),
    ("仓储与配件", "仓库、配件分类、配件品牌、手机型号", &[4, 6, 7, 8]),
    ("规格与维修", "配件规格、维修项目类别、维修项目、维修进度", &[9, 10, 11, 12]),
    ("财务与通知", "收付款方式、收支项目、通知模板、操作日志", &[5, 13, 14, 15]),
];

pub(crate) fn dict_sections(d: &Dictionaries) -> Vec<(&'static str, Vec<String>)> {
    vec![
        (
            "客户类别",
            d.customer_categories.iter().map(|(_, n)| n.clone()).collect(),
        ),
        (
            "客户等级",
            d.customer_levels.iter().map(|(_, n)| n.clone()).collect(),
        ),
        (
            "供应商类别",
            d.supplier_categories.iter().map(|(_, n)| n.clone()).collect(),
        ),
        ("门店", d.stores.iter().map(|(_, n)| n.clone()).collect()),
        ("仓库", d.warehouses.iter().map(|(_, n)| n.clone()).collect()),
        (
            "收付款方式",
            d.payment_methods.iter().map(|(_, n)| n.clone()).collect(),
        ),
        (
            "配件分类",
            d.product_categories.iter().map(|(_, n)| n.clone()).collect(),
        ),
        (
            "配件品牌",
            d.product_brands.iter().map(|(_, n)| n.clone()).collect(),
        ),
        (
            "手机型号",
            d.product_models.iter().map(|(_, n)| n.clone()).collect(),
        ),
        (
            "配件规格",
            d.product_specifications.iter().map(|(_, n)| n.clone()).collect(),
        ),
        (
            "维修项目类别",
            d.repair_project_categories.iter().map(|(_, n)| n.clone()).collect(),
        ),
        (
            "维修项目",
            d.repair_projects.iter().map(|(_, n, _)| n.clone()).collect(),
        ),
        (
            "维修进度",
            d.repair_progresses.iter().map(|(_, n)| n.clone()).collect(),
        ),
        (
            "收支项目",
            d.income_expense_items.iter().map(|(_, n, _)| n.clone()).collect(),
        ),
        (
            "通知模板",
            d.notification_templates.iter().map(|(_, n, _)| n.clone()).collect(),
        ),
        (
            "操作日志",
            d.operation_logs.iter().map(|(_, _, a, _)| a.clone()).collect(),
        ),
    ]
}

pub(crate) fn dict_section_count(d: &Dictionaries, names: &[String], sec: usize) -> usize {
    if sec == 15 {
        d.operation_logs.len()
    } else {
        names.len()
    }
}

pub(crate) fn dict_action_cell(
    _p: &Palette,
    sec: usize,
    id: &str,
    name: &str,
    value: &str,
    type_idx: usize,
    cx: &mut gpui_kit::Context<App>,
) -> AnyElement {
    let edit_id = id.to_string();
    let edit_name = name.to_string();
    let edit_value = value.to_string();
    let del_id = id.to_string();
    let del_name = name.to_string();
    h_flex()
        .w(px(116.))
        .flex_shrink_0()
        .items_center()
        .gap(px(4.))
        .child(
            Button::new(format!("edit-dict-{}-{}", sec, id))
                .info()
                .small()
                .label("编辑")
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.dictionary.dict_add_section = sec;
                    this.dictionary.dict_edit_id = Some(edit_id.clone());
                    this.set_text("dict_name", &edit_name, window, cx);
                    this.set_text("dict_value", &edit_value, window, cx);
                    this.dictionary.dict_add_type_idx = type_idx;
                    this.dictionary.show_dict_add = true;
                    cx.notify();
                })),
        )
        .child(
            Button::new(format!("del-dict-{}-{}", sec, id))
                .danger()
                .small()
                .label("删除")
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.dictionary.dict_delete = Some((sec, del_id.clone(), del_name.clone()));
                    cx.notify();
                })),
        )
        .into_any_element()
}

pub(crate) fn dict_section_table(
    p: &Palette,
    sec: usize,
    d: &Dictionaries,
    cx: &mut gpui_kit::Context<App>,
) -> AnyElement {
    let mut body = v_flex().w_full().gap(px(2.));
    if sec == 15 {
        body = body.child(table_header(
            p,
            &["时间", "用户", "动作", "详情", "操作"],
            &[130., 80., 140., 0., 56.],
        ));
        for (time, user, action, detail) in &d.operation_logs {
            let cells = vec![
                text_cell(p, time.chars().take(16).collect(), 130., p.muted),
                text_cell(p, user.clone(), 80., p.text),
                text_cell(p, action.clone(), 140., p.primary),
                text_cell(p, detail.clone(), 0., p.muted),
                text_cell(p, "—".into(), 56., p.muted),
            ];
            body = body.child(table_row(p, cells, false));
        }
        if d.operation_logs.is_empty() {
            body = body.child(placeholder(p, "暂无操作日志"));
        }
        return body.into_any_element();
    }
    // (id, 名称, 编辑预填值, 类型序号)
    let rows: Vec<(String, String, String, usize)> = match sec {
        0 => d
            .customer_categories
            .iter()
            .map(|(id, n)| (id.clone(), n.clone(), String::new(), 0))
            .collect(),
        1 => d
            .customer_levels
            .iter()
            .map(|(id, n)| (id.clone(), n.clone(), String::new(), 0))
            .collect(),
        2 => d
            .supplier_categories
            .iter()
            .map(|(id, n)| (id.clone(), n.clone(), String::new(), 0))
            .collect(),
        3 => d
            .stores
            .iter()
            .map(|(id, n)| (id.clone(), n.clone(), String::new(), 0))
            .collect(),
        4 => d
            .warehouses
            .iter()
            .map(|(id, n)| (id.clone(), n.clone(), String::new(), 0))
            .collect(),
        5 => d
            .payment_methods
            .iter()
            .map(|(id, n)| (id.clone(), n.clone(), String::new(), 0))
            .collect(),
        6 => d
            .product_categories
            .iter()
            .map(|(id, n)| (id.clone(), n.clone(), String::new(), 0))
            .collect(),
        7 => d
            .product_brands
            .iter()
            .map(|(id, n)| (id.clone(), n.clone(), String::new(), 0))
            .collect(),
        8 => d
            .product_models
            .iter()
            .map(|(id, n)| (id.clone(), n.clone(), String::new(), 0))
            .collect(),
        9 => d
            .product_specifications
            .iter()
            .map(|(id, n)| (id.clone(), n.clone(), String::new(), 0))
            .collect(),
        10 => d
            .repair_project_categories
            .iter()
            .map(|(id, n)| (id.clone(), n.clone(), String::new(), 0))
            .collect(),
        11 => d
            .repair_projects
            .iter()
            .map(|(id, n, cost)| {
                (
                    id.clone(),
                    n.clone(),
                    format!("{:.2}", *cost as f64 / 100.0),
                    0,
                )
            })
            .collect(),
        12 => d
            .repair_progresses
            .iter()
            .map(|(id, n)| (id.clone(), n.clone(), String::new(), 0))
            .collect(),
        13 => d
            .income_expense_items
            .iter()
            .map(|(id, n, t)| {
                let type_idx = match t.as_str() {
                    "income" => 0,
                    "expense" => 1,
                    _ => 2,
                };
                (id.clone(), n.clone(), String::new(), type_idx)
            })
            .collect(),
        14 => d
            .notification_templates
            .iter()
            .map(|(id, n, content)| (id.clone(), n.clone(), content.clone(), 0))
            .collect(),
        _ => Vec::new(),
    };
    match sec {
        11 => {
            body = body.child(table_header(
                p,
                &["序号", "维修项目", "工时费", "操作"],
                &[60., 0., 120., 116.],
            ));
            for (i, (id, name, value, type_idx)) in rows.iter().enumerate() {
                let cost = parse_money_cents(value).unwrap_or(0);
                let cells = vec![
                    text_cell(p, (i + 1).to_string(), 60., p.muted),
                    text_cell(p, name.clone(), 0., p.text),
                    text_cell(p, fmt_money(cost), 120., p.text),
                    dict_action_cell(p, sec, id, name, value, *type_idx, cx),
                ];
                body = body.child(table_row(p, cells, false));
            }
            if rows.is_empty() {
                body = body.child(placeholder(p, "暂无维修项目"));
            }
        }
        13 => {
            body = body.child(table_header(
                p,
                &["序号", "收支项目", "类型", "操作"],
                &[60., 0., 100., 116.],
            ));
            for (i, (id, name, value, type_idx)) in rows.iter().enumerate() {
                let (label, tone) = match type_idx {
                    0 => ("收入", p.success),
                    1 => ("支出", p.danger),
                    _ => ("通用", p.muted),
                };
                let cells = vec![
                    text_cell(p, (i + 1).to_string(), 60., p.muted),
                    text_cell(p, name.clone(), 0., p.text),
                    pill_cell(p, label, 100., tone),
                    dict_action_cell(p, sec, id, name, value, *type_idx, cx),
                ];
                body = body.child(table_row(p, cells, false));
            }
            if rows.is_empty() {
                body = body.child(placeholder(p, "暂无收支项目"));
            }
        }
        _ => {
            body = body.child(table_header(
                p,
                &["序号", "名称", "操作"],
                &[60., 0., 116.],
            ));
            for (i, (id, name, value, type_idx)) in rows.iter().enumerate() {
                let cells = vec![
                    text_cell(p, (i + 1).to_string(), 60., p.muted),
                    text_cell(p, name.clone(), 0., p.text),
                    dict_action_cell(p, sec, id, name, value, *type_idx, cx),
                ];
                body = body.child(table_row(p, cells, false));
            }
            if rows.is_empty() {
                body = body.child(placeholder(p, "暂无数据"));
            }
        }
    }
    body.into_any_element()
}

pub(crate) fn dict_section_title(sec: usize) -> &'static str {
    match sec {
        0 => "客户类别",
        1 => "客户等级",
        2 => "供应商类别",
        3 => "门店",
        4 => "仓库",
        5 => "收付款方式",
        6 => "配件分类",
        7 => "配件品牌",
        8 => "手机型号",
        9 => "配件规格",
        10 => "维修项目类别",
        11 => "维修项目",
        12 => "维修进度",
        13 => "收支项目",
        14 => "通知模板",
        15 => "操作日志",
        _ => "基础资料",
    }
}

pub(crate) fn pill(_p: &Palette, label: &str, color: Hsla) -> impl IntoElement {
    h_flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(5.))
        .px(px(8.))
        .py(px(3.))
        .rounded(px(10.))
        .bg(color.opacity(0.14))
        .child(div().w(px(6.)).h(px(6.)).rounded_full().bg(color))
        .child(Label::new(label).text_size(px(11.)).text_color(color))
}

pub(crate) fn placeholder(p: &Palette, text: &str) -> impl IntoElement {
    div()
        .w_full()
        .min_h(px(56.))
        .rounded(px(8.))
        .border_1()
        .border_dashed()
        .border_color(p.border)
        .bg(p.bg.opacity(0.5))
        .p(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .child(Label::new(text).text_size(px(12.)).text_color(p.muted))
}

pub(crate) fn kpi_card(p: &Palette, title: &str, value: &str, color: Hsla, series: &[f32]) -> impl IntoElement {
    v_flex()
        .flex_1()
        .min_w(px(0.))
        .rounded(px(14.))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_sm()
        .p(px(16.))
        .gap(px(10.))
        .child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_shrink_0()
                        .w(px(30.))
                        .h(px(30.))
                        .rounded(px(8.))
                        .bg(color.opacity(0.12))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Label::new("●").text_size(px(10.)).text_color(color)),
                )
                .child(
                    Label::new(title)
                        .text_size(px(12.))
                        .text_color(p.muted)
                        .flex_1()
                        .min_w(px(0.))
                        .truncate(),
                ),
        )
        .child(
            Label::new(value)
                .line_height(relative(1.25))
                .text_size(px(28.))
                .font_weight(FontWeight::BOLD)
                .text_color(p.text)
                .w_full()
                .truncate(),
        )
        .child(mini_bars(p, series, color))
}

pub(crate) fn mini_bars(p: &Palette, values: &[f32], color: Hsla) -> impl IntoElement {
    let max = values.iter().copied().fold(1.0_f32, f32::max);
    let mut row = h_flex().items_end().gap(px(3.)).h(px(28.));
    if values.is_empty() {
        row = row.child(
            Label::new("暂无趋势数据")
                .text_size(px(11.))
                .text_color(p.muted),
        );
    }
    for v in values {
        let h = (v / max * 24.0).max(2.0);
        row = row.child(
            div()
                .w(px(6.))
                .h(px(h))
                .rounded(px(2.))
                .bg(color.opacity(0.7)),
        );
    }
    row
}

pub(crate) fn trend_chart(p: &Palette, values: &[f32], labels: &[String], color: Hsla) -> impl IntoElement {
    let max = values.iter().copied().fold(1.0_f32, f32::max);
    let step = if values.len() > 12 {
        (values.len() as f32 / 6.0).ceil() as usize
    } else {
        1
    };
    let mut chart = v_flex().w_full().gap(px(8.));
    let mut bars = h_flex().w_full().items_end().gap(px(4.)).h(px(132.));
    for (i, v) in values.iter().enumerate() {
        let h = (v / max * 108.0).max(2.0);
        let label = if i % step == 0 || i + 1 == values.len() {
            labels.get(i).cloned().unwrap_or_default()
        } else {
            String::new()
        };
        bars = bars.child(
            v_flex()
                .flex_1()
                .min_w(px(0.))
                .items_center()
                .justify_end()
                .gap(px(6.))
                .child(
                    div()
                        .w(relative(0.6))
                        .min_w(px(3.))
                        .h(px(h))
                        .rounded_t(px(4.))
                        .bg(linear_gradient(
                            180.,
                            linear_color_stop(color.opacity(0.9), 0.0),
                            linear_color_stop(color.opacity(0.35), 1.0),
                        )),
                )
                .child(
                    Label::new(label)
                        .text_size(px(10.))
                        .text_color(p.muted)
                        .truncate(),
                ),
        );
    }
    chart = chart.child(bars);
    chart.child(
        h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(div().w(px(8.)).h(px(8.)).rounded(px(2.)).bg(color))
            .child(
                Label::new("营收（元）· 数据来自本地销售单")
                    .text_size(px(12.))
                    .text_color(p.muted),
            ),
    )
}

pub(crate) fn share_chart(p: &Palette, items: &[(String, f32, Hsla)]) -> impl IntoElement {
    let total: f32 = items.iter().map(|(_, v, _)| *v).sum();
    let mut bar = h_flex()
        .w_full()
        .h(px(14.))
        .rounded_full()
        .overflow_hidden()
        .bg(p.border.opacity(0.5));
    if total > 0.0 {
        for (_, v, c) in items {
            if *v > 0.0 {
                let frac = (*v / total).clamp(0.0, 1.0);
                bar = bar.child(div().h_full().w(relative(frac)).bg(*c));
            }
        }
    }
    let mut legend = v_flex().w_full().gap(px(6.));
    if items.is_empty() {
        legend = legend.child(
            Label::new("暂无占比数据")
                .text_size(px(12.))
                .text_color(p.muted),
        );
    }
    for (name, value, color) in items {
        let pct = if total > 0.0 {
            (*value / total * 100.0).round()
        } else {
            0.0
        };
        legend = legend.child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .child(div().flex_shrink_0().w(px(7.)).h(px(7.)).rounded_full().bg(*color))
                .child(
                    Label::new(name.clone())
                        .text_size(px(12.))
                        .text_color(p.muted)
                        .flex_1()
                        .min_w(px(0.))
                        .truncate(),
                )
                .child(
                    Label::new(format!("{:.0}%", pct))
                        .text_size(px(12.))
                        .text_color(p.text),
                ),
        );
    }
    v_flex().w_full().gap(px(12.)).child(bar).child(legend)
}

pub(crate) fn table_header(p: &Palette, headers: &[&str], widths: &[f32]) -> impl IntoElement {
    let mut row = h_flex()
        .w_full()
        .items_center()
        .gap(px(8.))
        .px(px(10.))
        .py(px(9.))
        .rounded(px(8.))
        .bg(p.bg);
    for (i, h) in headers.iter().enumerate() {
        let width = *widths.get(i).unwrap_or(&0.);
        let label = Label::new(*h)
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.muted)
            .w_full()
            .truncate();
        let cell = if width <= 0.0 {
            div().flex_1().min_w(px(0.)).overflow_hidden().child(label)
        } else {
            div()
                .w(px(width))
                .flex_shrink_0()
                .overflow_hidden()
                .child(label)
        };
        row = row.child(cell);
    }
    row
}

pub(crate) fn table_row(p: &Palette, cells: Vec<AnyElement>, selected: bool) -> impl IntoElement {
    h_flex()
        .w_full()
        .items_center()
        .gap(px(8.))
        .px(px(10.))
        .py(px(8.))
        .rounded(px(8.))
        .bg(if selected { p.soft } else { p.surface })
        .border_b_1()
        .border_color(p.border.opacity(0.7))
        .children(cells)
}

pub(crate) fn table_scroll(table: impl IntoElement) -> impl IntoElement {
    div()
        .w_full()
        .min_w(px(0.))
        .overflow_x_scrollbar()
        .child(table)
}

pub(crate) fn table_scroll_min(table: impl IntoElement, min_width: f32) -> impl IntoElement {
    div()
        .w_full()
        .min_w(px(0.))
        .overflow_x_scrollbar()
        .child(div().w_full().min_w(px(min_width)).child(table))
}

pub(crate) fn text_cell(_p: &Palette, text: String, width: f32, color: Hsla) -> AnyElement {
    let label = Label::new(text)
        .text_size(px(13.))
        .text_color(color)
        .w_full()
        .truncate();
    if width <= 0.0 {
        div()
            .flex_1()
            .min_w(px(0.))
            .overflow_hidden()
            .child(label)
            .into_any_element()
    } else {
        div()
            .w(px(width))
            .flex_shrink_0()
            .overflow_hidden()
            .child(label)
            .into_any_element()
    }
}

pub(crate) fn pill_cell(p: &Palette, label: &str, width: f32, color: Hsla) -> AnyElement {
    let cell = if width <= 0.0 {
        div().flex_1().min_w(px(0.))
    } else {
        div().w(px(width)).flex_shrink_0()
    };
    cell.child(pill(p, label, color)).into_any_element()
}

/// 生成 13 位 EAN-13 条形码（毫秒时间戳为底，含校验位）
pub(crate) fn generate_barcode() -> String {
    let millis = Local::now().timestamp_millis().rem_euclid(1_000_000_000_000) as u64;
    let base = format!("{:012}", millis);
    let sum: u32 = base
        .chars()
        .enumerate()
        .map(|(i, c)| {
            let d = c.to_digit(10).unwrap_or(0);
            if i % 2 == 0 { d } else { d * 3 }
        })
        .sum();
    let check = (10 - (sum % 10)) % 10;
    format!("{}{}", base, check)
}

/// 拆分适配型号输入文本（支持中英文逗号、顿号、分号、斜杠、换行）
pub(crate) fn split_compat(s: &str) -> Vec<String> {
    s.split(|c: char| matches!(c, ',' | '，' | '、' | ';' | '；' | '/' | '\n' | '\r'))
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

/// 勾选/取消勾选机型并回写为逗号分隔文本
pub(crate) fn toggle_compat_model(current: &str, display: &str) -> String {
    let mut items = split_compat(current);
    if let Some(pos) = items.iter().position(|x| x == display) {
        items.remove(pos);
    } else {
        items.push(display.to_string());
    }
    items.join(", ")
}

pub(crate) fn cycle_button(
    p: &Palette,
    label: impl Into<SharedString>,
    on_click: impl Fn(&gpui_kit::MouseDownEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    h_flex()
        .gap(px(6.))
        .px(px(10.))
        .py(px(6.))
        .rounded(px(8.))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .cursor_pointer()
        .on_mouse_down(gpui_kit::MouseButton::Left, on_click)
        .max_w(px(420.))
        .overflow_hidden()
        .child(
            div()
                .min_w(px(0.))
                .overflow_hidden()
                .child(
                    Label::new(label)
                        .text_size(px(12.))
                        .text_color(p.text)
                        .truncate(),
                ),
        )
        .child(Label::new("▾").flex_shrink_0().text_size(px(10.)).text_color(p.muted))
}

