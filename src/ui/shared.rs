use chrono::Local;
use std::collections::HashMap;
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

// 设计令牌集中在这里：页面和弹窗只引用令牌，不再各自发明圆角/字号。
// 间距采用 4px 基准、8px 节奏：4 / 8 / 12 / 16 / 24。
pub(crate) const SPACE_1: f32 = 4.;
pub(crate) const SPACE_2: f32 = 8.;
pub(crate) const SPACE_3: f32 = 12.;
pub(crate) const SPACE_4: f32 = 16.;
pub(crate) const SPACE_6: f32 = 24.;

pub(crate) const RADIUS_CONTROL: f32 = 8.;
pub(crate) const RADIUS_CARD: f32 = 14.;
pub(crate) const RADIUS_MODAL: f32 = 18.;

pub(crate) const TEXT_MODAL_TITLE: f32 = 22.;
pub(crate) const TEXT_PAGE_TITLE: f32 = 26.;
pub(crate) const TEXT_CARD_TITLE: f32 = 16.;
pub(crate) const TEXT_BODY: f32 = 13.;
pub(crate) const TEXT_AUX: f32 = 12.;
/// 仅用于辅助说明/图标等非关键信息，正文与可点击控件不小于 12px。
pub(crate) const TEXT_MICRO: f32 = 11.;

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
        .gap(px(SPACE_1))
        .child(
            Label::new(title)
                .text_size(px(TEXT_PAGE_TITLE))
                .font_weight(FontWeight::BOLD)
                .text_color(p.text),
        )
        .child(Label::new(subtitle).text_size(px(TEXT_BODY)).text_color(p.muted))
}

/// 标准卡片底板（不带标题和外宽），三列工作台的可伸缩列也复用它。
pub(crate) fn card_frame(p: &Palette) -> gpui_kit::Div {
    v_flex()
        .rounded(px(RADIUS_CARD))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_sm()
        .p(px(SPACE_4))
        .gap(px(SPACE_3))
}

/// 标准弹窗/选择器卡片：所有弹窗共用同一圆角、描边、阴影、内边距与间距。
/// 宽度分档：表单 720、选择器/紧凑表单 520~560；高度上限 600~720。
pub(crate) fn dialog_card(p: &Palette, max_w: f32, max_h: f32) -> gpui_kit::Div {
    v_flex()
        .w_full()
        .max_w(px(max_w))
        .max_h(px(max_h))
        .rounded(px(RADIUS_MODAL))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow_lg()
        .p(px(SPACE_6))
        .gap(px(SPACE_4))
}

/// 卡片标题行：标题 + 可选右侧附加信息/操作。
pub(crate) fn panel_header(p: &Palette, title: &str, trailing: Option<AnyElement>) -> impl IntoElement {
    h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(SPACE_2))
        .child(
            Label::new(title)
                .text_size(px(TEXT_CARD_TITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text),
        )
        .children(trailing)
}

/// 标准卡片：标题 + 内容。
pub(crate) fn panel(p: &Palette, title: &str, body: impl IntoElement) -> impl IntoElement {
    panel_with_action(p, title, None, body)
}

/// 带右侧操作/说明的标准卡片；页面不要再手写卡片外框。
pub(crate) fn panel_with_action(
    p: &Palette,
    title: &str,
    trailing: Option<AnyElement>,
    body: impl IntoElement,
) -> impl IntoElement {
    card_frame(p)
        .w_full()
        .child(panel_header(p, title, trailing))
        .child(body)
}

