//! 契约测试（NFR-24）：任何 provider 的输出都必须通过同一套检查。
//!
//! 这里用 mock provider 的合规样例验证「检查本身是有效的」——每个字段都被检查到，每种违规
//! 都能被发现。真实平台的 provider 在各自的 crate 里跑同一个 [`check_snapshot`]。

use hal_core::contract::{ContractFields, check, check_snapshot, counts, snapshot_counts};
use hal_core::field::{Confidence, Envelope, FieldError, FieldSpec, Privilege, Source, Unit};
use hal_core::mock::{MockProvider, Sample, sample};
use hal_core::model::CpuInfo;
use hal_core::provider::{HardwareProvider, ModuleData, ModuleId, ModuleSnapshot};
use serde_json::{Value, json};

const ALL_SOURCES: &[Source] = &[
    Source::Cpuid,
    Source::WindowsApi,
    Source::Wmi,
    Source::Registry,
    Source::SetupApi,
    Source::SmBios,
    Source::Pdh,
    Source::Dxgi,
    Source::Wlan,
    Source::BatteryIoctl,
    Source::StorageIoctl,
    Source::VendorLib,
    Source::Ring0,
    Source::StaticDb,
    Source::ExternalApi,
    Source::EventLog,
    Source::PowerApi,
];

const ALL_UNITS: &[Unit] = &[
    Unit::None,
    Unit::Byte,
    Unit::Hertz,
    Unit::Celsius,
    Unit::Volt,
    Unit::Watt,
    Unit::Percent,
    Unit::Second,
    Unit::MilliwattHour,
    Unit::Millivolt,
    Unit::TransferPerSecond,
];

const ALL_CONFIDENCES: [Confidence; 4] = [
    Confidence::Exact,
    Confidence::Derived,
    Confidence::Estimated,
    Confidence::Unknown,
];

fn snapshot(module: ModuleId, kind: Sample) -> ModuleSnapshot {
    ModuleSnapshot {
        scanned_at: 1_733_000_000_000,
        data: sample(module, kind),
    }
}

/// 复制一份 DTO，改写第 `index` 个字段的信封，返回契约检查给出的违规原因。
fn reasons_after_mutation<T>(
    dto: &T,
    index: usize,
    mutate: impl FnOnce(&mut Envelope),
) -> Vec<String>
where
    T: ContractFields + Clone,
{
    let mut copy = dto.clone();
    {
        let mut fields = copy.fields_mut();
        let mut envelope = fields[index].envelope();
        mutate(&mut envelope);
        fields[index].overwrite_with(&envelope);
    }
    check(&copy)
        .into_iter()
        .map(|violation| violation.reason)
        .collect()
}

fn other_unit(spec: &FieldSpec) -> Unit {
    *ALL_UNITS.iter().find(|unit| **unit != spec.unit).unwrap()
}

fn other_source(spec: &FieldSpec) -> Source {
    *ALL_SOURCES
        .iter()
        .find(|source| !spec.sources.contains(source))
        .unwrap()
}

fn other_confidence(spec: &FieldSpec) -> Confidence {
    ALL_CONFIDENCES
        .into_iter()
        .find(|confidence| !spec.confidences.contains(confidence))
        .unwrap()
}

fn other_privilege(privilege: Privilege) -> Privilege {
    match privilege {
        Privilege::User => Privilege::Admin,
        Privilege::Admin | Privilege::AdminPlusRing0 => Privilege::User,
    }
}

#[test]
fn mock_snapshots_conform_to_contract() {
    for kind in [Sample::Healthy, Sample::Degraded] {
        for module in ModuleId::ALL {
            let violations = check_snapshot(&snapshot(*module, kind));
            assert!(violations.is_empty(), "{kind:?} {module}: {violations:?}");
        }
    }
}

/// 一种违规改写：期望在违规原因里出现的关键词，以及改写动作。
type Mutation<'a> = (&'static str, Box<dyn Fn(&mut Envelope) + 'a>);

