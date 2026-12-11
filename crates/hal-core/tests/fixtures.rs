//! 导出前端用的契约样例（`fixtures/contract/mock-snapshot.json`）。
//!
//! 前端的类型、界面状态测试和文案覆盖测试都读这份文件，所以它的形状就是 Rust 实际序列化的
//! 形状，不存在「两边各写一份」的问题。内容是确定性的，每次运行结果相同；CI 用
//! `git diff --exit-code` 发现它过期。

use std::collections::BTreeMap;
use std::path::Path;

use hal_core::mock::{MockProvider, Sample, sample};
use hal_core::provider::{HardwareProvider, ModuleId, ModuleSnapshot};
use serde::Serialize;

/// 每当模块或 DTO 的字段增删、改名时递增。
const SCHEMA_VERSION: u32 = 3;
/// 固定的采集时间，保证文件内容不随运行时间变化。
const SCANNED_AT: u64 = 1_733_000_000_000;

const OUTPUT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/contract/mock-snapshot.json"
);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Fixture<'a> {
    schema_version: u32,
    provider: &'a str,
    /// 一切正常的样例。
    modules: BTreeMap<&'a str, ModuleSnapshot>,
    /// 各字段分别处于不同降级状态的样例，用来检查界面的每种状态。
    states: BTreeMap<&'a str, ModuleSnapshot>,
}

#[test]
fn export_frontend_fixture() {
    let provider = MockProvider::healthy();
    let collect = |kind: Sample| -> BTreeMap<&'static str, ModuleSnapshot> {
        ModuleId::ALL
            .iter()
            .map(|module| {
                (
                    module.as_str(),
                    ModuleSnapshot {
                        scanned_at: SCANNED_AT,
                        data: sample(*module, kind),
                    },
                )
            })
            .collect()
    };

    let fixture = Fixture {
        schema_version: SCHEMA_VERSION,
        provider: provider.name(),
        modules: collect(Sample::Healthy),
        states: collect(Sample::Degraded),
    };
    let json = serde_json::to_string_pretty(&fixture).unwrap() + "\n";

    let path = Path::new(OUTPUT);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    if std::fs::read_to_string(path).ok().as_deref() != Some(json.as_str()) {
        std::fs::write(path, json).unwrap();
    }
}
