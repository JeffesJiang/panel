# SpecPanel

现代化的 Windows 硬件信息检测工具，界面参考「概览 + 左侧导航 + 卡片」的形式，
数据来自自己写的硬件访问层（HAL）。技术栈：Tauri 2 + React 19 + TypeScript + Vite + Tailwind CSS 4。

需求、设计与验收标准见 [docs/REQUIREMENTS.md](docs/REQUIREMENTS.md)。

## 当前进度

**M1 工程骨架**已完成，正在做第二个里程碑 **M2 核心检测**：

| 已完成 | 说明 |
|---|---|
| 硬件访问层（HAL） | `FieldValue` 数据契约、模块 DTO、契约测试框架、mock provider |
| Windows 采集 | OS / CPU / 内存（含插槽与每根内存条）/ 显卡 / 主板与 BIOS，标准用户权限、无驱动 |
| 录制样本 | 真机 SMBIOS 表脱敏后入库，解析器不依赖真机就能完整测试 |
| 应用壳 | 自绘标题栏、可折叠导航、单实例、最小权限、CSP |
| 界面 | 深浅主题、中英文、摘要页、模块详情页（含插槽表、内存条分组这样的嵌套列表）、设置页 |
| 工程 | CI 工作流、依赖审计、包体分项报告、正式包冒烟测试与关闭检查 |

其余模块（显示器、存储、网络等）在导航里是占位，计划见需求文档 §6。

## 开发环境

- Windows 10 1809+ 或 Windows 11
- [Rust](https://www.rust-lang.org/tools/install)（stable）与 Visual Studio C++ 生成工具
- [Node.js](https://nodejs.org/) ≥ 22.12
- WebView2 运行时（Windows 11 自带；Windows 10 上一般也已由 Edge 更新装好）

## 常用命令

```bash
npm install            # 安装前端依赖

npm run tauri dev      # 开发模式：起界面（热更新）并打开应用窗口
npm run dev            # 只在浏览器里起界面（http://localhost:1420），用演示数据

npm run check          # 类型检查 + lint + 单元测试
npm run build          # 生产构建前端到 dist/
npm run tauri build    # 构建正式版：target/release/specpanel.exe 和 NSIS 安装包
npm run size           # 包体分项报告（需要先构建）

cargo test --workspace           # Rust 侧全部测试
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

只在浏览器里开发界面时，地址后面加 `?mock=degraded` 可以看到每个字段处于不同降级状态时的样子。

## 验证正式包

构建出 `specpanel.exe` 之后，可以带着调试端口启动它，再用冒烟脚本检查那些只有在真实应用里才能确认的东西
（读的是不是本机数据、命令权限、CSP、窗口状态、标题栏按钮和双击、应用内路由）：

```bash
npm run tauri build
WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222" ./target/release/specpanel.exe &
npm run smoke
```

冒烟脚本可以对着已经在运行的应用反复执行，报告里不会出现设备名、用户名、序列号等敏感字段的值。
带着调试端口运行的实例最好用一个临时的 WebView2 配置目录（环境变量 `WEBVIEW2_USER_DATA_FOLDER`），
这样通过调试端口做的操作不会碰到平时那套应用设置：

```bash
WEBVIEW2_USER_DATA_FOLDER="$TEMP/specpanel-webview" WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222" ./target/release/specpanel.exe &
```

关闭窗口后进程是否真的退出，由另一个脚本单独验证（它会自己启动并关闭正式包十次，期间不要同时开着 SpecPanel）：`npm run smoke:close`。

拖动和贴靠可以用另一个脚本以**真实的系统输入**验证，但它会接管鼠标约十秒，请在不操作电脑时运行
（先启动正式包，窗口不要最小化）：`npm run smoke:input`。这个脚本在每次按下鼠标前都会确认光标下方确实是
SpecPanel 窗口，否则直接放弃；它的保护逻辑已经实际触发过，拖动阶段本身还没有完整跑通。
Alt+Tab 和跨显示器拖动目前只能人工确认。

## 目录结构

```
crates/
  hal-core/        数据契约（FieldValue、DTO、契约检查）、纯函数解析器与 mock provider，不含 unsafe
  hal-windows/     Windows 上的真实采集，unsafe 集中在这里、逐处写明理由
src-tauri/         Tauri 应用壳：命令、单实例、窗口与权限配置
src/               React 界面
  lib/hal/         与 Rust DTO 对应的 TypeScript 类型、数据桥接、演示数据
  components/      标题栏、侧栏、字段展示等
  pages/           摘要 / 模块详情 / 设置 / 占位页
  i18n/            中英文文案（英文的类型就是中文的类型，少一个键会编译失败）
fixtures/
  contract/        Rust 侧 mock provider 的实际输出，前端测试拿它核对类型
  smbios/          真机上录制的 SMBIOS 表（已脱敏），解析器的集成测试读它
scripts/           包体报告、冒烟测试
docs/              需求文档
```

## 数据是怎么流的

```
Windows API ──► hal-windows ──► HardwareProvider ──► Tauri 命令 get_module ──► React 查询缓存 ──► FieldView
mock ─────────► hal-core 的 MockProvider ─┘（测试和浏览器开发时用）
```

每个字段都是一个 `FieldValue`：值、单位、来源、可信度、所需权限，以及读不到时的**原因**。
界面按原因决定表现——「不可用」给重试，「需要管理员权限」给锁图标，
「当前版本暂不支持」只做说明。规则见需求文档 §8.2.1。

Rust 和 TypeScript 之间的形状靠契约样例保证一致：`cargo test -p hal-core` 会把 mock 的实际输出
写到 `fixtures/contract/mock-snapshot.json`，前端的契约测试逐字段核对它。
改了 Rust 侧的枚举或字段名之后，记得运行一次并把重新生成的样例一起提交，CI 会检查它有没有过期。
哪些字段的值是枚举、哪些字段的值是「每一项又是一组字段」的列表（插槽、内存条），登记在 `src/lib/hal/types.ts`
的两张对照表里（`ENUM_FIELDS`、`LIST_FIELDS`）；新增这类字段时对照表和文案要一起改，契约测试会核对。

固件表这类「系统给一串字节」的数据，解析是 `hal-core` 里的纯函数，用真机上录下来的原始表测试。
录制的表带着真实的序列号和 UUID，所以入库前必须脱敏（规则见 `fixtures/smbios/README.md`）；
脱敏和解析写在同一处，并有一条测试专门检查入库的样本仍然是脱敏后的形态。

## 排障

**cargo 拉不到依赖。** 如果全局 `~/.cargo/config.toml` 里配置的镜像已经失效，
可以在这个项目里放一份仅对本项目生效的 `.cargo/config.toml` 覆盖它（该目录已被 `.gitignore` 忽略）：

```toml
[source.crates-io]
replace-with = "rsproxy-sparse"

[source.rsproxy-sparse]
registry = "sparse+https://rsproxy.cn/index/"
```

**第一次 `npm run tauri build` 很慢。** Tauri 会下载 NSIS 打包工具，之后会缓存。

**`npm run tauri build` 卡在下载打包工具上。** NSIS 打包工具只从 GitHub 下载。访问不了 GitHub 的网络下，
可以先只构建可执行文件（`npx tauri build --no-bundle`，冒烟测试和关闭检查都只需要它），安装包交给 CI 产出。

**应用窗口空白。** 用 `npm run tauri dev` 启动时终端里会有前端和 Rust 两侧的报错；
如果是 WebView2 运行时的问题，[微软官方页面](https://developer.microsoft.com/microsoft-edge/webview2/)可以单独安装。
