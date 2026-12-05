/// Information about the currently focused OS foreground window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForegroundApp {
    /// OS process ID of the foreground window (or unwrapped UWP child process).
    pub pid: u32,
    /// Executable filename (e.g. "chrome.exe", "eldenring.exe").
    pub process_name: String,
    /// Window title text.
    pub window_title: String,
}

#[cfg(target_os = "windows")]
pub fn get_foreground_app() -> Option<ForegroundApp> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::Path;

    type Hwnd = *mut core::ffi::c_void;
    type Handle = *mut core::ffi::c_void;
    type Lparam = isize;
    type Bool = i32;

    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const INVALID_HANDLE_VALUE: Handle = (-1isize) as Handle;

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> Hwnd;
        fn GetWindowTextW(hwnd: Hwnd, lp_string: *mut u16, n_max_count: i32) -> i32;
        fn GetWindowThreadProcessId(hwnd: Hwnd, lpdw_process_id: *mut u32) -> u32;
        fn EnumChildWindows(
            hwnd_parent: Hwnd,
            lp_enum_func: unsafe extern "system" fn(Hwnd, Lparam) -> Bool,
            lparam: Lparam,
        ) -> Bool;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(
            dw_desired_access: u32,
            b_inherit_handle: Bool,
            dw_process_id: u32,
        ) -> Handle;
        fn QueryFullProcessImageNameW(
            h_process: Handle,
            dw_flags: u32,
            lp_exe_name: *mut u16,
            lpdw_size: *mut u32,
        ) -> Bool;
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> Handle;
        fn Process32FirstW(h_snapshot: Handle, lppe: *mut ProcessEntry32W) -> Bool;
        fn Process32NextW(h_snapshot: Handle, lppe: *mut ProcessEntry32W) -> Bool;
        fn CloseHandle(h_object: Handle) -> Bool;
    }

    struct ChildSearch {
        host_pid: u32,
        found_pid: u32,
    }

    unsafe extern "system" fn enum_uwp_child(child: Hwnd, lparam: Lparam) -> Bool {
        unsafe {
            let search = &mut *(lparam as *mut ChildSearch);
            let mut child_pid: u32 = 0;
            GetWindowThreadProcessId(child, &mut child_pid);
            if child_pid != 0 && child_pid != search.host_pid {
                search.found_pid = child_pid;
                return 0; // stop enumerating
            }
            1 // continue
        }
    }

    /// Queries the process executable name. Tries `OpenProcess` + `QueryFullProcessImageNameW`
    /// first, and falls back to `CreateToolhelp32Snapshot` which works even for elevated
    /// (Administrator) or anti-cheat protected processes without requiring elevation.
    unsafe fn process_name_for_pid(pid: u32) -> String {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if !handle.is_null() {
                let mut path_buf = [0u16; 1024];
                let mut size = path_buf.len() as u32;
                let ok = QueryFullProcessImageNameW(handle, 0, path_buf.as_mut_ptr(), &mut size);
                CloseHandle(handle);
                if ok != 0 && size > 0 {
                    let full_path = OsString::from_wide(&path_buf[..size as usize]);
                    if let Some(name) = Path::new(&full_path).file_name() {
                        let s = name.to_string_lossy().into_owned();
                        if !s.is_empty() {
                            return s;
                        }
                    }
                }
            }

            // Fallback: Toolhelp32 snapshot works across privilege boundaries (Admin / games)
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || snap == INVALID_HANDLE_VALUE {
                return String::new();
            }

            let mut entry: ProcessEntry32W = core::mem::zeroed();
            entry.dw_size = core::mem::size_of::<ProcessEntry32W>() as u32;
            let mut result = String::new();
            if Process32FirstW(snap, &mut entry) != 0 {
                loop {
                    if entry.th32_process_id == pid {
                        let len = entry
                            .sz_exe_file
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(entry.sz_exe_file.len());
                        result = OsString::from_wide(&entry.sz_exe_file[..len])
                            .to_string_lossy()
                            .into_owned();
                        break;
                    }
                    if Process32NextW(snap, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
            result
        }
    }

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }

        // Window title
        let mut title_buf = [0u16; 512];
        let title_len = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
        let window_title = if title_len > 0 {
            OsString::from_wide(&title_buf[..title_len as usize])
                .to_string_lossy()
                .into_owned()
        } else {
            String::new()
        };

        // Process ID -> Executable name
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }

        let mut process_name = process_name_for_pid(pid);

        // Unwrap UWP / Microsoft Store apps hosted inside ApplicationFrameHost.exe
        if process_name.eq_ignore_ascii_case("ApplicationFrameHost.exe") {
            let mut search = ChildSearch {
                host_pid: pid,
                found_pid: 0,
            };
            EnumChildWindows(
                hwnd,
                enum_uwp_child,
                (&mut search as *mut ChildSearch) as Lparam,
            );
            if search.found_pid != 0 {
                let real_name = process_name_for_pid(search.found_pid);
                if !real_name.is_empty() {
                    pid = search.found_pid;
                    process_name = real_name;
                }
            }
        }

        if process_name.is_empty() && window_title.is_empty() {
            return None;
        }

        Some(ForegroundApp {
            pid,
            process_name,
            window_title,
        })
    }
}

#[cfg(not(target_os = "windows"))]
pub fn get_foreground_app() -> Option<ForegroundApp> {
    None
}
