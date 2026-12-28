use std::path::{Path, PathBuf};

use ini::Ini;

const MAX_RULES: usize = 4096;
const MAX_HOTKEYS: usize = 4096;

/// Canonicalise legacy monitor names such as `DISPLAY1` to the device name
/// returned by `EnumDisplayMonitors` (`\\.\DISPLAY1`). Other identifiers are
/// left untouched.
pub fn normalize_monitor_id(id: &str) -> String {
    let id = id.trim();
    let (prefix, name) = match id.rfind('\\') {
        Some(index) => id.split_at(index + 1),
        None => ("", id),
    };
    let is_display = name
        .get(..7)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("DISPLAY"))
        && name.get(7..).is_some_and(|digits| {
            !digits.is_empty() && digits.chars().all(|ch| ch.is_ascii_digit())
        });
    if is_display {
        let normalized_prefix = prefix.to_ascii_lowercase();
        if prefix.is_empty() || normalized_prefix == "\\\\.\\" || normalized_prefix == "\\\\?\\" {
            return format!("\\\\.\\DISPLAY{}", &name[7..]);
        }
    }
    id.to_owned()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub chord: String,
    pub action: String,
    pub apply_to_pointed_window: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListMode {
    #[default]
    Blacklist,
    Whitelist,
}

