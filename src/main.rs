use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use copia::history::Entry;
use copia::shim::{self, Clip, Recorded};
use copia::store::{self, Content, Item, Settings, Shortcut, Store};
use copia::ui::{self, Body, Footer, Handler, Header, RowView, TabHandler};
use gpui_kit::base::input::{InputEvent, InputState};
use gpui_kit::*;

const LOCK_CHOICES: [u32; 5] = [1, 5, 15, 30, 60];
const MAX_IMAGE_BYTES: usize = 50 * 1024 * 1024;

struct Copia {
    store: Store,
    dir: PathBuf,
    settings: Settings,
    entries: Vec<Entry>,
    locked: bool,
    auth_waiting: bool,
    auth_failed: bool,
    pinned_only: bool,
    query: String,
    selected: usize,
    change_count: i64,
    popup: Option<AnyWindowHandle>,
    deactivated_at: Option<Instant>,
    search: Option<Entity<InputState>>,
    _search_sub: Option<Subscription>,
    scroll: ScrollHandle,
    target_pid: i32,
    login: i32,
    trusted: bool,
    prompted_accessibility: bool,
    recording: bool,
    shortcut_error: Option<&'static str>,
}

impl Copia {
    fn new(store: Store, dir: PathBuf, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| loop {
            if this.update(cx, |c, cx| c.capture(cx)).is_err() {
                break;
            }
            cx.background_executor().timer(Duration::from_millis(400)).await;
        })
        .detach();
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            if this.update(cx, |c, cx| c.check_idle(cx)).is_err() {
                break;
            }
        })
        .detach();
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(30)).await;
            if this.update(cx, |c, cx| if c.popup.is_some() { cx.notify() }).is_err() {
                break;
            }
        })
        .detach();
        Self {
            settings: Settings::load(&dir),
            store,
            dir,
            entries: Vec::new(),
            locked: true,
            auth_waiting: false,
            auth_failed: false,
            pinned_only: false,
            query: String::new(),
            selected: 0,
            change_count: -1,
            popup: None,
            deactivated_at: None,
            search: None,
            _search_sub: None,
            scroll: ScrollHandle::new(),
            target_pid: 0,
            login: shim::login_item_status(),
            trusted: shim::accessibility_trusted(false),
            prompted_accessibility: false,
            recording: false,
            shortcut_error: None,
        }
    }

    fn capture(&mut self, cx: &mut Context<Self>) {
        let count = shim::change_count();
        if count == self.change_count {
            return;
        }
        self.change_count = count;
        let Some((clip, source)) = shim::read_clipboard() else {
            return;
        };
        let (content, png) = match clip {
            Clip::Concealed => {
                eprintln!("skipped a concealed or transient clipboard item");
                return;
            }
            Clip::Text(text) if text.trim().is_empty() => return,
            Clip::Text(text) => (Content::text(text), None),
            Clip::Url(url) => (Content::Link(url), None),
            Clip::Image { png, .. } if png.len() > MAX_IMAGE_BYTES => return,
            Clip::Image { png, thumb } => (Content::image(&png, thumb), Some(png)),
            Clip::Files(paths) if paths.is_empty() => return,
            Clip::Files(paths) => (Content::Files(paths), None),
        };
        let item = Item::new(content, source);
        if let Some(png) = &png {
            if let Err(err) = self.store.save_image(&item.id, png) {
                eprintln!("could not save image: {err}");
                return;
            }
        }
        if let Err(err) = self.store.save(&item) {
            eprintln!("could not save item: {err}");
            return;
        }
        if !self.locked {
            self.entries.push(Entry::new(item));
            self.tidy();
            self.selected = 0;
            cx.notify();
        }
    }

    fn tidy(&mut self) {
        let tidied = store::tidy(&mut self.entries);
        for id in &tidied.removed {
            self.store.delete(id);
        }
        for id in &tidied.repinned {
            if let Some(e) = self.entries.iter().find(|e| &e.item.id == id) {
                self.save(&e.item);
            }
        }
    }

    fn save(&self, item: &Item) {
        if let Err(err) = self.store.save(item) {
            eprintln!("could not save item: {err}");
        }
    }

    fn check_idle(&mut self, cx: &mut Context<Self>) {
        if !self.locked && shim::idle_seconds() >= f64::from(self.settings.lock_after_minutes) * 60.0 {
            eprintln!("locking after idle time");
            self.lock(cx);
        }
    }

    fn lock(&mut self, cx: &mut Context<Self>) {
        self.locked = true;
        self.entries.clear();
        self.query.clear();
        self.selected = 0;
        self.search = None;
        self._search_sub = None;
        cx.notify();
    }

    fn unlock(&mut self, cx: &mut Context<Self>) {
        if !self.locked || self.auth_waiting {
            return;
        }
        self.auth_waiting = true;
        self.auth_failed = false;
        shim::authenticate();
        cx.notify();
    }

    fn finish_unlock(&mut self, ok: bool, cx: &mut Context<Self>) {
        self.auth_waiting = false;
        if !ok {
            self.auth_failed = true;
            cx.notify();
            return;
        }
        self.locked = false;
        self.auth_failed = false;
        self.entries = self.store.load_all().into_iter().map(Entry::new).collect();
        self.tidy();
        self.selected = 0;
        cx.notify();
    }

    fn attach_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let sub = cx.subscribe(&input, |this, input, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                this.query = input.read(cx).value().to_string();
                this.selected = 0;
                cx.notify();
            }
        });
        let focus = input.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        self.search = Some(input);
        self._search_sub = Some(sub);
    }

    fn visible(&self) -> Vec<usize> {
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| (!self.pinned_only || e.item.pinned) && e.matches(&self.query))
            .map(|(i, _)| i)
            .collect()
    }

    fn select(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.visible().len();
        if count == 0 {
            return;
        }
        self.selected = (self.selected as isize + delta).clamp(0, count as isize - 1) as usize;
        self.scroll.scroll_to_item(self.selected);
        cx.notify();
    }

    fn set_tab(&mut self, pinned_only: bool, cx: &mut Context<Self>) {
        self.pinned_only = pinned_only;
        self.selected = 0;
        cx.notify();
    }

    fn toggle_pin(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(entry) = self.entries.get_mut(index) else {
            return;
        };
        entry.item.pinned = !entry.item.pinned;
        let item = entry.item.clone();
        self.save(&item);
        let count = self.visible().len();
        self.selected = self.selected.min(count.saturating_sub(1));
        cx.notify();
    }

    fn delete(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.entries.len() {
            return;
        }
        let entry = self.entries.remove(index);
        self.store.delete(&entry.item.id);
        let count = self.visible().len();
        self.selected = self.selected.min(count.saturating_sub(1));
        cx.notify();
    }

    fn register_shortcut(&self) {
        let s = &self.settings.shortcut;
        if let Err(code) = shim::register_hotkey(s.key_code, s.modifiers) {
            eprintln!("could not register {}: OSStatus {code}", s.label);
        }
    }

    fn start_recording(&mut self, cx: &mut Context<Self>) {
        if self.recording {
            return;
        }
        shim::unregister_hotkey();
        shim::record_shortcut();
        self.recording = true;
        self.shortcut_error = None;
        cx.notify();
    }

    fn stop_recording(&mut self) {
        if self.recording {
            shim::cancel_recording();
            self.recording = false;
            self.register_shortcut();
        }
    }

    fn finish_recording(&mut self, recorded: Recorded, cx: &mut Context<Self>) {
        self.recording = false;
        if let Recorded::Shortcut { key_code, modifiers, label } = recorded {
            match shim::register_hotkey(key_code, modifiers) {
                Ok(()) => {
                    self.settings.shortcut = Shortcut { key_code, modifiers, label };
                    self.settings.save(&self.dir);
                    cx.notify();
                    return;
                }
                Err(code) => {
                    eprintln!("could not register {label}: OSStatus {code}");
                    self.shortcut_error = Some("Another app already uses that shortcut");
                }
            }
        }
        self.register_shortcut();
        cx.notify();
    }

    fn close_popup(&mut self, window: &mut Window) {
        self.stop_recording();
        self.shortcut_error = None;
        self.popup = None;
        self.search = None;
        self._search_sub = None;
        window.remove_window();
    }

    fn pick(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.entries.get(index) else {
            return;
        };
        let written = match &entry.item.content {
            Content::Text(text) | Content::Link(text) => shim::write_text(text),
            Content::Image { .. } => self
                .store
                .load_image(&entry.item.id)
                .is_some_and(|png| shim::write_png(&png)),
            Content::Files(paths) => shim::write_files(paths),
        };
        if !written {
            eprintln!("could not put the item on the clipboard");
            return;
        }
        self.close_popup(window);
        self.trusted = shim::accessibility_trusted(false);
        if self.trusted {
            shim::paste_into(self.target_pid);
        } else {
            if !self.prompted_accessibility {
                self.prompted_accessibility = true;
                shim::accessibility_trusted(true);
            }
            shim::hide_app();
        }
        cx.notify();
    }

    fn key(&mut self, key: &str, cmd: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match (key, cmd) {
            ("escape", false) => {
                self.close_popup(window);
                shim::hide_app();
                true
            }
            ("enter", false) if self.locked => {
                self.unlock(cx);
                true
            }
            _ if self.locked => false,
            ("down", false) => {
                self.select(1, cx);
                true
            }
            ("up", false) => {
                self.select(-1, cx);
                true
            }
            ("tab", false) => {
                self.set_tab(!self.pinned_only, cx);
                true
            }
            ("enter", false) => {
                if let Some(&index) = self.visible().get(self.selected) {
                    self.pick(index, window, cx);
                }
                true
            }
            ("p", true) => {
                if let Some(&index) = self.visible().get(self.selected) {
                    self.toggle_pin(index, cx);
                }
                true
            }
            _ => false,
        }
    }

    fn toggle_login(&mut self, cx: &mut Context<Self>) {
        let on = self.login == shim::LOGIN_ENABLED || self.login == shim::LOGIN_REQUIRES_APPROVAL;
        if let Err(code) = shim::set_login_item(!on) {
            eprintln!("login item change failed: code {code}");
        }
        self.login = shim::login_item_status();
        cx.notify();
    }

    fn cycle_lock_after(&mut self, cx: &mut Context<Self>) {
        let current = self.settings.lock_after_minutes;
        let next = LOCK_CHOICES
            .iter()
            .copied()
            .find(|&m| m > current)
            .unwrap_or(LOCK_CHOICES[0]);
        self.settings.lock_after_minutes = next;
        self.settings.save(&self.dir);
        cx.notify();
    }

    fn handler(
        cx: &mut Context<Self>,
        f: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Handler {
        Rc::new(cx.listener(move |this, _: &ClickEvent, window, cx| f(this, window, cx)))
    }

    fn body(&mut self, cx: &mut Context<Self>) -> Body {
        let search = match (&self.search, self.locked) {
            (Some(search), false) => search.clone(),
            _ => {
                return Body::Locked {
                    waiting: self.auth_waiting,
                    failed: self.auth_failed,
                    on_unlock: Self::handler(cx, |this, _, cx| this.unlock(cx)),
                }
            }
        };
        let rows = self
            .visible()
            .into_iter()
            .enumerate()
            .map(|(pos, index)| {
                let entry = &self.entries[index];
                RowView {
                    kind: entry.kind,
                    title: entry.title.clone(),
                    detail: entry.detail(),
                    thumb: entry.thumb.clone(),
                    pinned: entry.item.pinned,
                    selected: pos == self.selected,
                    on_pick: Self::handler(cx, move |this, window, cx| this.pick(index, window, cx)),
                    on_pin: Self::handler(cx, move |this, _, cx| this.toggle_pin(index, cx)),
                    on_delete: Self::handler(cx, move |this, _, cx| this.delete(index, cx)),
                }
            })
            .collect();
        let empty = match (self.query.is_empty(), self.pinned_only) {
            (false, _) => "Nothing matches your search",
            (true, true) => "Press ⌘P on an item to pin it",
            (true, false) => "Copy something and it shows up here",
        };
        let on_tab: TabHandler = {
            let this = cx.entity().downgrade();
            Rc::new(move |pinned, _, cx| {
                this.update(cx, |c, cx| c.set_tab(pinned, cx)).ok();
            })
        };
        Body::Unlocked {
            search,
            pinned_only: self.pinned_only,
            pinned_count: self.entries.iter().filter(|e| e.item.pinned).count(),
            on_tab,
            rows,
            empty,
            scroll: self.scroll.clone(),
            accessibility_hint: (!self.trusted).then(|| {
                Self::handler(cx, |this, _, cx| {
                    shim::accessibility_trusted(true);
                    this.trusted = shim::accessibility_trusted(false);
                    cx.notify();
                })
            }),
        }
    }
}

