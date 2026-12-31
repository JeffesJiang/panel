//! 内存设备（类型 17）与物理内存阵列（类型 16）：插槽、内存条，以及由它们汇总出来的几项。
//!
//! 偏移依据 SMBIOS 规范 DSP0134 3.6.0 的表 76（类型 17）和表 72（类型 16）。

use std::collections::BTreeSet;

use crate::field::{Confidence, FieldError, FieldSpec, FieldValue, Source};
use crate::model::memory::{
    memory_module_specs as module, memory_slot_specs as slot, memory_specs,
};
use crate::model::{ChannelMode, MemoryModule, MemorySlot, MemorySlotState, MemoryType};

use super::table::{Field, Structure, TYPE_MEMORY_ARRAY, TYPE_MEMORY_DEVICE, Tables, text};

/// 类型 16 的用途（05h）：系统内存。显存之类的阵列不算内存插槽。
const ARRAY_USE_SYSTEM_MEMORY: u8 = 0x03;

const MEBIBYTE: u64 = 1024 * 1024;
/// 速率在表里以 MT/s 记，换算成每秒传输次数。
const MEGATRANSFER: u64 = 1_000_000;

/// 从固件表里读出来的内存信息，已经装配成字段信封。
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryLayout {
    pub slot_count: FieldValue<u32>,
    pub slots: FieldValue<Vec<MemorySlot>>,
    pub modules: FieldValue<Vec<MemoryModule>>,
    pub memory_type: FieldValue<MemoryType>,
    pub speed: FieldValue<u64>,
    pub channel_mode: FieldValue<ChannelMode>,
}

impl MemoryLayout {
    pub fn failed(error: FieldError) -> Self {
        Self {
            slot_count: degraded(&memory_specs::slot_count, error),
            slots: degraded(&memory_specs::slots, error),
            modules: degraded(&memory_specs::modules, error),
            memory_type: degraded(&memory_specs::memory_type, error),
            speed: degraded(&memory_specs::speed, error),
            // 这个字段只允许「估算」一种置信度，降级时也沿用。
            channel_mode: memory_specs::channel_mode.error(
                error,
                Source::SmBios,
                Confidence::Estimated,
            ),
        }
    }
}

fn degraded<T>(spec: &FieldSpec, error: FieldError) -> FieldValue<T> {
    spec.error(error, Source::SmBios, Confidence::Exact)
}

/// 从固件表里读出插槽与内存条，并汇总出内存类型、速率与通道模式。
pub fn memory_layout(tables: &Tables<'_>) -> MemoryLayout {
    let source = Source::SmBios;
    let devices: Vec<Device> = tables
        .of_kind(TYPE_MEMORY_DEVICE)
        .map(parse_device)
        .collect();
    let installed: Vec<&Device> = devices.iter().filter(|device| device.populated).collect();

    let slot_count = match (declared_slots(tables), u32::try_from(devices.len())) {
        // 固件没有登记内存阵列（或者登记的不是系统内存）：数它报告了多少个插槽。
        (0, Ok(reported)) if reported > 0 => memory_specs::slot_count.exact(reported, source),
        (0, _) => degraded(&memory_specs::slot_count, FieldError::NotSupported),
        (declared, _) => memory_specs::slot_count.exact(declared, source),
    };
    let (slots, modules) = if devices.is_empty() {
        (
            degraded(&memory_specs::slots, FieldError::NotSupported),
            degraded(&memory_specs::modules, FieldError::NotSupported),
        )
    } else {
        (
            memory_specs::slots.exact(devices.iter().map(to_slot).collect(), source),
            memory_specs::modules.exact(
                installed.iter().map(|device| to_module(device)).collect(),
                source,
            ),
        )
    };

    MemoryLayout {
        slot_count,
        slots,
        modules,
        memory_type: common_memory_type(&installed),
        speed: common_speed(&installed),
        channel_mode: infer_channel_mode(&installed),
    }
}

