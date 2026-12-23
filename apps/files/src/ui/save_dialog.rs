//! "Save as" for the other programs of the suite, instead of the system's dialog: `talis-files --save-as <path>` opens
//! it on the folder and name of that path, prints what was chosen and ends; closed or cancelled, it ends with 1.

use gpui::Focusable as _;

use super::*;

struct Item {
    path: PathBuf,
    is_dir: bool,
    modified: Option<SystemTime>,
}

/// The formats a picture can be saved in; the first is the one offered.
const FORMATS: [&str; 4] = ["png", "jpg", "webp", "bmp"];

struct SaveAs {
    dir: PathBuf,
    /// The folders visited, and which one is shown.
    history: Vec<PathBuf>,
    at: usize,
    hidden: bool,
    /// What is typed to find something in this folder and the ones inside, and the walk that answers.
    query: Entity<InputState>,
    search: Option<extras::Search>,
    wake: Wake,
    /// The menu of a row: which, and where the mouse was.
    menu: Option<(usize, Point<Pixels>)>,
    /// What the name being asked for renames; none, a folder to make.
    renaming: Option<PathBuf>,
    /// Folders by name, then the files of the same kind as the one being saved, newest first.
    entries: Vec<Item>,
    extension: String,
    name: Entity<InputState>,
    /// The path being typed over the one shown.
    address: Option<Entity<InputState>>,
    /// The name of a new folder, while it is being asked for.
    folder: Option<Entity<InputState>>,
    /// The row chosen with the mouse or the arrows.
    picked: Option<usize>,
    /// Pressing Save again writes over it.
    replacing: Option<PathBuf>,
    problem: Option<String>,
    /// The favorites of Files and the drives.
    favorites: Vec<PathBuf>,
    drives: Vec<(String, PathBuf)>,
    thumbs: extras::Thumbs,
    scroll: UniformListScrollHandle,
    dark: bool,
    _typing: [Subscription; 2],
}

/// Whether a name has what the system does not take in one.
fn bad_name(name: &str) -> bool {
    let reserved: &[char] = if cfg!(windows) { &['\\', '/', ':', '*', '?', '"', '<', '>', '|'] } else { &['/'] };
    name.contains(reserved)
}

/// Whether a file is of the kind being saved.
fn of_kind(path: &Path, extension: &str) -> bool {
    path.extension().is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case(extension))
}

/// The name with the extension of the chosen format. Another of the formats, typed by hand, is respected.
fn with_extension(name: &str, extension: &str) -> String {
    let typed = Path::new(name).extension().map(|x| x.to_string_lossy().to_lowercase());
    let kept = |x: &str| x == extension.to_lowercase() || (FORMATS.contains(&extension) && (FORMATS.contains(&x) || x == "jpeg"));
    match extension.is_empty() || typed.is_some_and(|x| kept(&x)) {
        true => name.to_owned(),
        false => format!("{name}.{extension}"),
    }
}

fn listing(dir: &Path, extension: &str, hidden: bool) -> Vec<Item> {
    let mut all: Vec<Item> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| hidden || !e.file_name().to_string_lossy().starts_with('.'))
        .map(|e| {
            let path = e.path();
            // Through links, as opening them would.
            let meta = fs::metadata(&path).ok();
            Item { is_dir: meta.as_ref().is_some_and(fs::Metadata::is_dir), modified: meta.and_then(|m| m.modified().ok()), path }
        })
        .filter(|item| item.is_dir || of_kind(&item.path, extension))
        .collect();
    order(&mut all);
    all
}

/// Folders by name, then files with the newest first.
fn order(items: &mut [Item]) {
    items.sort_by_cached_key(|item| (!item.is_dir, if item.is_dir { None } else { Some(std::cmp::Reverse(item.modified)) }, title(&item.path).to_lowercase()));
}

