use std::rc::Rc;
use std::sync::Arc;

use copia::history::Entry;
use copia::store::{now_ms, Content, Item};
use copia::ui::{self, Body, Footer, Header, Icons, RowView};
use gpui_kit::base::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::test::TestWindowExt;
use gpui_kit::*;

struct Shot {
    locked: bool,
    search: Entity<InputState>,
    entries: Vec<Entry>,
}

fn sample(content: Content, source: &str, minutes_ago: u64, pinned: bool) -> Entry {
    let mut item = Item::new(content, Some(source.to_string()));
    item.created_ms = now_ms() - minutes_ago * 60_000;
    item.pinned = pinned;
    Entry::new(item)
}

fn entries() -> Vec<Entry> {
    let icon = std::fs::read("design/AppIcon.png").unwrap_or_default();
    vec![
        sample(Content::text("Thanks, I'll send the signed contract over before Friday. Can you confirm the delivery address is still the Malmö office?".into()), "Mail", 0, false),
        sample(Content::Link("https://github.com/mrguamos/volara/releases/latest".into()), "Safari", 3, false),
        sample(Content::image(&icon, icon.clone()), "Preview", 12, false),
        sample(Content::text("SELECT id, created_at FROM rounds WHERE status = 'open' ORDER BY created_at DESC LIMIT 20;".into()), "Terminal", 40, true),
        sample(Content::Files(vec!["/Users/me/Documents/Invoice-2026-11.pdf".into(), "/Users/me/Documents/Receipt.pdf".into()]), "Finder", 95, false),
        sample(Content::text("Monday standup moved to 9:30".into()), "Slack", 60 * 26, true),
    ]
}

impl Render for Shot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let noop: ui::Handler = Rc::new(|_, _, _| {});
        let body = if self.locked {
            Body::Locked { waiting: true, failed: false, on_unlock: noop.clone() }
        } else {
            Body::Unlocked {
                search: self.search.clone(),
                pinned_only: false,
                pinned_count: self.entries.iter().filter(|e| e.item.pinned).count(),
                on_tab: Rc::new(|_, _, _| {}),
                rows: self
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(i, e)| RowView {
                        kind: e.kind,
                        title: e.title.clone(),
                        detail: e.detail(),
                        thumb: e.thumb.clone(),
                        pinned: e.item.pinned,
                        selected: i == 0,
                        on_pick: noop.clone(),
                        on_pin: noop.clone(),
                        on_delete: noop.clone(),
                    })
                    .collect(),
                empty: "",
                scroll: ScrollHandle::new(),
                accessibility_hint: None,
            }
        };
        let subtitle = if self.locked {
            "Locked".to_string()
        } else {
            format!("{} items", self.entries.len())
        };
        ui::content(
            Header {
                subtitle,
                shortcut: "⇧⌘V".into(),
                recording: false,
                shortcut_error: None,
                on_shortcut: noop.clone(),
                on_lock: (!self.locked).then(|| noop.clone()),
            },
            body,
            Footer {
                login: 1,
                lock_after_minutes: 5,
                on_toggle_login: noop.clone(),
                on_approve_login: noop.clone(),
                on_cycle_lock: noop,
            },
        )
    }
}

fn round_corners(img: &mut image::RgbaImage, radius_pt: f32) {
    let (w, h) = img.dimensions();
    let r = radius_pt * w as f32 / 460.0;
    for y in 0..h {
        for x in 0..w {
            let cx = (x as f32 + 0.5).clamp(r, w as f32 - r);
            let cy = (y as f32 + 0.5).clamp(r, h as f32 - r);
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let coverage = (r - d + 0.5).clamp(0.0, 1.0);
            if coverage < 1.0 {
                let p = img.get_pixel_mut(x, y);
                p[3] = (p[3] as f32 * coverage) as u8;
            }
        }
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("output path");
    let locked = std::env::args().nth(2).as_deref() == Some("locked");
    let mut cx = HeadlessAppContext::with_platform(
        gpui_kit::platform::current_platform(true).text_system(),
        Arc::new(Icons),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.update(gpui_kit::init);
    let (handle, _) = cx
        .update(|cx| {
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: Default::default(),
                        size: size(px(460.), px(580.)),
                    })),
                    window_background: WindowBackgroundAppearance::Transparent,
                    focus: false,
                    show: false,
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
                    cx.new(|_| Shot { locked, search, entries: entries() })
                },
            )
        })
        .unwrap();
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    let mut img = cx.capture_screenshot(handle).expect("offscreen render");
    round_corners(&mut img, 16.0);
    img.save(path).unwrap();
}
