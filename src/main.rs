#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod aero;
mod config;
mod i18n;
mod matcher;
mod platform;
mod ui_sound;
mod window_outline;
mod window_probe;

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use config::{
    AeroMonitorLayout, Hotkey, ListMode, MOUSE_CONTEXT_NAMES, MOUSE_INPUTS, MatchKind, RuleFlags,
    Settings, WindowRule, ZoneMonitorLayout,
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId,
    Frame, Layout, Margin, RichText, Sense, Stroke, Vec2,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum AppTheme {
    Dark = 0,
    Light = 1,
    Green = 2,
    Brown = 3,
}

impl AppTheme {
    fn from_setting(value: &str) -> Self {
        if value.eq_ignore_ascii_case("dark") {
            Self::Dark
        } else if value.eq_ignore_ascii_case("light") {
            Self::Light
        } else if value.eq_ignore_ascii_case("brown") {
            Self::Brown
        } else {
            Self::Green
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::Green => "green",
            Self::Brown => "brown",
        }
    }

    fn next(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Green,
            Self::Green => Self::Brown,
            Self::Brown => Self::Dark,
        }
    }
}

#[derive(Clone, Copy)]
struct ThemePalette {
    bg: Color32,
    panel: Color32,
    panel_dark: Color32,
    text: Color32,
    muted: Color32,
    amber: Color32,
    green: Color32,
    red: Color32,
    edge: Color32,
    hover: Color32,
    selection: Color32,
    toggle_on: Color32,
    dark_mode: bool,
}

const DARK_PALETTE: ThemePalette = ThemePalette {
    bg: Color32::from_rgb(24, 27, 33),
    panel: Color32::from_rgb(37, 42, 50),
    panel_dark: Color32::from_rgb(18, 21, 27),
    text: Color32::from_rgb(232, 235, 241),
    muted: Color32::from_rgb(150, 160, 174),
    amber: Color32::from_rgb(239, 177, 76),
    green: Color32::from_rgb(110, 211, 142),
    red: Color32::from_rgb(210, 83, 77),
    edge: Color32::from_rgb(79, 91, 107),
    hover: Color32::from_rgb(51, 59, 71),
    selection: Color32::from_rgb(79, 63, 39),
    toggle_on: Color32::from_rgb(43, 62, 57),
    dark_mode: true,
};

const LIGHT_PALETTE: ThemePalette = ThemePalette {
    bg: Color32::from_rgb(231, 236, 241),
    panel: Color32::from_rgb(249, 251, 253),
    panel_dark: Color32::from_rgb(218, 225, 232),
    text: Color32::from_rgb(35, 43, 52),
    muted: Color32::from_rgb(95, 106, 118),
    amber: Color32::from_rgb(166, 101, 22),
    green: Color32::from_rgb(30, 132, 66),
    red: Color32::from_rgb(177, 54, 48),
    edge: Color32::from_rgb(151, 164, 176),
    hover: Color32::from_rgb(232, 239, 245),
    selection: Color32::from_rgb(255, 229, 183),
    toggle_on: Color32::from_rgb(215, 241, 222),
    dark_mode: false,
};

const GREEN_PALETTE: ThemePalette = ThemePalette {
    bg: Color32::from_rgb(36, 41, 30),
    panel: Color32::from_rgb(52, 58, 44),
    panel_dark: Color32::from_rgb(29, 33, 24),
    text: Color32::from_rgb(227, 223, 208),
    muted: Color32::from_rgb(161, 160, 140),
    amber: Color32::from_rgb(229, 166, 68),
    green: Color32::from_rgb(109, 232, 107),
    red: Color32::from_rgb(184, 74, 68),
    edge: Color32::from_rgb(100, 111, 78),
    hover: Color32::from_rgb(64, 71, 51),
    selection: Color32::from_rgb(77, 68, 41),
    toggle_on: Color32::from_rgb(39, 57, 34),
    dark_mode: true,
};

const BROWN_PALETTE: ThemePalette = ThemePalette {
    bg: Color32::from_rgb(36, 29, 24),
    panel: Color32::from_rgb(57, 45, 36),
    panel_dark: Color32::from_rgb(28, 22, 18),
    text: Color32::from_rgb(239, 225, 207),
    muted: Color32::from_rgb(169, 147, 122),
    amber: Color32::from_rgb(225, 165, 91),
    green: Color32::from_rgb(135, 195, 120),
    red: Color32::from_rgb(192, 78, 68),
    edge: Color32::from_rgb(111, 85, 64),
    hover: Color32::from_rgb(72, 56, 44),
    selection: Color32::from_rgb(88, 65, 40),
    toggle_on: Color32::from_rgb(77, 55, 35),
    dark_mode: true,
};

static ACTIVE_THEME: AtomicU8 = AtomicU8::new(AppTheme::Green as u8);

fn palette() -> &'static ThemePalette {
    match ACTIVE_THEME.load(Ordering::Relaxed) {
        0 => &DARK_PALETTE,
        1 => &LIGHT_PALETTE,
        2 => &GREEN_PALETTE,
        _ => &BROWN_PALETTE,
    }
}

const APP_VERSION_DISPLAY: &str = env!("CARGO_PKG_VERSION");
const APP_DISPLAY_TITLE: &str = concat!("RustSnap v", env!("CARGO_PKG_VERSION"));
const PANEL_GAP: f32 = 10.0;
const HELP_ICON_SIZE: f32 = 18.0;
const MIN_SLIDER_WIDTH: f32 = 160.0;
const SLIDER_CONTROL_WIDTH: f32 = 280.0;
const SLIDER_VALUE_WIDTH: f32 = 62.0;

const PAGES: [&str; 7] = [
    "ОБЩИЕ",
    "МЫШЬ",
    "КЛАВИАТУРА",
    "СПИСКИ",
    "ДОП.",
    "SNAPZONE",
    "SNAPAERO",
];
const ACTIONS: [(&str, &str); 29] = [
    ("Move", "ПЕРЕМЕСТИТЬ ОКНО"),
    ("Resize", "ИЗМЕНИТЬ РАЗМЕР"),
    ("Restore", "ВОССТАНОВИТЬ"),
    ("Close", "ЗАКРЫТЬ ОКНО"),
    ("Kill", "ЗАВЕРШИТЬ ПРОЦЕСС"),
    ("Minimize", "СВЕРНУТЬ"),
    ("Maximize", "РАЗВЕРНУТЬ / СВЕРНУТЬ"),
    ("Lower", "НА ЗАДНИЙ ПЛАН"),
    ("Roll", "СВЕРНУТЬ В ЗАГОЛОВОК"),
    ("AlwaysOnTop", "ПОВЕРХ ВСЕХ ОКОН"),
    ("Borderless", "БЕЗ РАМОК"),
    ("Center", "ЦЕНТР ТЕКУЩЕГО МОНИТОРА"),
    ("Center2", "ЦЕНТР ФИЗИЧЕСКОГО МОНИТОРА"),
    ("MaximizeHV", "МАКСИМИЗИРОВАТЬ ПО ОСИ"),
    ("Focus", "ФОКУС ОКНА"),
    ("NStacked", "СЛЕДУЮЩЕЕ ОКНО В СТЕКЕ"),
    ("PStacked", "ПРЕДЫДУЩЕЕ ОКНО В СТЕКЕ"),
    ("StackList", "СПИСОК ОКОН В СТЕКЕ"),
    ("AltTabList", "СПИСОК ОКОН НА МОНИТОРЕ"),
    ("AltTabFullList", "СПИСОК ВСЕХ ОКОН"),
    ("SideSnap", "ПРИЛИПНУТЬ К СТОРОНЕ"),
    ("ExtendSnap", "РАСШИРИТЬ К СЛЕДУЮЩЕЙ ГРАНИЦЕ"),
    ("NLayout", "СЛЕДУЮЩИЙ МАКЕТ"),
    ("PLayout", "ПРЕДЫДУЩИЙ МАКЕТ"),
    ("MinAllOther", "СВЕРНУТЬ ОСТАЛЬНЫЕ ОКНА"),
    ("MoveMonitor", "ПЕРЕМЕСТИТЬ НА СЛЕДУЮЩИЙ МОНИТОР"),
    ("Menu", "МЕНЮ ДЕЙСТВИЙ"),
    ("Mute", "БЕЗ ЗВУКА"),
    ("Nothing", "НЕТ ДЕЙСТВИЯ"),
];
const EXTRA_ACTIONS: [(&str, &str); 4] = [
    ("Volume", "ГРОМКОСТЬ"),
    ("Transparency", "ПРОЗРАЧНОСТЬ"),
    ("Zoom", "ИЗМЕНИТЬ РАЗМЕР КОЛЕСОМ"),
    ("HScroll", "ГОРИЗОНТАЛЬНАЯ ПРОКРУТКА"),
];
const ACTION_GROUPS: [&str; 6] = ["ВСЕ", "ОКНО", "ПОЗИЦИЯ", "СПИСКИ", "СИСТЕМА", "ПРОЧЕЕ"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    General,
    Mouse,
    Keyboard,
    Lists,
    Advanced,
    Zones,
    AeroSnap,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AeroEdge {
    Top,
    Bottom,
    Left,
    Right,
    MainX,
    MainY,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct AeroMarker {
    edge: AeroEdge,
    index: usize,
}

#[derive(Clone, Copy)]
enum KeyboardActionTarget {
    WithoutClick,
    Hotkey(usize),
}

struct RustSnapApp {
    settings: Settings,
    boosty_icon: egui::TextureHandle,
    page: Page,
    list_filter: usize,
    list_entry: String,
    list_search: String,
    selected_rule: Option<usize>,
    rule_added: bool,
    editing_rule: Option<(Option<usize>, WindowRule)>,
    inspected_window: Option<window_probe::WindowProbe>,
    confirm_full_reset: bool,
    about_open: bool,
    test_window_open: bool,
    topmost_count: usize,
    topmost_refresh_at: std::time::Instant,
    import_path: String,
    import_confirm: bool,
    zone_monitor: String,
    zone_key_capture: bool,
    zone_selected: usize,
    zone_drag: Option<u8>,
    monitors: Vec<platform::MonitorDescriptor>,
    monitor_refresh_at: std::time::Instant,
    aero_monitor_id: String,
    aero_marker_drag: Option<AeroMarker>,
    aero_marker_selected: Option<AeroMarker>,
    aero_key_capture: Option<usize>,
    hotkey_capture: Option<usize>,
    mouse_action_search: String,
    mouse_action_group: usize,
    keyboard_picker_target: Option<KeyboardActionTarget>,
    mouse_context: usize,
    mouse_picker_target: Option<(usize, usize)>,
    pending_kill_action: Option<(usize, usize)>,
    nav_drag: Option<u8>,
    nav_hover: Option<u8>,
    notice: String,
    error: String,
    config_path: std::path::PathBuf,
    tray_rx: std::sync::mpsc::Receiver<platform::TrayEvent>,
    exit_from_tray: bool,
    tray_menu_open: bool,
    tray_menu_position: Option<([i32; 2], [i32; 4])>,
    tray_menu_opened_at: Option<std::time::Instant>,
    tray_menu_focus_requested: bool,
    tray_pending_click_deadline: Option<std::time::Instant>,
    tray_ignore_left_click_until: Option<std::time::Instant>,
}

impl RustSnapApp {
    fn new(ctx: &egui::Context, initial_error: String) -> Self {
        let boosty_data =
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/boosty-icon.png"))
                .expect("embedded Boosty icon must be valid PNG");
        let boosty_icon = ctx.load_texture(
            "boosty-original-mark",
            egui::ColorImage::from_rgba_unmultiplied(
                [boosty_data.width as usize, boosty_data.height as usize],
                &boosty_data.rgba,
            ),
            egui::TextureOptions::LINEAR,
        );
        let config_path = Settings::path();
        let mut settings = Settings::load(&config_path);
        normalize_scope_settings(&mut settings);
        if settings.minimize_to_tray && !settings.show_tray_icon {
            settings.minimize_to_tray = false;
        }
        i18n::set_language(&settings.language);
        apply_theme(ctx, &settings.language, &settings.ui_theme);
        let monitors = platform::monitors();
        for monitor in &monitors {
            settings.ensure_aero_monitor(&monitor.id);
        }
        let tray_rx = platform::start_tray(settings.show_tray_icon, settings.enabled);
        let mut startup_error = if initial_error.is_empty() {
            String::new()
        } else {
            format!(
                "{}: {initial_error}",
                i18n::tr("ЗАПУСК БЕЗ ПРАВ АДМИНИСТРАТОРА")
            )
        };
        if let Err(error) =
            platform::configure_autostart(settings.auto_start, settings.run_as_admin)
        {
            if !startup_error.is_empty() {
                startup_error.push_str(" · ");
            }
            startup_error.push_str(&format!("{}: {error}", i18n::tr("ОШИБКА АВТОЗАПУСКА")));
        }
        platform::set_enabled(settings.enabled);
        platform::set_tray_enabled(settings.enabled);
        platform::set_activation_keys(
            settings.activation_keys,
            settings.use_multiple_activation_keys,
        );
        apply_general_runtime(&settings);
        apply_mouse_runtime(&settings);
        platform::set_window_rules(settings.list_mode, &settings.rules);
        apply_keyboard_runtime(&settings);
        Self {
            settings,
            boosty_icon,
            page: Page::General,
            list_filter: 0,
            list_entry: String::new(),
            list_search: String::new(),
            selected_rule: None,
            rule_added: false,
            editing_rule: None,
            inspected_window: None,
            confirm_full_reset: false,
            about_open: false,
            test_window_open: false,
            topmost_count: platform::topmost_window_count(),
            topmost_refresh_at: std::time::Instant::now(),
            import_path: String::new(),
            import_confirm: false,
            zone_monitor: monitors
                .first()
                .map(|m| m.id.clone())
                .unwrap_or_else(|| "DISPLAY1".into()),
            zone_key_capture: false,
            zone_selected: 0,
            zone_drag: None,
            monitor_refresh_at: std::time::Instant::now(),
            aero_monitor_id: monitors
                .first()
                .map(|monitor| monitor.id.clone())
                .unwrap_or_else(|| "DISPLAY1".into()),
            monitors,
            aero_marker_drag: None,
            aero_marker_selected: None,
            aero_key_capture: None,
            hotkey_capture: None,
            mouse_action_search: String::new(),
            mouse_action_group: 0,
            keyboard_picker_target: None,
            mouse_context: 0,
            mouse_picker_target: None,
            pending_kill_action: None,
            nav_drag: None,
            nav_hover: None,
            notice: String::new(),
            error: startup_error,
            config_path,
            tray_rx,
            exit_from_tray: false,
            tray_menu_open: false,
            tray_menu_position: None,
            tray_menu_opened_at: None,
            tray_menu_focus_requested: false,
            tray_pending_click_deadline: None,
            tray_ignore_left_click_until: None,
        }
    }

    fn save(&mut self) {
        match self.settings.save(&self.config_path) {
            Ok(()) => self.error.clear(),
            Err(error) => self.error = format!("{}: {error}", i18n::tr("ОШИБКА СОХРАНЕНИЯ")),
        }
    }

    fn cancel_transient_controls(&mut self) {
        platform::cancel_hotkey_capture();
        self.hotkey_capture = None;
        self.aero_key_capture = None;
        self.zone_key_capture = false;
        self.keyboard_picker_target = None;
        self.mouse_picker_target = None;
        self.pending_kill_action = None;
    }

    fn reset(&mut self) {
        self.settings = Settings::default();
        platform::set_enabled(true);
        platform::set_autofocus(false);
        self.cancel_transient_controls();
        self.list_filter = 0;
        self.list_entry.clear();
        self.list_search.clear();
        self.selected_rule = None;
        self.rule_added = false;
        self.editing_rule = None;
        self.inspected_window = None;
        self.import_path.clear();
        self.import_confirm = false;
        self.zone_drag = None;
        self.zone_selected = 0;
        self.aero_marker_drag = None;
        self.aero_marker_selected = None;
        self.notice = i18n::tr("ВОЗВРАЩЕНЫ НАСТРОЙКИ ПО УМОЛЧАНИЮ").into();
    }

    fn reset_current_page(&mut self) {
        let defaults = Settings::default();
        let page = self.page;
        let settings = &mut self.settings;
        match page {
            Page::General => {
                settings.auto_focus = defaults.auto_focus;
                settings.mdi_support = defaults.mdi_support;
                settings.resize_all = defaults.resize_all;
                settings.avoid_alt_click = defaults.avoid_alt_click;
                settings.auto_start = defaults.auto_start;
                settings.minimize_to_tray = defaults.minimize_to_tray;
                settings.show_tray_icon = defaults.show_tray_icon;
                settings.run_as_admin = defaults.run_as_admin;
                settings.snap_enabled = defaults.snap_enabled;
                settings.snap_with_shift = defaults.snap_with_shift;
                settings.snap_mode = defaults.snap_mode;
                settings.screen_snap_threshold = defaults.screen_snap_threshold;
                settings.window_snap_threshold = defaults.window_snap_threshold;
                settings.screen_snap_gap = defaults.screen_snap_gap;
                settings.window_snap_gap = defaults.window_snap_gap;
                settings.center_mode = defaults.center_mode;
                settings.center_zone_percent = defaults.center_zone_percent;
                settings.center_zone_percent_y = defaults.center_zone_percent_y;
            }
            Page::Mouse => {
                settings.mouse_contexts = defaults.mouse_contexts;
                settings.actions = defaults.actions;
                settings.double_click = defaults.double_click;
                settings.click_delay = defaults.click_delay;
                settings.hotclick_middle = defaults.hotclick_middle;
                settings.hotclick_x1 = defaults.hotclick_x1;
                settings.hotclick_x2 = defaults.hotclick_x2;
                settings.long_left_click_move = defaults.long_left_click_move;
                settings.long_move_action = defaults.long_move_action;
                settings.long_resize_action = defaults.long_resize_action;
                settings.drag_deadzone = defaults.drag_deadzone;
                settings.opacity_step = defaults.opacity_step;
                settings.volume_step = defaults.volume_step;
                settings.opacity_scope = defaults.opacity_scope;
                settings.volume_scope = defaults.volume_scope;
                settings.kill_safety = defaults.kill_safety;
            }
            Page::Keyboard => {
                settings.activation_keys = defaults.activation_keys;
                settings.use_multiple_activation_keys = defaults.use_multiple_activation_keys;
                settings.alternate_modifier = defaults.alternate_modifier;
                settings.inversion = defaults.inversion;
                settings.block_alt_menu = defaults.block_alt_menu;
                settings.pause_scroll_lock = defaults.pause_scroll_lock;
                settings.action_without_click = defaults.action_without_click;
                settings.hotkeys = defaults.hotkeys;
                settings.aero_keys = defaults.aero_keys;
            }
            Page::Lists => {
                settings.list_mode = defaults.list_mode;
                settings.rules = defaults.rules;
                self.selected_rule = None;
                self.list_filter = 0;
                self.list_entry.clear();
                self.list_search.clear();
                self.editing_rule = None;
                self.inspected_window = None;
                self.rule_added = false;
            }
            Page::Advanced => {
                settings.enable_fullscreen = defaults.enable_fullscreen;
                settings.disable_maximized = defaults.disable_maximized;
                settings.aero_top_maximize = defaults.aero_top_maximize;
                settings.aero_shift_double = defaults.aero_shift_double;
                settings.maximize_when_fitting = defaults.maximize_when_fitting;
                settings.restore_title_click = defaults.restore_title_click;
                settings.watchdog_hooks = defaults.watchdog_hooks;
                settings.topmost_indicator = defaults.topmost_indicator;
                settings.ghost_resize = defaults.ghost_resize;
                settings.center_zone_percent = defaults.center_zone_percent;
                settings.center_zone_percent_y = defaults.center_zone_percent_y;
                settings.screen_snap_threshold = defaults.screen_snap_threshold;
                settings.window_snap_threshold = defaults.window_snap_threshold;
                settings.window_snap_gap = defaults.window_snap_gap;
                settings.aero_threshold = defaults.aero_threshold;
                settings.notify_win_event = defaults.notify_win_event;
                settings.multi_instance = defaults.multi_instance;
                settings.aero_horizontal = defaults.aero_horizontal;
                settings.aero_vertical = defaults.aero_vertical;
                settings.resize_timer = defaults.resize_timer;
                settings.drag_opacity = defaults.drag_opacity;
            }
            Page::Zones => {
                settings.zone_enabled = defaults.zone_enabled;
                settings.zone_activation_key = defaults.zone_activation_key;
                settings.zone_gap = defaults.zone_gap;
                settings.zone_monitors = defaults.zone_monitors;
            }
            Page::AeroSnap => {
                settings.aero_snap = defaults.aero_snap;
                settings.smart_aero = defaults.smart_aero;
                settings.smarter_aero = defaults.smarter_aero;
                settings.aero_threshold = defaults.aero_threshold;
                settings.aero_gap = defaults.aero_gap;
                settings.aero_keys = defaults.aero_keys;
                settings.aero_monitors = defaults.aero_monitors;
                settings.aero_empty_behavior = defaults.aero_empty_behavior;
            }
        }
        self.cancel_transient_controls();
        match page {
            Page::Mouse => {
                self.mouse_context = 0;
                self.mouse_action_search.clear();
                self.mouse_action_group = 0;
            }
            Page::Keyboard => {
                self.mouse_action_search.clear();
                self.mouse_action_group = 0;
            }
            Page::Advanced => {
                self.import_path.clear();
                self.import_confirm = false;
            }
            Page::Zones => {
                self.zone_drag = None;
                self.zone_selected = 0;
            }
            Page::AeroSnap => {
                self.aero_marker_drag = None;
                self.aero_marker_selected = None;
            }
            Page::General | Page::Lists => {}
        }
        self.notice = i18n::tr("НАСТРОЙКИ ВКЛАДКИ СБРОШЕНЫ").into();
    }

    fn draw_header(&mut self, ui: &mut egui::Ui) {
        panel(ui, "", |ui| {
            let button_size = 46.0;
            let button_gap = ui.spacing().item_spacing.x;
            ui.horizontal(|ui| {
                let title_text = RichText::new("RUSTSNAP")
                    .size(34.0)
                    .strong()
                    .color(palette().amber);
                let title_width = ui
                    .painter()
                    .layout_no_wrap(
                        "RUSTSNAP".into(),
                        FontId::new(34.0, FontFamily::Proportional),
                        palette().amber,
                    )
                    .size()
                    .x
                    + 8.0;
                ui.allocate_ui_with_layout(
                    Vec2::new(title_width, button_size - 2.0),
                    Layout::bottom_up(Align::Min),
                    |ui| {
                        ui.label(title_text);
                    },
                );
                let version_text = format!("v{APP_VERSION_DISPLAY}");
                let version_font = FontId::new(19.0, FontFamily::Monospace);
                let version_width = ui
                    .painter()
                    .layout_no_wrap(version_text.clone(), version_font, palette().amber)
                    .size()
                    .x;
                ui.allocate_ui_with_layout(
                    Vec2::new(version_width.ceil() + 2.0, button_size - 2.0),
                    Layout::bottom_up(Align::Min),
                    |ui| {
                        ui.label(
                            RichText::new(version_text)
                                .size(19.0)
                                .monospace()
                                .strong()
                                .color(palette().amber),
                        );
                    },
                );
                ui.add_space(12.0);
                let controls_width = button_size * 7.0 + button_gap * 7.0;
                let drag_width = (ui.available_width() - controls_width).max(0.0);
                let (_, drag_response) = ui.allocate_exact_size(
                    Vec2::new(drag_width, button_size),
                    Sense::click_and_drag(),
                );
                if drag_response.drag_started() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                let current_theme = AppTheme::from_setting(&self.settings.ui_theme);
                if header_icon_button(ui, HeaderIcon::Theme, "СМЕНИТЬ ТЕМУ", false).clicked()
                {
                    self.settings.ui_theme = current_theme.next().key().to_owned();
                }
                if header_icon_button(ui, HeaderIcon::About, "О ПРОГРАММЕ", false).clicked()
                {
                    self.about_open = true;
                }
                let boosty_response =
                    header_icon_button(ui, HeaderIcon::Boosty, "BOOSTY · ПОДДЕРЖАТЬ", false);
                ui.painter().image(
                    self.boosty_icon.id(),
                    boosty_response.rect.shrink(4.0),
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
                if boosty_response.clicked() {
                    open_external_url("https://boosty.to/qeniyt/donate");
                }
                if header_icon_button(ui, HeaderIcon::Coffee, "KO-FI · УГОСТИТЬ КОФЕ", false)
                    .clicked()
                {
                    open_external_url("https://ko-fi.com/qeniyt");
                }
                if header_icon_button(ui, HeaderIcon::Github, "GITHUB · РЕПОЗИТОРИЙ", false)
                    .clicked()
                {
                    open_external_url("https://github.com/grtgee/RustSnap");
                }
                if header_icon_button(ui, HeaderIcon::Minimize, "СВЕРНУТЬ", false).clicked()
                {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
                if header_icon_button(ui, HeaderIcon::Close, "ЗАКРЫТЬ", true).clicked() {
                    ui_sound::play(ui_sound::Effect::WaterDrop);
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
        ui.add_space(PANEL_GAP);
    }

    fn draw_navigation(&mut self, ui: &mut egui::Ui) {
        panel(ui, "", |ui| {
            let gap = ui.spacing().item_spacing.x;
            let (area, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 48.0), Sense::hover());
            let tab_width = (area.width() - gap * (PAGES.len() - 1) as f32) / PAGES.len() as f32;
            let stride = tab_width + gap;
            let pointer_down = ui.input(|input| input.pointer.primary_down());

            for page_id in 0..PAGES.len() as u8 {
                let slot = self
                    .settings
                    .page_order
                    .iter()
                    .position(|candidate| *candidate == page_id)
                    .unwrap_or(page_id as usize);
                let animated_slot = ui.ctx().animate_value_with_time(
                    egui::Id::unique(("rustsnap-nav-position", page_id)),
                    slot as f32,
                    0.22,
                );
                let rect = egui::Rect::from_min_size(
                    egui::pos2(area.left() + animated_slot * stride, area.top() + 1.0),
                    Vec2::new(tab_width, 44.0),
                );
                let response = ui.interact(
                    rect,
                    egui::Id::unique(("rustsnap-nav-tab", page_id)),
                    Sense::click_and_drag(),
                );
                let page = page_from_index(page_id as usize);
                let active = self.page == page;
                let dragged = self.nav_drag == Some(page_id);
                let fill = if dragged || response.hovered() {
                    palette().hover
                } else if active {
                    palette().panel_dark
                } else {
                    palette().panel
                };
                ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(6),
                    Stroke::new(
                        if active || dragged { 1.5 } else { 1.0 },
                        if active {
                            palette().amber
                        } else if dragged {
                            palette().green
                        } else {
                            palette().edge
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    i18n::tr(PAGES[page_id as usize]),
                    FontId::new(15.0, FontFamily::Monospace),
                    if active {
                        palette().amber
                    } else {
                        palette().text
                    },
                );
                if active {
                    let led = egui::Rect::from_min_max(
                        rect.left_bottom() + Vec2::new(5.0, -4.0),
                        rect.right_bottom() + Vec2::new(-5.0, -1.0),
                    );
                    ui.painter()
                        .rect_filled(led, CornerRadius::ZERO, palette().green);
                }

                if response.drag_started() {
                    self.nav_drag = Some(page_id);
                    self.nav_hover = None;
                }
                if response.clicked() && self.nav_drag.is_none() {
                    ui_sound::play(ui_sound::Effect::SubtleClick);
                    if self.page != page {
                        self.page = page;
                        self.cancel_transient_controls();
                    }
                }
            }

            if !pointer_down {
                if let (Some(dragged), Some(pointer)) = (
                    self.nav_drag,
                    ui.input(|input| input.pointer.interact_pos()),
                ) && area.contains(pointer)
                {
                    let target_slot = (((pointer.x - area.left()) / stride).floor() as usize)
                        .min(PAGES.len() - 1);
                    if let Some(source_slot) = self
                        .settings
                        .page_order
                        .iter()
                        .position(|page| *page == dragged)
                        && source_slot != target_slot
                    {
                        let page = self.settings.page_order[source_slot];
                        if source_slot < target_slot {
                            self.settings
                                .page_order
                                .copy_within(source_slot + 1..=target_slot, source_slot);
                        } else {
                            self.settings
                                .page_order
                                .copy_within(target_slot..source_slot, target_slot + 1);
                        }
                        self.settings.page_order[target_slot] = page;
                    }
                }
                self.nav_drag = None;
                self.nav_hover = None;
            }

            if let Some(page_id) = self.nav_drag
                && let Some(pointer) = ui.input(|input| input.pointer.interact_pos())
            {
                let ghost = egui::Rect::from_center_size(
                    egui::pos2(pointer.x, area.center().y),
                    Vec2::new(tab_width, 44.0),
                );
                ui.painter().rect_filled(
                    ghost.translate(Vec2::new(0.0, 3.0)),
                    CornerRadius::same(6),
                    Color32::from_black_alpha(95),
                );
                ui.painter()
                    .rect_filled(ghost, CornerRadius::same(6), palette().panel_dark);
                ui.painter().rect_stroke(
                    ghost,
                    CornerRadius::same(6),
                    Stroke::new(1.5, palette().green),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    ghost.center(),
                    Align2::CENTER_CENTER,
                    i18n::tr(PAGES[page_id as usize]),
                    FontId::new(15.0, FontFamily::Monospace),
                    palette().amber,
                );
            }
        });
    }

    fn draw_footer(&mut self, ui: &mut egui::Ui) {
        panel(ui, "", |ui| {
            ui.set_min_width(ui.available_width());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let enabled_label = if self.settings.enabled {
                    "ПАУЗА"
                } else {
                    "ЗАПУСТИТЬ"
                };
                if ui
                    .add_sized([140.0, 40.0], ButtonStyle::new(enabled_label, false))
                    .clicked()
                {
                    self.settings.enabled = !self.settings.enabled;
                    platform::set_enabled(self.settings.enabled);
                    self.notice.clear();
                }
                if ui
                    .add_sized([160.0, 40.0], ButtonStyle::new("СБРОС ВКЛАДКИ", false))
                    .clicked()
                {
                    self.reset_current_page();
                }
                if ui
                    .add_sized([145.0, 40.0], ButtonStyle::new("ПОЛНЫЙ СБРОС", true))
                    .clicked()
                {
                    self.confirm_full_reset = true;
                }
            });
            if !self.notice.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(&self.notice)
                        .size(11.0)
                        .color(palette().muted),
                );
            }
            if !self.error.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(&self.error).size(11.0).color(palette().red));
            }
        });
        if self.confirm_full_reset {
            let mut open = true;
            let mut reset = false;
            let mut cancel = false;
            egui::Window::new(i18n::tr("ПОДТВЕРЖДЕНИЕ ПОЛНОГО СБРОСА"))
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .show(ui.ctx(), |ui| {
                    ui.label(i18n::tr("СБРОСИТЬ ВСЕ НАСТРОЙКИ RUSTSNAP?"));
                    ui.horizontal(|ui| {
                        if ui.add(ButtonStyle::new("СБРОСИТЬ ВСЁ", true)).clicked() {
                            reset = true;
                        }
                        if ui.button(i18n::tr("ОТМЕНА")).clicked() {
                            cancel = true;
                        }
                    });
                });
            if reset {
                self.reset();
                self.confirm_full_reset = false;
            } else if !open || cancel {
                self.confirm_full_reset = false;
            }
        }
    }

    fn draw_tray_menu(&mut self, ctx: &egui::Context) {
        if !self.tray_menu_open {
            return;
        }
        let Some(([x_px, y_px], [left_px, top_px, right_px, bottom_px])) = self.tray_menu_position
        else {
            self.tray_menu_open = false;
            return;
        };
        let width = 286.0;
        let height = 280.0;
        let pixels_per_point = ctx.pixels_per_point().max(0.5);
        let work_left = left_px as f32 / pixels_per_point;
        let work_top = top_px as f32 / pixels_per_point;
        let work_right = right_px as f32 / pixels_per_point;
        let work_bottom = bottom_px as f32 / pixels_per_point;
        let max_x = (work_right - width).max(work_left);
        let max_y = (work_bottom - height).max(work_top);
        let position = egui::pos2(
            (x_px as f32 / pixels_per_point - width - 8.0).clamp(work_left, max_x),
            (y_px as f32 / pixels_per_point - height - 8.0).clamp(work_top, max_y),
        );
        let opened_at = self.tray_menu_opened_at;
        let mut close_menu = false;
        let mut exit_requested = false;
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("rustsnap-tray-menu"),
            egui::ViewportBuilder::default()
                .with_title("Rust Snap")
                .with_inner_size([width, height])
                .with_position(position)
                .with_decorations(false)
                .with_resizable(false)
                .with_taskbar(false)
                .with_always_on_top(),
            |popup_ui, _| {
                if !self.tray_menu_focus_requested {
                    popup_ui
                        .ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Focus);
                    self.tray_menu_focus_requested = true;
                }
                let dismiss = popup_ui.input(|input| {
                    input.viewport().close_requested()
                        || input.key_pressed(egui::Key::Escape)
                        || (input.viewport().focused == Some(false)
                            && opened_at
                                .is_some_and(|at| at.elapsed() >= Duration::from_millis(250)))
                });
                if dismiss {
                    close_menu = true;
                    return;
                }
                egui::CentralPanel::default()
                    .frame(
                        Frame::new()
                            .fill(palette().bg)
                            .stroke(Stroke::NONE)
                            .inner_margin(Margin::same(5)),
                    )
                    .show(popup_ui, |ui| {
                        let output = Frame::new()
                            .fill(palette().panel)
                            .stroke(Stroke::new(1.0, palette().edge))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("RUSTSNAP")
                                            .size(18.0)
                                            .strong()
                                            .color(palette().amber),
                                    );
                                });
                                ui.separator();
                                toggle(ui, "ПРИЛИПАНИЕ", &mut self.settings.snap_enabled);
                                toggle(ui, "РЕЖИМ SNAPZONE", &mut self.settings.zone_enabled);
                                toggle(ui, "SNAPAERO", &mut self.settings.aero_snap);
                                ui.separator();
                                if ui
                                    .add_sized(
                                        [ui.available_width(), 34.0],
                                        ButtonStyle::new("ВЫЙТИ", false),
                                    )
                                    .clicked()
                                {
                                    ui_sound::play(ui_sound::Effect::WaterDrop);
                                    exit_requested = true;
                                }
                            });
                        draw_rivets(ui, output.response.rect);
                    });
            },
        );
        if close_menu || exit_requested {
            self.tray_menu_open = false;
        }
        if exit_requested {
            self.exit_from_tray = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if close_menu || exit_requested {
            self.tray_menu_focus_requested = false;
        }
    }
}