/// 页内状态筛选页签：青色/主色下划线 + 底部 1px 分隔线的形态由这里统一。
pub(crate) fn underline_tab(
    p: &Palette,
    label: &str,
    active: bool,
    on_click: impl Fn(&gpui_kit::MouseDownEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    div()
        .px(px(SPACE_3))
        .py(px(SPACE_2))
        .cursor_pointer()
        .border_b_2()
        .border_color(if active { p.primary } else { Hsla::transparent_black() })
        .on_mouse_down(gpui_kit::MouseButton::Left, on_click)
        .child(
            Label::new(label.to_string())
                .text_size(px(TEXT_BODY))
                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .text_color(if active { p.primary } else { p.muted }),
        )
}

/// 分类筛选胶囊（浅主色底、主色描边与文字），用于和页内页签区分。
pub(crate) fn tonal_chip(
    p: &Palette,
    label: &str,
    active: bool,
    on_click: impl Fn(&gpui_kit::MouseDownEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    div()
        .px(px(10.))
        .py(px(4.))
        .rounded_full()
        .border_1()
        .flex_shrink_0()
        .cursor_pointer()
        .bg(if active { p.soft } else { Hsla::transparent_black() })
        .border_color(if active { p.primary.opacity(0.35) } else { Hsla::transparent_black() })
        .on_mouse_down(gpui_kit::MouseButton::Left, on_click)
        .child(
            Label::new(label.to_string())
                .text_size(px(TEXT_AUX))
                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .text_color(if active { p.soft_text } else { p.muted }),
        )
}

pub(crate) const DICT_GROUPS: &[(&str, &str, &[usize])] = &[
    ("客户与门店", "客户类别、客户等级、供应商类别、门店", &[0, 1, 2, 3]),
    ("仓储与配件", "仓库、配件分类、配件品牌、维修机型", &[4, 6, 7, 8]),
    ("规格与维修", "配件规格、维修项目类别、维修项目、维修进度", &[9, 10, 11, 12]),
    ("财务与通知", "收付款方式、收支项目、短信模板", &[5, 13, 14]),
];

/// 直接读取字典长度，避免每次渲染克隆全部名称（手机型号已有 2000+ 条）。
pub(crate) fn dict_count(d: &Dictionaries, sec: usize) -> usize {
    match sec {
        0 => d.customer_categories.len(),
        1 => d.customer_levels.len(),
        2 => d.supplier_categories.len(),
        3 => d.stores.len(),
        4 => d.warehouses.len(),
        5 => d.payment_methods.len(),
        6 => d.product_categories.len(),
        7 => d.product_brands.len(),
        8 => d.product_models.len(),
        9 => d.product_specifications.len(),
        10 => d.repair_project_categories.len(),
        11 => d.repair_projects.len(),
        12 => d.repair_progresses.len(),
        13 => d.income_expense_items.len(),
        14 => d.notification_templates.len(),
        15 => d.operation_logs.len(),
        _ => 0,
    }
}

/// 字典管理页的一行数据，供分类过滤、分页和工具栏编辑共用。
#[derive(Clone)]
pub(crate) struct DictRow {
    pub id: String,
    pub name: String,
    pub value: String,
    pub type_idx: usize,
    pub cells: Vec<String>,
    /// 维修项目所属分类的展示名；其他字典为空。
    pub category_name: String,
}

fn bump_category(cats: &mut Vec<(String, usize)>, name: &str) {
    if let Some(c) = cats.iter_mut().find(|(n, _)| n == name) {
        c.1 += 1;
    } else {
        cats.push((name.to_string(), 1));
    }
}

/// 左侧分类树：第一项固定为“所有”，后面按当前字典的业务分类统计。
/// `recent` 为本次刚创建并选中的分类/品牌名，会置顶方便用户看到。
pub(crate) fn dict_categories(
    sec: usize,
    d: &Dictionaries,
    recent: Option<&str>,
) -> Vec<(String, usize)> {
    let mut cats: Vec<(String, usize)> = Vec::new();
    match sec {
        8 => {
            let brands: HashMap<&str, &str> = d
                .product_model_brands
                .iter()
                .map(|(id, b)| (id.as_str(), b.as_str()))
                .collect();
            for (id, _) in &d.product_models {
                bump_category(&mut cats, brands.get(id.as_str()).copied().unwrap_or("其他"));
            }
            // 新建但还没有机型的品牌也要出现在导航里，否则无法选中它。
            for (_, brand) in &d.repair_model_brands {
                if !cats.iter().any(|(existing, _)| existing == brand) {
                    cats.push((brand.clone(), 0));
                }
            }
            // 新建但尚未使用的品牌优先显示，创建后自动选中时能立即看到。
            cats.sort_by_key(|(_, count)| if *count == 0 { 0 } else { 1 });
        }
        11 => {
            let cat_names: HashMap<&str, &str> = d
                .repair_project_categories
                .iter()
                .map(|(id, n)| (id.as_str(), n.as_str()))
                .collect();
            let meta: HashMap<&str, &str> = d
                .repair_project_meta
                .iter()
                .map(|(id, cat, _)| (id.as_str(), cat.as_str()))
                .collect();
            for (id, _, _) in &d.repair_projects {
                let cat_id = meta.get(id.as_str()).copied().unwrap_or("");
                bump_category(&mut cats, cat_names.get(cat_id).copied().unwrap_or("未分类"));
            }
            // 新建但还没有项目的分类也要出现在导航里，否则无法选中它。
            for (_, name) in &d.repair_project_categories {
                if !cats.iter().any(|(existing, _)| existing == name) {
                    cats.push((name.clone(), 0));
                }
            }
            // 新建但尚未使用的分类优先显示，创建后自动选中时能立即看到。
            cats.sort_by_key(|(_, count)| if *count == 0 { 0 } else { 1 });
        }
        13 => {
            for (_, _, t) in &d.income_expense_items {
                bump_category(&mut cats, match t.as_str() {
                    "income" => "收入",
                    "expense" => "支出",
                    _ => "通用",
                });
            }
        }
        _ => {}
    }
    if let Some(recent) = recent {
        if let Some(pos) = cats.iter().position(|(name, _)| name == recent) {
            if pos > 0 {
                let pinned = cats.remove(pos);
                cats.insert(0, pinned);
            }
        }
    }
    let total: usize = cats.iter().map(|(_, n)| *n).sum();
    let mut all = vec![("所有".to_string(), total)];
    all.extend(cats);
    all
}

fn make_dict_row(
    _sec: usize,
    id: String,
    name: String,
    value: String,
    type_idx: usize,
    cells: Vec<String>,
    category: &str,
    selected_category: &str,
    kw: &str,
) -> Option<DictRow> {
    if selected_category != "所有" && category != selected_category {
        return None;
    }
    if !kw.is_empty()
        && !name.to_lowercase().contains(kw)
        && !cells.iter().any(|c| c.to_lowercase().contains(kw))
    {
        return None;
    }
    Some(DictRow {
        id,
        name,
        value,
        type_idx,
        cells,
        category_name: category.to_string(),
    })
}

/// 按分类与关键词构造完整行集合，分页在渲染时再做切片。
pub(crate) fn dict_detail_rows(
    sec: usize,
    d: &Dictionaries,
    keyword: &str,
    category_idx: usize,
    categories: &[(String, usize)],
) -> Vec<DictRow> {
    let kw = keyword.trim().to_lowercase();
    let selected_category = categories
        .get(category_idx)
        .map(|(n, _)| n.as_str())
        .unwrap_or("所有");
    let mut rows = Vec::new();
    match sec {
        8 => {
            let brands: HashMap<&str, &str> = d
                .product_model_brands
                .iter()
                .map(|(id, b)| (id.as_str(), b.as_str()))
                .collect();
            for (id, name) in &d.product_models {
                let brand = brands.get(id.as_str()).copied().unwrap_or("其他");
                if let Some(row) = make_dict_row(
                    sec,
                    id.clone(),
                    name.clone(),
                    String::new(),
                    0,
                    vec![brand.to_string(), name.clone()],
                    brand,
                    selected_category,
                    &kw,
                ) {
                    rows.push(row);
                }
            }
        }
        11 => {
            let cat_names: HashMap<&str, &str> = d
                .repair_project_categories
                .iter()
                .map(|(id, n)| (id.as_str(), n.as_str()))
                .collect();
            let meta: HashMap<&str, (&str, &str)> = d
                .repair_project_meta
                .iter()
                .map(|(id, cat, plan)| (id.as_str(), (cat.as_str(), plan.as_str())))
                .collect();
            for (id, name, cost) in &d.repair_projects {
                let (cat_id, plan) = meta
                    .get(id.as_str())
                    .copied()
                    .unwrap_or(("", ""));
                let cat = cat_names.get(cat_id).copied().unwrap_or("未分类");
                let money = fmt_money(*cost);
                if let Some(row) = make_dict_row(
                    sec,
                    id.clone(),
                    name.clone(),
                    money.clone(),
                    0,
                    vec![cat.to_string(), name.clone(), plan.to_string(), money],
                    cat,
                    selected_category,
                    &kw,
                ) {
                    rows.push(row);
                }
            }
        }
        13 => {
            for (id, name, t) in &d.income_expense_items {
                let type_idx = match t.as_str() {
                    "income" => 0,
                    "expense" => 1,
                    _ => 2,
                };
                let label = match type_idx {
                    0 => "收入",
                    1 => "支出",
                    _ => "通用",
                };
                if let Some(row) = make_dict_row(
                    sec,
                    id.clone(),
                    name.clone(),
                    String::new(),
                    type_idx,
                    vec![name.clone(), label.to_string()],
                    label,
                    selected_category,
                    &kw,
                ) {
                    rows.push(row);
                }
            }
        }
        _ => {
            for (id, name, value, type_idx) in dict_section_rows(sec, d) {
                if let Some(row) = make_dict_row(
                    sec,
                    id,
                    name.clone(),
                    value,
                    type_idx,
                    vec![name],
                    "所有",
                    selected_category,
                    &kw,
                ) {
                    rows.push(row);
                }
            }
        }
    }
    rows
}

/// 只构造指定窗口内的行，同时返回匹配总数。
///
/// 维修机型已有 2000+ 条：分页和首页预览只需要当前窗口的行，
/// 不应在每次输入关键词或翻页时把全部记录克隆成 DictRow。
/// 其他字典数据量很小，继续复用 `dict_detail_rows`，保持原有字段顺序。
pub(crate) fn dict_detail_rows_window(
    sec: usize,
    d: &Dictionaries,
    keyword: &str,
    category_idx: usize,
    categories: &[(String, usize)],
    offset: usize,
    limit: usize,
) -> (usize, Vec<DictRow>) {
    if sec != 8 {
        let rows = dict_detail_rows(sec, d, keyword, category_idx, categories);
        let total = rows.len();
        let window = rows.into_iter().skip(offset).take(limit).collect();
        return (total, window);
    }

    let kw = keyword.trim().to_lowercase();
    let selected_category = categories
        .get(category_idx)
        .map(|(n, _)| n.as_str())
        .unwrap_or("所有");
    let brands: HashMap<&str, &str> = d
        .product_model_brands
        .iter()
        .map(|(id, b)| (id.as_str(), b.as_str()))
        .collect();
    let mut matched = 0usize;
    let mut rows = Vec::with_capacity(limit.min(256));
    for (id, name) in &d.product_models {
        let brand = brands.get(id.as_str()).copied().unwrap_or("其他");
        if selected_category != "所有" && brand != selected_category {
            continue;
        }
        if !kw.is_empty()
            && !name.to_lowercase().contains(&kw)
            && !brand.to_lowercase().contains(&kw)
        {
            continue;
        }
        let current = matched;
        matched += 1;
        if current < offset || rows.len() >= limit {
            continue;
        }
        rows.push(DictRow {
            id: id.clone(),
            name: name.clone(),
            value: String::new(),
            type_idx: 0,
            cells: vec![brand.to_string(), name.clone()],
            category_name: brand.to_string(),
        });
    }
    (matched, rows)
}

pub(crate) const DICT_ROW_H: f32 = 32.;
pub(crate) const DICT_HEADER_H: f32 = 34.;

fn dict_detail_cols(sec: usize) -> (&'static [&'static str], &'static [f32]) {
    match sec {
        8 => (&["序号", "类别", "名称", "操作"], &[50., 110., 260., 116.]),
        11 => (
            &["序号", "项目类别", "维修项目", "维修方案", "工时费", "操作"],
            &[50., 120., 180., 150., 90., 116.],
        ),
        13 => (&["序号", "收支项目", "类型", "操作"], &[50., 220., 90., 116.]),
        _ => (&["序号", "名称", "操作"], &[50., 260., 116.]),
    }
}

/// 表头固定在滚动区外，滚动时始终可见。
pub(crate) fn dict_detail_header(p: &Palette, sec: usize) -> AnyElement {
    let (headers, widths) = dict_detail_cols(sec);
    table_header(p, headers, widths).into_any_element()
}

/// 字典详情表：支持选中行、业务列与操作列；只接收当前页的行。
pub(crate) fn dict_detail_table(
    p: &Palette,
    sec: usize,
    rows: &[DictRow],
    selected_id: Option<&str>,
    cx: &mut gpui_kit::Context<App>,
) -> AnyElement {
    let (_, widths) = dict_detail_cols(sec);
    let table_width: f32 = widths.iter().sum::<f32>() + 20.0 + 8.0 * (widths.len() - 1) as f32;
    let mut body = v_flex().w(px(table_width)).min_w(px(table_width)).gap(px(1.));
    for (i, row) in rows.iter().enumerate() {
        let selected = selected_id == Some(row.id.as_str());
        let mut cells = vec![text_cell(p, (i + 1).to_string(), widths[0], p.muted)];
        for (j, val) in row.cells.iter().enumerate() {
            cells.push(text_cell(
                p,
                val.clone(),
                *widths.get(j + 1).unwrap_or(&0.),
                p.text,
            ));
        }
        cells.push(dict_action_cell(
            p,
            sec,
            &row.id,
            &row.name,
            &row.value,
            row.type_idx,
            cx,
        ));
        let id = row.id.clone();
        body = body.child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .h(px(DICT_ROW_H))
                .items_center()
                .rounded(px(8.))
                .bg(if selected { p.soft } else { p.surface })
                .border_b_1()
                .border_color(p.border.opacity(0.7))
                .cursor_pointer()
                .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(move |this, _, _, cx| {
                    this.dictionary.dict_selected_id = Some(id.clone());
                    cx.notify();
                }))
                .children(cells),
        );
    }
    if rows.is_empty() {
        body = body.child(placeholder(p, "暂无匹配数据"));
    }
    body.into_any_element()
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
                    let rp_category = if sec == 11 {
                        this.dictionary
                            .dicts
                            .repair_project_meta
                            .iter()
                            .find(|(pid, _, _)| pid == &edit_id)
                            .and_then(|(_, cat_id, _)| {
                                this.dictionary
                                    .dicts
                                    .repair_project_categories
                                    .iter()
                                    .find(|(id, _)| id == cat_id)
                                    .map(|(_, name)| name.clone())
                            })
                            .unwrap_or_default()
                    } else if sec == 8 {
                        this.dictionary
                            .dicts
                            .product_model_brands
                            .iter()
                            .find(|(pid, _)| pid == &edit_id)
                            .map(|(_, brand)| brand.clone())
                            .unwrap_or_else(|| "其他".to_string())
                    } else {
                        String::new()
                    };
                    this.dictionary.dict_add_section = sec;
                    this.dictionary.dict_edit_id = Some(edit_id.clone());
                    this.set_text("dict_name", &edit_name, window, cx);
                    this.set_text("dict_value", &edit_value, window, cx);
                    this.set_text("dict_new_cat", "", window, cx);
                    this.dictionary.dict_rp_category = rp_category;
                    this.dictionary.dict_rp_cat_open = false;
                    this.dictionary.dict_new_cat_open = false;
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

