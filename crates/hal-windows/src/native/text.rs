//! 字符串的小工具。

/// 把系统填好的 UTF-16 缓冲区转成 `String`，在第一个 0 处截断。
pub(crate) fn from_utf16(buffer: &[u16]) -> String {
    let len = buffer
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..len])
}

/// 生成以 0 结尾的 UTF-16 串，供接收宽字符指针的 API 使用。
pub(crate) fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
