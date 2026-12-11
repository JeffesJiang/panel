//! 显卡：枚举 DXGI 适配器，取出每块显卡的原始描述。
//!
//! 这里只做采集。厂商名称、标识格式化等整理工作在 `hal-core::parse::gpu`。

use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_REMOTE, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_ERROR_NOT_FOUND,
    IDXGIAdapter1, IDXGIFactory1,
};

use super::error::CollectError;
use super::text;

/// 一块适配器的原始描述，尚未整理成展示值。
pub(crate) struct RawAdapter {
    pub description: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub dedicated_memory: u64,
    pub shared_memory: u64,
}

/// 微软自有的适配器厂商号：WARP 软件渲染器、基础显示适配器等合成适配器都挂在这个厂商下。
const MICROSOFT_VENDOR_ID: u32 = 0x1414;

/// 枚举本机的硬件显卡。软件渲染器与远程（虚拟化）适配器不算显卡，直接跳过。
#[allow(unsafe_code)]
pub(crate) fn adapters() -> Result<Vec<RawAdapter>, CollectError> {
    // 软件与远程两个标志，按位判断（命中任意一个就排除）。
    let excluded = (DXGI_ADAPTER_FLAG_SOFTWARE.0 | DXGI_ADAPTER_FLAG_REMOTE.0) as u32;
    let mut result = Vec::new();
    let mut index = 0;

    // SAFETY: 传给 DXGI 的都是它自己负责填充的输出指针，没有指向调用方数据的引用；
    // `CreateDXGIFactory1` 不要求调用线程先初始化 COM，返回的接口可以在本线程直接调用。
    // `Description` 是定长的 UTF-16 缓冲，以 0 结尾或占满 128 个单元，`from_utf16` 两种都能处理。
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        loop {
            let adapter: IDXGIAdapter1 = match factory.EnumAdapters1(index) {
                Ok(adapter) => adapter,
                // 枚举到此为止：这是 DXGI 表示「没有更多适配器」的约定方式。
                Err(error) if error.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(error) => return Err(error.into()),
            };
            let desc = adapter.GetDesc1()?;
            index += 1;

            // 部分虚拟机（例如 Hyper-V / Azure）上的 WARP 不带 SOFTWARE 标志，按厂商号兜底排除。
            if desc.Flags & excluded != 0 || desc.VendorId == MICROSOFT_VENDOR_ID {
                continue;
            }
            result.push(RawAdapter {
                description: text::from_utf16(&desc.Description),
                vendor_id: desc.VendorId,
                device_id: desc.DeviceId,
                dedicated_memory: desc.DedicatedVideoMemory as u64,
                shared_memory: desc.SharedSystemMemory as u64,
            });
        }
    }
    Ok(result)
}