/// 类型 16 里登记的内存设备数之和。
fn declared_slots(tables: &Tables<'_>) -> u32 {
    tables
        .of_kind(TYPE_MEMORY_ARRAY)
        .filter(|array| array.byte(0x05) == Some(ARRAY_USE_SYSTEM_MEMORY))
        .filter_map(|array| array.word(0x0D))
        .map(u32::from)
        .sum()
}

/// 已安装内存条共同的类型。各根类型不一致，或者有读不出来的，就不猜。
fn common_memory_type(installed: &[&Device]) -> FieldValue<MemoryType> {
    let types: BTreeSet<MemoryType> = installed
        .iter()
        .filter_map(|device| match device.memory_type {
            Field::Value(memory_type) => Some(memory_type),
            _ => None,
        })
        .collect();
    // 每一根的类型都读得到，而且全都一样，才算数。
    if types.len() == 1
        && installed
            .iter()
            .all(|device| matches!(device.memory_type, Field::Value(_)))
    {
        let memory_type = types.iter().next().copied().unwrap_or(MemoryType::Sdram);
        memory_specs::memory_type.exact(memory_type, Source::SmBios)
    } else if installed.is_empty() {
        degraded(&memory_specs::memory_type, FieldError::NotSupported)
    } else {
        degraded(&memory_specs::memory_type, FieldError::Unknown)
    }
}

/// 已安装内存条共同的配置速率。各根不一致时，系统按最慢的一根运行，所以取最小值并标为估算。
fn common_speed(installed: &[&Device]) -> FieldValue<u64> {
    if installed.is_empty() {
        return degraded(&memory_specs::speed, FieldError::NotSupported);
    }
    let speeds: Vec<u64> = installed
        .iter()
        .filter_map(|device| match device.speed {
            Field::Value(speed) => Some(speed),
            _ => None,
        })
        .collect();
    // 有一根读不到速率：不猜。
    if speeds.len() < installed.len() {
        return degraded(&memory_specs::speed, FieldError::Unknown);
    }
    let slowest = speeds.iter().copied().min().unwrap_or_default();
    if speeds.iter().all(|speed| *speed == slowest) {
        memory_specs::speed.exact(slowest, Source::SmBios)
    } else {
        memory_specs::speed.estimated(slowest, Source::SmBios)
    }
}

/// 通道模式的启发式推断（需求文档 FR-04：按插槽布局推断，可能误判）。
fn infer_channel_mode(installed: &[&Device]) -> FieldValue<ChannelMode> {
    if installed.is_empty() {
        return memory_specs::channel_mode.error(
            FieldError::NotSupported,
            Source::SmBios,
            Confidence::Estimated,
        );
    }
    let unknown = || {
        memory_specs::channel_mode.error(FieldError::Unknown, Source::SmBios, Confidence::Estimated)
    };
    match guess_channels(installed) {
        1 => memory_specs::channel_mode.estimated(ChannelMode::Single, Source::SmBios),
        2 => memory_specs::channel_mode.estimated(ChannelMode::Dual, Source::SmBios),
        3 => memory_specs::channel_mode.estimated(ChannelMode::Triple, Source::SmBios),
        // 四条通道只有在每根内存条都带着可用的通道信息时才认：只按条数分不清
        // 「四通道各一根」和「双通道各插两根」。
        4 if every_bank_is_known(installed) => {
            memory_specs::channel_mode.estimated(ChannelMode::Quad, Source::SmBios)
        }
        _ => unknown(),
    }
}

/// 估计用上了几个通道。
fn guess_channels(installed: &[&Device]) -> usize {
    if every_bank_is_known(installed) {
        // 同一个通道里的内存条，固件给的通道名相同：不同的名字有几个，就是几个通道。
        let channels: BTreeSet<&str> = installed
            .iter()
            .filter_map(|device| match &device.bank {
                Field::Value(bank) => Some(bank.as_str()),
                _ => None,
            })
            .collect();
        channels.len()
    } else {
        // 固件没给出可用的通道信息：只按条数猜。
        installed.len()
    }
}

