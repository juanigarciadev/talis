//! The card that says what just happened: a small window the desktop keeps on top, in the chosen corner. It is its
//! own short-lived program (`--toast`), so that the recorder never loads an interface.

use std::{path::PathBuf, time::Duration};

use gpui::{
    App, Bounds, Context, FontWeight, IntoElement, MouseButton, Render, Window, WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions, div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions},
    point, prelude::*, px, rgb, size,
};
use talis_shared::theme::{self, Lucide, lucide};

use crate::config;

const STAY: Duration = Duration::from_millis(3500);

struct Card {
    title: String,
    detail: String,
    file: Option<PathBuf>,
}

impl Render for Card {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette(true);
        let file = self.file.clone();
        div()
            .id("card")
            .size_full()
            .flex()
            .items_center()
            .gap(px(14.0))
            .px(px(16.0))
            .rounded(px(12.0))
            .bg(rgb(p.chrome))
            .font_family("Inter")
            .text_color(rgb(p.text))
            .child(div().text_color(rgb(p.accent)).child(lucide(Lucide::Clapperboard, 30.0)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(div().text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).child(self.title.clone()))
                    .child(div().text_size(px(12.5)).text_color(rgb(p.dim)).truncate().child(self.detail.clone())),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(move |_, _, _, cx| {
                if let Some(file) = &file {
                    let _ = std::process::Command::new("xdg-open").arg(file).spawn();
                }
                cx.quit();
            }))
    }
}

pub fn run(title: String, detail: String, file: Option<PathBuf>) {
    theme::load_look();
    gpui_platform::application().with_assets(gpui_kit_assets::Assets).run(move |cx: &mut App| {
        gpui_component::init(cx);
        theme::load_fonts(cx);
        let corner = config::current().corner;
        let anchor = if corner & 2 == 0 { Anchor::TOP } else { Anchor::BOTTOM } | if corner & 1 == 0 { Anchor::LEFT } else { Anchor::RIGHT };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds { origin: point(px(0.0), px(0.0)), size: size(px(330.0), px(78.0)) })),
            titlebar: None,
            focus: false,
            window_background: WindowBackgroundAppearance::Transparent,
            app_id: Some("dev.talis.Replay".into()),
            kind: WindowKind::LayerShell(LayerShellOptions {
                namespace: "talis-replay".into(),
                layer: Layer::Overlay,
                anchor,
                margin: Some((px(16.0), px(16.0), px(16.0), px(16.0))),
                keyboard_interactivity: KeyboardInteractivity::None,
                ..Default::default()
            }),
            ..Default::default()
        };
        // On a desktop without that kind of window nothing shows, and this ends the same.
        cx.open_window(options, |_, cx| cx.new(|_| Card { title, detail, file })).detach();
        cx.spawn(async move |cx| {
            cx.background_executor().timer(STAY).await;
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}
