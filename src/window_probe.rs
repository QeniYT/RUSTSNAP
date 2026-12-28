use std::path::Path;

const TITLE_LIMIT: usize = 1024;
const CLASS_LIMIT: usize = 256;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowProbe {
    pub hwnd: isize,
    pub pid: u32,
    pub process_name: String,
    pub process_path: String,
    pub title: String,
    pub class_name: String,
    pub style: u64,
    pub ex_style: u64,
    pub style_text: String,
    pub ex_style_text: String,
    pub wm_nchittest: Option<i32>,
    pub in_dwm_buttons: bool,
    pub rect: [i32; 4],
    pub dwm_rect: Option<[i32; 4]>,
    pub process_elevated: bool,
    /// True when the window/process identity could not be determined. The
    /// matcher treats this as fail-closed.
    pub identity_failed: bool,
}

#[cfg(target_os = "windows")]
pub fn quick_identity(hwnd: isize) -> Option<WindowProbe> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        fn GetWindowTextLengthW(hwnd: isize) -> i32;
        fn GetWindowTextW(hwnd: isize, text: *mut u16, max_count: i32) -> i32;
        fn GetClassNameW(hwnd: isize, text: *mut u16, max_count: i32) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> isize;
        fn QueryFullProcessImageNameW(
            process: isize,
            flags: u32,
            name: *mut u16,
            size: *mut u32,
        ) -> i32;
        fn CloseHandle(handle: isize) -> i32;
    }
    if hwnd == 0 {
        return Some(WindowProbe {
            hwnd,
            identity_failed: true,
            ..WindowProbe::default()
        });
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    let mut process_name = String::new();
    let mut process_path = String::new();
    let mut identity_failed = false;
    let process = unsafe { OpenProcess(0x1000, 0, pid) };
    if process != 0 {
        let mut buffer = vec![0u16; 1024];
        let mut length = buffer.len() as u32;
        if unsafe { QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length) } != 0
        {
            process_path = String::from_utf16_lossy(&buffer[..length as usize]);
            process_name = Path::new(&process_path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
        } else {
            identity_failed = true;
        }
        unsafe { CloseHandle(process) };
        if process_name.is_empty() {
            identity_failed = true;
        }
    } else {
        identity_failed = true;
    }
    let title_len = unsafe { GetWindowTextLengthW(hwnd) }.clamp(0, TITLE_LIMIT as i32) as usize;
    let mut title_buf = vec![0u16; title_len + 1];
    let title_count =
        unsafe { GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32) };
    let title = String::from_utf16_lossy(&title_buf[..title_count.max(0) as usize]);
    let mut class_buf = vec![0u16; CLASS_LIMIT];
    let class_count =
        unsafe { GetClassNameW(hwnd, class_buf.as_mut_ptr(), class_buf.len() as i32) };
    let class_name = String::from_utf16_lossy(&class_buf[..class_count.max(0) as usize]);
    Some(WindowProbe {
        hwnd,
        pid,
        process_name,
        process_path,
        title,
        class_name,
        identity_failed,
        ..WindowProbe::default()
    })
}

#[cfg(not(target_os = "windows"))]
pub fn quick_identity(_hwnd: isize) -> Option<WindowProbe> {
    None
}