fn every_bank_is_known(installed: &[&Device]) -> bool {
    installed
        .iter()
        .all(|device| matches!(device.bank, Field::Value(_)))
}

/// 一条类型 17 的结构（一个插槽）解析出来的内容。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Device {
    /// 插槽里有没有内存条。
    populated: bool,
    locator: Field<String>,
    bank: Field<String>,
    /// 容量，单位字节。
    capacity: Field<u64>,
    /// 配置速率，每秒传输次数。
    speed: Field<u64>,
    memory_type: Field<MemoryType>,
    /// 配置电压，单位毫伏。
    voltage: Field<u32>,
    manufacturer: Field<String>,
    part_number: Field<String>,
    serial_number: Field<String>,
}

fn parse_device(structure: &Structure<'_>) -> Device {
    let capacity = capacity(structure);
    Device {
        populated: !matches!(capacity, Capacity::Empty),
        capacity: match capacity {
            Capacity::Known(bytes) => Field::Value(bytes),
            Capacity::Empty | Capacity::Unknown => Field::Unknown,
        },
        // 10h 位置、11h 通道、12h 类型、17h 厂商、18h 序列号、1Ah 型号。
        locator: text(structure, 0x10),
        bank: text(structure, 0x11),
        memory_type: match structure.byte(0x12) {
            None => Field::NotSupported,
            Some(code) => memory_type(code).map_or(Field::Unknown, Field::Value),
        },
        manufacturer: text(structure, 0x17),
        serial_number: text(structure, 0x18),
        part_number: text(structure, 0x1A),
        speed: configured_speed(structure),
        voltage: configured_voltage(structure),
    }
}

fn to_slot(device: &Device) -> MemorySlot {
    let source = Source::SmBios;
    MemorySlot {
        locator: device.locator.clone().into_field(&slot::locator, source),
        bank: device.bank.clone().into_field(&slot::bank, source),
        state: slot::state.exact(
            if device.populated {
                MemorySlotState::Populated
            } else {
                MemorySlotState::Empty
            },
            source,
        ),
    }
}

fn to_module(device: &Device) -> MemoryModule {
    let source = Source::SmBios;
    MemoryModule {
        locator: device.locator.clone().into_field(&module::locator, source),
        bank: device.bank.clone().into_field(&module::bank, source),
        capacity: device
            .capacity
            .clone()
            .into_field(&module::capacity, source),
        speed: device.speed.clone().into_field(&module::speed, source),
        memory_type: device
            .memory_type
            .clone()
            .into_field(&module::memory_type, source),
        voltage: device.voltage.clone().into_field(&module::voltage, source),
        manufacturer: device
            .manufacturer
            .clone()
            .into_field(&module::manufacturer, source),
        part_number: device
            .part_number
            .clone()
            .into_field(&module::part_number, source),
        serial_number: device
            .serial_number
            .clone()
            .into_field(&module::serial_number, source),
    }
}

/// 类型（12h，规范表 78）。表里还有更老的类型和 HBM，没有收录，按未识别处理。
fn memory_type(code: u8) -> Option<MemoryType> {
    match code {
        0x0F => Some(MemoryType::Sdram),
        0x12 => Some(MemoryType::Ddr),
        0x13 => Some(MemoryType::Ddr2),
        0x18 => Some(MemoryType::Ddr3),
        0x1A => Some(MemoryType::Ddr4),
        0x22 => Some(MemoryType::Ddr5),
        0x1B => Some(MemoryType::Lpddr),
        0x1C => Some(MemoryType::Lpddr2),
        0x1D => Some(MemoryType::Lpddr3),
        0x1E => Some(MemoryType::Lpddr4),
        0x23 => Some(MemoryType::Lpddr5),
        _ => None,
    }
}

enum Capacity {
    /// 这个插槽没有插内存条。
    Empty,
    Known(u64),
    Unknown,
}

