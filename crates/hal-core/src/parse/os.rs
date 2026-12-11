//! 操作系统原始值的整理。

/// Windows 11 的第一个内部版本号。
const FIRST_WINDOWS_11_BUILD: u32 = 22000;

/// 由注册表里的产品名与内部版本号得到用户熟悉的系统名称。
///
/// 较早的 Windows 11 版本在注册表里仍写作 `Windows 10 ...`，需要按版本号改写。
/// 产品名为空时返回 `None`，调用方应把它当作无法识别。
pub fn product_name(registry_name: &str, build_number: u32) -> Option<String> {
    let name = registry_name.trim();
    if name.is_empty() {
        return None;
    }
    const LEGACY_PREFIX: &str = "Windows 10";
    let renamed = build_number >= FIRST_WINDOWS_11_BUILD && name.starts_with(LEGACY_PREFIX);
    Some(if renamed {
        format!("Windows 11{}", &name[LEGACY_PREFIX.len()..])
    } else {
        name.to_owned()
    })
}

/// 内部版本号的展示形式：主版本加修订号，例如 `26100.4061`。
pub fn build_label(build_number: &str, update_build_revision: u32) -> String {
    format!("{build_number}.{update_build_revision}")
}

/// 把系统记录的架构名换成用户熟悉的写法，例如 `AMD64` → `x64`。
///
/// 不认识的值返回 `None`，调用方应原样展示并标记为未识别。
pub fn arch_label(registry_value: &str) -> Option<&'static str> {
    match registry_value.trim().to_ascii_uppercase().as_str() {
        "AMD64" => Some("x64"),
        "ARM64" => Some("arm64"),
        "X86" => Some("x86"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_10_name_is_kept() {
        assert_eq!(
            product_name("Windows 10 Pro", 19045).as_deref(),
            Some("Windows 10 Pro")
        );
    }

    #[test]
    fn legacy_name_is_renamed_on_windows_11_builds() {
        assert_eq!(
            product_name("Windows 10 Pro", 22_600).as_deref(),
            Some("Windows 11 Pro")
        );
        assert_eq!(
            product_name("Windows 10", 22_000).as_deref(),
            Some("Windows 11")
        );
    }

    #[test]
    fn windows_11_name_is_untouched() {
        assert_eq!(
            product_name("Windows 11 Enterprise", 26_100).as_deref(),
            Some("Windows 11 Enterprise")
        );
    }

    #[test]
    fn other_names_are_untouched() {
        assert_eq!(
            product_name("Windows Server 2022 Standard", 20_348).as_deref(),
            Some("Windows Server 2022 Standard")
        );
    }

    #[test]
    fn blank_name_is_unknown() {
        assert_eq!(product_name("   ", 26_100), None);
    }

    #[test]
    fn surrounding_whitespace_is_removed() {
        assert_eq!(
            product_name("  Windows 11 Home  ", 26_100).as_deref(),
            Some("Windows 11 Home")
        );
    }

    #[test]
    fn build_label_includes_revision() {
        assert_eq!(build_label("26100", 4061), "26100.4061");
    }

    #[test]
    fn architecture_names_are_normalized() {
        assert_eq!(arch_label("AMD64"), Some("x64"));
        assert_eq!(arch_label(" arm64 "), Some("arm64"));
        assert_eq!(arch_label("x86"), Some("x86"));
        assert_eq!(arch_label("SomethingElse"), None);
    }
}
