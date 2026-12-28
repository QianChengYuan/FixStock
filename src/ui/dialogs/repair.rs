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
    pub(crate) fn repair_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        // dynamic fields
        self.ensure_input("rep_customer", "请输入客户姓名", "", false, window, cx);
        self.ensure_input("rep_phone", "手机号 / 座机", "", false, window, cx);
        self.ensure_input("rep_imei", "请输入 IMEI", "", false, window, cx);
        self.ensure_input("rep_fault", "请描述故障现象与客户诉求", "", false, window, cx);

        let steps = ["客户信息", "设备与故障", "费用确认"];
        let mut step_row = h_flex().w_full().items_center().gap(px(8.));
        for (i, label) in steps.iter().enumerate() {
            let active = self.repair.repair_step == i;
            let done = self.repair.repair_step > i;
            let tone = if active || done { p.primary } else { p.muted };
            let mark = if done { "✓".to_string() } else { (i + 1).to_string() };
            step_row = step_row
                .child(
                    h_flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .w(px(24.))
                                .h(px(24.))
                                .rounded_full()
                                .bg(if active || done { p.primary } else { p.soft })
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(Label::new(mark).text_size(px(TEXT_MICRO)).text_color(if active || done {
                                    p.on_accent
                                } else {
                                    tone
                                })),
                        )
                        .child(
                            Label::new(*label)
                                .text_size(px(TEXT_AUX))
                                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                .text_color(if active { p.primary } else if done { p.text } else { p.muted }),
                        ),
                );
            if i < steps.len() - 1 {
                step_row = step_row.child(
                    div()
                        .flex_1()
                        .min_w(px(24.))
                        .h(px(2.))
                        .bg(if done { p.primary } else { p.border }),
                );
            }
        }

        let mut body = v_flex().gap(px(12.));
        body = body.child(step_row);
        match self.repair.repair_step {
            0 => {
                let ctype = self.repair.repair_customer_type.clone();
                let channel = self.repair.repair_channel.clone();
                body = body.child(
                    h_flex()
                        .w_full()
                        .gap(px(16.))
                        .child(
                            v_flex()
                                .flex_1()
                                .gap(px(10.))
                                .child(
                                    h_flex()
                                        .w_full()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            Label::new("客户姓名")
                                                .text_size(px(TEXT_AUX))
                                                .text_color(p.muted),
                                        )
                                        .child(
                                            Button::new("repair-pick-customer")
                                                .secondary()
                                                .small()
                                                .label("从已有客户选择")
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.ensure_input(
                                                        "rep_cust_kw",
                                                        "搜索客户姓名 / 电话 / 联系人",
                                                        "",
                                                        false,
                                                        window,
                                                        cx,
                                                    );
                                                    this.set_text("rep_cust_kw", "", window, cx);
                                                    if let Some(state) =
                                                        this.inputs.get("rep_cust_kw").cloned()
                                                    {
                                                        let sub = cx.subscribe(
                                                            &state,
                                                            |_this: &mut App,
                                                                 _,
                                                                 event: &InputEvent,
                                                                 cx| {
                                                                if matches!(
                                                                    event,
                                                                    InputEvent::Change
                                                                ) {
                                                                    cx.notify();
                                                                }
                                                            },
                                                        );
                                                        this.repair.repair_cust_pick_sub = Some(sub);
                                                    }
                                                    this.repair.show_repair_customer_picker = true;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(self.input_el("rep_customer"))
                                .child(Label::new("联系电话").text_size(px(TEXT_AUX)).text_color(p.muted))
                                .child(self.input_el("rep_phone")),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .gap(px(10.))
                                .child(Label::new("客户类型").text_size(px(TEXT_AUX)).text_color(p.muted))
                                .child(cycle_button(&p, ctype, cx.listener(|this, _, _, cx| {
                                    let opts = ["个人", "企业", "老客户"];
                                    let cur = this.repair.repair_customer_type.clone();
                                    this.repair.repair_customer_type = match opts.iter().position(|x| *x == cur) {
                                        Some(i) if i + 1 < opts.len() => opts[i + 1].into(),
                                        _ => opts[0].into(),
                                    };
                                    cx.notify();
                                })))
                                .child(Label::new("送修渠道").text_size(px(TEXT_AUX)).text_color(p.muted))
                                .child(cycle_button(&p, channel, cx.listener(|this, _, _, cx| {
                                    let opts = ["到店", "预约", "线上"];
                                    let cur = this.repair.repair_channel.clone();
                                    this.repair.repair_channel = match opts.iter().position(|x| *x == cur) {
                                        Some(i) if i + 1 < opts.len() => opts[i + 1].into(),
                                        _ => opts[0].into(),
                                    };
                                    cx.notify();
                                }))),
                        ),
                );
            }
            1 => {
                let model = self
                    .data.models
                    .get(self.repair.repair_form_model_idx)
                    .map(|m| format!("{} {}", m.brand, m.name))
                    .unwrap_or_else(|| "请选择机型".into());
                let idx = self.repair.repair_form_model_idx;
                let models_len = self.data.models.len();
                body = body
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(
                                Label::new("手机品牌 / 机型")
                                    .text_size(px(TEXT_AUX))
                                    .text_color(p.muted),
                            )
                            .child(
                                Button::new("repair-pick-device")
                                    .secondary()
                                    .small()
                                    .label("从已有设备选择")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.send(Task::ListDictionaries);
                                        this.ensure_input(
                                            "rep_dev_kw",
                                            "搜索维修机型",
                                            "",
                                            false,
                                            window,
                                            cx,
                                        );
                                        this.set_text("rep_dev_kw", "", window, cx);
                                        if let Some(state) = this.inputs.get("rep_dev_kw").cloned()
                                        {
                                            let sub = cx.subscribe(
                                                &state,
                                                |_this: &mut App,
                                                     _,
                                                     event: &InputEvent,
                                                     cx| {
                                                    if matches!(event, InputEvent::Change) {
                                                        cx.notify();
                                                    }
                                                },
                                            );
                                            this.repair.repair_dev_pick_sub = Some(sub);
                                        }
                                        this.repair.show_repair_device_picker = true;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(cycle_button(&p, model, cx.listener(move |this, _, _, cx| {
                        if models_len > 0 {
                            this.repair.repair_form_model_idx = (idx + 1) % models_len;
                        }
                        cx.notify();
                    })))
                    .child(Label::new("IMEI / 序列号").text_size(px(TEXT_AUX)).text_color(p.muted))
                    .child(div().w_full().child(self.input_el("rep_imei")))
                    .child(Label::new("故障描述").text_size(px(TEXT_AUX)).text_color(p.muted))
                    .child(div().w_full().child(self.input_el("rep_fault")))
                    .child(placeholder(&p, "＋ 点击上传故障照片（本地演示）"));
            }
            _ => {
                let model = self
                    .data.models
                    .get(self.repair.repair_form_model_idx)
                    .map(|m| format!("{} {}", m.brand, m.name))
                    .unwrap_or_else(|| "未选择".into());
                body = body
                    .child(Label::new("请确认送修信息").text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text));
                let pairs = [
                    ("客户", self.text("rep_customer", cx)),
                    ("电话", self.text("rep_phone", cx)),
                    ("机型", model),
                    ("IMEI", self.text("rep_imei", cx)),
                    ("故障", self.text("rep_fault", cx)),
                ];
                for (label, value) in pairs {
                    body = body.child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(10.))
                            .child(Label::new(label).text_size(px(TEXT_AUX)).text_color(p.muted).w(px(60.)))
                            .child(
                                Label::new(value)
                                    .text_size(px(TEXT_AUX))
                                    .text_color(p.text)
                                    .flex_1()
                                    .min_w(px(0.))
                                    .truncate(),
                            ),
                    );
                }
                body = body.child(
                    Label::new("工单创建后进入待检测状态，费用将在检测报价环节确认。")
                        .text_size(px(TEXT_MICRO))
                        .text_color(p.muted),
                );
            }
        }

        let step = self.repair.repair_step;
        let mut footer = h_flex().w_full().items_center().gap(px(8.));
        footer = footer.child(
            Button::new("clear-repair")
                .ghost()
                .label("清空重填")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.reset_repair_form(window, cx);
                    cx.notify();
                })),
        );
        footer = footer.child(div().flex_1());
        if step > 0 {
            footer = footer.child(
                Button::new("prev-step")
                    .secondary()
                    .label("上一步")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.repair_step = this.repair.repair_step.saturating_sub(1);
                        cx.notify();
                    })),
            );
        }
        footer = footer.child(
            Button::new("cancel-repair")
                .secondary()
                .label("取消")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.repair.show_repair = false;
                    this.repair.show_repair_customer_picker = false;
                    this.repair.show_repair_device_picker = false;
                    cx.notify();
                })),
        );
        if step < 2 {
            let next_label = ["下一步", "下一步", "下一步"][step];
            footer = footer.child(
                Button::new("next-step")
                    .primary()
                    .label(next_label)
                    .on_click(cx.listener(|this, _, _, cx| {
                        match this.repair.repair_step {
                            0 => {
                                if this.text("rep_customer", cx).trim().is_empty()
                                    || this.text("rep_phone", cx).trim().is_empty()
                                {
                                    this.toast.error("客户姓名与联系电话必填");
                                    cx.notify();
                                    return;
                                }
                            }
                            1 => {
                                if this.data.models.get(this.repair.repair_form_model_idx).is_none() {
                                    this.toast.error("请选择机型");
                                    cx.notify();
                                    return;
                                }
                                if this.text("rep_fault", cx).trim().is_empty() {
                                    this.toast.error("请填写故障描述");
                                    cx.notify();
                                    return;
                                }
                            }
                            _ => {}
                        }
                        this.repair.repair_step = (this.repair.repair_step + 1).min(2);
                        cx.notify();
                    })),
            );
        } else {
            footer = footer.child(
                Button::new("create-repair")
                    .primary()
                    .label("创建工单")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let customer_name = this.text("rep_customer", cx).trim().to_string();
                        let phone = this.text("rep_phone", cx).trim().to_string();
                        let fault_desc = this.text("rep_fault", cx).trim().to_string();
                        let imei = this.text("rep_imei", cx).trim().to_string();
                        if customer_name.is_empty() || phone.is_empty() || fault_desc.is_empty() {
                            this.toast.error("客户、手机号与故障描述必填");
                            cx.notify();
                            return;
                        }
                        let model = this.data.models.get(this.repair.repair_form_model_idx).cloned();
                        if let (Some(auth), Some(m)) = (this.session.auth.clone(), model) {
                            let draft = RepairDraft {
                                customer_name,
                                phone,
                                model_id: m.id,
                                imei,
                                fault_desc,
                            };
                            this.send(Task::CreateRepair { auth, draft });
                            this.repair.show_repair = false;
                        } else {
                            this.toast.error("请选择机型后再创建工单");
                        }
                        cx.notify();
                    })),
            );
        }
        self.modal_frame(cx, "新建维修单", "登记送修信息 · 生成工单号", body, footer)
            .into_any_element()
    }

    pub(crate) fn repair_customer_picker_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input("rep_cust_kw", "搜索客户姓名 / 电话 / 联系人", "", false, window, cx);
        let kw = self.text("rep_cust_kw", cx).trim().to_lowercase();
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
        let total = self.data.customers.len();
        let empty = customers.is_empty();
        let mut list = v_flex().w_full().gap(px(2.));
        for c in customers {
            let name = c.name.clone();
            let phone = c.phone.clone();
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
                    .bg(p.surface)
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            this.set_text("rep_customer", &name, window, cx);
                            if !phone.trim().is_empty() {
                                this.set_text("rep_phone", &phone, window, cx);
                            }
                            this.repair.show_repair_customer_picker = false;
                            cx.notify();
                        }),
                    )
                    .child(
                        div().w(px(14.)).child(
                            Label::new("＋")
                                .text_size(px(TEXT_AUX))
                                .text_color(p.muted),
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
                                    .text_color(p.text)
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
            let msg = if total == 0 {
                "暂无客户，可到「客户管理」新增客户"
            } else {
                "暂无匹配客户，可调整关键词或到「客户管理」新增客户"
            };
            list = list.child(
                div().px(px(10.)).py(px(14.)).child(
                    Label::new(msg).text_size(px(TEXT_AUX)).text_color(p.muted),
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
                        Label::new("选择已有客户")
                            .text_size(px(TEXT_MODAL_TITLE))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("按姓名、电话或联系人搜索，点击后自动填入客户姓名与联系电话")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("repair-cust-picker-close")
                    .ghost()
                    .label("×")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.show_repair_customer_picker = false;
                        cx.notify();
                    })),
            );
        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new(format!("共 {} 位客户", total))
                    .text_size(px(TEXT_AUX))
                    .text_color(p.muted),
            )
            .child(div().flex_1())
            .child(
                Button::new("repair-cust-picker-done")
                    .secondary()
                    .label("返回工单")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.show_repair_customer_picker = false;
                        cx.notify();
                    })),
            );
        dialog_card(&p, 520., 600.)
            .child(header)
            .child(div().w_full().child(self.input_el("rep_cust_kw")))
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

    pub(crate) fn repair_device_picker_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input("rep_dev_kw", "搜索维修机型", "", false, window, cx);
        let kw = self.text("rep_dev_kw", cx).trim().to_lowercase();
        // 机型字典已有 2000+ 条：只收集当前要渲染的前 200 条，
        // 其余记录只计数、不克隆，也无需为全部机型建三份索引。
        const PICKER_LIMIT: usize = 200;
        let total = self.dictionary.dicts.product_models.len();
        let current_idx = self.repair.repair_form_model_idx;
        let (current_full, current_short, current_id) = match self.data.models.get(current_idx) {
            Some(m) => (
                format!("{} {}", m.brand.trim(), m.name.trim())
                    .trim()
                    .to_lowercase(),
                m.name.trim().to_lowercase(),
                m.id.trim().to_lowercase(),
            ),
            None => (String::new(), String::new(), String::new()),
        };
        let mut matched_total = 0usize;
        let mut models: Vec<String> = Vec::with_capacity(PICKER_LIMIT);
        for (_, model_name) in &self.dictionary.dicts.product_models {
            if !kw.is_empty() && !model_name.to_lowercase().contains(&kw) {
                continue;
            }
            matched_total += 1;
            if models.len() < PICKER_LIMIT {
                models.push(model_name.trim().to_string());
            }
        }
        let shown_count = models.len();
        let empty = models.is_empty();
        let mut list = v_flex().w_full().gap(px(2.));
        for display in models {
            let key = display.to_lowercase();
            let selected = !key.is_empty()
                && (key == current_full || key == current_short || key == current_id);
            let picked = display.clone();
            list = list.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(8.))
                    .bg(if selected { p.soft } else { p.surface })
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if this.find_model_idx(&picked).is_none() {
                                this.send(Task::EnsureModel {
                                    name: picked.clone(),
                                });
                            }
                            if let Some(found) = this.find_model_idx(&picked) {
                                this.repair.repair_form_model_idx = found;
                            } else {
                                this.toast.error("未能带入该维修机型，请到「基础资料 → 维修机型」重新维护");
                            }
                            this.repair.show_repair_device_picker = false;
                            cx.notify();
                        }),
                    )
                    .child(
                        div().w(px(14.)).child(
                            Label::new(if selected { "✓" } else { "＋" })
                                .text_size(px(TEXT_AUX))
                                .text_color(if selected { p.primary } else { p.muted }),
                        ),
                    )
                    .child(
                        Label::new(display)
                            .text_size(px(TEXT_AUX))
                            .text_color(if selected { p.primary } else { p.text })
                            .flex_1()
                            .min_w(px(0.))
                            .truncate(),
                    )
                    .child(
                        Label::new("维修机型")
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.muted),
                    ),
            );
        }
        if empty {
            let msg = if total == 0 {
                "暂无维修机型，可先到「基础资料 → 维修机型」维护"
            } else {
                "暂无匹配维修机型，可调整关键词或到「基础资料 → 维修机型」维护"
            };
            list = list.child(
                div().px(px(10.)).py(px(14.)).child(
                    Label::new(msg).text_size(px(TEXT_AUX)).text_color(p.muted),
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
                        Label::new("选择已有维修机型")
                            .text_size(px(TEXT_MODAL_TITLE))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("列表来自「基础资料 → 维修机型」，点击后填入维修单机型")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("repair-dev-picker-close")
                    .ghost()
                    .label("×")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.show_repair_device_picker = false;
                        cx.notify();
                    })),
            );
        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new(format!(
                    "共 {} 个维修机型，匹配 {} 个，显示 {} 个{}",
                    total,
                    matched_total,
                    shown_count,
                    if kw.is_empty() { "（可输入关键词筛选）" } else { "" }
                ))
                    .text_size(px(TEXT_AUX))
                    .text_color(p.muted),
            )
            .child(div().flex_1())
            .child(
                Button::new("repair-dev-picker-done")
                    .secondary()
                    .label("返回工单")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.show_repair_device_picker = false;
                        cx.notify();
                    })),
            );
        dialog_card(&p, 560., 600.)
            .child(header)
            .child(div().w_full().child(self.input_el("rep_dev_kw")))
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

    pub(crate) fn part_dialog(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        let p = Palette::new(self.dark);
        let is_new = self.inventory.part_form_id.is_none();
        let field_row = |label: &str, control: AnyElement| -> AnyElement {
            h_flex()
                .w_full()
                .items_center()
                .gap(px(10.))
                .child(Label::new(label).text_size(px(TEXT_AUX)).text_color(p.muted).w(px(90.)))
                .child(div().flex_1().min_w(px(0.)).child(control))
                .into_any_element()
        };
        let mut body = v_flex().w_full().gap(px(10.));

        // SKU：新建自动生成，编辑仅只读展示
        let sku_text = if is_new {
            "保存后自动生成".to_string()
        } else {
            let s = self.text("part_sku", cx);
            if s.trim().is_empty() { "—".to_string() } else { s }
        };
        let sku_box = div()
            .w_full()
            .px(px(10.))
            .py(px(6.))
            .rounded(px(8.))
            .bg(p.bg)
            .border_1()
            .border_color(p.border)
            .child(
                Label::new(sku_text)
                    .text_size(px(TEXT_AUX))
                    .text_color(if is_new { p.muted } else { p.text }),
            )
            .into_any_element();
        body = body.child(field_row("SKU", sku_box));
        body = body.child(field_row("名称", self.input_el("part_name")));
        let barcode_control = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(div().flex_1().min_w(px(0.)).child(self.input_el("part_barcode")))
            .child(
                Button::new("part-barcode-gen")
                    .secondary()
                    .label("生成")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let code = generate_barcode();
                        this.set_text("part_barcode", &code, window, cx);
                        cx.notify();
                    })),
            )
            .into_any_element();
        body = body.child(field_row("条形码", barcode_control));

        // 分类 / 品牌：读取数据库字典下拉选择
        let categories: Vec<String> = self
            .dictionary.dicts
            .product_categories
            .iter()
            .map(|(_, n)| n.clone())
            .collect();
        let brands: Vec<String> = self
            .dictionary.dicts
            .product_brands
            .iter()
            .map(|(_, n)| n.clone())
            .collect();
        let cat_value = self.inventory.part_category.clone();
        let cat_open = self.inventory.part_cat_open;
        let cat_control =
            self.dict_select_field(&p, "cat", &cat_value, "请选择分类", categories, cat_open, cx);
        body = body.child(field_row("分类", cat_control));
        let brand_value = self.inventory.part_brand.clone();
        let brand_open = self.inventory.part_brand_open;
        let brand_control =
            self.dict_select_field(&p, "brand", &brand_value, "请选择品牌", brands, brand_open, cx);
        body = body.child(field_row("品牌", brand_control));

        // 适配型号：手动输入 + 查找弹窗
        let compat_control = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(div().flex_1().min_w(px(0.)).child(self.input_el("part_compat")))
            .child(
                Button::new("part-compat-search")
                    .secondary()
                    .label("查找")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.inventory.part_cat_open = false;
                        this.inventory.part_brand_open = false;
                        this.ensure_input("model_pick_kw", "搜索品牌或型号", "", false, window, cx);
                        this.set_text("model_pick_kw", "", window, cx);
                        if let Some(state) = this.inputs.get("model_pick_kw").cloned() {
                            this.inventory.pick_sub = Some(cx.subscribe(
                                &state,
                                |_this: &mut App, _, event: &InputEvent, cx| {
                                    if matches!(event, InputEvent::Change) {
                                        cx.notify();
                                    }
                                },
                            ));
                        }
                        this.inventory.show_model_picker = true;
                        cx.notify();
                    })),
            )
            .into_any_element();
        body = body.child(field_row("适配型号", compat_control));

        for (label, key) in [
            ("规格", "part_spec"),
            ("售价（元）", "part_price"),
            ("参考进价（元）", "part_cost"),
            ("低库存阈值", "part_min"),
            ("有效期（天）", "part_expiry"),
            ("初始库存（仅新建）", "part_init"),
            ("备注", "part_remarks"),
        ] {
            body = body.child(field_row(label, self.input_el(key)));
        }
        let pid = self.inventory.part_form_id.clone();
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("part-cancel")
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.inventory.show_part = false;
                        this.inventory.part_cat_open = false;
                        this.inventory.part_brand_open = false;
                        this.inventory.show_model_picker = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("part-save")
                    .primary()
                    .label("保存")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let compat = split_compat(&this.text("part_compat", cx));
                        let category = if this.inventory.part_category.trim().is_empty() {
                            "其他".to_string()
                        } else {
                            this.inventory.part_category.clone()
                        };
                        let brand = this.inventory.part_brand.clone();
                        let sku = if pid.is_some() {
                            this.text("part_sku", cx)
                        } else {
                            String::new()
                        };
                        let draft = PartDraft {
                            sku,
                            barcode: this.text("part_barcode", cx),
                            name: this.text("part_name", cx),
                            category,
                            brand,
                            sale_price: parse_money_cents(&this.text("part_price", cx)).unwrap_or(0),
                            min_qty: this.text("part_min", cx).parse().unwrap_or(0),
                            compat_models: compat,
                            cost_price: parse_money_cents(&this.text("part_cost", cx)).unwrap_or(0),
                            specification: this.text("part_spec", cx),
                            initial_stock: this.text("part_init", cx).parse().unwrap_or(0),
                            expiry_date: this.text("part_expiry", cx).parse().unwrap_or(90),
                            remarks: this.text("part_remarks", cx),
                        };
                        let id = pid.clone();
                        this.inventory.show_part = false;
                        this.inventory.part_cat_open = false;
                        this.inventory.part_brand_open = false;
                        this.inventory.show_model_picker = false;
                        this.with_auth(|a| Task::SavePart { auth: a.clone(), draft, part_id: id });
                        let _ = window;
                        cx.notify();
                    })),
            );
        let modal = self
            .modal_frame(cx, "配件档案", "新增或编辑配件资料", body, footer)
            .into_any_element();
        if self.inventory.show_model_picker {
            let picker = self.model_picker_dialog(window, cx);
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
                        .occlude()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(p.overlay_soft)
                        .child(picker),
                )
                .into_any_element()
        } else {
            modal
        }
    }
    /// 适配型号查找弹窗：支持搜索、多选/取消，选择结果写回「适配型号」输入框
    pub(crate) fn model_picker_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input("model_pick_kw", "搜索品牌或型号", "", false, window, cx);
        let kw = self.text("model_pick_kw", cx).trim().to_lowercase();
        let current_items = split_compat(&self.text("part_compat", cx));
        // 适配型号可选项有 2000+ 条：空关键词时只渲染前 200 条，
        // 其余通过关键词检索，避免每次按键都重建数千个列表行。
        const MODEL_PICKER_LIMIT: usize = 200;
        let total_models = self.data.models.len();
        let mut matched_total = 0usize;
        let mut models: Vec<(String, String)> = Vec::with_capacity(MODEL_PICKER_LIMIT);
        for m in &self.data.models {
            if !kw.is_empty()
                && !format!("{} {}", m.brand, m.name).to_lowercase().contains(&kw)
            {
                continue;
            }
            matched_total += 1;
            if models.len() < MODEL_PICKER_LIMIT {
                models.push((format!("{} {}", m.brand, m.name), m.brand.clone()));
            }
        }
        let shown_count = models.len();
        let empty = models.is_empty();
        let mut list = v_flex().w_full().gap(px(2.));
        for (display, brand) in models {
            let selected = current_items.iter().any(|x| x == &display);
            let disp_click = display.clone();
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
                            let cur = this.text("part_compat", cx);
                            let next = toggle_compat_model(&cur, &disp_click);
                            this.set_text("part_compat", &next, window, cx);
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
                        Label::new(display)
                            .text_size(px(TEXT_AUX))
                            .text_color(if selected { p.primary } else { p.text }),
                    )
                    .child(div().flex_1())
                    .child(Label::new(brand).text_size(px(TEXT_MICRO)).text_color(p.muted)),
            );
        }
        if empty {
            list = list.child(
                div().px(px(10.)).py(px(14.)).child(
                    Label::new("暂无匹配机型，可直接在适配型号输入框手动填写")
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
                        Label::new("选择适配型号")
                            .text_size(px(TEXT_MODAL_TITLE))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("搜索并点击机型即可勾选，再次点击取消")
                            .text_size(px(TEXT_AUX))
                            .text_color(p.muted),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("model-picker-close")
                    .ghost()
                    .label("×")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.inventory.show_model_picker = false;
                        cx.notify();
                    })),
            );
        let footer = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                Label::new(format!("已选 {} 项", current_items.len()))
                    .text_size(px(TEXT_AUX))
                    .text_color(p.muted),
            )
            .child(div().flex_1())
            .child(
                Button::new("model-picker-clear")
                    .ghost()
                    .label("清空")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.set_text("part_compat", "", window, cx);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("model-picker-done")
                    .primary()
                    .label("完成")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.inventory.show_model_picker = false;
                        cx.notify();
                    })),
            );
        dialog_card(&p, 520., 600.)
            .child(header)
            .child(div().w_full().child(self.input_el("model_pick_kw")))
            .child(
                Label::new(format!(
                    "共 {} 个机型，匹配 {} 个，当前显示 {} 个{}",
                    total_models,
                    matched_total,
                    shown_count,
                    if matched_total > shown_count {
                        "；请输入关键词缩小范围"
                    } else {
                        ""
                    }
                ))
                .text_size(px(TEXT_MICRO))
                .text_color(p.muted),
            )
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

