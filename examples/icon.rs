use std::sync::Arc;

use copia::ui::Icons;
use gpui_kit::prelude::*;
use gpui_kit::test::TestWindowExt;
use gpui_kit::*;

const BODY: f32 = 412.;

fn glow(color: u32, blur: f32, spread: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: rgba(color).into(),
        offset: point(px(0.), px(0.)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    }]
}

fn card(width: f32, top: f32, from: u32, to: u32) -> Div {
    div()
        .absolute()
        .top(px(top))
        .left(px((BODY - width) / 2.))
        .w(px(width))
        .h(px(150.))
        .rounded(px(28.))
        .bg(linear_gradient(160., linear_color_stop(rgba(from), 0.), linear_color_stop(rgba(to), 1.)))
}

struct Icon;

impl Render for Icon {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size(px(BODY))
            .overflow_hidden()
            .bg(linear_gradient(160., linear_color_stop(rgb(0x2a2317), 0.), linear_color_stop(rgb(0x08080a), 1.)))
            .child(card(196., 92., 0xffffff1f, 0xffffff0a))
            .child(card(232., 128., 0xffffff33, 0xffffff14))
            .child(
                card(268., 168., 0xfbbf24ff, 0xf97316ff)
                    .shadow(glow(0xf9731666, 40., 0.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .size(px(84.))
                            .rounded_full()
                            .bg(rgba(0x1a120633))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(svg().path("icons/lock.svg").size(px(48.)).text_color(rgb(0x1a1206))),
                    ),
            )
    }
}

fn main() {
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
                        size: size(px(BODY), px(BODY)),
                    })),
                    focus: false,
                    show: false,
                    ..Default::default()
                },
                cx,
                |_, cx| cx.new(|_| Icon),
            )
        })
        .unwrap();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    let path = std::env::args().nth(1).expect("output path");
    cx.capture_screenshot(handle).expect("offscreen render").save(path).unwrap();
}
