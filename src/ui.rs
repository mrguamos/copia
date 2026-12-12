use std::borrow::Cow;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;

pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: &'static [u8] = match path {
            "icons/lock.svg" => include_bytes!("../assets/icons/lock.svg"),
            "icons/pin.svg" => include_bytes!("../assets/icons/pin.svg"),
            "icons/type.svg" => include_bytes!("../assets/icons/type.svg"),
            "icons/link.svg" => include_bytes!("../assets/icons/link.svg"),
            "icons/image.svg" => include_bytes!("../assets/icons/image.svg"),
            "icons/files.svg" => include_bytes!("../assets/icons/files.svg"),
            "icons/search.svg" => include_bytes!("../assets/icons/search.svg"),
            "icons/x.svg" => include_bytes!("../assets/icons/x.svg"),
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }

    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

const TEXT: u32 = 0xeef1f8;
const MUTED: u32 = 0x7c8499;
const FAINT: u32 = 0x5b6275;
const ACCENT_FROM: u32 = 0xfbbf24;
const ACCENT_TO: u32 = 0xf97316;

pub type Handler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
pub type TabHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Text,
    Link,
    Image,
    Files,
}

impl Kind {
    fn icon(self) -> &'static str {
        match self {
            Kind::Text => "icons/type.svg",
            Kind::Link => "icons/link.svg",
            Kind::Image => "icons/image.svg",
            Kind::Files => "icons/files.svg",
        }
    }

    fn tint(self) -> (u32, u32) {
        match self {
            Kind::Text => (0x60a5fa, 0x4f46e5),
            Kind::Link => (0x34d399, 0x0891b2),
            Kind::Image => (0xf472b6, 0xc026d3),
            Kind::Files => (0xfbbf24, 0xea580c),
        }
    }
}

pub struct RowView {
    pub kind: Kind,
    pub title: String,
    pub detail: String,
    pub thumb: Option<Arc<Image>>,
    pub pinned: bool,
    pub selected: bool,
    pub on_pick: Handler,
    pub on_pin: Handler,
    pub on_delete: Handler,
}

pub enum Body {
    Locked {
        waiting: bool,
        failed: bool,
        on_unlock: Handler,
    },
    Unlocked {
        search: Entity<InputState>,
        pinned_only: bool,
        pinned_count: usize,
        on_tab: TabHandler,
        rows: Vec<RowView>,
        empty: &'static str,
        scroll: ScrollHandle,
        accessibility_hint: Option<Handler>,
    },
}

pub struct Footer {
    pub login: i32,
    pub lock_after_minutes: u32,
    pub on_toggle_login: Handler,
    pub on_approve_login: Handler,
    pub on_cycle_lock: Handler,
}

pub struct Header {
    pub subtitle: String,
    pub shortcut: String,
    pub recording: bool,
    pub shortcut_error: Option<&'static str>,
    pub on_shortcut: Handler,
    pub on_lock: Option<Handler>,
}

fn accent() -> Background {
    linear_gradient(
        90.,
        linear_color_stop(rgb(ACCENT_FROM), 0.),
        linear_color_stop(rgb(ACCENT_TO), 1.),
    )
}

fn icon(path: &'static str, size: f32, color: u32) -> Svg {
    svg().path(path).size(px(size)).text_color(rgb(color))
}

fn tile(row: &RowView) -> AnyElement {
    if let Some(thumb) = &row.thumb {
        return div()
            .size(px(44.))
            .rounded(px(10.))
            .overflow_hidden()
            .bg(rgba(0xffffff0d))
            .flex()
            .items_center()
            .justify_center()
            .child(img(thumb.clone()).size(px(44.)).object_fit(ObjectFit::Cover))
            .into_any_element();
    }
    let (from, to) = row.kind.tint();
    div()
        .size(px(44.))
        .flex_shrink_0()
        .rounded(px(10.))
        .flex()
        .items_center()
        .justify_center()
        .bg(linear_gradient(
            135.,
            linear_color_stop(rgb(from), 0.),
            linear_color_stop(rgb(to), 1.),
        ))
        .child(icon(row.kind.icon(), 20., 0xffffff))
        .into_any_element()
}

