//! 纯函数解析器：把系统返回的原始值整理成展示值。
//!
//! 这一层不调用任何系统 API，所以可以用样例数据完整测试（NFR-24：采集层与解析层分离）。

pub mod firmware;
pub mod gpu;
pub mod os;
pub mod smbios;