/// 字典分类页共用的行数据：(id, 名称, 编辑预填值, 类型序号)。
pub(crate) fn dict_section_rows(sec: usize, d: &Dictionaries) -> Vec<(String, String, String, usize)> {
    match sec {
        0 => d.customer_categories.iter().map(|(id, n)| (id.clone(), n.clone(), String::new(), 0)).collect(),
        1 => d.customer_levels.iter().map(|(id, n)| (id.clone(), n.clone(), String::new(), 0)).collect(),
        2 => d.supplier_categories.iter().map(|(id, n)| (id.clone(), n.clone(), String::new(), 0)).collect(),
        3 => d.stores.iter().map(|(id, n)| (id.clone(), n.clone(), String::new(), 0)).collect(),
        4 => d.warehouses.iter().map(|(id, n)| (id.clone(), n.clone(), String::new(), 0)).collect(),
        5 => d.payment_methods.iter().map(|(id, n)| (id.clone(), n.clone(), String::new(), 0)).collect(),
        6 => d.product_categories.iter().map(|(id, n)| (id.clone(), n.clone(), String::new(), 0)).collect(),
        7 => d.product_brands.iter().map(|(id, n)| (id.clone(), n.clone(), String::new(), 0)).collect(),
        8 => d.product_models.iter().map(|(id, n)| (id.clone(), n.clone(), String::new(), 0)).collect(),
        9 => d.product_specifications.iter().map(|(id, n)| (id.clone(), n.clone(), String::new(), 0)).collect(),
        10 => d.repair_project_categories.iter().map(|(id, n)| (id.clone(), n.clone(), String::new(), 0)).collect(),
        11 => d
            .repair_projects
            .iter()
            .map(|(id, n, cost)| (id.clone(), n.clone(), format!("{:.2}", *cost as f64 / 100.0), 0))
            .collect(),
        12 => d.repair_progresses.iter().map(|(id, n)| (id.clone(), n.clone(), String::new(), 0)).collect(),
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
    }
}