impl eframe::App for RustSnapApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        palette().bg.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let previous_settings = self.settings.clone();
        while let Ok(event) = self.tray_rx.try_recv() {
            match event {
                platform::TrayEvent::LeftClick => {
                    let now = std::time::Instant::now();
                    if self
                        .tray_ignore_left_click_until
                        .is_some_and(|deadline| now <= deadline)
                    {
                        self.tray_ignore_left_click_until = None;
                    } else {
                        self.tray_ignore_left_click_until = None;
                        self.tray_pending_click_deadline =
                            Some(now + platform::tray_double_click_delay());
                        self.tray_menu_open = false;
                    }
                }
                platform::TrayEvent::DoubleClick => {
                    self.tray_pending_click_deadline = None;
                    self.tray_ignore_left_click_until =
                        Some(std::time::Instant::now() + Duration::from_millis(120));
                    self.tray_menu_open = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                platform::TrayEvent::ContextMenu { x, y, work_area } => {
                    self.tray_pending_click_deadline = None;
                    self.tray_ignore_left_click_until = None;
                    ui_sound::play(ui_sound::Effect::SubtleClick);
                    self.tray_menu_open = true;
                    self.tray_menu_position = Some(([x, y], work_area));
                    self.tray_menu_opened_at = Some(std::time::Instant::now());
                    self.tray_menu_focus_requested = false;
                }
            }
            ctx.request_repaint();
        }
        if self
            .tray_pending_click_deadline
            .is_some_and(|deadline| std::time::Instant::now() >= deadline)
        {
            self.settings.enabled = !self.settings.enabled;
            self.tray_pending_click_deadline = None;
        }
        if self.monitor_refresh_at.elapsed() >= Duration::from_secs(2) {
            self.monitor_refresh_at = std::time::Instant::now();
            let discovered_monitors = platform::monitors();
            if !discovered_monitors.is_empty()
                && discovered_monitors
                    .iter()
                    .map(|monitor| &monitor.id)
                    .ne(self.monitors.iter().map(|monitor| &monitor.id))
            {
                self.monitors = discovered_monitors;
                for monitor in &self.monitors {
                    self.settings.ensure_aero_monitor(&monitor.id);
                    self.settings.ensure_zone_monitor(&monitor.id);
                }
                if !self
                    .monitors
                    .iter()
                    .any(|monitor| monitor.id == self.aero_monitor_id)
                {
                    self.aero_monitor_id = self
                        .monitors
                        .first()
                        .map(|monitor| monitor.id.clone())
                        .unwrap_or_else(|| "DISPLAY1".into());
                }
                if !self
                    .monitors
                    .iter()
                    .any(|monitor| monitor.id == self.zone_monitor)
                {
                    self.zone_monitor = self
                        .monitors
                        .first()
                        .map(|m| m.id.clone())
                        .unwrap_or_else(|| "DISPLAY1".into());
                }
            }
        }
        if self.page == Page::Advanced
            && self.settings.topmost_indicator
            && self.topmost_refresh_at.elapsed() >= Duration::from_secs(1)
        {
            self.topmost_refresh_at = std::time::Instant::now();
            self.topmost_count = platform::topmost_window_count();
        }
        Frame::new()
            .fill(palette().bg)
            .inner_margin(Margin {
                left: 12,
                right: 12,
                top: 12,
                bottom: 6,
            })
            .show(ui, |ui| {
                self.draw_header(ui);
                self.draw_navigation(ui);
                ui.add_space(PANEL_GAP);
                egui::Panel::bottom("rustsnap_footer")
                    .frame(egui::Frame::new().inner_margin(Margin {
                        left: 0,
                        right: 0,
                        top: PANEL_GAP as i8,
                        bottom: 0,
                    }))
                    .show(ui, |ui| {
                        self.draw_footer(ui);
                    });
                egui::CentralPanel::default()
                    .frame(egui::Frame::new())
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| match self.page {
                                Page::General => {
                                    general_page(ui, &mut self.settings, &mut self.error)
                                }
                                Page::Mouse => mouse_page(
                                    ui,
                                    &mut self.settings,
                                    &mut self.mouse_context,
                                    &mut self.mouse_action_search,
                                    &mut self.mouse_action_group,
                                    &mut self.mouse_picker_target,
                                    &mut self.pending_kill_action,
                                ),
                                Page::Keyboard => self.keyboard_page(ui),
                                Page::Lists => self.lists_page(ui),
                                Page::Advanced => advanced_page(
                                    ui,
                                    &mut self.settings,
                                    &mut self.test_window_open,
                                    self.topmost_count,
                                    &mut self.import_path,
                                    &mut self.import_confirm,
                                    &mut self.notice,
                                    &mut self.error,
                                ),
                                Page::Zones => self.zones_page(ui),
                                Page::AeroSnap => self.aero_snap_page(ui),
                            });
                    });
            });

        if self.about_open {
            egui::Window::new(i18n::tr("О ПРОГРАММЕ"))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .collapsible(false)
                .resizable(false)
                .default_width(430.0)
                .open(&mut self.about_open)
                .show(&ctx, |ui| {
                    panel(ui, APP_DISPLAY_TITLE, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new("RUSTSNAP")
                                    .size(28.0)
                                    .strong()
                                    .color(palette().amber),
                            );
                            ui.label(
                                RichText::new(format!("v{APP_VERSION_DISPLAY}"))
                                    .color(palette().amber),
                            );
                            ui.label(
                                RichText::new(i18n::tr("RUSTSNAP · УПРАВЛЕНИЕ ОКНАМИ"))
                                    .color(palette().text),
                            );
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(i18n::tr(
                                    "УПРАВЛЕНИЕ ОКНАМИ С ПОМОЩЬЮ ALT, МЫШИ И ГОРЯЧИХ КЛАВИШ",
                                ))
                                .color(palette().muted),
                            );
                        });
                    });
                });
        }
        if self.tray_menu_open {
            self.draw_tray_menu(&ctx);
        }
        if self.settings != previous_settings {
            platform::set_enabled(self.settings.enabled);
            platform::set_tray_enabled(self.settings.enabled);
            if self.settings.zone_monitors != previous_settings.zone_monitors
                || self.settings.zone_gap != previous_settings.zone_gap
            {
                platform::reset_zone_layout_overrides();
            }
            platform::set_activation_keys(
                self.settings.activation_keys,
                self.settings.use_multiple_activation_keys,
            );
            apply_general_runtime(&self.settings);
            apply_mouse_runtime(&self.settings);
            platform::set_window_rules(self.settings.list_mode, &self.settings.rules);
            apply_keyboard_runtime(&self.settings);
            platform::set_tray_visible(self.settings.show_tray_icon);
            self.save();
            if self.settings.language != previous_settings.language
                || self.settings.ui_theme != previous_settings.ui_theme
            {
                apply_theme(&ctx, &self.settings.language, &self.settings.ui_theme);
            }
            if let Err(error) =
                platform::configure_autostart(self.settings.auto_start, self.settings.run_as_admin)
            {
                self.error = format!("{}: {error}", i18n::tr("ОШИБКА АВТОЗАПУСКА"));
            }
        }
        if ui.input(|input| input.viewport().close_requested())
            && !self.exit_from_tray
            && self.settings.minimize_to_tray
            && self.settings.show_tray_icon
        {
            // With this option enabled, the close button hides the window but keeps the tray host alive.
            self.cancel_transient_controls();
            self.save();
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        if self.test_window_open {
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("rustsnap-test-window"),
                egui::ViewportBuilder::default()
                    .with_title("RustSnap · Test")
                    .with_inner_size([520.0, 340.0])
                    .with_resizable(true),
                |test_ctx, _| {
                    if test_ctx.input(|input| input.viewport().close_requested()) {
                        self.test_window_open = false;
                    }
                    egui::CentralPanel::default().show(test_ctx, |ui| {
                        ui.heading(i18n::tr("ТЕСТОВОЕ ОКНО"));
                        ui.label(i18n::tr("Перемести это окно к краю экрана или измени его размер с помощью настроенных жестов."));
                        ui.add_space(12.0);
                        ui.label(i18n::tr("Окно можно свободно перемещать и изменять его размер."));
                    });
                },
            );
        }
        ctx.request_repaint_after(if self.tray_pending_click_deadline.is_some() {
            Duration::from_millis(20)
        } else {
            Duration::from_millis(250)
        });
    }
}

fn general_page(ui: &mut egui::Ui, s: &mut Settings, error_message: &mut String) {
    let raw_hook_status = platform::status();
    let hook_status = if raw_hook_status.contains("РАБОТАЕТ") {
        i18n::tr("ГЛОБАЛЬНЫЙ ХУК: РАБОТАЕТ · ЖЕСТЫ ВКЛЮЧЕНЫ")
    } else if raw_hook_status.contains("ПАУЗА") {
        i18n::tr("ХУК НА ПАУЗЕ")
    } else if raw_hook_status.contains("НЕ ЗАПУЩЕН") {
        i18n::tr("ХУК НЕ ЗАПУЩЕН")
    } else {
        i18n::tr("ЗАПУСК ХУКА…")
    };
    ui.columns(2, |columns| {
        panel(&mut columns[0], "ПОВЕДЕНИЕ", |ui| {
            general_toggle(ui, "ПРИЛОЖЕНИЕ НАВЕРХ", &mut s.auto_focus);
            general_toggle(ui, "ПОДДЕРЖКА MDI", &mut s.mdi_support);
            general_toggle(ui, "ИЗМЕНЯТЬ РАЗМЕР ВСЕХ ОКОН", &mut s.resize_all);
            general_toggle(ui, "НЕ ПЕРЕХВАТЫВАТЬ ALT+КЛИК", &mut s.avoid_alt_click);
        });
        panel(&mut columns[0], "АВТОЗАПУСК", |ui| {
            general_toggle(ui, "АВТОЗАПУСК", &mut s.auto_start);
            general_toggle(ui, "СВОРАЧИВАТЬ В ТРЕЙ", &mut s.minimize_to_tray);
            general_toggle(ui, "ПОКАЗЫВАТЬ ЗНАЧОК В ТРЕЕ", &mut s.show_tray_icon);
            if !s.show_tray_icon {
                s.minimize_to_tray = false;
            }
            general_toggle(ui, "ЗАПУСК ОТ АДМИНИСТРАТОРА", &mut s.run_as_admin);
            if ui
                .add(ButtonStyle::new("ПОВЫСИТЬ ПРАВА СЕЙЧАС", false))
                .clicked()
            {
                if let Err(error) = platform::restart_elevated() {
                    *error_message = error;
                }
            }
            ui.label(
                RichText::new(if platform::is_elevated() {
                    i18n::tr("ТЕКУЩИЙ ПРОЦЕСС ЗАПУЩЕН С ПОВЫШЕННЫМИ ПРАВАМИ")
                } else {
                    i18n::tr("ТЕКУЩИЙ ПРОЦЕСС ЗАПУЩЕН БЕЗ ПОВЫШЕНИЯ · КНОПКА ЗАПРОСИТ UAC")
                })
                .size(10.0)
                .color(palette().muted),
            );
        });

        panel(&mut columns[0], "СОСТОЯНИЕ ЯДРА", |ui| {
            ui.add_sized(
                [ui.available_width(), 22.0],
                egui::Label::new(RichText::new(hook_status).strong().color(if s.enabled {
                    palette().green
                } else {
                    palette().muted
                }))
                .halign(Align::Min)
                .truncate(),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(i18n::tr(
                        "ДЛЯ УПРАВЛЕНИЯ ОКНАМИ С ПОВЫШЕННЫМИ ПРАВАМИ НУЖЕН АДМИНИСТРАТОР",
                    ))
                    .size(11.0)
                    .color(palette().muted),
                )
                .wrap(),
            );
        });

        panel(&mut columns[1], "ПРИЛИПАНИЕ", |ui| {
            general_toggle(ui, "ПРИЛИПАНИЕ", &mut s.snap_enabled);
            general_toggle(ui, "ПРИЛИПАНИЕ С SHIFT", &mut s.snap_with_shift);
            general_combo(
                ui,
                "ПРИЛИПАНИЕ К",
                &mut s.snap_mode,
                &[
                    ("Outside", "ЭКРАН И ПРИЛОЖЕНИЯ", "SCREEN AND APPLICATIONS"),
                    ("Screen", "ЭКРАН", "SCREEN"),
                    ("Applications", "ПРИЛОЖЕНИЯ", "APPLICATIONS"),
                    (
                        "Inside",
                        "ЭКРАН + ВНУТРЕННИЕ КРАЯ",
                        "SCREEN + WINDOW INSIDE EDGES",
                    ),
                ],
            );
            slider(
                ui,
                "ПРИЛИПАНИЕ К ЭКРАНУ",
                &mut s.screen_snap_threshold,
                0..=100,
                " PX",
            );
            slider(
                ui,
                "ЗАЗОР ОТ КРАЯ ЭКРАНА",
                &mut s.screen_snap_gap,
                0..=64,
                " PX",
            );
            slider(
                ui,
                "ПРИЛИПАНИЕ К ПРИЛОЖЕНИЯМ",
                &mut s.window_snap_threshold,
                0..=100,
                " PX",
            );
            slider(
                ui,
                "ЗАЗОР МЕЖДУ ПРИЛОЖЕНИЯМИ",
                &mut s.window_snap_gap,
                0..=64,
                " PX",
            );
        });
        panel(&mut columns[1], "РЕСАЙЗ ИЗ ЦЕНТРА", |ui| {
            general_combo(
                ui,
                "РЕЖИМ",
                &mut s.center_mode,
                &[
                    ("AllDirections", "Все направления", "All directions"),
                    (
                        "BottomRight",
                        "За нижний правый угол",
                        "Bottom-right corner",
                    ),
                    ("Move", "Перемещать", "Move"),
                    (
                        "ClosestSide",
                        "Ближайшая сторона (диагонали)",
                        "Closest side (diagonals)",
                    ),
                ],
            );
            slider(
                ui,
                "ЦЕНТРАЛЬНАЯ ОБЛАСТЬ (%)",
                &mut s.center_zone_percent,
                0..=100,
                "%",
            );
        });
        panel(&mut columns[1], "ЯЗЫК", |ui| {
            setting_row(ui, "ЯЗЫК", 38.0, 230.0, |ui| {
                let mut selection_changed = false;
                let response = egui::ComboBox::from_id_salt("language")
                    .selected_text(i18n::language_name(&s.language))
                    .width(ui.available_width())
                    .truncate()
                    .show_ui(ui, |ui| {
                        for locale in &i18n::LOCALES {
                            let response = ui.selectable_value(
                                &mut s.language,
                                locale.code.to_owned(),
                                locale.name,
                            );
                            selection_changed |= response.changed();
                        }
                    });
                if selection_changed || response.response.clicked() {
                    ui_sound::play(ui_sound::Effect::SubtleClick);
                }
            });
        });
    });
}

