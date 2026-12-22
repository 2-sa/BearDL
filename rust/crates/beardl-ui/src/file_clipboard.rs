use std::path::Path;

#[cfg(windows)]
pub fn copy_file_to_clipboard(path: &Path) -> Result<(), String> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use std::thread;
    use std::time::Duration;

    const CF_HDROP: u32 = 15;
    const GMEM_MOVEABLE: u32 = 0x0002;
    const DROPEFFECT_COPY: u32 = 1;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(h_wnd_new_owner: isize) -> i32;
        fn EmptyClipboard() -> i32;
        fn CloseClipboard() -> i32;
        fn SetClipboardData(u_format: u32, h_mem: *mut c_void) -> *mut c_void;
        fn RegisterClipboardFormatW(lpsz_format: *const u16) -> u32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(u_flags: u32, dw_bytes: usize) -> *mut c_void;
        fn GlobalLock(h_mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(h_mem: *mut c_void) -> i32;
        fn GlobalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    unsafe fn alloc_movable(data: &[u8]) -> Result<*mut c_void, String> {
        let mem = unsafe { GlobalAlloc(GMEM_MOVEABLE, data.len()) };
        if mem.is_null() {
            return Err("GlobalAlloc failed".to_string());
        }
        let ptr = unsafe { GlobalLock(mem) };
        if ptr.is_null() {
            unsafe {
                GlobalFree(mem);
            }
            return Err("GlobalLock failed".to_string());
        }
        unsafe {
            ptr::copy_nonoverlapping(data.as_ptr(), ptr as *mut u8, data.len());
            GlobalUnlock(mem);
        }
        Ok(mem)
    }

    if !path.is_file() {
        return Err("File does not exist".to_string());
    }
    let full_path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut wide: Vec<u16> = full_path.as_os_str().encode_wide().collect();
    // Strip Windows extended-length prefix (\\?\) so Explorer handles pasted files normally.
    if wide.len() > 4 && wide[0] == b'\\' as u16 && wide[1] == b'\\' as u16 && wide[2] == b'?' as u16 && wide[3] == b'\\' as u16 {
        wide.drain(0..4);
    }
    wide.push(0);
    wide.push(0);

    let mut drop_bytes = vec![0u8; 20 + wide.len() * 2];
    drop_bytes[0..4].copy_from_slice(&20u32.to_le_bytes()); // DROPFILES.pFiles
    drop_bytes[16..20].copy_from_slice(&1u32.to_le_bytes()); // DROPFILES.fWide = TRUE
    for (i, unit) in wide.iter().enumerate() {
        let bytes = unit.to_le_bytes();
        drop_bytes[20 + i * 2] = bytes[0];
        drop_bytes[20 + i * 2 + 1] = bytes[1];
    }

    let effect_name: Vec<u16> = "Preferred DropEffect\0".encode_utf16().collect();
    let effect_bytes = DROPEFFECT_COPY.to_le_bytes();

    unsafe {
        let mut drop_mem = alloc_movable(&drop_bytes)?;
        let mut effect_mem = match alloc_movable(&effect_bytes) {
            Ok(mem) => mem,
            Err(err) => {
                GlobalFree(drop_mem);
                return Err(err);
            }
        };

        let effect_format = RegisterClipboardFormatW(effect_name.as_ptr());
        if effect_format == 0 {
            GlobalFree(drop_mem);
            GlobalFree(effect_mem);
            return Err("RegisterClipboardFormatW failed".to_string());
        }

        let mut opened = false;
        for attempt in 0..5 {
            if OpenClipboard(0) != 0 {
                opened = true;
                break;
            }
            if attempt < 4 {
                thread::sleep(Duration::from_millis(25));
            }
        }
        if !opened {
            GlobalFree(drop_mem);
            GlobalFree(effect_mem);
            return Err("OpenClipboard failed".to_string());
        }

        let result = (|| -> Result<(), String> {
            if EmptyClipboard() == 0 {
                return Err("EmptyClipboard failed".to_string());
            }
            if SetClipboardData(CF_HDROP, drop_mem).is_null() {
                return Err("SetClipboardData(CF_HDROP) failed".to_string());
            }
            drop_mem = ptr::null_mut();
            if SetClipboardData(effect_format, effect_mem).is_null() {
                return Err("SetClipboardData(Preferred DropEffect) failed".to_string());
            }
            effect_mem = ptr::null_mut();
            Ok(())
        })();

        CloseClipboard();
        if !drop_mem.is_null() {
            GlobalFree(drop_mem);
        }
        if !effect_mem.is_null() {
            GlobalFree(effect_mem);
        }
        result
    }
}

#[cfg(not(windows))]
pub fn copy_file_to_clipboard(_path: &Path) -> Result<(), String> {
    Err("Native file copy is only supported on Windows".to_string())
}