pub(crate) fn dict_section_table(
    p: &Palette,
    sec: usize,
    d: &Dictionaries,
    keyword: &str,
    max_rows: usize,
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
    if sec == 8 {
        // 维修机型全量有 2000+ 条，只渲染当前窗口，避免一次性创建数千行和按钮。
        body = body.child(table_header(
            p,
            &["序号", "名称", "操作"],
            &[60., 0., 116.],
        ));
        let kw = keyword.trim().to_lowercase();
        let total_rows = d.product_models.len();
        let mut matched_rows = 0usize;
        for (id, name) in &d.product_models {
            if !kw.is_empty() && !name.to_lowercase().contains(&kw) {
                continue;
            }
            matched_rows += 1;
            if matched_rows > max_rows {
                continue;
            }
            let cells = vec![
                text_cell(p, matched_rows.to_string(), 60., p.muted),
                text_cell(p, name.clone(), 0., p.text),
                dict_action_cell(p, sec, id, name, "", 0, cx),
            ];
            body = body.child(table_row(p, cells, false));
        }
        let shown_rows = matched_rows.min(max_rows);
        if shown_rows == 0 {
            body = body.child(placeholder(p, "暂无数据"));
        }
        if total_rows > max_rows || !kw.is_empty() {
            body = body.child(
                div().px(px(10.)).py(px(4.)).child(
                    Label::new(format!(
                        "共 {} 项，匹配 {} 项，当前显示前 {} 项；可用顶部搜索或「管理 →」查看全部",
                        total_rows, matched_rows, shown_rows
                    ))
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.muted),
                ),
            );
        }
        return body.into_any_element();
    }
    let mut rows = dict_section_rows(sec, d);
    let total_rows = rows.len();
    let kw = keyword.trim().to_lowercase();
    if !kw.is_empty() {
        rows.retain(|(_, n, _, _)| n.to_lowercase().contains(&kw));
    }
    let matched_rows = rows.len();
    rows.truncate(max_rows);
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
    if total_rows > max_rows || !kw.is_empty() {
        body = body.child(
            div().px(px(10.)).py(px(4.)).child(
                Label::new(format!(
                    "共 {} 项，匹配 {} 项，当前显示前 {} 项{}",
                    total_rows,
                    matched_rows,
                    rows.len(),
                    if matched_rows > rows.len() {
                        "；可用顶部搜索或「管理 →」查看全部"
                    } else {
                        ""
                    }
                ))
                .text_size(px(TEXT_MICRO))
                .text_color(p.muted),
            ),
        );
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
        8 => "维修机型",
        9 => "配件规格",
        10 => "维修项目类别",
        11 => "维修项目",
        12 => "维修进度",
        13 => "收支项目",
        14 => "短信模板",
        15 => "操作日志",
        16 => "维修机型品牌",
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
        .child(Label::new(label).text_size(px(TEXT_MICRO)).text_color(color))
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
        .child(Label::new(text).text_size(px(TEXT_AUX)).text_color(p.muted))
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
                        .child(Label::new("●").text_size(px(TEXT_MICRO)).text_color(color)),
                )
                .child(
                    Label::new(title)
                        .text_size(px(TEXT_AUX))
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
                .text_size(px(TEXT_MICRO))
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
    let mut axis = h_flex().w_full().gap(px(4.)).items_start();
    for (i, v) in values.iter().enumerate() {
        let h = (v / max * 108.0).max(2.0);
        let label = if i % step == 0 || i + 1 == values.len() {
            labels.get(i).cloned().unwrap_or_default()
        } else {
            String::new()
        };
        bars = bars.child(
            div()
                .flex_1()
                .min_w(px(0.))
                .h_full()
                .flex()
                .items_end()
                .justify_center()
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
        );
        // 日期单独放在柱状图下方，不受单根柱子宽度限制；空位保留列宽。
        axis = axis.child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .justify_center()
                .child(
                    div()
                        .whitespace_nowrap()
                        .flex_shrink_0()
                        .child(Label::new(label).text_size(px(TEXT_MICRO)).text_color(p.muted)),
                ),
        );
    }
    chart = chart.child(bars).child(axis);
    chart.child(
        h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(div().w(px(8.)).h(px(8.)).rounded(px(2.)).bg(color))
            .child(
                Label::new("营收（元）· 数据来自本地销售单")
                    .text_size(px(TEXT_AUX))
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
                .text_size(px(TEXT_AUX))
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
                        .text_size(px(TEXT_AUX))
                        .text_color(p.muted)
                        .flex_1()
                        .min_w(px(0.))
                        .truncate(),
                )
                .child(
                    Label::new(format!("{:.0}%", pct))
                        .text_size(px(TEXT_AUX))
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
            .text_size(px(TEXT_AUX))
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
        .text_size(px(TEXT_BODY))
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
                        .text_size(px(TEXT_AUX))
                        .text_color(p.text)
                        .truncate(),
                ),
        )
        .child(Label::new("▾").flex_shrink_0().text_size(px(TEXT_MICRO)).text_color(p.muted))
}

