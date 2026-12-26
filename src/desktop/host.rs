use anyhow::{Result, bail};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use windows_sys::Win32::System::Console::*;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

// A GUI executable starts without a console. If a parent supplied pipes
// (notably for MCP), leave the handles exactly as they are.
pub fn attach_terminal() {
    unsafe {
        if GetStdHandle(STD_OUTPUT_HANDLE).is_null() {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

pub fn show_error(error: &anyhow::Error) {
    let message: Vec<u16> = format!("{error:#}").encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            w!("DisplayLab"),
            MB_ICONERROR,
        );
    }
}

pub fn layout_path(save: bool) -> Result<Option<PathBuf>> {
    let mut buffer = vec![0u16; 32768];
    if save {
        for (c, slot) in "displaylab-layout.json".encode_utf16().zip(&mut buffer) {
            *slot = c;
        }
    }
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: unsafe { GetActiveWindow() },
        lpstrFilter: w!("DisplayLab layout (*.json)\0*.json\0"),
        lpstrDefExt: w!("json"),
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if save {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            },
        ..Default::default()
    };
    // These calls are synchronous. The dialog borrows buffer for the duration.
    let ok = unsafe {
        if save {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        }
    };
    if ok == 0 {
        let code = unsafe { CommDlgExtendedError() };
        if code != 0 {
            bail!("Windows file dialog error {code}");
        }
        return Ok(None);
    }
    let end = buffer.iter().position(|&x| x == 0).unwrap_or(buffer.len());
    Ok(Some(PathBuf::from(OsString::from_wide(&buffer[..end]))))
}
