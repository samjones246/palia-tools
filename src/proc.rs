use std::mem::size_of;
use std::sync::atomic::Ordering::Relaxed;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Threading::GetExitCodeProcess;
use windows::Win32::System::Threading::OpenProcess;
use windows::Win32::System::Threading::PROCESS_QUERY_INFORMATION;
use windows::Win32::System::Threading::PROCESS_VM_READ;

use crate::prof::READS;

const STILL_ACTIVE: u32 = 259;

pub struct Proc(pub HANDLE);

impl Proc {
    pub fn read<const N: usize>(&self, addr: usize) -> Option<[u8; N]> {
        let mut buf = [0u8; N];
        let mut n = 0usize;
        READS.fetch_add(1, Relaxed);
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
        READS.fetch_add(1, Relaxed);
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
    pub fn is_alive(&self) -> bool {
        let mut code = 0u32;
        unsafe { GetExitCodeProcess(self.0, &mut code).is_ok() && code == STILL_ACTIVE }
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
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

pub fn try_attach(process_name: &str) -> Option<(usize, Proc)> {
    let pid = find_pid(process_name).ok().flatten()?;
    let (base, _size) = find_module(pid, process_name).ok().flatten()?;
    let h = unsafe { OpenProcess(PROCESS_VM_READ | PROCESS_QUERY_INFORMATION, false, pid) }.ok()?;
    let p = Proc(h);
    // During early startup the name pool may not be initialised yet: treat that
    // as "not ready" and retry, instead of exiting like before.
    if p.fname(base, 0, 0).as_deref() != Some("None") {
        return None;
    }
    println!("Attached: PID {pid}, base {base:#x}");
    Some((base, p))
}
