//! The command palette: every action and custom command, found by typing part of its name.

use super::*;

/// How many rows are seen at once.
const ROWS: usize = 10;

pub(super) struct Commands {
    opened: Instant,
    picked: usize,
    ready: bool,
    closing: Option<Instant>,
    scroll: gpui::ScrollHandle,
    /// What was typed the last time it was drawn.
    typed: String,
}

/// One row: icon, name, shortcut and what it does.
struct Command {
    icon: Lucide,
    name: String,
    keys: String,
    action: Action,
}

impl Explorer {
    pub(super) fn open_palette(&mut self) {
        self.palette = Some(Commands { opened: Instant::now(), picked: 0, ready: false, closing: None, scroll: Default::default(), typed: String::new() });
    }

    /// Empties and focuses the field on opening.
    pub(super) fn sync_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.palette.as_mut().filter(|p| !p.ready) {
            open.ready = true;
            self.command.update(cx, |s, cx| {
                s.set_placeholder(tr("Type a command", "Escribe un comando"), window, cx);
                s.set_value("", window, cx);
                s.focus(window, cx);
            });
        }
    }

    /// The commands whose name has every word typed. Those that need a selection only show with one.
    fn commands(&self, cx: &mut Context<Self>) -> Vec<Command> {
        let typed = self.command.read(cx).value().to_lowercase();
        let wanted: Vec<&str> = typed.split_whitespace().collect();
        let config = &self.app.config;
        let builtins = config::BUILTINS.iter().filter(|id| **id != "command_palette").filter_map(|id| {
            let ((icon, name), action) = (builtin_meta(id)?, self.app.builtin_action(id, None)?);
            let keys = config.shortcuts_of(id).first().map_or_else(String::new, config::Shortcut::label);
            Some(Command { icon, name: name.to_owned(), keys, action })
        });
        let custom = config.commands.iter().map(|c| {
            let keys = config.command_shortcuts_of(&c.id).first().map_or_else(String::new, config::Shortcut::label);
            Command { icon: Lucide::SquareTerminal, name: c.name.clone(), keys, action: Action::RunCommand(c.id.clone()) }
        });
        let mut seen = std::collections::HashSet::new();
        builtins.chain(custom).filter(|c| {
            let name = c.name.to_lowercase();
            wanted.iter().all(|word| name.contains(word)) && seen.insert(name)
        }).collect()
    }

    fn move_command(&mut self, down: bool, cx: &mut Context<Self>) {
        let count = self.commands(cx).len();
        if let Some(open) = self.palette.as_mut().filter(|_| count > 0) {
            open.picked = (open.picked.min(count - 1) + if down { 1 } else { count - 1 }) % count;
            open.scroll.scroll_to_item(open.picked);
            cx.stop_propagation();
            cx.notify();
        }
    }

    /// Runs the picked command, or `chosen`.
    pub(super) fn palette_accept(&mut self, chosen: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picked) = self.palette.as_ref().filter(|p| p.closing.is_none()).map(|p| p.picked) else { return };
        let mut found = self.commands(cx);
        if found.is_empty() {
            return;
        }
        let command = found.swap_remove(chosen.unwrap_or(picked).min(found.len() - 1));
        self.close_palette(window, cx);
        self.act(command.action, cx);
        cx.notify();
    }

    /// Starts closing it. True if it was open. The keys go back to the list at once: the command may move them on.
    pub(super) fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(open) = self.palette.as_mut().filter(|p| p.closing.is_none()) else { return false };
        open.closing = Some(Instant::now());
        window.focus(&self.focus, cx);
        true
    }

    pub(super) fn palette_view(&mut self, window: &mut Window, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.palette.as_ref()?.closing.is_some_and(|at| self.progress(at) >= 1.0) {
            self.palette = None;
        }
        self.palette.as_ref()?;
        let found = self.commands(cx);
        let typed = self.command.read(cx).value().to_string();
        let open = self.palette.as_mut()?;
        // Another search starts from its first result.
        if open.typed != typed {
            open.typed = typed;
            open.picked = 0;
            open.scroll.scroll_to_item(0);
        }
        let scroll = open.scroll.clone();
        let open = self.palette.as_ref()?;
        let (picked, opening, closing) = (open.picked.min(found.len().saturating_sub(1)), self.progress(open.opened), open.closing.map(|at| self.progress(at)));
        if opening < 1.0 || closing.is_some() {
            window.request_animation_frame();
        }
        let dim = |text: String| div().text_size(px(12.0)).text_color(rgb(p.dim)).child(text);
        let field = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(36.0))
            .px(px(10.0))
            .rounded(px(theme::round(8.0)))
            .bg(glass(p.field))
            .child(lucide(Lucide::Search, 15.0).text_color(rgb(p.dim)))
            .child(div().flex_1().min_w_0().child(talis_shared::controls::field(&self.command)));
        // Whole rows: the frame does not cut the ones scrolled to. The space on the right is for the scroll bar.
        let height = ROWS as f32 * 34.0 + (ROWS - 1) as f32 * 2.0;
        let long = found.len() > ROWS;
        let mut list = div().id("commands").flex().flex_col().gap(px(2.0)).max_h(px(height)).overflow_y_scroll().track_scroll(&scroll).when(long, |l| l.pr(px(10.0)));
        for (i, command) in found.iter().enumerate() {
            list = list.child(
                div()
                    .id(("command", i))
                    .role(Role::Button)
                    .aria_label(command.name.clone())
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(10.0))
                    .h(px(34.0))
                    .px(px(10.0))
                    .rounded(px(theme::round(8.0)))
                    .cursor_pointer()
                    .map(|r| if i == picked { r.bg(glass(p.selected)) } else { r.hover(|s| s.bg(rgb(p.hover))) })
                    .child(lucide(command.icon, 16.0).text_color(rgb(p.accent_text)))
                    .child(div().flex_1().min_w_0().truncate().child(command.name.clone()))
                    .child(dim(command.keys.clone()).flex_none())
                    .on_click(cx.listener(move |this, _, window, cx| this.palette_accept(Some(i), window, cx))),
            );
        }
        if found.is_empty() {
            list = list.child(dim(tr("No command matches.", "Ningún comando coincide.").to_owned()));
        }
        let panel = div()
            .gap(px(8.0))
            .child(field)
            .child(div().relative().child(list).when(long, |l| l.child(div().absolute().inset_0().child(Scrollbar::vertical(&scroll).viewport_from_layout().mode(gpui_component::scroll::ScrollbarMode::Always)))))
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| this.move_command(false, cx)))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| this.move_command(true, cx)));
        let (veil, panel) = popup("palette-veil", 520.0, opening, closing, p, panel);
        let veil = veil
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.close_palette(window, cx);
                    cx.notify();
                }),
            )
            .child(panel);
        Some(veil.into_any_element())
    }
}
