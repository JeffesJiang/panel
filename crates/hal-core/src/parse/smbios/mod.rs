//! SMBIOS（主板固件表）的解析与整理。
//!
//! 这一层不调用任何系统 API：输入是 `GetSystemFirmwareTable` 返回的原始字节，或者它的录制样本，
//! 所以可以用真机上录下来的表完整测试（NFR-24：采集层与解析层分离）。
//!
//! 布局（在本机实测核对过，也见 SMBIOS 规范 DSP0134）：
//!
//! ```text
//! 表头 8 字节：调用方式、主版本、次版本、修订、表数据长度（u32）
//! 之后逐个结构：类型（1）、长度（1，含这 4 字节头）、句柄（2）、格式区（长度 − 4）、字符串表
//! 字符串表：若干以 0 结尾的字符串，最后一条字符串结尾的 0 再跟一个 0 表示表结束
//! 收尾：类型 0x7F、长度 4 的结束标记，后面跟两个 0
//! ```
//!
//! 下文提到的偏移都按规范的写法，从结构开头算起。**固件表里的偏移一律以规范原文和真机样本为准，
//! 不凭记忆**：M2 期间凭记忆写过的一版 BIOS 结构布局就是错的，被真机样本纠正了。
//!
//! - [`board`]：BIOS（类型 0）与主板（类型 2），装配成主板模块的字段
//! - [`memory`]：内存设备（类型 17）与物理内存阵列（类型 16），装配成内存模块的字段
//! - [`scrub`]：把原始表脱敏成可以入库的测试样本
//! - `table`：把原始字节拆成一个个结构（模块内部使用）

mod board;
mod memory;
mod scrub;
mod table;

pub use board::{Baseboard, Bios, BoardTable, baseboard, bios};
pub use memory::{MemoryLayout, memory_layout};
pub use scrub::scrub;
pub use table::{Field, FieldText, ParseError, Tables};
