use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme, Icon};
use gpui_kit::{
    AnyElement, ClipboardItem, Context, FontWeight, IntoElement, ParentElement, Role, ScrollHandle,
    Styled, TestSupportExt, div, prelude::*, px, white,
};

use crate::{Blocky, Palette};

pub fn follow(scroll: &ScrollHandle) -> &ScrollHandle {
    if scroll.offset().y <= -scroll.max_offset().y + px(4.) {
        scroll.scroll_to_bottom();
    }
    scroll
}

pub fn render(view: &Blocky, p: &Palette, cx: &mut Context<Blocky>) -> AnyElement {
    let name = view
        .selected_server()
        .map(|server| server.name.clone())
        .unwrap_or_default();
    let mono = cx.theme().mono_font_family.clone();
    let track = p.track;
    let log = div()
        .id("console-log")
        .test_support()
        .size_full()
        .overflow_y_scroll()
        .track_scroll(follow(&view.console_scroll))
        .pr(px(36.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .font_family(mono)
        .text_size(px(12.))
        .children(view.log().map(|line| {
            let color = if line.starts_with('>') {
                p.strong
            } else if line.starts_with('!') || line.contains("joined the game") {
                p.warn
            } else {
                p.muted
            };
            div().text_color(color).child(line.clone())
        }));
    let copy = div()
        .id("copy-log")
        .role(Role::Button)
        .test_support()
        .aria_label("Copy console")
        .absolute()
        .top_0()
        .right_0()
        .size(px(30.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_color(p.muted)
        .hover(move |s| s.bg(track))
        .child(Icon::new(IconName::Copy).size(px(16.)))
        .on_click(cx.listener(|this, _, _, cx| {
            let text = this
                .log()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join("\n");
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }));
    let send = div()
        .id("console-send")
        .role(Role::Button)
        .test_support()
        .aria_label("Send command")
        .size(px(40.))
        .flex_none()
        .rounded(px(12.))
        .bg(p.accent)
        .text_color(white())
        .cursor_pointer()
        .hover(|s| s.opacity(0.85))
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::new(IconName::ArrowRight).size(px(18.)))
        .on_click(cx.listener(|this, _, window, cx| this.send_command(window, cx)));
    div()
        .id("console-page")
        .test_support()
        .size_full()
        .px(px(20.))
        .pb(px(20.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            div()
                .text_size(px(30.))
                .font_weight(FontWeight::EXTRA_BOLD)
                .child(format!("{name} console")),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .p(px(16.))
                .rounded(px(20.))
                .bg(p.tile)
                .border_1()
                .border_color(p.line)
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(div().flex_1().min_h_0().relative().child(log).child(copy))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .id("console-input")
                                .test_support()
                                .flex_1()
                                .child(Input::new(&view.command).aria_label("Console command")),
                        )
                        .child(send),
                ),
        )
        .into_any_element()
}
