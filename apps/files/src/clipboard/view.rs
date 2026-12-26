//! The window of the history: a panel at the mouse pointer with a search box, the list and, over it, editing a
//! text, its QR code or the question before cleaning.

use std::{
    cell::RefCell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use gpui::{
    App, Bounds, Context, Entity, Image, ImageFormat, MouseButton, ObjectFit, Pixels, Point, Role, ScrollHandle, Stateful, Subscription, WeakEntity, Window as Surface,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, div, img, point, prelude::*, px, rgb, size,
};
use gpui_component::{
    Root,
    input::{Escape, InputEvent, InputState, MoveDown, MoveUp, Textarea, TextareaState},
    scroll::Scrollbar,
};
use talis_shared::{controls, modal};

use super::{Shared, platform};
use crate::{
    config,
    i18n::{tr, trf},
    theme::{self, Lucide, Palette, lucide},
};

const WIDTH: f32 = 460.0;
const HEIGHT: f32 = 540.0;
/// The search box and the buttons beside it.
const HEADER: f32 = 52.0;
const TEXT_ROW: f32 = 58.0;
const IMAGE_ROW: f32 = 106.0;
const GAP: f32 = 2.0;
/// Air kept to the edges of the screen; on Windows, also the transparent margin of the window, for the shadow.
const MARGIN: f32 = 16.0;
/// Seconds: entering, leaving and changing of view; a row that goes.
const BASE: f32 = 0.18;
const REMOVAL: f32 = 0.2;
/// How much of a text a row is given.
const PREVIEW: usize = 240;
/// The longest text a QR code holds (version 40, low correction).
const QR_LIMIT: usize = 2900;

/// The open window, if any.
pub type Window = Rc<RefCell<Option<(WindowHandle<Root>, WeakEntity<Popup>)>>>;

enum Mode {
    List,
    Edit { id: u64, input: Entity<TextareaState>, original: String },
    Qr(Arc<Image>),
    Clean,
}

pub struct Popup {
    history: Shared,
    search: Entity<InputState>,
    mode: Mode,
    /// Since when the view in sight is there.
    changed: Instant,
    found: Vec<u64>,
    selected: usize,
    /// The chosen row shows what can be done with it, since when.
    actions: Option<Instant>,
    favorites: bool,
    scroll: ScrollHandle,
    /// Rows that are leaving, and what happens when they are gone.
    leaving: Option<(Vec<u64>, Instant)>,
    /// Where the panel goes inside its window. On Linux, unknown until the pointer enters.
    at: Option<Point<Pixels>>,
    /// On Linux the window covers the screen and `at` is where the pointer is: the panel is kept inside.
    covers: bool,
    opened: Instant,
    closing: Option<Instant>,
    /// Something was chosen: once the window is gone, it is pasted.
    paste: bool,
    was_active: bool,
    animated: bool,
    dark: bool,
    _subscriptions: Vec<Subscription>,
}

fn row_height(image: bool) -> f32 {
    if image { IMAGE_ROW } else { TEXT_ROW }
}

fn plain_button(id: &'static str, icon: Lucide, label: &'static str, p: &Palette) -> Stateful<gpui::Div> {
    controls::icon_button(id, icon, label, false, p)
}

fn is_link(text: &str) -> bool {
    let text = text.trim();
    (text.starts_with("https://") || text.starts_with("http://")) && !text.contains(char::is_whitespace)
}

/// The code as a picture: black on white with its quiet zone, whatever the theme, so that any phone reads it.
fn qr_picture(text: &str) -> Option<Arc<Image>> {
    let code = qrcode::QrCode::with_error_correction_level(text, qrcode::EcLevel::L).ok()?;
    let (side, colors) = (code.width() as u32, code.to_colors());
    const QUIET: u32 = 4;
    let scale = (640 / (side + QUIET * 2)).max(1);
    let picture = image::GrayImage::from_fn((side + QUIET * 2) * scale, (side + QUIET * 2) * scale, |x, y| {
        let (x, y) = ((x / scale).wrapping_sub(QUIET), (y / scale).wrapping_sub(QUIET));
        let dark = x < side && y < side && colors[(y * side + x) as usize] == qrcode::Color::Dark;
        image::Luma([if dark { 0 } else { 255 }])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut bytes, image::ImageFormat::Png).ok()?;
    Some(Arc::new(Image::from_bytes(ImageFormat::Png, bytes.into_inner())))
}

impl Popup {
    fn new(history: Shared, at: Option<Point<Pixels>>, covers: bool, window: &mut Surface, cx: &mut Context<Self>) -> Self {
        let general = config::Config::load(&config::file()).0.general;
        let animated = match general.animations {
            config::Animations::On => true,
            config::Animations::Off => false,
            config::Animations::Auto => theme::animations_enabled(),
        };
        controls::set_animated(animated);
        let dark = match general.theme {
            config::Theme::Dark => true,
            config::Theme::Light => false,
            config::Theme::Auto => matches!(window.appearance(), gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark),
        };
        theme::apply(dark, window, cx);
        // The window covers the screen: only the panel shows. This process is the history's alone.
        gpui_component::Theme::update(cx, |theme| {
            theme.colors.background = gpui::transparent_black();
            theme.window_border = gpui::transparent_black();
        });
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Search…", "Buscar…")));
        let typed = cx.subscribe_in(&search, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => this.find(cx),
            InputEvent::PressEnter { .. } => this.pick(this.selected, window, cx),
            _ => {}
        });
        // A click somewhere else (another screen, another window) closes it.
        let activation = cx.observe_window_activation(window, |this, window, cx| match window.is_window_active() {
            true => this.was_active = true,
            false if this.was_active => this.close(window, cx),
            false => {}
        });
        search.update(cx, |input, cx| input.focus(window, cx));
        let found = history.borrow().find("", false);
        let now = Instant::now();
        Popup { history, search, mode: Mode::List, changed: now - Duration::from_secs(1), found, selected: 0, actions: None, favorites: false, scroll: ScrollHandle::new(), leaving: None, at, covers, opened: now, closing: None, paste: false, was_active: false, animated, dark, _subscriptions: vec![typed, activation] }
    }

    /// 0 to 1 along `seconds` since `since`, asking for the frames; done at once without animations.
    fn progress(&self, since: Instant, seconds: f32, window: &mut Surface) -> f32 {
        let t = if self.animated { (since.elapsed().as_secs_f32() / seconds).min(1.0) } else { 1.0 };
        if t < 1.0 {
            window.request_animation_frame();
        }
        1.0 - (1.0 - t).powi(3)
    }

    fn close(&mut self, window: &mut Surface, cx: &mut Context<Self>) {
        if self.closing.is_some() {
            return;
        }
        self.closing = Some(Instant::now());
        let wait = Duration::from_secs_f32(if self.animated { BASE } else { 0.0 });
        let paste = self.paste;
        cx.spawn_in(window, async move |_, cx| {
            cx.background_executor().timer(wait).await;
            let _ = cx.update(|window, _| window.remove_window());
            if paste {
                // The keyboard is on its way back to where it was.
                cx.background_executor().timer(Duration::from_millis(60)).await;
                cx.background_executor().spawn(async { platform::paste_keys() }).await;
            }
        })
        .detach();
        cx.notify();
    }

    /// The list again, after typing or after the history changed.
    fn find(&mut self, cx: &mut Context<Self>) {
        let typed = self.search.read(cx).value().to_string();
        self.found = self.history.borrow().find(&typed, self.favorites);
        self.selected = 0;
        self.actions = None;
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    }

    /// Something new was copied while it was open: the chosen one stays chosen.
    fn reread(&mut self, cx: &mut Context<Self>) {
        let typed = self.search.read(cx).value().to_string();
        let chosen = self.found.get(self.selected).copied();
        self.found = self.history.borrow().find(&typed, self.favorites);
        self.selected = chosen.and_then(|id| self.found.iter().position(|f| *f == id)).unwrap_or(0);
        cx.notify();
    }

    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.selected != index || self.actions.is_none() {
            self.selected = index;
            self.actions = Some(Instant::now());
            cx.notify();
        }
    }

    /// Up and down with the keys, bringing the row into sight.
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        if !matches!(self.mode, Mode::List) || self.found.is_empty() {
            return;
        }
        let index = self.selected.saturating_add_signed(by).min(self.found.len() - 1);
        self.choose(index, cx);
        let history = self.history.borrow();
        let height = |id: &u64| history.get(*id).map_or(TEXT_ROW, |i| row_height(i.is_image()));
        let top: f32 = self.found[..index].iter().map(|id| height(id) + GAP).sum();
        let bottom = top + height(&self.found[index]) + 12.0;
        let view = f32::from(self.scroll.bounds().size.height);
        let seen = -f32::from(self.scroll.offset().y);
        let to = if top < seen { top } else if bottom > seen + view { bottom - view } else { seen };
        self.scroll.set_offset(point(px(0.0), px(-to)));
    }

    /// Puts it on the clipboard, closes and pastes it where one was writing.
    fn pick(&mut self, index: usize, window: &mut Surface, cx: &mut Context<Self>) {
        if !matches!(self.mode, Mode::List) {
            return;
        }
        let copied = {
            let history = self.history.borrow();
            let Some(item) = self.found.get(index).and_then(|id| history.get(*id)) else { return };
            match item.is_image() {
                true => platform::copy_image(&history.image_path(item)),
                false => platform::copy_text(&item.text),
            }
        };
        if copied {
            self.paste = true;
            self.close(window, cx);
        }
    }

    /// The rows slide away and only then are they removed.
    fn leave(&mut self, ids: Vec<u64>, window: &mut Surface, cx: &mut Context<Self>) {
        if self.leaving.is_some() || ids.is_empty() {
            return;
        }
        self.leaving = Some((ids, Instant::now()));
        self.actions = None;
        let wait = Duration::from_secs_f32(if self.animated { REMOVAL } else { 0.0 });
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| {
                if let Some((ids, _)) = this.leaving.take() {
                    let mut history = this.history.borrow_mut();
                    match ids.as_slice() {
                        [id] => history.remove(*id),
                        _ => history.clear(),
                    }
                }
                let at = this.selected;
                this.reread(cx);
                this.selected = at.min(this.found.len().saturating_sub(1));
            });
        })
        .detach();
        cx.notify();
    }

    fn show(&mut self, mode: Mode, window: &mut Surface, cx: &mut Context<Self>) {
        match &mode {
            Mode::List => self.search.update(cx, |input, cx| input.focus(window, cx)),
            Mode::Edit { input, .. } => input.update(cx, |input, cx| input.focus(window, cx)),
            _ => {}
        }
        self.mode = mode;
        self.changed = Instant::now();
        cx.notify();
    }

    fn edit(&mut self, id: u64, window: &mut Surface, cx: &mut Context<Self>) {
        let Some(original) = self.history.borrow().get(id).map(|i| i.text.clone()) else { return };
        let text = original.clone();
        let input = cx.new(|cx| TextareaState::new(window, cx).default_value(text));
        // Save lights up as soon as something changes.
        let typed = cx.subscribe(&input, |_, _, _: &InputEvent, cx| cx.notify());
        self._subscriptions.truncate(2);
        self._subscriptions.push(typed);
        self.show(Mode::Edit { id, input, original }, window, cx);
    }

    fn save(&mut self, window: &mut Surface, cx: &mut Context<Self>) {
        let Mode::Edit { id, input, original } = &self.mode else { return };
        let text = input.read(cx).value().to_string();
        if text == *original {
            return;
        }
        self.history.borrow_mut().edit(*id, text);
        self.show(Mode::List, window, cx);
        self.reread(cx);
    }

    fn header(&self, p: &Palette, cx: &mut Context<Self>) -> gpui::Div {
        let favorites = self.favorites;
        let empty = self.history.borrow().items.iter().all(|i| i.favorite);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.0))
            .h(px(HEADER))
            .px(px(8.0))
            .border_b_1()
            .border_color(rgb(p.line))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap(px(8.0))
                    .h(px(34.0))
                    .px(px(10.0))
                    .rounded(px(theme::round(8.0)))
                    .bg(rgb(p.field))
                    .child(lucide(Lucide::Search, 15.0).text_color(rgb(p.dim)))
                    .child(div().flex_1().child(controls::field(&self.search))),
            )
            .child(
                if favorites { controls::lit_button } else { plain_button }("favorites", Lucide::Star, tr("Favorites only", "Solo favoritos"), p)
                    .size(px(32.0))
                    .when(favorites, |d| d.bg(rgb(p.selected)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.favorites = !this.favorites;
                        this.changed = Instant::now();
                        this.find(cx);
                    })),
            )
            .child(
                controls::icon_button("clean", Lucide::BrushCleaning, tr("Clean the history", "Limpiar el historial"), false, p)
                    .size(px(32.0))
                    .when(empty, |d| d.opacity(0.4))
                    .when(!empty, |d| d.on_click(cx.listener(|this, _, window, cx| this.show(Mode::Clean, window, cx)))),
            )
    }

    /// One of the buttons of the chosen row.
    fn action(id: &'static str, icon: Lucide, label: &'static str, destructive: bool, p: &Palette, cx: &mut Context<Self>, run: impl Fn(&mut Self, &mut Surface, &mut Context<Self>) + 'static) -> Stateful<gpui::Div> {
        Self::pressed(controls::icon_button(id, icon, label, destructive, p), cx, run)
    }

    /// What a button of a row does, without the row taking the press too.
    fn pressed(button: Stateful<gpui::Div>, cx: &mut Context<Self>, run: impl Fn(&mut Self, &mut Surface, &mut Context<Self>) + 'static) -> Stateful<gpui::Div> {
        button
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                run(this, window, cx);
            }))
    }

    fn row(&self, index: usize, id: u64, p: &Palette, window: &mut Surface, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let history = self.history.borrow();
        let item = history.get(id)?;
        let chosen = self.selected == index;
        let height = row_height(item.is_image());
        let gone = match &self.leaving {
            Some((ids, since)) if ids.contains(&id) => self.progress(*since, REMOVAL, window),
            _ => 0.0,
        };
        let content = match item.is_image() {
            true => div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .size_full()
                .child(img(history.thumb_path(item)).object_fit(ObjectFit::Contain).h_full().max_w(px(WIDTH - 110.0)).rounded(px(theme::round(6.0))))
                .child(div().flex_none().text_size(px(11.5)).text_color(rgb(p.dim)).child(format!("{}×{}", item.width, item.height))),
            false => {
                let preview: String = item.text.trim().chars().take(PREVIEW).collect();
                div().w_full().line_clamp(2).child(preview)
            }
        };
        let (favorite, image, link, fits) = (item.favorite, item.is_image(), is_link(&item.text), item.text.len() <= QR_LIMIT);
        // Behind the buttons, the color of the chosen row, so that the text does not run under them.
        let actions = self.actions.filter(|_| chosen && self.leaving.is_none()).map(|since| {
            let shown = self.progress(since, BASE, window);
            div()
                .absolute()
                .top(px(if image { 6.0 } else { (TEXT_ROW - 34.0) / 2.0 }))
                .right(px(6.0 - 8.0 * (1.0 - shown)))
                .opacity(shown)
                .flex()
                .items_center()
                .gap(px(4.0))
                .p(px(2.0))
                .rounded(px(theme::round(8.0)))
                .bg(rgb(p.selected))
                .when(link, |d| {
                    d.child(Self::action("open", Lucide::ExternalLink, tr("Open", "Abrir"), false, p, cx, move |this, window, cx| {
                        let link = this.history.borrow().get(id).map(|i| i.text.trim().to_owned());
                        if link.is_some_and(|link| opener::open(link).is_ok()) {
                            this.close(window, cx);
                        }
                    }))
                })
                .when(!image && fits, |d| {
                    d.child(Self::action("qr", Lucide::QrCode, tr("Show QR code", "Mostrar código QR"), false, p, cx, move |this, window, cx| {
                        let picture = this.history.borrow().get(id).and_then(|i| qr_picture(&i.text));
                        if let Some(picture) = picture {
                            this.show(Mode::Qr(picture), window, cx);
                        }
                    }))
                })
                .when(!image, |d| d.child(Self::action("edit", Lucide::Pencil, tr("Edit", "Editar"), false, p, cx, move |this, window, cx| this.edit(id, window, cx))))
                .child(Self::action("delete", Lucide::Trash2, tr("Delete", "Eliminar"), true, p, cx, move |this, window, cx| this.leave(vec![id], window, cx)))
                .child(
                    Self::pressed(
                        if favorite { controls::lit_button } else { plain_button }("star", Lucide::Star, if favorite { tr("Remove from favorites", "Quitar de favoritos") } else { tr("Add to favorites", "Agregar a favoritos") }, p),
                        cx,
                        move |this, _, cx| {
                            this.history.borrow_mut().toggle_favorite(id);
                            this.reread(cx);
                        },
                    ),
                )
        });
        let row = div()
            .id(("item", id as usize))
            .role(Role::Button)
            .aria_label(if image { trf!("Copy the image", "Copiar la imagen") } else { trf!("Copy the text", "Copiar el texto") })
            .relative()
            .flex_none()
            .h(px(height * (1.0 - gone)))
            .ml(px(60.0 * gone))
            .opacity(1.0 - gone)
            .overflow_hidden()
            .flex()
            .items_center()
            .px(px(10.0))
            .py(px(8.0))
            .rounded(px(theme::round(8.0)))
            .border_1()
            .border_color(gpui::transparent_black())
            .when(chosen, |d| d.bg(rgb(p.selected)).border_color(rgb(p.accent_text)))
            .cursor_pointer()
            .on_mouse_move(cx.listener(move |this, _, _, cx| this.choose(index, cx)))
            .on_click(cx.listener(move |this, _, window, cx| this.pick(index, window, cx)))
            .child(content)
            // A favorite says so also when it is not the chosen one.
            .when(favorite && actions.is_none(), |d| d.child(div().absolute().top(px(4.0)).right(px(6.0)).child(lucide(Lucide::Star, 11.0).text_color(rgb(p.accent_text)))))
            .children(actions);
        Some(row.into_any_element())
    }

    fn list(&self, p: &Palette, window: &mut Surface, cx: &mut Context<Self>) -> gpui::Div {
        let rows: Vec<_> = self.found.clone().into_iter().enumerate().filter_map(|(index, id)| self.row(index, id, p, window, cx)).collect();
        let empty = rows.is_empty().then(|| {
            let text = match (self.history.borrow().items.is_empty(), self.favorites) {
                (true, _) => tr("What you copy shows here.", "Lo que se copie aparece acá."),
                (false, true) => tr("No favorites.", "Sin favoritos."),
                (false, false) => tr("No results", "Sin resultados"),
            };
            div().flex().justify_center().pt(px(40.0)).text_color(rgb(p.dim)).child(text)
        });
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(div().id("list").size_full().overflow_y_scroll().track_scroll(&self.scroll).flex().flex_col().gap(px(GAP)).p(px(6.0)).children(rows).children(empty))
            .child(div().absolute().inset_0().child(Scrollbar::vertical(&self.scroll).viewport_from_layout()))
    }

    fn editor(&self, input: &Entity<TextareaState>, original: &str, p: &Palette, cx: &mut Context<Self>) -> gpui::Div {
        let changed = input.read(cx).value() != original;
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(10.0))
            .p(px(10.0))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .p(px(6.0))
                    .rounded(px(theme::round(8.0)))
                    .bg(rgb(p.surface))
                    .border_1()
                    .border_color(rgb(p.accent_text))
                    .child(Textarea::new(input).appearance(false).h_full().text_size(px(13.5))),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_end()
                    .gap(px(8.0))
                    .child(modal::pill("cancel", tr("Cancel", "Cancelar"), p.field, p.text).cursor_pointer().on_click(cx.listener(|this, _, window, cx| this.show(Mode::List, window, cx))))
                    .child(
                        modal::pill("save", tr("Save", "Guardar"), p.accent, p.on_accent)
                            .when(!changed, |d| d.opacity(0.4))
                            .when(changed, |d| d.cursor_pointer().on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))),
                    ),
            )
    }

    fn code(&self, picture: &Arc<Image>, p: &Palette, cx: &mut Context<Self>) -> gpui::Div {
        let shown = self.changed.elapsed().as_secs_f32() / BASE;
        let grow = if self.animated { 1.0 - (1.0 - shown.min(1.0)).powi(3) } else { 1.0 };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(px(14.0))
            .child(img(picture.clone()).size(px(360.0 * (0.85 + 0.15 * grow))).rounded(px(theme::round(8.0))))
            .child(modal::pill("back", tr("Back", "Volver"), p.field, p.text).cursor_pointer().on_click(cx.listener(|this, _, window, cx| this.show(Mode::List, window, cx))))
    }

    fn question(&self, p: &Palette, window: &mut Surface, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let opening = self.progress(self.changed, BASE * 1.3, window);
        let count = self.history.borrow().items.iter().filter(|i| !i.favorite).count();
        let cancel = modal::pill("keep", tr("Cancel", "Cancelar"), p.field, p.text).cursor_pointer().on_click(cx.listener(|this, _, window, cx| this.show(Mode::List, window, cx)));
        let accept = modal::pill("clean-all", tr("Delete", "Eliminar"), p.danger_fill, p.on_accent).cursor_pointer().on_click(cx.listener(|this, _, window, cx| {
            let mut gone: Vec<u64> = this.history.borrow().items.iter().filter(|i| !i.favorite).map(|i| i.id).collect();
            // More than one in the list means the whole cleaning (see `leave`).
            gone.push(0);
            this.show(Mode::List, window, cx);
            this.leave(gone, window, cx);
        }));
        let what = match count {
            1 => tr("1 item will be removed.", "Se va a eliminar 1 elemento.").to_owned(),
            _ => trf!("{count} items will be removed.", "Se van a eliminar {count} elementos."),
        };
        let panel = modal::question(tr("Clean the history", "Limpiar el historial"), what, tr("Favorites are kept.", "Los favoritos se conservan."), cancel, accept, p);
        let (veil, panel) = modal::popup("question", WIDTH - 80.0, opening, None, p, panel);
        veil.child(panel)
    }
}

