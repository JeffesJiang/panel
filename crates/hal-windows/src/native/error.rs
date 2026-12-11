//! 采集失败的分类。

use std::fmt;

use windows::core::Error;

use hal_core::field::FieldError;

/// 一次采集没有拿到结果。
///
/// 这不会让整个模块失败，而是变成对应字段的降级状态（NFR-16）。
#[derive(Debug)]
pub(crate) enum CollectError {
    /// 系统调用返回了错误。
    Windows(Error),
    /// 当前系统或硬件不提供这项信息。
    Unsupported,
    /// 拿到了数据，但内容不成形，例如固件表损坏。
    Malformed,
}

impl CollectError {
    /// 对应的字段降级状态。
    pub(crate) fn field_error(&self) -> FieldError {
        match self {
            CollectError::Windows(_) => FieldError::Unavailable,
            CollectError::Unsupported => FieldError::NotSupported,
            // 重试也读不出别的内容，所以按「无法识别」而不是「不可用」处理。
            CollectError::Malformed => FieldError::Unknown,
        }
    }
}

impl From<Error> for CollectError {
    fn from(error: Error) -> Self {
        CollectError::Windows(error)
    }
}

impl fmt::Display for CollectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CollectError::Windows(error) => write!(f, "系统调用失败：{error}"),
            CollectError::Unsupported => f.write_str("当前系统或硬件不提供这项信息"),
            CollectError::Malformed => f.write_str("读到的数据不成形"),
        }
    }
}

pub(crate) type CollectResult<T> = Result<T, CollectError>;