fn setting_help_icon(ui: &mut egui::Ui, setting: &str) {
    let tip = if setting.starts_with("ПОДСКАЗКА ") {
        Some(setting)
    } else {
        match setting {
            "ПРИЛОЖЕНИЕ НАВЕРХ" => Some(
                "При включении окно, которым управляешь, становится активным и выходит на передний план.",
            ),
            "ПОДДЕРЖКА MDI" => {
                Some("Включает работу с дочерними окнами внутри MDI-приложений.")
            }
            "ИЗМЕНЯТЬ РАЗМЕР ВСЕХ ОКОН" => {
                Some("Разрешает изменение размера окон, которые обычно исключаются из обработки.")
            }
            "НЕ ПЕРЕХВАТЫВАТЬ ALT+КЛИК" => Some(
                "Оставляет обычные сочетания Alt+клик приложению, когда RustSnap не выполняет жест.",
            ),
            "АВТОЗАПУСК" => Some("Запускает RustSnap автоматически при входе в Windows."),
            "СВОРАЧИВАТЬ В ТРЕЙ" => {
                Some("Закрытие главного окна скрывает приложение в системный трей вместо выхода.")
            }
            "ПОКАЗЫВАТЬ ЗНАЧОК В ТРЕЕ" => {
                Some("Показывает значок RustSnap в области уведомлений.")
            }
            "ЗАПУСК ОТ АДМИНИСТРАТОРА" => Some(
                "Запускает RustSnap с повышенными правами, чтобы управлять окнами приложений с повышенными правами.",
            ),
            "ИМИТИРОВАТЬ SNAPAERO" => Some(
                "Включает изменение размера окна при перетаскивании к краям экрана по правилам SNAPAERO.",
            ),
            "SMART AERO DIMENSIONS" => Some(
                "Позволяет SNAPAERO подбирать размер окна по соседним окнам, оставляя им свободное место.",
            ),
            "SMARTER AERO DIMENSIONS" => {
                Some("Уточняет автоматический размер с учётом уже размещённых окон и их границ.")
            }
            "ПОРОГ SNAPAERO" => {
                Some("Задаёт расстояние от края экрана, в пределах которого SNAPAERO срабатывает.")
            }
            "ЗАЗОР SNAPAERO" => Some(
                "Задаёт отступ между окном и краем экрана после применения SNAPAERO. Отрицательное значение перекрывает щель.",
            ),
            "ПРИЛИПАНИЕ" => Some(
                "Включает магнитное притягивание окна к выбранным краям экрана и соседних окон.",
            ),
            "ПРИЛИПАНИЕ С SHIFT" => {
                Some("Включает тот же режим прилипания только пока удерживается Shift.")
            }
            "ПРИЛИПАНИЕ К" => Some(
                "Выбирает, к каким границам притягивать окно: экрану, соседним окнам или обоим.",
            ),
            "ПРИЛИПАНИЕ К ЭКРАНУ" => {
                Some("Максимальная дистанция до края экрана, на которой окно притягивается к нему.")
            }
            "ЗАЗОР ОТ КРАЯ ЭКРАНА" => {
                Some("Оставляет заданный отступ между прилипшим окном и краем экрана.")
            }
            "ПРИЛИПАНИЕ К ПРИЛОЖЕНИЯМ" => Some(
                "Максимальная дистанция до соседнего окна, на которой окна притягиваются друг к другу.",
            ),
            "ЗАЗОР МЕЖДУ ПРИЛОЖЕНИЯМИ" => {
                Some("Оставляет заданный отступ между окнами после прилипания.")
            }
            "РЕЖИМ" => Some(
                "Определяет, какие стороны окна двигаются при жесте из центральной области: все, две от угла, перемещение окна или ближайшая сторона.",
            ),
            "ЦЕНТРАЛЬНАЯ ОБЛАСТЬ (%)" => Some(
                "Размер центральной области задаётся в процентах от всего окна по ширине и высоте.",
            ),
            "ПРОЗРАЧНОСТЬ ПРИ ДРАГЕ" => {
                Some("Задаёт прозрачность окна, пока оно перемещается или меняет размер.")
            }
            "ШАГ ПРОЗРАЧНОСТИ" => Some(
                "Указывает, на сколько процентных пунктов меняется прозрачность за одно действие колеса.",
            ),
            "ШАГ ГРОМКОСТИ" => Some(
                "Указывает, на сколько нажатий громкости меняется уровень за одно действие колеса.",
            ),
            "ЗАЩИТА KILL" => Some(
                "Выбирает подтверждение для команды завершения процесса: повторный вызов, удержание Shift или подтверждение.",
            ),
            "ДВОЙНОЙ КЛИК: ПЕРЕКЛЮЧАТЬ MAXIMIZE / RESTORE" => Some(
                "Включает переключение окна между обычным и развёрнутым размером двойным щелчком.",
            ),
            "АКТИВИРОВАТЬ КЛИКОМ · ЗАХВАТ ВВОДА МОЖЕТ МЕШАТЬ СРЕДНЕМУ КЛИКУ В БРАУЗЕРЕ И КНОПКАМ БОКОВОЙ МЫШИ." => {
                Some(
                    "Активирует действия боковыми кнопками или средним нажатием без Alt. Захват этих кнопок может мешать браузеру и другим программам.",
                )
            }
            "ПЕРЕМЕЩАТЬ ОКНО ДОЛГИМ ЛКМ" => Some(
                "Позволяет переместить окно долгим нажатием левой кнопки на его заголовке без клавиши Alt.",
            ),
            "ДОЛГОЕ НАЖАТИЕ БЕЗ СДВИГА" => Some(
                "Задаёт отдельное действие, если кнопку Move или Resize удерживали, но курсор не сдвинулся дальше deadzone.",
            ),
            "LONG DRAG-FREE MOVE" => Some(
                "Действие, которое выполнится при удержании жеста Move без заметного движения курсора.",
            ),
            "LONG DRAG-FREE RESIZE" => Some(
                "Действие, которое выполнится при удержании жеста Resize без заметного движения курсора.",
            ),
            "ЗАДЕРЖКА" => Some(
                "Сколько миллисекунд нужно удерживать кнопку до запуска действия без перетаскивания.",
            ),
            "DEADZONE" => Some(
                "Допустимое перемещение курсора в пикселях. Пока курсор остаётся внутри этой области, жест считается удержанием без движения.",
            ),
            "БЕЗ КЛАВИШИ АКТИВАЦИИ" => Some(
                "Включает назначения заголовка без Alt. Обычные клики по заголовку могут быть перехвачены RustSnap.",
            ),
            "С КЛАВИШЕЙ АКТИВАЦИИ" => Some(
                "Включает назначения заголовка только при удержании клавиши активации вместе с нажатием мыши.",
            ),
            "КОНТЕКСТЫ НАЗНАЧЕНИЙ" => Some(
                "Здесь выбирается набор назначений мыши: основной, альтернативный, заголовок окна, перемещение или изменение размера.",
            ),
            "НАЗНАЧЕНИЯ ВВОДА" => Some(
                "Для выбранного контекста назначь отдельное действие каждой кнопке мыши и каждому направлению колеса.",
            ),
            "ПОВЕДЕНИЕ И БЕЗОПАСНОСТЬ" => Some(
                "Настройки ниже задают поведение двойного клика, колеса, активации кнопками и защиту опасной команды Kill.",
            ),
            "КЛАВИШИ АКТИВАЦИИ" => {
                Some("Выбранные клавиши нужно удерживать, чтобы жесты мыши RustSnap были активны.")
            }
            "УДЕРЖИВАТЬ ВСЕ ВЫБРАННЫЕ КЛАВИШИ" => Some(
                "Если включено, для активации нужно удерживать каждую отмеченную клавишу одновременно.",
            ),
            "МОДИФИКАТОР ALTERNATE" => Some(
                "Эта клавиша переключает назначения мыши на альтернативный контекст, пока она удерживается вместе с Alt.",
            ),
            "КЛАВИША ДЛЯ СМЕНЫ MOVE / RESIZE" => Some(
                "Удерживай выбранный модификатор во время жеста, чтобы временно поменять местами действия Move и Resize.",
            ),
            "ПУСТОЙ МОНИТОР" => {
                Some("Задаёт результат, если SNAPAERO сработал на мониторе без разделителей.")
            }
            "ДЕЙСТВИЕ ПРИ НАЖАТИИ КЛАВИШИ АКТИВАЦИИ БЕЗ КЛИКА" => {
                Some(
                    "Выбранное действие выполняется один раз, когда клавиша активации нажата без клика мышью.",
                )
            }
            "ЦЕНТР X" => {
                Some("Задаёт ширину центральной зоны ресайза в процентах от ширины окна.")
            }
            "ЦЕНТР Y" => {
                Some("Задаёт высоту центральной зоны ресайза в процентах от высоты окна.")
            }
            "ПОРОГ СТЫКОВКИ" => Some(
                "Максимальное расстояние до края экрана, при котором окно притягивается к нему.",
            ),
            "ЧАСТОТА ОБНОВЛЕНИЯ ОКОН" => {
                Some("Частота обновления позиции окна во время жеста. Ноль выбирает режим 60 Гц.")
            }
            "АВТОМАКСИМИЗАЦИЯ ПО РАЗМЕРУ ЭКРАНА" => Some(
                "После перемещения к границам рабочей области разворачивает окно, если оно точно заняло всю область.",
            ),
            "ВЕРХНИЙ КРАЙ: МАКСИМИЗАЦИЯ" => Some(
                "При перетаскивании окна к верхнему краю монитора разворачивает его на весь экран.",
            ),
            "SHIFT: 2X SNAPAERO" => Some(
                "Удерживай Shift при отпускании окна, чтобы удвоить размер области SNAPAERO в сторону от края.",
            ),
            "ВОССТАНОВЛЕНИЕ КЛИКОМ ПО ЗАГОЛОВКУ" => Some(
                "Один клик по середине заголовка возвращает развёрнутое окно к обычному размеру.",
            ),
            "ПРИЗРАЧНЫЙ РЕСАЙЗ" => {
                Some("Применяет настройку прозрачности к окну во время изменения его размера.")
            }
            "РАБОТАТЬ В ПОЛНОЭКРАННЫХ ОКНАХ" => {
                Some("Разрешает жесты RustSnap для окон, занимающих весь монитор.")
            }
            "ОТКЛЮЧАТЬСЯ НА MAXIMIZED" => {
                Some("Игнорирует жесты перемещения и изменения размера для развёрнутых окон.")
            }
            "ПОЛОВИНА SNAPAERO X" => {
                Some("Задаёт горизонтальную границу половины экрана при пустом макете SNAPAERO.")
            }
            "ПОЛОВИНА SNAPAERO Y" => {
                Some("Задаёт вертикальную границу половины экрана при пустом макете SNAPAERO.")
            }
            "ИНДИКАТОР TOPMOST-ОКОН" => {
                Some("Показывает число видимых окон, закреплённых поверх остальных.")
            }
            "WATCHDOG ХУКОВ" => {
                Some("Автоматически пытается повторно запустить хуки, если они остановились.")
            }
            "WIN EVENT ДЛЯ ACCESSIBILITY" => Some(
                "Сообщает средствам доступности о начале и завершении перемещения или изменения размера окна.",
            ),
            "РАЗРЕШИТЬ НЕСКОЛЬКО ЭКЗЕМПЛЯРОВ" => Some(
                "Позволяет запускать ещё один экземпляр RustSnap после перезапуска приложения.",
            ),
            "ПАУЗА ПО SCROLL LOCK" => Some(
                "При включённом Scroll Lock глобальные жесты и горячие клавиши RustSnap приостанавливаются.",
            ),
            "НЕ ОТКРЫВАТЬ МЕНЮ ALT В ПРИЛОЖЕНИЯХ" => Some(
                "Блокирует одиночное нажатие Alt, которое открывает меню приложений; сочетания Alt продолжают работать.",
            ),
            "ГОРЯЧИЕ КЛАВИШИ" => Some(
                "Запиши сочетание клавиш, выбери действие и укажи, применять его к окну под курсором или к активному окну.",
            ),
            "SNAPAERO · КЛАВИШИ РАСШИРЕНИЯ" => Some(
                "Эти четыре клавиши двигают выбранный разделитель к следующему ограничителю во время Alt-перетаскивания.",
            ),
            "РЕЖИМ SNAPZONE" => {
                Some("Включает размещение окна в одну из настраиваемых зон выбранного монитора.")
            }
            "ОТСТУП МЕЖДУ ЗОНАМИ" => {
                Some("Задаёт пустое расстояние между соседними зонами. Ноль убирает зазор.")
            }
            "КЛАВИША ДЛЯ ПРИЛИПАНИЯ К ЗОНЕ" => Some(
                "Удерживай эту клавишу во время перетаскивания окна и отпусти его над нужной зоной.",
            ),
            "ВЛЕВО" => Some(
                "При Alt-перетаскивании сдвигает выбранную линию влево до следующего ограничителя.",
            ),
            "ВПРАВО" => Some(
                "При Alt-перетаскивании сдвигает выбранную линию вправо до следующего ограничителя.",
            ),
            "ВВЕРХ" => Some(
                "При Alt-перетаскивании сдвигает выбранную линию вверх до следующего ограничителя.",
            ),
            "ВНИЗ" => Some(
                "При Alt-перетаскивании сдвигает выбранную линию вниз до следующего ограничителя.",
            ),
            "ПУСТОЙ МОНИТОР ПОДСКАЗКА" => {
                Some("Задаёт результат, если SNAPAERO сработал на мониторе без разделителей.")
            }
            "ПОДСКАЗКА SNAPAERO" => Some(
                "SNAPAERO изменяет размер окна у края монитора. Разделители выбирают границы будущего прямоугольника.",
            ),
            "ПОДСКАЗКА ПРИЛИПАНИЯ" => Some(
                "Раздел включает притягивание окон; отдельные параметры задают цель, дистанцию срабатывания и конечный зазор.",
            ),
            "ПОДСКАЗКА РЕСАЙЗА ИЗ ЦЕНТРА" => Some(
                "Настройки определяют действие при нажатии внутри центральной области окна и размер этой области.",
            ),
            "ПОДСКАЗКА ПОВЕДЕНИЯ МЫШИ" => Some(
                "Настройки управляют действиями мыши, колесом, длинным нажатием и защитой завершения процесса.",
            ),
            "ПОДСКАЗКА КЛАВИШ АКТИВАЦИИ" => Some(
                "Здесь выбираются клавиши, которые разрешают глобальные жесты мыши, и действия клавиатуры без клика.",
            ),
            "ПОДСКАЗКА КЛАВИАТУРЫ" => Some(
                "Настройки определяют, когда клавиатурные жесты работают, как назначать горячие клавиши и как управлять границами SNAPAERO.",
            ),
            "ПОДСКАЗКА МОНИТОРОВ" => Some(
                "Выбери монитор, чтобы редактировать его собственные зоны или разделители SNAPAERO.",
            ),
            "ПОДСКАЗКА SNAPZONE" => Some(
                "Выбери шаблон зон и перетаскивай разделители, чтобы настроить размеры областей для выбранного монитора.",
            ),
            "ПОДСКАЗКА КОНТЕКСТОВ" => Some(
                "Основной контекст работает с Alt; альтернативный — с Alt и выбранным модификатором. Для заголовка окна можно разрешить работу с Alt и без него.",
            ),
            "ПОДСКАЗКА НАЗНАЧЕНИЙ" => Some(
                "Каждый ряд связывает вход мыши с действием. Контекст сверху задаёт, когда эти назначения активны.",
            ),
            "ПОДСКАЗКА РАЗДЕЛА ПОВЕДЕНИЕ" => Some(
                "Здесь задаются общие правила активации окон, поддержки MDI и обработки размера.",
            ),
            "ПОДСКАЗКА РАЗДЕЛ SNAPAERO" => Some(
                "Здесь включаются функции SNAPAERO и задаётся дистанция срабатывания у края монитора.",
            ),
            "ПОДСКАЗКА РАЗДЕЛ ПРИЛИПАНИЯ" => Some(
                "Здесь включается магнитное притягивание и задаются его цели, расстояния и отступы.",
            ),
            "ПОДСКАЗКА РЕЖИМА ЦЕНТРА" => Some(
                "Режим определяет, какие стороны окна меняются или перемещаются при клике внутри центральной области.",
            ),
            "ПОДСКАЗКА SNAPZONE МОНИТОРЫ" => Some(
                "Выбор монитора переключает редактируемый профиль зон именно для этого экрана.",
            ),
            "ПОДСКАЗКА SNAPZONE МАКЕТ" => Some(
                "Кнопки задают число строк и столбцов; перетаскивание разделителей меняет пропорции зон.",
            ),
            "ПОДСКАЗКА SNAPAERO КРАЯ" => Some(
                "Клик внутри поля добавляет главную линию, средняя кнопка — линию другой оси; отметки у краёв можно двигать, правый клик удаляет отметку.",
            ),
            "ПОДСКАЗКА ГОРЯЧИХ КЛАВИШ" => Some(
                "Нажми «Записать сочетание», затем нужную комбинацию. Выбранное действие будет выполняться для окна под указателем или активного окна.",
            ),
            "ПОДСКАЗКА ДОЛГОГО НАЖАТИЯ" => Some(
                "Долгое нажатие срабатывает после задержки, если курсор остаётся внутри deadzone.",
            ),
            "ПОДСКАЗКА ПРОЗРАЧНОСТИ" => Some(
                "Колесо меняет прозрачность окна под указателем; шаг задаёт величину каждого изменения.",
            ),
            "ПОДСКАЗКА ГРОМКОСТИ" => Some(
                "Колесо меняет системную громкость; шаг задаёт число нажатий громкости за одно действие.",
            ),
            "ПОДСКАЗКА ЗАЩИТЫ KILL" => Some(
                "Kill завершает процесс окна. Выбранная защита определяет, нужно ли повторить команду или удерживать Shift.",
            ),
            "ПОДСКАЗКА АКТИВАЦИИ КЛИКОМ" => Some(
                "Включённые кнопки запускают назначенное действие без Alt и могут перехватить эти нажатия у других приложений.",
            ),
            "ПОДСКАЗКА ДЕЙСТВИЯ БЕЗ КЛИКА" => {
                Some("Команда запускается от нажатия клавиши активации, не требуя клика мышью.")
            }
            "ПОДСКАЗКА ДВОЙНОГО КЛИКА" => {
                Some("Двойной клик переключает окно между развёрнутым и обычным размером.")
            }
            "ПОДСКАЗКА ПЕРЕМЕЩЕНИЯ ОКНА" => Some(
                "Перетаскивание заголовка перемещает окно, а положение рассчитывается от начальной точки.",
            ),
            "ПОДСКАЗКА ИЗМЕНЕНИЯ РАЗМЕРА" => Some(
                "Перетаскивание с назначенной кнопкой Resize меняет грани окна относительно закреплённых сторон.",
            ),
            "ПОДСКАЗКА КОМАНДЫ ОКНА" => Some(
                "Команда применяется к окну под указателем или к активному окну — согласно настройке области.",
            ),
            "ПОДСКАЗКА РАЗМЕРА ПО ОСИ" => {
                Some("Максимизирует окно по выбранной оси, сохраняя размер по другой оси.")
            }
            _ => None,
        }
    };
    let Some(tip) = tip else { return };
    help_icon(ui, i18n::tr(tip));
}

fn help_icon(ui: &mut egui::Ui, tip: &str) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(HELP_ICON_SIZE), Sense::hover());
    ui.painter()
        .circle_stroke(rect.center(), 7.0, Stroke::new(1.0, palette().amber));
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "i",
        FontId::new(11.0, FontFamily::Proportional),
        palette().amber,
    );
    response.on_hover_text(i18n::tr(tip));
}

fn control_row(ui: &mut egui::Ui, height: f32, add_contents: impl FnOnce(&mut egui::Ui)) {
    // Keep the same left and right inner axes in every settings card.
    let width = ui.available_width().max(0.0);
    ui.allocate_ui_with_layout(
        Vec2::new(width, height),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_width(width);
            add_contents(ui);
        },
    );
}

fn setting_label_group(ui: &mut egui::Ui, label: &str, height: f32, max_width: f32) {
    let gap = ui.spacing().item_spacing.x;
    let translated = i18n::tr(label);
    let max_text_width = (max_width - HELP_ICON_SIZE - gap).max(0.0);
    let measured_width = ui
        .painter()
        .layout_no_wrap(
            translated.to_owned(),
            FontId::new(16.0, FontFamily::Monospace),
            palette().text,
        )
        .size()
        .x;
    let text_width = measured_width.min(max_text_width);
    if text_width > 0.0 {
        ui.add_sized(
            [text_width.ceil() + 1.0, height],
            egui::Label::new(RichText::new(translated).color(palette().text)).truncate(),
        );
    }
    if max_width >= HELP_ICON_SIZE {
        setting_help_icon(ui, label);
    }
}

fn setting_row(
    ui: &mut egui::Ui,
    label: &str,
    height: f32,
    control_width: f32,
    add_control: impl FnOnce(&mut egui::Ui),
) {
    control_row(ui, height, |ui| {
        let row_width = ui.available_width().max(0.0);
        let gap = ui.spacing().item_spacing.x.min(row_width);
        let control_width = control_width.min((row_width - gap).max(0.0));
        let left_width = (row_width - control_width - gap).max(0.0);
        ui.allocate_ui_with_layout(
            Vec2::new(left_width, height),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(left_width);
                setting_label_group(ui, label, height, left_width);
            },
        );
        ui.allocate_ui_with_layout(
            Vec2::new(control_width, height),
            Layout::left_to_right(Align::Center),
            add_control,
        );
    });
}

fn general_toggle(ui: &mut egui::Ui, label: &str, value: &mut bool) {
    toggle(ui, label, value);
}

fn general_combo(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    options: &[(&str, &str, &str)],
) {
    let selected = match value.as_str() {
        "Все направления" => "AllDirections".to_owned(),
        "За нижний правый угол" | "Правый нижний угол" => {
            "BottomRight".to_owned()
        }
        "Перемещение" | "Перемещать" => "Move".to_owned(),
        "Ближайшая сторона" | "Ближайшая сторона (диагонали)" => {
            "ClosestSide".to_owned()
        }
        "Края и окна" | "К краям и внешним границам окон" | "КРАЯ И ПРИЛОЖЕНИЯ" => {
            "Outside".to_owned()
        }
        "Только края" | "К краям экрана" | "КРАЯ" => "Screen".to_owned(),
        "Только окна" | "К окнам изнутри" | "КРАЯ ПРИЛОЖЕНИЙ" | "ПРИЛОЖЕНИЯ" => {
            "Applications".to_owned()
        }
        "Inside" | "ПРИЛОЖЕНИЯ ВНУТРИ" | "ЭКРАН + ВНУТРЕННИЕ КРАЯ" => {
            "Inside".to_owned()
        }
        "Выключено" | "ОТКЛЮЧИТЬ" => "Off".to_owned(),
        other => other.to_owned(),
    };
    setting_row(ui, label, 38.0, 230.0, |ui| {
        let mut selection_changed = false;
        let response = egui::ComboBox::from_id_salt(label)
            .selected_text(
                options
                    .iter()
                    .find(|(key, _, _)| *key == selected.as_str())
                    .map(|(_, ru, _)| i18n::tr(ru))
                    .unwrap_or(selected.as_str()),
            )
            .width(ui.available_width())
            .truncate()
            .show_ui(ui, |ui| {
                for (key, ru, _en) in options {
                    let text = i18n::tr(ru);
                    if ui.selectable_label(selected == *key, text).clicked() {
                        *value = (*key).to_owned();
                        selection_changed = true;
                    }
                }
            });
        if selection_changed || response.response.clicked() {
            ui_sound::play(ui_sound::Effect::SubtleClick);
        }
    });
}

fn apply_general_runtime(s: &Settings) {
    platform::set_general_options(platform::GeneralOptions {
        auto_focus: s.auto_focus,
        aero_snap: s.aero_snap,
        mdi_support: s.mdi_support,
        resize_all: s.resize_all,
        smart_aero: s.smart_aero,
        smarter_aero: s.smarter_aero,
        zone_enabled: s.zone_enabled,
        zone_activation_key: s.zone_activation_key,
        snap_enabled: s.snap_enabled,
        snap_with_shift: s.snap_with_shift,
        avoid_alt_click: s.avoid_alt_click,
        center_zone_percent: s.center_zone_percent,
        center_zone_percent_y: s.center_zone_percent_y,
        screen_snap_threshold: s.screen_snap_threshold,
        window_snap_threshold: s.window_snap_threshold,
        screen_snap_gap: s.screen_snap_gap,
        window_snap_gap: s.window_snap_gap,
        aero_threshold: s.aero_threshold,
        aero_gap: s.aero_gap,
        aero_horizontal: s.aero_horizontal,
        aero_vertical: s.aero_vertical,
        resize_timer: s.resize_timer,
        enable_fullscreen: s.enable_fullscreen,
        disable_maximized: s.disable_maximized,
        aero_top_maximize: s.aero_top_maximize,
        aero_shift_double: s.aero_shift_double,
        maximize_when_fitting: s.maximize_when_fitting,
        restore_title_click: s.restore_title_click,
        watchdog_hooks: s.watchdog_hooks,
        notify_win_event: s.notify_win_event,
        aero_keys: s.aero_keys,
        aero_monitors: s.aero_monitors.clone(),
        aero_empty_behavior: s.aero_empty_behavior.clone(),
        zone_gap: s.zone_gap,
        zone_monitors: s.zone_monitors.clone(),
        center_mode: s.center_mode.clone(),
        snap_mode: s.snap_mode.clone(),
    });
}

fn apply_mouse_runtime(s: &Settings) {
    let mut bindings = [[0u8; 7]; 5];
    for (context_index, context) in s.mouse_contexts.iter().take(5).enumerate() {
        for (input_index, input) in MOUSE_INPUTS.iter().enumerate() {
            let action = context.action(input);
            bindings[context_index][input_index] = mouse_action_code(action);
        }
    }
    let title = s.mouse_contexts.get(2);
    platform::set_mouse_options(platform::MouseRuntimeOptions {
        bindings,
        title_without_hotkey: title.is_some_and(|context| context.title_without_hotkey),
        title_with_hotkey: title.is_some_and(|context| context.title_with_hotkey),
        alternate_modifier: match s.alternate_modifier.as_str() {
            "LAlt" => 0xA4,
            "RAlt" => 0xA5,
            "Ctrl" => 0x11,
            "LCtrl" => 0xA2,
            "RCtrl" => 0xA3,
            "Win" => 0x5B,
            "RWin" => 0x5C,
            "Shift" => 0x10,
            "LShift" => 0xA0,
            "RShift" => 0xA1,
            "None" => 0,
            _ => 0x10,
        },
        hotclicks: [s.hotclick_middle, s.hotclick_x1, s.hotclick_x2],
        long_move_action: mouse_action_code(&s.long_move_action),
        long_resize_action: mouse_action_code(&s.long_resize_action),
        long_delay_ms: s.click_delay,
        drag_deadzone: s.drag_deadzone,
        double_click: s.double_click,
        drag_opacity: s.drag_opacity,
        ghost_resize: s.ghost_resize,
        opacity_scope_window: s.opacity_scope == "Window",
        volume_scope_system: s.volume_scope == "System",
        opacity_step: s.opacity_step,
        volume_step: s.volume_step,
        inversion_modifier: match s.inversion.as_str() {
            "Win" => 0x5B,
            "Ctrl" => 0x11,
            "Shift" => 0x10,
            _ => 0,
        },
        kill_safety: match s.kill_safety.as_str() {
            "Shift" => 1,
            "DoubleClick" => 2,
            "Hold" | "Confirm" => 3,
            _ => 2,
        },
        long_left_click_move: s.long_left_click_move,
    });
}

fn apply_keyboard_runtime(s: &Settings) {
    let hotkeys = s
        .hotkeys
        .iter()
        .filter_map(|hotkey| {
            let (key, modifiers) = parse_hotkey_chord(&hotkey.chord)?;
            let action = keyboard_action_code(&hotkey.action);
            (action != 0).then_some(platform::KeyboardHotkey {
                key,
                modifiers,
                action,
                apply_to_pointed_window: hotkey.apply_to_pointed_window,
            })
        })
        .collect();
    platform::set_keyboard_options(platform::KeyboardRuntimeOptions {
        hotkeys,
        action_without_click: mouse_action_code(&s.action_without_click),
        pause_scroll_lock: s.pause_scroll_lock,
        block_alt_menu: s.block_alt_menu,
    });
}

fn keyboard_action_code(action: &str) -> u8 {
    match action {
        // These are held mouse gestures and cannot be launched as a one-shot
        // keyboard command. Keep them out of the runtime instead of silently
        // reporting success when no drag has started.
        "Move" | "Resize" => 0,
        "Step_L_32" => 40,
        "Step_R_32" => 41,
        "Transparency_S_128" => 42,
        "FocusL" => 15,
        _ => mouse_action_code(action),
    }
}

fn keyboard_action_status(action: &str) -> &'static str {
    match action {
        "Move" | "Resize" => "НЕ ДЛЯ ЭТОГО ВВОДА",
        _ if keyboard_action_code(action) == 0 => "НЕ РЕАЛИЗОВАНО",
        _ => "ГОТОВО",
    }
}

fn parse_hotkey_chord(chord: &str) -> Option<(u16, u8)> {
    let mut modifiers = 0u8;
    let mut key = None;
    for token in chord
        .split('+')
        .map(str::trim)
        .filter(|token| !token.is_empty())
    {
        let normalized = token.to_ascii_uppercase().replace([' ', '_'], "");
        let bits = match normalized.as_str() {
            "ALT" => Some(0b0000_0011),
            "LALT" | "LEFTALT" | "L-ALT" => Some(1 << 0),
            "RALT" | "RIGHTALT" | "R-ALT" => Some(1 << 1),
            "WIN" | "WINDOWS" | "WINKEY" => Some(0b0000_1100),
            "LWIN" | "LEFTWIN" | "L-WIN" => Some(1 << 2),
            "RWIN" | "RIGHTWIN" | "R-WIN" => Some(1 << 3),
            "CTRL" | "CONTROL" => Some(0b0011_0000),
            "LCTRL" | "LEFTCTRL" | "L-CONTROL" => Some(1 << 4),
            "RCTRL" | "RIGHTCTRL" | "R-CONTROL" => Some(1 << 5),
            "SHIFT" => Some(0b1100_0000),
            "LSHIFT" | "LEFTSHIFT" | "L-SHIFT" => Some(1 << 6),
            "RSHIFT" | "RIGHTSHIFT" | "R-SHIFT" => Some(1 << 7),
            _ => None,
        };
        if let Some(bits) = bits {
            modifiers |= bits;
        } else if key.is_none() {
            key = hotkey_key_to_vk(&normalized);
            key?;
        } else {
            return None;
        }
    }
    if modifiers == 0 {
        return None;
    }
    Some((key?, modifiers))
}

fn hotkey_key_to_vk(token: &str) -> Option<u16> {
    match token {
        "←" | "LEFT" | "ARROWLEFT" => Some(0x25),
        "↑" | "UP" | "ARROWUP" => Some(0x26),
        "→" | "RIGHT" | "ARROWRIGHT" => Some(0x27),
        "↓" | "DOWN" | "ARROWDOWN" => Some(0x28),
        "SPACE" => Some(0x20),
        "ENTER" | "RETURN" => Some(0x0D),
        "TAB" => Some(0x09),
        "BACKSPACE" => Some(0x08),
        "ESC" | "ESCAPE" => Some(0x1B),
        "INSERT" => Some(0x2D),
        "DELETE" | "DEL" => Some(0x2E),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PAGEUP" | "PGUP" => Some(0x21),
        "PAGEDOWN" | "PGDN" => Some(0x22),
        "MINUS" => Some(0xBD),
        "EQUALS" => Some(0xBB),
        "COMMA" => Some(0xBC),
        "PERIOD" => Some(0xBE),
        "SLASH" => Some(0xBF),
        "SEMICOLON" => Some(0xBA),
        "QUOTE" => Some(0xDE),
        "LEFTBRACKET" => Some(0xDB),
        "RIGHTBRACKET" => Some(0xDD),
        "BACKSLASH" => Some(0xDC),
        "BACKTICK" => Some(0xC0),
        _ if token.starts_with("VK") => {
            u16::from_str_radix(token.trim_start_matches("VK"), 16).ok()
        }
        _ if token.len() == 1 => {
            let byte = token.as_bytes()[0];
            if byte.is_ascii_alphabetic() {
                Some(byte.to_ascii_uppercase() as u16)
            } else if byte.is_ascii_digit() {
                Some(byte as u16)
            } else {
                Some(match byte {
                    b'-' => 0xBD,
                    b'=' => 0xBB,
                    b',' => 0xBC,
                    b'.' => 0xBE,
                    b'/' => 0xBF,
                    b';' => 0xBA,
                    b'\'' => 0xDE,
                    b'[' => 0xDB,
                    b']' => 0xDD,
                    b'\\' => 0xDC,
                    b'`' => 0xC0,
                    _ => return None,
                })
            }
        }
        _ if token.starts_with('F') => token[1..]
            .parse::<u16>()
            .ok()
            .filter(|number| (1..=24).contains(number))
            .map(|number| 0x6F + number),
        _ => None,
    }
}

fn mouse_action_code(action: &str) -> u8 {
    match action {
        "Move" => 1,
        "Resize" => 2,
        "Restore" => 3,
        "Close" => 4,
        "Kill" => 5,
        "Minimize" => 6,
        "Maximize" => 7,
        "Lower" => 8,
        "Roll" => 9,
        "AlwaysOnTop" => 10,
        "Borderless" => 11,
        "Center" => 12,
        "Center2" => 13,
        "MaximizeHV" => 14,
        "Focus" => 15,
        "NStacked" => 16,
        "PStacked" => 17,
        "StackList" => 18,
        "AltTabList" => 19,
        "AltTabFullList" => 20,
        "SideSnap" => 21,
        "ExtendSnap" => 22,
        "NLayout" => 23,
        "PLayout" => 24,
        "MinAllOther" => 25,
        "Menu" => 26,
        "Volume" => 27,
        "Transparency" => 28,
        "Zoom" => 29,
        "HScroll" => 30,
        "Mute" => 31,
        "MoveMonitor" => 32,
        _ => 0,
    }
}

fn mouse_action_supported(action: &str) -> bool {
    matches!(
        action,
        "Move"
            | "Resize"
            | "Restore"
            | "Close"
            | "Kill"
            | "Minimize"
            | "Maximize"
            | "Lower"
            | "AlwaysOnTop"
            | "Borderless"
            | "Center"
            | "Center2"
            | "MaximizeHV"
            | "Focus"
            | "Roll"
            | "NStacked"
            | "PStacked"
            | "StackList"
            | "AltTabList"
            | "AltTabFullList"
            | "SideSnap"
            | "ExtendSnap"
            | "NLayout"
            | "PLayout"
            | "MinAllOther"
            | "Menu"
            | "MoveMonitor"
            | "Volume"
            | "Transparency"
            | "Zoom"
            | "HScroll"
            | "Mute"
            | "Nothing"
    )
}

fn mouse_binding_supported(
    action: &str,
    context_index: usize,
    input_index: usize,
    settings: &Settings,
) -> bool {
    mouse_binding_status(action, context_index, input_index, settings) == "ГОТОВО"
}

fn long_action_supported(action: &str) -> bool {
    matches!(
        action,
        "Restore"
            | "Close"
            | "Minimize"
            | "Maximize"
            | "Lower"
            | "Roll"
            | "AlwaysOnTop"
            | "Borderless"
            | "Center"
            | "Center2"
            | "MaximizeHV"
            | "Focus"
            | "SideSnap"
            | "ExtendSnap"
            | "MoveMonitor"
            | "Mute"
            | "Nothing"
    )
}

fn mouse_binding_status(
    action: &str,
    context_index: usize,
    input_index: usize,
    settings: &Settings,
) -> &'static str {
    if !mouse_action_supported(action) {
        "НЕ РЕАЛИЗОВАНО"
    } else if matches!(action, "Volume" | "Transparency" | "HScroll" | "Zoom") && input_index < 5 {
        "ТОЛЬКО КОЛЕСО"
    } else if action == "HScroll" && input_index != 6 {
        "ТОЛЬКО ГОРИЗОНТАЛЬНОЕ КОЛЕСО"
    } else if action == "Kill" && settings.kill_safety == "DoubleClick" && input_index >= 5 {
        "ДВОЙНОЙ ВЫЗОВ НУЖЕН"
    } else if (action == "Volume" && settings.volume_scope != "System")
        || (action == "Transparency" && settings.opacity_scope != "Window")
    {
        "ОБЛАСТЬ НЕ ПОДДЕРЖИВАЕТСЯ"
    } else if context_index >= 3 && matches!(action, "Move" | "Resize") {
        "НЕ ДЛЯ ЭТОГО КОНТЕКСТА"
    } else {
        "ГОТОВО"
    }
}