impl Render for Popup {
    fn render(&mut self, window: &mut Surface, cx: &mut Context<Self>) -> impl IntoElement {
        // Nothing in sight until the pointer says where: it enters the window as soon as it is there.
        let Some(at) = self.at else {
            return div().size_full().on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, cx| {
                this.at = Some(event.position);
                this.opened = Instant::now();
                cx.notify();
            }));
        };
        let p = theme::palette(self.dark);
        let shown = match self.closing {
            Some(since) => 1.0 - self.progress(since, BASE, window),
            None => self.progress(self.opened, BASE, window),
        };
        let viewport = window.viewport_size();
        let height = HEIGHT.min(f32::from(viewport.height) - MARGIN * 2.0);
        // At the pointer; where it does not fit, to the other side of it.
        let place = |at: Pixels, long: f32, room: Pixels| {
            let (at, room) = (f32::from(at), f32::from(room));
            let start = if at + long + MARGIN > room { at - long } else { at };
            start.clamp(MARGIN, (room - long - MARGIN).max(MARGIN))
        };
        let (x, y) = match self.covers {
            true => (place(at.x, WIDTH, viewport.width), place(at.y, height, viewport.height)),
            false => (MARGIN, MARGIN),
        };
        let asking = matches!(self.mode, Mode::Clean);
        // A change of view comes in from the side.
        let arrived = if asking { 1.0 } else { self.progress(self.changed, BASE, window) };
        let body = match &self.mode {
            Mode::List | Mode::Clean => div().flex().flex_col().size_full().child(self.header(&p, cx)).child(self.list(&p, window, cx)),
            Mode::Edit { input, original, .. } => div().flex().flex_col().size_full().child(self.editor(input, original, &p, cx)),
            Mode::Qr(picture) => div().flex().flex_col().size_full().child(self.code(picture, &p, cx)),
        };
        let question = asking.then(|| self.question(&p, window, cx));
        let panel = div()
            .absolute()
            .left(px(x))
            .top(px(y - 10.0 * (1.0 - shown)))
            .w(px(WIDTH))
            .h(px(height))
            .opacity(shown)
            .overflow_hidden()
            .rounded(px(theme::round(16.0)))
            .bg(rgb(p.chrome))
            .border_1()
            .border_color(rgb(p.line))
            .shadow_lg()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(div().size_full().relative().left(px(14.0 * (1.0 - arrived))).opacity(0.3 + 0.7 * arrived).child(body))
            .children(question);
        div()
            .size_full()
            .font_family(theme::font())
            .text_size(px(13.5))
            .text_color(rgb(p.text))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.close(window, cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(|this, _, window, cx| this.close(window, cx)))
            // The text fields take these keys for themselves.
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                if matches!(this.mode, Mode::List) {
                    this.step(1, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                if matches!(this.mode, Mode::List) {
                    this.step(-1, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                cx.stop_propagation();
                match this.mode {
                    Mode::List => this.close(window, cx),
                    _ => this.show(Mode::List, window, cx),
                }
            }))
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| match event.keystroke.key.as_str() {
                // With the code in sight no field has the keys.
                "escape" if matches!(this.mode, Mode::Qr(_) | Mode::Clean) => this.show(Mode::List, window, cx),
                "delete" if event.keystroke.modifiers.shift && matches!(this.mode, Mode::List) => {
                    let id = this.found.get(this.selected).copied();
                    this.leave(id.into_iter().collect(), window, cx);
                }
                _ => {}
            }))
            .child(panel)
    }
}