#[cfg(test)]
mod dict_window_tests {
    use crate::domain::Dictionaries;
    use crate::ui::shared::{
        dict_categories, dict_detail_rows, dict_detail_rows_window, DictRow, DICT_GROUPS,
    };

    fn sample_models() -> Dictionaries {
        let mut d = Dictionaries::default();
        for (id, brand, name) in [
            ("pm_m1", "Apple", "iPhone 15"),
            ("pm_m2", "Huawei", "Mate 60"),
            ("pm_m3", "Apple", "iPhone 16"),
            ("pm_m4", "Xiaomi", "Xiaomi 14"),
            ("pm_m5", "Huawei", "Pura 70"),
        ] {
            d.product_models
                .push((id.to_string(), format!("{} {}", brand, name)));
            d.product_model_brands
                .push((id.to_string(), brand.to_string()));
        }
        d
    }

    fn row_ids(rows: &[DictRow]) -> Vec<&str> {
        rows.iter().map(|r| r.id.as_str()).collect()
    }

    #[test]
    fn operation_logs_belong_to_settings_not_dictionary_groups() {
        assert!(DICT_GROUPS.iter().all(|(_, _, ids)| !ids.contains(&15)));
        assert_eq!(DICT_GROUPS.iter().map(|(_, _, ids)| ids.len()).sum::<usize>(), 15);
    }

    #[test]
    fn model_window_matches_full_rows_for_every_category_keyword_and_page() {
        let d = sample_models();
        let cats = dict_categories(8, &d, None);
        assert_eq!(cats[0], ("所有".to_string(), 5));
        for cat_idx in 0..cats.len() {
            for keyword in ["", "apple", "huawei", "16", "不存在"] {
                let full = dict_detail_rows(8, &d, keyword, cat_idx, &cats);
                for (offset, limit) in [(0, 0), (0, 2), (2, 2), (4, 5), (9, 3)] {
                    let (total, window) =
                        dict_detail_rows_window(8, &d, keyword, cat_idx, &cats, offset, limit);
                    let expected: Vec<&str> =
                        row_ids(&full).into_iter().skip(offset).take(limit).collect();
                    assert_eq!(total, full.len(), "total mismatch cat={cat_idx} kw={keyword}");
                    assert_eq!(row_ids(&window), expected);
                    for (got, want) in window.iter().zip(full.iter().skip(offset)) {
                        assert_eq!(got.name, want.name);
                        assert_eq!(got.cells, want.cells);
                        assert_eq!(got.category_name, want.category_name);
                    }
                }
            }
        }
    }
}