fn picker_action_status(
    action: &str,
    context_index: usize,
    binding_index: usize,
    settings: &Settings,
) -> &'static str {
    if binding_index >= 7 {
        if !mouse_action_supported(action) {
            "НЕ РЕАЛИЗОВАНО"
        } else if long_action_supported(action) {
            "ГОТОВО"
        } else {
            "НЕ ДЛЯ ДОЛГОГО НАЖАТИЯ"
        }
    } else {
        mouse_binding_status(action, context_index, binding_index, settings)
    }
}

fn action_status_help(status: &str) -> &'static str {
    match status {
        "НЕ РЕАЛИЗОВАНО" => "НЕ РЕАЛИЗОВАНО",
        "ТОЛЬКО КОЛЕСО" => "ТОЛЬКО КОЛЕСО",
        "ТОЛЬКО ГОРИЗОНТАЛЬНОЕ КОЛЕСО" => "ТОЛЬКО ГОРИЗОНТАЛЬНОЕ КОЛЕСО",
        "ДВОЙНОЙ ВЫЗОВ НУЖЕН" => "ДВОЙНОЙ ВЫЗОВ НУЖЕН",
        "ОБЛАСТЬ НЕ ПОДДЕРЖИВАЕТСЯ" => "ОБЛАСТЬ НЕ ПОДДЕРЖИВАЕТСЯ",
        "НЕ ДЛЯ ЭТОГО КОНТЕКСТА" => "НЕ ДЛЯ ЭТОГО КОНТЕКСТА",
        "НЕ ДЛЯ ДОЛГОГО НАЖАТИЯ" => "НЕ ДЛЯ ДОЛГОГО НАЖАТИЯ",
        _ => "ГОТОВО",
    }
}

fn picker_status_is_assignable(status: &str) -> bool {
    matches!(status, "ГОТОВО" | "ДВОЙНОЙ ВЫЗОВ НУЖЕН")
}

#[cfg(test)]
mod mouse_action_tests {
    use super::{
        keyboard_action_code, keyboard_action_status, mouse_action_code, mouse_action_supported,
        mouse_binding_status, parse_hotkey_chord, picker_action_status,
    };
    use crate::config::Settings;

    #[test]
    fn action_names_map_to_stable_runtime_commands() {
        assert_eq!(mouse_action_code("Move"), 1);
        assert_eq!(mouse_action_code("Resize"), 2);
        assert_eq!(mouse_action_code("Close"), 4);
        assert_eq!(mouse_action_code("Volume"), 27);
        assert_eq!(mouse_action_code("Mute"), 31);
        assert_eq!(mouse_action_code("Unrecognized"), 0);
    }

    #[test]
    fn implemented_actions_have_capability_badges() {
        assert!(mouse_action_supported("Close"));
        assert!(mouse_action_supported("Transparency"));
        assert!(mouse_action_supported("SideSnap"));
        assert!(mouse_action_supported("MoveMonitor"));
        assert!(mouse_action_supported("Kill"));
        assert!(mouse_action_supported("Menu"));
        let settings = Settings::default();
        assert!(!super::mouse_binding_supported("Volume", 0, 0, &settings));
        assert!(!super::mouse_binding_supported("Move", 3, 0, &settings));
        assert!(super::mouse_binding_supported("Volume", 0, 5, &settings));
    }

    #[test]
    fn picker_status_explains_input_requirements() {
        let settings = Settings::default();
        assert_eq!(
            mouse_binding_status("Volume", 0, 0, &settings),
            "ТОЛЬКО КОЛЕСО"
        );
        assert_eq!(mouse_binding_status("Volume", 0, 5, &settings), "ГОТОВО");
        assert_eq!(
            picker_action_status("Move", 0, 7, &settings),
            "НЕ ДЛЯ ДОЛГОГО НАЖАТИЯ"
        );
        assert_eq!(picker_action_status("Kill", 0, 0, &settings), "ГОТОВО");
        assert_eq!(
            picker_action_status("Kill", 0, 5, &settings),
            "ДВОЙНОЙ ВЫЗОВ НУЖЕН"
        );
    }

    #[test]
    fn keyboard_chords_keep_modifier_sides_and_reject_unmodified_keys() {
        assert_eq!(
            parse_hotkey_chord("LEFT ALT + RIGHT CTRL + F2"),
            Some((0x71, (1 << 0) | (1 << 5)))
        );
        assert_eq!(
            parse_hotkey_chord("ALT + SHIFT + Q"),
            Some((0x51, 0b1100_0011))
        );
        assert_eq!(parse_hotkey_chord("Q"), None);
        assert_eq!(parse_hotkey_chord("ALT + UNKNOWN"), None);
        assert_eq!(parse_hotkey_chord("ALT + -"), Some((0xBD, 0b0000_0011)));
        assert_eq!(parse_hotkey_chord("CTRL + VK2C"), Some((0x2C, 0b0011_0000)));
    }

    #[test]
    fn keyboard_gesture_actions_are_reported_as_incompatible() {
        assert_eq!(keyboard_action_code("Move"), 0);
        assert_eq!(keyboard_action_code("Resize"), 0);
        assert_eq!(keyboard_action_status("Move"), "НЕ ДЛЯ ЭТОГО ВВОДА");
        assert_eq!(keyboard_action_status("Close"), "ГОТОВО");
    }
}

#[allow(deprecated)]
fn mouse_page(
    ui: &mut egui::Ui,
    s: &mut Settings,
    current_context: &mut usize,
    search: &mut String,
    selected_group: &mut usize,
    picker_target: &mut Option<(usize, usize)>,
    pending_kill: &mut Option<(usize, usize)>,
) {
    if s.mouse_contexts.len() != 5 {
        s.mouse_contexts = vec![config::MouseContext::defaults(); 5];
    }
    *current_context = (*current_context).min(4);
    panel(ui, "КОНТЕКСТЫ НАЗНАЧЕНИЙ", |ui| {
        ui.horizontal_wrapped(|ui| {
            for (index, name) in MOUSE_CONTEXT_NAMES.iter().enumerate() {
                let label = i18n::tr(name);
                if ui
                    .selectable_label(
                        *current_context == index,
                        RichText::new(label)
                            .strong()
                            .color(if *current_context == index {
                                palette().amber
                            } else {
                                palette().text
                            }),
                    )
                    .clicked()
                {
                    ui_sound::play(ui_sound::Effect::SubtleClick);
                    *current_context = index;
                }
            }
        });
    });
    ui.columns(2, |columns| {
        panel(&mut columns[0], "НАЗНАЧЕНИЯ ВВОДА", |ui| {
            if *current_context == 2 {
                toggle(
                    ui,
                    "БЕЗ КЛАВИШИ АКТИВАЦИИ",
                    &mut s.mouse_contexts[2].title_without_hotkey,
                );
                toggle(
                    ui,
                    "С КЛАВИШЕЙ АКТИВАЦИИ",
                    &mut s.mouse_contexts[2].title_with_hotkey,
                );
            }
            for (index, input) in MOUSE_INPUTS.iter().enumerate() {
                let binding = &s.mouse_contexts[*current_context].bindings[index];
                let action = binding.1.clone();
                ui.horizontal(|ui| {
                    ui.add_sized([120.0, 27.0], egui::Label::new(RichText::new(i18n::tr(input)).strong().color(palette().amber)));
                    let label = action_label(&action);
                    if ui.add_sized([230.0, 27.0], egui::Button::new(label)).clicked() {
                        ui_sound::play(ui_sound::Effect::SubtleClick);
                        *picker_target = Some((*current_context, index));
                    }
                    help_icon(ui, action_description(&action));
                    let status = mouse_binding_status(&action, *current_context, index, s);
                    let ready = mouse_binding_supported(&action, *current_context, index, s);
                    let badge = ui.label(RichText::new(i18n::tr(status)).size(10.0).color(if ready { palette().green } else { palette().amber }));
                    badge.on_hover_text(i18n::tr(action_status_help(status)));
                });
            }
            ui.add_space(5.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_sized(
                        [96.0, 30.0],
                        ButtonStyle::new("СБРОС", false),
                    )
                    .clicked()
                {
                    let defaults = Settings::default();
                    s.mouse_contexts = defaults.mouse_contexts;
                    s.actions = defaults.actions;
                    s.double_click = defaults.double_click;
                    s.click_delay = defaults.click_delay;
                    s.hotclick_middle = defaults.hotclick_middle;
                    s.hotclick_x1 = defaults.hotclick_x1;
                    s.hotclick_x2 = defaults.hotclick_x2;
                    s.long_left_click_move = defaults.long_left_click_move;
                    s.long_move_action = defaults.long_move_action;
                    s.long_resize_action = defaults.long_resize_action;
                    s.drag_deadzone = defaults.drag_deadzone;
                    s.opacity_step = defaults.opacity_step;
                    s.volume_step = defaults.volume_step;
                    s.opacity_scope = defaults.opacity_scope;
                    s.volume_scope = defaults.volume_scope;
                    s.kill_safety = defaults.kill_safety;
                }
            });
        });
        panel(&mut columns[1], "ПОВЕДЕНИЕ И БЕЗОПАСНОСТЬ", |ui| {
            toggle(
                ui,
                "ДВОЙНОЙ КЛИК: ПЕРЕКЛЮЧАТЬ MAXIMIZE / RESTORE",
                &mut s.double_click,
            );
            slider(ui, "ШАГ ПРОЗРАЧНОСТИ", &mut s.opacity_step, 1..=25, "");
            slider(ui, "ШАГ ГРОМКОСТИ", &mut s.volume_step, 1..=25, "");
            if s.kill_safety == "Hold" {
                s.kill_safety = "Confirm".into();
            }
            general_combo(ui, "ЗАЩИТА KILL", &mut s.kill_safety, &[("DoubleClick", "ДВОЙНОЙ КЛИК", "DoubleClick"), ("Shift", "SHIFT", "Shift"), ("Confirm", "ПОДТВЕРЖДЕНИЕ", "Confirm")]);
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new(i18n::tr("АКТИВАЦИЯ КЛИКОМ")).strong().color(palette().amber));
                setting_help_icon(ui, "АКТИВИРОВАТЬ КЛИКОМ · ЗАХВАТ ВВОДА МОЖЕТ МЕШАТЬ СРЕДНЕМУ КЛИКУ В БРАУЗЕРЕ И КНОПКАМ БОКОВОЙ МЫШИ.");
            });
            toggle(ui, "СКМ", &mut s.hotclick_middle);
            toggle(ui, "MB4", &mut s.hotclick_x1);
            toggle(ui, "MB5", &mut s.hotclick_x2);
            toggle(
                ui,
                "ПЕРЕМЕЩАТЬ ОКНО ДОЛГИМ ЛКМ",
                &mut s.long_left_click_move,
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(i18n::tr("ДОЛГОЕ НАЖАТИЕ БЕЗ СДВИГА")).strong().color(palette().amber));
                setting_help_icon(ui, "ДОЛГОЕ НАЖАТИЕ БЕЗ СДВИГА");
            });
            mouse_action_control(ui, "LONG DRAG-FREE MOVE", &s.long_move_action, 0, 7, picker_target, s);
            mouse_action_control(ui, "LONG DRAG-FREE RESIZE", &s.long_resize_action, 0, 8, picker_target, s);
            slider(ui, "ЗАДЕРЖКА", &mut s.click_delay, 100..=1000, " ms");
            slider(ui, "DEADZONE", &mut s.drag_deadzone, 0..=40, " px");
        });
    });

    if let Some((context, binding)) = *picker_target {
        let screen = ui.ctx().input(|input| input.content_rect());
        let mut selected: Option<String> = None;
        let mut close_picker = false;
        let width = (screen.width() - 32.0).clamp(300.0, 980.0);
        let height = (screen.height() - 48.0).clamp(460.0, 560.0);
        egui::Window::new("mouse-action-picker-modal-v2")
            .id(egui::Id::new("mouse-action-picker-modal-v2"))
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .fixed_size(Vec2::new(width, height))
            .show(ui.ctx(), |ui| {
                let outer_margin = Margin::same(10);
                Frame::new()
                    .fill(palette().panel)
                    .stroke(Stroke::new(1.0, palette().edge))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(outer_margin)
                    .show(ui, |ui| {
                        Frame::new()
                            .fill(palette().panel_dark)
                            .stroke(Stroke::new(1.0, palette().edge))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let side = 30.0;
                                    let title_width = (ui.available_width()
                                        - side * 2.0
                                        - ui.spacing().item_spacing.x)
                                        .max(0.0);
                                    ui.add_space(side);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(title_width, 28.0),
                                        Layout::centered_and_justified(
                                            egui::Direction::LeftToRight,
                                        ),
                                        |ui| {
                                            ui.label(
                                                RichText::new(i18n::tr("ВЫБОР ДЕЙСТВИЙ"))
                                                    .size(18.0)
                                                    .strong()
                                                    .color(palette().amber),
                                            );
                                        },
                                    );
                                    if ui.add_sized([side, 28.0], egui::Button::new("×")).clicked()
                                    {
                                        ui_sound::play(ui_sound::Effect::WaterDrop);
                                        close_picker = true;
                                    }
                                });
                            });
                        ui.add_space(8.0);
                        Frame::new()
                            .fill(palette().panel)
                            .stroke(Stroke::new(1.0, palette().edge))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let label_width = 56.0;
                                    let clear_width = 72.0;
                                    let field_width = (ui.available_width()
                                        - label_width
                                        - clear_width
                                        - ui.spacing().item_spacing.x * 2.0)
                                        .max(120.0);
                                    ui.add_sized(
                                        [label_width, 32.0],
                                        egui::Label::new(
                                            RichText::new(i18n::tr("ПОИСК"))
                                                .strong()
                                                .color(palette().amber),
                                        ),
                                    );
                                    ui.add_sized(
                                        [field_width, 32.0],
                                        egui::TextEdit::singleline(search)
                                            .hint_text(i18n::tr("НАЗВАНИЕ ИЛИ КОМАНДА")),
                                    );
                                    if ui
                                        .add_sized(
                                            [clear_width, 32.0],
                                            egui::Button::new(i18n::tr("ОЧИСТИТЬ")),
                                        )
                                        .clicked()
                                    {
                                        search.clear();
                                    }
                                });
                                ui.add_space(8.0);
                                let category_width = (ui.available_width()
                                    - ui.spacing().item_spacing.x
                                        * (ACTION_GROUPS.len() - 1) as f32)
                                    / ACTION_GROUPS.len() as f32;
                                ui.horizontal(|ui| {
                                    for (index, group) in ACTION_GROUPS.iter().enumerate() {
                                        let is_selected = *selected_group == index;
                                        if ui
                                            .add_sized(
                                                [category_width, 27.0],
                                                egui::Button::new(
                                                    RichText::new(i18n::tr(group)).strong().color(
                                                        if is_selected {
                                                            palette().amber
                                                        } else {
                                                            palette().text
                                                        },
                                                    ),
                                                )
                                                .fill(if is_selected {
                                                    palette().selection
                                                } else {
                                                    palette().panel_dark
                                                })
                                                .stroke(Stroke::new(1.0, palette().edge)),
                                            )
                                            .clicked()
                                        {
                                            ui_sound::play(ui_sound::Effect::SubtleClick);
                                            *selected_group = index;
                                        }
                                    }
                                });
                            });
                        ui.add_space(8.0);
                        let query = search.trim().to_lowercase();
                        let actions = ACTIONS
                            .into_iter()
                            .chain(EXTRA_ACTIONS)
                            .filter(|(command, label)| {
                                let category = action_group(command);
                                let searchable =
                                    format!("{} {}", command, i18n::tr(label)).to_lowercase();
                                (*selected_group == 0 || category == *selected_group)
                                    && (query.is_empty() || searchable.contains(&query))
                            })
                            .collect::<Vec<_>>();
                        let rows_per_column = actions.len().div_ceil(3).max(1);
                        egui::ScrollArea::vertical()
                            .id_salt(("mouse-picker-list", *selected_group, query.clone()))
                            .auto_shrink([false, false])
                            .max_height((height - 170.0).max(260.0))
                            .show(ui, |ui| {
                                ui.columns(3, |columns| {
                                    for (column_index, column) in columns.iter_mut().enumerate() {
                                        Frame::new()
                                            .fill(palette().panel)
                                            .stroke(Stroke::new(1.0, palette().edge))
                                            .corner_radius(CornerRadius::same(6))
                                            .inner_margin(Margin::same(7))
                                            .show(column, |column| {
                                                for (command, label) in actions
                                                    .iter()
                                                    .skip(column_index * rows_per_column)
                                                    .take(rows_per_column)
                                                {
                                                    let status = picker_action_status(
                                                        command, context, binding, s,
                                                    );
                                                    let assignable =
                                                        picker_status_is_assignable(status);
                                                    let row_width = column.available_width();
                                                    let response = column.add_enabled(
                                                        assignable,
                                                        egui::Button::new(
                                                            RichText::new(i18n::tr(label))
                                                                .strong()
                                                                .color(palette().text),
                                                        )
                                                        .fill(palette().panel_dark)
                                                        .stroke(Stroke::new(1.0, palette().edge))
                                                        .min_size(Vec2::new(row_width, 31.0)),
                                                    );
                                                    if response.clicked() {
                                                        ui_sound::play(
                                                            ui_sound::Effect::SubtleClick,
                                                        );
                                                        selected = Some((*command).to_owned());
                                                    }
                                                    response.on_hover_text(i18n::tr(
                                                        action_description(command),
                                                    ));
                                                    let badge = column.label(
                                                        RichText::new(i18n::tr(status))
                                                            .size(10.0)
                                                            .color(if status == "ГОТОВО" {
                                                                palette().green
                                                            } else {
                                                                palette().amber
                                                            }),
                                                    );
                                                    badge.on_hover_text(i18n::tr(
                                                        action_status_help(status),
                                                    ));
                                                    column.add_space(5.0);
                                                }
                                                if actions.is_empty() {
                                                    column.label(
                                                        RichText::new(i18n::tr(
                                                            "НЕТ ПОДХОДЯЩИХ ДЕЙСТВИЙ",
                                                        ))
                                                        .color(palette().muted),
                                                    );
                                                }
                                            });
                                    }
                                });
                            });
                    });
            });
        if let Some(action) = selected {
            if action == "Kill" {
                *pending_kill = Some((context, binding));
            } else if binding < 7 {
                s.mouse_contexts[context].bindings[binding].1 = action.clone();
                if context == 0 {
                    if let Some(row) = s
                        .actions
                        .iter_mut()
                        .find(|row| row.0 == MOUSE_INPUTS[binding])
                    {
                        row.1 = action;
                    }
                }
            } else if binding == 7 {
                s.long_move_action = action;
            } else {
                s.long_resize_action = action;
            }
            *picker_target = None;
        } else if close_picker {
            *picker_target = None;
        }
    }
    if let Some((context, binding)) = *pending_kill {
        let mut open = true;
        let mut confirm = false;
        egui::Window::new(i18n::tr("ЗАЩИТА KILL"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ui.ctx(), |ui| {
                ui.label(i18n::tr(
                    "KILL ЗАВЕРШАЕТ ПРОЦЕСС ПРИЛОЖЕНИЯ. НАЗНАЧИТЬ ЭТО ДЕЙСТВИЕ?",
                ));
                ui.horizontal(|ui| {
                    confirm = ui.button(i18n::tr("НАЗНАЧИТЬ")).clicked();
                    if ui.button(i18n::tr("ОТМЕНА")).clicked() {
                        *pending_kill = None;
                    }
                });
            });
        if confirm {
            if binding < 7 {
                s.mouse_contexts[context].bindings[binding].1 = "Kill".into();
            } else if binding == 7 {
                s.long_move_action = "Kill".into();
            } else {
                s.long_resize_action = "Kill".into();
            }
            *pending_kill = None;
        } else if !open {
            *pending_kill = None;
        }
    }
}

fn mouse_action_control(
    ui: &mut egui::Ui,
    label: &str,
    action: &str,
    context: usize,
    binding: usize,
    target: &mut Option<(usize, usize)>,
    settings: &Settings,
) {
    control_row(ui, 32.0, |ui| {
        let gap = ui.spacing().item_spacing.x;
        let row_width = ui.available_width();
        let action_width = 344.0_f32.min((row_width - 72.0).max(0.0));
        let label_width = (row_width - action_width - gap).max(64.0);
        let button_width = (action_width - HELP_ICON_SIZE - 80.0 - gap * 2.0).max(70.0);
        ui.add_sized(
            [label_width, 30.0],
            egui::Label::new(RichText::new(i18n::tr(label)).color(palette().text)).truncate(),
        );
        ui.allocate_ui_with_layout(
            Vec2::new(action_width, 32.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                if ui
                    .add_sized(
                        [button_width, 30.0],
                        egui::Button::new(action_label(action)),
                    )
                    .clicked()
                {
                    ui_sound::play(ui_sound::Effect::SubtleClick);
                    *target = Some((context, binding));
                }
                help_icon(ui, action_description(action));
                let status = picker_action_status(action, context, binding, settings);
                let badge = ui.add_sized(
                    [80.0, 30.0],
                    egui::Label::new(RichText::new(i18n::tr(status)).color(
                        if status == "ГОТОВО" {
                            palette().green
                        } else {
                            palette().amber
                        },
                    ))
                    .truncate(),
                );
                badge.on_hover_text(i18n::tr(action_status_help(status)));
            },
        );
    });
}

fn action_description(action: &str) -> &'static str {
    match action {
        "Move" => "ПОДСКАЗКА ПЕРЕМЕЩЕНИЯ ОКНА",
        "Resize" => "ПОДСКАЗКА ИЗМЕНЕНИЯ РАЗМЕРА",
        "Close" | "AlwaysOnTop" => "ПОДСКАЗКА КОМАНДЫ ОКНА",
        "Kill" => "ПОДСКАЗКА ЗАЩИТЫ KILL",
        "Volume" => "ПОДСКАЗКА ГРОМКОСТИ",
        "Transparency" => "ПОДСКАЗКА ПРОЗРАЧНОСТИ",
        "MaximizeHV" => "ПОДСКАЗКА РАЗМЕРА ПО ОСИ",
        "SideSnap" | "ExtendSnap" => "ПОДСКАЗКА SNAPAERO",
        "MoveMonitor" => "ПОДСКАЗКА МОНИТОРОВ",
        _ => "ПОДСКАЗКА ПОВЕДЕНИЯ МЫШИ",
    }
}