/// The history changed: an open window shows it.
pub fn refresh(open: &Window, cx: &mut App) {
    let view = open.borrow().as_ref().map(|(_, view)| view.clone());
    if let Some(view) = view {
        let _ = view.update(cx, |this, cx| this.reread(cx));
    }
}

/// Opens it at the pointer; if it was already open, closes it.
pub fn toggle(open: &Window, history: &Shared, cx: &mut App) {
    if let Some((handle, view)) = open.borrow_mut().take()
        && handle
            .update(cx, |_, window, cx| view.update(cx, |this, cx| {
                let closing = this.closing.is_some();
                this.close(window, cx);
                !closing
            }))
            .is_ok_and(|closed| closed.unwrap_or(false))
    {
        return;
    }
    // Accent, roundness and font may have changed since the last time.
    theme::load_look();
    place(open.clone(), history.clone(), cx);
}

/// Opens the window of the panel on `display`, with the panel at `at`.
fn open_window(open: Window, history: Shared, display: Option<Rc<dyn gpui::PlatformDisplay>>, bounds: Bounds<Pixels>, at: Option<Point<Pixels>>, covers: bool, kind: WindowKind, cx: &mut App) {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        display_id: display.map(|d| d.id()),
        window_background: WindowBackgroundAppearance::Transparent,
        // On the way out it no longer has focus, and GPUI would limit the animation to 30 fps.
        inactive_frame_interval: None,
        titlebar: None,
        kind,
        show: false,
        is_movable: false,
        is_resizable: false,
        ..Default::default()
    };
    let view = Rc::new(RefCell::new(None));
    let made = view.clone();
    let shown = history.clone();
    let opening = cx.open_window(options, move |window, cx| {
        let popup = cx.new(|cx| Popup::new(shown, at, covers, window, cx));
        *made.borrow_mut() = Some(popup.downgrade());
        cx.new(|cx| Root::new(popup, window, cx))
    });
    cx.spawn(async move |cx| {
        let Ok(handle) = opening.await else { return };
        let Some(view) = view.borrow_mut().take() else { return };
        let _ = handle.update(cx, |_, window, _| {
            #[cfg(windows)]
            if let Ok(raw_window_handle::RawWindowHandle::Win32(native)) = raw_window_handle::HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
                crate::system::remove_frame(native.hwnd.get());
            }
            window.activate_window();
        });
        *open.borrow_mut() = Some((handle, view.clone()));
        #[cfg(not(windows))]
        if at.is_none() {
            pointer::or_search(open, history, handle, view, cx).await;
        }
    })
    .detach();
}

