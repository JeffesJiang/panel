//! 技术验证 S3（需求文档 §6.3）：标准用户权限下能不能读到硬盘温度？
//!
//! 用法：`cargo run -p hal-windows --example storage_temperature`
//!
//! 只做只读查询。每块物理磁盘都以「不请求任何访问权限」的方式打开，依次查询：
//! 1. 总线类型（`StorageAdapterProperty`）；
//! 2. 温度（`StorageDeviceTemperatureProperty`）；
//! 3. 对 NVMe 盘，健康日志页里的综合温度。
//!
//! 在装有 SATA 盘的机器上以普通用户身份运行一次，第 2 项对 SATA 盘的结果就是 S3 的答案：
//! 成功说明 SATA 温度不需要管理员权限，失败说明需要。
#![allow(unsafe_code)]

use std::fmt::Write as _;
use std::ptr::read_unaligned;

use windows::Win32::Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::{
    IOCTL_STORAGE_QUERY_PROPERTY, NVMeDataTypeLogPage, PropertyStandardQuery, ProtocolTypeNvme,
    STORAGE_ADAPTER_DESCRIPTOR, STORAGE_DESCRIPTOR_HEADER, STORAGE_PROPERTY_ID,
    STORAGE_PROPERTY_QUERY, STORAGE_PROTOCOL_DATA_DESCRIPTOR, STORAGE_PROTOCOL_SPECIFIC_DATA,
    STORAGE_QUERY_TYPE, StorageAdapterProperty, StorageDeviceProtocolSpecificProperty,
    StorageDeviceTemperatureProperty,
};
use windows::core::{Error, HRESULT, PCWSTR};

/// 最多检查多少块物理磁盘。
const MAX_DRIVES: u32 = 16;
/// 输出缓冲区大小，足以容纳这里查询的各种描述符。
const OUTPUT_CAPACITY: usize = 4096;
/// NVMe 健康日志页的编号（`NVME_LOG_PAGE_HEALTH_INFO`）与长度。windows crate 没有这两个定义。
const NVME_HEALTH_LOG_PAGE: u32 = 0x02;
const NVME_HEALTH_LOG_SIZE: u32 = 512;

fn main() {
    println!("S3: storage temperature without elevation");
    for index in 0..MAX_DRIVES {
        match open_drive(index) {
            Ok(handle) => {
                report_drive(index, handle);
                // SAFETY: 句柄由 `open_drive` 成功返回，且只在这里关闭一次。
                unsafe { CloseHandle(handle) }.expect("CloseHandle failed");
            }
            // 磁盘编号是连续的，遇到第一块不存在的就结束。
            Err(error) if error.code() == HRESULT::from_win32(ERROR_FILE_NOT_FOUND.0) => break,
            Err(error) => println!("PhysicalDrive{index}: cannot open ({error})"),
        }
    }
}

