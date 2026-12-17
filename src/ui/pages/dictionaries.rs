use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex, Icon, Sizable};
use gpui_kit::InteractiveElement;

use crate::ui::*;
use crate::ui::App;

impl App {
    // -- dictionaries -------------------------------------------------------

    /// 参考“左侧分类树 + 右侧分页表格 + 顶部工具栏”的字典管理布局。
    pub(crate) fn dictionary_detail_view(
        &mut self,
        _window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
        keyword: &str,
    ) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let sec = self.dictionary.dict_active.unwrap_or(0);
        if self.dictionary.dict_page_size == 0 {
            self.dictionary.dict_page_size = 100;
        }
        let page_size = self.dictionary.dict_page_size;
        let (categories, total, rows) = {
            let d = &self.dictionary.dicts;
            let recent = self
                .dictionary
                .dict_recent_category
                .as_ref()
                .filter(|(s, _)| *s == sec)
                .map(|(_, name)| name.as_str());
            let cats = dict_categories(sec, d, recent);
            let cat_idx = self.dictionary.dict_category.min(cats.len().saturating_sub(1));
            self.dictionary.dict_category = cat_idx;
            // 先取匹配总数（窗口为 0，不构造行），确定页码后再只构造当前页。
            let (total, _) = dict_detail_rows_window(sec, d, keyword, cat_idx, &cats, 0, 0);
            let pages = total.div_ceil(page_size).max(1);
            let page = self.dictionary.dict_page.min(pages - 1);
            self.dictionary.dict_page = page;
            let (_, rows) = dict_detail_rows_window(
                sec,
                d,
                keyword,
                cat_idx,
                &cats,
                page * page_size,
                page_size,
            );
            (cats, total, rows)
        };
        let total_pages = total.div_ceil(page_size).max(1);
        let page = self.dictionary.dict_page;
        let selected = self.dictionary.dict_selected_id.clone();