/// 容量（0Ch 的 Size，放不下时用 1Ch 的 Extended Size），单位字节。
fn capacity(device: &Structure<'_>) -> Capacity {
    let Some(size) = device.word(0x0C) else {
        return Capacity::Unknown;
    };
    match size {
        0 => Capacity::Empty,
        // 旧版规范的写法：7FFEh 是未知，7FFFh 表示真正的容量在 Extended Size 里。
        0x7FFE => Capacity::Unknown,
        // 3.6 起容量大到放不下时也写 FFFFh。
        0x7FFF | 0xFFFF => extended_size(device).map_or(Capacity::Unknown, Capacity::Known),
        // 最高位为 0 时以 MiB 计，为 1 时以 KiB 计。
        size if size & 0x8000 == 0 => Capacity::Known(u64::from(size) * MEBIBYTE),
        size => Capacity::Known(u64::from(size & 0x7FFF) * 1024),
    }
}

/// 1Ch 的 Extended Size：低 31 位是以 MiB 计的容量。
fn extended_size(device: &Structure<'_>) -> Option<u64> {
    let megabytes = u64::from(device.dword(0x1C)? & 0x7FFF_FFFF);
    (megabytes != 0).then(|| megabytes * MEBIBYTE)
}

/// 配置速率（20h，2.7 起），每秒传输次数。更早的固件只有 15h 的速率，用它代替。
fn configured_speed(device: &Structure<'_>) -> Field<u64> {
    let (offset, extended_offset) = if device.byte(0x20).is_some() {
        (0x20, 0x58)
    } else {
        (0x15, 0x54)
    };
    let Some(speed) = device.word(offset) else {
        return Field::NotSupported;
    };
    match speed {
        0 => Field::Unknown,
        // FFFFh 表示 65,535 MT/s 或更快，实际值在扩展字段里。
        0xFFFF => match device.dword(extended_offset) {
            Some(extended) if extended != 0 => Field::Value(u64::from(extended) * MEGATRANSFER),
            _ => Field::Unknown,
        },
        speed => Field::Value(u64::from(speed) * MEGATRANSFER),
    }
}

/// 配置电压（26h，2.8 起），单位毫伏。
fn configured_voltage(device: &Structure<'_>) -> Field<u32> {
    match device.word(0x26) {
        None => Field::NotSupported,
        Some(0) => Field::Unknown,
        Some(millivolts) => Field::Value(u32::from(millivolts)),
    }
}

#[cfg(test)]
mod tests {
    use crate::field::Unit;

    use super::super::table::testing::{structure, table};
    use super::*;

    const GIBIBYTE: u64 = 1024 * MEBIBYTE;
    const STRINGS: &[&str] = &[
        "DIMM 1",
        "P0 CHANNEL A",
        "Jazer",
        "REAL-SERIAL",
        "ASSET",
        "PART-1",
    ];

    fn le16(value: u16) -> [u8; 2] {
        value.to_le_bytes()
    }

    /// 一条长度 0x28 的类型 17 结构，带 2.8 起的电压字段。
    fn device_bytes(
        size: u16,
        configured_speed: u16,
        memory_type: u8,
        voltage: u16,
        strings: &[&str],
    ) -> Vec<u8> {
        let mut formatted = Vec::new();
        formatted.extend_from_slice(&le16(0x0001)); // 04h 所属的内存阵列
        formatted.extend_from_slice(&le16(0xFFFE)); // 06h 错误信息句柄：没有
        formatted.extend_from_slice(&le16(64)); // 08h 总宽度
        formatted.extend_from_slice(&le16(64)); // 0Ah 数据宽度
        formatted.extend_from_slice(&le16(size)); // 0Ch 容量
        formatted.push(0x09); // 0Eh 形态：DIMM
        formatted.push(0); // 0Fh 设备组
        formatted.extend_from_slice(&[1, 2, memory_type]); // 10h 位置、11h 通道、12h 类型
        formatted.extend_from_slice(&le16(0)); // 13h 类型细节
        formatted.extend_from_slice(&le16(configured_speed)); // 15h 标称速率
        formatted.extend_from_slice(&[3, 4, 5, 6]); // 17h 厂商、18h 序列号、19h 资产标签、1Ah 型号
        formatted.push(1); // 1Bh rank
        formatted.extend_from_slice(&[0; 4]); // 1Ch 扩展容量
        formatted.extend_from_slice(&le16(configured_speed)); // 20h 配置速率
        formatted.extend_from_slice(&le16(voltage)); // 22h 最低电压
        formatted.extend_from_slice(&le16(voltage)); // 24h 最高电压
        formatted.extend_from_slice(&le16(voltage)); // 26h 配置电压
        assert_eq!(formatted.len(), 0x24);
        structure(TYPE_MEMORY_DEVICE, &formatted, strings)
    }