impl RustSnapApp {
    fn keyboard_page(&mut self, ui: &mut egui::Ui) {
        let hook_capture = platform::take_hotkey_capture();
        let ui_capture = if hook_capture.is_none() && self.hotkey_capture.is_some() {
            ui.input(|input| {
                input.events.iter().find_map(|event| match event {
                    egui::Event::Key {
                        key,
                        physical_key,
                        pressed: true,
                        repeat: false,
                        modifiers,
                    } => {
                        let key = (*physical_key).unwrap_or(*key);
                        let vk = egui_key_to_vk(key)?;
                        let modifier_mask = (if modifiers.alt { 0b0000_0011 } else { 0 })
                            | (if modifiers.ctrl { 0b0011_0000 } else { 0 })
                            | (if modifiers.shift { 0b1100_0000 } else { 0 });
                        if vk == 0x1B
                            || !matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
                        {
                            Some((vk, modifier_mask))
                        } else {
                            None
                        }
                    }
                    _ => None,
                })
            })
        } else {
            None
        };
        if let (Some(index), Some((vk, modifiers))) =
            (self.hotkey_capture, hook_capture.or(ui_capture))
        {
            if vk != 0x1B && index < self.settings.hotkeys.len() {
                let chord = format_hotkey_chord(vk, modifiers);
                let duplicate = self
                    .settings
                    .hotkeys
                    .iter()
                    .enumerate()
                    .any(|(other, candidate)| other != index && candidate.chord == chord);
                if duplicate {
                    self.notice = i18n::tr("ЭТО СОЧЕТАНИЕ УЖЕ НАЗНАЧЕНО").into();
                } else if let Some(hotkey) = self.settings.hotkeys.get_mut(index) {
                    hotkey.chord = chord;
                    self.notice.clear();
                }
            } else if vk == 0x1B {
                platform::cancel_hotkey_capture();
            }
            self.hotkey_capture = None;
        }
        if let Some(action_index) = self.aero_key_capture {
            let events = ui.input(|input| input.events.clone());
            for event in events {
                if let egui::Event::Key {
                    key,
                    physical_key,
                    pressed: true,
                    repeat: false,
                    ..
                } = event
                {
                    let key = physical_key.unwrap_or(key);
                    if key == egui::Key::Escape {
                        self.aero_key_capture = None;
                        break;
                    }
                    if let Some(vk) = egui_key_to_vk(key) {
                        if [0x10, 0x11, 0x12, 0x5B, 0x5C].contains(&vk) {
                            continue;
                        }
                        if self
                            .settings
                            .aero_keys
                            .iter()
                            .enumerate()
                            .any(|(index, current)| index != action_index && *current == vk)
                        {
                            self.notice =
                                i18n::tr("ЭТА КЛАВИША УЖЕ НАЗНАЧЕНА ДРУГОМУ НАПРАВЛЕНИЮ").into();
                            self.aero_key_capture = None;
                            break;
                        }
                        self.settings.aero_keys[action_index] = vk;
                        self.aero_key_capture = None;
                        self.notice.clear();
                        break;
                    }
                }
            }
        }
        if self.hotkey_capture.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(30));
        }
        let current_capture = self.hotkey_capture;
        let mut picker_requested = None;
        let aero_key_capture = &mut self.aero_key_capture;
        let s = &mut self.settings;
        ui.columns(2, |columns| {
            panel(&mut columns[0], "КЛАВИШИ АКТИВАЦИИ", |ui| {
                for (index, key) in [
                    "ЛЕВЫЙ ALT",
                    "ПРАВЫЙ ALT",
                    "ЛЕВЫЙ WIN",
                    "ПРАВЫЙ WIN",
                    "ЛЕВЫЙ CTRL",
                    "ПРАВЫЙ CTRL",
                    "ЛЕВЫЙ SHIFT",
                    "ПРАВЫЙ SHIFT",
                ]
                .iter()
                .enumerate()
                {
                    toggle(ui, key, &mut s.activation_keys[index]);
                }
                toggle(
                    ui,
                    "УДЕРЖИВАТЬ ВСЕ ВЫБРАННЫЕ КЛАВИШИ",
                    &mut s.use_multiple_activation_keys,
                );
                general_combo(
                    ui,
                    "МОДИФИКАТОР ALTERNATE",
                    &mut s.alternate_modifier,
                    &[
                        ("None", "НЕТ", "None"),
                        ("Alt", "ALT", "Alt"),
                        ("LAlt", "ЛЕВЫЙ ALT", "Left Alt"),
                        ("RAlt", "ПРАВЫЙ ALT", "Right Alt"),
                        ("Shift", "SHIFT", "Shift"),
                        ("LShift", "ЛЕВЫЙ SHIFT", "Left Shift"),
                        ("RShift", "ПРАВЫЙ SHIFT", "Right Shift"),
                        ("Ctrl", "CTRL", "Ctrl"),
                        ("LCtrl", "ЛЕВЫЙ CTRL", "Left Ctrl"),
                        ("RCtrl", "ПРАВЫЙ CTRL", "Right Ctrl"),
                        ("Win", "WIN", "Win"),
                        ("RWin", "ПРАВЫЙ WIN", "Right Win"),
                    ],
                );
                combo(
                    ui,
                    "КЛАВИША ДЛЯ СМЕНЫ MOVE / RESIZE",
                    &mut s.inversion,
                    &["Выключена", "Win", "Ctrl", "Shift"],
                );
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(i18n::tr("ДЕЙСТВИЕ ПРИ НАЖАТИИ КЛАВИШИ АКТИВАЦИИ БЕЗ КЛИКА"))
                            .strong()
                            .color(palette().amber),
                    );
                    setting_help_icon(ui, "ДЕЙСТВИЕ ПРИ НАЖАТИИ КЛАВИШИ АКТИВАЦИИ БЕЗ КЛИКА");
                });
                ui.horizontal(|ui| {
                    let width = (ui.available_width() - 22.0).max(100.0);
                    if ui
                        .add_sized(
                            [width, 32.0],
                            ButtonStyle::new(action_label(&s.action_without_click), false),
                        )
                        .clicked()
                    {
                        picker_requested = Some(KeyboardActionTarget::WithoutClick);
                    }
                    help_icon(ui, action_description(&s.action_without_click));
                });
                let action_status = keyboard_action_status(&s.action_without_click);
                ui.label(RichText::new(i18n::tr(action_status)).size(10.0).color(
                    if action_status == "ГОТОВО" {
                        palette().green
                    } else {
                        palette().amber
                    },
                ));
            });
            panel(
                &mut columns[1],
                "КЛАВИАТУРНОЕ ПОВЕДЕНИЕ",
                |ui| {
                    toggle(ui, "ПАУЗА ПО SCROLL LOCK", &mut s.pause_scroll_lock);
                    toggle(
                        ui,
                        "НЕ ОТКРЫВАТЬ МЕНЮ ALT В ПРИЛОЖЕНИЯХ",
                        &mut s.block_alt_menu,
                    );
                },
            );
            panel(
                &mut columns[1],
                "SNAPAERO · КЛАВИШИ РАСШИРЕНИЯ",
                |ui| {
                    ui.columns(2, |rows| {
                        for (index, label) in
                            ["ВЛЕВО", "ВПРАВО", "ВВЕРХ", "ВНИЗ"].iter().enumerate()
                        {
                            let column = &mut rows[index % 2];
                            control_row(column, 36.0, |ui| {
                                let gap = ui.spacing().item_spacing.x;
                                let label_width =
                                    (ui.available_width() - HELP_ICON_SIZE - 104.0 - gap * 2.0)
                                        .max(48.0);
                                ui.add_sized(
                                    [label_width, 29.0],
                                    egui::Label::new(
                                        RichText::new(i18n::tr(label))
                                            .strong()
                                            .color(palette().text),
                                    )
                                    .truncate(),
                                );
                                setting_help_icon(ui, label);
                                let button_label = if *aero_key_capture == Some(index) {
                                    i18n::tr("НАЖМИТЕ КЛАВИШУ…").to_owned()
                                } else {
                                    vk_label(s.aero_keys[index])
                                };
                                if ui
                                    .add_sized(
                                        [104.0, 29.0],
                                        ButtonStyle::new(&button_label, false),
                                    )
                                    .clicked()
                                {
                                    *aero_key_capture = Some(index);
                                }
                            });
                        }
                    });
                },
            );
        });
        panel(ui, "ГОРЯЧИЕ КЛАВИШИ", |ui| {
            let mut remove = None;
            let mut capture_request = None;
            for (index, hotkey) in s.hotkeys.iter_mut().enumerate() {
                let status =
                    if hotkey.chord.is_empty() || parse_hotkey_chord(&hotkey.chord).is_none() {
                        "СОЧЕТАНИЕ НЕ НАЗНАЧЕНО"
                    } else {
                        keyboard_action_status(&hotkey.action)
                    };
                ui.horizontal(|ui| {
                    let row_width = ui.available_width();
                    let gap = ui.spacing().item_spacing.x;
                    let record_width = (row_width * 0.18).clamp(94.0, 175.0);
                    let clear_width = (row_width * 0.07).clamp(44.0, 64.0);
                    let action_width = (row_width * 0.22).clamp(125.0, 220.0);
                    let target_label_width = (row_width * 0.19).clamp(110.0, 185.0);
                    let remove_width = 22.0;
                    let fixed_width = record_width
                        + clear_width
                        + action_width
                        + target_label_width
                        + 20.0
                        + remove_width;
                    let status_width = (row_width - fixed_width - gap * 6.0).clamp(56.0, 180.0);
                    let label = if current_capture == Some(index) {
                        i18n::tr("НАЖМИТЕ СОЧЕТАНИЕ…")
                    } else if hotkey.chord.is_empty() {
                        i18n::tr("ЗАПИСАТЬ СОЧЕТАНИЕ")
                    } else {
                        hotkey.chord.as_str()
                    };
                    if ui
                        .add_sized(
                            [record_width, 30.0],
                            ButtonStyle::new(label, current_capture == Some(index)),
                        )
                        .clicked()
                    {
                        capture_request = Some(index);
                    }
                    if ui
                        .add_sized(
                            [clear_width, 30.0],
                            egui::Button::new(
                                RichText::new(i18n::tr("ОЧИСТИТЬ")).color(palette().text),
                            )
                            .fill(palette().panel_dark)
                            .stroke(Stroke::new(1.0, palette().edge)),
                        )
                        .clicked()
                    {
                        hotkey.chord.clear();
                        ui_sound::play(ui_sound::Effect::SubtleClick);
                    }
                    if ui
                        .add_sized(
                            [action_width, 30.0],
                            ButtonStyle::new(action_label(&hotkey.action), false),
                        )
                        .clicked()
                    {
                        picker_requested = Some(KeyboardActionTarget::Hotkey(index));
                    }
                    let pointer_target = ui
                        .checkbox(&mut hotkey.apply_to_pointed_window, "")
                        .on_hover_text(i18n::tr("ОКНО ПОД УКАЗАТЕЛЕМ"));
                    if pointer_target.changed() {
                        ui_sound::play(ui_sound::Effect::SubtleClick);
                    }
                    ui.add_sized(
                        [target_label_width, 28.0],
                        egui::Label::new(i18n::tr("ОКНО ПОД УКАЗАТЕЛЕМ")).truncate(),
                    );
                    ui.add_sized(
                        [status_width, 28.0],
                        egui::Label::new(RichText::new(i18n::tr(status)).size(10.0).color(
                            if status == "ГОТОВО" {
                                palette().green
                            } else {
                                palette().amber
                            },
                        ))
                        .truncate(),
                    );
                    if ui
                        .add_sized([remove_width, 28.0], egui::Button::new("×"))
                        .on_hover_text(i18n::tr("УДАЛИТЬ СОЧЕТАНИЕ"))
                        .clicked()
                    {
                        ui_sound::play(ui_sound::Effect::WaterDrop);
                        remove = Some(index);
                    }
                });
            }
            if let Some(index) = remove {
                if self.hotkey_capture.is_some() {
                    platform::cancel_hotkey_capture();
                    self.hotkey_capture = None;
                }
                self.keyboard_picker_target = None;
                s.hotkeys.remove(index);
            }
            if ui
                .add(ButtonStyle::new("+ ДОБАВИТЬ СОЧЕТАНИЕ", false))
                .clicked()
            {
                s.hotkeys.push(Hotkey {
                    chord: String::new(),
                    action: "Nothing".into(),
                    apply_to_pointed_window: true,
                });
            }
            if let Some(index) = capture_request {
                self.hotkey_capture = Some(index);
                platform::begin_hotkey_capture();
                self.notice.clear();
            }
        });
        if let Some(target) = picker_requested {
            self.keyboard_picker_target = Some(target);
            self.mouse_action_search.clear();
            self.mouse_action_group = 0;
        }
        if self.keyboard_picker_target.is_some() {
            let (picked, close_picker) = show_keyboard_action_picker(
                ui.ctx(),
                &mut self.mouse_action_search,
                &mut self.mouse_action_group,
            );
            if let Some(action) = picked {
                match self.keyboard_picker_target.take() {
                    Some(KeyboardActionTarget::WithoutClick) => {
                        self.settings.action_without_click = action;
                    }
                    Some(KeyboardActionTarget::Hotkey(index)) => {
                        if let Some(hotkey) = self.settings.hotkeys.get_mut(index) {
                            hotkey.action = action;
                        }
                    }
                    None => {}
                }
            } else if close_picker || ui.ctx().input(|input| input.key_pressed(egui::Key::Escape)) {
                self.keyboard_picker_target = None;
            }
        }
    }
}

fn egui_key_to_vk(key: egui::Key) -> Option<u16> {
    use egui::Key;
    let vk = match key {
        Key::A => 0x41,
        Key::B => 0x42,
        Key::C => 0x43,
        Key::D => 0x44,
        Key::E => 0x45,
        Key::F => 0x46,
        Key::G => 0x47,
        Key::H => 0x48,
        Key::I => 0x49,
        Key::J => 0x4A,
        Key::K => 0x4B,
        Key::L => 0x4C,
        Key::M => 0x4D,
        Key::N => 0x4E,
        Key::O => 0x4F,
        Key::P => 0x50,
        Key::Q => 0x51,
        Key::R => 0x52,
        Key::S => 0x53,
        Key::T => 0x54,
        Key::U => 0x55,
        Key::V => 0x56,
        Key::W => 0x57,
        Key::X => 0x58,
        Key::Y => 0x59,
        Key::Z => 0x5A,
        Key::Num0 => 0x30,
        Key::Num1 => 0x31,
        Key::Num2 => 0x32,
        Key::Num3 => 0x33,
        Key::Num4 => 0x34,
        Key::Num5 => 0x35,
        Key::Num6 => 0x36,
        Key::Num7 => 0x37,
        Key::Num8 => 0x38,
        Key::Num9 => 0x39,
        Key::F1 => 0x70,
        Key::F2 => 0x71,
        Key::F3 => 0x72,
        Key::F4 => 0x73,
        Key::F5 => 0x74,
        Key::F6 => 0x75,
        Key::F7 => 0x76,
        Key::F8 => 0x77,
        Key::F9 => 0x78,
        Key::F10 => 0x79,
        Key::F11 => 0x7A,
        Key::F12 => 0x7B,
        Key::F13 => 0x7C,
        Key::F14 => 0x7D,
        Key::F15 => 0x7E,
        Key::F16 => 0x7F,
        Key::F17 => 0x80,
        Key::F18 => 0x81,
        Key::F19 => 0x82,
        Key::F20 => 0x83,
        Key::F21 => 0x84,
        Key::F22 => 0x85,
        Key::F23 => 0x86,
        Key::F24 => 0x87,
        Key::ArrowLeft => 0x25,
        Key::ArrowUp => 0x26,
        Key::ArrowRight => 0x27,
        Key::ArrowDown => 0x28,
        Key::Space => 0x20,
        Key::Enter => 0x0D,
        Key::Tab => 0x09,
        Key::Backspace => 0x08,
        Key::Insert => 0x2D,
        Key::Delete => 0x2E,
        Key::Home => 0x24,
        Key::End => 0x23,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::Minus => 0xBD,
        Key::Equals => 0xBB,
        Key::Comma => 0xBC,
        Key::Period => 0xBE,
        Key::Slash => 0xBF,
        Key::Semicolon => 0xBA,
        Key::Quote => 0xDE,
        Key::OpenBracket => 0xDB,
        Key::CloseBracket => 0xDD,
        Key::Backslash => 0xDC,
        Key::Backtick => 0xC0,
        _ => return None,
    };
    Some(vk)
}

fn vk_label(vk: u16) -> String {
    match vk {
        0x10 => "SHIFT".into(),
        0xA0 => "LEFT SHIFT".into(),
        0xA1 => "RIGHT SHIFT".into(),
        0x11 => "CTRL".into(),
        0xA2 => "LEFT CTRL".into(),
        0xA3 => "RIGHT CTRL".into(),
        0x12 => "ALT".into(),
        0xA4 => "LEFT ALT".into(),
        0xA5 => "RIGHT ALT".into(),
        0x5B => "LEFT WIN".into(),
        0x5C => "RIGHT WIN".into(),
        0x20 => "SPACE".into(),
        0x0D => "ENTER".into(),
        0x09 => "TAB".into(),
        0x08 => "BACKSPACE".into(),
        0x1B => "ESC".into(),
        0x25 => "←".into(),
        0x26 => "↑".into(),
        0x27 => "→".into(),
        0x28 => "↓".into(),
        0x2D => "INSERT".into(),
        0x2E => "DELETE".into(),
        0x24 => "HOME".into(),
        0x23 => "END".into(),
        0x21 => "PAGE UP".into(),
        0x22 => "PAGE DOWN".into(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk as u32).unwrap_or('?').to_string(),
        0xBD => "-".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xBA => ";".into(),
        0xDE => "'".into(),
        0xDB => "[".into(),
        0xDD => "]".into(),
        0xDC => "\\".into(),
        0xC0 => "`".into(),
        _ => format!("VK {vk:02X}"),
    }
}

fn format_hotkey_chord(vk: u16, modifiers: u8) -> String {
    let mut parts = Vec::new();
    for (left, right, generic, left_name, right_name) in [
        (1 << 0, 1 << 1, "ALT", "LEFT ALT", "RIGHT ALT"),
        (1 << 2, 1 << 3, "WIN", "LEFT WIN", "RIGHT WIN"),
        (1 << 4, 1 << 5, "CTRL", "LEFT CTRL", "RIGHT CTRL"),
        (1 << 6, 1 << 7, "SHIFT", "LEFT SHIFT", "RIGHT SHIFT"),
    ] {
        match modifiers & (left | right) {
            bits if bits == (left | right) => parts.push(generic.to_owned()),
            bits if bits == left => parts.push(left_name.to_owned()),
            bits if bits == right => parts.push(right_name.to_owned()),
            _ => {}
        }
    }
    parts.push(vk_label(vk));
    parts.join("+")
}

#[allow(deprecated)]
fn show_keyboard_action_picker(
    ctx: &egui::Context,
    search: &mut String,
    selected_group: &mut usize,
) -> (Option<String>, bool) {
    let screen = ctx.input(|input| input.content_rect());
    let width = (screen.width() - 32.0).clamp(300.0, 980.0);
    let height = (screen.height() - 48.0).clamp(460.0, 560.0);
    let mut selected = None;
    let mut close = false;
    egui::Window::new("keyboard-action-picker-modal")
        .id(egui::Id::new("keyboard-action-picker-modal"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(width, height))
        .show(ctx, |ui| {
            Frame::new()
                .fill(palette().panel)
                .stroke(Stroke::new(1.0, palette().edge))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let side = 30.0;
                        let title_width =
                            (ui.available_width() - side * 2.0 - ui.spacing().item_spacing.x)
                                .max(0.0);
                        ui.add_space(side);
                        ui.allocate_ui_with_layout(
                            Vec2::new(title_width, 30.0),
                            Layout::centered_and_justified(egui::Direction::LeftToRight),
                            |ui| {
                                ui.label(
                                    RichText::new(i18n::tr("ВЫБОР ДЕЙСТВИЙ"))
                                        .size(18.0)
                                        .strong()
                                        .color(palette().amber),
                                );
                            },
                        );
                        if ui.add_sized([side, 30.0], egui::Button::new("×")).clicked() {
                            ui_sound::play(ui_sound::Effect::WaterDrop);
                            close = true;
                        }
                    });
                    ui.add_space(7.0);
                    Frame::new()
                        .fill(palette().panel_dark)
                        .stroke(Stroke::new(1.0, palette().edge))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(9))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let label_width = 56.0;
                                let clear_width = 72.0;
                                let field_width = (ui.available_width()
                                    - label_width
                                    - clear_width
                                    - ui.spacing().item_spacing.x * 2.0)
                                    .max(120.0);
                                ui.add_sized(
                                    [label_width, 32.0],
                                    egui::Label::new(
                                        RichText::new(i18n::tr("ПОИСК"))
                                            .strong()
                                            .color(palette().amber),
                                    ),
                                );
                                ui.add_sized(
                                    [field_width, 32.0],
                                    egui::TextEdit::singleline(search)
                                        .hint_text(i18n::tr("НАЗВАНИЕ ИЛИ КОМАНДА")),
                                );
                                if ui
                                    .add_sized(
                                        [clear_width, 32.0],
                                        egui::Button::new(i18n::tr("ОЧИСТИТЬ")),
                                    )
                                    .clicked()
                                {
                                    search.clear();
                                }
                            });
                            ui.add_space(7.0);
                            let category_width = (ui.available_width()
                                - ui.spacing().item_spacing.x * (ACTION_GROUPS.len() - 1) as f32)
                                / ACTION_GROUPS.len() as f32;
                            ui.horizontal(|ui| {
                                for (index, group) in ACTION_GROUPS.iter().enumerate() {
                                    let active = *selected_group == index;
                                    if ui
                                        .add_sized(
                                            [category_width, 28.0],
                                            egui::Button::new(
                                                RichText::new(i18n::tr(group)).strong().color(
                                                    if active {
                                                        palette().amber
                                                    } else {
                                                        palette().text
                                                    },
                                                ),
                                            )
                                            .fill(if active {
                                                palette().selection
                                            } else {
                                                palette().panel
                                            })
                                            .stroke(Stroke::new(1.0, palette().edge)),
                                        )
                                        .clicked()
                                    {
                                        if *selected_group != index {
                                            ui_sound::play(ui_sound::Effect::SubtleClick);
                                            *selected_group = index;
                                        }
                                    }
                                }
                            });
                        });
                    ui.add_space(7.0);
                    let query = search.trim().to_lowercase();
                    let actions = ACTIONS
                        .into_iter()
                        .chain(EXTRA_ACTIONS)
                        .filter(|(command, label)| {
                            (*selected_group == 0 || action_group(command) == *selected_group)
                                && (query.is_empty()
                                    || format!("{} {}", command, i18n::tr(label))
                                        .to_lowercase()
                                        .contains(&query))
                        })
                        .collect::<Vec<_>>();
                    let rows_per_column = actions.len().div_ceil(3).max(1);
                    egui::ScrollArea::vertical()
                        .id_salt(("keyboard-picker-list", *selected_group, query.clone()))
                        .auto_shrink([false, false])
                        .max_height((height - 170.0).max(260.0))
                        .show(ui, |ui| {
                            ui.columns(3, |columns| {
                                for (column_index, column) in columns.iter_mut().enumerate() {
                                    Frame::new()
                                        .fill(palette().panel_dark)
                                        .stroke(Stroke::new(1.0, palette().edge))
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::same(7))
                                        .show(column, |column| {
                                            for (command, label) in actions
                                                .iter()
                                                .skip(column_index * rows_per_column)
                                                .take(rows_per_column)
                                            {
                                                let status = keyboard_action_status(command);
                                                let enabled =
                                                    !matches!(*command, "Move" | "Resize")
                                                        && status == "ГОТОВО";
                                                let response = column.add_enabled(
                                                    enabled,
                                                    egui::Button::new(
                                                        RichText::new(i18n::tr(label))
                                                            .strong()
                                                            .color(palette().text),
                                                    )
                                                    .fill(palette().panel)
                                                    .stroke(Stroke::new(1.0, palette().edge))
                                                    .min_size(Vec2::new(
                                                        column.available_width(),
                                                        31.0,
                                                    )),
                                                );
                                                if response.clicked() {
                                                    ui_sound::play(ui_sound::Effect::SubtleClick);
                                                    selected = Some((*command).to_owned());
                                                }
                                                response.on_hover_text(i18n::tr(
                                                    action_description(command),
                                                ));
                                                let badge = column.label(
                                                    RichText::new(i18n::tr(status))
                                                        .size(10.0)
                                                        .color(if status == "ГОТОВО" {
                                                            palette().green
                                                        } else {
                                                            palette().amber
                                                        }),
                                                );
                                                badge.on_hover_text(i18n::tr(action_status_help(
                                                    status,
                                                )));
                                                column.add_space(4.0);
                                            }
                                        });
                                }
                            });
                        });
                });
        });
    (selected, close)
}

impl RustSnapApp {
    fn lists_page(&mut self, ui: &mut egui::Ui) {
        let context = ui.ctx().clone();
        if let Some(hwnd) = platform::take_picked_window() {
            self.inspected_window = window_probe::inspect(hwnd);
            self.rule_added = false;
        }

        panel(ui, "", |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(i18n::tr("РЕЖИМ:"))
                        .strong()
                        .color(palette().muted),
                );
                for (mode, label) in [
                    (ListMode::Blacklist, "ЧЁРНЫЙ СПИСОК"),
                    (ListMode::Whitelist, "БЕЛЫЙ СПИСОК"),
                ] {
                    let selected = self.settings.list_mode == mode;
                    if ui
                        .selectable_label(
                            selected,
                            RichText::new(i18n::tr(label)).color(if selected {
                                palette().amber
                            } else {
                                palette().text
                            }),
                        )
                        .clicked()
                    {
                        self.settings.list_mode = mode;
                    }
                }
                ui.add_space(12.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.list_search)
                        .hint_text(i18n::tr("ПОИСК ПРАВИЛА"))
                        .desired_width((ui.available_width() - 10.0).max(160.0)),
                );
            });
        });
        // Leave room for the scroll bar and the frame border on the right.
        let full_width = (ui.available_width() - 12.0).max(0.0);
        let column_height = ui.available_height().max(430.0);
        let rule_list_height = (column_height - 195.0).max(220.0);
        let spacing = ui.spacing().item_spacing.x;
        let left_width = ((full_width - spacing) * 0.60).max(0.0);
        let right_width = (full_width - spacing - left_width).max(0.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(left_width, column_height),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(left_width);
                    panel(ui, "ПРАВИЛА ИСКЛЮЧЕНИЙ", |ui| {
                        ui.set_min_height(column_height - 24.0);
                        let filter_names = ["ВСЕ", "ПРОЦЕССЫ", "ОКНА", "MDI", "ЗАЩИТА"];
                        ui.horizontal_wrapped(|ui| {
                            for (index, label) in filter_names.iter().enumerate() {
                                let count = if index == 0 {
                                    self.settings.rules.len()
                                } else {
                                    self.settings
                                        .rules
                                        .iter()
                                        .filter(|rule| list_rule_category(rule) == index)
                                        .count()
                                };
                                let text = if index == 0 {
                                    format!("{} ({count})", i18n::tr(label))
                                } else {
                                    i18n::tr(label).to_owned()
                                };
                                if ui
                                    .selectable_label(
                                        self.list_filter == index,
                                        RichText::new(text).color(if self.list_filter == index {
                                            palette().amber
                                        } else {
                                            palette().text
                                        }),
                                    )
                                    .clicked()
                                {
                                    self.list_filter = index;
                                }
                            }
                        });
                        ui.separator();
                        let search = self.list_search.trim().to_lowercase();
                        let visible = self
                            .settings
                            .rules
                            .iter()
                            .enumerate()
                            .filter(|(_, rule)| {
                                (self.list_filter == 0
                                    || list_rule_category(rule) == self.list_filter)
                                    && (search.is_empty()
                                        || rule.display_pattern().to_lowercase().contains(&search)
                                        || rule.note.to_lowercase().contains(&search))
                            })
                            .map(|(index, _)| index)
                            .collect::<Vec<_>>();
                        ui.label(
                            RichText::new(format!(
                                "{}: {}",
                                i18n::tr("ПРАВИЛ В ФИЛЬТРЕ"),
                                visible.len()
                            ))
                            .size(10.0)
                            .color(palette().muted),
                        );
                        let mut remove_rule = None;
                        egui::ScrollArea::vertical()
                            .id_salt("window-rules-list-v2")
                            .auto_shrink([false, false])
                            .max_height(rule_list_height)
                            .show(ui, |ui| {
                                if visible.is_empty() {
                                    ui.label(
                                        RichText::new(i18n::tr("НЕТ ПРАВИЛ ДЛЯ ЭТОГО ФИЛЬТРА"))
                                            .color(palette().muted),
                                    );
                                }
                                for index in visible {
                                    let rule = self.settings.rules[index].clone();
                                    let locked = locked_rule(&rule);
                                    let selected = self.selected_rule == Some(index);
                                    Frame::new()
                                        .fill(if selected {
                                            palette().panel_dark
                                        } else {
                                            palette().panel
                                        })
                                        .inner_margin(Margin::symmetric(5, 3))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                let mut enabled =
                                                    self.settings.rules[index].enabled;
                                                let checkbox = ui.add_enabled(
                                                    !locked,
                                                    egui::Checkbox::without_text(&mut enabled),
                                                );
                                                if checkbox.changed() {
                                                    ui_sound::play(ui_sound::Effect::SubtleClick);
                                                    self.settings.rules[index].enabled = enabled;
                                                }
                                                let response = ui.add(
                                                    egui::Label::new(
                                                        RichText::new(
                                                            self.settings.rules[index]
                                                                .display_pattern(),
                                                        )
                                                        .monospace()
                                                        .color(if selected {
                                                            palette().amber
                                                        } else {
                                                            palette().text
                                                        }),
                                                    )
                                                    .sense(Sense::click()),
                                                );
                                                if response.clicked() {
                                                    self.selected_rule = Some(index);
                                                    self.rule_added = false;
                                                }
                                                if locked {
                                                    ui.label(
                                                        RichText::new("🔒").color(palette().amber),
                                                    );
                                                }
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        if ui
                                                            .add_enabled(
                                                                !locked,
                                                                egui::Button::new("×"),
                                                            )
                                                            .on_hover_text(i18n::tr(
                                                                "УДАЛИТЬ ПРАВИЛО",
                                                            ))
                                                            .clicked()
                                                        {
                                                            remove_rule = Some(index);
                                                        }
                                                        if ui
                                                            .button("✎")
                                                            .on_hover_text(i18n::tr(
                                                                "ИЗМЕНИТЬ ПРАВИЛО",
                                                            ))
                                                            .clicked()
                                                        {
                                                            self.editing_rule = Some((
                                                                Some(index),
                                                                self.settings.rules[index].clone(),
                                                            ));
                                                        }
                                                    },
                                                );
                                            });
                                            ui.horizontal_wrapped(|ui| {
                                                for (active, label) in rule_tags(&rule) {
                                                    if active {
                                                        ui.label(
                                                            RichText::new(label)
                                                                .size(10.0)
                                                                .strong()
                                                                .color(palette().amber),
                                                        );
                                                    }
                                                }
                                                if !rule.note.is_empty() {
                                                    ui.label(
                                                        RichText::new(&rule.note)
                                                            .size(10.0)
                                                            .color(palette().muted),
                                                    );
                                                }
                                            });
                                        });
                                }
                            });
                        if let Some(index) = remove_rule {
                            self.settings.rules.remove(index);
                            self.selected_rule = None;
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.list_entry)
                                    .hint_text(i18n::tr("exe ИЛИ ЗАГОЛОВОК|КЛАСС"))
                                    .desired_width((ui.available_width() - 100.0).max(150.0)),
                            );
                            let add = ui.add(ButtonStyle::new("+ ДОБАВИТЬ", false)).clicked();
                            if add {
                                if let Some(rule) = quick_window_rule(&self.list_entry) {
                                    self.settings.rules.push(rule);
                                    self.list_entry.clear();
                                }
                            }
                        });
                    });
                },
            );
            ui.allocate_ui_with_layout(
                Vec2::new(right_width, column_height),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(right_width);
                    panel(ui, "ИНСПЕКТОР ОКНА", |ui| {
                        ui.set_min_height(column_height - 24.0);
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("⊕").size(34.0).color(palette().amber));
                            let picking = platform::window_picker_active();
                            let pick_button = ui.add(
                                egui::Button::new(
                                    RichText::new(i18n::tr(if picking {
                                        "НАЖМИ ESC ДЛЯ ОТМЕНЫ"
                                    } else {
                                        "ВЫБРАТЬ ОКНО"
                                    }))
                                    .color(palette().amber),
                                )
                                .sense(Sense::click_and_drag()),
                            );
                            if (pick_button.clicked() || pick_button.drag_started()) && !picking {
                                platform::begin_window_pick();
                            }
                            ui.label(
                                RichText::new(i18n::tr(
                                    "ПЕРЕТАЩИ КНОПКУ НА ОКНО И ОТПУСТИ ИЛИ НАЖМИ ЕЁ И ВЫБЕРИ ОКНО",
                                ))
                                .size(10.0)
                                .color(palette().muted),
                            );
                        });
                        ui.add_space(8.0);
                        if let Some(probe) = &self.inspected_window {
                            let policy = matcher::evaluate_rules(
                                probe,
                                self.settings.list_mode,
                                &self.settings.rules,
                            );
                            inspector_row(ui, "ПРОЦЕСС", &probe.process_name);
                            inspector_row(ui, "ЗАГОЛОВОК", &probe.title);
                            inspector_row(ui, "КЛАСС", &probe.class_name);
                            inspector_row(ui, "STYLE", &format!("0x{:08X}", probe.style));
                            inspector_row(ui, "EXSTYLE", &format!("0x{:08X}", probe.ex_style));
                            inspector_row(
                                ui,
                                "HIT-TEST",
                                &probe
                                    .wm_nchittest
                                    .map(|value| value.to_string())
                                    .unwrap_or_else(|| "—".into()),
                            );
                            inspector_row(
                                ui,
                                "RECT",
                                &format!(
                                    "{}, {}, {}, {}",
                                    probe.rect[0], probe.rect[1], probe.rect[2], probe.rect[3]
                                ),
                            );
                            let locked = matcher::is_protected_process(&probe.process_name);
                            let allowed = policy.allow_move
                                && policy.allow_resize
                                && policy.allow_snap
                                && policy.allow_wheel;
                            ui.label(
                                RichText::new(if locked {
                                    i18n::tr("ЗАЩИЩЁННЫЙ СИСТЕМНЫЙ ПРОЦЕСС")
                                } else if allowed {
                                    i18n::tr("СТАТУС: РАЗРЕШЕНО")
                                } else {
                                    i18n::tr("СТАТУС: ЗАБЛОКИРОВАНО ПРАВИЛОМ")
                                })
                                .color(if locked {
                                    palette().amber
                                } else if allowed {
                                    palette().green
                                } else {
                                    palette().red
                                }),
                            );
                            if probe.process_elevated && !platform::is_elevated() {
                                ui.label(
                                    RichText::new(i18n::tr("ПРАВА: ADMIN (UIPI)"))
                                        .color(palette().amber),
                                );
                            }
                            ui.label(
                                RichText::new(&probe.style_text)
                                    .size(10.0)
                                    .color(palette().muted),
                            );
                            ui.label(
                                RichText::new(&probe.ex_style_text)
                                    .size(10.0)
                                    .color(palette().muted),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "DWM RECT: {} · DWM BUTTONS: {}",
                                    probe
                                        .dwm_rect
                                        .map(|r| format!("{}, {}, {}, {}", r[0], r[1], r[2], r[3]))
                                        .unwrap_or_else(|| "—".into()),
                                    probe.in_dwm_buttons
                                ))
                                .size(10.0)
                                .color(palette().muted),
                            );
                            ui.add_space(5.0);
                            let previous_count = self.settings.rules.len();
                            let push_unique = |rules: &mut Vec<WindowRule>,
                                               candidate: WindowRule|
                             -> Option<usize> {
                                if let Some(existing) = rules.iter().position(|r| {
                                    r.process_pattern.as_deref().map(|s| s.to_lowercase())
                                        == candidate
                                            .process_pattern
                                            .as_deref()
                                            .map(|s| s.to_lowercase())
                                        && r.title_pattern.as_deref().map(|s| s.to_lowercase())
                                            == candidate
                                                .title_pattern
                                                .as_deref()
                                                .map(|s| s.to_lowercase())
                                        && r.class_pattern.as_deref().map(|s| s.to_lowercase())
                                            == candidate
                                                .class_pattern
                                                .as_deref()
                                                .map(|s| s.to_lowercase())
                                        && r.flags == candidate.flags
                                }) {
                                    return Some(existing);
                                }
                                rules.push(candidate);
                                None
                            };
                            let mut duplicate_index = None;
                            ui.columns(2, |columns| {
                                if columns[0]
                                    .add(ButtonStyle::new("+ В ПРОЦЕССЫ", false))
                                    .clicked()
                                    && !probe.process_name.is_empty()
                                {
                                    duplicate_index = push_unique(
                                        &mut self.settings.rules,
                                        WindowRule::process(
                                            probe.process_name.clone(),
                                            RuleFlags::all_window_actions(),
                                            "",
                                        ),
                                    );
                                }
                                if columns[1]
                                    .add(ButtonStyle::new("+ В ОКНА", false))
                                    .clicked()
                                {
                                    let title =
                                        (!probe.title.is_empty()).then(|| probe.title.clone());
                                    let class = (!probe.class_name.is_empty())
                                        .then(|| probe.class_name.clone());
                                    if title.is_some() || class.is_some() {
                                        duplicate_index = push_unique(
                                            &mut self.settings.rules,
                                            WindowRule::window(
                                                title,
                                                class,
                                                RuleFlags::all_window_actions(),
                                                "",
                                            ),
                                        );
                                    }
                                }
                                if columns[0].add(ButtonStyle::new("+ В MDI", false)).clicked()
                                    && !probe.class_name.is_empty()
                                {
                                    duplicate_index = push_unique(
                                        &mut self.settings.rules,
                                        WindowRule::window(
                                            None,
                                            Some(probe.class_name.clone()),
                                            RuleFlags {
                                                treat_mdi_as_normal: true,
                                                ..RuleFlags::default()
                                            },
                                            "",
                                        ),
                                    );
                                }
                                if columns[1]
                                    .add(ButtonStyle::new("+ ЗАЩИТА KILL", false))
                                    .clicked()
                                    && !locked
                                    && !probe.process_name.is_empty()
                                {
                                    duplicate_index = push_unique(
                                        &mut self.settings.rules,
                                        WindowRule::process(
                                            probe.process_name.clone(),
                                            RuleFlags {
                                                protect_kill_pause: true,
                                                ..RuleFlags::default()
                                            },
                                            "",
                                        ),
                                    );
                                }
                            });
                            if self.settings.rules.len() > previous_count {
                                self.selected_rule = Some(self.settings.rules.len() - 1);
                                self.list_filter = 0;
                                self.list_search.clear();
                                self.rule_added = true;
                            } else if let Some(idx) = duplicate_index {
                                self.selected_rule = Some(idx);
                                self.list_filter = 0;
                                self.list_search.clear();
                                self.notice = i18n::tr("ТАКОЕ ПРАВИЛО УЖЕ СУЩЕСТВУЕТ").to_owned();
                                self.rule_added = false;
                            }
                            if self.rule_added {
                                ui.label(
                                    RichText::new(i18n::tr("ПРАВИЛО ДОБАВЛЕНО"))
                                        .color(palette().green),
                                );
                            }
                            if ui
                                .add(ButtonStyle::new("КОПИРОВАТЬ ОТЧЁТ", false))
                                .clicked()
                            {
                                context.copy_text(format!(
                                    "{} | {} | {} | 0x{:08X} | 0x{:08X} | {} | {}, {}, {}, {}",
                                    probe.process_name,
                                    probe.title,
                                    probe.class_name,
                                    probe.style,
                                    probe.ex_style,
                                    probe
                                        .wm_nchittest
                                        .map(|v| v.to_string())
                                        .unwrap_or_else(|| "—".into()),
                                    probe.rect[0],
                                    probe.rect[1],
                                    probe.rect[2],
                                    probe.rect[3]
                                ));
                            }
                        } else {
                            ui.label(
                                RichText::new(i18n::tr("ОКНО НЕ ВЫБРАНО")).color(palette().muted),
                            );
                        }
                    });
                },
            );
        });

        if let Some((target, mut rule)) = self.editing_rule.take() {
            let mut open = true;
            let mut save = false;
            egui::Window::new(i18n::tr("ПРАВКА ПРАВИЛА"))
                .collapsible(false)
                .resizable(true)
                .default_width(430.0)
                .open(&mut open)
                .show(&context, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(i18n::tr("ТИП СОВПАДЕНИЯ"));
                        let mut selection_changed = false;
                        let response = egui::ComboBox::from_id_salt("rule-match-kind")
                            .selected_text(i18n::tr(rule.match_kind.as_ini()))
                            .show_ui(ui, |ui| {
                                for (kind, label) in [
                                    (MatchKind::Exact, "ТОЧНО"),
                                    (MatchKind::Contains, "СОДЕРЖИТ"),
                                    (MatchKind::Glob, "ШАБЛОН * ?"),
                                    (MatchKind::Regex, "REGEX"),
                                ] {
                                    let response = ui.selectable_value(
                                        &mut rule.match_kind,
                                        kind,
                                        i18n::tr(label),
                                    );
                                    selection_changed |= response.changed();
                                }
                            });
                        if selection_changed || response.response.clicked() {
                            ui_sound::play(ui_sound::Effect::SubtleClick);
                        }
                    });
                    edit_optional_pattern(ui, "ПРОЦЕСС", &mut rule.process_pattern);
                    edit_optional_pattern(ui, "ЗАГОЛОВОК", &mut rule.title_pattern);
                    edit_optional_pattern(ui, "КЛАСС", &mut rule.class_pattern);
                    ui.label(i18n::tr(
                        if self.settings.list_mode == ListMode::Whitelist {
                            "РАЗРЕШИТЬ ДЕЙСТВИЯ"
                        } else {
                            "БЛОКИРОВАТЬ ДЕЙСТВИЯ"
                        },
                    ));
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .checkbox(&mut rule.flags.block_move, i18n::tr("MOVE"))
                            .changed()
                        {
                            ui_sound::play(ui_sound::Effect::SubtleClick);
                        }
                        if ui
                            .checkbox(&mut rule.flags.block_resize, i18n::tr("RESIZE"))
                            .changed()
                        {
                            ui_sound::play(ui_sound::Effect::SubtleClick);
                        }
                        if ui
                            .checkbox(&mut rule.flags.block_snap, i18n::tr("SNAP"))
                            .changed()
                        {
                            ui_sound::play(ui_sound::Effect::SubtleClick);
                        }
                        if ui
                            .checkbox(&mut rule.flags.block_wheel, i18n::tr("WHEEL"))
                            .changed()
                        {
                            ui_sound::play(ui_sound::Effect::SubtleClick);
                        }
                        if ui
                            .checkbox(&mut rule.flags.treat_mdi_as_normal, i18n::tr("MDI"))
                            .changed()
                        {
                            ui_sound::play(ui_sound::Effect::SubtleClick);
                        }
                        if ui
                            .checkbox(&mut rule.flags.protect_kill_pause, i18n::tr("ЗАЩИТА"))
                            .changed()
                        {
                            ui_sound::play(ui_sound::Effect::SubtleClick);
                        }
                    });
                    ui.add(
                        egui::TextEdit::singleline(&mut rule.note)
                            .hint_text(i18n::tr("КОММЕНТАРИЙ")),
                    );
                    if !matcher::RuleMatcher::valid_rule(&rule) {
                        ui.label(
                            RichText::new(i18n::tr("УКАЖИ ШАБЛОН И ПРОВЕРЬ СИНТАКСИС REGEX"))
                                .color(palette().amber),
                        );
                    }
                    if ui
                        .add_enabled(
                            matcher::RuleMatcher::valid_rule(&rule),
                            egui::Button::new(i18n::tr("СОХРАНИТЬ")),
                        )
                        .clicked()
                    {
                        save = true;
                    }
                });
            if save {
                if let Some(index) = target {
                    if index < self.settings.rules.len() {
                        self.settings.rules[index] = rule;
                    }
                } else {
                    self.settings.rules.push(rule);
                }
            } else if open {
                self.editing_rule = Some((target, rule));
            }
        }
    }
}