/// 逐个字段做六种违规改写，每一种都必须被检查出来。这同时证明每个字段都在检查范围内。
fn assert_every_field_is_checked<T>(baseline: &T)
where
    T: ContractFields + Clone,
{
    assert!(check(baseline).is_empty());

    for (index, spec) in T::SPECS.iter().enumerate() {
        let cases: Vec<Mutation<'_>> = vec![
            (
                "单位",
                Box::new(|envelope| envelope.unit = other_unit(spec)),
            ),
            (
                "来源",
                Box::new(|envelope| envelope.source = other_source(spec)),
            ),
            (
                "置信度",
                Box::new(|envelope| envelope.confidence = other_confidence(spec)),
            ),
            (
                "sensitive",
                Box::new(|envelope| envelope.sensitive = !envelope.sensitive),
            ),
            (
                "权限",
                Box::new(|envelope| envelope.privilege = other_privilege(envelope.privilege)),
            ),
            // 让「值」与「失败原因」同时存在或同时缺失。
            (
                "恰有其一",
                Box::new(|envelope| {
                    if envelope.has_value {
                        envelope.error = Some(FieldError::Unavailable);
                    } else {
                        envelope.error = None;
                    }
                }),
            ),
        ];

        for (expected, mutate) in cases {
            let reasons = reasons_after_mutation(baseline, index, mutate);
            assert!(
                reasons.iter().any(|reason| reason.contains(expected)),
                "{}: 改写「{expected}」后应被检查出来，实际 {reasons:?}",
                spec.id
            );
        }
    }
}

#[test]
fn every_field_is_reached_by_the_check() {
    let ModuleData::Os(os) = snapshot(ModuleId::Os, Sample::Healthy).data else {
        unreachable!()
    };
    let ModuleData::Cpu(cpu) = snapshot(ModuleId::Cpu, Sample::Healthy).data else {
        unreachable!()
    };
    let ModuleData::Memory(memory) = snapshot(ModuleId::Memory, Sample::Healthy).data else {
        unreachable!()
    };
    let ModuleData::Gpu(adapters) = snapshot(ModuleId::Gpu, Sample::Healthy).data else {
        unreachable!()
    };
    let ModuleData::Motherboard(board) = snapshot(ModuleId::Motherboard, Sample::Healthy).data
    else {
        unreachable!()
    };
    assert_eq!(adapters.len(), 1, "正常样例里应有一块显卡");
    assert_every_field_is_checked(&os);
    assert_every_field_is_checked(&cpu);
    assert_every_field_is_checked(&memory);
    assert_every_field_is_checked(&board);
    // 列表型模块里的每一项同样受检查。
    assert_every_field_is_checked(&adapters[0]);
}

#[test]
fn every_field_of_nested_list_items_is_reached_by_the_check() {
    let ModuleData::Memory(memory) = snapshot(ModuleId::Memory, Sample::Healthy).data else {
        unreachable!()
    };
    let slots = memory.slots.value.unwrap();
    let modules = memory.modules.value.unwrap();
    assert_eq!(slots.len(), 4, "正常样例里应有四个插槽");
    assert_eq!(modules.len(), 2, "正常样例里应有两根内存条");
    assert_every_field_is_checked(&slots[0]);
    assert_every_field_is_checked(&modules[0]);

    // 整份快照的检查也要走到嵌套的每一项：改坏一个插槽的字段，`check_snapshot` 必须发现。
    let mut broken = snapshot(ModuleId::Memory, Sample::Healthy);
    let ModuleData::Memory(memory) = &mut broken.data else {
        unreachable!()
    };
    let slot = &mut memory.slots.value.as_mut().unwrap()[2];
    {
        let mut fields = slot.fields_mut();
        let mut envelope = fields[2].envelope();
        envelope.unit = Unit::Byte;
        fields[2].overwrite_with(&envelope);
    }
    let violations = check_snapshot(&broken);
    assert!(
        violations
            .iter()
            .any(|violation| violation.field == "memory_slot.state"),
        "插槽里的违规没有被检查出来：{violations:?}"
    );
}

