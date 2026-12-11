# 测试样本

CI 用这些录制的原始数据跑断言，不依赖真机（需求文档 NFR-24）。样本一律**脱敏之后**才入库。

## `smbios/amd-desktop-uefi.bin`

- 来源：2026-12-11 在开发机上录制。AMD 台式机，AMI UEFI 固件，SMBIOS 3.6，Windows 11 内部版本 26300。
- 内容：`GetSystemFirmwareTable('RSMB')` 返回的原始表，含开头的 8 字节表头，共 74 个结构加结束标记。
- 脱敏由 `hal_core::parse::smbios::scrub` 完成：
  - 整机、主板的序列号与资产标签换成 `SCRUBBED-<字符串编号>`，整机 UUID 换成固定的假值；
  - BIOS、整机、主板三个结构以外的内容全部清空，只保留类型、长度与顺序。
- 对应的断言在 `crates/hal-core/tests/smbios.rs`，其中一条专门检查这个文件仍然是脱敏后的形态。

在目标机器上重新录制（只写脱敏后的表）：

```
cargo run -p hal-windows --example smbios_dump -- fixtures/smbios/<文件名>.bin
```

`--raw <文件>` 会额外写出原始表，里面有真实的序列号与 UUID，只能放在临时目录，用完即删。