        let title_row = h_flex()
            .w_full()
            .items_center()
            .gap(px(10.))
            .child(
                Button::new("dict-detail-back")
                    .secondary()
                    .label("← 返回分组")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dictionary.dict_active = None;
                        cx.notify();
                    })),
            )
            .child(Label::new(dict_section_title(sec)).text_size(px(18.)).font_weight(FontWeight::BOLD).text_color(p.text))
            .child(Label::new(format!("共 {} 条", total)).text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(div().flex_1());
        let toolbar = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Button::new("dict-detail-add")
                    .success()
                    .small()
                    .label("＋ 新增")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.prepare_dict_add_form(sec, window, cx);
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .child(div().w(px(260.)).child(self.input_el("dict_kw")));
        let head = v_flex().w_full().gap(px(8.)).child(title_row).child(toolbar);

        let mut tree = v_flex().w_full().gap(px(1.));
        for (i, (name, count)) in categories.iter().enumerate() {
            tree = tree.child(
                div()
                    .w_full()
                    .px(px(8.))
                    .h(px(DICT_ROW_H))
                    .items_center()
                    .rounded(px(6.))
                    .bg(if i == self.dictionary.dict_category { p.soft } else { p.surface })
                    .cursor_pointer()
                    .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(move |this, _, _, cx| {
                        this.dictionary.dict_category = i;
                        this.dictionary.dict_page = 0;
                        this.dictionary.dict_selected_id = None;
                        cx.notify();
                    }))
                    .child(
                        Label::new(format!("{} ({})", name, count))
                            .text_size(px(TEXT_MICRO))
                            .text_color(if i == self.dictionary.dict_category { p.primary } else { p.text })
                            .truncate(),
                    ),
            );
        }

        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(Label::new(format!("共 {} 条记录", total)).text_size(px(TEXT_MICRO)).text_color(p.muted))
            .child(div().flex_1())
            .child(Button::new("dict-page-first").ghost().small().label("首页").on_click(cx.listener(|this, _, _, cx| {
                this.dictionary.dict_page = 0;
                cx.notify();
            })))
            .child(Button::new("dict-page-prev").ghost().small().label("上页").on_click(cx.listener(|this, _, _, cx| {
                this.dictionary.dict_page = this.dictionary.dict_page.saturating_sub(1);
                cx.notify();
            })))
            .child(Button::new("dict-page-next").ghost().small().label("下页").on_click(cx.listener(move |this, _, _, cx| {
                this.dictionary.dict_page = (this.dictionary.dict_page + 1).min(total_pages - 1);
                cx.notify();
            })))
            .child(Button::new("dict-page-last").ghost().small().label("末页").on_click(cx.listener(move |this, _, _, cx| {
                this.dictionary.dict_page = total_pages - 1;
                cx.notify();
            })))
            .child(cycle_button(&p, format!("每页 {} 条", page_size), cx.listener(|this, _, _, cx| {
                this.dictionary.dict_page_size = match this.dictionary.dict_page_size {
                    50 => 100,
                    100 => 200,
                    _ => 50,
                };
                this.dictionary.dict_page = 0;
                cx.notify();
            })))
            .child(Label::new(format!("第 {}/{} 页", page + 1, total_pages)).text_size(px(TEXT_MICRO)).text_color(p.muted));

        v_flex()
            .w_full()
            .h_full()
            .gap(px(12.))
            .child(head)
            .child(
                h_flex()
                    .w_full()
                    .flex_1()
                    .min_h(px(0.))
                    .items_stretch()
                    .gap(px(12.))
                    .child(
                        v_flex()
                            .w(px(160.))
                            .flex_shrink_0()
                            .rounded(px(14.))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .p(px(12.))
                            .gap(px(1.))
                            .child(
                                div()
                                    .w_full()
                                    .h(px(DICT_HEADER_H))
                                    .items_center()
                                    .child(
                                        Label::new("分类")
                                            .text_size(px(TEXT_MICRO))
                                            .text_color(p.muted),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .flex_1()
                                    .min_h(px(0.))
                                    .overflow_scrollbar()
                                    .child(tree),
                            ),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .rounded(px(14.))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .p(px(12.))
                            .gap(px(8.))
                            .child(dict_detail_header(&p, sec))
                            .child(
                                div()
                                    .w_full()
                                    .flex_1()
                                    .min_h(px(0.))
                                    .overflow_scrollbar()
                                    .child(dict_detail_table(&p, sec, &rows, selected.as_deref(), cx)),
                            )
                            .child(footer),
                    ),
            )
            .into_any_element()
    }

    pub(crate) fn dictionary_view(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        if self.dictionary.dict_kw_sub.is_none() {
            if let Some(state) = self.inputs.get("dict_kw").cloned() {
                let sub = cx.subscribe(&state, |_this: &mut App, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        cx.notify();
                    }
                });
                self.dictionary.dict_kw_sub = Some(sub);
            }
        }
        let kw = self.text("dict_kw", cx);
        if self.dictionary.dict_active.is_some() {
            return self.dictionary_detail_view(window, cx, &kw).into_any_element();
        }
        let p = Palette::new(self.dark);
        let d = &self.dictionary.dicts;

        if let Some(group_idx) = self.dictionary.dict_section {
            if group_idx >= DICT_GROUPS.len() {
                return v_flex().into_any_element();
            }
            let (group_title, group_sub, sec_ids) = DICT_GROUPS[group_idx];
            let total: usize = sec_ids.iter().map(|s| dict_count(d, *s)).sum();
            let back_label = if self.dictionary.dict_all {
                "← 全部字典"
            } else {
                "← 返回基础资料"
            };
            let head = h_flex()
                .w_full()
                .items_center()
                .gap(px(12.))
                .child(
                    Button::new("dict-back")
                        .secondary()
                        .label(back_label)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dictionary.dict_section = None;
                            cx.notify();
                        })),
                )
                .child(page_title(
                    &p,
                    group_title,
                    &format!("{} · 共 {} 项（搜索框可过滤下方表格）", group_sub, total),
                ))
                .child(div().flex_1())
                .child(div().w(px(240.)).child(self.input_el("dict_kw")));

            let mut content = v_flex().w_full().gap(px(16.));
            for sec in sec_ids.iter().copied() {
                let sec_title = dict_section_title(sec);
                let count = dict_count(d, sec);
                let mut sec_head = h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        Label::new(sec_title)
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new(format!("{} 项", count))
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.muted),
                    )
                    .child(div().flex_1());
                if sec != 15 {
                    sec_head = sec_head
                        .child(
                            Button::new(format!("dict-manage-{}", sec))
                                .primary()
                                .small()
                                .label("管理 →")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.dictionary.dict_active = Some(sec);
                                    this.dictionary.dict_category = 0;
                                    this.dictionary.dict_page = 0;
                                    this.dictionary.dict_selected_id = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                        Button::new(format!("dict-add-{}", sec))
                            .success()
                            .small()
                            .label("＋ 添加")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.prepare_dict_add_form(sec, window, cx);
                                cx.notify();
                            })),
                    );
                }
                // 分组页是预览：每区只渲染前 200 条，避免一次性创建数千行导致卡顿；
                // 搜索与「管理 →」分页仍可访问全部数据。
                let table = dict_section_table(&p, sec, d, &kw, 200, cx);
                content = content.child(
                    card_frame(&p)
                        .w_full()
                        .child(sec_head)
                        .child(table_scroll(table)),
                );
            }

            return v_flex()
                .w_full()
                .gap(px(16.))
                .child(head)
                .child(content)
                .into_any_element();
        }

        if self.dictionary.dict_all {
            return self.dictionary_groups_overview(cx).into_any_element();
        }

        let head = h_flex()
            .w_full()
            .items_center()
            .gap(px(SPACE_2))
            .child(page_title(&p, "基础资料", "选择要维护的资料分类"))
            .child(div().flex_1())
            .child(
                Button::new("dict-all")
                    .ghost()
                    .small()
                    .label("全部字典 →")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.dictionary.dict_section = None;
                        this.dictionary.dict_active = None;
                        this.dictionary.dict_all = true;
                        this.dictionary.dict_category = 0;
                        this.dictionary.dict_page = 0;
                        this.dictionary.dict_selected_id = None;
                        this.set_text("dict_kw", "", window, cx);
                        cx.notify();
                    })),
            );

        // 两列大图标入口：点击后在同一类资料的管理对话框内完成增删改查。
        let tiles = [
            (DictHub::Dict(11), "维修项目", "维修项目 / 新增 / 修改 / 删除", "wrench", p.warning),
            (DictHub::Dict(8), "维修机型", "维修机型资料 / 新增 / 修改 / 删除", "notebook-tabs", p.primary),
            (DictHub::Suppliers, "供应商", "供应商资料 / 新增 / 修改 / 删除", "contact-round", p.success),
            (DictHub::Customers, "客户", "客户资料 / 新增 / 修改 / 删除", "user-round", p.warning),
            (DictHub::Dict(13), "收支项目", "日常收支项目 / 新增 / 修改 / 删除", "receipt-text", p.warning),
            (DictHub::FundsAccount, "资金账户", "收付款方式 / 新增 / 修改 / 删除", "wallet-cards", p.cyan),
            (DictHub::Dict(4), "仓库", "仓库管理 / 新增 / 修改 / 删除", "warehouse", p.success),
            (DictHub::Dict(3), "门店", "门店管理 / 新增 / 修改 / 删除", "store", p.warning),
            (DictHub::Dict(14), "短信模板", "系统短信通知发送模板", "message-square-text", p.primary),
        ];
        let mut grid = v_flex().w_full().gap(px(SPACE_1));
        for chunk in tiles.chunks(2) {
            let mut row = h_flex().w_full().items_stretch().gap(px(SPACE_6));
            for &(hub, title, subtitle, icon_name, color) in chunk {
                row = row.child(
                    h_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .items_center()
                        .gap(px(SPACE_4))
                        .px(px(SPACE_4))
                        .py(px(SPACE_4))
                        .rounded(px(RADIUS_CARD))
                        .cursor_pointer()
                        .hover(|style| style.bg(p.soft.opacity(0.45)))
                        .on_mouse_down(
                            gpui_kit::MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                // 弹窗打开时（包括叠在弹窗上的表单/确认框）不切换底层分类。
                                if this.dictionary.dict_hub.is_some() {
                                    return;
                                }
                                this.dictionary.dict_hub = Some(hub);
                                this.dictionary.dict_all = false;
                                this.dictionary.dict_category = 0;
                                this.dictionary.dict_page = 0;
                                this.dictionary.dict_selected_id = None;
                                this.set_text("dict_kw", "", window, cx);
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .w(px(52.))
                                .h(px(52.))
                                .flex()
                                .flex_shrink_0()
                                .items_center()
                                .justify_center()
                                .child(
                                    Icon::default()
                                        .path(format!("icons/{}.svg", icon_name))
                                        .with_size(px(38.))
                                        .text_color(color),
                                ),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w(px(0.))
                                .gap(px(SPACE_1))
                                .child(
                                    Label::new(title)
                                        .text_size(px(TEXT_CARD_TITLE))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text),
                                )
                                .child(
                                    Label::new(subtitle)
                                        .text_size(px(TEXT_AUX))
                                        .text_color(p.muted)
                                        .truncate(),
                                ),
                        ),
                );
            }
            if chunk.len() == 1 {
                row = row.child(div().flex_1().min_w(px(0.)));
            }
            grid = grid.child(row);
        }

        v_flex()
            .w_full()
            .gap(px(SPACE_4))
            .child(head)
            .child(
                card_frame(&p)
                    .w_full()
                    .p(px(20.))
                    .gap(px(SPACE_2))
                    .child(grid),
            )
            .into_any_element()
    }

    /// “全部字典”分组总览：一次展示全部分组和各分区数量，点击分组后进入对应的明细管理页。
    fn dictionary_groups_overview(
        &self,
        cx: &mut gpui_kit::Context<Self>,
    ) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let d = &self.dictionary.dicts;
        let group_count = DICT_GROUPS.len();
        let section_count: usize = DICT_GROUPS.iter().map(|(_, _, ids)| ids.len()).sum();
        let total: usize = DICT_GROUPS
            .iter()
            .flat_map(|(_, _, ids)| ids.iter())
            .map(|sec| dict_count(d, *sec))
            .sum();
        let head = h_flex()
            .w_full()
            .items_center()
            .gap(px(SPACE_2))
            .child(page_title(
                &p,
                "全部字典",
                &format!(
                    "共 {} 个分组 · {} 类资料 · {} 项数据",
                    group_count, section_count, total
                ),
            ))
            .child(div().flex_1())
            .child(
                Button::new("dict-all-back")
                    .secondary()
                    .small()
                    .label("← 返回基础资料")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dictionary.dict_all = false;
                        this.dictionary.dict_section = None;
                        cx.notify();
                    })),
            );

        let mut grid = v_flex().w_full().gap(px(SPACE_4));
        for chunk_start in (0..DICT_GROUPS.len()).step_by(2) {
            let end = (chunk_start + 2).min(DICT_GROUPS.len());
            let mut row = h_flex().w_full().items_stretch().gap(px(SPACE_4));
            for (gi, (title, sub, sec_ids)) in DICT_GROUPS
                .iter()
                .enumerate()
                .skip(chunk_start)
                .take(end - chunk_start)
            {
                let group_total: usize = sec_ids.iter().map(|s| dict_count(d, *s)).sum();
                let mut preview = v_flex().w_full().gap(px(SPACE_2));
                for sec in sec_ids.iter().copied() {
                    preview = preview.child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(SPACE_2))
                            .child(
                                Label::new(dict_section_title(sec))
                                    .text_size(px(TEXT_BODY))
                                    .text_color(p.muted)
                                    .flex_1()
                                    .min_w(px(0.))
                                    .truncate(),
                            )
                            .child(
                                Label::new(format!("{} 项", dict_count(d, sec)))
                                    .text_size(px(TEXT_MICRO))
                                    .text_color(p.muted),
                            ),
                    );
                }
                let card = card_frame(&p)
                    .flex_1()
                    .min_w(px(0.))
                    .cursor_pointer()
                    .hover(|style| {
                        style
                            .border_color(p.primary.opacity(0.35))
                            .bg(p.soft.opacity(0.25))
                    })
                    .on_mouse_down(
                        gpui_kit::MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.dictionary.dict_section = Some(gi);
                            this.dictionary.dict_page = 0;
                            cx.notify();
                        }),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(SPACE_2))
                            .child(
                                Label::new(*title)
                                    .text_size(px(TEXT_CARD_TITLE))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .flex_1()
                                    .min_w(px(0.))
                                    .truncate(),
                            )
                            .child(
                                Label::new(format!("{} 项", group_total))
                                    .text_size(px(TEXT_AUX))
                                    .text_color(p.muted),
                            )
                            .child(
                                Label::new("→")
                                    .text_size(px(TEXT_BODY))
                                    .text_color(p.primary),
                            ),
                    )
                    .child(
                        Label::new(*sub)
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.muted),
                    )
                    .child(div().w_full().h(px(1.)).bg(p.border.opacity(0.7)))
                    .child(preview);
                row = row.child(card);
            }
            if chunk_start + 2 > DICT_GROUPS.len() {
                row = row.child(div().flex_1().min_w(px(0.)));
            }
            grid = grid.child(row);
        }

        v_flex()
            .w_full()
            .gap(px(SPACE_4))
            .child(head)
            .child(grid)
            .into_any_element()
    }
}
