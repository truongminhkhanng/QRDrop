use std::{io, path::Path};

pub fn open(directory: &Path) -> io::Result<()> {
    let directory = directory.canonicalize()?;
    if !directory.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotADirectory, "expected a directory"));
    }
    open_native(&directory)
}

#[cfg(target_os = "macos")]
fn open_native(directory: &Path) -> io::Result<()> {
    let url = objc2_foundation::NSURL::from_directory_path(directory)
        .ok_or_else(|| io::Error::other("could not create a folder URL"))?;
    if !objc2_app_kit::NSWorkspace::sharedWorkspace().openURL(&url) {
        return Err(io::Error::other("Finder could not open the folder"));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn open_native(directory: &Path) -> io::Result<()> {
    use std::{os::windows::ffi::OsStrExt, ptr};
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

    let path: Vec<u16> = dunce::simplified(directory).as_os_str().encode_wide()
        .chain(std::iter::once(0)).collect();
    // The path is NUL-terminated and remains live for the call.
    let result = unsafe {
        ShellExecuteW(ptr::null_mut(), windows_sys::w!("open"), path.as_ptr(),
            ptr::null(), ptr::null(), SW_SHOWNORMAL)
    };
    if result as isize <= 32 {
        return Err(io::Error::other("Explorer could not open the folder"));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn open_native(directory: &Path) -> io::Result<()> {
    let result = std::process::Command::new("gio")
        .arg("open")
        .arg(directory)
        .output()?;
    if !result.status.success() {
        return Err(io::Error::other("the file manager could not open the folder"));
    }
    Ok(())
}