    /// 一根内存条，字符串依次是位置、通道、厂商、序列号、资产标签、型号。
    fn device(size: u16, configured_speed: u16, memory_type: u8, voltage: u16) -> Vec<u8> {
        device_bytes(size, configured_speed, memory_type, voltage, STRINGS)
    }

    /// 一条长度 0x0F 的类型 16 结构：`slots` 个插槽的 system memory 阵列。
    fn array(slots: u16) -> Vec<u8> {
        let mut formatted = Vec::new();
        formatted.extend_from_slice(&[0x03, ARRAY_USE_SYSTEM_MEMORY, 0x03]); // 位置、用途、纠错
        formatted.extend_from_slice(&1_048_576u32.to_le_bytes()); // 07h 最大容量（KiB）
        formatted.extend_from_slice(&le16(0xFFFE)); // 0Bh 错误信息句柄
        formatted.extend_from_slice(&le16(slots)); // 0Dh 内存设备数
        assert_eq!(formatted.len(), 0x0F - 4);
        structure(TYPE_MEMORY_ARRAY, &formatted, &[])
    }

    fn layout(parts: &[Vec<u8>]) -> MemoryLayout {
        let raw = table(parts);
        memory_layout(&Tables::parse(&raw).unwrap())
    }

    #[test]
    fn slots_and_modules_are_read_from_type_17() {
        let parsed = layout(&[
            array(4),
            device(0x4000, 6000, 0x22, 1100),
            device(0, 0, 0x22, 0),
            device(0xFFFF, 6000, 0x22, 1100),
        ]);

        assert_eq!(parsed.slot_count.value, Some(4));
        let slots = parsed.slots.value.unwrap();
        assert_eq!(slots.len(), 3);
        assert_eq!(slots[0].state.value, Some(MemorySlotState::Populated));
        assert_eq!(slots[1].state.value, Some(MemorySlotState::Empty));
        assert_eq!(slots[0].locator.value.as_deref(), Some("DIMM 1"));
        assert_eq!(slots[0].bank.value.as_deref(), Some("P0 CHANNEL A"));

        let modules = parsed.modules.value.unwrap();
        assert_eq!(modules.len(), 2, "空插槽不进内存条列表");
        let first = &modules[0];
        assert_eq!(first.capacity.value, Some(16 * GIBIBYTE));
        assert_eq!(first.capacity.unit, Unit::Byte);
        assert_eq!(first.speed.value, Some(6_000_000_000));
        assert_eq!(first.speed.unit, Unit::TransferPerSecond);
        assert_eq!(first.memory_type.value, Some(MemoryType::Ddr5));
        assert_eq!(first.voltage.value, Some(1100));
        assert_eq!(first.manufacturer.value.as_deref(), Some("Jazer"));
        assert_eq!(first.part_number.value.as_deref(), Some("PART-1"));
        assert_eq!(first.serial_number.value.as_deref(), Some("REAL-SERIAL"));
        assert!(first.serial_number.sensitive);
        // 容量未知的插槽算插了内存条，只是容量读不到。
        assert_eq!(modules[1].capacity.error, Some(FieldError::Unknown));

        assert_eq!(parsed.memory_type.value, Some(MemoryType::Ddr5));
        assert_eq!(parsed.memory_type.confidence, Confidence::Exact);
        assert_eq!(parsed.speed.value, Some(6_000_000_000));
        assert_eq!(parsed.speed.confidence, Confidence::Exact);
        // 两根内存条的通道名相同：推断为单通道。
        assert_eq!(parsed.channel_mode.value, Some(ChannelMode::Single));
        assert_eq!(parsed.channel_mode.confidence, Confidence::Estimated);
    }

