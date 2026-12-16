use crate::db::db_path;
use crate::task::Task;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::InteractiveElement;

use crate::ui::*;
use crate::ui::App;

impl App {
    // -----------------------------------------------------------------------
    // Root render
    // -----------------------------------------------------------------------

    pub(crate) fn root_view(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> AnyElement {
        self.ensure_static_inputs(window, cx);
        if self.session.auth.is_none() {
            self.login_view(window, cx).into_any_element()
        } else {
            self.shell_view(window, cx).into_any_element()
        }
    }

    // -- login --------------------------------------------------------------

    pub(crate) fn login_view(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);

        // 预填上次登录账号与密码，并聚焦密码框
        if !self.session.login_prefilled {
            self.session.login_prefilled = true;
            let name = match self.session.last_user.clone() {
                Some(last) => last,
                None => self.text("user", cx),
            };
            self.set_text("user", &name, window, cx);
            if let Some(pass) = self.session.remembered_password.clone() {
                self.set_text("pass", &pass, window, cx);
            }
            if !name.is_empty() {
                if let Some(state) = self.inputs.get("pass").cloned() {
                    state.update(cx, |s, cx| s.focus(window, cx));
                }
            }
        }

        // 账号、密码输入框按回车提交登录
        if self.session.login_subs.is_empty() {
            for key in ["user", "pass"] {
                if let Some(state) = self.inputs.get(key).cloned() {
                    let sub = cx.subscribe_in(
                        &state,
                        window,
                        move |this: &mut App,
                              _input,
                              event: &InputEvent,
                              window,
                              cx| {
                            if matches!(event, InputEvent::PressEnter { .. }) {
                                if key == "user" && this.text("pass", cx).is_empty() {
                                    if let Some(pass) = this.inputs.get("pass").cloned() {
                                        pass.update(cx, |s, cx| s.focus(window, cx));
                                    }
                                    cx.notify();
                                } else {
                                    this.submit_login(window, cx);
                                }
                            }
                        },
                    );
                    self.session.login_subs.push(sub);
                }
            }
        }

        let brand = v_flex()
            .relative()
            .w(relative(0.55))
            .min_w(px(380.))
            .h_full()
            .overflow_hidden()
            .bg(linear_gradient(
                135.,
                linear_color_stop(p.ink, 0.0),
                linear_color_stop(p.primary, 1.0),
            ))
            .justify_center()
            .items_center()
            .child(
                div()
                    .absolute()
                    .top(px(-90.))
                    .left(px(-70.))
                    .w(px(320.))
                    .h(px(320.))
                    .rounded_full()
                    .bg(p.cyan.opacity(0.16)),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(-130.))
                    .right(px(-80.))
                    .w(px(420.))
                    .h(px(420.))
                    .rounded_full()
                    .bg(p.cyan.opacity(0.12)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(96.))
                    .right(px(48.))
                    .w(px(168.))
                    .h(px(330.))
                    .rounded(px(28.))
                    .border_2()
                    .border_color(rgb(0xffffff).alpha(0.10)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(130.))
                    .right(px(76.))
                    .w(px(58.))
                    .h(px(58.))
                    .rounded(px(14.))
                    .border_2()
                    .border_color(rgb(0xffffff).alpha(0.10)),
            )
            .child(
                v_flex()
                    .relative()
                    .items_center()
                    .gap(px(14.))
                    .child(
                        div()
                            .w(px(64.))
                            .h(px(64.))
                            .rounded(px(16.))
                            .bg(linear_gradient(
                                135.,
                                linear_color_stop(p.cyan, 0.0),
                                linear_color_stop(p.primary, 1.0),
                            ))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Label::new("FS")
                                    .text_size(px(24.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0xffffff)),
                            ),
                    )
                    .child(
                        Label::new("FixStock")
                            .text_size(px(42.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xffffff)),
                    )
                    .child(
                        Label::new("手机维修 · 进销存一体化")
                            .text_size(px(24.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff).alpha(0.88)),
                    )
                    .child(
                        Label::new("工单、配件、客户、营收，一屏掌控")
                            .text_size(px(14.))
                            .text_color(rgb(0xffffff).alpha(0.62)),
                    )
                    .child(
                        div()
                            .mt(px(24.))
                            .w(px(220.))
                            .h(px(2.))
                            .bg(p.cyan.alpha(0.7)),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(24.))
                    .left(px(0.))
                    .right(px(0.))
                    .flex()
                    .justify_center()
                    .child(
                        Label::new("FixStock · 智慧门店管理系统")
                            .text_size(px(12.))
                            .text_color(rgb(0xffffff).alpha(0.5)),
                    ),
            );

        let quick_login = self.session.last_user.clone().map(|last| {
            Button::new("quick-login")
                .ghost()
                .w_full()
                .label(format!("上次登录：{}（快速登录）", last))
                .on_click(cx.listener(move |this, _, window, cx| {
                    let name = this.session.last_user.clone().unwrap_or_default();
                    this.set_text("user", &name, window, cx);
                    this.toast.message = None;
                    if let Some(pass) = this.session.remembered_password.clone() {
                        this.set_text("pass", &pass, window, cx);
                        this.submit_login(window, cx);
                    } else {
                        this.set_text("pass", "", window, cx);
                        if let Some(state) = this.inputs.get("pass").cloned() {
                            state.update(cx, |s, cx| s.focus(window, cx));
                        }
                        cx.notify();
                    }
                }))
        });

        let mut card = v_flex()
            .w_full()
            .max_w(px(420.))
            .rounded(px(18.))
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow_sm()
            .p(px(28.))
            .gap(px(14.))
            .child(
                v_flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        Label::new("欢迎回来")
                            .text_size(px(26.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text),
                    )
                    .child(
                        Label::new("登录 FixStock 工作台")
                            .text_size(px(13.))
                            .text_color(p.muted),
                    ),
            );
        if let Some(btn) = quick_login {
            card = card.child(btn);
        }
        let card = card
            .child(self.login_field("账号", "user", window, cx))
            .child(self.password_field(window, cx))
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(self.check_button("记住我", self.session.remember_me, cx.listener(
                        |this, _, _, cx| {
                            this.session.remember_me = !this.session.remember_me;
                            cx.notify();
                        },
                    )))
                    .child(
                        Button::new("forgot")
                            .link()
                            .label("忘记密码？")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toast.message = Some("请联系管理员重置密码".into());
                                cx.notify();
                            })),
                    ),
            )
            .child(
                Button::new("login-submit")
                    .primary()
                    .w_full()
                    .label("登 录")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.submit_login(window, cx);
                    })),
            )
            .child(self.toast_banner(&p, cx));

        let footer = v_flex()
            .items_center()
            .gap(px(10.))
            .child(div().w_full().h(px(1.)).bg(p.border))
            .child(Label::new("其他登录方式").text_size(px(12.)).text_color(p.muted))
            .child(
                h_flex()
                    .gap(px(10.))
                    .child(
                        Button::new("sms-login")
                            .ghost()
                            .label("验证码登录")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toast.message = Some("验证码登录暂未开放，请使用账号密码".into());
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("wechat-login")
                            .ghost()
                            .label("企业微信")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toast.message = Some("企业微信登录暂未开放，请使用账号密码".into());
                                cx.notify();
                            })),
                    ),
            )
            .child(
                Label::new("还没有账号？申请试用")
                    .text_size(px(12.))
                    .text_color(p.primary),
            );

        let right = div()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .overflow_y_scrollbar()
            .child(
                v_flex()
                    .w_full()
                    .min_h_full()
                    .px(px(24.))
                    .py(px(24.))
                    .items_center()
                    .justify_center()
                    .gap(px(18.))
                    .child(card)
                    .child(footer),
            );

        h_flex().w_full().h_full().bg(p.bg).child(brand).child(right)
    }

    pub(crate) fn submit_login(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) {
        let username = self.text("user", cx).trim().to_string();
        let password = self.text("pass", cx);
        if username.is_empty() {
            self.toast.message = Some("请输入账号".into());
            cx.notify();
            return;
        }
        if password.is_empty() {
            self.toast.message = Some("请输入密码".into());
            if let Some(state) = self.inputs.get("pass").cloned() {
                state.update(cx, |s, cx| s.focus(window, cx));
            }
            cx.notify();
            return;
        }
        self.send(Task::Login {
            username: username.clone(),
            password: password.clone(),
        });
        if self.session.auth.is_some() {
            let mut cfg = crate::config::AppConfig::load();
            if self.session.remember_me {
                let _ = cfg.set_credentials(Some(&username), Some(&password));
                self.session.last_user = Some(username);
                self.session.remembered_password = Some(password);
            } else {
                let _ = cfg.set_credentials(None, None);
                self.session.last_user = None;
                self.session.remembered_password = None;
            }
        }
        cx.notify();
    }

    pub(crate) fn login_field(
        &self,
        title: &str,
        key: &str,
        _window: &mut Window,
        _cx: &mut gpui_kit::Context<Self>,
    ) -> impl IntoElement {
        let p = Palette::new(self.dark);
        h_flex()
            .items_center()
            .gap(px(10.))
            .child(
                Label::new(title)
                    .text_size(px(13.))
                    .text_color(p.muted)
                    .w(px(52.)),
            )
            .child(div().flex_1().child(self.input_el(key)))
    }

    pub(crate) fn password_field(
        &mut self,
        _window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let show = self.session.show_password;
        h_flex()
            .items_center()
            .gap(px(10.))
            .child(
                Label::new("密码")
                    .text_size(px(13.))
                    .text_color(p.muted)
                    .w(px(52.)),
            )
            .child(div().flex_1().child(self.input_el("pass")))
            .child(
                Button::new("toggle-pass")
                    .ghost()
                    .label(if show { "隐藏" } else { "显示" })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.session.show_password = !this.session.show_password;
                        let masked = !this.session.show_password;
                        if let Some(state) = this.inputs.get("pass") {
                            state.update(cx, |s, cx| s.set_masked(masked, window, cx));
                        }
                        cx.notify();
                    })),
            )
    }

    pub(crate) fn check_button(
        &self,
        label: &str,
        checked: bool,
        on_click: impl Fn(&gpui_kit::MouseDownEvent, &mut Window, &mut gpui_kit::App) + 'static,
    ) -> impl IntoElement {
        let p = Palette::new(self.dark);
        h_flex()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .on_mouse_down(gpui_kit::MouseButton::Left, on_click)
            .child(
                div()
                    .w(px(16.))
                    .h(px(16.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(if checked { p.primary } else { p.border })
                    .bg(if checked { p.primary } else { p.surface })
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Label::new(if checked { "✓" } else { "" })
                            .text_size(px(11.))
                            .text_color(rgb(0xffffff)),
                    ),
            )
            .child(Label::new(label).text_size(px(13.)).text_color(p.muted))
    }
    // -- shell --------------------------------------------------------------

    pub(crate) fn shell_view(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        h_flex()
            .w_full()
            .h_full()
            .bg(p.bg)
            .child(self.side_bar(cx))
            .child(
                v_flex()
                    .flex_1()
                    .h_full()
                    .min_w(px(0.))
                    .child(self.top_bar(window, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_scrollbar()
                            .bg(p.bg)
                            .p(px(24.))
                            .child(self.page_view(window, cx)),
                    )
                    .child(self.status_bar()),
            )
    }

    pub(crate) fn side_bar(&self, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let mut nav = v_flex().w_full().min_w(px(0.)).gap(px(4.));
        for page in Page::ALL {
            let active = self.page == page;
            let pg = page;
            let nav_bg: Background = if active {
                linear_gradient(
                    90.,
                    linear_color_stop(p.primary.opacity(0.95), 0.0),
                    linear_color_stop(p.cyan.opacity(0.75), 1.0),
                )
            } else {
                Hsla::transparent_black().into()
            };
            nav = nav.child(
                div()
                    .w_full()
                    .px(px(12.))
                    .py(px(11.))
                    .rounded(px(10.))
                    .bg(nav_bg)
                    .cursor_pointer()
                    .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(move |this, _, _, cx| {
                        this.page = pg;
                        if pg == Page::Reports {
                            this.with_auth(|a| Task::Reports { auth: a.clone() });
                        }
                        if pg == Page::Dictionary {
                            this.dictionary.dict_section = None;
                        }
                        cx.notify();
                    }))
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                Label::new(pg.glyph())
                                    .text_size(px(16.))
                                    .text_color(if active {
                                        rgb(0xffffff)
                                    } else {
                                        rgb(0xffffff).alpha(0.62)
                                    })
                                    .w(px(20.)),
                            )
                            .child(
                                Label::new(pg.label())
                                    .text_size(px(13.))
                                    .font_weight(if active {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if active {
                                        rgb(0xffffff)
                                    } else {
                                        rgb(0xffffff).alpha(0.72)
                                    }),
                            ),
                    ),
            );
        }

        v_flex()
            .w(px(208.))
            .h_full()
            .bg(p.ink)
            .p(px(16.))
            .gap(px(4.))
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(4.))
                    .pb(px(16.))
                    .child(
                        div()
                            .w(px(34.))
                            .h(px(34.))
                            .rounded(px(10.))
                            .bg(linear_gradient(
                                135.,
                                linear_color_stop(p.cyan, 0.0),
                                linear_color_stop(p.primary, 1.0),
                            ))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Label::new("FS")
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0xffffff)),
                            ),
                    )
                    .child(
                        Label::new("FixStock")
                            .text_size(px(17.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xffffff)),
                    ),
            )
            .child(div().h(px(1.)).bg(rgb(0xffffff).alpha(0.12)))
            .child(div().h(px(8.)))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .min_w(px(0.))
                    .overflow_y_scrollbar()
                    .child(nav),
            )
            .child(
                v_flex()
                    .w_full()
                    .min_w(px(0.))
                    .flex_shrink_0()
                    .gap(px(4.))
                    .px(px(12.))
                    .py(px(12.))
                    .child(div().h(px(1.)).bg(rgb(0xffffff).alpha(0.12)).mb(px(6.)))
                    .child(Label::new("本地数据").text_size(px(11.)).text_color(rgb(0xffffff).alpha(0.5)))
                    .child(
                        Label::new(db_path().display().to_string())
                            .text_size(px(10.))
                            .text_color(rgb(0xffffff).alpha(0.35))
                            .w_full()
                            .truncate(),
                    ),
            )
    }

    pub(crate) fn top_bar(&mut self, _window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.dark);
        let user = self.session.auth.as_ref().map(|a| a.username.clone()).unwrap_or_default();
        let initial = user.chars().next().unwrap_or('F').to_string();
        h_flex()
            .w_full()
            .h(px(64.))
            .bg(p.surface)
            .border_b_1()
            .border_color(p.border)
            .px(px(24.))
            .gap(px(12.))
            .items_center()
            .child(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(8.))
                    .child(Label::new("FixStock").text_size(px(13.)).text_color(p.muted))
                    .child(Label::new("/").text_size(px(13.)).text_color(p.muted))
                    .child(
                        Label::new(self.page.label())
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text),
                    ),
            )
            .child(
                div()
                    .ml(px(16.))
                    .flex_1()
                    .min_w(px(160.))
                    .max_w(px(320.))
                    .child(self.input_el("search")),
            )
            .child(
                Button::new("global-search")
                    .ghost()
                    .label("搜索")
                    .on_click(cx.listener(|this, _, window, cx| {
                        let kw = this.text("search", cx);
                        if !kw.trim().is_empty() {
                            this.set_text("repair_kw", &kw, window, cx);
                            this.set_text("part_kw", &kw, window, cx);
                            this.page = Page::Repairs;
                            this.refresh();
                        }
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .child(
                Button::new("backup")
                    .ghost()
                    .label("备份")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.with_auth(|a| Task::Backup { auth: a.clone() });
                        cx.notify();
                    })),
            )
            .child(
                Button::new("theme")
                    .ghost()
                    .label(if self.dark { "浅色" } else { "深色" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dark = !this.dark;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("logout")
                    .ghost()
                    .label("退出")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.session.auth = None;
                        this.session.login_prefilled = false;
                        this.set_text("pass", "", window, cx);
                        this.repair.detail = None;
                        this.repair.detail_open = false;
                        cx.notify();
                    })),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .items_center()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(20.))
                    .bg(p.soft)
                    .child(
                        div()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded_full()
                            .bg(p.primary)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Label::new(initial)
                                    .text_size(px(12.))
                                    .text_color(rgb(0xffffff)),
                            ),
                    )
                    .child(Label::new(user).text_size(px(13.)).text_color(p.text)),
            )
    }

    pub(crate) fn status_bar(&self) -> impl IntoElement {
        let p = Palette::new(self.dark);
        h_flex()
            .w_full()
            .h(px(30.))
            .bg(p.surface)
            .border_t_1()
            .border_color(p.border)
            .px(px(24.))
            .items_center()
            .gap(px(8.))
            .child(Label::new("●").text_size(px(9.)).text_color(p.success))
            .child(
                Label::new(format!(
                    "本地运行 · 工单 {} · 配件 {} · 低库存 {}",
                    self.data.repairs.len(),
                    self.data.parts.len(),
                    self.data.dashboard.low_stock_count
                ))
                .text_size(px(11.))
                .text_color(p.muted),
            )
            .child(div().flex_1())
            .child(
                Label::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                    .text_size(px(11.))
                    .text_color(p.muted),
            )
    }
    // -- toast --------------------------------------------------------------

    /// 提示出现后 3 秒自动消失，无需手动点击；新提示会重置计时
    pub(crate) fn sync_toast_auto_hide(&mut self, cx: &mut gpui_kit::Context<Self>) {
        if self.toast.message == self.toast.shown {
            return;
        }
        self.toast.shown = self.toast.message.clone();
        if self.toast.message.is_none() {
            return;
        }
        self.toast.seq = self.toast.seq.wrapping_add(1);
        let seq = self.toast.seq;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(3))
                .await;
            if let Some(this) = this.upgrade() {
                let _ = this.update(cx, |this, cx| {
                    if this.toast.seq == seq && this.toast.message.is_some() {
                        this.toast.message = None;
                        this.toast.shown = None;
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub(crate) fn toast_banner(&self, p: &Palette, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        let Some(toast) = self.toast.message.clone() else {
            return div().into_any_element();
        };
        h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .rounded(px(9.))
            .bg(p.danger.opacity(0.08))
            .p(px(10.))
            .child(Label::new("●").text_size(px(9.)).text_color(p.primary))
            .child(div().flex_1().child(Label::new(toast).text_size(px(12.)).text_color(p.text)))
            .child(
                Button::new("toast-close")
                    .ghost()
                    .label("知道了")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toast.message = None;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }
}