/// The favorites as Files has them: the user's own list if there is one.
fn saved_favorites() -> Vec<PathBuf> {
    let saved = fs::read_to_string(state_file()).unwrap_or_default();
    if !saved.lines().any(|l| l == "favorites=1") {
        return default_favorites();
    }
    let mut favorites = saved.lines().filter_map(|l| l.strip_prefix("favorite=")).map(PathBuf::from).filter(|p| p.is_dir()).collect();
    add_user_folders(&saved, &mut favorites);
    favorites
}

/// Where the folder last saved into is kept.
fn last_folder() -> PathBuf {
    crate::config::folder().join("save-as.txt")
}

impl SaveAs {
    fn new(suggested: &Path, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let home = std::env::home_dir().unwrap_or_default();
        let last = fs::read_to_string(last_folder()).ok().map(PathBuf::from).filter(|d| d.is_dir());
        let dir = last.or_else(|| suggested.parent().filter(|d| d.is_dir()).map(Path::to_path_buf)).unwrap_or(home);
        let extension = suggested.extension().unwrap_or_default().to_string_lossy().into_owned();
        let text = suggested.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let name = cx.new(|cx| InputState::new(window, cx).default_value(text));
        let typing = cx.subscribe_in(&name, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => {
                (this.replacing, this.problem, this.picked) = (None, None, None);
                cx.notify();
            }
            InputEvent::PressEnter { .. } => this.enter(window, cx),
            _ => {}
        });
        let query = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Search here", "Buscar aquí")));
        let searching = cx.subscribe_in(&query, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => this.find(cx),
            // The chosen one, or the first that was found.
            InputEvent::PressEnter { .. } => this.open(this.picked.unwrap_or(0), window, cx),
            _ => {}
        });
        name.update(cx, |s, cx| s.focus(window, cx));
        // A thumbnail that is ready asks to be drawn.
        let (wake, mut woken) = unbounded();
        let wake = Wake(wake);
        let thumbs = extras::Thumbs::new(wake.clone());
        cx.spawn(async move |this, cx| {
            while woken.next().await.is_some() {
                if this.update(cx, |this, cx| this.collect(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        // A drive that does not answer must not hold the window.
        let asked = cx.background_executor().spawn(async { volumes().into_iter().filter(|v| !v.root.starts_with("/boot")).map(|v| (v.name, v.root)).collect::<Vec<_>>() });
        cx.spawn(async move |this, cx| {
            let drives = asked.await;
            let _ = this.update(cx, |this, cx| {
                this.drives = drives;
                cx.notify();
            });
        })
        .detach();
        SaveAs {
            entries: listing(&dir, &extension, false),
            history: vec![dir.clone()],
            at: 0,
            hidden: false,
            query,
            search: None,
            wake,
            menu: None,
            renaming: None,
            dir,
            extension,
            name,
            address: None,
            folder: None,
            picked: None,
            replacing: None,
            problem: None,
            favorites: saved_favorites(),
            drives: Vec::new(),
            thumbs,
            scroll: UniformListScrollHandle::new(),
            dark: true,
            _typing: [typing, searching],
        }
    }

    /// Shows a folder and remembers where it came from.
    fn go(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        if dir != self.dir {
            self.history.truncate(self.at + 1);
            self.history.push(dir.clone());
            self.at += 1;
        }
        self.show(dir, cx);
    }

    /// Back (-1) or forward (1) in the folders visited.
    fn travel(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some((at, dir)) = self.at.checked_add_signed(by).and_then(|at| Some((at, self.history.get(at)?.clone()))) {
            self.at = at;
            self.show(dir, cx);
        }
    }

    fn show(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        self.entries = listing(&dir, &self.extension, self.hidden);
        self.search = None;
        (self.dir, self.address, self.folder, self.renaming, self.picked, self.menu, self.replacing, self.problem) = (dir, None, None, None, None, None, None, None);
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    /// Empties the search box, which does not report changes made from here.
    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.query.update(cx, |s, cx| s.set_value("", window, cx));
    }

    /// What the search box says, in this folder and the ones inside; empty, the folder again.
    fn find(&mut self, cx: &mut Context<Self>) {
        let typed = self.query.read(cx).value().trim().to_owned();
        if typed.is_empty() {
            return self.show(self.dir.clone(), cx);
        }
        self.entries.clear();
        self.search = Some(extras::search(self.dir.clone(), &typed, false, self.hidden, self.wake.clone()));
        (self.picked, self.menu) = (None, None);
        cx.notify();
    }

    /// Takes what the search has found so far.
    fn collect(&mut self, cx: &mut Context<Self>) {
        if let Some(search) = &self.search {
            let found = search.found.try_iter().filter(|e| e.is_dir || of_kind(&e.path, &self.extension));
            let before = self.entries.len();
            self.entries.extend(found.map(|e| Item { path: e.path, is_dir: e.is_dir, modified: e.modified }));
            if self.entries.len() > before {
                // The row that was marked moves with the sorting: it stays marked.
                let marked = self.picked.and_then(|i| self.entries.get(i)).map(|item| item.path.clone());
                order(&mut self.entries);
                self.picked = marked.and_then(|path| self.entries.iter().position(|item| item.path == path));
            }
        }
        cx.notify();
    }

    /// The format of what is being saved: the name and the list follow it.
    fn set_format(&mut self, format: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.extension = format.to_owned();
        let name = self.name.read(cx).value().trim().to_owned();
        let stem = Path::new(&name).file_stem().map_or_else(|| name.clone(), |s| s.to_string_lossy().into_owned());
        let extended = Path::new(&name).extension().is_some_and(|x| FORMATS.contains(&x.to_string_lossy().to_lowercase().as_str()) || x.eq_ignore_ascii_case("jpeg"));
        let name = format!("{}.{format}", if extended { stem } else { name });
        self.name.update(cx, |s, cx| s.set_value(name, window, cx));
        (self.replacing, self.picked) = (None, None);
        self.refresh(cx);
    }

    /// A folder is entered; a file found by searching is shown where it is, with its name taken.
    fn open(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.entries.get(i) else { return };
        let (path, is_dir) = (item.path.clone(), item.is_dir);
        self.clear_search(window, cx);
        if is_dir {
            self.go(path, cx);
        } else if let Some(parent) = path.parent() {
            let name = title(&path);
            self.name.update(cx, |s, cx| s.set_value(name, window, cx));
            self.go(parent.to_owned(), cx);
            self.picked = self.entries.iter().position(|item| item.path == path);
            if let Some(i) = self.picked {
                self.scroll.scroll_to_item(i, ScrollStrategy::Center);
            }
        }
    }

    fn rename(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let name = title(&path);
        self.ask_name(&name, window, cx);
        self.renaming = Some(path);
    }

    /// Asks for the name of a folder to make (or of what is renamed) where the name of the file goes.
    fn ask_name(&mut self, start: &str, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(start.to_owned()));
        cx.subscribe_in(&input, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.accept(cx);
            }
        })
        .detach();
        input.update(cx, |s, cx| s.focus(window, cx));
        (self.folder, self.renaming, self.problem, self.menu) = (Some(input), None, None, None);
        cx.notify();
    }

    /// To the recycle bin, from where it can come back.
    fn delete(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.menu = None;
        match trash::delete(path) {
            Ok(()) => self.refresh(cx),
            Err(e) => {
                self.problem = Some(trf!("Could not move it to the recycle bin: {e}", "No se pudo mover a la papelera: {e}"));
                cx.notify();
            }
        }
    }

    fn toggle_hidden(&mut self, cx: &mut Context<Self>) {
        self.hidden = !self.hidden;
        self.refresh(cx);
    }

    /// Reads again what is listed: the folder, or what the search finds.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        match self.search {
            Some(_) => self.find(cx),
            None => self.show(self.dir.clone(), cx),
        }
    }

    /// Chooses a row; a file also gives its name.
    fn pick(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.entries.get(i) else { return };
        // While searching it is only marked: saving happens in the folder shown.
        if !item.is_dir && self.search.is_none() {
            let name = title(&item.path);
            self.name.update(cx, |s, cx| s.set_value(name, window, cx));
            self.replacing = None;
        }
        (self.picked, self.problem) = (Some(i), None);
        self.scroll.scroll_to_item(i, ScrollStrategy::Center);
        cx.notify();
    }

    fn step(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let last = self.entries.len().saturating_sub(1);
        let next = match self.picked {
            Some(i) if down => (i + 1).min(last),
            Some(i) => i.saturating_sub(1),
            None => 0,
        };
        self.pick(next, window, cx);
    }

    /// Enter: into the chosen folder, or what the button does.
    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let searching = self.search.is_some();
        match self.picked.filter(|&i| self.entries.get(i).is_some_and(|item| item.is_dir || searching)) {
            Some(i) => self.open(i, window, cx),
            None => self.accept(cx),
        }
    }

    fn type_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(self.dir.display().to_string()));
        cx.subscribe_in(&input, window, |this, input, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                let typed = input.read(cx).value().trim().to_owned();
                let home = std::env::home_dir().unwrap_or_default();
                let path = match typed.strip_prefix('~') {
                    Some(rest) => home.join(rest.trim_start_matches('/')),
                    None => this.dir.join(&typed),
                };
                match path.is_dir() {
                    true => this.go(path, cx),
                    false => {
                        this.problem = Some(tr("There is no folder there.", "Ahí no hay una carpeta.").into());
                        cx.notify();
                    }
                }
            }
        })
        .detach();
        input.update(cx, |s, cx| s.focus(window, cx));
        (self.address, self.problem, self.menu) = (Some(input), None, None);
        cx.notify();
    }

    /// Leaves what was being typed or searched; with nothing open, the dialog.
    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let menu = self.menu.take().is_some();
        let asking = self.folder.take().is_some() | self.address.take().is_some();
        if !menu && !asking {
            if self.search.is_none() {
                std::process::exit(1);
            }
            self.clear_search(window, cx);
            self.show(self.dir.clone(), cx);
        }
        (self.renaming, self.problem) = (None, None);
        cx.notify();
    }

    fn accept(&mut self, cx: &mut Context<Self>) {
        if let Some(folder) = &self.folder {
            let name = folder.read(cx).value().trim().to_owned();
            if name.is_empty() || bad_name(&name) {
                self.problem = Some(tr("Write a name.", "Escribe un nombre.").into());
                return cx.notify();
            }
            let done = match &self.renaming {
                Some(old) => ops::rename(old, &name).map(|()| None),
                None => fs::create_dir(self.dir.join(&name)).map(|()| Some(self.dir.join(&name))),
            };
            match done {
                Ok(Some(made)) => self.go(made, cx),
                Ok(None) => {
                    (self.folder, self.renaming, self.problem) = (None, None, None);
                    self.refresh(cx);
                }
                Err(e) => {
                    self.problem = Some(trf!("It could not be done: {e}", "No se pudo hacer: {e}"));
                    cx.notify();
                }
            }
            return;
        }
        let mut name = self.name.read(cx).value().trim().to_owned();
        if name.is_empty() || bad_name(&name) {
            self.problem = Some(tr("Write a name, without characters a file name cannot have.", "Escribe un nombre, sin caracteres que un archivo no admite.").into());
            return cx.notify();
        }
        // The name of a folder that is there goes into it.
        if self.dir.join(&name).is_dir() {
            return self.go(self.dir.join(name), cx);
        }
        name = with_extension(&name, &self.extension);
        let path = self.dir.join(name);
        if path.exists() && self.replacing.as_ref() != Some(&path) {
            self.replacing = Some(path);
            return cx.notify();
        }
        let _ = fs::create_dir_all(crate::config::folder()).and_then(|()| fs::write(last_folder(), self.dir.display().to_string()));
        println!("{}", path.display());
        std::process::exit(0);
    }
}