fn list_rule_category(rule: &WindowRule) -> usize {
    if rule.flags.protect_kill_pause {
        4
    } else if rule.flags.treat_mdi_as_normal {
        3
    } else if rule.process_pattern.is_some() {
        1
    } else {
        2
    }
}

fn locked_rule(rule: &WindowRule) -> bool {
    rule.process_pattern
        .as_deref()
        .is_some_and(matcher::is_protected_process)
        && rule.flags.protect_kill_pause
        && !rule.flags.block_move
        && !rule.flags.block_resize
        && !rule.flags.block_snap
        && !rule.flags.block_wheel
}

fn rule_tags(rule: &WindowRule) -> [(bool, &'static str); 6] {
    [
        (rule.flags.block_move, "MOVE"),
        (rule.flags.block_resize, "RESIZE"),
        (rule.flags.block_snap, "SNAP"),
        (rule.flags.block_wheel, "WHEEL"),
        (rule.flags.treat_mdi_as_normal, "MDI"),
        (rule.flags.protect_kill_pause, "ЗАЩИТА"),
    ]
}

fn quick_window_rule(input: &str) -> Option<WindowRule> {
    let value = input.trim();
    if value.is_empty() {
        return None;
    }
    let flags = RuleFlags::all_window_actions();
    if let Some((title, class_name)) = value.split_once('|') {
        return Some(WindowRule::window(
            (!title.trim().is_empty() && title.trim() != "*").then(|| title.trim().to_owned()),
            (!class_name.trim().is_empty() && class_name.trim() != "*")
                .then(|| class_name.trim().to_owned()),
            flags,
            "",
        ));
    }
    if value.to_lowercase().ends_with(".exe") || value.contains('*') || value.contains('?') {
        Some(WindowRule::process(value, flags, ""))
    } else {
        Some(WindowRule::window(Some(value.into()), None, flags, ""))
    }
}

fn inspector_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [88.0, 20.0],
            egui::Label::new(RichText::new(i18n::tr(label)).color(palette().amber)),
        );
        ui.add(egui::Label::new(RichText::new(value).monospace().color(palette().text)).truncate());
    });
}

fn edit_optional_pattern(ui: &mut egui::Ui, label: &str, value: &mut Option<String>) {
    let mut enabled = value.is_some();
    toggle(ui, label, &mut enabled);
    if enabled {
        let pattern = value.get_or_insert_with(String::new);
        ui.add(egui::TextEdit::singleline(pattern).desired_width(270.0));
    } else {
        *value = None;
    }
}

impl RustSnapApp {
    fn zones_page(&mut self, ui: &mut egui::Ui) {
        for monitor in &self.monitors {
            self.settings.ensure_zone_monitor(&monitor.id);
        }
        if !self
            .monitors
            .iter()
            .any(|monitor| monitor.id == self.zone_monitor)
        {
            self.zone_monitor = self
                .monitors
                .first()
                .map(|m| m.id.clone())
                .unwrap_or_else(|| "DISPLAY1".into());
        }
        if self.zone_key_capture {
            let events = ui.input(|input| input.events.clone());
            for event in events {
                if let egui::Event::Key {
                    key,
                    physical_key,
                    pressed: true,
                    repeat: false,
                    ..
                } = event
                {
                    let key = physical_key.unwrap_or(key);
                    if key == egui::Key::Escape {
                        self.zone_key_capture = false;
                        break;
                    }
                    if let Some(vk) = egui_key_to_vk(key) {
                        self.settings.zone_activation_key = vk;
                        self.zone_key_capture = false;
                        break;
                    }
                }
            }
            if ui.input(|input| input.modifiers.shift) {
                self.settings.zone_activation_key = 0x10;
                self.zone_key_capture = false;
            }
        }
        let monitor = self
            .monitors
            .iter()
            .find(|m| m.id == self.zone_monitor)
            .cloned()
            .or_else(|| self.monitors.first().cloned())
            .unwrap_or_else(|| platform::MonitorDescriptor {
                id: "DISPLAY1".into(),
                label: "DISPLAY1".into(),
                bounds: [0, 0, 1920, 1080],
                work_area: [0, 0, 1920, 1080],
                primary: true,
            });
        let index = self
            .settings
            .zone_monitors
            .iter()
            .position(|p| p.monitor_id == monitor.id)
            .unwrap_or(0);
        ui.columns(2, |columns| {
            panel(&mut columns[0], "МОНИТОРЫ", |ui| {
                for monitor in &self.monitors {
                    let label = format!(
                        "{} · {}×{}",
                        i18n::tr(if monitor.primary {
                            "ОСНОВНОЙ"
                        } else {
                            "ДОПОЛНИТЕЛЬНЫЙ"
                        }),
                        monitor.work_area[2] - monitor.work_area[0],
                        monitor.work_area[3] - monitor.work_area[1],
                    );
                    if ui
                        .add_sized(
                            [ui.available_width(), 42.0],
                            ButtonStyle::new(&label, self.zone_monitor == monitor.id),
                        )
                        .clicked()
                    {
                        self.zone_monitor = monitor.id.clone();
                        self.zone_drag = None;
                    }
                }
            });
            let mut profile = self.settings.zone_monitors[index].clone();
            panel(&mut columns[1], "МАКЕТ ЗОН", |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} · {}×{}",
                        i18n::tr(if monitor.primary {
                            "ОСНОВНОЙ"
                        } else {
                            "ДОПОЛНИТЕЛЬНЫЙ"
                        }),
                        monitor.work_area[2] - monitor.work_area[0],
                        monitor.work_area[3] - monitor.work_area[1]
                    ))
                    .color(palette().muted),
                );
                ui.horizontal_wrapped(|ui| {
                    for (preset, label) in [
                        (0, "СЕТКА 2×2"),
                        (1, "3 КОЛОНКИ"),
                        (2, "3 СТРОКИ"),
                        (3, "2 КОЛОНКИ"),
                    ] {
                        let (c, r) = match preset {
                            0 => (2, 2),
                            1 => (3, 1),
                            2 => (1, 3),
                            _ => (2, 1),
                        };
                        if ui
                            .selectable_label(
                                profile.columns == c && profile.rows == r,
                                i18n::tr(label),
                            )
                            .clicked()
                        {
                            ui_sound::play(ui_sound::Effect::SubtleClick);
                            profile.apply_preset(preset);
                        }
                    }
                });
                self.draw_zone_canvas(ui, &monitor, &mut profile);
                ui.separator();
                toggle(ui, "РЕЖИМ SNAPZONE", &mut self.settings.zone_enabled);
                slider(
                    ui,
                    "ОТСТУП МЕЖДУ ЗОНАМИ",
                    &mut self.settings.zone_gap,
                    0..=32,
                    " PX",
                );
                setting_row(
                    ui,
                    "КЛАВИША ДЛЯ ПРИЛИПАНИЯ К ЗОНЕ",
                    38.0,
                    130.0,
                    |ui| {
                        let label = if self.zone_key_capture {
                            i18n::tr("НАЖМИТЕ КЛАВИШУ…").to_owned()
                        } else {
                            vk_label(self.settings.zone_activation_key)
                        };
                        if ui
                            .add_sized(
                                [130.0, 32.0],
                                ButtonStyle::new(&label, self.zone_key_capture),
                            )
                            .clicked()
                        {
                            self.zone_key_capture = true;
                        }
                    },
                );
            });
            self.settings.zone_monitors[index] = profile;
        });
    }

    fn draw_zone_canvas(
        &mut self,
        ui: &mut egui::Ui,
        monitor: &platform::MonitorDescriptor,
        profile: &mut ZoneMonitorLayout,
    ) {
        let columns = profile.columns as usize;
        let rows = profile.rows as usize;
        let aspect = (monitor.work_area[2] - monitor.work_area[0]).max(1) as f32
            / (monitor.work_area[3] - monitor.work_area[1]).max(1) as f32;
        let gap = self.settings.zone_gap as f32;
        {
            let max_width = ui.available_width().min(560.0).max(280.0);
            let width = max_width.min(390.0 * aspect);
            let height = width / aspect;
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
            let inner = rect.shrink(14.0);

            if response.drag_started() {
                if let Some(pointer) = response.interact_pointer_pos() {
                    let mut nearest: Option<(u8, f32)> = None;
                    if columns > 1 {
                        for index in 0..columns - 1 {
                            let split = profile.split_x[index] as f32;
                            let x = inner.left() + inner.width() * split / 100.0;
                            let distance = (pointer.x - x).abs();
                            if distance < 18.0 && nearest.is_none_or(|(_, best)| distance < best) {
                                nearest = Some((index as u8, distance));
                            }
                        }
                    }
                    if rows > 1 {
                        for index in 0..rows - 1 {
                            let split = profile.split_y[index] as f32;
                            let y = inner.top() + inner.height() * split / 100.0;
                            let distance = (pointer.y - y).abs();
                            let id = index as u8 + 2;
                            if distance < 18.0 && nearest.is_none_or(|(_, best)| distance < best) {
                                nearest = Some((id, distance));
                            }
                        }
                    }
                    self.zone_drag = nearest.map(|(id, _)| id);
                }
            }
            if response.dragged()
                && let (Some(pointer), Some(divider)) =
                    (response.interact_pointer_pos(), self.zone_drag)
            {
                if divider < 2 && columns > 1 {
                    let value = (((pointer.x - inner.left()) / inner.width()) * 100.0)
                        .round()
                        .clamp(10.0, if columns == 3 { 80.0 } else { 90.0 })
                        as u8;
                    if divider == 0 {
                        profile.split_x[0] = if columns == 3 {
                            value.min(profile.split_x[1].saturating_sub(10))
                        } else {
                            value
                        };
                    } else {
                        profile.split_x[1] = value.max(profile.split_x[0].saturating_add(10));
                    }
                } else if divider >= 2 && rows > 1 {
                    let index = divider - 2;
                    let value = (((pointer.y - inner.top()) / inner.height()) * 100.0)
                        .round()
                        .clamp(10.0, if rows == 3 { 80.0 } else { 90.0 })
                        as u8;
                    if index == 0 {
                        profile.split_y[0] = if rows == 3 {
                            value.min(profile.split_y[1].saturating_sub(10))
                        } else {
                            value
                        };
                    } else {
                        profile.split_y[1] = value.max(profile.split_y[0].saturating_add(10));
                    }
                }
            }
            if response.drag_stopped() {
                self.zone_drag = None;
            }

            let xs = zone_axis_edges(inner.left(), inner.width(), columns, &profile.split_x);
            let ys = zone_axis_edges(inner.top(), inner.height(), rows, &profile.split_y);
            if response.clicked() {
                if let Some(pointer) = response.interact_pointer_pos() {
                    let column = xs
                        .windows(2)
                        .position(|pair| pointer.x < pair[1])
                        .unwrap_or(columns - 1);
                    let row = ys
                        .windows(2)
                        .position(|pair| pointer.y < pair[1])
                        .unwrap_or(rows - 1);
                    self.zone_selected = row * columns + column;
                }
            }

            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, CornerRadius::same(6), palette().panel_dark);
            for row in 0..rows {
                for column in 0..columns {
                    let zone = egui::Rect::from_min_max(
                        egui::pos2(
                            xs[column] + if column == 0 { 0.0 } else { gap / 2.0 },
                            ys[row] + if row == 0 { 0.0 } else { gap / 2.0 },
                        ),
                        egui::pos2(
                            xs[column + 1]
                                - if column + 1 == columns {
                                    0.0
                                } else {
                                    gap / 2.0
                                },
                            ys[row + 1] - if row + 1 == rows { 0.0 } else { gap / 2.0 },
                        ),
                    );
                    let index = row * columns + column;
                    let active = index == self.zone_selected;
                    {
                        painter.rect_filled(
                            zone,
                            CornerRadius::same(4),
                            if active {
                                palette().selection
                            } else {
                                palette().panel
                            },
                        );
                    }
                    painter.rect_stroke(
                        zone,
                        CornerRadius::same(4),
                        Stroke::new(
                            2.0,
                            if active {
                                palette().amber
                            } else {
                                palette().edge
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    painter.text(
                        zone.center(),
                        Align2::CENTER_CENTER,
                        format!("{} {}", i18n::tr("ЗОНА"), index + 1),
                        FontId::monospace(16.0),
                        if active {
                            palette().amber
                        } else {
                            palette().text
                        },
                    );
                }
            }
            painter.rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(2.0, palette().edge),
                egui::StrokeKind::Inside,
            );

            if let Some(pointer) = response.hover_pos() {
                let near_vertical = xs
                    .iter()
                    .skip(1)
                    .take(columns.saturating_sub(1))
                    .any(|x| (pointer.x - *x).abs() < 12.0);
                let near_horizontal = ys
                    .iter()
                    .skip(1)
                    .take(rows.saturating_sub(1))
                    .any(|y| (pointer.y - *y).abs() < 12.0);
                ui.ctx()
                    .set_cursor_icon(match (near_vertical, near_horizontal) {
                        (true, true) => egui::CursorIcon::Move,
                        (true, false) => egui::CursorIcon::ResizeHorizontal,
                        (false, true) => egui::CursorIcon::ResizeVertical,
                        _ => egui::CursorIcon::Default,
                    });
            }
        }
    }

    fn aero_snap_page(&mut self, ui: &mut egui::Ui) {
        ui.columns(2, |columns| {
            panel(&mut columns[0], "МОНИТОРЫ", |ui| {
                if self.monitors.is_empty() {
                    ui.label(RichText::new(i18n::tr("МОНИТОРЫ НЕ НАЙДЕНЫ")).color(palette().muted));
                }
                for monitor in &self.monitors {
                    let width = monitor.work_area[2] - monitor.work_area[0];
                    let height = monitor.work_area[3] - monitor.work_area[1];
                    let selected = self.aero_monitor_id == monitor.id;
                    let title = format!(
                        "{}  ·  {}×{}",
                        i18n::tr(if monitor.primary {
                            "ОСНОВНОЙ"
                        } else {
                            "ДОПОЛНИТЕЛЬНЫЙ"
                        }),
                        width,
                        height,
                    );
                    if ui
                        .add_sized(
                            [ui.available_width(), 42.0],
                            egui::Button::new(RichText::new(title).monospace().color(
                                if selected {
                                    palette().amber
                                } else {
                                    palette().text
                                },
                            ))
                            .fill(if selected {
                                palette().panel_dark
                            } else {
                                palette().panel
                            })
                            .stroke(Stroke::new(
                                1.0,
                                if selected {
                                    palette().amber
                                } else {
                                    palette().edge
                                },
                            )),
                        )
                        .clicked()
                    {
                        self.aero_monitor_id = monitor.id.clone();
                        ui_sound::play(ui_sound::Effect::SubtleClick);
                        self.aero_marker_drag = None;
                        self.aero_marker_selected = None;
                    }
                    ui.add_space(4.0);
                }
            });
            panel(&mut columns[0], "SNAPAERO", |ui| {
                general_toggle(ui, "ИМИТИРОВАТЬ SNAPAERO", &mut self.settings.aero_snap);
                general_toggle(ui, "SMART AERO DIMENSIONS", &mut self.settings.smart_aero);
                ui.add_enabled_ui(self.settings.smart_aero, |ui| {
                    general_toggle(
                        ui,
                        "SMARTER AERO DIMENSIONS",
                        &mut self.settings.smarter_aero,
                    );
                });
                slider(
                    ui,
                    "ПОРОГ SNAPAERO",
                    &mut self.settings.aero_threshold,
                    0..=50,
                    " PX",
                );
            });

            let monitor = self
                .monitors
                .iter()
                .find(|monitor| monitor.id == self.aero_monitor_id)
                .cloned()
                .or_else(|| self.monitors.first().cloned())
                .unwrap_or_else(|| platform::MonitorDescriptor {
                    id: "DISPLAY1".into(),
                    label: "ОСНОВНОЙ · 1920×1080".into(),
                    bounds: [0, 0, 1920, 1080],
                    work_area: [0, 0, 1920, 1080],
                    primary: true,
                });
            self.settings.ensure_aero_monitor(&monitor.id);
            let profile_index = self
                .settings
                .aero_monitors
                .iter()
                .position(|profile| profile.monitor_id == monitor.id)
                .unwrap_or(0);
            let mut profile = self.settings.aero_monitors[profile_index].clone();
            let threshold = self.settings.aero_threshold;

            panel(&mut columns[1], "НАСТРОЙКА КРАЁВ", |ui| {
                self.draw_aero_canvas(ui, &monitor, &mut profile, threshold);
                slider(
                    ui,
                    "ЗАЗОР SNAPAERO",
                    &mut self.settings.aero_gap,
                    -32..=48,
                    " PX",
                );
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(i18n::tr("ПУСТОЙ МОНИТОР")).color(palette().text));
                        setting_help_icon(ui, "ПУСТОЙ МОНИТОР");
                    });
                    let mut selection_changed = false;
                    let response = egui::ComboBox::from_id_salt("aero-empty-behavior")
                        .width(ui.available_width())
                        .selected_text(i18n::tr(match self.settings.aero_empty_behavior.as_str() {
                            "WindowsHalf" => "ПОЛОВИНА ЭКРАНА",
                            "FullScreen" => "ВО ВЕСЬ ЭКРАН",
                            _ => "НЕ МЕНЯТЬ РАЗМЕР",
                        }))
                        .show_ui(ui, |ui| {
                            for (key, label) in [
                                ("NoOp", "НЕ МЕНЯТЬ РАЗМЕР"),
                                ("WindowsHalf", "ПОЛОВИНА ЭКРАНА"),
                                ("FullScreen", "ВО ВЕСЬ ЭКРАН"),
                            ] {
                                let response = ui.selectable_value(
                                    &mut self.settings.aero_empty_behavior,
                                    key.to_owned(),
                                    i18n::tr(label),
                                );
                                selection_changed |= response.changed();
                            }
                        });
                    if selection_changed || response.response.clicked() {
                        ui_sound::play(ui_sound::Effect::SubtleClick);
                    }
                });
            });
            self.settings.aero_monitors[profile_index] = profile;
        });
    }

    fn draw_aero_canvas(
        &mut self,
        ui: &mut egui::Ui,
        monitor: &platform::MonitorDescriptor,
        profile: &mut AeroMonitorLayout,
        threshold: u8,
    ) {
        normalize_aero_layout(profile);
        let work_width = (monitor.work_area[2] - monitor.work_area[0]).max(1) as f32;
        let work_height = (monitor.work_area[3] - monitor.work_area[1]).max(1) as f32;
        // Keep the preview in the monitor's real aspect ratio. Independent
        // width/height clamps made the drawn zones drift from the applied rect.
        let aspect = work_width / work_height;
        let width = ui
            .available_width()
            .min(700.0)
            .min(410.0 * aspect)
            .max(240.0);
        let height = width / aspect;
        let (canvas, response) =
            ui.allocate_exact_size(Vec2::new(width, height + 24.0), Sense::click_and_drag());
        let screen = canvas.shrink2(Vec2::new(18.0, 12.0));
        let threshold_x =
            (screen.width() * threshold as f32 / work_width).clamp(2.0, screen.width() * 0.2);
        let threshold_y =
            (screen.height() * threshold as f32 / work_height).clamp(2.0, screen.height() * 0.2);
        let threshold_frame = screen.shrink2(Vec2::new(threshold_x, threshold_y));
        let painter = ui.painter_at(canvas);
        painter.rect_filled(canvas, CornerRadius::same(7), palette().panel_dark);
        painter.rect_stroke(
            canvas,
            CornerRadius::same(7),
            Stroke::new(1.0, palette().edge),
            egui::StrokeKind::Inside,
        );
        painter.rect_filled(screen, CornerRadius::same(2), palette().panel);
        painter.rect_stroke(
            screen,
            CornerRadius::same(2),
            Stroke::new(2.0, palette().edge),
            egui::StrokeKind::Inside,
        );
        painter.rect_stroke(
            threshold_frame,
            CornerRadius::same(2),
            Stroke::new(1.0, palette().amber),
            egui::StrokeKind::Inside,
        );

        if let Some(pointer) = response.hover_pos() {
            let work = monitor.work_area;
            let point = aero::Point {
                x: work[0] + (((pointer.x - screen.left()) / screen.width()) * work_width) as i32,
                y: work[1] + (((pointer.y - screen.top()) / screen.height()) * work_height) as i32,
            };
            let bounds = aero::Rect {
                left: work[0],
                top: work[1],
                right: work[2],
                bottom: work[3],
            };
            if let Some(mut preview) = aero::compute_initial_rect(
                bounds,
                profile,
                point,
                threshold as i32,
                &self.settings.aero_empty_behavior,
            ) {
                if self.settings.aero_empty_behavior == "WindowsHalf"
                    && aero::is_empty_layout(profile)
                {
                    aero::set_empty_split(
                        &mut preview,
                        bounds,
                        self.settings.aero_horizontal,
                        self.settings.aero_vertical,
                    );
                }
                let map_x =
                    |x: i32| screen.left() + (x - work[0]) as f32 / work_width * screen.width();
                let map_y =
                    |y: i32| screen.top() + (y - work[1]) as f32 / work_height * screen.height();
                let preview_rect = aero::apply_gap(preview.rect, bounds, self.settings.aero_gap);
                let rect = egui::Rect::from_min_max(
                    egui::pos2(map_x(preview_rect.left), map_y(preview_rect.top)),
                    egui::pos2(map_x(preview_rect.right), map_y(preview_rect.bottom)),
                );
                painter.rect_filled(
                    rect,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(
                        palette().green.r(),
                        palette().green.g(),
                        palette().green.b(),
                        38,
                    ),
                );
                painter.rect_stroke(
                    rect,
                    CornerRadius::ZERO,
                    Stroke::new(2.0, palette().green),
                    egui::StrokeKind::Inside,
                );
            }
        }

        for (edge, values) in [
            (AeroEdge::MainX, &profile.main_x),
            (AeroEdge::MainY, &profile.main_y),
        ] {
            for (index, value) in values.iter().copied().enumerate() {
                let marker = AeroMarker { edge, index };
                let (a, b) = edge_marker_segment(screen, marker, value, threshold_x, threshold_y);
                let selected = self.aero_marker_selected == Some(marker);
                painter.line_segment(
                    [a, b],
                    Stroke::new(
                        if selected { 3.5 } else { 2.5 },
                        if selected {
                            palette().green
                        } else {
                            palette().amber
                        },
                    ),
                );
            }
        }

        for (edge, values) in [
            (AeroEdge::Top, &profile.top.dividers),
            (AeroEdge::Bottom, &profile.bottom.dividers),
            (AeroEdge::Left, &profile.left.dividers),
            (AeroEdge::Right, &profile.right.dividers),
        ] {
            for (index, value) in values.iter().copied().enumerate() {
                let percent = value as f32 / 100.0;
                let (a, b) = match edge {
                    AeroEdge::Top => {
                        let x = screen.left() + screen.width() * percent;
                        (
                            egui::pos2(x, screen.top()),
                            egui::pos2(x, screen.top() + threshold_y),
                        )
                    }
                    AeroEdge::Bottom => {
                        let x = screen.left() + screen.width() * percent;
                        (
                            egui::pos2(x, screen.bottom() - threshold_y),
                            egui::pos2(x, screen.bottom()),
                        )
                    }
                    AeroEdge::Left => {
                        let y = screen.top() + screen.height() * percent;
                        (
                            egui::pos2(screen.left(), y),
                            egui::pos2(screen.left() + threshold_x, y),
                        )
                    }
                    AeroEdge::Right => {
                        let y = screen.top() + screen.height() * percent;
                        (
                            egui::pos2(screen.right() - threshold_x, y),
                            egui::pos2(screen.right(), y),
                        )
                    }
                    AeroEdge::MainX | AeroEdge::MainY => unreachable!(),
                };
                let selected = self
                    .aero_marker_selected
                    .is_some_and(|marker| marker.edge == edge && marker.index == index);
                painter.line_segment(
                    [a, b],
                    Stroke::new(
                        if selected { 4.0 } else { 3.0 },
                        if selected {
                            palette().green
                        } else {
                            palette().amber
                        },
                    ),
                );
            }
        }

        if response.drag_started()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            if let Some((marker, distance)) =
                nearest_aero_marker(pointer, screen, profile, threshold_x, threshold_y)
                && distance <= 12.0
            {
                self.aero_marker_drag = Some(marker);
                self.aero_marker_selected = Some(marker);
            } else {
                self.aero_marker_drag = None;
            }
        }
        if response.dragged()
            && let (Some(pointer), Some(marker)) =
                (response.interact_pointer_pos(), self.aero_marker_drag)
        {
            let values = edge_dividers_mut(profile, marker.edge);
            if marker.index < values.len() {
                let coordinate = match marker.edge {
                    AeroEdge::Top | AeroEdge::Bottom | AeroEdge::MainX => {
                        (pointer.x - screen.left()) / screen.width()
                    }
                    AeroEdge::Left | AeroEdge::Right | AeroEdge::MainY => {
                        (pointer.y - screen.top()) / screen.height()
                    }
                };
                let minimum = if marker.index == 0 {
                    5
                } else {
                    values[marker.index - 1].saturating_add(4)
                };
                let maximum = if marker.index + 1 == values.len() {
                    95
                } else {
                    values[marker.index + 1].saturating_sub(4)
                };
                if minimum <= maximum {
                    values[marker.index] = (coordinate * 100.0)
                        .round()
                        .clamp(minimum as f32, maximum as f32)
                        as u8;
                    self.aero_marker_selected = Some(marker);
                }
            }
        }
        if response.drag_stopped() {
            self.aero_marker_drag = None;
        }
        if response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            if let Some((marker, distance)) =
                nearest_aero_marker(pointer, screen, profile, threshold_x, threshold_y)
                && distance <= 12.0
            {
                self.aero_marker_selected = Some(marker);
            } else if let Some(edge) = edge_at_pointer(pointer, screen, threshold_x, threshold_y) {
                let coordinate = match edge {
                    AeroEdge::Top | AeroEdge::Bottom | AeroEdge::MainX => {
                        (pointer.x - screen.left()) / screen.width()
                    }
                    AeroEdge::Left | AeroEdge::Right | AeroEdge::MainY => {
                        (pointer.y - screen.top()) / screen.height()
                    }
                };
                let values = edge_dividers_mut(profile, edge);
                let value = (coordinate * 100.0).round().clamp(5.0, 95.0) as u8;
                if values.len() < 16 && !values.iter().any(|current| current.abs_diff(value) < 4) {
                    values.push(value);
                    values.sort_unstable();
                    self.aero_marker_selected = Some(AeroMarker {
                        edge,
                        index: values
                            .iter()
                            .position(|current| *current == value)
                            .unwrap_or(0),
                    });
                }
            } else if screen.contains(pointer) {
                let coordinate = ((pointer.y - screen.top()) / screen.height() * 100.0)
                    .round()
                    .clamp(5.0, 95.0) as u8;
                if profile.main_y.len() < 16
                    && !profile
                        .main_y
                        .iter()
                        .any(|current| current.abs_diff(coordinate) < 4)
                {
                    profile.main_y.push(coordinate);
                    profile.main_y.sort_unstable();
                    self.aero_marker_selected = Some(AeroMarker {
                        edge: AeroEdge::MainY,
                        index: profile
                            .main_y
                            .iter()
                            .position(|v| *v == coordinate)
                            .unwrap_or(0),
                    });
                }
            }
        }
        if ui.input(|input| input.pointer.button_clicked(egui::PointerButton::Middle))
            && let Some(pointer) = ui.input(|input| input.pointer.latest_pos())
            && response.rect.contains(pointer)
            && screen.contains(pointer)
        {
            let value = ((pointer.x - screen.left()) / screen.width() * 100.0)
                .round()
                .clamp(5.0, 95.0) as u8;
            if profile.main_x.len() < 16
                && !profile
                    .main_x
                    .iter()
                    .any(|current| current.abs_diff(value) < 4)
            {
                profile.main_x.push(value);
                profile.main_x.sort_unstable();
                self.aero_marker_selected = Some(AeroMarker {
                    edge: AeroEdge::MainX,
                    index: profile.main_x.iter().position(|v| *v == value).unwrap_or(0),
                });
            }
        }
        if response.secondary_clicked()
            && let Some(pointer) = response.interact_pointer_pos()
            && let Some((marker, distance)) =
                nearest_aero_marker(pointer, screen, profile, threshold_x, threshold_y)
            && distance <= 12.0
        {
            let values = edge_dividers_mut(profile, marker.edge);
            if marker.index < values.len() {
                values.remove(marker.index);
            }
            self.aero_marker_selected = None;
            self.aero_marker_drag = None;
        }
        if response.hovered() && ui.input(|input| input.key_pressed(egui::Key::Delete)) {
            if let Some(marker) = self.aero_marker_selected.take() {
                let values = edge_dividers_mut(profile, marker.edge);
                if marker.index < values.len() {
                    values.remove(marker.index);
                }
            }
        }
        if let Some(pointer) = response.hover_pos() {
            if let Some((marker, distance)) =
                nearest_aero_marker(pointer, screen, profile, threshold_x, threshold_y)
                && distance <= 12.0
            {
                ui.ctx().set_cursor_icon(match marker.edge {
                    AeroEdge::Top | AeroEdge::Bottom | AeroEdge::MainX => {
                        egui::CursorIcon::ResizeHorizontal
                    }
                    AeroEdge::Left | AeroEdge::Right | AeroEdge::MainY => {
                        egui::CursorIcon::ResizeVertical
                    }
                });
            } else if edge_at_pointer(pointer, screen, threshold_x, threshold_y).is_some()
                || screen.contains(pointer)
            {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
        }
    }
}