    #[test]
    fn unusual_sizes_are_decoded() {
        let parsed = layout(&[
            array(5),
            device(0xFFFF, 6000, 0x22, 1100), // 没有 Extended Size：未知
            device(0x8100, 6000, 0x22, 1100), // 最高位为 1：以 KiB 计
            device(0x7FFE, 6000, 0x22, 1100), // 旧规范的「未知」
        ]);
        let modules = parsed.modules.value.unwrap();
        assert_eq!(modules[0].capacity.error, Some(FieldError::Unknown));
        assert_eq!(modules[1].capacity.value, Some(256 * 1024));
        assert_eq!(modules[2].capacity.error, Some(FieldError::Unknown));

        // 容量放不进 0Ch：真正的容量在 1Ch，以 MiB 计。
        let mut big = device(0xFFFF, 6000, 0x22, 1100);
        big[0x1C..0x20].copy_from_slice(&0x0002_0000u32.to_le_bytes());
        let modules = layout(&[array(1), big]).modules.value.unwrap();
        assert_eq!(modules[0].capacity.value, Some(128 * GIBIBYTE));
    }

    #[test]
    fn mixed_speeds_take_the_slowest_as_an_estimate_and_unknowns_are_not_guessed() {
        let slow = device(0x4000, 4800, 0x22, 1100);
        let fast = device(0x4000, 6000, 0x22, 1100);
        let unknown_speed = device(0x4000, 0, 0x22, 1100);

        let mixed = layout(&[array(2), slow.clone(), fast.clone()]);
        assert_eq!(mixed.speed.value, Some(4_800_000_000));
        assert_eq!(mixed.speed.confidence, Confidence::Estimated);

        let unknown = layout(&[array(2), fast.clone(), unknown_speed]);
        assert_eq!(unknown.speed.error, Some(FieldError::Unknown));

        // 类型不一致时不猜。
        let other_type = device(0x4000, 6000, 0x1A, 1100);
        let mixed_types = layout(&[array(2), fast, other_type]);
        assert_eq!(mixed_types.memory_type.error, Some(FieldError::Unknown));
    }

    /// 一根 16 GiB 的 DDR5-6000，插在给定的通道里。
    fn device_in(bank: &str) -> Vec<u8> {
        device_bytes(
            0x4000,
            6000,
            0x22,
            1100,
            &["DIMM 1", bank, "Jazer", "REAL-SERIAL", "ASSET", "PART-1"],
        )
    }

    fn channel_mode_of(parts: &[Vec<u8>]) -> FieldValue<ChannelMode> {
        layout(parts).channel_mode
    }

    #[test]
    fn channel_mode_is_inferred_from_bank_names() {
        // 通道名不同就算不同的通道：同一个通道插两根，仍然是单通道。
        let a = device_in("P0 CHANNEL A");
        let b = device_in("P0 CHANNEL B");
        let c = device_in("P0 CHANNEL C");
        let d = device_in("P0 CHANNEL D");
        let mode = |devices: &[Vec<u8>]| channel_mode_of(devices).value;
        assert_eq!(mode(std::slice::from_ref(&a)), Some(ChannelMode::Single));
        assert_eq!(mode(&[a.clone(), a.clone()]), Some(ChannelMode::Single));
        assert_eq!(mode(&[a.clone(), b.clone()]), Some(ChannelMode::Dual));
        assert_eq!(
            mode(&[a.clone(), a.clone(), b.clone(), b.clone()]),
            Some(ChannelMode::Dual)
        );
        assert_eq!(
            mode(&[a.clone(), b.clone(), c.clone()]),
            Some(ChannelMode::Triple)
        );
        assert_eq!(mode(&[a, b, c, d]), Some(ChannelMode::Quad));
    }