impl SaveAs {
    fn rows(&mut self, range: std::ops::Range<usize>, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let p = theme::palette(self.dark);
        range
            .filter_map(|i| {
                let item = self.entries.get(i)?;
                let (path, is_dir, date) = (item.path.clone(), item.is_dir, format_date(item.modified));
                // What is found further down says where it is.
                let inside = self.search.is_some().then(|| path.parent()?.strip_prefix(&self.dir).ok().map(|p| p.display().to_string())).flatten().filter(|p| !p.is_empty());
                let thumb = (!is_dir && extras::has_thumbnail(&path)).then(|| self.thumbs.get(&path)).flatten();
                let picture = match thumb {
                    Some(image) => img(image).size(px(40.0)).object_fit(ObjectFit::Cover).rounded(px(theme::round(5.0))).into_any_element(),
                    None => div().flex().justify_center().w(px(40.0)).child(theme::icon(Entry::icon_of(&path, is_dir), 26.0, p.accent_text)).into_any_element(),
                };
                Some(
                    place_row(("entry", i), title(&path), &p)
                        .h(px(48.0))
                        .when(self.picked == Some(i), |d| d.bg(rgb(p.selected)))
                        .child(picture)
                        .child(div().flex_1().min_w_0().truncate().child(title(&path)))
                        .children(inside.map(|inside| div().flex_none().max_w(px(200.0)).truncate().text_size(px(12.0)).text_color(rgb(p.dim)).child(inside)))
                        .on_mouse_down(MouseButton::Right, cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                            (this.menu, this.picked) = (Some((i, event.position)), Some(i));
                            cx.notify();
                        }))
                        .child(div().flex_none().text_size(px(12.0)).text_color(rgb(p.dim)).child(date))
                        .on_click(cx.listener(move |this, _, window, cx| match is_dir || this.search.is_some() {
                            true => this.open(i, window, cx),
                            false => this.pick(i, window, cx),
                        })),
                )
            })
            .collect()
    }
}