/// On Wayland nothing says where the pointer is until a surface of ours is under it. The window opens on the screen in
/// use, where the pointer nearly always is, and it enters at once. If it does not, a surface that cannot be seen
/// covers each screen for an instant, and the one the pointer enters tells.
#[cfg(not(windows))]
mod pointer {
    use super::*;
    use futures::{
        StreamExt as _,
        channel::mpsc::{UnboundedSender, unbounded},
        future::{Either, select},
    };
    use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};

    struct Probe {
        screen: usize,
        found: UnboundedSender<(usize, Point<Pixels>)>,
    }

    impl Render for Probe {
        fn render(&mut self, _: &mut Surface, cx: &mut Context<Self>) -> impl IntoElement {
            div().size_full().on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, _| {
                let _ = this.found.unbounded_send((this.screen, event.position));
            }))
        }
    }

    fn cover(interactivity: KeyboardInteractivity) -> WindowKind {
        WindowKind::LayerShell(LayerShellOptions {
            namespace: "talis-clipboard".into(),
            layer: Layer::Overlay,
            anchor: Anchor::all(),
            // Over the panels of the desktop too, so that positions are those of the screen.
            exclusive_zone: Some(px(-1.0)),
            keyboard_interactivity: interactivity,
            ..Default::default()
        })
    }

    struct Nothing;

    impl Render for Nothing {
        fn render(&mut self, _: &mut Surface, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    /// The first window of a process pays for starting the graphics: one that is not seen pays it beforehand.
    pub fn warm_up(cx: &mut App) {
        let bounds = Bounds::new(point(px(0.0), px(0.0)), size(px(1.0), px(1.0)));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_background: WindowBackgroundAppearance::Transparent,
            titlebar: None,
            kind: WindowKind::LayerShell(LayerShellOptions { namespace: "talis-clipboard".into(), layer: Layer::Background, keyboard_interactivity: KeyboardInteractivity::None, ..Default::default() }),
            ..Default::default()
        };
        let opening = cx.open_window(options, |_, cx| cx.new(|_| Nothing));
        cx.spawn(async move |cx| {
            let Ok(handle) = opening.await else { return };
            cx.background_executor().timer(Duration::from_millis(300)).await;
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        })
        .detach();
    }

    pub fn place(open: Window, history: Shared, cx: &mut App) {
        // No display: the compositor picks the one in use, and gives the window its size.
        let bounds = cx.primary_display().map_or_else(|| Bounds::new(point(px(0.0), px(0.0)), size(px(1920.0), px(1080.0))), |d| d.bounds());
        open_window(open, history, None, bounds, None, true, cover(KeyboardInteractivity::OnDemand), cx);
    }

    /// The window just opened did not get the pointer: it is on another screen.
    pub async fn or_search(open: Window, history: Shared, handle: WindowHandle<Root>, view: WeakEntity<Popup>, cx: &mut gpui::AsyncApp) {
        cx.background_executor().timer(Duration::from_millis(60)).await;
        let lost = view.read_with(cx, |popup, _| popup.at.is_none() && popup.closing.is_none()).unwrap_or(false);
        if lost {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
            open.borrow_mut().take();
            cx.update(|cx| search(open, history, cx));
        }
    }

    fn search(open: Window, history: Shared, cx: &mut App) {
        let displays = cx.displays();
        let (send, mut found) = unbounded();
        let probes: Vec<_> = displays
            .iter()
            .enumerate()
            .map(|(screen, display)| {
                let options = WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(display.bounds())),
                    display_id: Some(display.id()),
                    window_background: WindowBackgroundAppearance::Transparent,
                    titlebar: None,
                    kind: cover(KeyboardInteractivity::None),
                    is_movable: false,
                    is_resizable: false,
                    ..Default::default()
                };
                let send = send.clone();
                cx.open_window(options, move |_, cx| cx.new(|_| Probe { screen, found: send }))
            })
            .collect();
        cx.spawn(async move |cx| {
            let mut windows = Vec::new();
            for probe in probes {
                windows.extend(probe.await.ok());
            }
            // The first of the list wins the wait: nobody answers where there are no layers.
            let timer = cx.background_executor().timer(Duration::from_millis(250));
            let at = match select(found.next(), timer).await {
                Either::Left((at, _)) => at,
                Either::Right(_) => None,
            };
            cx.update(|cx| {
                for probe in windows {
                    let _ = probe.update(cx, |_, window, _| window.remove_window());
                }
                let display = at.map(|(screen, _)| displays[screen].clone()).or_else(|| cx.primary_display());
                let bounds = display.as_ref().map_or_else(|| Bounds::new(point(px(0.0), px(0.0)), size(px(1920.0), px(1080.0))), |d| d.bounds());
                let at = at.map_or_else(|| point((bounds.size.width - px(WIDTH)) / 2.0, bounds.size.height * 0.2), |(_, at)| at);
                open_window(open, history, display, bounds, Some(at), true, cover(KeyboardInteractivity::OnDemand), cx);
            });
        })
        .detach();
    }
}