    #[test]
    fn channel_mode_falls_back_to_count_when_bank_names_are_unusable() {
        let unknown = device_in("None");
        let mode = |devices: &[Vec<u8>]| channel_mode_of(devices).value;
        assert_eq!(
            mode(std::slice::from_ref(&unknown)),
            Some(ChannelMode::Single)
        );
        assert_eq!(
            mode(&[unknown.clone(), unknown.clone()]),
            Some(ChannelMode::Dual)
        );
        // 只按条数分不清四通道和「双通道各插两根」。
        let four = vec![unknown.clone(); 4];
        assert_eq!(channel_mode_of(&four).error, Some(FieldError::Unknown));
    }

    #[test]
    fn old_firmware_without_optional_fields_is_still_read() {
        // 长度 0x1B：到型号（1Ah）为止，没有 1Ch 以后的内容（扩展容量、配置速率、电压）。
        let mut formatted = Vec::new();
        formatted.extend_from_slice(&[0; 8]); // 04h–0Bh
        formatted.extend_from_slice(&le16(0x4000)); // 0Ch 容量
        formatted.push(0x09); // 0Eh 形态
        formatted.push(0); // 0Fh 设备组
        formatted.extend_from_slice(&[1, 2, 0x1A]); // 10h–12h
        formatted.extend_from_slice(&le16(0)); // 13h 类型细节
        formatted.extend_from_slice(&le16(3200)); // 15h 速率
        formatted.extend_from_slice(&[3, 4, 5, 6]); // 17h–1Ah
        assert_eq!(formatted.len(), 0x1B - 4);
        let old = structure(TYPE_MEMORY_DEVICE, &formatted, STRINGS);

        let parsed = layout(&[old]);
        let only = &parsed.modules.value.unwrap()[0];
        assert_eq!(
            only.speed.value,
            Some(3_200_000_000),
            "没有配置速率时用 15h 的速率"
        );
        assert_eq!(only.voltage.error, Some(FieldError::NotSupported));
        // 一根内存条、通道信息可用：单通道。
        assert_eq!(parsed.channel_mode.value, Some(ChannelMode::Single));
        // 没有类型 16：按类型 17 的条数算插槽数。
        assert_eq!(parsed.slot_count.value, Some(1));
    }

    #[test]
    fn a_table_without_memory_devices_is_not_supported() {
        let parsed = layout(&[array(4)]);
        assert_eq!(
            parsed.slot_count.value,
            Some(4),
            "有类型 16 就还能知道插槽数"
        );
        assert_eq!(parsed.slots.error, Some(FieldError::NotSupported));
        assert_eq!(parsed.modules.error, Some(FieldError::NotSupported));
        assert_eq!(parsed.memory_type.error, Some(FieldError::NotSupported));
        assert_eq!(parsed.speed.error, Some(FieldError::NotSupported));
        assert_eq!(parsed.channel_mode.error, Some(FieldError::NotSupported));

        let empty = layout(&[]);
        assert_eq!(empty.slot_count.error, Some(FieldError::NotSupported));
    }

    #[test]
    fn a_failed_table_degrades_every_field() {
        let parsed = MemoryLayout::failed(FieldError::Unavailable);
        for error in [
            parsed.slot_count.error,
            parsed.memory_type.error,
            parsed.speed.error,
            parsed.channel_mode.error,
        ] {
            assert_eq!(error, Some(FieldError::Unavailable));
        }
        assert!(parsed.slots.value.is_none() && parsed.modules.value.is_none());
    }
}