/// A row of the sidebar or of the list, without what goes in it.
fn place_row(id: (&'static str, usize), label: String, p: &Palette) -> Stateful<Div> {
    let hover = p.hover;
    div().id(id).role(Role::Button).aria_label(label).flex().flex_none().w_full().items_center().gap(px(10.0)).h(px(32.0)).px(px(10.0)).rounded(px(theme::round(8.0))).cursor_pointer().hover(move |s| s.bg(rgb(hover)))
}

impl Render for SaveAs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // What had the keyboard may be gone (a path or a folder name already given): it goes back to the name.
        let asking = self.address.is_some() || self.folder.is_some();
        if !asking && !self.query.focus_handle(cx).is_focused(window) && !self.name.focus_handle(cx).is_focused(window) {
            self.name.update(cx, |s, cx| s.focus(window, cx));
        }
        let p = theme::palette(self.dark);
        let button = |id: &'static str, label: &'static str, ground: u32, ink: u32| {
            div().id(id).role(Role::Button).aria_label(label).flex().flex_none().items_center().h(px(34.0)).px(px(16.0)).rounded(px(theme::round(8.0))).bg(rgb(ground)).text_color(rgb(ink)).cursor_pointer().hover(|s| s.opacity(0.85)).child(label)
        };
        let mut places = div().id("places").flex().flex_col().flex_none().gap(px(2.0)).w(px(190.0)).p(px(8.0)).bg(rgb(p.chrome)).overflow_y_scroll();
        let favorites = self.favorites.iter().map(|path| {
            let (icon, name) = favorite(path);
            (icon, name, path.clone())
        });
        let drives = self.drives.iter().map(|(name, root)| (Icon::Drive, name.clone(), root.clone()));
        for (i, (icon, name, path)) in favorites.chain(drives).enumerate() {
            if i == self.favorites.len() {
                places = places.child(div().flex_none().px(px(10.0)).pt(px(12.0)).pb(px(4.0)).text_size(px(12.0)).text_color(rgb(p.dim)).child(tr("Drives", "Unidades")));
            }
            places = places.child(
                place_row(("place", i), name.clone(), &p)
                    .when(self.dir == path, |d| d.bg(rgb(p.selected)))
                    .child(theme::icon(icon, 16.0, p.accent_text))
                    .child(div().flex_1().min_w_0().truncate().child(name))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.clear_search(window, cx);
                        this.go(path.clone(), cx);
                    })),
            );
        }
        let list = uniform_list("list", self.entries.len(), cx.processor(|this, range, _, cx| this.rows(range, cx))).track_scroll(&self.scroll).flex_1().min_h_0().px(px(8.0));
        let up = self.dir.parent().map(Path::to_path_buf);
        let (back, forward) = (self.at > 0, self.at + 1 < self.history.len());
        let head = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .p(px(8.0))
            .child(icon_button("back", Lucide::ChevronLeft, tr("Back", "Atrás"), back, &p).on_click(cx.listener(|this, _, window, cx| {
                this.clear_search(window, cx);
                this.travel(-1, cx);
            })))
            .child(icon_button("forward", Lucide::ChevronRight, tr("Forward", "Adelante"), forward, &p).on_click(cx.listener(|this, _, window, cx| {
                this.clear_search(window, cx);
                this.travel(1, cx);
            })))
            .child(icon_button("up", Lucide::ChevronUp, tr("Up", "Subir"), up.is_some(), &p).on_click(cx.listener(move |this, _, window, cx| {
                if let Some(up) = up.clone() {
                    this.clear_search(window, cx);
                    this.go(up, cx);
                }
            })));
        let field = |input: &Entity<InputState>| div().flex().flex_1().min_w_0().items_center().h(px(34.0)).px(px(4.0)).rounded(px(theme::round(8.0))).bg(rgb(p.field)).child(talis_shared::controls::field(input));
        let head = match &self.address {
            Some(input) => head.child(field(input)),
            None => head.child(
                div()
                    .id("path")
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .h(px(34.0))
                    .px(px(10.0))
                    .rounded(px(theme::round(8.0)))
                    .cursor_text()
                    .hover(|s| s.bg(rgb(p.hover)))
                    .text_color(rgb(p.dim))
                    .child(div().truncate().child(self.dir.display().to_string()))
                    .on_click(cx.listener(|this, _, window, cx| this.type_path(window, cx))),
            ),
        };
        let hidden = if self.hidden { Lucide::Eye } else { Lucide::EyeOff };
        let head = head
            .child(div().flex().flex_none().items_center().w(px(190.0)).h(px(34.0)).pl(px(10.0)).pr(px(4.0)).rounded(px(theme::round(8.0))).bg(rgb(p.field))
                // A pixel up: centered in the box, its handle looks low beside the text.
                .child(lucide(Lucide::Search, 15.0).relative().top(px(-1.0)).text_color(rgb(p.dim))).child(div().flex_1().min_w_0().child(talis_shared::controls::field(&self.query))))
            .child(icon_button("hidden", hidden, tr("Hidden files (Ctrl+H)", "Archivos ocultos (Ctrl+H)"), true, &p).on_click(cx.listener(|this, _, _, cx| this.toggle_hidden(cx))));
        let warning = self.problem.clone().or_else(|| self.replacing.as_ref().map(|path| trf!("\"{}\" already exists.", "«{}» ya existe.", title(path))));
        let making = self.folder.is_some();
        let renaming = self.renaming.is_some();
        let accept = match (making, self.replacing.is_some()) {
            (true, _) if renaming => tr("Rename", "Renombrar"),
            (true, _) => tr("Create", "Crear"),
            (false, true) => tr("Replace", "Reemplazar"),
            _ => tr("Save", "Guardar"),
        };
        let formats = (!making && FORMATS.contains(&self.extension.as_str())).then(|| {
            div().flex().flex_none().gap(px(2.0)).p(px(2.0)).rounded(px(theme::round(8.0))).bg(rgb(p.field)).children(FORMATS.iter().map(|&format| {
                let on = self.extension == format;
                div()
                    .id(format)
                    .role(Role::Button)
                    .aria_label(format)
                    .flex()
                    .items_center()
                    .h(px(30.0))
                    .px(px(9.0))
                    .rounded(px(theme::round(6.0)))
                    .text_size(px(12.0))
                    .cursor_pointer()
                    .when(on, |d| d.bg(rgb(p.accent)).text_color(rgb(p.on_accent)))
                    .when(!on, |d| d.hover(|s| s.bg(rgb(p.hover))))
                    .child(format.to_uppercase())
                    .on_click(cx.listener(move |this, _, window, cx| this.set_format(format, window, cx)))
            }))
        });
        let foot = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .p(px(10.0))
            .border_t_1()
            .border_color(rgb(p.line))
            .child(div().flex().items_center().gap(px(10.0)).child(div().flex_none().text_color(rgb(p.dim)).child(if renaming { tr("New name", "Nombre nuevo") } else if making { tr("Folder name", "Nombre de la carpeta") } else { tr("Name", "Nombre") })).child(field(self.folder.as_ref().unwrap_or(&self.name))).children(formats))
            .children(warning.map(|text| div().text_size(px(12.0)).text_color(rgb(p.danger)).child(text)))
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(button("new-folder", tr("New folder", "Nueva carpeta"), p.field, p.text).on_click(cx.listener(|this, _, window, cx| this.ask_name("", window, cx))))
                    .child(div().flex_1())
                    .child(button("cancel", tr("Cancel", "Cancelar"), p.field, p.text).on_click(cx.listener(|this, _, window, cx| this.cancel(window, cx))))
                    .child(button("accept", accept, p.accent, p.on_accent).on_click(cx.listener(|this, _, _, cx| this.accept(cx)))),
            );
        let menu = self.menu.and_then(|(i, at)| Some((self.entries.get(i)?.path.clone(), at))).map(|(path, at)| {
            let item = |id: &'static str, icon: Lucide, label: &'static str, ink: u32| {
                div().id(id).role(Role::Button).aria_label(label).flex().items_center().gap(px(10.0)).h(px(32.0)).px(px(10.0)).rounded(px(theme::round(7.0))).cursor_pointer().text_color(rgb(ink)).hover(|s| s.bg(rgb(p.selected))).child(lucide(icon, 15.0).text_color(rgb(ink))).child(label)
            };
            let (renamed, deleted) = (path.clone(), path);
            gpui::deferred(gpui::anchored().position(at).snap_to_window().child(
                div()
                    .occlude()
                    .w(px(220.0))
                    .p(px(4.0))
                    .rounded(px(theme::round(10.0)))
                    .bg(rgb(p.chrome))
                    .border_1()
                    .border_color(rgb(p.line))
                    .shadow_lg()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.menu = None;
                        cx.notify();
                    }))
                    .child(item("rename", Lucide::Pencil, tr("Rename", "Renombrar"), p.text).on_click(cx.listener(move |this, _, window, cx| this.rename(renamed.clone(), window, cx))))
                    .child(item("delete", Lucide::Trash2, tr("Move to the recycle bin", "Mover a la papelera"), p.danger).on_click(cx.listener(move |this, _, _, cx| this.delete(&deleted, cx)))),
            ))
        });
        // Our own title bar, as in the other windows.
        let title_bar = div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(44.0))
            .bg(rgb(p.chrome))
            .child(div().flex().flex_1().h_full().items_center().px(px(18.0)).font_weight(FontWeight::SEMIBOLD).window_area(WindowControlArea::Drag).child(tr("Save as", "Guardar como")))
            .child(talis_shared::window::buttons(window, &p));
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(p.surface))
            .text_color(rgb(p.text))
            .text_size(px(13.5))
            .font_family(theme::font())
            .capture_action(cx.listener(|this, _: &Escape, window, cx| this.cancel(window, cx)))
            .capture_action(cx.listener(|this, _: &MoveDown, window, cx| this.step(true, window, cx)))
            .capture_action(cx.listener(|this, _: &MoveUp, window, cx| this.step(false, window, cx)))
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = &event.keystroke;
                match (key.key.as_str(), key.modifiers.alt, key.modifiers.control) {
                    ("up", true, false) => {
                        if let Some(up) = this.dir.parent().map(Path::to_path_buf) {
                            this.clear_search(window, cx);
                            this.go(up, cx);
                        }
                    }
                    ("left" | "right", true, false) => {
                        this.clear_search(window, cx);
                        this.travel(if key.key == "left" { -1 } else { 1 }, cx);
                    }
                    ("h", false, true) => this.toggle_hidden(cx),
                    ("f", false, true) => this.query.update(cx, |s, cx| s.focus(window, cx)),
                    ("l", false, true) => this.type_path(window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .children(menu)
            .child(title_bar)
            .child(div().flex().flex_1().min_h_0().child(places).child(div().flex().flex_col().flex_1().min_w_0().child(head).child(list).child(foot)))
    }
}

