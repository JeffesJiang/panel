//! 处理器信息。

use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, RelationProcessorCore,
};
use windows::Win32::System::Threading::{
    ALL_PROCESSOR_GROUPS, GetActiveProcessorCount, GetActiveProcessorGroupCount,
};

use super::error::{CollectError, CollectResult};
use super::registry;

const PROCESSOR_KEY: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";

/// CPUID 的品牌字符串，例如 `Intel(R) Core(TM) i7-13700K`。
#[cfg(target_arch = "x86_64")]
pub(crate) fn brand_string() -> Option<String> {
    use core::arch::x86_64::__cpuid;

    let max_extended_leaf = __cpuid(0x8000_0000).eax;
    if max_extended_leaf < 0x8000_0004 {
        return None;
    }

    let mut bytes = [0u8; 48];
    for (chunk, leaf) in [0x8000_0002, 0x8000_0003, 0x8000_0004]
        .into_iter()
        .enumerate()
    {
        let result = __cpuid(leaf);
        for (piece, register) in [result.eax, result.ebx, result.ecx, result.edx]
            .into_iter()
            .enumerate()
        {
            let at = chunk * 16 + piece * 4;
            bytes[at..at + 4].copy_from_slice(&register.to_le_bytes());
        }
    }

    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim_matches(['\0', ' ']);
    // 品牌字符串里常见连续的空格，例如 `12th Gen  Intel(R) Core(TM)`。
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!collapsed.is_empty()).then_some(collapsed)
}

#[cfg(not(target_arch = "x86_64"))]
pub(crate) fn brand_string() -> Option<String> {
    None
}

/// 注册表里的处理器名称。系统在启动时根据 CPUID 填入。
pub(crate) fn registry_name() -> CollectResult<String> {
    registry::read_string(HKEY_LOCAL_MACHINE, PROCESSOR_KEY, "ProcessorNameString")
}

/// 全部处理器组里的逻辑处理器总数。
#[allow(unsafe_code)]
pub(crate) fn logical_processors() -> CollectResult<u32> {
    // SAFETY: 纯查询，不涉及指针；`ALL_PROCESSOR_GROUPS` 表示统计所有处理器组。
    let count = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
    if count == 0 {
        return Err(CollectError::Windows(windows::core::Error::from_win32()));
    }
    Ok(count)
}

/// 物理核心数。
///
/// [`GetLogicalProcessorInformationEx`] 一次调用只覆盖调用线程所在的处理器组，所以多处理器组的
/// 机器上不给出结果，宁可降级也不报一个偏小的数。M2 的 CPU 模块再补多处理器组的处理。
#[allow(unsafe_code)]
pub(crate) fn physical_cores() -> CollectResult<u32> {
    // SAFETY: 纯查询，不涉及指针。
    if unsafe { GetActiveProcessorGroupCount() } > 1 {
        return Err(CollectError::Unsupported);
    }

    let logical = logical_processors()? as usize;
    // 每条核心记录不超过 128 字节。多留余量，就不用处理「缓冲区不够」的错误分支。
    let capacity = 1024 + 128 * logical;
    let mut buffer = vec![0u64; capacity / size_of::<u64>()];
    let mut written = capacity as u32;
    // SAFETY: `buffer` 按 8 字节对齐，长度不小于 `written`，调用期间保持有效。系统把实际写入的
    // 字节数写回 `written`。
    unsafe {
        GetLogicalProcessorInformationEx(
            RelationProcessorCore,
            Some(buffer.as_mut_ptr().cast()),
            &mut written,
        )
    }?;
    Ok(count_core_records(&buffer, written as usize))
}

/// 数出缓冲区里 `RelationProcessorCore` 记录的条数。
///
/// 每条记录以「关系类型」「记录长度」两个 32 位字段开头，长度包含头部本身。
#[allow(unsafe_code)]
fn count_core_records(buffer: &[u64], written: usize) -> u32 {
    let bytes = buffer.as_ptr().cast::<u8>();
    let mut offset = 0usize;
    let mut cores = 0u32;

    while offset + 8 <= written {
        // SAFETY: 接下来的 8 个字节落在系统刚写入的 `written` 个字节之内，且已由系统初始化。
        // 按字节读取，不依赖对齐。
        let relationship = unsafe { bytes.add(offset).cast::<i32>().read_unaligned() };
        // SAFETY: 同上；长度字段紧随关系类型之后。
        let size = unsafe { bytes.add(offset + 4).cast::<u32>().read_unaligned() };
        // 记录长度不合法说明数据损坏，到此为止，不越界读。
        if size < 8 || offset + size as usize > written {
            break;
        }
        if relationship == RelationProcessorCore.0 {
            cores += 1;
        }
        offset += size as usize;
    }

    cores
}