impl ListMode {
    pub fn as_ini(self) -> &'static str {
        match self {
            Self::Blacklist => "Blacklist",
            Self::Whitelist => "Whitelist",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MatchKind {
    Exact,
    Contains,
    #[default]
    Glob,
    Regex,
}

impl MatchKind {
    pub fn as_ini(self) -> &'static str {
        match self {
            Self::Exact => "Exact",
            Self::Contains => "Contains",
            Self::Glob => "Glob",
            Self::Regex => "Regex",
        }
    }

    pub fn from_ini(value: &str) -> Self {
        match value {
            "Exact" => Self::Exact,
            "Contains" => Self::Contains,
            "Regex" => Self::Regex,
            _ => Self::Glob,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RuleFlags {
    pub block_move: bool,
    pub block_resize: bool,
    pub block_snap: bool,
    pub block_wheel: bool,
    pub protect_kill_pause: bool,
    pub treat_mdi_as_normal: bool,
}

impl RuleFlags {
    pub fn all_window_actions() -> Self {
        Self {
            block_move: true,
            block_resize: true,
            block_snap: true,
            block_wheel: true,
            protect_kill_pause: false,
            treat_mdi_as_normal: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowRule {
    pub enabled: bool,
    pub process_pattern: Option<String>,
    pub title_pattern: Option<String>,
    pub class_pattern: Option<String>,
    pub match_kind: MatchKind,
    pub flags: RuleFlags,
    pub note: String,
}

impl WindowRule {
    pub fn process(pattern: impl Into<String>, flags: RuleFlags, note: impl Into<String>) -> Self {
        Self {
            enabled: true,
            process_pattern: Some(pattern.into()),
            title_pattern: None,
            class_pattern: None,
            match_kind: MatchKind::Glob,
            flags,
            note: note.into(),
        }
    }

    pub fn window(
        title: Option<String>,
        class_name: Option<String>,
        flags: RuleFlags,
        note: impl Into<String>,
    ) -> Self {
        Self {
            enabled: true,
            process_pattern: None,
            title_pattern: title,
            class_pattern: class_name,
            match_kind: MatchKind::Glob,
            flags,
            note: note.into(),
        }
    }

    pub fn display_pattern(&self) -> String {
        if let Some(process) = self
            .process_pattern
            .as_deref()
            .filter(|value| !value.is_empty())
        {
            return process.to_owned();
        }
        let title = self
            .title_pattern
            .as_deref()
            .filter(|value| !value.is_empty());
        let class_name = self
            .class_pattern
            .as_deref()
            .filter(|value| !value.is_empty());
        match (title, class_name) {
            (Some(title), Some(class_name)) => format!("{title}|{class_name}"),
            (Some(title), None) => format!("{title}|*"),
            (None, Some(class_name)) => format!("*|{class_name}"),
            (None, None) => "*|*".into(),
        }
    }
}

pub const MOUSE_CONTEXT_NAMES: [&str; 5] = [
    "ОСНОВНОЙ",
    "АЛЬТЕРНАТИВНЫЙ",
    "ЗАГОЛОВОК",
    "ВО ВРЕМЯ MOVE",
    "ВО ВРЕМЯ RESIZE",
];

pub const MOUSE_INPUTS: [&str; 7] = [
    "ЛКМ",
    "ПКМ",
    "СКМ",
    "MB4",
    "MB5",
    "ВЕРТ. КОЛЕСО",
    "ГОРИЗ. КОЛЕСО",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MouseContext {
    pub bindings: Vec<(String, String)>,
    pub title_without_hotkey: bool,
    pub title_with_hotkey: bool,
}

impl MouseContext {
    pub fn defaults() -> Self {
        Self {
            bindings: vec![
                ("ЛКМ".into(), "Move".into()),
                ("ПКМ".into(), "Resize".into()),
                ("СКМ".into(), "Maximize".into()),
                ("MB4".into(), "Lower".into()),
                ("MB5".into(), "AlwaysOnTop".into()),
                ("ВЕРТ. КОЛЕСО".into(), "Transparency".into()),
                ("ГОРИЗ. КОЛЕСО".into(), "Volume".into()),
            ],
            title_without_hotkey: false,
            title_with_hotkey: true,
        }
    }

    pub fn empty() -> Self {
        Self {
            bindings: MOUSE_INPUTS
                .iter()
                .map(|input| ((*input).into(), "Nothing".into()))
                .collect(),
            title_without_hotkey: false,
            title_with_hotkey: false,
        }
    }

    pub fn action(&self, input: &str) -> &str {
        self.bindings
            .iter()
            .find(|(name, _)| name == input)
            .map(|(_, action)| action.as_str())
            .unwrap_or("Nothing")
    }
}

pub fn mouse_context_index(
    index: usize,
    moving: bool,
    resizing: bool,
    title: bool,
    alternate: bool,
) -> usize {
    if moving {
        3
    } else if resizing {
        4
    } else if title {
        2
    } else if alternate {
        1
    } else {
        index.min(4)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AeroEdgeLayout {
    /// Divider positions along the selected monitor edge, in percent.
    pub dividers: Vec<u8>,
    /// Snap depths measured inward from the selected edge, in percent.
    pub depth_stops: Vec<u8>,
    pub default_depth: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AeroMonitorLayout {
    pub monitor_id: String,
    /// Full-screen vertical guides, stored as work-area percentages.
    pub main_x: Vec<u8>,
    /// Full-screen horizontal guides, stored as work-area percentages.
    pub main_y: Vec<u8>,
    pub top: AeroEdgeLayout,
    pub bottom: AeroEdgeLayout,
    pub left: AeroEdgeLayout,
    pub right: AeroEdgeLayout,
}

impl AeroEdgeLayout {
    pub fn new(dividers: &[u8]) -> Self {
        Self {
            dividers: dividers.to_vec(),
            depth_stops: vec![25, 50, 75, 100],
            default_depth: 50,
        }
    }
}

impl AeroMonitorLayout {
    pub fn default_for(monitor_id: impl Into<String>) -> Self {
        Self {
            monitor_id: monitor_id.into(),
            main_x: Vec::new(),
            main_y: Vec::new(),
            top: AeroEdgeLayout::new(&[]),
            bottom: AeroEdgeLayout::new(&[]),
            left: AeroEdgeLayout::new(&[]),
            right: AeroEdgeLayout::new(&[]),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZoneMonitorLayout {
    pub monitor_id: String,
    pub columns: u8,
    pub rows: u8,
    pub split_x: [u8; 2],
    pub split_y: [u8; 2],
}

impl ZoneMonitorLayout {
    pub fn default_for(monitor_id: impl Into<String>) -> Self {
        Self {
            monitor_id: monitor_id.into(),
            columns: 2,
            rows: 2,
            split_x: [50, 67],
            split_y: [50, 67],
        }
    }

    pub fn apply_preset(&mut self, preset: u8) {
        match preset {
            1 => {
                self.columns = 3;
                self.rows = 1;
                self.split_x = [33, 67];
            }
            2 => {
                self.columns = 1;
                self.rows = 3;
                self.split_y = [33, 67];
            }
            3 => {
                self.columns = 2;
                self.rows = 1;
                self.split_x = [50, 67];
            }
            _ => {
                self.columns = 2;
                self.rows = 2;
                self.split_x = [50, 67];
                self.split_y = [50, 67];
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub auto_start: bool,
    pub minimize_to_tray: bool,
    pub show_tray_icon: bool,
    pub run_as_admin: bool,
    pub auto_focus: bool,
    pub aero_snap: bool,
    pub mdi_support: bool,
    pub resize_all: bool,
    pub enable_fullscreen: bool,
    pub disable_maximized: bool,
    pub aero_top_maximize: bool,
    pub aero_shift_double: bool,
    pub maximize_when_fitting: bool,
    pub restore_title_click: bool,
    pub watchdog_hooks: bool,
    pub topmost_indicator: bool,
    pub ghost_resize: bool,
    pub smart_aero: bool,
    pub smarter_aero: bool,
    pub notify_win_event: bool,
    pub multi_instance: bool,
    pub avoid_alt_click: bool,
    pub block_alt_menu: bool,
    pub pause_scroll_lock: bool,
    pub action_without_click: String,
    pub use_multiple_activation_keys: bool,
    pub double_click: bool,
    pub zone_enabled: bool,
    pub zone_activation_key: u16,
    pub snap_enabled: bool,
    pub snap_with_shift: bool,
    pub list_mode: ListMode,
    pub rules: Vec<WindowRule>,
    pub enabled: bool,
    pub center_zone_percent: u8,
    pub center_zone_percent_y: u8,
    pub screen_snap_threshold: u8,
    pub window_snap_threshold: u8,
    pub screen_snap_gap: u8,
    pub window_snap_gap: u8,
    pub aero_threshold: u8,
    pub aero_gap: i8,
    pub aero_horizontal: u8,
    pub aero_vertical: u8,
    pub aero_keys: [u16; 4],
    pub aero_monitors: Vec<AeroMonitorLayout>,
    pub aero_empty_behavior: String,
    pub drag_opacity: u8,
    pub resize_timer: u8,
    pub click_delay: u16,
    pub zone_gap: u8,
    pub zone_monitors: Vec<ZoneMonitorLayout>,
    pub language: String,
    pub ui_theme: String,
    pub center_mode: String,
    pub inversion: String,
    pub snap_mode: String,
    pub kill_keys: String,
    pub activation_keys: [bool; 8],
    pub page_order: [u8; 7],
    pub actions: Vec<(String, String)>,
    pub mouse_contexts: Vec<MouseContext>,
    pub alternate_modifier: String,
    pub hotclick_middle: bool,
    pub hotclick_x1: bool,
    pub hotclick_x2: bool,
    pub long_left_click_move: bool,
    pub long_move_action: String,
    pub long_resize_action: String,
    pub drag_deadzone: u8,
    pub opacity_step: u8,
    pub volume_step: u8,
    pub opacity_scope: String,
    pub volume_scope: String,
    pub kill_safety: String,
    pub hotkeys: Vec<Hotkey>,
    /// Set when an existing INI could not be read or parsed. While set, `save`
    /// refuses to overwrite the file so the original/corrupt copy is preserved.
    pub load_error: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_start: false,
            minimize_to_tray: true,
            show_tray_icon: true,
            run_as_admin: false,
            auto_focus: false,
            aero_snap: true,
            mdi_support: false,
            resize_all: true,
            enable_fullscreen: false,
            disable_maximized: false,
            aero_top_maximize: false,
            aero_shift_double: false,
            maximize_when_fitting: false,
            restore_title_click: false,
            watchdog_hooks: true,
            topmost_indicator: true,
            ghost_resize: false,
            smart_aero: true,
            smarter_aero: false,
            notify_win_event: true,
            multi_instance: false,
            avoid_alt_click: false,
            block_alt_menu: false,
            pause_scroll_lock: false,
            action_without_click: "Nothing".into(),
            use_multiple_activation_keys: false,
            double_click: true,
            zone_enabled: false,
            zone_activation_key: 0x10,
            snap_enabled: true,
            snap_with_shift: false,
            list_mode: ListMode::Blacklist,
            rules: default_window_rules(),
            enabled: true,
            center_zone_percent: 33,
            center_zone_percent_y: 33,
            screen_snap_threshold: 20,
            window_snap_threshold: 20,
            screen_snap_gap: 0,
            window_snap_gap: 0,
            aero_threshold: 5,
            aero_gap: 0,
            aero_horizontal: 50,
            aero_vertical: 50,
            // Windows virtual-key codes for the physical WASD keys.
            aero_keys: [0x41, 0x44, 0x57, 0x53],
            aero_monitors: vec![AeroMonitorLayout::default_for(normalize_monitor_id(
                "DISPLAY1",
            ))],
            aero_empty_behavior: "NoOp".into(),
            drag_opacity: 100,
            resize_timer: 60,
            click_delay: 300,
            zone_gap: 6,
            zone_monitors: vec![ZoneMonitorLayout::default_for(normalize_monitor_id(
                "DISPLAY1",
            ))],
            language: "ru".into(),
            ui_theme: "green".into(),
            center_mode: "Все направления".into(),
            inversion: "Выключена".into(),
            snap_mode: "Outside".into(),
            kill_keys: "09 (TAB), 2E (DEL)".into(),
            activation_keys: [true, true, false, false, false, false, false, false],
            page_order: [0, 1, 2, 3, 4, 5, 6],
            actions: vec![
                ("ЛКМ".into(), "Move".into()),
                ("ПКМ".into(), "Resize".into()),
                ("СКМ".into(), "Maximize".into()),
                ("MB4".into(), "Lower".into()),
                ("MB5".into(), "AlwaysOnTop".into()),
                ("ВЕРТ. КОЛЕСО".into(), "Transparency".into()),
                ("ГОРИЗ. КОЛЕСО".into(), "Volume".into()),
                ("ЗАГОЛОВОК".into(), "Menu".into()),
            ],
            mouse_contexts: vec![
                MouseContext::defaults(),
                MouseContext::defaults(),
                MouseContext::empty(),
                MouseContext::empty(),
                MouseContext::empty(),
            ],
            alternate_modifier: "Shift".into(),
            hotclick_middle: false,
            hotclick_x1: false,
            hotclick_x2: false,
            long_left_click_move: false,
            long_move_action: "Nothing".into(),
            long_resize_action: "Nothing".into(),
            drag_deadzone: 5,
            opacity_step: 5,
            volume_step: 5,
            opacity_scope: "Window".into(),
            volume_scope: "System".into(),
            kill_safety: "DoubleClick".into(),
            hotkeys: Vec::new(),
            load_error: None,
        }
    }
}

pub fn default_window_rules() -> Vec<WindowRule> {
    let system_window = RuleFlags::all_window_actions();
    let protected = RuleFlags {
        protect_kill_pause: true,
        ..RuleFlags::default()
    };
    vec![
        WindowRule::window(
            Some("Program Manager".into()),
            Some("Progman".into()),
            system_window.clone(),
            "Windows desktop",
        ),
        WindowRule::window(
            None,
            Some("MultitaskingViewFrame".into()),
            system_window.clone(),
            "Windows task switcher",
        ),
        WindowRule::window(
            None,
            Some("Shell_TrayWnd".into()),
            system_window.clone(),
            "Windows taskbar",
        ),
        WindowRule::window(
            Some("Volume Control".into()),
            None,
            system_window.clone(),
            "Windows volume flyout",
        ),
        WindowRule::window(
            None,
            Some("PPTFrameClass".into()),
            RuleFlags {
                treat_mdi_as_normal: true,
                ..RuleFlags::default()
            },
            "Default MDI class",
        ),
        WindowRule::window(
            None,
            Some("MMCMainFrame".into()),
            RuleFlags {
                treat_mdi_as_normal: true,
                ..RuleFlags::default()
            },
            "Default MDI class",
        ),
    ]
    .into_iter()
    .chain(
        [
            "dwm.exe",
            "csrss.exe",
            "winlogon.exe",
            "lsass.exe",
            "services.exe",
            "smss.exe",
            "explorer.exe",
            "taskmgr.exe",
            "rustsnap.exe",
        ]
        .into_iter()
        .map(|process| WindowRule::process(process, protected.clone(), "Protected system process")),
    )
    .collect()
}

impl Settings {
    pub fn ensure_zone_monitor(&mut self, monitor_id: &str) {
        let monitor_id = normalize_monitor_id(monitor_id);
        if !self
            .zone_monitors
            .iter()
            .any(|profile| normalize_monitor_id(&profile.monitor_id) == monitor_id)
        {
            self.zone_monitors
                .push(ZoneMonitorLayout::default_for(monitor_id));
        }
    }

    pub fn path() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("rustsnap.ini")
    }

    pub fn load(path: &Path) -> Self {
        let mut settings = Self::default();
        let ini = match read_existing_ini(path) {
            Ok(Some((ini, _))) => ini,
            Ok(None) => Ini::new(),
            Err(error) => {
                settings.load_error = Some(error);
                return settings;
            }
        };
        macro_rules! boolean {
            ($field:ident, $section:literal, $key:literal) => {
                settings.$field = read_bool(&ini, $section, $key, settings.$field)
            };
        }
        macro_rules! number {
            ($field:ident, $section:literal, $key:literal) => {
                settings.$field = read_num(&ini, $section, $key, settings.$field)
            };
        }
        boolean!(auto_start, "General", "AutoStart");
        settings.show_tray_icon = read_bool(&ini, "General", "TrayIcon", settings.show_tray_icon);
        settings.minimize_to_tray =
            read_bool(&ini, "General", "MinimizeToTray", settings.minimize_to_tray);
        settings.run_as_admin = read_bool(
            &ini,
            "General",
            "RunAsAdmin",
            read_bool(&ini, "Behavior", "AlwaysElevate", settings.run_as_admin),
        );
        boolean!(auto_focus, "General", "AutoFocus");
        boolean!(aero_snap, "General", "Aero");
        boolean!(mdi_support, "General", "MDI");
        settings.resize_all = read_bool(
            &ini,
            "Behavior",
            "ResizeAll",
            read_bool(&ini, "Advanced", "ResizeAll", settings.resize_all),
        );
        boolean!(enable_fullscreen, "Advanced", "FullScreen");
        boolean!(disable_maximized, "Advanced", "BLMaximized");
        boolean!(aero_top_maximize, "Advanced", "AeroTopMaximize");
        boolean!(aero_shift_double, "Advanced", "AeroShiftDouble");
        boolean!(maximize_when_fitting, "Advanced", "MaximizeWhenFitting");
        boolean!(restore_title_click, "Advanced", "RestoreTitleClick");
        boolean!(watchdog_hooks, "Advanced", "WatchdogHooks");
        boolean!(topmost_indicator, "Advanced", "TopmostIndicator");
        boolean!(ghost_resize, "Advanced", "GhostResize");
        let smart_aero_mode = read_num(&ini, "General", "SmartAero", 1u8);
        settings.smart_aero = smart_aero_mode & 3 != 0;
        settings.smarter_aero = smart_aero_mode & 2 != 0
            || read_bool(&ini, "General", "SmarterAero", settings.smarter_aero);
        if !settings.smart_aero {
            settings.smarter_aero = false;
        }
        boolean!(notify_win_event, "Advanced", "NotifyWinEvent");
        boolean!(multi_instance, "Advanced", "MultiInstance");
        boolean!(avoid_alt_click, "General", "PiercingClick");
        boolean!(block_alt_menu, "Input", "BlockAltMenu");
        boolean!(pause_scroll_lock, "Input", "PauseScrollLock");
        settings.action_without_click = read_string(
            &ini,
            "Input",
            "ActionWithoutClick",
            &settings.action_without_click,
        );
        boolean!(
            use_multiple_activation_keys,
            "Input",
            "MultipleActivationKeys"
        );
        boolean!(double_click, "Input", "DoubleClick");
        boolean!(zone_enabled, "Zones", "UseZones");
        settings.zone_activation_key =
            read_num(&ini, "Zones", "ActivationKey", settings.zone_activation_key);
        boolean!(snap_enabled, "General", "SnapEnabled");
        boolean!(snap_with_shift, "General", "SnapWithShift");
        settings.list_mode = if read_string(&ini, "Rules", "Mode", "") == "Whitelist" {
            ListMode::Whitelist
        } else if read_string(&ini, "Rules", "Mode", "") == "Blacklist" {
            ListMode::Blacklist
        } else if read_bool(&ini, "Blacklist", "Whitelist", false) {
            ListMode::Whitelist
        } else {
            ListMode::Blacklist
        };
        settings.center_zone_percent = read_center_zone_percent(&ini, settings.center_zone_percent);
        settings.center_zone_percent_y = read_num(
            &ini,
            "General",
            "CenterZonePercentY",
            settings.center_zone_percent,
        )
        .min(100);
        let legacy_snap_threshold = read_num(&ini, "Advanced", "SnapThreshold", 20u8);
        settings.screen_snap_threshold = read_num(
            &ini,
            "Advanced",
            "ScreenSnapThreshold",
            legacy_snap_threshold,
        );
        settings.window_snap_threshold = read_num(
            &ini,
            "Advanced",
            "WindowSnapThreshold",
            legacy_snap_threshold,
        );
        settings.screen_snap_gap = read_num(&ini, "Advanced", "ScreenSnapGap", 0u8);
        settings.window_snap_gap = read_num(
            &ini,
            "Advanced",
            "WindowSnapGap",
            read_num(&ini, "Advanced", "SnapGap", 0u8),
        );
        number!(aero_threshold, "Advanced", "AeroThreshold");
        number!(aero_gap, "AeroSnap", "Gap");
        settings.aero_gap = settings.aero_gap.clamp(-32, 48);
        number!(aero_horizontal, "General", "AeroHoffset");
        number!(aero_vertical, "General", "AeroVoffset");
        settings.aero_keys = [
            read_num(&ini, "AeroSnap", "ExpandLeftKey", settings.aero_keys[0]),
            read_num(&ini, "AeroSnap", "ExpandRightKey", settings.aero_keys[1]),
            read_num(&ini, "AeroSnap", "ExpandUpKey", settings.aero_keys[2]),
            read_num(&ini, "AeroSnap", "ExpandDownKey", settings.aero_keys[3]),
        ];
        let migrate_aero_edge_editor = read_num(&ini, "AeroSnap", "EdgeEditorVersion", 0u8) < 2;
        let mut aero_entries: Vec<(String, AeroMonitorLayout)> = Vec::new();
        for (section_name, _) in ini.iter() {
            let Some(section_name) = section_name else {
                continue;
            };
            let Some(monitor_id) = section_name.strip_prefix("AeroMonitor:") else {
                continue;
            };
            if monitor_id.is_empty() {
                continue;
            }
            let raw_id = monitor_id.to_owned();
            let mut profile = AeroMonitorLayout::default_for(normalize_monitor_id(&raw_id));
            profile.main_x = parse_percent_list(&read_string(&ini, section_name, "MainX", ""), &[]);
            profile.main_y = parse_percent_list(&read_string(&ini, section_name, "MainY", ""), &[]);
            read_edge_layout(&ini, section_name, "Top", &mut profile.top);
            read_edge_layout(&ini, section_name, "Bottom", &mut profile.bottom);
            read_edge_layout(&ini, section_name, "Left", &mut profile.left);
            read_edge_layout(&ini, section_name, "Right", &mut profile.right);
            if migrate_aero_edge_editor {
                profile.top.dividers.clear();
                profile.bottom.dividers.clear();
                profile.left.dividers.clear();
                profile.right.dividers.clear();
            }
            aero_entries.push((raw_id, profile));
        }
        let mut aero_monitors: Vec<AeroMonitorLayout> = Vec::new();
        // Legacy bare `DISPLAYn` sections first; canonical device names replace
        // them when both exist, so real profiles win over the old placeholder.
        for canonical_pass in [false, true] {
            for (raw_id, profile) in &aero_entries {
                let normalized = normalize_monitor_id(raw_id);
                if (normalized == *raw_id) != canonical_pass {
                    continue;
                }
                let mut profile = profile.clone();
                profile.monitor_id = normalized.clone();
                if let Some(index) = aero_monitors
                    .iter()
                    .position(|existing| existing.monitor_id == normalized)
                {
                    if canonical_pass {
                        aero_monitors[index] = profile;
                    }
                } else {
                    aero_monitors.push(profile);
                }
            }
        }
        if !aero_monitors.is_empty() {
            settings.aero_monitors = aero_monitors;
        }
        settings.aero_empty_behavior = match read_string(
            &ini,
            "AeroSnap",
            "EmptyBehavior",
            &settings.aero_empty_behavior,
        )
        .as_str()
        {
            "WindowsHalf" => "WindowsHalf".into(),
            "FullScreen" => "FullScreen".into(),
            _ => "NoOp".into(),
        };
        number!(drag_opacity, "General", "MoveTrans");
        number!(resize_timer, "Performance", "RezTimer");
        number!(click_delay, "Input", "LongClickMoveDelay");
        settings.drag_deadzone =
            read_num(&ini, "Input", "DragDeadzone", settings.drag_deadzone).clamp(0, 40);
        settings.opacity_step =
            read_num(&ini, "Input", "OpacityStep", settings.opacity_step).clamp(1, 25);
        settings.volume_step =
            read_num(&ini, "Input", "VolumeStep", settings.volume_step).clamp(1, 25);
        settings.alternate_modifier = read_string(
            &ini,
            "Input",
            "AlternateModifier",
            &settings.alternate_modifier,
        );
        settings.hotclick_middle =
            read_bool(&ini, "Input", "HotclickMiddle", settings.hotclick_middle);
        settings.hotclick_x1 = read_bool(&ini, "Input", "HotclickX1", settings.hotclick_x1);
        settings.hotclick_x2 = read_bool(&ini, "Input", "HotclickX2", settings.hotclick_x2);
        settings.long_left_click_move = read_bool(
            &ini,
            "Input",
            "LongLeftClickMove",
            settings.long_left_click_move,
        );
        settings.long_move_action =
            read_string(&ini, "Input", "LongMoveAction", &settings.long_move_action);
        settings.long_resize_action = read_string(
            &ini,
            "Input",
            "LongResizeAction",
            &settings.long_resize_action,
        );
        settings.opacity_scope =
            read_string(&ini, "Input", "OpacityScope", &settings.opacity_scope);
        settings.volume_scope = read_string(&ini, "Input", "VolumeScope", &settings.volume_scope);
        // Runtime has only these two scopes; legacy/imported values are normalised.
        settings.opacity_scope = "Window".into();
        settings.volume_scope = "System".into();
        settings.kill_safety = read_string(&ini, "Input", "KillSafety", &settings.kill_safety);
        number!(zone_gap, "Zones", "InterZone");
        let legacy_layout = read_num(&ini, "Zones", "LayoutNumber", 1u8).saturating_sub(1);
        let legacy_x1 = read_num(&ini, "Zones", "SplitX1", 50u8);
        let legacy_x2 = read_num(&ini, "Zones", "SplitX2", 67u8);
        let legacy_y1 = read_num(&ini, "Zones", "SplitY1", 50u8);
        let legacy_y2 = read_num(&ini, "Zones", "SplitY2", 67u8);
        let mut zone_entries: Vec<(String, ZoneMonitorLayout)> = Vec::new();
        for (section_name, _) in ini.iter() {
            let Some(section_name) = section_name else {
                continue;
            };
            let Some(monitor_id) = section_name.strip_prefix("ZoneMonitor:") else {
                continue;
            };
            let raw_id = monitor_id.to_owned();
            let mut profile = ZoneMonitorLayout::default_for(normalize_monitor_id(&raw_id));
            profile.columns = read_num(&ini, section_name, "Columns", profile.columns).clamp(1, 3);
            profile.rows = read_num(&ini, section_name, "Rows", profile.rows).clamp(1, 3);
            profile.split_x = [
                read_num(&ini, section_name, "SplitX1", 50u8).clamp(10, 80),
                read_num(&ini, section_name, "SplitX2", 67u8).clamp(20, 90),
            ];
            profile.split_y = [
                read_num(&ini, section_name, "SplitY1", 50u8).clamp(10, 80),
                read_num(&ini, section_name, "SplitY2", 67u8).clamp(20, 90),
            ];
            zone_entries.push((raw_id, profile));
        }
        let mut zone_monitors: Vec<ZoneMonitorLayout> = Vec::new();
        for canonical_pass in [false, true] {
            for (raw_id, profile) in &zone_entries {
                let normalized = normalize_monitor_id(raw_id);
                if (normalized == *raw_id) != canonical_pass {
                    continue;
                }
                let mut profile = profile.clone();
                profile.monitor_id = normalized.clone();
                if let Some(index) = zone_monitors
                    .iter()
                    .position(|existing| existing.monitor_id == normalized)
                {
                    if canonical_pass {
                        zone_monitors[index] = profile;
                    }
                } else {
                    zone_monitors.push(profile);
                }
            }
        }
        if zone_monitors.is_empty() {
            let mut profile = ZoneMonitorLayout::default_for(normalize_monitor_id("DISPLAY1"));
            profile.apply_preset(legacy_layout.min(3));
            profile.split_x = [legacy_x1.clamp(10, 80), legacy_x2.clamp(20, 90)];
            profile.split_y = [legacy_y1.clamp(10, 80), legacy_y2.clamp(20, 90)];
            zone_monitors.push(profile);
        }
        settings.zone_monitors = zone_monitors;
        let configured_language = read_string(&ini, "General", "Language", &settings.language);
        settings.language = crate::i18n::normalize(&configured_language).to_owned();
        let configured_theme = read_string(&ini, "General", "UiTheme", &settings.ui_theme);
        settings.ui_theme = match configured_theme.to_ascii_lowercase().as_str() {
            "dark" => "dark",
            "light" => "light",
            "brown" => "brown",
            _ => "green",
        }
        .into();
        settings.center_mode = read_string(
            &ini,
            "General",
            "CenterMode",
            match read_num(&ini, "General", "ResizeCenter", 1u8) {
                0 => "BottomRight",
                2 => "Move",
                3 => "ClosestSide",
                _ => "AllDirections",
            },
        );
        settings.snap_mode = read_string(
            &ini,
            "General",
            "SnapMode",
            match read_num(&ini, "General", "AutoSnap", 2u8) {
                0 => "Off",
                1 => "Screen",
                3 => "Inside",
                4 => "Applications",
                _ => "Outside",
            },
        );
        settings.snap_mode = match settings.snap_mode.as_str() {
            "Outside"
            | "КРАЯ И ПРИЛОЖЕНИЯ"
            | "Края и окна"
            | "К краям и внешним границам окон"
            | "К окнам снаружи" => "Outside".into(),
            "Screen" | "КРАЯ" | "Только края" | "К краям экрана" => {
                "Screen".into()
            }
            "Applications" | "ПРИЛОЖЕНИЯ" | "Приложения" | "Только окна" => {
                "Applications".into()
            }
            "Inside" | "ПРИЛОЖЕНИЯ ВНУТРИ" | "ЭКРАН + ВНУТРЕННИЕ КРАЯ" => {
                "Inside".into()
            }
            "Off" | "Disabled" | "Выключено" | "ОТКЛЮЧИТЬ" => {
                settings.snap_enabled = false;
                "Outside".into()
            }
            _ => "Outside".into(),
        };
        settings.inversion = read_string(&ini, "Input", "MoveResizeInvert", &settings.inversion);
        settings.kill_keys = read_string(&ini, "Input", "KillKeys", &settings.kill_keys);
        settings.enabled = read_bool(&ini, "General", "Enabled", true);
        settings.page_order =
            parse_page_order(&read_string(&ini, "General", "PageOrder", "0,1,2,3,4,5,6"));
        for (index, key) in [
            "LAlt", "RAlt", "LWin", "RWin", "LCtrl", "RCtrl", "LShift", "RShift",
        ]
        .iter()
        .enumerate()
        {
            settings.activation_keys[index] = read_bool(
                &ini,
                "Input",
                &format!("Activate{key}"),
                settings.activation_keys[index],
            );
        }
        // Old versions represented Shift as one generic modifier. Preserve that
        // choice for both sides unless a newer side-specific value is present.
        let legacy_shift = read_bool(&ini, "Input", "ActivateShift", false);
        if ini
            .section(Some("Input"))
            .is_some_and(|section| !section.contains_key("ActivateLShift"))
        {
            settings.activation_keys[6] = legacy_shift;
        }
        if ini
            .section(Some("Input"))
            .is_some_and(|section| !section.contains_key("ActivateRShift"))
        {
            settings.activation_keys[7] = legacy_shift;
        }
        // Migrate the original single binding table into Primary. New installs
        // and subsequent saves keep every context in its own INI section.
        for (input, action) in &mut settings.actions {
            *action = read_string(&ini, "MouseBindings", input, action);
        }
        if settings.mouse_contexts.len() != 5 {
            settings.mouse_contexts = vec![MouseContext::defaults(); 5];
        }
        for (context_index, context_name) in MOUSE_CONTEXT_NAMES.iter().enumerate() {
            let section = format!("MouseBindings:{context_name}");
            let context = &mut settings.mouse_contexts[context_index];
            for (input, action) in &mut context.bindings {
                let fallback = if context_index == 0 {
                    settings
                        .actions
                        .iter()
                        .find(|(legacy_input, _)| legacy_input == input)
                        .map(|(_, legacy_action)| legacy_action.as_str())
                        .unwrap_or(action)
                } else {
                    action.as_str()
                };
                *action = read_string(&ini, &section, input, fallback);
            }
            context.title_without_hotkey = read_bool(
                &ini,
                &section,
                "WithoutHotkey",
                context.title_without_hotkey,
            );
            context.title_with_hotkey =
                read_bool(&ini, &section, "WithHotkey", context.title_with_hotkey);
        }
        let hotkey_count = ini
            .section(Some("Hotkeys"))
            .and_then(|section| section.get("Count"))
            .and_then(|value| value.parse::<usize>().ok());
        let mut hotkeys = Vec::new();
        let limit = hotkey_count.unwrap_or(MAX_HOTKEYS).min(MAX_HOTKEYS);
        for index in 0..limit {
            let key = format!("Item{index}");
            let Some(value) = ini
                .section(Some("Hotkeys"))
                .and_then(|section| section.get(&key))
            else {
                continue;
            };
            if let Some((chord, action)) = value.split_once("=>") {
                hotkeys.push(Hotkey {
                    chord: chord.to_owned(),
                    action: action.to_owned(),
                    apply_to_pointed_window: read_bool(
                        &ini,
                        "Hotkeys",
                        &format!("Item{index}ApplyToPointer"),
                        false,
                    ),
                });
            }
        }
        if !hotkeys.is_empty() {
            settings.hotkeys = hotkeys;
        }
        let rule_count = read_num(&ini, "Rules", "Count", 0usize);
        if read_num(&ini, "Rules", "Schema", 0u8) >= 1 {
            settings.rules = read_rules(&ini, rule_count);
        } else {
            let (mode, rules) = migrate_legacy_rules(&ini);
            settings.list_mode = mode;
            settings.rules = rules;
        }
        settings
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(error) = &self.load_error {
            return Err(format!(
                "Сохранение остановлено: конфигурация не была загружена ({error})"
            ));
        }
        // Load first so keys added by a user in the INI file survive a GUI save.
        let (mut ini, original) = match read_existing_ini(path)? {
            Some((ini, bytes)) => (ini, Some(bytes)),
            None => (Ini::new(), None),
        };
        macro_rules! set_bool {
            ($section:literal, $key:literal, $value:expr) => {
                ini.with_section(Some($section))
                    .set($key, if $value { "1" } else { "0" });
            };
        }
        macro_rules! set_num {
            ($section:literal, $key:literal, $value:expr) => {
                ini.with_section(Some($section))
                    .set($key, $value.to_string());
            };
        }
        set_bool!("General", "AutoStart", self.auto_start);
        set_bool!("General", "MinimizeToTray", self.minimize_to_tray);
        set_bool!("General", "TrayIcon", self.show_tray_icon);
        set_bool!("General", "RunAsAdmin", self.run_as_admin);
        set_bool!("General", "AutoFocus", self.auto_focus);
        set_bool!("General", "Aero", self.aero_snap);
        set_bool!("General", "MDI", self.mdi_support);
        set_bool!("General", "SnapEnabled", self.snap_enabled);
        set_bool!("General", "SnapWithShift", self.snap_with_shift);
        set_num!(
            "General",
            "SmartAero",
            if self.smart_aero {
                1 + (u8::from(self.smarter_aero) * 2)
            } else {
                0
            }
        );
        set_bool!("General", "PiercingClick", self.avoid_alt_click);
        set_bool!("Behavior", "ResizeAll", self.resize_all);
        set_bool!("Advanced", "ResizeAll", self.resize_all);
        set_bool!("Behavior", "AlwaysElevate", self.run_as_admin);
        set_bool!("Advanced", "FullScreen", self.enable_fullscreen);
        set_bool!("Advanced", "BLMaximized", self.disable_maximized);
        set_bool!("Advanced", "AeroTopMaximize", self.aero_top_maximize);
        set_bool!("Advanced", "AeroShiftDouble", self.aero_shift_double);
        set_bool!(
            "Advanced",
            "MaximizeWhenFitting",
            self.maximize_when_fitting
        );
        set_bool!("Advanced", "RestoreTitleClick", self.restore_title_click);
        set_bool!("Advanced", "WatchdogHooks", self.watchdog_hooks);
        set_bool!("Advanced", "TopmostIndicator", self.topmost_indicator);
        set_bool!("Advanced", "GhostResize", self.ghost_resize);
        set_bool!("Advanced", "NotifyWinEvent", self.notify_win_event);
        set_bool!("Advanced", "MultiInstance", self.multi_instance);
        set_bool!("Input", "BlockAltMenu", self.block_alt_menu);
        set_bool!("Input", "PauseScrollLock", self.pause_scroll_lock);
        ini.with_section(Some("Input"))
            .set("ActionWithoutClick", self.action_without_click.clone());
        set_bool!(
            "Input",
            "MultipleActivationKeys",
            self.use_multiple_activation_keys
        );
        set_bool!("Input", "DoubleClick", self.double_click);
        set_bool!("Zones", "UseZones", self.zone_enabled);
        set_num!("Zones", "ActivationKey", self.zone_activation_key);
        if let Some(rules_section) = ini.section_mut(Some("Rules")) {
            let stale: Vec<String> = rules_section
                .iter()
                .map(|(k, _)| k.to_owned())
                .filter(|k| is_rule_schema_key(k))
                .collect();
            for key in stale {
                let _ = rules_section.remove(&key);
            }
        }
        ini.with_section(Some("Rules")).set("Schema", "1");
        ini.with_section(Some("Rules"))
            .set("Mode", self.list_mode.as_ini());
        ini.with_section(Some("Rules"))
            .set("Count", self.rules.len().to_string());
        for (index, rule) in self.rules.iter().enumerate() {
            let prefix = format!("R{index}");
            let mut section = ini.with_section(Some("Rules"));
            section.set(
                format!("{prefix}Enabled"),
                if rule.enabled { "1" } else { "0" },
            );
            section.set(
                format!("{prefix}Process"),
                rule.process_pattern.as_deref().unwrap_or(""),
            );
            section.set(
                format!("{prefix}Title"),
                rule.title_pattern.as_deref().unwrap_or(""),
            );
            section.set(
                format!("{prefix}Class"),
                rule.class_pattern.as_deref().unwrap_or(""),
            );
            section.set(format!("{prefix}Match"), rule.match_kind.as_ini());
            for (name, enabled) in [
                ("Move", rule.flags.block_move),
                ("Resize", rule.flags.block_resize),
                ("Snap", rule.flags.block_snap),
                ("Wheel", rule.flags.block_wheel),
                ("Protect", rule.flags.protect_kill_pause),
                ("Mdi", rule.flags.treat_mdi_as_normal),
            ] {
                section.set(format!("{prefix}{name}"), if enabled { "1" } else { "0" });
            }
            section.set(format!("{prefix}Note"), rule.note.clone());
        }
        set_bool!("General", "Enabled", self.enabled);
        ini.with_section(Some("General")).set(
            "PageOrder",
            self.page_order
                .iter()
                .map(u8::to_string)
                .collect::<Vec<_>>()
                .join(","),
        );
        set_num!("General", "CenterZonePercent", self.center_zone_percent);
        set_num!("General", "CenterZonePercentY", self.center_zone_percent_y);
        set_num!(
            "Advanced",
            "ScreenSnapThreshold",
            self.screen_snap_threshold
        );
        set_num!(
            "Advanced",
            "WindowSnapThreshold",
            self.window_snap_threshold
        );
        set_num!("Advanced", "ScreenSnapGap", self.screen_snap_gap);
        set_num!("Advanced", "WindowSnapGap", self.window_snap_gap);
        set_num!("Advanced", "AeroThreshold", self.aero_threshold);
        set_num!("AeroSnap", "Gap", self.aero_gap.clamp(-32, 48));
        set_num!("General", "AeroHoffset", self.aero_horizontal);
        set_num!("General", "AeroVoffset", self.aero_vertical);
        set_num!("AeroSnap", "ExpandLeftKey", self.aero_keys[0]);
        set_num!("AeroSnap", "ExpandRightKey", self.aero_keys[1]);
        set_num!("AeroSnap", "ExpandUpKey", self.aero_keys[2]);
        set_num!("AeroSnap", "ExpandDownKey", self.aero_keys[3]);
        set_num!("AeroSnap", "EdgeEditorVersion", 3u8);
        ini.with_section(Some("AeroSnap"))
            .set("EmptyBehavior", self.aero_empty_behavior.clone());
        let aero_ids: Vec<String> = self
            .aero_monitors
            .iter()
            .map(|profile| normalize_monitor_id(&profile.monitor_id))
            .collect();
        let zone_ids: Vec<String> = self
            .zone_monitors
            .iter()
            .map(|profile| normalize_monitor_id(&profile.monitor_id))
            .collect();
        let stale_monitor_sections: Vec<String> = ini
            .iter()
            .filter_map(|(section_name, _)| {
                let section_name = section_name?;
                if let Some(raw) = section_name.strip_prefix("AeroMonitor:") {
                    let normalized = normalize_monitor_id(raw);
                    (normalized != raw && aero_ids.contains(&normalized))
                        .then(|| section_name.to_owned())
                } else if let Some(raw) = section_name.strip_prefix("ZoneMonitor:") {
                    let normalized = normalize_monitor_id(raw);
                    (normalized != raw && zone_ids.contains(&normalized))
                        .then(|| section_name.to_owned())
                } else {
                    None
                }
            })
            .collect();
        for section in stale_monitor_sections {
            ini.delete(Some(section.as_str()));
        }
        for profile in &self.aero_monitors {
            let section = format!("AeroMonitor:{}", normalize_monitor_id(&profile.monitor_id));
            write_percent_list(&mut ini, &section, "MainX", &profile.main_x);
            write_percent_list(&mut ini, &section, "MainY", &profile.main_y);
            write_edge_layout(&mut ini, &section, "Top", &profile.top);
            write_edge_layout(&mut ini, &section, "Bottom", &profile.bottom);
            write_edge_layout(&mut ini, &section, "Left", &profile.left);
            write_edge_layout(&mut ini, &section, "Right", &profile.right);
        }
        set_num!("General", "MoveTrans", self.drag_opacity);
        set_num!("Performance", "RezTimer", self.resize_timer);
        set_num!("Input", "LongClickMoveDelay", self.click_delay);
        set_num!("Input", "DragDeadzone", self.drag_deadzone.clamp(0, 40));
        set_num!("Input", "OpacityStep", self.opacity_step.clamp(1, 25));
        set_num!("Input", "VolumeStep", self.volume_step.clamp(1, 25));
        ini.with_section(Some("Input"))
            .set("AlternateModifier", self.alternate_modifier.clone());
        set_bool!("Input", "HotclickMiddle", self.hotclick_middle);
        set_bool!("Input", "HotclickX1", self.hotclick_x1);
        set_bool!("Input", "HotclickX2", self.hotclick_x2);
        set_bool!("Input", "LongLeftClickMove", self.long_left_click_move);
        ini.with_section(Some("Input"))
            .set("LongMoveAction", self.long_move_action.clone());
        ini.with_section(Some("Input"))
            .set("LongResizeAction", self.long_resize_action.clone());
        ini.with_section(Some("Input"))
            .set("OpacityScope", self.opacity_scope.clone());
        ini.with_section(Some("Input"))
            .set("VolumeScope", self.volume_scope.clone());
        ini.with_section(Some("Input"))
            .set("KillSafety", self.kill_safety.clone());
        set_num!("Zones", "InterZone", self.zone_gap);
        for profile in &self.zone_monitors {
            let section = format!("ZoneMonitor:{}", normalize_monitor_id(&profile.monitor_id));
            ini.with_section(Some(&section))
                .set("Columns", profile.columns.to_string());
            ini.with_section(Some(&section))
                .set("Rows", profile.rows.to_string());
            ini.with_section(Some(&section))
                .set("SplitX1", profile.split_x[0].to_string());
            ini.with_section(Some(&section))
                .set("SplitX2", profile.split_x[1].to_string());
            ini.with_section(Some(&section))
                .set("SplitY1", profile.split_y[0].to_string());
            ini.with_section(Some(&section))
                .set("SplitY2", profile.split_y[1].to_string());
        }
        ini.with_section(Some("General"))
            .set("Language", self.language.clone());
        ini.with_section(Some("General"))
            .set("UiTheme", self.ui_theme.clone());
        ini.with_section(Some("General"))
            .set("CenterMode", self.center_mode.clone());
        ini.with_section(Some("General"))
            .set("SnapMode", self.snap_mode.clone());
        set_num!(
            "General",
            "AutoSnap",
            match self.snap_mode.as_str() {
                "Off" | "Выключено" => 0,
                "Screen" | "КРАЯ" | "Только края" | "К краям экрана" => 1,
                "Inside" | "ПРИЛОЖЕНИЯ ВНУТРИ" | "ЭКРАН + ВНУТРЕННИЕ КРАЯ" =>
                    3,
                "Applications" | "ПРИЛОЖЕНИЯ" | "Приложения" => 4,
                _ if !self.snap_enabled => 0,
                _ => 2,
            }
        );
        set_num!(
            "General",
            "ResizeCenter",
            match self.center_mode.as_str() {
                "BottomRight" | "Правый нижний угол" | "За нижний правый угол" =>
                    0,
                "Move" | "Перемещение" | "Перемещать" => 2,
                "ClosestSide" | "Ближайшая сторона" | "Ближайшая сторона (диагонали)" =>
                    3,
                _ => 1,
            }
        );
        ini.with_section(Some("Input"))
            .set("MoveResizeInvert", self.inversion.clone());
        ini.with_section(Some("Input"))
            .set("KillKeys", self.kill_keys.clone());
        for (key, active) in [
            "LAlt", "RAlt", "LWin", "RWin", "LCtrl", "RCtrl", "LShift", "RShift",
        ]
        .iter()
        .zip(self.activation_keys)
        {
            ini.with_section(Some("Input"))
                .set(format!("Activate{key}"), if active { "1" } else { "0" });
        }
        ini.with_section(Some("Input")).set(
            "ActivateShift",
            if self.activation_keys[6] || self.activation_keys[7] {
                "1"
            } else {
                "0"
            },
        );
        for (input, action) in &self.actions {
            ini.with_section(Some("MouseBindings"))
                .set(input.clone(), action.clone());
        }
        for (context_index, context) in self.mouse_contexts.iter().take(5).enumerate() {
            let section = format!("MouseBindings:{}", MOUSE_CONTEXT_NAMES[context_index]);
            for (input, action) in &context.bindings {
                ini.with_section(Some(&section))
                    .set(input.clone(), action.clone());
            }
            ini.with_section(Some(&section)).set(
                "WithoutHotkey",
                if context.title_without_hotkey {
                    "1"
                } else {
                    "0"
                },
            );
            ini.with_section(Some(&section)).set(
                "WithHotkey",
                if context.title_with_hotkey { "1" } else { "0" },
            );
        }
        if let Some(hotkeys_section) = ini.section_mut(Some("Hotkeys")) {
            let stale: Vec<String> = hotkeys_section
                .iter()
                .map(|(k, _)| k.to_owned())
                .filter(|k| is_hotkey_schema_key(k))
                .collect();
            for key in stale {
                let _ = hotkeys_section.remove(&key);
            }
        }
        ini.with_section(Some("Hotkeys"))
            .set("Count", self.hotkeys.len().to_string());
        for (index, item) in self.hotkeys.iter().enumerate() {
            ini.with_section(Some("Hotkeys")).set(
                format!("Item{index}"),
                format!("{}=>{}", item.chord, item.action),
            );
            ini.with_section(Some("Hotkeys")).set(
                format!("Item{index}ApplyToPointer"),
                if item.apply_to_pointed_window {
                    "1"
                } else {
                    "0"
                },
            );
        }
        let mut output = Vec::new();
        ini.write_to_policy(&mut output, ini::EscapePolicy::Basics)
            .map_err(|error| error.to_string())?;
        if let Some(original) = original {
            write_backup(path, &original)?;
        }
        write_atomic(path, &output)
    }

    pub fn ensure_aero_monitor(&mut self, monitor_id: &str) {
        let monitor_id = normalize_monitor_id(monitor_id);
        if !self
            .aero_monitors
            .iter()
            .any(|profile| normalize_monitor_id(&profile.monitor_id) == monitor_id)
        {
            self.aero_monitors
                .push(AeroMonitorLayout::default_for(monitor_id));
        }
    }
}

fn append_path_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(suffix);
    PathBuf::from(value)
}

fn backup_corrupt_file(path: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    let base = append_path_suffix(path, ".corrupt.bak");
    let candidate = if !base.exists()
        || std::fs::read(&base)
            .map(|existing| existing == bytes)
            .unwrap_or(false)
    {
        base
    } else {
        (1usize..)
            .map(|index| append_path_suffix(path, &format!(".corrupt.{index}.bak")))
            .find(|candidate| {
                !candidate.exists()
                    || std::fs::read(candidate)
                        .map(|existing| existing == bytes)
                        .unwrap_or(false)
            })
            .unwrap_or_else(|| append_path_suffix(path, ".corrupt.bak"))
    };
    std::fs::write(&candidate, bytes)
        .map_err(|error| format!("{}: {error}", candidate.display()))?;
    Ok(candidate)
}

/// Read an existing INI and return its raw bytes for backup/migration.
/// `Ok(None)` means the file does not exist. Read/parse errors are returned
/// after preserving a `.corrupt*.bak` copy of the bytes that could be read.
fn read_existing_ini(path: &Path) -> Result<Option<(Ini, Vec<u8>)>, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!("не удалось прочитать {}: {error}", path.display()));
        }
    };
    let without_bom = bytes
        .strip_prefix(&[0xEFu8, 0xBB, 0xBF][..])
        .unwrap_or(&bytes);
    let text = match std::str::from_utf8(without_bom) {
        Ok(text) => text,
        Err(error) => {
            let backup = backup_corrupt_file(path, &bytes);
            let backup_note = match backup {
                Ok(backup) => format!("; резервная копия: {}", backup.display()),
                Err(error) => format!("; резервную копию создать не удалось: {error}"),
            };
            return Err(format!(
                "файл {} не является корректным UTF-8 INI: {error}{backup_note}",
                path.display()
            ));
        }
    };
    match Ini::load_from_str(text) {
        Ok(ini) => Ok(Some((ini, bytes))),
        Err(error) => {
            let backup = backup_corrupt_file(path, &bytes);
            let backup_note = match backup {
                Ok(backup) => format!("; резервная копия: {}", backup.display()),
                Err(error) => format!("; резервную копию создать не удалось: {error}"),
            };
            Err(format!(
                "не удалось разобрать {}: {error}{backup_note}",
                path.display()
            ))
        }
    }
}

fn write_backup(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let backup = append_path_suffix(path, ".bak");
    std::fs::write(&backup, bytes)
        .map_err(|error| format!("не удалось записать {}: {error}", backup.display()))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let temp = append_path_suffix(path, &format!(".tmp-{}-{nonce}", std::process::id()));
    let result = (|| -> Result<(), String> {
        std::fs::write(&temp, bytes)
            .map_err(|error| format!("не удалось записать {}: {error}", temp.display()))?;
        std::fs::OpenOptions::new()
            .write(true)
            .open(&temp)
            .and_then(|file| file.sync_all())
            .map_err(|error| format!("не удалось синхронизировать {}: {error}", temp.display()))?;
        replace_file(&temp, path)
            .map_err(|error| format!("не удалось заменить {}: {error}", path.display()))
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

#[cfg(target_os = "windows")]
fn replace_file(source: &Path, target: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
    }

    let source: Vec<u16> = source
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let target: Vec<u16> = target
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH
    let replaced = unsafe { MoveFileExW(source.as_ptr(), target.as_ptr(), 0x1 | 0x8) };
    if replaced == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
fn replace_file(source: &Path, target: &Path) -> std::io::Result<()> {
    std::fs::rename(source, target)
}

fn is_rule_schema_key(key: &str) -> bool {
    let Some(rest) = key.strip_prefix('R') else {
        return false;
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0
        && matches!(
            &rest[digits..],
            "Enabled"
                | "Process"
                | "Title"
                | "Class"
                | "Match"
                | "Move"
                | "Resize"
                | "Snap"
                | "Wheel"
                | "Protect"
                | "Mdi"
                | "Note"
        )
}

fn is_hotkey_schema_key(key: &str) -> bool {
    let Some(rest) = key.strip_prefix("Item") else {
        return false;
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0 && matches!(&rest[digits..], "" | "ApplyToPointer")
}

fn parse_percent_list(value: &str, fallback: &[u8]) -> Vec<u8> {
    let mut values: Vec<u8> = value
        .split(',')
        .filter_map(|part| part.trim().parse::<u8>().ok())
        .map(|part| part.clamp(5, 95))
        .collect();
    values.sort_unstable();
    values.dedup();
    if values.is_empty() {
        fallback.to_vec()
    } else {
        values
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_context_selection_prefers_gesture_then_title_then_alternate() {
        assert_eq!(mouse_context_index(0, true, false, false, false), 3);
        assert_eq!(mouse_context_index(0, false, true, false, false), 4);
        assert_eq!(mouse_context_index(0, false, false, true, true), 2);
        assert_eq!(mouse_context_index(0, false, false, false, true), 1);
        assert_eq!(mouse_context_index(0, false, false, false, false), 0);
    }

    #[test]
    fn drag_contexts_are_inert_and_opaque_by_default() {
        let settings = Settings::default();
        assert_eq!(settings.drag_opacity, 100);
        for context in &settings.mouse_contexts[3..5] {
            assert!(
                context
                    .bindings
                    .iter()
                    .all(|(_, action)| action == "Nothing")
            );
        }
    }

    #[test]
    fn all_mouse_contexts_round_trip_through_ini() {
        let path = std::env::temp_dir().join(format!(
            "rustsnap-mouse-contexts-{}-{}.ini",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut settings = Settings::default();
        for (index, context) in settings.mouse_contexts.iter_mut().enumerate() {
            context.bindings[0].1 = format!("Action{index}");
            context.bindings[6].1 = format!("Wheel{index}");
            context.title_without_hotkey = index % 2 == 0;
            context.title_with_hotkey = index % 2 != 0;
        }
        settings.alternate_modifier = "Ctrl".into();
        settings.hotclick_middle = true;
        settings.hotclick_x1 = true;
        settings.long_resize_action = "Center".into();
        settings.drag_deadzone = 17;
        settings.opacity_step = 9;
        settings.volume_step = 12;
        settings.kill_safety = "Shift".into();
        settings.activation_keys = [true, false, false, true, true, false, false, true];
        settings.use_multiple_activation_keys = true;
        settings.action_without_click = "Maximize".into();
        settings.block_alt_menu = true;
        settings.pause_scroll_lock = true;
        settings.hotkeys = vec![
            Hotkey {
                chord: "LEFT ALT+RIGHT CTRL+F2".into(),
                action: "Close".into(),
                apply_to_pointed_window: true,
            },
            Hotkey {
                chord: "SHIFT+F3".into(),
                action: "AlwaysOnTop".into(),
                apply_to_pointed_window: false,
            },
        ];
        settings.save(&path).unwrap();
        let loaded = Settings::load(&path);
        assert_eq!(loaded.mouse_contexts, settings.mouse_contexts);
        assert_eq!(loaded.alternate_modifier, settings.alternate_modifier);
        assert_eq!(loaded.hotclick_middle, settings.hotclick_middle);
        assert_eq!(loaded.hotclick_x1, settings.hotclick_x1);
        assert_eq!(loaded.long_resize_action, settings.long_resize_action);
        assert_eq!(loaded.drag_deadzone, settings.drag_deadzone);
        assert_eq!(loaded.opacity_step, settings.opacity_step);
        assert_eq!(loaded.volume_step, settings.volume_step);
        assert_eq!(loaded.kill_safety, settings.kill_safety);
        assert_eq!(loaded.activation_keys, settings.activation_keys);
        assert_eq!(
            loaded.use_multiple_activation_keys,
            settings.use_multiple_activation_keys
        );
        assert_eq!(loaded.action_without_click, settings.action_without_click);
        assert_eq!(loaded.block_alt_menu, settings.block_alt_menu);
        assert_eq!(loaded.pause_scroll_lock, settings.pause_scroll_lock);
        assert_eq!(loaded.hotkeys, settings.hotkeys);
        let _ = std::fs::remove_file(path);
    }
}

fn write_percent_list(ini: &mut Ini, section: &str, key: &str, values: &[u8]) {
    ini.with_section(Some(section)).set(
        key,
        values
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(","),
    );
}

fn parse_page_order(value: &str) -> [u8; 7] {
    let parsed: Vec<u8> = value
        .split(',')
        .filter_map(|part| part.trim().parse::<u8>().ok())
        .collect();
    if parsed.len() != 7 {
        return [0, 1, 2, 3, 4, 5, 6];
    }
    let mut seen = [false; 7];
    for page in &parsed {
        let Some(used) = seen.get_mut(*page as usize) else {
            return [0, 1, 2, 3, 4, 5, 6];
        };
        if *used {
            return [0, 1, 2, 3, 4, 5, 6];
        }
        *used = true;
    }
    let mut result = [0; 7];
    result.copy_from_slice(&parsed);
    result
}

fn read_edge_layout(ini: &Ini, section: &str, prefix: &str, edge: &mut AeroEdgeLayout) {
    let dividers_key = format!("{prefix}Dividers");
    let depths_key = format!("{prefix}DepthStops");
    let default_key = format!("{prefix}DefaultDepth");
    if let Some(value) = ini
        .section(Some(section))
        .and_then(|properties| properties.get(&dividers_key))
    {
        edge.dividers = parse_percent_list(value, &[]);
    }
    if let Some(value) = ini
        .section(Some(section))
        .and_then(|properties| properties.get(&depths_key))
    {
        edge.depth_stops = parse_percent_list(value, &[25, 50, 75, 100]);
        if !edge.depth_stops.contains(&100) {
            edge.depth_stops.push(100);
            edge.depth_stops.sort_unstable();
        }
    }
    edge.default_depth = read_num(ini, section, &default_key, edge.default_depth).clamp(5, 100);
}

fn write_edge_layout(ini: &mut Ini, section: &str, prefix: &str, edge: &AeroEdgeLayout) {
    let mut props = ini.with_section(Some(section));
    props.set(
        format!("{prefix}Dividers"),
        edge.dividers
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(","),
    );
    props.set(
        format!("{prefix}DepthStops"),
        edge.depth_stops
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(","),
    );
    props.set(
        format!("{prefix}DefaultDepth"),
        edge.default_depth.to_string(),
    );
}

fn read_string(ini: &Ini, section: &str, key: &str, default: &str) -> String {
    ini.section(Some(section))
        .and_then(|properties| properties.get(key))
        .unwrap_or(default)
        .to_owned()
}

fn read_bool(ini: &Ini, section: &str, key: &str, default: bool) -> bool {
    ini.section(Some(section))
        .and_then(|properties| properties.get(key))
        .map(|value| {
            matches!(
                value.to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(default)
}

fn read_num<T: std::str::FromStr + Copy>(ini: &Ini, section: &str, key: &str, default: T) -> T {
    ini.section(Some(section))
        .and_then(|properties| properties.get(key))
        .and_then(|value| value.parse::<T>().ok())
        .unwrap_or(default)
}

fn read_center_zone_percent(ini: &Ini, default: u8) -> u8 {
    read_num(ini, "General", "CenterZonePercent", default).min(100)
}

fn read_list(ini: &Ini, section: &str, key: &str, default: &[String]) -> Vec<String> {
    ini.section(Some(section))
        .and_then(|properties| properties.get(key))
        .map(|value| {
            value
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_else(|| default.to_vec())
}

fn read_rules(ini: &Ini, count: usize) -> Vec<WindowRule> {
    let mut rules = Vec::with_capacity(count.min(MAX_RULES));
    for index in 0..count.min(MAX_RULES) {
        let prefix = format!("R{index}");
        let read = |suffix: &str| read_string(ini, "Rules", &format!("{prefix}{suffix}"), "");
        let optional = |suffix: &str| {
            let value = read(suffix);
            (!value.is_empty()).then_some(value)
        };
        let flags = RuleFlags {
            block_move: read_bool(ini, "Rules", &format!("{prefix}Move"), false),
            block_resize: read_bool(ini, "Rules", &format!("{prefix}Resize"), false),
            block_snap: read_bool(ini, "Rules", &format!("{prefix}Snap"), false),
            block_wheel: read_bool(ini, "Rules", &format!("{prefix}Wheel"), false),
            protect_kill_pause: read_bool(ini, "Rules", &format!("{prefix}Protect"), false),
            treat_mdi_as_normal: read_bool(ini, "Rules", &format!("{prefix}Mdi"), false),
        };
        rules.push(WindowRule {
            enabled: read_bool(ini, "Rules", &format!("{prefix}Enabled"), true),
            process_pattern: optional("Process"),
            title_pattern: optional("Title"),
            class_pattern: optional("Class"),
            match_kind: MatchKind::from_ini(&read("Match")),
            flags,
            note: read("Note"),
        });
    }
    rules
}

#[derive(Clone, Copy)]
enum LegacyRuleKind {
    Process,
    Window,
    Wheel,
    Mdi,
    Protect,
}

fn migrate_legacy_rules(ini: &Ini) -> (ListMode, Vec<WindowRule>) {
    let mut mode = if read_bool(ini, "Blacklist", "Whitelist", false) {
        ListMode::Whitelist
    } else {
        ListMode::Blacklist
    };
    let mut rules = default_window_rules();
    let sources = [
        ("Blacklist", "Processes", LegacyRuleKind::Process),
        ("Blacklist", "ProcessBlacklist", LegacyRuleKind::Process),
        ("ProcessBlacklist", "Processes", LegacyRuleKind::Process),
        ("ProcessBlacklist", "Items", LegacyRuleKind::Process),
        ("ProcessBlacklist", "Blacklist", LegacyRuleKind::Process),
        ("Blacklist", "Windows", LegacyRuleKind::Window),
        ("Blacklist", "Scroll", LegacyRuleKind::Wheel),
        ("Blacklist", "MDIs", LegacyRuleKind::Mdi),
        ("MDIs", "Classes", LegacyRuleKind::Mdi),
        ("MDIs", "Items", LegacyRuleKind::Mdi),
        ("MDIs", "Windows", LegacyRuleKind::Mdi),
        ("Blacklist", "Pause", LegacyRuleKind::Protect),
        ("PauseBL", "Processes", LegacyRuleKind::Protect),
        ("PauseBL", "Items", LegacyRuleKind::Protect),
    ];
    for (section, key, kind) in sources {
        for value in read_list(ini, section, key, &[]) {
            if value == "*|*" && read_bool(ini, "Blacklist", "Whitelist", false) {
                mode = ListMode::Whitelist;
            }
            if let Some(rule) = legacy_rule(&value, kind) {
                if !rules
                    .iter()
                    .any(|existing| same_migrated_rule(existing, &rule))
                {
                    rules.push(rule);
                }
            }
        }
    }
    (mode, rules)
}

fn same_pattern(left: &Option<String>, right: &Option<String>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left.eq_ignore_ascii_case(right),
        (None, None) => true,
        _ => false,
    }
}

fn same_migrated_rule(left: &WindowRule, right: &WindowRule) -> bool {
    left.flags == right.flags
        && left.match_kind == right.match_kind
        && same_pattern(&left.process_pattern, &right.process_pattern)
        && same_pattern(&left.title_pattern, &right.title_pattern)
        && same_pattern(&left.class_pattern, &right.class_pattern)
}

fn legacy_flags(kind: LegacyRuleKind) -> RuleFlags {
    match kind {
        LegacyRuleKind::Process => RuleFlags::all_window_actions(),
        // AltSnap's window blacklist disables move/resize; it has a separate
        // Scroll list, so wheel is intentionally not blocked here.
        LegacyRuleKind::Window => RuleFlags {
            block_move: true,
            block_resize: true,
            block_snap: true,
            ..RuleFlags::default()
        },
        LegacyRuleKind::Wheel => RuleFlags {
            block_wheel: true,
            ..RuleFlags::default()
        },
        LegacyRuleKind::Mdi => RuleFlags {
            treat_mdi_as_normal: true,
            ..RuleFlags::default()
        },
        LegacyRuleKind::Protect => RuleFlags {
            protect_kill_pause: true,
            ..RuleFlags::default()
        },
    }
}

fn legacy_window_part(part: &str) -> Option<String> {
    (!part.is_empty() && part != "*").then(|| part.to_owned())
}

/// AltSnap supports `exe:title|class`. Only treat text before `:` as an exe
/// when it looks like an executable name, so titles containing colons survive.
fn split_legacy_exe(pattern: &str) -> (Option<&str>, &str) {
    if let Some((head, tail)) = pattern.split_once(':')
        && head.to_ascii_lowercase().ends_with(".exe")
    {
        return (Some(head), tail);
    }
    (None, pattern)
}

fn legacy_rule(value: &str, kind: LegacyRuleKind) -> Option<WindowRule> {
    let pattern = value.trim();
    if pattern.is_empty() {
        return None;
    }
    let flags = legacy_flags(kind);
    let (process, rest) = split_legacy_exe(pattern);
    let note = if matches!(kind, LegacyRuleKind::Mdi) {
        "Migrated MDI rule"
    } else {
        "Migrated INI rule"
    };
    let mut rule = if let Some((title, class_name)) = rest.split_once('|') {
        let title = legacy_window_part(title);
        let class_name = legacy_window_part(class_name);
        if process.is_none() && title.is_none() && class_name.is_none() {
            WindowRule::process("*", flags.clone(), "Migrated legacy wildcard")
        } else {
            WindowRule {
                enabled: true,
                process_pattern: process.map(str::to_owned),
                title_pattern: title,
                class_pattern: class_name,
                match_kind: MatchKind::Glob,
                flags: flags.clone(),
                note: note.into(),
            }
        }
    } else if let Some(process) = process {
        if rest.is_empty() || rest == "*" {
            WindowRule::process(process, flags.clone(), note)
        } else if matches!(kind, LegacyRuleKind::Mdi) {
            WindowRule {
                enabled: true,
                process_pattern: Some(process.into()),
                title_pattern: None,
                class_pattern: Some(rest.into()),
                match_kind: MatchKind::Glob,
                flags: flags.clone(),
                note: note.into(),
            }
        } else {
            WindowRule {
                enabled: true,
                process_pattern: Some(process.into()),
                title_pattern: Some(rest.into()),
                class_pattern: None,
                match_kind: MatchKind::Glob,
                flags: flags.clone(),
                note: note.into(),
            }
        }
    } else {
        match kind {
            LegacyRuleKind::Process => WindowRule::process(pattern, flags.clone(), note),
            LegacyRuleKind::Mdi => WindowRule::window(
                None,
                Some(pattern.into()),
                flags.clone(),
                "Migrated MDI rule",
            ),
            LegacyRuleKind::Wheel | LegacyRuleKind::Protect
                if pattern.to_ascii_lowercase().ends_with(".exe") =>
            {
                WindowRule::process(pattern, flags.clone(), note)
            }
            _ => WindowRule::window(Some(pattern.into()), None, flags.clone(), note),
        }
    };
    rule.match_kind = if pattern.contains('*') || pattern.contains('?') {
        MatchKind::Glob
    } else {
        MatchKind::Exact
    };
    Some(rule)
}

#[cfg(test)]
mod center_zone_config_tests {
    use super::*;

    #[test]
    fn legacy_center_settings_do_not_expand_to_full_window() {
        let ini = Ini::load_from_str("[General]\nCenterSquarePercent=100\nCenterFraction=33\n")
            .expect("legacy ini parses");
        assert_eq!(read_center_zone_percent(&ini, 33), 33);
    }

    #[test]
    fn new_center_zone_setting_is_used_and_clamped() {
        let ini = Ini::load_from_str("[General]\nCenterZonePercent=80\n").expect("ini parses");
        assert_eq!(read_center_zone_percent(&ini, 33), 80);

        let ini = Ini::load_from_str("[General]\nCenterZonePercent=255\n").expect("ini parses");
        assert_eq!(read_center_zone_percent(&ini, 33), 100);
    }
}

#[cfg(test)]
mod rule_migration_tests {
    use super::*;

    #[test]
    fn legacy_ini_sections_migrate_to_typed_rules() {
        let ini = Ini::load_from_str(
            "[Blacklist]\nWhitelist=0\nProcesses=Notepad.exe,editor*.exe\nWindows=Design|MainWnd\nScroll=browser.exe\nMDIs=LegacyMdi\nPause=helper.exe\n",
        ).expect("legacy ini parses");
        let (mode, rules) = migrate_legacy_rules(&ini);
        assert_eq!(mode, ListMode::Blacklist);
        assert!(
            rules
                .iter()
                .any(|rule| rule.process_pattern.as_deref() == Some("Notepad.exe"))
        );
        assert!(
            rules
                .iter()
                .any(|rule| rule.title_pattern.as_deref() == Some("Design")
                    && rule.class_pattern.as_deref() == Some("MainWnd"))
        );
        assert!(
            rules.iter().any(|rule| rule.flags.block_wheel
                && rule.process_pattern.as_deref() == Some("browser.exe"))
        );
        assert!(rules.iter().any(|rule| rule.flags.treat_mdi_as_normal
            && rule.class_pattern.as_deref() == Some("LegacyMdi")));
        assert!(rules.iter().any(|rule| rule.flags.protect_kill_pause
            && rule.process_pattern.as_deref() == Some("helper.exe")));
    }

    #[test]
    fn legacy_wildcard_whitelist_is_migrated_as_a_real_wildcard_rule() {
        let ini = Ini::load_from_str("[Blacklist]\nWhitelist=1\nWindows=*|*\n")
            .expect("legacy ini parses");
        let (mode, rules) = migrate_legacy_rules(&ini);
        assert_eq!(mode, ListMode::Whitelist);
        assert!(
            rules
                .iter()
                .any(|rule| rule.process_pattern.as_deref() == Some("*") && rule.flags.block_move)
        );
    }

    #[test]
    fn typed_rules_round_trip_through_ini() {
        let path = std::env::temp_dir().join(format!("rustsnap-rules-{}.ini", std::process::id()));
        let mut settings = Settings::default();
        settings.list_mode = ListMode::Whitelist;
        settings.rules = vec![WindowRule {
            enabled: false,
            process_pattern: Some("editor*.exe".into()),
            title_pattern: None,
            class_pattern: None,
            match_kind: MatchKind::Glob,
            flags: RuleFlags {
                block_move: true,
                block_wheel: true,
                ..RuleFlags::default()
            },
            note: "test rule".into(),
        }];
        settings.save(&path).expect("save rules");
        let loaded = Settings::load(&path);
        let _ = std::fs::remove_file(path);
        assert_eq!(loaded.list_mode, ListMode::Whitelist);
        assert_eq!(loaded.rules, settings.rules);
    }
}

#[cfg(test)]
mod v160_tests {
    use super::*;
    use crate::matcher::RuleMatcher;
    use crate::window_probe::WindowProbe;

    fn temp_path(name: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "rustsnap-v160-{name}-{}-{nonce}.ini",
            std::process::id()
        ))
    }

    fn cleanup(path: &Path) {
        let _ = std::fs::remove_file(path);
        for suffix in [".bak", ".corrupt.bak", ".corrupt.1.bak"] {
            let _ = std::fs::remove_file(append_path_suffix(path, suffix));
        }
    }

    fn load_text(name: &str, text: &str) -> (PathBuf, Settings) {
        let path = temp_path(name);
        std::fs::write(&path, text).expect("write test ini");
        let settings = Settings::load(&path);
        (path, settings)
    }

    #[test]
    fn default_title_context_does_not_capture_alt_clicks() {
        let settings = Settings::default();
        let title = &settings.mouse_contexts[2];
        assert!(!title.title_with_hotkey);
        assert!(!title.title_without_hotkey);
        assert!(title.bindings.iter().all(|(_, action)| action == "Nothing"));
        // Mirrors platform.rs: a title context is selected only when its
        // corresponding flag is enabled.
        let title_hit = true;
        let activated = true;
        let title_branch = title_hit
            && ((activated && title.title_with_hotkey)
                || (!activated && title.title_without_hotkey));
        assert!(!title_branch);
        let context = if title_branch {
            2
        } else {
            mouse_context_index(0, false, false, false, false)
        };
        assert_eq!(context, 0);
        let primary = &settings.mouse_contexts[context];
        assert_eq!(primary.action("ЛКМ"), "Move");
        assert_eq!(primary.action("ПКМ"), "Resize");
        let alternate = &settings.mouse_contexts[mouse_context_index(0, false, false, false, true)];
        assert_eq!(alternate.action("ЛКМ"), "Move");
        assert_eq!(alternate.action("ПКМ"), "Resize");
    }

    #[test]
    fn legacy_scopes_are_normalized_on_load() {
        let (path, settings) = load_text(
            "scopes",
            "[Input]\nOpacityScope=Selected\nVolumeScope=Application\n",
        );
        assert_eq!(settings.opacity_scope, "Window");
        assert_eq!(settings.volume_scope, "System");
        cleanup(&path);
    }

    #[test]
    fn smart_aero_flags_round_trip_and_normalize() {
        for (smart, smarter, expected) in [
            (false, true, (false, false)),
            (true, true, (true, true)),
            (true, false, (true, false)),
        ] {
            let mut settings = Settings::default();
            settings.smart_aero = smart;
            settings.smarter_aero = smarter;
            let path = temp_path("smart-aero");
            let _ = std::fs::remove_file(&path);
            settings.save(&path).expect("save smart aero");
            let loaded = Settings::load(&path);
            assert_eq!((loaded.smart_aero, loaded.smarter_aero), expected);
            cleanup(&path);
        }
        let (path, settings) = load_text(
            "smart-aero-legacy",
            "[General]\nSmartAero=0\nSmarterAero=1\n",
        );
        assert!(!settings.smart_aero);
        assert!(!settings.smarter_aero);
        cleanup(&path);
    }

    #[test]
    fn monitor_ids_are_normalized_and_legacy_alias_sections_are_removed() {
        let path = temp_path("monitor-normalization");
        let mut ini = Ini::new();
        ini.with_section(Some("AeroMonitor:DISPLAY1"))
            .set("MainX", "10");
        ini.with_section(Some("AeroMonitor:\\\\.\\DISPLAY1"))
            .set("MainX", "20");
        ini.with_section(Some("ZoneMonitor:DISPLAY1"))
            .set("Columns", "1");
        ini.with_section(Some("ZoneMonitor:\\\\.\\DISPLAY1"))
            .set("Columns", "3");
        ini.write_to_file(&path).expect("write monitor ini");

        let settings = Settings::load(&path);
        assert_eq!(settings.aero_monitors.len(), 1);
        assert_eq!(settings.aero_monitors[0].monitor_id, "\\\\.\\DISPLAY1");
        assert_eq!(settings.aero_monitors[0].main_x, vec![20]);
        assert_eq!(settings.zone_monitors.len(), 1);
        assert_eq!(settings.zone_monitors[0].monitor_id, "\\\\.\\DISPLAY1");
        assert_eq!(settings.zone_monitors[0].columns, 3);

        settings.save(&path).expect("save monitor ini");
        let saved = Ini::load_from_file(&path).expect("read saved ini");
        assert!(saved.section(Some("AeroMonitor:DISPLAY1")).is_none());
        assert!(saved.section(Some("ZoneMonitor:DISPLAY1")).is_none());
        assert!(saved.section(Some("AeroMonitor:\\\\.\\DISPLAY1")).is_some());
        assert!(saved.section(Some("ZoneMonitor:\\\\.\\DISPLAY1")).is_some());

        let mut settings = Settings::default();
        settings.ensure_aero_monitor("DISPLAY2");
        settings.ensure_aero_monitor("\\\\.\\DISPLAY2");
        settings.ensure_zone_monitor("display3");
        settings.ensure_zone_monitor("\\\\.\\DISPLAY3");
        assert_eq!(
            settings
                .aero_monitors
                .iter()
                .filter(|profile| profile.monitor_id == "\\\\.\\DISPLAY2")
                .count(),
            1
        );
        assert_eq!(
            settings
                .zone_monitors
                .iter()
                .filter(|profile| profile.monitor_id == "\\\\.\\DISPLAY3")
                .count(),
            1
        );
        cleanup(&path);
    }

    #[test]
    fn corrupt_ini_is_backed_up_loaded_with_error_and_not_overwritten() {
        let path = temp_path("corrupt");
        let bad = b"[General\nAutoStart=1\nCustomKey=keepme\n";
        std::fs::write(&path, bad).expect("write corrupt ini");

        let settings = Settings::load(&path);
        assert!(settings.load_error.is_some());
        assert!(!settings.auto_start);
        let backup = append_path_suffix(&path, ".corrupt.bak");
        assert_eq!(std::fs::read(&backup).expect("corrupt backup"), bad);

        let error = settings.save(&path).expect_err("guard save");
        assert!(error.contains("остановлено"));
        assert_eq!(std::fs::read(&path).expect("original"), bad);

        // Even a fresh default Settings must not overwrite an existing bad file.
        assert!(Settings::default().save(&path).is_err());
        assert_eq!(
            std::fs::read(&path).expect("original after second save"),
            bad
        );
        cleanup(&path);
    }

    #[test]
    fn save_writes_backup_preserves_unknown_keys_and_uses_atomic_temp() {
        let path = temp_path("atomic");
        let original = "[General]\nAutoStart=1\nUserKey=keep\n";
        std::fs::write(&path, original).expect("write original ini");
        let mut settings = Settings::load(&path);
        assert!(settings.load_error.is_none());
        settings.auto_start = false;
        settings.save(&path).expect("save atomic");

        let saved = Ini::load_from_file(&path).expect("read atomic result");
        let general = saved.section(Some("General")).expect("general section");
        assert_eq!(general.get("AutoStart"), Some("0"));
        assert_eq!(general.get("UserKey"), Some("keep"));
        let backup = append_path_suffix(&path, ".bak");
        assert_eq!(std::fs::read_to_string(&backup).expect("backup"), original);
        let file_name = path.file_name().unwrap().to_string_lossy().into_owned();
        let parent = path.parent().expect("temp parent");
        assert!(
            !std::fs::read_dir(parent)
                .expect("read temp dir")
                .filter_map(Result::ok)
                .any(|entry| {
                    entry
                        .file_name()
                        .to_string_lossy()
                        .starts_with(&format!("{file_name}.tmp-"))
                })
        );
        cleanup(&path);
    }

    #[test]
    fn save_creates_missing_file_without_backup() {
        let path = temp_path("missing");
        let _ = std::fs::remove_file(&path);
        let settings = Settings::load(&path);
        assert!(settings.load_error.is_none());
        settings.save(&path).expect("create config");
        assert!(path.exists());
        assert!(!append_path_suffix(&path, ".bak").exists());
        cleanup(&path);
    }

    #[test]
    fn rule_cleanup_only_removes_schema_keys_and_backup_keeps_old_content() {
        let (path, settings) = load_text(
            "rule-cleanup",
            "[Rules]\nSchema=1\nMode=Blacklist\nCount=0\nR15Enabled=1\nR15Process=old.exe\nR2D2=keepme\n",
        );
        assert_eq!(settings.rules.len(), 0);
        settings.save(&path).expect("save cleaned rules");
        let saved = Ini::load_from_file(&path).expect("saved rules");
        let rules = saved.section(Some("Rules")).expect("rules section");
        assert!(!rules.contains_key("R15Enabled"));
        assert!(!rules.contains_key("R15Process"));
        assert!(rules.contains_key("R2D2"));
        let backup =
            std::fs::read_to_string(append_path_suffix(&path, ".bak")).expect("rules backup");
        assert!(backup.contains("R15Enabled"));
        assert!(backup.contains("R2D2"));
        cleanup(&path);
    }

    #[test]
    fn hotkey_count_is_capped_gaps_are_skipped_and_count_absent_reads_items() {
        let (huge_path, huge) = load_text(
            "hotkey-huge-count",
            "[Hotkeys]\nCount=18446744073709551615\nItem1=Alt+A=>Move\n",
        );
        assert_eq!(huge.hotkeys.len(), 1);
        assert_eq!(huge.hotkeys[0].chord, "Alt+A");
        cleanup(&huge_path);

        let (gap_path, gap) = load_text("hotkey-gap", "[Hotkeys]\nItem2=Alt+B=>Resize\n");
        assert_eq!(gap.hotkeys.len(), 1);
        assert_eq!(gap.hotkeys[0].chord, "Alt+B");
        cleanup(&gap_path);

        let (zero_path, zero) = load_text(
            "hotkey-zero-count",
            "[Hotkeys]\nCount=0\nItem0=Alt+C=>Move\n",
        );
        assert_eq!(zero.hotkeys.len(), 0);
        cleanup(&zero_path);
    }

    #[test]
    fn legacy_mixed_and_kind_specific_wildcards_migrate_by_meaning() {
        let (path, settings) = load_text(
            "legacy-mixed",
            "[Blacklist]\nWhitelist=0\nScroll=*|*\nPause=*|*\nWindows=explorer.exe:*|CabinetWClass,explorer.exe:*|OtherClass,Design|MainWnd\nProcesses=*|SomeClass\n",
        );
        assert!(settings.load_error.is_none());
        let wheel = settings
            .rules
            .iter()
            .find(|rule| rule.note == "Migrated legacy wildcard" && rule.flags.block_wheel)
            .expect("scroll wildcard");
        assert!(wheel.process_pattern.as_deref() == Some("*"));
        assert!(!wheel.flags.block_move && !wheel.flags.block_resize && !wheel.flags.block_snap);
        assert!(!wheel.flags.protect_kill_pause);
        let protect = settings
            .rules
            .iter()
            .find(|rule| rule.note == "Migrated legacy wildcard" && rule.flags.protect_kill_pause)
            .expect("pause wildcard");
        assert!(!protect.flags.block_move && !protect.flags.block_wheel);

        let explorer_rules: Vec<&WindowRule> = settings
            .rules
            .iter()
            .filter(|rule| {
                rule.process_pattern.as_deref() == Some("explorer.exe")
                    && matches!(
                        rule.class_pattern.as_deref(),
                        Some("CabinetWClass" | "OtherClass")
                    )
            })
            .collect();
        assert_eq!(explorer_rules.len(), 2);
        for rule in explorer_rules {
            assert!(rule.title_pattern.is_none());
            assert!(matches!(
                rule.class_pattern.as_deref(),
                Some("CabinetWClass" | "OtherClass")
            ));
            assert!(rule.flags.block_move && rule.flags.block_resize && rule.flags.block_snap);
            assert!(!rule.flags.block_wheel);
            assert_eq!(rule.match_kind, MatchKind::Glob);
        }
        let class_rule = settings
            .rules
            .iter()
            .find(|rule| rule.class_pattern.as_deref() == Some("SomeClass"))
            .expect("process-list window spec");
        assert!(class_rule.process_pattern.is_none() && class_rule.title_pattern.is_none());
        assert!(class_rule.flags.block_move && class_rule.flags.block_wheel);

        let probe = WindowProbe {
            process_name: "explorer.exe".into(),
            title: "Downloads".into(),
            class_name: "CabinetWClass".into(),
            ..WindowProbe::default()
        };
        let window_rules: Vec<WindowRule> = settings
            .rules
            .iter()
            .filter(|rule| rule.note != "Migrated legacy wildcard")
            .cloned()
            .collect();
        let policy = RuleMatcher::new(settings.list_mode, &window_rules).evaluate(&probe);
        assert!(!policy.allow_move && !policy.allow_resize && !policy.allow_snap);
        assert!(policy.allow_wheel);
        cleanup(&path);
    }

    #[test]
    fn empty_optional_pattern_behaves_the_same_before_and_after_reload() {
        let mut settings = Settings::default();
        settings.rules = vec![WindowRule {
            enabled: true,
            process_pattern: Some("notepad.exe".into()),
            title_pattern: Some(String::new()),
            class_pattern: None,
            match_kind: MatchKind::Glob,
            flags: RuleFlags::all_window_actions(),
            note: String::new(),
        }];
        let probe = WindowProbe {
            process_name: "notepad.exe".into(),
            title: "Some title".into(),
            class_name: "Notepad".into(),
            ..WindowProbe::default()
        };
        let before = RuleMatcher::new(ListMode::Blacklist, &settings.rules).evaluate(&probe);
        assert!(before.matched_rule_index.is_some());
        assert!(!before.allow_move);

        let path = temp_path("empty-pattern");
        let _ = std::fs::remove_file(&path);
        settings.save(&path).expect("save empty pattern");
        let loaded = Settings::load(&path);
        assert_eq!(loaded.rules[0].title_pattern, None);
        let after = RuleMatcher::new(ListMode::Blacklist, &loaded.rules).evaluate(&probe);
        assert!(after.matched_rule_index.is_some());
        assert!(!after.allow_move);
        cleanup(&path);
    }
}