impl Render for Copia {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let subtitle = if self.locked {
            "Locked".to_string()
        } else {
            match self.entries.len() {
                1 => "1 item".to_string(),
                n => format!("{n} items"),
            }
        };
        let header = Header {
            subtitle,
            shortcut: self.settings.shortcut.label.clone(),
            recording: self.recording,
            shortcut_error: self.shortcut_error,
            on_shortcut: Self::handler(cx, |this, _, cx| this.start_recording(cx)),
            on_lock: (!self.locked).then(|| Self::handler(cx, |this, _, cx| this.lock(cx))),
        };
        let body = self.body(cx);
        let footer = Footer {
            login: self.login,
            lock_after_minutes: self.settings.lock_after_minutes,
            on_toggle_login: Self::handler(cx, |this, _, cx| this.toggle_login(cx)),
            on_approve_login: Rc::new(|_, _, _| shim::open_login_settings()),
            on_cycle_lock: Self::handler(cx, |this, _, cx| this.cycle_lock_after(cx)),
        };
        ui::content(header, body, footer)
    }
}

fn toggle_popup(copia: &Entity<Copia>, from_status_item: bool, cx: &mut App) {
    if let Some(handle) = copia.read(cx).popup {
        let closed = handle
            .update(cx, |_, window, cx| copia.update(cx, |c, _| c.close_popup(window)))
            .is_ok();
        copia.update(cx, |c, _| c.popup = None);
        if closed {
            if !from_status_item {
                shim::hide_app();
            }
            return;
        }
    }
    let recently_deactivated = copia
        .read(cx)
        .deactivated_at
        .is_some_and(|t| t.elapsed() < Duration::from_millis(300));
    if from_status_item && recently_deactivated {
        return;
    }
    let target = shim::frontmost_pid();
    copia.update(cx, |c, cx| {
        c.target_pid = target;
        c.login = shim::login_item_status();
        c.trusted = shim::accessibility_trusted(false);
        c.query.clear();
        c.selected = 0;
        c.pinned_only = false;
        cx.notify();
    });
    let options = WindowOptions {
        kind: WindowKind::PopUp,
        titlebar: None,
        window_background: WindowBackgroundAppearance::Transparent,
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(460.0), px(580.0)),
            cx,
        ))),
        focus: true,
        show: true,
        ..Default::default()
    };
    let view = copia.clone();
    let opened = gpui_kit::open_window(options, cx, |window, cx| {
        view.update(cx, |c, cx| {
            cx.observe_window_activation(window, |c, window, _| {
                if !window.is_window_active() && !c.auth_waiting {
                    c.deactivated_at = Some(Instant::now());
                    c.close_popup(window);
                }
            })
            .detach();
            if !c.locked {
                c.attach_search(window, cx);
            }
        });
        view
    });
    match opened {
        Ok((handle, _)) => {
            copia.update(cx, |c, _| c.popup = Some(handle));
            handle
                .update(cx, |_, window, _| shim::present_popup(window, from_status_item))
                .ok();
            copia.update(cx, |c, cx| {
                if c.locked {
                    c.unlock(cx);
                }
            });
        }
        Err(err) => eprintln!("popup failed: {err}"),
    }
}

