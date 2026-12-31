//! 各硬件模块的数据传输对象（DTO）。
//!
//! 每个结构体都用 [`crate::hardware_struct!`] 定义：字段与它的契约写在同一行。
//! M1 建了 CPU、内存、OS 三个模块的骨架，M2、M3 按需求文档 §3 逐模块补全。

pub mod cpu;
pub mod gpu;
pub mod memory;
pub mod motherboard;
pub mod os;

pub use cpu::CpuInfo;
pub use gpu::GpuAdapter;
pub use memory::{ChannelMode, MemoryInfo, MemoryModule, MemorySlot, MemorySlotState, MemoryType};
pub use motherboard::{FirmwareType, MotherboardInfo};
pub use os::OsInfo;