#[cfg(target_os = "windows")]
pub fn inspect(hwnd: isize) -> Option<WindowProbe> {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct NativeRect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct NativePoint {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct TokenElevation {
        token_is_elevated: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        fn GetWindowTextLengthW(hwnd: isize) -> i32;
        fn GetWindowTextW(hwnd: isize, text: *mut u16, max_count: i32) -> i32;
        fn GetClassNameW(hwnd: isize, text: *mut u16, max_count: i32) -> i32;
        fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
        fn GetWindowRect(hwnd: isize, rect: *mut NativeRect) -> i32;
        fn GetCursorPos(point: *mut NativePoint) -> i32;
        fn SendMessageTimeoutW(
            hwnd: isize,
            message: u32,
            wparam: usize,
            lparam: isize,
            flags: u32,
            timeout_ms: u32,
            result: *mut usize,
        ) -> isize;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmGetWindowAttribute(hwnd: isize, attribute: u32, value: *mut c_void, size: u32)
        -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> isize;
        fn QueryFullProcessImageNameW(
            process: isize,
            flags: u32,
            name: *mut u16,
            size: *mut u32,
        ) -> i32;
        fn CloseHandle(handle: isize) -> i32;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn OpenProcessToken(process: isize, access: u32, token: *mut isize) -> i32;
        fn GetTokenInformation(
            token: isize,
            class: u32,
            info: *mut c_void,
            info_len: u32,
            return_len: *mut u32,
        ) -> i32;
    }

    unsafe fn window_text(hwnd: isize) -> String {
        let length = unsafe { GetWindowTextLengthW(hwnd) }.clamp(0, TITLE_LIMIT as i32) as usize;
        let mut buffer = vec![0u16; length + 1];
        let count = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
        String::from_utf16_lossy(&buffer[..count.max(0) as usize])
    }

    unsafe fn class_name(hwnd: isize) -> String {
        let mut buffer = vec![0u16; CLASS_LIMIT];
        let count = unsafe { GetClassNameW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
        String::from_utf16_lossy(&buffer[..count.max(0) as usize])
    }

    unsafe fn process_details(pid: u32) -> (String, String, bool) {
        let process = unsafe { OpenProcess(0x1000, 0, pid) };
        if process == 0 {
            return (String::new(), String::new(), false);
        }
        let mut buffer = vec![0u16; 32768];
        let mut length = buffer.len() as u32;
        let path =
            if unsafe { QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length) }
                != 0
            {
                String::from_utf16_lossy(&buffer[..length as usize])
            } else {
                String::new()
            };
        let name = Path::new(&path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut token = 0isize;
        let elevated = if unsafe { OpenProcessToken(process, 0x0008, &mut token) } != 0 {
            let mut info = TokenElevation {
                token_is_elevated: 0,
            };
            let mut returned = 0u32;
            let ok = unsafe {
                GetTokenInformation(
                    token,
                    20,
                    &mut info as *mut TokenElevation as *mut c_void,
                    std::mem::size_of::<TokenElevation>() as u32,
                    &mut returned,
                )
            } != 0;
            unsafe { CloseHandle(token) };
            ok && info.token_is_elevated != 0
        } else {
            false
        };
        unsafe { CloseHandle(process) };
        (name, path, elevated)
    }

    fn decode(value: u64, flags: &[(u64, &str)]) -> String {
        let names = flags
            .iter()
            .filter_map(|(mask, name)| (value & mask != 0).then_some(*name))
            .collect::<Vec<_>>();
        if names.is_empty() {
            "нет известных флагов".into()
        } else {
            names.join(" | ")
        }
    }

    if hwnd == 0 {
        return None;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    let (process_name, process_path, process_elevated) = unsafe { process_details(pid) };
    let identity_failed = process_name.is_empty();
    let title = unsafe { window_text(hwnd) };
    let class_name = unsafe { class_name(hwnd) };
    let style = unsafe { GetWindowLongPtrW(hwnd, -16) } as u32 as u64;
    let ex_style = unsafe { GetWindowLongPtrW(hwnd, -20) } as u32 as u64;
    let mut rect = NativeRect::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
        return None;
    }
    let rect_array = [rect.left, rect.top, rect.right, rect.bottom];
    let mut dwm_rect = NativeRect::default();
    let has_dwm_rect = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            9,
            &mut dwm_rect as *mut NativeRect as *mut c_void,
            std::mem::size_of::<NativeRect>() as u32,
        ) == 0
    };
    let mut cursor = NativePoint::default();
    let cursor = if unsafe { GetCursorPos(&mut cursor) } != 0 {
        (((cursor.y as i16 as u16 as u32) << 16) | (cursor.x as i16 as u16 as u32)) as i32 as isize
    } else {
        0
    };
    let mut hit = 0usize;
    let hit_test = (unsafe { SendMessageTimeoutW(hwnd, 0x0084, 0, cursor, 0x0002, 40, &mut hit) }
        != 0)
        .then_some(hit as i32);
    let in_dwm_buttons = matches!(hit_test, Some(8 | 9 | 20 | 21));
    let style_text = decode(
        style,
        &[
            (0x1000_0000, "WS_VISIBLE"),
            (0x0800_0000, "WS_DISABLED"),
            (0x00C0_0000, "WS_CAPTION"),
            (0x0004_0000, "WS_THICKFRAME"),
            (0x4000_0000, "WS_CHILD"),
            (0x8000_0000, "WS_POPUP"),
            (0x2000_0000, "WS_MINIMIZE"),
            (0x0100_0000, "WS_MAXIMIZE"),
        ],
    );
    let ex_style_text = decode(
        ex_style,
        &[
            (0x0000_0001, "WS_EX_DLGMODALFRAME"),
            (0x0000_0004, "WS_EX_NOPARENTNOTIFY"),
            (0x0000_0008, "WS_EX_TOPMOST"),
            (0x0000_0020, "WS_EX_TRANSPARENT"),
            (0x0000_0080, "WS_EX_TOOLWINDOW"),
            (0x0000_0100, "WS_EX_WINDOWEDGE"),
            (0x0008_0000, "WS_EX_LAYERED"),
            (0x0004_0000, "WS_EX_APPWINDOW"),
        ],
    );
    Some(WindowProbe {
        hwnd,
        pid,
        process_name,
        process_path,
        title,
        class_name,
        style,
        ex_style,
        style_text,
        ex_style_text,
        wm_nchittest: hit_test,
        in_dwm_buttons,
        rect: rect_array,
        dwm_rect: has_dwm_rect.then_some([
            dwm_rect.left,
            dwm_rect.top,
            dwm_rect.right,
            dwm_rect.bottom,
        ]),
        process_elevated,
        identity_failed,
    })
}

#[cfg(not(target_os = "windows"))]
pub fn inspect(_hwnd: isize) -> Option<WindowProbe> {
    None
}