pub fn save_as(suggested: PathBuf) {
    gpui_platform::application().with_assets(gpui_kit_assets::Assets).run(move |cx: &mut Gpui| {
        gpui_component::init(cx);
        theme::load_fonts(cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(900.0), px(600.0)), cx))),
            window_decorations: talis_shared::window::decorations(),
            titlebar: Some(TitlebarOptions { title: Some(tr("Save as", "Guardar como").into()), appears_transparent: true, ..Default::default() }),
            window_min_size: Some(size(px(700.0), px(420.0))),
            #[cfg(not(windows))]
            app_id: Some("talis-files".into()),
            ..Default::default()
        };
        let chosen = config::Config::load(&config::file()).0.general.theme;
        let opened = cx.open_window(options, move |window, cx| {
            use gpui::WindowAppearance::{Dark, VibrantDark};
            let dark = match chosen {
                config::Theme::Dark => true,
                config::Theme::Light => false,
                config::Theme::Auto => matches!(window.appearance(), Dark | VibrantDark),
            };
            theme::apply(dark, window, cx);
            let view = cx.new(|cx| SaveAs { dark, ..SaveAs::new(&suggested, window, cx) });
            cx.new(|cx| Root::new(view, window, cx))
        });
        cx.spawn(async move |_| {
            if opened.await.is_err() {
                std::process::exit(2);
            }
        })
        .detach();
        // Closed with the button of its title bar: nothing was chosen.
        cx.on_window_closed(|_, _| std::process::exit(1)).detach();
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_takes_the_extension_of_the_format() {
        assert_eq!(with_extension("shot", "png"), "shot.png");
        assert_eq!(with_extension("shot v1.2", "jpg"), "shot v1.2.jpg");
        assert_eq!(with_extension("shot.PNG", "png"), "shot.PNG");
        // Another picture format typed by hand stays.
        assert_eq!(with_extension("shot.jpeg", "png"), "shot.jpeg");
        assert_eq!(with_extension("shot.webp", "png"), "shot.webp");
        assert_eq!(with_extension("shot.txt", "png"), "shot.txt.png");
        assert_eq!(with_extension("shot", ""), "shot");
    }
}
