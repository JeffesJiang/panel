//! 系统信息类 Win32 API。

use windows::Win32::System::SystemInformation::{
    ComputerNameDnsHostname, FIRMWARE_TYPE, GetComputerNameExW, GetFirmwareType,
    GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::Win32::System::WindowsProgramming::GetUserNameW;
use windows::core::{Error, PWSTR};

use super::text::from_utf16;

/// 物理内存总量与当前可用量，单位字节。
#[allow(unsafe_code)]
pub(crate) fn memory_status() -> Result<(u64, u64), Error> {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: 按文档要求填好了 `dwLength`，指针在调用期间有效。
    unsafe { GlobalMemoryStatusEx(&mut status) }?;
    Ok((status.ullTotalPhys, status.ullAvailPhys))
}

/// 当前以哪种固件方式启动，返回 `GetFirmwareType` 的原始值。标准用户权限即可调用。
#[allow(unsafe_code)]
pub(crate) fn firmware_type() -> Result<FIRMWARE_TYPE, Error> {
    let mut kind = FIRMWARE_TYPE::default();
    // SAFETY: `kind` 是合法的可写位置，调用期间保持有效。
    unsafe { GetFirmwareType(&mut kind) }?;
    Ok(kind)
}

/// 设备名（DNS 主机名）。
#[allow(unsafe_code)]
pub(crate) fn computer_name() -> Result<String, Error> {
    let mut size = 0u32;
    // SAFETY: 不传缓冲区时，该调用只把所需长度（含结尾的 0）写入 `size`。它返回的「缓冲区太小」
    // 是预期内的，不需要处理。
    let _ = unsafe { GetComputerNameExW(ComputerNameDnsHostname, None, &mut size) };

    let mut buffer = vec![0u16; size as usize];
    // SAFETY: 缓冲区长度与 `size` 一致，调用期间保持有效。
    unsafe {
        GetComputerNameExW(
            ComputerNameDnsHostname,
            Some(PWSTR(buffer.as_mut_ptr())),
            &mut size,
        )
    }?;
    Ok(from_utf16(&buffer))
}

/// 当前登录用户名。
#[allow(unsafe_code)]
pub(crate) fn user_name() -> Result<String, Error> {
    let mut size: u32 = 256;
    loop {
        let mut buffer = vec![0u16; size as usize];
        // SAFETY: `buffer` 能容纳 `size` 个 UTF-16 码元，调用期间保持有效。
        let result = unsafe { GetUserNameW(Some(PWSTR(buffer.as_mut_ptr())), &mut size) };
        match result {
            Ok(()) => return Ok(from_utf16(&buffer)),
            // 缓冲区不够时，系统把所需长度写回了 `size`，按新长度再试一次。
            Err(_) if size as usize > buffer.len() => continue,
            Err(error) => return Err(error),
        }
    }
}
