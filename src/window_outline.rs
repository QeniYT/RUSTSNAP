// The picker outline is a separate, non-activating window on each side.
#[cfg(target_os = "windows")]
pub fn start(active: fn() -> bool) {
    let _ = std::thread::Builder::new()
        .name("rustsnap-picker-outline".into())
        .spawn(move || unsafe { run(active) });
}

#[cfg(not(target_os = "windows"))]
pub fn start(_: fn() -> bool) {}

#[cfg(target_os = "windows")]
unsafe fn run(active: fn() -> bool) {
    use std::ffi::c_void;
    use std::time::Duration;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[repr(C)]
    struct Message {
        hwnd: isize,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        point: Point,
        private: u32,
    }
    type WindowProc = unsafe extern "system" fn(isize, u32, usize, isize) -> isize;
    #[repr(C)]
    struct WindowClass {
        style: u32,
        proc: Option<WindowProc>,
        class_extra: i32,
        window_extra: i32,
        instance: isize,
        icon: isize,
        cursor: isize,
        background: isize,
        menu_name: *const u16,
        class_name: *const u16,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassW(class: *const WindowClass) -> u16;
        fn UnregisterClassW(name: *const u16, instance: isize) -> i32;
        fn DefWindowProcW(hwnd: isize, msg: u32, w: usize, l: isize) -> isize;
        fn CreateWindowExW(
            ex: u32,
            class: *const u16,
            name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: isize,
            menu: isize,
            instance: isize,
            param: *mut c_void,
        ) -> isize;
        fn DestroyWindow(hwnd: isize) -> i32;
        fn SetWindowPos(
            hwnd: isize,
            after: isize,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            flags: u32,
        ) -> i32;
        fn ShowWindow(hwnd: isize, command: i32) -> i32;
        fn SetLayeredWindowAttributes(hwnd: isize, key: u32, alpha: u8, flags: u32) -> i32;
        fn GetCursorPos(point: *mut Point) -> i32;
        fn WindowFromPoint(point: Point) -> isize;
        fn GetAncestor(hwnd: isize, flags: u32) -> isize;
        fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
        fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        fn PeekMessageW(msg: *mut Message, hwnd: isize, min: u32, max: u32, remove: u32) -> i32;
        fn TranslateMessage(msg: *const Message) -> i32;
        fn DispatchMessageW(msg: *const Message) -> isize;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateSolidBrush(color: u32) -> isize;
        fn DeleteObject(object: isize) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> isize;
        fn GetCurrentProcessId() -> u32;
        fn GetLastError() -> u32;
    }
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmGetWindowAttribute(hwnd: isize, attr: u32, value: *mut c_void, size: u32) -> i32;
    }
    unsafe extern "system" fn proc(hwnd: isize, msg: u32, w: usize, l: isize) -> isize {
        unsafe { DefWindowProcW(hwnd, msg, w, l) }
    }
    let name: Vec<u16> = format!(
        "RustSnapPickerOutline_{}\0",
        unsafe { GetCurrentProcessId() } as u64
            ^ (std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos() as u64)
    )
    .encode_utf16()
    .collect();
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let brush = unsafe { CreateSolidBrush(0x0044_A6_E5) };
    let class = WindowClass {
        style: 0,
        proc: Some(proc),
        class_extra: 0,
        window_extra: 0,
        instance,
        icon: 0,
        cursor: 0,
        background: brush,
        menu_name: std::ptr::null(),
        class_name: name.as_ptr(),
    };
    let registered = unsafe { RegisterClassW(&class) } != 0;
    if brush == 0 || (!registered && unsafe { GetLastError() } != 1410) {
        if brush != 0 {
            unsafe { DeleteObject(brush) };
        }
        return;
    }
    // Layered, transparent to input, tool window, and never activated.
    let ex_style = 0x0008_0000 | 0x20 | 0x80 | 0x0800_0000 | 0x8;
    let mut bars = Vec::new();
    for _ in 0..4 {
        let hwnd = unsafe {
            CreateWindowExW(
                ex_style,
                name.as_ptr(),
                std::ptr::null(),
                0x8000_0000,
                0,
                0,
                1,
                1,
                0,
                0,
                instance,
                std::ptr::null_mut(),
            )
        };
        if hwnd != 0 {
            unsafe { SetLayeredWindowAttributes(hwnd, 0, 255, 2) };
            bars.push(hwnd);
        }
    }
    let mut previous: Option<[i32; 4]> = None;
    while active() {
        let mut msg: Message = unsafe { std::mem::zeroed() };
        while unsafe { PeekMessageW(&mut msg, 0, 0, 0, 1) } != 0 {
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let mut point = Point::default();
        let mut rect = Rect::default();
        let mut valid = false;
        if unsafe { GetCursorPos(&mut point) } != 0 {
            let under = unsafe { WindowFromPoint(point) };
            let root = unsafe { GetAncestor(under, 2) };
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(root, &mut pid) };
            if root != 0 && pid != unsafe { GetCurrentProcessId() } {
                valid = unsafe { GetWindowRect(root, &mut rect) } != 0;
                let mut visible = Rect::default();
                if unsafe {
                    DwmGetWindowAttribute(
                        root,
                        9,
                        &mut visible as *mut _ as *mut c_void,
                        std::mem::size_of::<Rect>() as u32,
                    )
                } == 0
                {
                    rect = visible;
                    valid = true;
                }
            }
        }
        let bounds = [rect.left, rect.top, rect.right, rect.bottom];
        if valid && rect.right > rect.left && rect.bottom > rect.top {
            if previous != Some(bounds) {
                let w = rect.right - rect.left;
                let h = rect.bottom - rect.top;
                let t = 3.min(w).min(h);
                let sides = [
                    (rect.left, rect.top, w, t),
                    (rect.left, rect.bottom - t, w, t),
                    (rect.left, rect.top, t, h),
                    (rect.right - t, rect.top, t, h),
                ];
                for (&bar, (x, y, width, height)) in bars.iter().zip(sides) {
                    unsafe {
                        SetWindowPos(bar, -1, x, y, width, height, 0x0010 | 0x0040);
                    }
                }
                previous = Some(bounds);
            }
        } else if previous.take().is_some() {
            for &bar in &bars {
                unsafe { ShowWindow(bar, 0) };
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    for bar in bars {
        unsafe { DestroyWindow(bar) };
    }
    unsafe {
        if registered {
            UnregisterClassW(name.as_ptr(), instance);
        }
        DeleteObject(brush);
    }
}