#[test]
fn nested_lists_are_counted_in_coverage() {
    let ModuleData::Memory(memory) = snapshot(ModuleId::Memory, Sample::Healthy).data else {
        unreachable!()
    };
    // 内存模块自己 9 个字段；插槽 × 3、内存条 × 9 另算。
    assert_eq!(counts(&memory).total, 9);
    let total = snapshot_counts(&snapshot(ModuleId::Memory, Sample::Healthy));
    assert_eq!(total.total, 9 + 4 * 3 + 2 * 9);
    assert_eq!(total.with_value, total.total - 1, "只有时序是按设计降级的");
}

#[test]
fn class_specific_error_states_are_rejected_on_other_privilege_levels() {
    // ①②类专用的失败原因不能用在其他权限等级的字段上。
    let ModuleData::Cpu(cpu) = snapshot(ModuleId::Cpu, Sample::Healthy).data else {
        unreachable!()
    };
    let cases = [
        (FieldError::PermissionDenied, Privilege::Admin),
        (FieldError::NotImplemented, Privilege::AdminPlusRing0),
    ];

    for (error, allowed_privilege) in cases {
        for (index, spec) in CpuInfo::SPECS.iter().enumerate() {
            if spec.privilege == allowed_privilege {
                continue;
            }
            let reasons =
                reasons_after_mutation(&cpu, index, |envelope| envelope.error = Some(error));
            assert!(
                reasons.iter().any(|reason| reason.contains("只用于")),
                "{}: {error:?} 应被拒绝，实际 {reasons:?}",
                spec.id
            );
        }
    }
}

#[test]
fn counts_match_the_sample() {
    let ModuleData::Cpu(cpu) = snapshot(ModuleId::Cpu, Sample::Healthy).data else {
        unreachable!()
    };
    let counts = counts(&cpu);
    assert_eq!(counts.total, 4);
    assert_eq!(counts.with_value, 3);
    assert_eq!(counts.not_implemented, 1);
    assert!((counts.coverage() - 0.75).abs() < 1e-9);
}

