//! SpecPanel 硬件抽象层（HAL）的核心契约。
//!
//! 本 crate 不调用任何系统 API，只包含：
//! - [`field`]：`FieldValue` 信封与来源、置信度、失败原因等枚举（需求文档 §8.2）
//! - [`model`]：各硬件模块的数据传输对象（DTO），由 [`hardware_struct!`] 定义
//! - [`provider`]：`HardwareProvider` trait 与模块快照
//! - [`mock`]：mock 提供者，用于界面开发、测试与契约样例
//! - [`parse`]：纯函数解析器，把系统返回的原始值整理成展示值
//! - [`contract`]：字段契约检查与覆盖率统计（NFR-24）
//!
//! 平台相关的采集代码在 `hal-windows` 等 crate 中实现。
#![forbid(unsafe_code)]

pub mod contract;
pub mod field;
pub mod mock;
pub mod model;
pub mod parse;
pub mod provider;