impl App {
    pub(crate) fn open_attachment_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        self.ensure_input("att_file_path", "本地图片路径（JPG / PNG / WebP）", "", false, window, cx);
        self.ensure_input("att_note", "附件备注（可选）", "", false, window, cx);
        self.set_text("att_file_path", "", window, cx);
        self.set_text("att_note", "", window, cx);
        self.repair.attachment_stage = AttachmentStage::IntakeAppearance;
        self.repair.show_attachment = true;
        cx.notify();
    }

    pub(crate) fn attachment_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input("att_file_path", "本地图片路径（JPG / PNG / WebP）", "", false, window, cx);
        self.ensure_input("att_note", "附件备注（可选）", "", false, window, cx);
        let stage = self.repair.attachment_stage;
        let body = v_flex()
            .w_full()
            .gap(px(10.))
            .child(Label::new("过程阶段").text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(cycle_button(&p, stage.label().to_string(), cx.listener(|this, _, _, cx| {
                let all = AttachmentStage::ALL;
                let idx = all.iter().position(|s| *s == this.repair.attachment_stage).unwrap_or(0);
                this.repair.attachment_stage = all[(idx + 1) % all.len()];
                cx.notify();
            })))
            .child(Label::new("图片文件路径").text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(div().w_full().child(self.input_el("att_file_path")))
            .child(Label::new("备注").text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(div().w_full().child(self.input_el("att_note")))
            .child(
                Label::new("仅支持 JPG / PNG / WebP，单个文件不超过 10MB；保存后托管到数据目录按工单隔离存放。")
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.muted),
            );
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("att-cancel")
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.show_attachment = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("att-save")
                    .primary()
                    .label("上传附件")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let path = this.text("att_file_path", cx).trim().to_string();
                        if path.is_empty() {
                            this.toast.error("请输入图片文件路径");
                            cx.notify();
                            return;
                        }
                        let bytes = match std::fs::read(&path) {
                            Ok(b) => b,
                            Err(e) => {
                                this.toast.error(format!("读取图片失败：{e}"));
                                cx.notify();
                                return;
                            }
                        };
                        let file_name = std::path::Path::new(&path)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("image")
                            .to_string();
                        let note = this.text("att_note", cx);
                        let Some(id) = this.repair.selected_repair.clone() else {
                            this.toast.error("请先选择工单");
                            cx.notify();
                            return;
                        };
                        this.repair.show_attachment = false;
                        if let Some(auth) = this.session.auth.clone() {
                            this.send(Task::AddRepairAttachment {
                                auth,
                                id,
                                stage: this.repair.attachment_stage,
                                file_name,
                                bytes,
                                note,
                            });
                        }
                        this.reload_selected_detail(window, cx);
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, "上传过程照片", "按阶段记录接机外观 / 故障拆机 / 维修过程 / 完工交机", body, footer)
            .into_any_element()
    }

    pub(crate) fn open_manual_log_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        self.ensure_input("manual_log_content", "记录维修过程说明（不可篡改，作废留审计）", "", false, window, cx);
        self.set_text("manual_log_content", "", window, cx);
        self.repair.show_manual_log = true;
        cx.notify();
    }

    pub(crate) fn manual_log_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input("manual_log_content", "记录维修过程说明（不可篡改，作废留审计）", "", false, window, cx);
        let body = v_flex()
            .w_full()
            .gap(px(10.))
            .child(Label::new("手工维修日志").text_size(px(TEXT_AUX)).text_color(p.text))
            .child(div().w_full().child(self.input_el("manual_log_content")))
            .child(
                Label::new("日志保存后不可篡改，仅管理员可作废且会写入操作审计。")
                    .text_size(px(TEXT_MICRO))
                    .text_color(p.muted),
            );
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("manual-log-cancel")
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.show_manual_log = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("manual-log-save")
                    .primary()
                    .label("保存日志")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let content = this.text("manual_log_content", cx);
                        if content.trim().is_empty() {
                            this.toast.error("日志内容不能为空");
                            cx.notify();
                            return;
                        }
                        let Some(id) = this.repair.selected_repair.clone() else {
                            this.toast.error("请先选择工单");
                            cx.notify();
                            return;
                        };
                        this.repair.show_manual_log = false;
                        if let Some(auth) = this.session.auth.clone() {
                            this.send(Task::AddManualRepairLog { auth, id, content });
                        }
                        this.reload_selected_detail(window, cx);
                        cx.notify();
                    })),
            );
        self.modal_frame(cx, "追加手工日志", "记录操作人与时间，显示在工单时间轴", body, footer)
            .into_any_element()
    }

    pub(crate) fn open_inspection_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        self.open_inspection_dialog_ex(window, cx, false);
    }

    pub(crate) fn open_inspection_dialog_ex(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
        admin_edit: bool,
    ) {
        let existing = self
            .repair
            .detail
            .as_ref()
            .and_then(|d| d.inspection.clone());
        let mut selection = vec![None; INSPECTION_ITEMS.len()];
        for (idx, (key, _)) in INSPECTION_ITEMS.iter().enumerate() {
            let note = existing
                .as_ref()
                .and_then(|i| i.items.iter().find(|it| it.key == *key))
                .map(|it| it.note.clone())
                .unwrap_or_default();
            if let Some(it) = existing.as_ref().and_then(|i| i.items.iter().find(|it| it.key == *key)) {
                selection[idx] = Some(it.result);
            }
            let input_key = format!("insp_note_{key}");
            self.ensure_input(&input_key, "说明（不通过必填）", "", false, window, cx);
            self.set_text(&input_key, &note, window, cx);
        }
        self.ensure_input("insp_remark", "验机备注（可选）", "", false, window, cx);
        let remark = existing.as_ref().map(|i| i.remark.clone()).unwrap_or_default();
        self.set_text("insp_remark", &remark, window, cx);
        self.repair.inspection_selection = selection;
        self.repair.inspection_admin_edit = admin_edit;
        self.repair.show_inspection = true;
        cx.notify();
    }

    pub(crate) fn inspection_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        self.ensure_input("insp_remark", "验机备注（可选）", "", false, window, cx);
        if self.repair.inspection_selection.len() != INSPECTION_ITEMS.len() {
            self.repair.inspection_selection = vec![None; INSPECTION_ITEMS.len()];
        }
        let mut rows = v_flex().w_full().gap(px(6.));
        for (idx, (key, label)) in INSPECTION_ITEMS.iter().enumerate() {
            let input_key = format!("insp_note_{key}");
            self.ensure_input(&input_key, "说明（不通过必填）", "", false, window, cx);
            let current = self.repair.inspection_selection.get(idx).copied().flatten();
            let result_text = current.map(|r| r.label().to_string()).unwrap_or_else(|| "请选择".into());
            rows = rows.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .child(Label::new(format!("{}. {}", idx + 1, label)).text_size(px(TEXT_AUX)).text_color(p.text).w(px(140.)))
                    .child(cycle_button(
                        &p,
                        result_text,
                        cx.listener(move |this, _, _, cx| {
                            let next = match this.repair.inspection_selection.get(idx).copied().flatten() {
                                None => Some(InspectionResult::Pass),
                                Some(InspectionResult::Pass) => Some(InspectionResult::Fail),
                                Some(InspectionResult::Fail) => Some(InspectionResult::NotApplicable),
                                Some(InspectionResult::NotApplicable) => None,
                            };
                            if let Some(slot) = this.repair.inspection_selection.get_mut(idx) {
                                *slot = next;
                            }
                            cx.notify();
                        }),
                    ))
                    .child(div().flex_1().min_w(px(0.)).child(self.input_el(&input_key))),
            );
        }
        let body = v_flex()
            .w_full()
            .gap(px(8.))
            .child(Label::new("逐项选择检验结果；不通过必须填写说明。").text_size(px(TEXT_MICRO)).text_color(p.muted))
            .child(div().w_full().max_h(px(380.)).overflow_scrollbar().child(rows))
            .child(Label::new("验机备注").text_size(px(TEXT_AUX)).text_color(p.muted))
            .child(div().w_full().child(self.input_el("insp_remark")));
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("insp-cancel")
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.show_inspection = false;
                        this.repair.inspection_admin_edit = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("insp-save")
                    .primary()
                    .label("保存验机清单")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let mut items = Vec::with_capacity(INSPECTION_ITEMS.len());
                        for (idx, (key, _)) in INSPECTION_ITEMS.iter().enumerate() {
                            let Some(result) = this.repair.inspection_selection.get(idx).copied().flatten() else {
                                this.toast.error("请逐项选择验机结果");
                                cx.notify();
                                return;
                            };
                            let note = this.text(&format!("insp_note_{key}"), cx);
                            if result == InspectionResult::Fail && note.trim().is_empty() {
                                this.toast.error("不通过项必须填写说明");
                                cx.notify();
                                return;
                            }
                            items.push(InspectionItemInput {
                                key: (*key).to_string(),
                                result,
                                note,
                            });
                        }
                        let remark = this.text("insp_remark", cx);
                        let Some(id) = this.repair.selected_repair.clone() else {
                            this.toast.error("请先选择工单");
                            cx.notify();
                            return;
                        };
                        this.repair.show_inspection = false;
                        this.repair.inspection_admin_edit = false;
                        if let Some(auth) = this.session.auth.clone() {
                            this.send(Task::SaveRepairInspection { auth, id, items, remark });
                        }
                        this.reload_selected_detail(window, cx);
                        cx.notify();
                    })),
            );
        let admin_edit = self.repair.inspection_admin_edit;
        self.modal_frame(
            cx,
            if admin_edit { "修正交机验机记录" } else { "交机验机清单" },
            if admin_edit {
                "管理员修正已封存的验机记录；保存后写入审计并保留原封存状态"
            } else {
                "取机前逐项确认设备状态并固化留存"
            },
            body,
            footer,
        )
        .into_any_element()
    }

    /// 管理员作废时间轴痕迹前的二次确认（不物理删除，作废后仍显示并保留审计）。
    pub(crate) fn void_event_dialog(
        &mut self,
        cx: &mut gpui_kit::Context<Self>,
    ) -> AnyElement {
        let p = Palette::new(self.dark);
        let Some(event_id) = self.repair.void_event_id.clone() else {
            return div().into_any_element();
        };
        let event = self
            .repair
            .detail
            .as_ref()
            .and_then(|d| d.timeline.iter().find(|e| e.id == event_id))
            .cloned();
        let detail_line = match event.as_ref() {
            Some(e) => format!(
                "{} · {} · {}",
                e.created_at.chars().take(19).collect::<String>(),
                e.operator,
                e.content
            ),
            None => format!("时间轴记录 {event_id}"),
        };
        let body = v_flex()
            .w_full()
            .gap(px(10.))
            .child(
                div()
                    .w_full()
                    .p(px(12.))
                    .rounded(px(RADIUS_CONTROL))
                    .border_1()
                    .border_color(p.danger)
                    .bg(p.danger.opacity(0.08))
                    .child(
                        Label::new("确认作废这条过程记录？")
                            .text_size(px(TEXT_BODY))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.danger),
                    )
                    .child(
                        Label::new(detail_line)
                            .w_full()
                            .text_size(px(TEXT_AUX))
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("作废仅保留原始内容并标记作废人与时间，不会物理删除记录；该操作会写入操作审计。")
                            .w_full()
                            .text_size(px(TEXT_MICRO))
                            .text_color(p.muted),
                    ),
            );
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("void-event-cancel")
                    .secondary()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.repair.void_event_id = None;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("void-event-confirm")
                    .danger()
                    .label("确认作废")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let Some(id) = this.repair.selected_repair.clone() else {
                            this.toast.error("请先选择工单");
                            cx.notify();
                            return;
                        };
                        let Some(event_id) = this.repair.void_event_id.take() else {
                            return;
                        };
                        if let Some(auth) = this.session.auth.clone() {
                            this.send(Task::VoidRepairEvent {
                                auth,
                                id,
                                event_id,
                            });
                        }
                        this.reload_selected_detail(window, cx);
                        cx.notify();
                    })),
            );
        self.modal_frame(
            cx,
            "作废过程记录",
            "仅管理员可作废；记录保留为已作废痕迹并写入操作审计",
            body,
            footer,
        )
        .into_any_element()
    }
}
