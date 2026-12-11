//! 主板固件表（SMBIOS）的原始字节。
//!
//! 这里只负责采集。解析在 `hal-core::parse::smbios`，是不依赖真机的纯函数，
//! 可以用录制的原始样本完整测试（NFR-24：采集层与解析层分离）。

use windows::Win32::System::SystemInformation::{GetSystemFirmwareTable, RSMB};
use windows::core::Error;

/// 本机的 SMBIOS 原始表，含开头的表头。标准用户权限即可读取。
#[allow(unsafe_code)]
pub(crate) fn raw_table() -> Result<Vec<u8>, Error> {
    // SAFETY: 不传缓冲区是文档允许的用法，这次调用只查询所需的大小。
    let size = unsafe { GetSystemFirmwareTable(RSMB, 0, None) };
    if size == 0 {
        return Err(Error::from_win32());
    }

    let mut buffer = vec![0u8; size as usize];
    // SAFETY: 缓冲区的长度就是上一步查到的大小；函数最多写入这么多字节，返回值是实际写入量。
    let written = unsafe { GetSystemFirmwareTable(RSMB, 0, Some(&mut buffer)) };
    if written == 0 {
        return Err(Error::from_win32());
    }
    buffer.truncate(written as usize);
    Ok(buffer)
}
