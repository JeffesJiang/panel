//! 把本机的 SMBIOS 表录成脱敏后的测试样本，并打印解析结果，用来核对。
//!
//! 用法：`cargo run -p hal-windows --example smbios_dump -- <脱敏输出文件> [--raw <原始文件>]`
//!
//! 默认只写脱敏后的表：序列号、UUID、资产标签换成了假值，BIOS、整机、主板、内存设备以外的结构
//! 只保留类型和长度，可以入库当测试样本（NFR-24）。`--raw` 会额外写一份原始表，
//! **含有真实的序列号与 UUID**，只应写到临时目录，用完即删。

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::Path;

use hal_core::parse::smbios;
use hal_windows::diagnostics::smbios_raw_table;

fn main() {
    let mut args = env::args_os().skip(1);
    let out = args.next().unwrap_or_else(|| usage("缺少脱敏输出文件"));
    let raw_out = match args.next() {
        None => None,
        Some(flag) if flag == "--raw" => {
            Some(args.next().unwrap_or_else(|| usage("--raw 后面缺少文件名")))
        }
        Some(_) => usage("不认识的参数（只支持 --raw <原始文件>）"),
    };

    let raw = smbios_raw_table().unwrap_or_else(|error| panic!("读取 SMBIOS 表失败：{error}"));
    if let Some(path) = raw_out {
        write(&path, &raw);
        println!(
            "原始表 {} 字节，已写入 {}（含敏感信息，用完即删）",
            raw.len(),
            path.display()
        );
    }

    let scrubbed = smbios::scrub(&raw).unwrap_or_else(|error| panic!("SMBIOS 表不成形：{error:?}"));
    write(&out, &scrubbed);
    println!(
        "脱敏后的表 {} 字节（原始 {} 字节），已写入 {}",
        scrubbed.len(),
        raw.len(),
        out.display()
    );

    let tables = smbios::Tables::parse(&scrubbed)
        .unwrap_or_else(|error| panic!("脱敏后的表解析失败：{error:?}"));
    println!("共 {} 个结构", tables.len());
    println!("BIOS：{:?}", smbios::bios(&tables));
    println!("主板：{:?}", smbios::baseboard(&tables));
    let memory = smbios::memory_layout(&tables);
    println!(
        "内存插槽数 {:?}，类型 {:?}，速率 {:?}，通道 {:?}",
        memory.slot_count.value, memory.memory_type, memory.speed, memory.channel_mode
    );
    for slot in memory.slots.value.iter().flatten() {
        println!("插槽 {slot:?}");
    }
    for module in memory.modules.value.iter().flatten() {
        // 只打印有没有序列号，不打印内容：样本虽已脱敏，输出的习惯不变。
        println!(
            "内存条 {:?} {:?} {:?} {:?} {:?} {:?} 厂商 {:?} 型号 {:?} 序列号{}",
            module.locator.value,
            module.bank.value,
            module.capacity,
            module.speed,
            module.memory_type,
            module.voltage,
            module.manufacturer.value,
            module.part_number.value,
            if module.serial_number.value.is_some() {
                "有"
            } else {
                "无"
            }
        );
    }
}

fn write(path: &OsString, bytes: &[u8]) {
    fs::write(Path::new(path), bytes)
        .unwrap_or_else(|error| panic!("写入 {} 失败：{error}", path.display()));
}

fn usage(message: &str) -> ! {
    panic!(
        "{message}。用法：cargo run -p hal-windows --example smbios_dump -- <脱敏输出文件> [--raw <原始文件>]"
    );
}
