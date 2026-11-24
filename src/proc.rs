use std::mem::size_of;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Diagnostics::ToolHelp::*;

pub struct Proc(pub HANDLE);

impl Proc {
    pub fn read<const N: usize>(&self, addr: usize) -> Option<[u8; N]> {
        let mut buf = [0u8; N];
        let mut n = 0usize;
        unsafe {
            ReadProcessMemory(
                self.0,
                addr as *const _,
                buf.as_mut_ptr() as *mut _,
                N,
                Some(&mut n),
            )
            .ok()?;
        }
        (n == N).then_some(buf)
    }
    pub fn f32(&self, addr: usize) -> Option<f32> {
        self.read::<4>(addr).map(f32::from_le_bytes)
    }
    pub fn f64(&self, addr: usize) -> Option<f64> {
        self.read::<8>(addr).map(f64::from_le_bytes)
    }
    pub fn byte(&self, addr: usize) -> Option<u8> {
        self.read::<1>(addr).map(|b| b[0])
    }
    /// Read a pointer; reject null and implausible values.
    pub fn ptr(&self, addr: usize) -> Option<usize> {
        let p = u64::from_le_bytes(self.read::<8>(addr)?) as usize;
        (p > 0x10000 && p < 0x7FFF_FFFF_FFFF).then_some(p)
    }

    pub fn u32(&self, addr: usize) -> Option<u32> {
        self.read::<4>(addr).map(u32::from_le_bytes)
    }

    pub fn i32(&self, addr: usize) -> Option<i32> {
        self.read::<4>(addr).map(i32::from_le_bytes)
    }

    pub fn read_vec(&self, addr: usize, len: usize) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; len];
        let mut n = 0usize;
        unsafe {
            ReadProcessMemory(
                self.0,
                addr as *const _,
                buf.as_mut_ptr() as *mut _,
                len,
                Some(&mut n),
            )
            .ok()?;
        }
        (n == len).then_some(buf)
    }
}

fn wide_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

pub fn find_pid(name: &str) -> windows::core::Result<Option<u32>> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = None;
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                if wide_to_string(&entry.szExeFile).eq_ignore_ascii_case(name) {
                    found = Some(entry.th32ProcessID);
                    break;
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        Ok(found)
    }
}

pub fn find_module(pid: u32, name: &str) -> windows::core::Result<Option<(usize, u32)>> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid)?;
        let mut entry = MODULEENTRY32W {
            dwSize: size_of::<MODULEENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = None;
        if Module32FirstW(snap, &mut entry).is_ok() {
            loop {
                if wide_to_string(&entry.szModule).eq_ignore_ascii_case(name) {
                    found = Some((entry.modBaseAddr as usize, entry.modBaseSize));
                    break;
                }
                if Module32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        Ok(found)
    }
}