fn small_button(id: (&'static str, usize), path: &'static str, color: u32, on_click: Handler) -> impl IntoElement {
    div()
        .id(id)
        .size(px(26.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .cursor_pointer()
        .hover(|d| d.bg(rgba(0xffffff14)))
        .on_click(move |ev, window, cx| {
            cx.stop_propagation();
            on_click(ev, window, cx)
        })
        .child(icon(path, 14., color))
}

fn row(index: usize, row: RowView) -> impl IntoElement {
    let on_pick = row.on_pick.clone();
    let selected = row.selected;
    div()
        .id(("row", index))
        .group("row")
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(12.))
        .px(px(10.))
        .py(px(8.))
        .rounded(px(12.))
        .cursor_pointer()
        .border_1()
        .border_color(if selected { rgba(0xfbbf2466) } else { rgba(0x00000000) })
        .when(selected, |d| d.bg(rgba(0xffffff12)))
        .when(!selected, |d| d.hover(|d| d.bg(rgba(0xffffff0a))))
        .on_click(move |ev, window, cx| on_pick(ev, window, cx))
        .child(tile(&row))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(17.))
                        .text_color(rgb(TEXT))
                        .line_clamp(2)
                        .child(row.title.clone()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .when(row.pinned, |d| d.child(icon("icons/pin.svg", 11., ACCENT_FROM)))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(MUTED))
                                .truncate()
                                .child(row.detail.clone()),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(2.))
                .invisible()
                .when(selected, |d| d.visible())
                .group_hover("row", |d| d.visible())
                .child(small_button(
                    ("pin", index),
                    "icons/pin.svg",
                    if row.pinned { ACCENT_FROM } else { MUTED },
                    row.on_pin.clone(),
                ))
                .child(small_button(("delete", index), "icons/x.svg", MUTED, row.on_delete.clone())),
        )
}

fn subtitle_row(subtitle: String, shortcut: String, recording: bool, on_shortcut: Handler) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .text_color(rgb(MUTED))
        .child(subtitle)
        .child("·")
        .child("Open with")
        .child(
            div()
                .id("shortcut")
                .px(px(6.))
                .py(px(1.))
                .rounded(px(6.))
                .cursor_pointer()
                .border_1()
                .when(recording, |d| d.border_color(rgba(0xfbbf2499)).text_color(rgb(ACCENT_FROM)))
                .when(!recording, |d| {
                    d.border_color(rgba(0xffffff1f))
                        .text_color(rgb(TEXT))
                        .hover(|d| d.bg(rgba(0xffffff14)))
                })
                .on_click(move |ev, window, cx| on_shortcut(ev, window, cx))
                .child(if recording { "Press new shortcut".to_string() } else { shortcut }),
        )
}

fn header(header: Header) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(22.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xffffff))
                        .child("Copia"),
                )
                .child(subtitle_row(header.subtitle, header.shortcut, header.recording, header.on_shortcut))
                .when_some(header.shortcut_error, |d, err| {
                    d.child(div().text_size(px(11.)).text_color(rgb(0xfcd34d)).child(err))
                }),
        )
        .when_some(header.on_lock, |d, on_lock| {
            d.child(
                div()
                    .id("lock")
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(10.))
                    .py(px(5.))
                    .rounded_full()
                    .cursor_pointer()
                    .bg(rgba(0xffffff0d))
                    .border_1()
                    .border_color(rgba(0xffffff17))
                    .hover(|d| d.bg(rgba(0xffffff17)))
                    .on_click(move |ev, window, cx| on_lock(ev, window, cx))
                    .child(icon("icons/lock.svg", 12., TEXT))
                    .child(div().text_size(px(12.)).text_color(rgb(TEXT)).child("Lock")),
            )
        })
}

fn locked(waiting: bool, failed: bool, on_unlock: Handler) -> impl IntoElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(14.))
        .child(
            div()
                .size(px(72.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0xfbbf241a))
                .border_1()
                .border_color(rgba(0xfbbf2440))
                .child(icon("icons/lock.svg", 30., ACCENT_FROM)),
        )
        .child(
            div()
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT))
                .child("History is locked"),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(MUTED))
                .child(if failed {
                    "That didn't work. Try again."
                } else {
                    "Use Touch ID or your Mac password to open it."
                }),
        )
        .child(
            div()
                .id("unlock")
                .mt(px(6.))
                .px(px(18.))
                .py(px(8.))
                .rounded_full()
                .cursor_pointer()
                .bg(accent())
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(0x1a1206))
                .when(waiting, |d| d.opacity(0.6))
                .on_click(move |ev, window, cx| on_unlock(ev, window, cx))
                .child(if waiting { "Waiting for Touch ID" } else { "Unlock" }),
        )
}

fn search_box(search: &Entity<InputState>) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(36.))
        .px(px(12.))
        .rounded(px(10.))
        .bg(rgba(0x00000040))
        .border_1()
        .border_color(rgba(0xffffff17))
        .child(icon("icons/search.svg", 14., MUTED))
        .child(
            div()
                .flex_1()
                .text_size(px(13.))
                .text_color(rgb(TEXT))
                .child(Input::new(search)),
        )
}

fn tab(id: &'static str, label: String, active: bool, pinned: bool, on_tab: TabHandler) -> impl IntoElement {
    div()
        .id(id)
        .px(px(12.))
        .py(px(4.))
        .rounded_full()
        .cursor_pointer()
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .when(active, |d| d.bg(rgba(0xffffff17)).text_color(rgb(TEXT)))
        .when(!active, |d| d.text_color(rgb(MUTED)).hover(|d| d.text_color(rgb(TEXT))))
        .on_click(move |_, window, cx| on_tab(pinned, window, cx))
        .child(label)
}