/// 以「不请求任何访问权限」的方式打开一块物理磁盘。
fn open_drive(index: u32) -> Result<HANDLE, Error> {
    let path: Vec<u16> = format!(r"\\.\PhysicalDrive{index}")
        .encode_utf16()
        .chain(Some(0))
        .collect();
    // SAFETY: 路径以 0 结尾。访问权限传 0，表示不请求读写权限，只用来发送查询类的 IOCTL。
    unsafe {
        CreateFileW(
            PCWSTR(path.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
}

/// 发送一次 `IOCTL_STORAGE_QUERY_PROPERTY`，返回系统写入的字节数。
fn query_property(handle: HANDLE, property: STORAGE_PROPERTY_ID) -> Result<Vec<u8>, Error> {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: property,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    query_property_raw(
        handle,
        (&query as *const STORAGE_PROPERTY_QUERY).cast(),
        size_of::<STORAGE_PROPERTY_QUERY>(),
    )
}

fn query_property_raw(
    handle: HANDLE,
    input: *const u8,
    input_len: usize,
) -> Result<Vec<u8>, Error> {
    let mut output = vec![0u8; OUTPUT_CAPACITY];
    let mut returned = 0u32;
    // SAFETY: `input` 指向调用方构造好的完整输入结构，长度为 `input_len`；输出缓冲区在调用期间
    // 保持有效，`returned` 接收实际写入的字节数。不使用重叠 I/O，所以最后一个参数为空。
    unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(input.cast()),
            input_len as u32,
            Some(output.as_mut_ptr().cast()),
            output.len() as u32,
            Some(&mut returned),
            None,
        )
    }?;
    output.truncate(returned as usize);
    Ok(output)
}

fn report_drive(index: u32, handle: HANDLE) {
    let bus = match bus_type(handle) {
        Ok(bus) => bus,
        Err(error) => {
            println!("  bus type: FAILED ({error})");
            "Other"
        }
    };
    println!("PhysicalDrive{index}  bus: {bus}");
    report_temperature_property(handle);
    if bus == "NVMe" {
        report_nvme_health(handle);
    }
}

/// `STORAGE_BUS_TYPE` 的编号。windows crate 把这个字段暴露成了 `u8`，所以这里自己列出常见的几种。
fn bus_type_name(value: u8) -> &'static str {
    match value {
        0x03 => "ATA",
        0x07 => "USB",
        0x08 => "RAID",
        0x0A => "SAS",
        0x0B => "SATA",
        0x0E => "Virtual",
        0x11 => "NVMe",
        _ => "Other",
    }
}

fn bus_type(handle: HANDLE) -> Result<&'static str, Error> {
    let output = query_property(handle, StorageAdapterProperty)?;
    if output.len() < size_of::<STORAGE_ADAPTER_DESCRIPTOR>() {
        return Ok("Other");
    }
    // 适配器描述符从偏移 0 开始：它自己就以「版本」「长度」开头，兼作 `STORAGE_DESCRIPTOR_HEADER`，
    // 前面没有另外的头。这是实测得到的布局。
    // SAFETY: 上面确认过缓冲区里有完整的一个 `STORAGE_ADAPTER_DESCRIPTOR`；输出缓冲区只按 1 字节对齐，
    // 所以用 `read_unaligned` 复制一份再读字段。
    let adapter: STORAGE_ADAPTER_DESCRIPTOR = unsafe { read_unaligned(output.as_ptr().cast()) };
    Ok(bus_type_name(adapter.BusType))
}

/// `STORAGE_TEMPERATURE_DATA_DESCRIPTOR`（ntddstor.h）。windows crate 没有这个类型，按 SDK 头文件手写。
#[repr(C)]
struct StorageTemperatureDataDescriptor {
    version: u32,
    size: u32,
    /// 超过它可能损坏设备或丢失数据。
    critical_temperature: i16,
    /// 超过它会影响寿命或性能。
    warning_temperature: i16,
    info_count: u16,
    reserved0: [u8; 2],
    reserved1: [u32; 2],
}

fn report_temperature_property(handle: HANDLE) {
    let output = match query_property(handle, StorageDeviceTemperatureProperty) {
        Ok(output) => output,
        Err(error) => {
            println!("  StorageDeviceTemperatureProperty: FAILED ({error})");
            return;
        }
    };
    if output.len() < size_of::<StorageTemperatureDataDescriptor>() {
        println!("  StorageDeviceTemperatureProperty: OK, but the buffer is too short");
        return;
    }
    // SAFETY: 上面确认过缓冲区里有一个完整的描述符；缓冲区只按 1 字节对齐，所以复制一份再读。
    let descriptor: StorageTemperatureDataDescriptor =
        unsafe { read_unaligned(output.as_ptr().cast()) };

    let mut line = format!(
        "  StorageDeviceTemperatureProperty: OK, {} sensor(s), warning {} C, critical {} C",
        descriptor.info_count, descriptor.warning_temperature, descriptor.critical_temperature
    );
    // 紧跟在描述符后面的是 `info_count` 条 16 字节的 `STORAGE_TEMPERATURE_INFO`，每条以「序号 u16」
    // 「温度 i16」开头。序号 0 是综合温度。
    for sensor in 0..descriptor.info_count as usize {
        let at = size_of::<StorageTemperatureDataDescriptor>() + sensor * 16;
        let Some(record) = output.get(at..at + 4) else {
            break;
        };
        let index = u16::from_le_bytes([record[0], record[1]]);
        let temperature = i16::from_le_bytes([record[2], record[3]]);
        let _ = write!(line, "  [{index}] {temperature} C");
    }
    println!("{line}");
}