fn normalize_aero_markers(values: &mut Vec<u8>) {
    let mut sorted: Vec<u8> = values.iter().map(|value| (*value).clamp(5, 95)).collect();
    sorted.sort_unstable();
    let mut normalized = Vec::with_capacity(sorted.len().min(16));
    for value in sorted {
        if normalized
            .last()
            .is_some_and(|last| value.saturating_sub(*last) < 4)
        {
            continue;
        }
        if normalized.len() == 16 {
            break;
        }
        normalized.push(value);
    }
    *values = normalized;
}

fn normalize_aero_layout(profile: &mut AeroMonitorLayout) {
    normalize_aero_markers(&mut profile.main_x);
    normalize_aero_markers(&mut profile.main_y);
    normalize_aero_markers(&mut profile.top.dividers);
    normalize_aero_markers(&mut profile.bottom.dividers);
    normalize_aero_markers(&mut profile.left.dividers);
    normalize_aero_markers(&mut profile.right.dividers);
}

fn edge_dividers(profile: &AeroMonitorLayout, edge: AeroEdge) -> &[u8] {
    match edge {
        AeroEdge::Top => &profile.top.dividers,
        AeroEdge::Bottom => &profile.bottom.dividers,
        AeroEdge::Left => &profile.left.dividers,
        AeroEdge::Right => &profile.right.dividers,
        AeroEdge::MainX => &profile.main_x,
        AeroEdge::MainY => &profile.main_y,
    }
}

fn edge_dividers_mut(profile: &mut AeroMonitorLayout, edge: AeroEdge) -> &mut Vec<u8> {
    match edge {
        AeroEdge::Top => &mut profile.top.dividers,
        AeroEdge::Bottom => &mut profile.bottom.dividers,
        AeroEdge::Left => &mut profile.left.dividers,
        AeroEdge::Right => &mut profile.right.dividers,
        AeroEdge::MainX => &mut profile.main_x,
        AeroEdge::MainY => &mut profile.main_y,
    }
}

fn edge_marker_segment(
    screen: egui::Rect,
    marker: AeroMarker,
    value: u8,
    threshold_x: f32,
    threshold_y: f32,
) -> (egui::Pos2, egui::Pos2) {
    let percent = value as f32 / 100.0;
    match marker.edge {
        AeroEdge::Top => {
            let x = screen.left() + screen.width() * percent;
            (
                egui::pos2(x, screen.top()),
                egui::pos2(x, screen.top() + threshold_y),
            )
        }
        AeroEdge::Bottom => {
            let x = screen.left() + screen.width() * percent;
            (
                egui::pos2(x, screen.bottom() - threshold_y),
                egui::pos2(x, screen.bottom()),
            )
        }
        AeroEdge::Left => {
            let y = screen.top() + screen.height() * percent;
            (
                egui::pos2(screen.left(), y),
                egui::pos2(screen.left() + threshold_x, y),
            )
        }
        AeroEdge::Right => {
            let y = screen.top() + screen.height() * percent;
            (
                egui::pos2(screen.right() - threshold_x, y),
                egui::pos2(screen.right(), y),
            )
        }
        AeroEdge::MainX => {
            let x = screen.left() + screen.width() * percent;
            (egui::pos2(x, screen.top()), egui::pos2(x, screen.bottom()))
        }
        AeroEdge::MainY => {
            let y = screen.top() + screen.height() * percent;
            (egui::pos2(screen.left(), y), egui::pos2(screen.right(), y))
        }
    }
}

fn point_segment_distance(point: egui::Pos2, start: egui::Pos2, end: egui::Pos2) -> f32 {
    let segment = end - start;
    let length_squared = segment.length_sq();
    if length_squared <= f32::EPSILON {
        return point.distance(start);
    }
    let along = ((point - start).dot(segment) / length_squared).clamp(0.0, 1.0);
    point.distance(start + segment * along)
}

fn nearest_aero_marker(
    pointer: egui::Pos2,
    screen: egui::Rect,
    profile: &AeroMonitorLayout,
    threshold_x: f32,
    threshold_y: f32,
) -> Option<(AeroMarker, f32)> {
    let mut nearest = None;
    for edge in [
        AeroEdge::Top,
        AeroEdge::Bottom,
        AeroEdge::Left,
        AeroEdge::Right,
        AeroEdge::MainX,
        AeroEdge::MainY,
    ] {
        for (index, value) in edge_dividers(profile, edge).iter().copied().enumerate() {
            let marker = AeroMarker { edge, index };
            let (start, end) = edge_marker_segment(screen, marker, value, threshold_x, threshold_y);
            let distance = point_segment_distance(pointer, start, end);
            if nearest.is_none_or(|(_, best): (AeroMarker, f32)| distance < best) {
                nearest = Some((marker, distance));
            }
        }
    }
    nearest
}

fn edge_at_pointer(
    pointer: egui::Pos2,
    screen: egui::Rect,
    threshold_x: f32,
    threshold_y: f32,
) -> Option<AeroEdge> {
    let candidates = [
        (
            AeroEdge::Top,
            (pointer.y - screen.top()).abs(),
            threshold_y + 5.0,
        ),
        (
            AeroEdge::Bottom,
            (pointer.y - screen.bottom()).abs(),
            threshold_y + 5.0,
        ),
        (
            AeroEdge::Left,
            (pointer.x - screen.left()).abs(),
            threshold_x + 5.0,
        ),
        (
            AeroEdge::Right,
            (pointer.x - screen.right()).abs(),
            threshold_x + 5.0,
        ),
    ];
    candidates
        .iter()
        .filter(|(_, distance, limit)| distance <= limit)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(edge, _, _)| *edge)
}
fn zone_axis_edges(origin: f32, extent: f32, count: usize, splits: &[u8; 2]) -> Vec<f32> {
    let mut edges = Vec::with_capacity(count + 1);
    edges.push(origin);
    if count > 1 {
        for index in 0..count - 1 {
            let split = splits[index] as f32 / 100.0;
            edges.push(origin + extent * split);
        }
    }
    edges.push(origin + extent);
    edges
}

fn is_rustsnap_profile(ini: &ini::Ini) -> bool {
    const GENERAL_KEYS: &[&str] = &[
        "AutoStart",
        "MinimizeToTray",
        "TrayIcon",
        "RunAsAdmin",
        "AutoFocus",
        "Aero",
        "MDI",
        "SnapEnabled",
        "SnapWithShift",
        "SmartAero",
        "PageOrder",
        "CenterZonePercent",
        "Language",
        "Enabled",
    ];
    const PROFILE_SECTIONS: &[&str] = &[
        "Advanced",
        "Behavior",
        "Input",
        "Zones",
        "Rules",
        "Hotkeys",
        "AeroSnap",
        "MouseBindings",
    ];
    let Some(general) = ini.section(Some("General")) else {
        return false;
    };
    let known_keys = GENERAL_KEYS
        .iter()
        .filter(|key| general.contains_key(**key))
        .count();
    known_keys >= 4
        && PROFILE_SECTIONS
            .iter()
            .any(|section| ini.section(Some(*section)).is_some())
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct OpenFileNameW {
    l_struct_size: u32,
    hwnd_owner: *mut std::ffi::c_void,
    h_instance: *mut std::ffi::c_void,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: isize,
    lpfn_hook: *mut std::ffi::c_void,
    lp_template_name: *const u16,
    pv_reserved: *mut std::ffi::c_void,
    dw_reserved: u32,
    flags_ex: u32,
}

fn choose_ini_file() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStringExt;

        #[link(name = "comdlg32")]
        unsafe extern "system" {
            fn GetOpenFileNameW(open_file_name: *mut OpenFileNameW) -> i32;
        }
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetActiveWindow() -> *mut std::ffi::c_void;
        }

        fn wide(value: &str) -> Vec<u16> {
            value.encode_utf16().chain(Some(0)).collect()
        }

        let title = wide(i18n::tr("ВЫБЕРИТЕ ФАЙЛ INI"));
        let filter = wide(&format!("{}\0*.ini\0\0", i18n::tr("INI-ФАЙЛЫ (*.INI)")));
        let default_extension = wide("ini");
        let mut file_buffer = vec![0u16; 32_768];
        let mut dialog = OpenFileNameW {
            l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
            hwnd_owner: unsafe { GetActiveWindow() },
            h_instance: std::ptr::null_mut(),
            lpstr_filter: filter.as_ptr(),
            lpstr_custom_filter: std::ptr::null_mut(),
            n_max_cust_filter: 0,
            n_filter_index: 1,
            lpstr_file: file_buffer.as_mut_ptr(),
            n_max_file: file_buffer.len() as u32,
            lpstr_file_title: std::ptr::null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: std::ptr::null(),
            lpstr_title: title.as_ptr(),
            flags: 0x0088_180C,
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: default_extension.as_ptr(),
            l_cust_data: 0,
            lpfn_hook: std::ptr::null_mut(),
            lp_template_name: std::ptr::null(),
            pv_reserved: std::ptr::null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };
        let accepted = unsafe { GetOpenFileNameW(&mut dialog) } != 0;
        if accepted {
            let len = file_buffer
                .iter()
                .position(|unit| *unit == 0)
                .unwrap_or(file_buffer.len());
            if len > 0 {
                return Some(std::path::PathBuf::from(std::ffi::OsString::from_wide(
                    &file_buffer[..len],
                )));
            }
        }
    }
    None
}

fn advanced_page(
    ui: &mut egui::Ui,
    s: &mut Settings,
    test_window: &mut bool,
    topmost_count: usize,
    import_path: &mut String,
    import_confirm: &mut bool,
    notice: &mut String,
    error: &mut String,
) {
    panel(ui, "МЕТРИКИ И ФИЗИКА", |ui| {
        ui.columns(2, |columns| {
            slider(
                &mut columns[0],
                "ЦЕНТР X",
                &mut s.center_zone_percent,
                0..=100,
                "%",
            );
            slider(
                &mut columns[0],
                "ЦЕНТР Y",
                &mut s.center_zone_percent_y,
                0..=100,
                "%",
            );
            slider(
                &mut columns[0],
                "ПРИЛИПАНИЕ К ЭКРАНУ",
                &mut s.screen_snap_threshold,
                0..=100,
                " px",
            );
            slider(
                &mut columns[0],
                "ПРИЛИПАНИЕ К ПРИЛОЖЕНИЯМ",
                &mut s.window_snap_threshold,
                0..=100,
                " px",
            );
            slider(
                &mut columns[0],
                "ПОРОГ SNAPAERO",
                &mut s.aero_threshold,
                0..=50,
                " px",
            );
            slider(
                &mut columns[0],
                "ЗАЗОР МЕЖДУ ПРИЛОЖЕНИЯМИ",
                &mut s.window_snap_gap,
                0..=64,
                " px",
            );
            slider(
                &mut columns[1],
                "ПРОЗРАЧНОСТЬ ПРИ ДРАГЕ",
                &mut s.drag_opacity,
                0..=100,
                "%",
            );
            slider(
                &mut columns[1],
                "ЧАСТОТА ОБНОВЛЕНИЯ ОКОН",
                &mut s.resize_timer,
                0..=144,
                " Hz",
            );
            if columns[1]
                .add(ButtonStyle::new("ТЕСТОВОЕ ОКНО", false))
                .clicked()
            {
                *test_window = true;
            }
        });
    });
    ui.columns(2, |columns| {
        panel(
            &mut columns[0],
            "РАСШИРЕННОЕ ПОВЕДЕНИЕ",
            |ui| {
                toggle(
                    ui,
                    "АВТОМАКСИМИЗАЦИЯ ПО РАЗМЕРУ ЭКРАНА",
                    &mut s.maximize_when_fitting,
                );
                toggle(ui, "ВЕРХНИЙ КРАЙ: МАКСИМИЗАЦИЯ", &mut s.aero_top_maximize);
                toggle(ui, "SHIFT: 2X SNAPAERO", &mut s.aero_shift_double);
                toggle(
                    ui,
                    "ВОССТАНОВЛЕНИЕ КЛИКОМ ПО ЗАГОЛОВКУ",
                    &mut s.restore_title_click,
                );
                toggle(ui, "ПРИЗРАЧНЫЙ РЕСАЙЗ", &mut s.ghost_resize);
                toggle(
                    ui,
                    "РАБОТАТЬ В ПОЛНОЭКРАННЫХ ОКНАХ",
                    &mut s.enable_fullscreen,
                );
                toggle(ui, "ОТКЛЮЧАТЬСЯ НА MAXIMIZED", &mut s.disable_maximized);
                ui.add_space(6.0);
                slider(
                    ui,
                    "ПОЛОВИНА SNAPAERO X",
                    &mut s.aero_horizontal,
                    1..=99,
                    "%",
                );
                slider(ui, "ПОЛОВИНА SNAPAERO Y", &mut s.aero_vertical, 1..=99, "%");
            },
        );
        panel(&mut columns[1], "СОСТОЯНИЕ ЯДРА", |ui| {
            let hook_status = platform::status();
            let hook_ready = hook_status.contains("РАБОТАЕТ") || hook_status.contains("ПАУЗА");
            let health_color = if hook_ready {
                palette().green
            } else {
                palette().red
            };
            let hook_status_key = if hook_status.contains("РАБОТАЕТ") {
                "ГЛОБАЛЬНЫЙ ХУК: РАБОТАЕТ · ЖЕСТЫ ВКЛЮЧЕНЫ"
            } else if hook_status.contains("ПАУЗА") {
                "ХУК НА ПАУЗЕ"
            } else if hook_status.contains("НЕ ЗАПУЩЕН") {
                "ХУК НЕ ЗАПУЩЕН"
            } else {
                "ЗАПУСК ХУКА…"
            };
            ui.columns(2, |status| {
                status[0].label(
                    RichText::new(format!(
                        "● WH_MOUSE_LL · {}",
                        i18n::tr(if hook_ready {
                            "ГОТОВО"
                        } else {
                            "ОШИБКА"
                        })
                    ))
                    .color(health_color),
                );
                status[1].label(
                    RichText::new(format!(
                        "● WH_KEYBOARD_LL · {}",
                        i18n::tr(if hook_ready {
                            "ГОТОВО"
                        } else {
                            "ОШИБКА"
                        })
                    ))
                    .color(health_color),
                );
                status[0].label(
                    RichText::new(format!(
                        "● WINEVENT · {}",
                        i18n::tr(if s.notify_win_event {
                            "ВКЛ"
                        } else {
                            "ВЫКЛ"
                        })
                    ))
                    .color(if s.notify_win_event {
                        palette().green
                    } else {
                        palette().muted
                    }),
                );
            });
            ui.label(RichText::new(i18n::tr(hook_status_key)).color(health_color));
            if let Some(error_detail) = hook_status.strip_prefix("ХУК НЕ ЗАПУЩЕН: ") {
                ui.label(
                    RichText::new(error_detail)
                        .size(10.0)
                        .color(palette().muted),
                );
            }
            if s.topmost_indicator {
                ui.label(
                    RichText::new(format!(
                        "{}: {}",
                        i18n::tr("ОКОН ПОВЕРХ ВСЕХ"),
                        topmost_count
                    ))
                    .color(palette().amber),
                );
            }
            toggle(ui, "ИНДИКАТОР TOPMOST-ОКОН", &mut s.topmost_indicator);
            toggle(ui, "WATCHDOG ХУКОВ", &mut s.watchdog_hooks);
            toggle(ui, "WIN EVENT ДЛЯ ACCESSIBILITY", &mut s.notify_win_event);
            toggle(ui, "РАЗРЕШИТЬ НЕСКОЛЬКО ЭКЗЕМПЛЯРОВ", &mut s.multi_instance);
            ui.label(
                RichText::new(i18n::tr("ЭКЗЕМПЛЯРЫ ПРИМЕНЯТСЯ ПОСЛЕ ПЕРЕЗАПУСКА"))
                    .size(10.0)
                    .color(palette().muted),
            );
            if ui
                .add(ButtonStyle::new("ПЕРЕЗАПУСТИТЬ ХУКИ", false))
                .clicked()
            {
                platform::restart_hooks();
            }
        });
        panel(
            &mut columns[1],
            "КОНФИГ И ДИАГНОСТИКА",
            |ui| {
                if ui.add(ButtonStyle::new("ОТКРЫТЬ INI", false)).clicked() {
                    let path = Settings::path();
                    if let Err(save_error) = s.save(&path) {
                        *notice = String::new();
                        *error = format!("{}: {save_error}", i18n::tr("ОШИБКА СОХРАНЕНИЯ"));
                    } else {
                        error.clear();
                        open_config(&path);
                    }
                }
                if ui.add(ButtonStyle::new("ПАПКА КОНФИГА", false)).clicked()
                    && let Some(parent) = Settings::path().parent()
                {
                    open_config(parent);
                }
                if ui
                    .add(ButtonStyle::new("ЭКСПОРТ ПРОФИЛЯ И ОТЧЁТА", false))
                    .clicked()
                {
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis();
                    let path =
                        Settings::path().with_file_name(format!("rustsnap-profile-{stamp}.ini"));
                    let report =
                        Settings::path().with_file_name(format!("rustsnap-report-{stamp}.txt"));
                    match s.save(&path) {
                        Ok(()) => {
                            let contents = format!(
                                "{APP_DISPLAY_TITLE}\n{}\nMonitors: {}\n",
                                platform::status(),
                                platform::monitors().len()
                            );
                            match std::fs::write(&report, contents) {
                                Ok(()) => {
                                    *notice = i18n::tr("ПРОФИЛЬ И ОТЧЁТ ЭКСПОРТИРОВАНЫ").to_owned();
                                    error.clear();
                                }
                                Err(write_error) => {
                                    *notice = String::new();
                                    *error = format!(
                                        "{}: {write_error}",
                                        i18n::tr("ОШИБКА ЗАПИСИ ОТЧЁТА")
                                    );
                                }
                            }
                        }
                        Err(save_error) => {
                            *notice = String::new();
                            *error = format!("{}: {save_error}", i18n::tr("ОШИБКА СОХРАНЕНИЯ"));
                        }
                    }
                }
                ui.add_space(6.0);
                ui.label(i18n::tr("ИМПОРТ ALTSNAP · ФАЙЛ INI"));
                ui.horizontal(|ui| {
                    let gap = ui.spacing().item_spacing.x;
                    let button_width = 112.0;
                    let field_width = (ui.available_width() - button_width - gap).max(120.0);
                    if ui
                        .add_sized(
                            [field_width, 34.0],
                            egui::TextEdit::singleline(import_path)
                                .hint_text(i18n::tr("ФАЙЛ НЕ ВЫБРАН")),
                        )
                        .changed()
                    {
                        *import_confirm = false;
                    }
                    if ui
                        .add_sized([button_width, 34.0], ButtonStyle::new("ВЫБРАТЬ INI", false))
                        .clicked()
                    {
                        if let Some(path) = choose_ini_file() {
                            *import_path = path.to_string_lossy().into_owned();
                            *import_confirm = false;
                        }
                    }
                });
                if !*import_confirm {
                    if ui
                        .add_enabled(
                            !import_path.trim().is_empty(),
                            ButtonStyle::new("ИМПОРТ ALTSNAP", false),
                        )
                        .clicked()
                    {
                        *import_confirm = true;
                    }
                } else {
                    ui.label(i18n::tr("ИМПОРТ ЗАМЕНИТ НАСТРОЙКИ. ПРОДОЛЖИТЬ?"));
                    ui.horizontal_wrapped(|ui| {
                        if ui.add(ButtonStyle::new("ПОДТВЕРДИТЬ", false)).clicked() {
                            let path = std::path::Path::new(import_path.trim());
                            match ini::Ini::load_from_file(path) {
                                Ok(parsed) if is_rustsnap_profile(&parsed) => {
                                    let mut imported = Settings::load(path);
                                    imported.auto_start = s.auto_start;
                                    imported.run_as_admin = s.run_as_admin;
                                    imported.language = s.language.clone();
                                    normalize_scope_settings(&mut imported);
                                    if imported.minimize_to_tray && !imported.show_tray_icon {
                                        imported.minimize_to_tray = false;
                                    }
                                    let current_path = Settings::path();
                                    let backup_stamp = std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .unwrap_or_default()
                                        .as_millis();
                                    let backup_path = current_path.with_file_name(format!(
                                        "rustsnap-before-import-{backup_stamp}.ini"
                                    ));
                                    let backup_result = s.save(&current_path).and_then(|_| {
                                        std::fs::copy(&current_path, &backup_path)
                                            .map(|_| ())
                                            .map_err(|copy_error| copy_error.to_string())
                                    });
                                    match backup_result {
                                        Ok(()) => {
                                            *s = imported;
                                            *notice = i18n::tr("ИМПОРТ ЗАВЕРШЁН").to_owned();
                                            error.clear();
                                        }
                                        Err(backup_error) => {
                                            *notice = String::new();
                                            *error = format!(
                                                "{}: {backup_error}",
                                                i18n::tr("НЕ УДАЛОСЬ СОЗДАТЬ РЕЗЕРВНУЮ КОПИЮ")
                                            );
                                        }
                                    }
                                }
                                _ => {
                                    *notice = String::new();
                                    *error = i18n::tr("ЭТО НЕ ПРОФИЛЬ RUSTSNAP").to_owned();
                                }
                            }
                            *import_confirm = false;
                        }
                        if ui.add(ButtonStyle::new("ОТМЕНА", false)).clicked() {
                            *import_confirm = false;
                        }
                    });
                }
                if !notice.is_empty() {
                    ui.label(RichText::new(notice.as_str()).color(palette().muted));
                }
                if !error.is_empty() {
                    ui.label(RichText::new(error.as_str()).color(palette().red));
                }
            },
        );
    });
}