#[test]
fn serialized_shape_matches_the_frontend_types() {
    let value: Value = json!(snapshot(ModuleId::Cpu, Sample::Healthy));
    assert_eq!(value["module"], "cpu");
    assert!(value["scannedAt"].is_u64());

    let model = &value["data"]["model"];
    // serde_json 的对象按字母序输出；这里核对的是键的集合。
    let mut keys: Vec<&str> = model
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "confidence",
            "error",
            "privilege",
            "sensitive",
            "source",
            "unit",
            "value"
        ]
    );
    assert_eq!(model["value"], "AMD Ryzen 7 9800X3D 8-Core Processor");
    assert_eq!(model["unit"], "none");
    assert_eq!(model["source"], "cpuid");
    assert_eq!(model["confidence"], "exact");
    assert_eq!(model["error"], Value::Null);
    assert_eq!(model["privilege"], "user");
    assert_eq!(model["sensitive"], false);

    let power = &value["data"]["packagePower"];
    assert_eq!(power["value"], Value::Null);
    assert_eq!(power["error"], "notImplemented");
    assert_eq!(power["privilege"], "adminPlusRing0");
    assert_eq!(power["unit"], "watt");

    let os: Value = json!(snapshot(ModuleId::Os, Sample::Healthy));
    assert_eq!(os["data"]["userName"]["sensitive"], true);

    // 列表型模块：data 是数组，每一项都是一个受同一套契约约束的 DTO。
    let gpu: Value = json!(snapshot(ModuleId::Gpu, Sample::Healthy));
    assert_eq!(gpu["module"], "gpu");
    assert!(gpu["data"].is_array());
    assert_eq!(gpu["data"][0]["model"]["value"], "NVIDIA GeForce RTX 4070");
    assert_eq!(gpu["data"][0]["deviceId"]["value"], "10DE:2786");
    assert_eq!(gpu["data"][0]["dedicatedMemory"]["unit"], "byte");
    assert_eq!(
        gpu["data"][0]["vendor"],
        json!({
            "value": "NVIDIA",
            "unit": "none",
            "source": "staticDb",
            "confidence": "derived",
            "error": null,
            "privilege": "user",
            "sensitive": false,
        })
    );

    // 固件类型是枚举：线上传输的是 `uefi` / `legacy` 这样的取值名。
    let board: Value = json!(snapshot(ModuleId::Motherboard, Sample::Healthy));
    assert_eq!(board["module"], "motherboard");
    assert_eq!(board["data"]["firmwareType"]["value"], "uefi");
    let legacy: Value = json!(snapshot(ModuleId::Motherboard, Sample::Degraded));
    assert_eq!(legacy["data"]["firmwareType"]["value"], "legacy");
    // 主板序列号是敏感字段；安全启动是布尔值。
    assert_eq!(board["data"]["serialNumber"]["sensitive"], true);
    assert_eq!(
        board["data"]["secureBoot"],
        json!({
            "value": true,
            "unit": "none",
            "source": "registry",
            "confidence": "exact",
            "error": null,
            "privilege": "user",
            "sensitive": false,
        })
    );

    // 值是「子 DTO 列表」的字段：value 是数组，数组每一项是一个受同一套契约检查的 DTO。
    let memory: Value = json!(snapshot(ModuleId::Memory, Sample::Healthy));
    assert_eq!(
        memory["data"]["memoryType"],
        json!({
            "value": "ddr5",
            "unit": "none",
            "source": "smBios",
            "confidence": "exact",
            "error": null,
            "privilege": "user",
            "sensitive": false,
        })
    );
    assert_eq!(memory["data"]["speed"]["value"], 5_600_000_000u64);
    assert_eq!(memory["data"]["speed"]["unit"], "transferPerSecond");
    assert_eq!(memory["data"]["channelMode"]["value"], "dual");
    assert_eq!(memory["data"]["channelMode"]["confidence"], "estimated");
    assert_eq!(
        memory["data"]["slots"]["value"].as_array().unwrap().len(),
        4
    );
    assert_eq!(
        memory["data"]["slots"]["value"][3]["state"]["value"],
        "populated"
    );
    let first = &memory["data"]["modules"]["value"][0];
    assert_eq!(first["capacity"]["value"], 17_179_869_184u64);
    assert_eq!(
        first["voltage"],
        json!({
            "value": 1100,
            "unit": "millivolt",
            "source": "smBios",
            "confidence": "exact",
            "error": null,
            "privilege": "user",
            "sensitive": false,
        })
    );
    assert_eq!(first["serialNumber"]["sensitive"], true);
}

#[test]
fn snapshots_round_trip_through_json() {
    for module in ModuleId::ALL {
        let original = snapshot(*module, Sample::Degraded);
        let json = serde_json::to_string(&original).unwrap();
        let restored: ModuleSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, original);
        assert_eq!(restored.id(), *module);
    }
}

#[test]
fn module_ids_parse_from_their_wire_names() {
    for module in ModuleId::ALL {
        assert_eq!(ModuleId::parse(module.as_str()), Some(*module));
    }
    assert_eq!(ModuleId::parse("not-a-module"), None);
}

#[test]
fn healthy_sample_has_no_unexpected_degraded_fields() {
    let provider = MockProvider::healthy();
    for module in ModuleId::ALL {
        let snapshot = provider.scan(*module).unwrap();
        let counts = snapshot_counts(&snapshot);
        assert_eq!(
            counts.unexpected_degraded(),
            0,
            "{module}: 一切正常的样例里不应有意外的降级字段（{counts:?}）"
        );
    }
    assert_eq!(provider.name(), "mock");
}