#[cfg(not(windows))]
use pointer::place;
#[cfg(not(windows))]
pub use pointer::warm_up;

/// Windows says where the pointer is: the window is just the panel, there.
#[cfg(windows)]
fn place(open: Window, history: Shared, cx: &mut App) {
    use windows_sys::Win32::{
        Foundation::POINT,
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
        UI::{
            HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
            WindowsAndMessaging::GetCursorPos,
        },
    };
    let (monitor, inside) = unsafe {
        let mut mouse = POINT { x: 0, y: 0 };
        GetCursorPos(&mut mouse);
        let monitor = MonitorFromPoint(mouse, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(monitor, &mut info);
        let (mut dpi, mut other) = (96u32, 96u32);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut other);
        let scale = dpi as f32 / 96.0;
        (monitor as u64, point(px((mouse.x - info.rcMonitor.left) as f32 / scale), px((mouse.y - info.rcMonitor.top) as f32 / scale)))
    };
    // On Windows GPUI names each display by its handle.
    let display = cx.displays().into_iter().find(|d| u64::from(d.id()) == monitor).or_else(|| cx.primary_display());
    let screen = display.as_ref().map_or_else(|| Bounds::new(point(px(0.0), px(0.0)), size(px(1920.0), px(1080.0))), |d| d.bounds());
    let window = size(px(WIDTH + MARGIN * 2.0), px(HEIGHT + MARGIN * 2.0));
    let along = |at: Pixels, long: Pixels, room: Pixels| (if at + long > room { at - long } else { at }).max(px(0.0)).min(room - long);
    let origin = point(screen.origin.x + along(inside.x, window.width, screen.size.width), screen.origin.y + along(inside.y, window.height, screen.size.height));
    open_window(open, history, display, Bounds::new(origin, window), Some(point(px(0.0), px(0.0))), false, WindowKind::PopUp, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_and_codes() {
        assert!(is_link(" https://example.com/a \n"));
        assert!(!is_link("https://example.com/a b"));
        assert!(!is_link("file:///etc/passwd"));
        assert!(qr_picture(&"x".repeat(QR_LIMIT)).is_some());
        assert!(qr_picture(&"x".repeat(5000)).is_none());
    }
}
