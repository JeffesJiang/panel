//! 注册表读取。

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, REG_ROUTINE_FLAGS, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
};
use windows::core::{Error, HRESULT, PCWSTR};

use super::error::CollectError;
use super::text::{from_utf16, wide};

/// 读取一个 `REG_SZ` 值。
pub(crate) fn read_string(key: HKEY, subkey: &str, value: &str) -> Result<String, CollectError> {
    let bytes = query(key, subkey, value, RRF_RT_REG_SZ)?;
    // 末尾如果落单一个字节就忽略。
    let (pairs, _) = bytes.as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    Ok(from_utf16(&units))
}

/// 读取一个 `REG_DWORD` 值。
pub(crate) fn read_u32(key: HKEY, subkey: &str, value: &str) -> Result<u32, CollectError> {
    let bytes = query(key, subkey, value, RRF_RT_REG_DWORD)?;
    let bytes: [u8; 4] = bytes
        .as_slice()
        .try_into()
        .map_err(|_| CollectError::Unsupported)?;
    Ok(u32::from_le_bytes(bytes))
}

/// 读取一个值的全部字节。长度事先未知，所以先查询一次。
#[allow(unsafe_code)]
fn query(key: HKEY, subkey: &str, value: &str, flags: REG_ROUTINE_FLAGS) -> Result<Vec<u8>, Error> {
    let subkey = wide(subkey);
    let value = wide(value);

    let mut size = 0u32;
    // SAFETY: `subkey` 与 `value` 都是以 0 结尾的合法 UTF-16 串。不传数据缓冲区时，该调用只把
    // 所需字节数写入 `size`。
    let status = unsafe {
        RegGetValueW(
            key,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            flags,
            None,
            None,
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return Err(Error::from_hresult(HRESULT::from_win32(status.0)));
    }

    let mut buffer = vec![0u8; size as usize];
    // SAFETY: `buffer` 的长度就是上一步得到的 `size` 个字节，调用期间保持有效。`pcbdata` 同时传入，
    // 系统据此确认缓冲区足够大。
    let status = unsafe {
        RegGetValueW(
            key,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            flags,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return Err(Error::from_hresult(HRESULT::from_win32(status.0)));
    }

    buffer.truncate(size as usize);
    Ok(buffer)
}