/// 查询 NVMe 健康日志页用的输入结构。
///
/// 对应 C 里的 `STORAGE_PROPERTY_QUERY`，其中 `AdditionalParameters` 是一个柔性数组，实际放的是
/// `STORAGE_PROTOCOL_SPECIFIC_DATA`。两个类型在这里都是定长的，直接并排定义最清楚。
#[repr(C)]
struct NvmeLogQuery {
    property_id: STORAGE_PROPERTY_ID,
    query_type: STORAGE_QUERY_TYPE,
    protocol: STORAGE_PROTOCOL_SPECIFIC_DATA,
}

fn report_nvme_health(handle: HANDLE) {
    let query = NvmeLogQuery {
        property_id: StorageDeviceProtocolSpecificProperty,
        query_type: PropertyStandardQuery,
        protocol: STORAGE_PROTOCOL_SPECIFIC_DATA {
            ProtocolType: ProtocolTypeNvme,
            DataType: NVMeDataTypeLogPage.0 as u32,
            ProtocolDataRequestValue: NVME_HEALTH_LOG_PAGE,
            ProtocolDataRequestSubValue: 0,
            ProtocolDataOffset: size_of::<STORAGE_PROTOCOL_SPECIFIC_DATA>() as u32,
            ProtocolDataLength: NVME_HEALTH_LOG_SIZE,
            ..Default::default()
        },
    };
    let output = match query_property_raw(
        handle,
        (&query as *const NvmeLogQuery).cast(),
        size_of::<NvmeLogQuery>(),
    ) {
        Ok(output) => output,
        Err(error) => {
            println!("  NVMe health log: FAILED ({error})");
            return;
        }
    };

    // SAFETY: 输出以一个完整的 `STORAGE_PROTOCOL_DATA_DESCRIPTOR` 开头；缓冲区只按 1 字节对齐，
    // 所以复制一份再读。
    let descriptor: STORAGE_PROTOCOL_DATA_DESCRIPTOR =
        unsafe { read_unaligned(output.as_ptr().cast()) };
    // `ProtocolDataOffset` 是相对于 `STORAGE_PROTOCOL_SPECIFIC_DATA` 的偏移，而输出缓冲区前面还有
    // 8 字节的 `STORAGE_DESCRIPTOR_HEADER`。
    let data_at = size_of::<STORAGE_DESCRIPTOR_HEADER>()
        + descriptor.ProtocolSpecificData.ProtocolDataOffset as usize;
    let Some(data) = output.get(data_at..).filter(|data| data.len() >= 10) else {
        println!("  NVMe health log: OK, but the buffer is too short");
        return;
    };

    // NVMe 健康日志页：第 0 字节是严重告警位，第 1–2 字节是综合温度（开尔文），第 3、4 字节是告警
    // 阈值与临界阈值（摄氏度），第 9 字节是已用寿命百分比。
    let kelvin = |at: usize| u16::from_le_bytes([data[at], data[at + 1]]);
    let celsius = |at: usize| i32::from(kelvin(at)) - 273;
    println!(
        "  NVMe health log (first 32 bytes): {}",
        data.iter()
            .take(32)
            .map(|byte| format!("{byte:02x}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    println!(
        "  NVMe health log: OK, composite temperature {} C (warning {} C, critical {} C), life used {}%",
        celsius(1),
        data[3],
        data[4],
        data[9]
    );
    for sensor in 1..8 {
        let at = 16 + (sensor - 1) * 2;
        if at + 1 < data.len() && kelvin(at) != 0 {
            println!("    temperature sensor {sensor}: {} C", celsius(at));
        }
    }
}