fn tabs(pinned_only: bool, pinned_count: usize, on_tab: TabHandler) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(tab("tab-history", "History".into(), !pinned_only, false, on_tab.clone()))
        .child(tab("tab-pinned", format!("Pinned  {pinned_count}"), pinned_only, true, on_tab))
        .child(
            div()
                .flex_1()
                .flex()
                .justify_end()
                .text_size(px(11.))
                .text_color(rgb(FAINT))
                .child("Tab switches  ·  ⌘P pins"),
        )
}

fn hint(on_click: Handler) -> impl IntoElement {
    div()
        .id("ax-hint")
        .px(px(12.))
        .py(px(8.))
        .rounded(px(10.))
        .cursor_pointer()
        .bg(rgba(0xfbbf2414))
        .border_1()
        .border_color(rgba(0xfbbf2433))
        .text_size(px(12.))
        .text_color(rgb(0xfcd34d))
        .on_click(move |ev, window, cx| on_click(ev, window, cx))
        .child("Allow Copia in Accessibility settings so Enter pastes into your app. Until then it only copies.")
}

fn list(rows: Vec<RowView>, empty: &'static str, scroll: ScrollHandle) -> AnyElement {
    if rows.is_empty() {
        return div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(13.))
            .text_color(rgb(MUTED))
            .child(empty)
            .into_any_element();
    }
    div()
        .id("rows")
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(2.))
        .overflow_y_scroll()
        .track_scroll(&scroll)
        .children(rows.into_iter().enumerate().map(|(i, r)| row(i, r)))
        .into_any_element()
}

fn switch(on: bool) -> impl IntoElement {
    div()
        .w(px(30.))
        .h(px(18.))
        .p(px(2.))
        .flex()
        .items_center()
        .when(on, |d| d.justify_end().bg(accent()))
        .when(!on, |d| d.bg(rgba(0xffffff14)))
        .rounded_full()
        .child(div().size(px(14.)).rounded_full().bg(rgb(0xffffff)))
}

fn footer_link(id: &'static str, label: String, on_click: Handler) -> impl IntoElement {
    div()
        .id(id)
        .px(px(8.))
        .py(px(4.))
        .rounded(px(6.))
        .cursor_pointer()
        .text_size(px(12.))
        .text_color(rgb(MUTED))
        .hover(|d| d.text_color(rgb(TEXT)))
        .on_click(move |ev, window, cx| on_click(ev, window, cx))
        .child(label)
}

pub fn lock_label(minutes: u32) -> String {
    match minutes {
        60 => "Lock after 1 hour idle".to_string(),
        m => format!("Lock after {m} min idle"),
    }
}

fn footer(f: Footer) -> impl IntoElement {
    let on = f.login == 1 || f.login == 2;
    let on_toggle = f.on_toggle_login.clone();
    let on_approve = f.on_approve_login.clone();
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .child(
                    div()
                        .id("login")
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .px(px(8.))
                        .py(px(4.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .hover(|d| d.text_color(rgb(TEXT)))
                        .on_click(move |ev, window, cx| on_toggle(ev, window, cx))
                        .child(switch(on))
                        .child("Open at login"),
                )
                .when(f.login == 2, |d| {
                    d.child(
                        div()
                            .id("approve")
                            .cursor_pointer()
                            .text_size(px(11.))
                            .text_color(rgb(FAINT))
                            .hover(|d| d.text_color(rgb(ACCENT_FROM)))
                            .on_click(move |ev, window, cx| on_approve(ev, window, cx))
                            .child("Approve in Settings"),
                    )
                }),
        )
        .child(footer_link("lock-after", lock_label(f.lock_after_minutes), f.on_cycle_lock))
        .child(footer_link("quit", "Quit".to_string(), Rc::new(|_, _, cx| cx.quit())))
}

pub fn content(head: Header, body: Body, foot: Footer) -> impl IntoElement {
    let main = match body {
        Body::Locked { waiting, failed, on_unlock } => locked(waiting, failed, on_unlock).into_any_element(),
        Body::Unlocked {
            search,
            pinned_only,
            pinned_count,
            on_tab,
            rows,
            empty,
            scroll,
            accessibility_hint,
        } => div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(search_box(&search))
            .child(tabs(pinned_only, pinned_count, on_tab))
            .when_some(accessibility_hint, |d, h| d.child(hint(h)))
            .child(list(rows, empty, scroll))
            .into_any_element(),
    };
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(12.))
        .px(px(16.))
        .pt(px(18.))
        .pb(px(12.))
        .rounded(px(16.))
        .border_1()
        .border_color(rgba(0xffffff17))
        .bg(linear_gradient(
            160.,
            linear_color_stop(rgb(0x1a1712), 0.),
            linear_color_stop(rgb(0x08080a), 1.),
        ))
        .child(header(head))
        .child(main)
        .child(footer(foot))
}
