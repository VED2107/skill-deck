//! Tells which files below a folder change, through Windows itself: nothing is polled, and a quiet folder costs nothing.
use std::path::Path;
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadDirectoryChangesW},
};

/// Runs until the folder goes away or `news` answers false. `None` means too much happened at once to list.
pub fn watch(root: &Path, news: impl Fn(Option<Vec<String>>) -> bool) {
    use std::os::windows::ffi::OsStrExt;
    let name: Vec<u16> = root.as_os_str().encode_wide().chain([0]).collect();
    // Aligned for the records Windows writes, which start with 32-bit numbers.
    let mut buffer = vec![0u32; 16 * 1024];
    unsafe {
        let h = CreateFileW(name.as_ptr(), FILE_LIST_DIRECTORY, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, std::ptr::null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, std::ptr::null_mut());
        if h == INVALID_HANDLE_VALUE { return; }
        loop {
            let mut n = 0;
            if ReadDirectoryChangesW(h, buffer.as_mut_ptr().cast(), (buffer.len() * 4) as u32, 1, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_SIZE, &mut n, std::ptr::null_mut(), None) == 0 { break; }
            if n == 0 { if news(None) { continue; } break; }
            // Each record: offset of the next, action, length of the name in bytes, name.
            let (mut v, mut at) = (vec![], 0usize);
            loop {
                let (next, len) = (buffer[at] as usize, buffer[at + 2] as usize);
                let name = std::slice::from_raw_parts(buffer.as_ptr().add(at + 3).cast::<u16>(), len / 2);
                v.push(String::from_utf16_lossy(name).replace('\\', "/"));
                if next == 0 { break; }
                at += next / 4;
            }
            if !news(Some(v)) { break; }
        }
        CloseHandle(h);
    }
}
