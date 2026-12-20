//! Parsec Virtual Display Adapter. Only keep a driver alive while a session
//! owns it. Protocol reference: github.com/nomi-san/parsec-vdd (core API).

use anyhow::{Context, Result, ensure};
use std::{
    ffi::OsString,
    fs::{File, OpenOptions},
    io,
    mem::size_of_val,
    os::windows::{ffi::OsStringExt, io::AsRawHandle},
    ptr::{null, null_mut},
    sync::{Arc, mpsc},
    thread::{self, JoinHandle},
    time::Duration,
};
use windows_sys::{
    Win32::{Devices::DeviceAndDriverInstallation::*, System::IO::DeviceIoControl},
    core::GUID,
};

const INTERFACE: GUID = GUID::from_u128(0x00b41627_04c4_429e_a26e_0265cf50c8fa);
const ADD: u32 = 0x22e004;
const REMOVE: u32 = 0x22a008;
const UPDATE: u32 = 0x22a00c;

pub fn path() -> Result<Option<OsString>> {
    let mut len = 0;
    let flags = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
    // CONFIGRET uses its own error codes, not Win32's GetLastError.
    let result = unsafe { CM_Get_Device_Interface_List_SizeW(&mut len, &INTERFACE, null(), flags) };
    ensure!(
        result == CR_SUCCESS,
        "cannot enumerate adapter interfaces ({result})"
    );
    if len <= 1 {
        return Ok(None);
    }
    let mut buffer = vec![0u16; len as usize];
    let result = unsafe {
        CM_Get_Device_Interface_ListW(&INTERFACE, null(), buffer.as_mut_ptr(), len, flags)
    };
    ensure!(
        result == CR_SUCCESS,
        "reading adapter interface failed ({result})"
    );
    Ok(buffer
        .split(|&v| v == 0)
        .find(|s| !s.is_empty())
        .map(OsString::from_wide))
}

// Synchronous handle. The packet and result live until the call completes.
fn send(file: &File, code: u32, slot: u16) -> Result<u32> {
    let mut packet = [0u8; 32];
    packet[..2].copy_from_slice(&slot.to_be_bytes());
    let mut result = 0u32;
    let mut returned = 0;
    let ok = unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            code,
            packet.as_ptr().cast(),
            packet.len() as u32,
            (&mut result as *mut u32).cast(),
            size_of_val(&result) as u32,
            &mut returned,
            null_mut(),
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error()).context("Parsec VDD command failed");
    }
    if code == ADD {
        ensure!(
            returned == 4 && result < 16,
            "unexpected monitor slot from Parsec VDD"
        );
    }
    Ok(result)
}

pub struct Adapter {
    device: Arc<File>,
    stop: mpsc::Sender<()>,
    worker: Option<JoinHandle<()>>,
    slots: Vec<u16>,
    _lock: File,
}

impl Adapter {
    pub fn open() -> Result<Self> {
        let interface = path()?.context(
            "Parsec VDD not detected. Install it on the test PC or use 'displaylab preview'.",
        )?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(std::env::temp_dir().join("displaylab-session.lock"))?;
        lock.try_lock()
            .context("another DisplayLab session has the adapter")?;
        let device = Arc::new(
            OpenOptions::new()
                .read(true)
                .write(true)
                .open(interface)
                .context("open Parsec Virtual Display Adapter")?,
        );
        let (stop, rx) = mpsc::channel();
        let ping = device.clone();
        let worker = thread::Builder::new()
            .name("vdd-heartbeat".into())
            .spawn(move || {
                while let Err(mpsc::RecvTimeoutError::Timeout) =
                    rx.recv_timeout(Duration::from_millis(70))
                {
                    if send(&ping, UPDATE, 0).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            device,
            stop,
            worker: Some(worker),
            slots: vec![],
            _lock: lock,
        })
    }

    pub fn plug(&mut self) -> Result<u16> {
        let slot = send(&self.device, ADD, 0)? as u16;
        self.slots.push(slot);
        send(&self.device, UPDATE, 0)?;
        Ok(slot)
    }

    pub fn unplug(&mut self, slot: u16) -> Result<()> {
        let i = self
            .slots
            .iter()
            .position(|&s| s == slot)
            .context("display isn't owned by this session")?;
        send(&self.device, REMOVE, slot)?;
        self.slots.remove(i);
        Ok(())
    }

    pub fn clear(&mut self) -> Result<()> {
        while let Some(&slot) = self.slots.last() {
            self.unplug(slot)?;
        }
        Ok(())
    }
}

impl Drop for Adapter {
    fn drop(&mut self) {
        let _ = self.clear();
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