fn normalize_scope_settings(settings: &mut Settings) {
    if settings.opacity_scope != "Window" {
        settings.opacity_scope = "Window".into();
    }
    if settings.volume_scope != "System" {
        settings.volume_scope = "System".into();
    }
}

fn append_system_font(
    fonts: &mut FontDefinitions,
    fonts_dir: &std::path::Path,
    name: &str,
    file_name: &str,
    index: u32,
) -> bool {
    let Ok(font_bytes) = std::fs::read(fonts_dir.join(file_name)) else {
        return false;
    };
    let mut font = FontData::from_owned(font_bytes);
    font.index = index;
    fonts
        .font_data
        .insert(name.to_owned(), std::sync::Arc::new(font));
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        if let Some(fallbacks) = fonts.families.get_mut(&family) {
            fallbacks.push(name.to_owned());
        }
    }
    true
}

fn append_first_system_font(
    fonts: &mut FontDefinitions,
    fonts_dir: &std::path::Path,
    name: &str,
    candidates: &[(&str, u32)],
) -> bool {
    for &(file_name, index) in candidates {
        if append_system_font(fonts, fonts_dir, name, file_name, index) {
            return true;
        }
    }
    false
}

fn apply_theme(ctx: &egui::Context, language: &str, theme_setting: &str) {
    let theme = AppTheme::from_setting(theme_setting);
    ACTIVE_THEME.store(theme as u8, Ordering::Relaxed);
    i18n::set_language(language);
    let egui_theme = if theme == AppTheme::Light {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    };
    ctx.set_theme(egui_theme);
    let mut fonts = FontDefinitions::default();
    let windir = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    let fonts_dir = std::path::PathBuf::from(windir).join("Fonts");
    let has_arial_unicode = append_first_system_font(
        &mut fonts,
        &fonts_dir,
        "rustsnap_unicode_fallback",
        &[("ARIALUNI.ttf", 0)],
    );
    if !has_arial_unicode {
        append_first_system_font(
            &mut fonts,
            &fonts_dir,
            "rustsnap_cjk_sc",
            &[("msyh.ttc", 0), ("msyh.ttf", 0), ("simsun.ttc", 0)],
        );
        append_first_system_font(
            &mut fonts,
            &fonts_dir,
            "rustsnap_cjk_jp",
            &[
                ("YuGothR.ttc", 0),
                ("YuGothM.ttc", 0),
                ("YuGothB.ttc", 0),
                ("meiryo.ttc", 0),
                ("msgothic.ttc", 0),
            ],
        );
        append_first_system_font(
            &mut fonts,
            &fonts_dir,
            "rustsnap_cjk_kr",
            &[("malgun.ttf", 0), ("malgunbd.ttf", 0)],
        );
        append_first_system_font(
            &mut fonts,
            &fonts_dir,
            "rustsnap_indic",
            &[("Nirmala.ttc", 0), ("Nirmala.ttf", 0), ("mangal.ttf", 0)],
        );
        append_first_system_font(
            &mut fonts,
            &fonts_dir,
            "rustsnap_arabic_thai",
            &[
                ("tahoma.ttf", 0),
                ("segoeui.ttf", 0),
                ("leelawad.ttf", 0),
                ("LeelawUI.ttf", 0),
            ],
        );
    }
    ctx.set_fonts(fonts);
    let mut style = (*ctx.style_of(egui_theme)).clone();
    style.visuals.dark_mode = palette().dark_mode;
    style.interaction.selectable_labels = false;
    style.visuals.panel_fill = palette().bg;
    style.visuals.window_fill = palette().panel;
    style.visuals.extreme_bg_color = palette().panel_dark;
    style.visuals.override_text_color = Some(palette().text);
    style.visuals.selection.bg_fill = palette().selection;
    style.visuals.selection.stroke = Stroke::new(1.0, palette().amber);
    style.visuals.widgets.inactive.bg_fill = palette().panel;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette().edge);
    style.visuals.widgets.hovered.bg_fill = palette().hover;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette().amber);
    style.visuals.widgets.active.bg_fill = palette().panel_dark;
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, palette().green);
    style.visuals.widgets.noninteractive.bg_fill = palette().panel;
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette().text);
    style.spacing.item_spacing = Vec2::splat(PANEL_GAP);
    style.spacing.button_padding = Vec2::new(10.0, 6.0);
    style.text_styles.insert(
        egui::TextStyle::Body,
        FontId::new(16.0, FontFamily::Monospace),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        FontId::new(15.0, FontFamily::Monospace),
    );
    style.text_styles.insert(
        egui::TextStyle::Heading,
        FontId::new(19.0, FontFamily::Monospace),
    );
    ctx.set_style_of(egui_theme, style);
}

fn panel_help_key(title: &str) -> Option<&'static str> {
    match title {
        "ПОВЕДЕНИЕ" => {
            Some("Здесь задаются общие правила активации окон, поддержки MDI и обработки размера.")
        }
        "SNAPAERO" => Some("ПОДСКАЗКА SNAPAERO"),
        "АВТОЗАПУСК" => Some(
            "Здесь выбирается запуск RustSnap вместе с Windows и поведение значка в системном трее.",
        ),
        "ЯЗЫК" => Some("Выбери язык подписей, настроек и подсказок интерфейса."),
        "СОСТОЯНИЕ ЯДРА" => Some(
            "Показывает, запущен ли глобальный перехват ввода и может ли RustSnap управлять окнами.",
        ),
        "МЕТРИКИ И ФИЗИКА" => Some(
            "Настройки порогов притягивания, размера центральной зоны, прозрачности и скорости обновления.",
        ),
        "РАСШИРЕННОЕ ПОВЕДЕНИЕ" => Some(
            "Дополнительные правила SNAPAERO, максимизации, восстановления и изменения размера окон.",
        ),
        "КОНФИГ И ДИАГНОСТИКА" => Some(
            "Открывай конфигурацию, импортируй INI профиль и сохраняй копию настроек с диагностикой.",
        ),
        "ПРИЛИПАНИЕ" => Some("ПОДСКАЗКА ПРИЛИПАНИЯ"),
        "РЕСАЙЗ ИЗ ЦЕНТРА" => Some("ПОДСКАЗКА РЕСАЙЗА ИЗ ЦЕНТРА"),
        "МОНИТОРЫ" => Some("ПОДСКАЗКА МОНИТОРОВ"),
        "МАКЕТ ЗОН" => Some("ПОДСКАЗКА SNAPZONE"),
        "НАСТРОЙКА КРАЁВ" => Some(
            "Клик внутри поля добавляет главную линию, средняя кнопка — линию другой оси; отметки у краёв можно двигать, правый клик удаляет отметку.",
        ),
        "КОНТЕКСТЫ НАЗНАЧЕНИЙ" => Some(
            "Основной контекст работает с Alt; альтернативный — с Alt и выбранным модификатором. Для заголовка окна можно разрешить работу с Alt и без него.",
        ),
        "НАЗНАЧЕНИЯ ВВОДА" => Some(
            "Каждый ряд связывает вход мыши с действием. Контекст сверху задаёт, когда эти назначения активны.",
        ),
        "ПОВЕДЕНИЕ И БЕЗОПАСНОСТЬ" => Some("ПОДСКАЗКА ПОВЕДЕНИЯ МЫШИ"),
        "КЛАВИШИ АКТИВАЦИИ" => Some("ПОДСКАЗКА КЛАВИШ АКТИВАЦИИ"),
        "КЛАВИАТУРНОЕ ПОВЕДЕНИЕ" => Some("ПОДСКАЗКА КЛАВИАТУРЫ"),
        "ГОРЯЧИЕ КЛАВИШИ" => Some(
            "Нажми «Записать сочетание» и введи комбинацию; Esc отменяет запись, дубликаты запрещены. Выбери действие и включи «Окно под указателем», чтобы направлять его окну под мышью; если флажок снят — активному окну. «Очистить» удаляет сочетание, × удаляет строку.",
        ),
        "SNAPAERO · КЛАВИШИ РАСШИРЕНИЯ" => {
            Some("ПОДСКАЗКА КЛАВИШ РАСШИРЕНИЯ SNAPAERO")
        }
        _ => None,
    }
}

fn panel(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    let output = Frame::new()
        .fill(palette().panel)
        .stroke(Stroke::new(1.0, palette().edge))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            if !title.is_empty() {
                let width = ui.available_width();
                ui.allocate_ui_with_layout(
                    Vec2::new(width, 22.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new(i18n::tr(title))
                                .size(17.0)
                                .strong()
                                .color(palette().text),
                        );
                        if let Some(help_key) = panel_help_key(title) {
                            help_icon(ui, i18n::tr(help_key));
                        }
                    },
                );
                ui.add_space(2.0);
                let (divider, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().hline(
                    divider.x_range(),
                    divider.center().y,
                    Stroke::new(1.0, palette().edge),
                );
                ui.add_space(3.0);
            }
            add_contents(ui);
        });
    draw_rivets(ui, output.response.rect);
}

fn draw_rivets(ui: &egui::Ui, rect: egui::Rect) {
    for pos in [
        rect.left_top() + Vec2::new(7.0, 7.0),
        rect.right_top() + Vec2::new(-7.0, 7.0),
        rect.left_bottom() + Vec2::new(7.0, -7.0),
        rect.right_bottom() + Vec2::new(-7.0, -7.0),
    ] {
        ui.painter().circle_filled(pos, 3.2, palette().panel_dark);
        ui.painter()
            .circle_stroke(pos, 2.7, Stroke::new(1.0, palette().edge));
        ui.painter().line_segment(
            [pos + Vec2::new(-1.6, 1.5), pos + Vec2::new(1.4, -1.5)],
            Stroke::new(0.8, palette().muted),
        );
    }
}

#[derive(Clone, Copy)]
enum HeaderIcon {
    Theme,
    About,
    Boosty,
    Coffee,
    Github,
    Minimize,
    Close,
}

fn header_icon_button(
    ui: &mut egui::Ui,
    icon: HeaderIcon,
    tooltip: &str,
    danger: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::click());
    let face = if danger {
        palette().red
    } else if response.hovered() || response.is_pointer_button_down_on() {
        palette().hover
    } else {
        palette().panel
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(4), palette().panel_dark);
    let face_rect = rect.shrink(3.0);
    ui.painter()
        .rect_filled(face_rect, CornerRadius::same(3), face);
    ui.painter().rect_stroke(
        face_rect,
        CornerRadius::same(3),
        Stroke::new(
            1.0,
            if danger {
                palette().red
            } else {
                palette().edge
            },
        ),
        egui::StrokeKind::Inside,
    );
    paint_header_icon(ui, face_rect, icon);
    if response.clicked() && !matches!(icon, HeaderIcon::Close) {
        ui_sound::play(ui_sound::Effect::SubtleClick);
    }
    response.on_hover_text(i18n::tr(tooltip))
}

fn paint_header_icon(ui: &egui::Ui, rect: egui::Rect, icon: HeaderIcon) {
    let painter = ui.painter();
    let center = rect.center();
    match icon {
        HeaderIcon::Theme => {
            let sun = center + Vec2::new(-4.0, 0.0);
            painter.circle_filled(sun, 7.0, palette().amber);
            for step in 0..8 {
                let angle = step as f32 * std::f32::consts::TAU / 8.0;
                let direction = Vec2::new(angle.cos(), angle.sin());
                painter.line_segment(
                    [sun + direction * 10.0, sun + direction * 13.0],
                    Stroke::new(2.0, palette().amber),
                );
            }
            let moon = center + Vec2::new(8.0, -6.0);
            painter.circle_filled(moon, 8.0, palette().text);
            painter.circle_filled(
                moon + Vec2::new(4.0, -3.0),
                7.0,
                if palette().dark_mode {
                    palette().panel
                } else {
                    palette().panel_dark
                },
            );
        }
        HeaderIcon::About => {
            painter.circle_filled(center, 14.0, palette().text);
            painter.text(
                center + Vec2::new(0.0, 0.5),
                Align2::CENTER_CENTER,
                "i",
                FontId::new(23.0, FontFamily::Monospace),
                palette().panel_dark,
            );
        }
        HeaderIcon::Boosty => {}
        HeaderIcon::Coffee => {
            let cup = egui::Rect::from_min_max(
                center + Vec2::new(-13.0, -4.0),
                center + Vec2::new(8.0, 11.0),
            );
            painter.rect_filled(cup, CornerRadius::same(2), palette().text);
            painter.rect_stroke(
                cup,
                CornerRadius::same(2),
                Stroke::new(1.5, palette().text),
                egui::StrokeKind::Inside,
            );
            painter.circle_stroke(
                center + Vec2::new(10.0, 1.0),
                5.0,
                Stroke::new(2.0, palette().text),
            );
            painter.line_segment(
                [
                    center + Vec2::new(-14.0, 13.0),
                    center + Vec2::new(14.0, 13.0),
                ],
                Stroke::new(2.0, palette().text),
            );
            painter.line_segment(
                [
                    center + Vec2::new(-6.0, -7.0),
                    center + Vec2::new(-8.0, -13.0),
                ],
                Stroke::new(1.5, palette().muted),
            );
            painter.line_segment(
                [
                    center + Vec2::new(1.0, -7.0),
                    center + Vec2::new(3.0, -13.0),
                ],
                Stroke::new(1.5, palette().muted),
            );
            painter.text(
                center + Vec2::new(-2.0, 3.0),
                Align2::CENTER_CENTER,
                "♥",
                FontId::new(10.0, FontFamily::Proportional),
                palette().red,
            );
        }
        HeaderIcon::Github => {
            let points = vec![
                center + Vec2::new(-13.0, 1.0),
                center + Vec2::new(-13.0, -8.0),
                center + Vec2::new(-7.0, -5.0),
                center + Vec2::new(-3.0, -11.0),
                center + Vec2::new(3.0, -11.0),
                center + Vec2::new(7.0, -5.0),
                center + Vec2::new(13.0, -8.0),
                center + Vec2::new(13.0, 1.0),
            ];
            painter.add(egui::Shape::convex_polygon(
                points,
                palette().text,
                Stroke::NONE,
            ));
            painter.add(egui::Shape::ellipse_filled(
                center + Vec2::new(0.0, 7.0),
                Vec2::new(9.5, 8.5),
                palette().text,
            ));
            painter.circle_filled(center + Vec2::new(-9.0, 5.0), 4.0, palette().text);
            painter.circle_filled(center + Vec2::new(9.0, 5.0), 4.0, palette().text);
            painter.rect_filled(
                egui::Rect::from_min_max(
                    center + Vec2::new(-7.0, 10.0),
                    center + Vec2::new(-1.0, 15.0),
                ),
                CornerRadius::same(2),
                palette().text,
            );
            painter.rect_filled(
                egui::Rect::from_min_max(
                    center + Vec2::new(1.0, 10.0),
                    center + Vec2::new(7.0, 15.0),
                ),
                CornerRadius::same(2),
                palette().text,
            );
            painter.line_segment(
                [center + Vec2::new(8.0, 11.0), center + Vec2::new(14.0, 9.0)],
                Stroke::new(3.0, palette().text),
            );
            painter.line_segment(
                [
                    center + Vec2::new(14.0, 9.0),
                    center + Vec2::new(14.0, 13.0),
                ],
                Stroke::new(3.0, palette().text),
            );
            painter.circle_filled(center + Vec2::new(-5.0, -1.0), 1.5, palette().panel_dark);
            painter.circle_filled(center + Vec2::new(5.0, -1.0), 1.5, palette().panel_dark);
            painter.line_segment(
                [center + Vec2::new(-2.0, 3.0), center + Vec2::new(2.0, 3.0)],
                Stroke::new(1.5, palette().panel_dark),
            );
        }
        HeaderIcon::Minimize => {
            painter.rect_filled(
                egui::Rect::from_center_size(center + Vec2::new(0.0, 5.0), Vec2::new(18.0, 3.0)),
                CornerRadius::same(1),
                palette().text,
            );
        }
        HeaderIcon::Close => {
            let half = Vec2::new(7.0, 7.0);
            painter.line_segment(
                [center - half, center + half],
                Stroke::new(3.0, palette().text),
            );
            painter.line_segment(
                [center + Vec2::new(-7.0, 7.0), center + Vec2::new(7.0, -7.0)],
                Stroke::new(3.0, palette().text),
            );
        }
    }
}

struct ButtonStyle<'a> {
    label: &'a str,
    danger: bool,
}
impl<'a> ButtonStyle<'a> {
    fn new(label: &'a str, danger: bool) -> Self {
        Self { label, danger }
    }
}
impl egui::Widget for ButtonStyle<'_> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let color = if self.danger {
            palette().red
        } else {
            palette().amber
        };
        let response = ui.add(
            egui::Button::new(
                RichText::new(i18n::tr(self.label))
                    .strong()
                    .color(if self.danger { palette().text } else { color }),
            )
            .fill(if self.danger {
                palette().red
            } else {
                palette().panel
            })
            .stroke(Stroke::new(
                1.0,
                if self.danger {
                    palette().red
                } else {
                    palette().edge
                },
            ))
            .min_size(Vec2::new(100.0, 34.0)),
        );
        if response.clicked() {
            ui_sound::play(ui_sound::Effect::SubtleClick);
        }
        response
    }
}

fn toggle(ui: &mut egui::Ui, label: &str, value: &mut bool) {
    setting_row(ui, label, 38.0, 72.0, |ui| {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(72.0, 32.0), Sense::click());
        let fill = if *value {
            palette().toggle_on
        } else {
            palette().panel_dark
        };
        let edge = if *value {
            palette().green
        } else {
            palette().edge
        };
        ui.painter().rect_filled(rect, CornerRadius::same(7), fill);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(7),
            Stroke::new(1.2, edge),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            i18n::tr(if *value { "ВКЛ" } else { "ВЫКЛ" }),
            FontId::new(14.0, FontFamily::Monospace),
            if *value {
                palette().green
            } else {
                palette().muted
            },
        );
        if response.clicked() {
            *value = !*value;
            ui_sound::play(if *value {
                ui_sound::Effect::Tap
            } else {
                ui_sound::Effect::TapSoft
            });
        }
    });
}

fn combo(ui: &mut egui::Ui, label: &str, value: &mut String, options: &[&str]) {
    setting_row(ui, label, 38.0, 230.0, |ui| {
        let mut selection_changed = false;
        let response = egui::ComboBox::from_id_salt(label)
            .selected_text(i18n::tr(value.as_str()))
            .width(ui.available_width())
            .truncate()
            .show_ui(ui, |ui| {
                for option in options {
                    if ui
                        .selectable_label(value == option, i18n::tr(option))
                        .clicked()
                    {
                        *value = (*option).to_owned();
                        selection_changed = true;
                    }
                }
            });
        if selection_changed || response.response.clicked() {
            ui_sound::play(ui_sound::Effect::SubtleClick);
        }
    });
}

fn slider<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
    suffix: &str,
) {
    control_row(ui, 40.0, |ui| {
        let row_width = ui.available_width().max(0.0);
        let gap = ui.spacing().item_spacing.x.min(row_width);
        let slider_width = SLIDER_CONTROL_WIDTH
            .min((row_width - HELP_ICON_SIZE - gap * 2.0 - 20.0).max(MIN_SLIDER_WIDTH))
            .min(row_width);
        let label_block_width = (row_width - slider_width - gap).max(0.0);
        ui.allocate_ui_with_layout(
            Vec2::new(label_block_width, 40.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(label_block_width);
                setting_label_group(ui, label, 40.0, label_block_width);
            },
        );
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(slider_width, 38.0), Sense::click_and_drag());
        let value_edge = SLIDER_VALUE_WIDTH + gap;
        let start = range.start().to_f64();
        let end = range.end().to_f64();
        if let Some(pointer) = response.interact_pointer_pos() {
            let rail = egui::Rect::from_min_max(
                rect.left_top() + Vec2::new(10.0, 15.0),
                rect.right_top() + Vec2::new(-value_edge, 23.0),
            );
            let fraction = ((pointer.x - rail.left()) / rail.width()).clamp(0.0, 1.0);
            let updated = T::from_f64(start + (end - start) * fraction as f64);
            if updated.to_f64() != value.to_f64() {
                *value = updated;
                ui_sound::play_slider(fraction);
            }
        }
        let rail = egui::Rect::from_min_max(
            rect.left_top() + Vec2::new(10.0, 15.0),
            rect.right_top() + Vec2::new(-value_edge, 23.0),
        );
        let fraction = if end > start {
            ((value.to_f64() - start) / (end - start)).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let knob_x = rail.left() + rail.width() * fraction;
        ui.painter()
            .rect_filled(rail, CornerRadius::same(4), palette().panel_dark);
        ui.painter().rect_filled(
            egui::Rect::from_min_max(rail.left_top(), egui::pos2(knob_x, rail.bottom())),
            CornerRadius::same(4),
            palette().amber,
        );
        ui.painter().circle_filled(
            egui::pos2(knob_x, rail.center().y),
            9.0,
            palette().panel_dark,
        );
        ui.painter().circle_stroke(
            egui::pos2(knob_x, rail.center().y),
            8.0,
            Stroke::new(2.0, palette().amber),
        );
        let value_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - SLIDER_VALUE_WIDTH, rect.top() + 2.0),
            Vec2::new(SLIDER_VALUE_WIDTH, 34.0),
        );
        ui.painter()
            .rect_filled(value_rect, CornerRadius::same(5), palette().panel_dark);
        ui.painter().rect_stroke(
            value_rect,
            CornerRadius::same(5),
            Stroke::new(1.0, palette().edge),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            value_rect.center(),
            Align2::CENTER_CENTER,
            format!("{:.0}{}", value.to_f64(), suffix),
            FontId::new(13.0, FontFamily::Monospace),
            palette().amber,
        );
    });
}

fn action_group(action: &str) -> usize {
    match action {
        "Move" | "Resize" | "Restore" | "Close" | "Minimize" | "Maximize" | "Lower" | "Roll"
        | "AlwaysOnTop" | "Borderless" | "Focus" => 1,
        "Center" | "Center2" | "MaximizeHV" | "SideSnap" | "ExtendSnap" | "MoveMonitor" => 2,
        "NStacked" | "PStacked" | "StackList" | "AltTabList" | "AltTabFullList" | "NLayout"
        | "PLayout" => 3,
        "Kill" | "Volume" | "Transparency" | "Mute" | "MinAllOther" => 4,
        _ => 5,
    }
}

fn action_label(action: &str) -> &str {
    ACTIONS
        .iter()
        .find(|(command, _)| *command == action)
        .map(|(_, label)| i18n::tr(label))
        .or_else(|| {
            EXTRA_ACTIONS
                .iter()
                .find(|(command, _)| *command == action)
                .map(|(_, label)| i18n::tr(label))
        })
        .unwrap_or(action)
}

fn page_from_index(index: usize) -> Page {
    match index {
        0 => Page::General,
        1 => Page::Mouse,
        2 => Page::Keyboard,
        3 => Page::Lists,
        4 => Page::Advanced,
        5 => Page::Zones,
        _ => Page::AeroSnap,
    }
}

fn open_config(path: &std::path::Path) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "shell32")]
        unsafe extern "system" {
            fn ShellExecuteW(
                hwnd: isize,
                operation: *const u16,
                file: *const u16,
                params: *const u16,
                dir: *const u16,
                show: i32,
            ) -> isize;
        }
        let operation: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
        let file: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        unsafe {
            ShellExecuteW(
                0,
                operation.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = path;
}

fn open_external_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let operation: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
        let target: Vec<u16> = url.encode_utf16().chain(Some(0)).collect();
        #[link(name = "shell32")]
        unsafe extern "system" {
            fn ShellExecuteW(
                hwnd: isize,
                operation: *const u16,
                file: *const u16,
                params: *const u16,
                dir: *const u16,
                show: i32,
            ) -> isize;
        }
        unsafe {
            ShellExecuteW(
                0,
                operation.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = url;
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let launched_from_autostart = args.iter().any(|arg| arg == "--autostart");
    let elevated_child = args.iter().any(|arg| arg == "--elevated-child");
    let startup_settings = Settings::load(&Settings::path());
    let configured_elevation = startup_settings.run_as_admin;
    let mut startup_error = String::new();
    if (configured_elevation || args.iter().any(|arg| arg == "--elevated-startup"))
        && !elevated_child
        && !platform::is_elevated()
    {
        if let Err(error) = platform::restart_elevated() {
            startup_error = error;
        }
    }
    if !platform::register_instance(startup_settings.multi_instance) {
        return Ok(());
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/rustsnap_icon.png"))
        .expect("embedded RUSTSNAP icon must be valid PNG");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_visible(!launched_from_autostart)
            .with_title(APP_DISPLAY_TITLE)
            .with_icon(Arc::new(icon))
            .with_inner_size([1360.0, 850.0])
            .with_decorations(false)
            .with_resizable(false)
            .with_maximize_button(false),
        ..Default::default()
    };
    eframe::run_native(
        APP_DISPLAY_TITLE,
        options,
        Box::new(move |cc| {
            platform::start();
            Ok(Box::new(RustSnapApp::new(&cc.egui_ctx, startup_error)))
        }),
    )
}

#[cfg(test)]
mod ui_compatibility_tests {
    use super::{normalize_aero_markers, normalize_scope_settings};
    use crate::config::Settings;

    #[test]
    fn aero_markers_are_normalized_before_dragging() {
        let mut values = vec![10, 11, 12, 50, 51, 52, 95, 5, 5];
        normalize_aero_markers(&mut values);
        assert!(values.windows(2).all(|pair| pair[1] - pair[0] >= 4));
        assert!(values.len() <= 16);
        assert_eq!(values, vec![5, 10, 50, 95]);
    }

    #[test]
    fn unsupported_action_scopes_are_normalized() {
        let mut settings = Settings::default();
        settings.opacity_scope = "System".into();
        settings.volume_scope = "Window".into();
        normalize_scope_settings(&mut settings);
        assert_eq!(settings.opacity_scope, "Window");
        assert_eq!(settings.volume_scope, "System");
    }
}
