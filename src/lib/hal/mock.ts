import type { ModuleId, ModuleSnapshot } from "./types";

/**
 * 演示数据来自 Rust 侧 mock provider 的**实际输出**，所以形状不会和真实数据走样。
 * 样例文件由 `cargo test -p hal-core` 生成。
 */
interface ContractFixture {
  /** 一切正常的样例。 */
  modules: Record<ModuleId, ModuleSnapshot>;
  /** 各字段分别处于不同降级状态的样例。 */
  states: Record<ModuleId, ModuleSnapshot>;
}

let fixturePromise: Promise<ContractFixture> | null = null;

function loadFixture(): Promise<ContractFixture> {
  fixturePromise ??= import("../../../fixtures/contract/mock-snapshot.json").then(
    (module) => module.default as unknown as ContractFixture,
  );
  return fixturePromise;
}

/**
 * 取一个模块的演示数据。
 *
 * 在地址后面加上 `?mock=degraded` 可以看到各字段处于不同降级状态时的样子，用来检查界面。
 */
export async function mockSnapshot<M extends ModuleId>(module: M): Promise<ModuleSnapshot<M>> {
  const fixture = await loadFixture();
  const degraded = new URLSearchParams(window.location.search).get("mock") === "degraded";
  const snapshots = degraded ? fixture.states : fixture.modules;
  // 交给调用方一份副本，免得缓存里的样例被改动。
  return structuredClone(snapshots[module]) as ModuleSnapshot<M>;
}