fn after_auth(copia: &Entity<Copia>, ok: bool, cx: &mut App) {
    copia.update(cx, |c, cx| c.finish_unlock(ok, cx));
    let Some(handle) = copia.read(cx).popup else {
        return;
    };
    handle
        .update(cx, |_, window, cx| {
            shim::present_popup(window, false);
            copia.update(cx, |c, cx| {
                if !c.locked && c.search.is_none() {
                    c.attach_search(window, cx);
                }
            });
        })
        .ok();
}

fn data_dir() -> PathBuf {
    let home = std::env::var_os("HOME").expect("HOME is set");
    PathBuf::from(home).join("Library/Application Support/Copia")
}

fn main() {
    let key = match shim::keychain_key() {
        Ok(key) => key,
        Err(code) => {
            eprintln!("could not read or create the history key in the Keychain: OSStatus {code}");
            std::process::exit(1);
        }
    };
    let dir = data_dir();
    let store = match Store::open(dir.clone(), &key) {
        Ok(store) => store,
        Err(err) => {
            eprintln!("could not open {}: {err}", dir.display());
            std::process::exit(1);
        }
    };
    gpui_kit::application().with_assets(ui::Icons).run(move |cx| {
        cx.set_activation_policy(ActivationPolicy::Accessory);
        gpui_kit::init(cx);
        let copia = cx.new(|cx| Copia::new(store, dir, cx));
        shim::install_status_item();
        shim::watch_lock_events();
        copia.read(cx).register_shortcut();
        let keys = copia.clone();
        cx.intercept_keystrokes(move |event, window, cx| {
            if keys.read(cx).popup != Some(window.window_handle()) {
                return;
            }
            let k = &event.keystroke;
            let m = k.modifiers;
            if m.control || m.alt || m.shift {
                return;
            }
            let key = k.key.clone();
            if keys.update(cx, |c, cx| c.key(&key, m.platform, window, cx)) {
                cx.stop_propagation();
            }
        })
        .detach();
        cx.spawn(async move |cx| loop {
            cx.background_executor().timer(Duration::from_millis(30)).await;
            cx.update(|cx| {
                if shim::take_click() {
                    toggle_popup(&copia, true, cx);
                }
                if shim::take_hotkey() {
                    toggle_popup(&copia, false, cx);
                }
                if shim::take_lock_event() {
                    eprintln!("locking for sleep or screen lock");
                    copia.update(cx, |c, cx| c.lock(cx));
                }
                if let Some(recorded) = shim::take_recorded() {
                    copia.update(cx, |c, cx| c.finish_recording(recorded, cx));
                }
                if let Some(ok) = shim::take_auth_result() {
                    after_auth(&copia, ok, cx);
                }
            });
        })
        .detach();
    });
}
