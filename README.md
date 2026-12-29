<p align="center">
  <img src="assets/pxstudio-logo.png" alt="PXStudio" height="84" valign="middle">
  &nbsp;&nbsp;<b>×</b>&nbsp;&nbsp;
  <img src="assets/nsh-logo.svg" alt="NSH" height="96" valign="middle">
</p>

<h1 align="center">PXStudio</h1>

<p align="center">
  PXTOOL 的 UI 层用 <a href="https://nsh.dev">NSH</a>(Native Shell)重写:TSX 界面 + Rust 状态与渲染 + C/C++ 采集内核。<br>
  逻辑分析仪 / 示波器的采集、波形查看、测量与协议解码,支持 macOS、Windows、Linux。
</p>

<p align="center">
  <img alt="NSH" src="https://img.shields.io/badge/NSH-0.11-2fbe0f">
  <img alt="UI" src="https://img.shields.io/badge/UI-TSX%20%2B%20nsh--shadcn-blue">
  <img alt="Core" src="https://img.shields.io/badge/core-Rust%20%2B%20C%2FC%2B%2B-orange">
  <img alt="License" src="https://img.shields.io/badge/license-GPL-lightgrey">
</p>

![PXStudio 主界面:Demo Device 的 16 通道波形与 I²C 解码](docs/images/screenshot-main.png)

<p align="center"><sub>Demo Device 采集 131,072 个样本(25 MHz),I²C / UART / SPI 解码叠加在波形下方。</sub></p>

## 目录

- [为什么重写](#为什么重写)
- [特性](#特性)
- [性能对比](#性能对比)
- [架构](#架构)
- [快速开始](#快速开始)
- [命令速查](#命令速查)
- [打包](#打包)
- [项目结构](#项目结构)
- [文档](#文档)
- [开发约定](#开发约定)

## 为什么重写

PXTOOL(基于 DSView)的界面由 Qt Widgets + QSS 构成。PXStudio 保留它的功能与采集内核,只重写 UI 层:

| | PXTOOL (Qt) | PXStudio (NSH) |
| --- | --- | --- |
| 界面语言 | C++ / Qt Widgets / QSS | TSX + [nsh-shadcn](https://github.com/caoxing9/nsh-shadcn) |
| 主题 | 多套 QSS 主题 | NSH 默认亮/暗,跟随系统,波形颜色用主题 token |
| 图标 | 55 个图标亮/暗各画一份 | Lucide 矢量图标,跟随文字颜色 |
| 工具栏 | 三条固定栏,窄窗口会裁切 | 一条 `Toolbar`,按优先级折叠到 "More" |
| 协议列表 | QTableView | 虚拟化 `DataTable`,按需从 Rust 分页,百万行也流畅 |
| 布局 | 固定 dock | 可拖拽、拆分的 `DockArea`,布局保存为 JSON |
| 错误提示 | `QMessageBox` 弹窗 | Toast,不阻塞采集 |
| 解码器 | Python + C | 仅 C 解码器插件(无 Python 运行时) |
| 热更新 | 无 | TSX 修改即时热更新 |

每一处重新设计及其原因记录在 [DESIGN.md](DESIGN.md)。

## 特性

- **采集**:Demo Device 与 USB 设备(libsigrok),工作模式、采样率、缓冲深度、单次/重复/滚动。
- **波形**:基于 wgpu 的 `gpuView` 渲染,平移、缩放、时间光标、通道头(颜色、改名、边沿触发)。
- **触发**:Simple / Advanced / Serial 三种,逻辑与 DSO 触发。
- **测量**:光标间的频率、周期、占空比等数值化测量卡片。
- **协议解码**:内置 216 个 C 解码器,协议列表、搜索、按通道映射。
- **文件**:打开/保存 `.dsl`,导出,以及 libsigrok 的 13 种输入格式导入。
- **日志面板**:按级别过滤、搜索、导出。
- **MCP 服务器**:让 AI 助手读取日志与波形分析结果。
- **国际化**:English / 简体中文。
- **明暗主题**:跟随系统或固定。

功能覆盖进度见 [docs/parity-matrix.md](docs/parity-matrix.md)。

## 性能对比

在同一台机器上对比 PXStudio(NSH)与 PXTOOL(Qt)的发布包,按平台分别测量。数字来自一台机器上的少量运行,仅作量级参考;用各平台的脚本在你的机器上复现。

### macOS

> 测试环境:Apple M4,macOS 27.2.1,PXStudio 为 `nsh package` 的 release 包,PXTOOL 为 `/Applications/PXTOOL.app`。
> 启动时间为从进程启动到出现第一个窗口,5 次取中位数;内存为启动 6 秒后空闲(未采集)的 RSS,取 2~3 次。
> 数字来自一台机器上的少量运行,仅作量级参考。用 `scripts/bench-macos.sh` 在你的机器上复现。

| 指标 | PXTOOL (Qt) | PXStudio (NSH) | 变化 |
| --- | --- | --- | --- |
| App 体积 (`.app`) | 187 MB | **58 MB** | −69% |
| 其中依赖库 (Frameworks) | 140 MB | 16 MB | −89% |
| 其中主程序 | 5.9 MB | 30 MB | 包含 UI 运行时与 Rust 代码 |
| 首窗口时间(中位数) | 1.49 s | **0.26 s** | 约 5.7× 更快 |
| 首窗口时间(范围) | 1.43 – 1.65 s | 0.22 – 0.46 s | |
| 空闲内存 (RSS) | ≈ 272 MB | **≈ 172 MB** | −37% |

```text
App 体积 (MB)      PXTOOL   ████████████████████████████████████████ 187
                   PXStudio ████████████▌                             58

首窗口 (s)         PXTOOL   ████████████████████████████████████████ 1.49
                   PXStudio ███████▎                                 0.26

空闲内存 (MB)      PXTOOL   ████████████████████████████████████████ 272
                   PXStudio █████████████████████████▎               172
```

```sh
scripts/bench-macos.sh                          # 默认比较 .nsh/out/PXStudio.app 与 /Applications/PXTOOL.app
scripts/bench-macos.sh path/to/A.app path/to/B.app
```

### Windows

> 测试环境:Intel Core i5-1340P,32 GB 内存,NVMe SSD,Windows 11(build 26300)。PXStudio 为 `scripts\package-windows.ps1` 生成的 `.nsh\out\PXStudio`,PXTOOL 为它的发布包 `PXTOOL-1.0.0-win64.zip` 解压后的文件夹。
> 两者都只用 Windows 自己的目录作为 `PATH` 启动。首窗口时间为从进程启动到出现顶层窗口,先丢弃 1 次预热运行(新可执行文件第一次启动时 Defender 会扫描),再取 5 次的中位数;内存为启动 6 秒后空闲(未采集)的工作集(working set,相当于 RSS)和私有内存,取 5 次中位数。
> 另一轮测量中首窗口中位数为 PXTOOL 4.59 s、PXStudio 0.36 s:数字会有波动,量级不变。

| 指标 | PXTOOL (Qt) | PXStudio (NSH) | 变化 |
| --- | --- | --- | --- |
| 下载体积 | 80 MB(`.zip`) | **26 MB**(安装程序)/ 37 MB(`.zip`) | `.zip` −54% |
| 解压后体积 | 201 MB | **91 MB** | −55% |
| 其中 DLL | 158 MB(274 个) | 32 MB(223 个) | −80% |
| 其中主程序 | 8.1 MB | 49 MB | 包含 UI 运行时与 Rust 代码 |
| 首窗口时间(中位数) | 3.51 s | **0.30 s** | 约 12× 更快 |
| 首窗口时间(范围) | 3.33 – 3.73 s | 0.28 – 0.51 s | |
| 空闲内存(工作集) | ≈ 203 MB | **≈ 186 MB** | −9% |
| 空闲内存(私有) | ≈ 163 MB | ≈ 147 MB | −10% |

PXStudio 的 223 个 DLL 中,215 个是 C 解码器插件(共 5.9 MB),`dxcompiler.dll`(21 MB,wgpu 在 DirectX 12 上编译着色器用)是最大的一个,其余是 glib、libusb、fftw3 等 7 个依赖库(4 MB)。

```text
解压后体积 (MB)    PXTOOL   ████████████████████████████████████████ 201
                   PXStudio ██████████████████▏                      91

首窗口 (s)         PXTOOL   ████████████████████████████████████████ 3.51
                   PXStudio ███▍                                     0.30

空闲内存 (MB)      PXTOOL   ████████████████████████████████████████ 203
                   PXStudio ████████████████████████████████████▌    186
```

```powershell
scripts\package-windows.ps1                    # 先打包
scripts\bench-windows.ps1                      # 默认比较 .nsh\out\PXStudio 与 ..\DSView\PXTOOL-1.0.0-win64.zip
scripts\bench-windows.ps1 -PXStudio <文件夹> -PXTool <文件夹或 .zip> -Runs 5
```

尚未测量的项目(欢迎补充):大数据量波形滚动帧率、百万行协议列表滚动、100 MB `.dsl` 文件打开耗时、解码吞吐、Linux 体积与启动。

## 架构

```text
┌──────────────────────────────────────────────────────────┐
│  TSX UI   App.tsx · src/shell · src/features · src/ui    │  nsh-shadcn + Lucide
├──────────────────────────────────────────────────────────┤
│  ext/pxstudio-core   Rust nshm   应用 / 会话状态、事件泵  │
│  ext/pxstudio-wave   Rust nshm   gpuView 波形渲染 (wgpu)  │
├──────────────────────────────────────────────────────────┤
│  core/  libsigrok · libsigrokdecode(C 解码器) · pxcore    │  cxx 桥接
└──────────────────────────────────────────────────────────┘
```

状态归属:设备、会话、采集、通道、视口和光标都在 Rust 中,TSX 通过访问器读取、通过 Rust 方法修改。

## 快速开始

前置条件:

- [NSH](https://nsh.dev) CLI 0.11.1(与 `ext/*/Cargo.toml` 的 `nsh-core` 版本一致;更旧的 CLI 会链接两个 `nsh-core`,见 nsh #7410)
- Rust 工具链(stock rustup + cargo)
- macOS 需要 Xcode Command Line Tools;打包还需要 `codesign`、`otool`
- Windows 见下方 [Windows 构建](#windows-构建)

```sh
git clone https://github.com/zhaiyjgithub/pxstudio.git
cd pxstudio
nsh run          # 构建并启动,用 Demo Device 即可体验全部功能
```

启动后在工具栏选择 **Demo Device**,点击 **Start** 采集,波形和解码结果会立刻出现。TSX 修改是热更新,Rust 修改会自动重建并重启。

### Windows 构建

C/C++ 内核在 Windows 上用 clang-cl + Ninja 编译(MSVC 的 cl 不支持解码器里的 GNU 语法),依赖库来自 vcpkg。`core/compat/msvc/` 补齐 MSVC C 运行时缺少的 POSIX 头文件。

前置条件:

- Visual Studio 2022 Build Tools:C++ 工作负载、Windows SDK,以及其中的“用于 Windows 的 C++ CMake 工具”(自带 CMake 和 Ninja)
- [LLVM](https://github.com/llvm/llvm-project/releases)(提供 `clang-cl`,默认装在 `C:\Program Files\LLVM`)
- [vcpkg](https://github.com/microsoft/vcpkg)(完整 clone,不要 `--depth 1`:`vcpkg.json` 用 `builtin-baseline` 固定版本)

在仓库根目录装一次依赖库(按 `vcpkg.json`,装到 `vcpkg_installed/`),之后和 macOS 一样直接用 `nsh`:

```powershell
vcpkg install --triplet x64-windows
nsh run
```

不需要提前配置环境:`ext/pxstudio-core/build.rs` 会自己找到 vcpkg 的库和 pkgconf、`clang-cl`、CMake 与 Ninja(先找 `PATH`,再找 Visual Studio 自带的),并把 vcpkg 的 DLL 复制到生成的程序旁边。要换用别的位置,设置这些工具自己的变量:`VCPKG_INSTALLED_DIR` 或 `VCPKG_ROOT`、`VCPKG_TARGET_TRIPLET`、`PKG_CONFIG`、`CC`/`CXX`、`CMAKE`、`CMAKE_GENERATOR`。

## 命令速查

```sh
nsh run                      # 在本机后端运行;--target ios|android|web|macos|linux|windows|gpui
nsh check                    # cargo check + tsc 类型检查
nsh build                    # 构建,把每个 warning 都当作问题处理
nsh test                     # cargo test + *.test.tsx 无头测试
nsh package --target macos   # 打包;也支持 windows、linux 等
nsh add --path ext/<name>    # 添加新的 Rust nshm(先 cargo new --lib ext/<name>)
```

提交前建议依次跑 `nsh check`、`nsh test`、`nsh build`。

其它脚本:

| 脚本 | 作用 |
| --- | --- |
| `scripts/package-macos.sh` | 打包 macOS `.app`:加入 C 解码器、资源、依赖库并签名 |
| `scripts/verify-macos.sh` | 校验包内无外部引用、签名有效、自检能采集并解码 |
| `scripts/package-windows.ps1` | 打包 Windows:文件夹、`.zip` 和安装程序,加入 C 解码器、资源和 DLL |
| `scripts/verify-windows.ps1` | 校验依赖都在包内或系统中,在副本上自检能采集并解码 |
| `scripts/bench-macos.sh` | macOS:体积 / 启动 / 内存对比 |
| `scripts/bench-windows.ps1` | Windows:体积 / 启动 / 内存对比 |
| `scripts/mcp-smoke.sh` | MCP 服务器冒烟测试 |

## 打包

```sh
scripts/package-macos.sh     # -> .nsh/out/PXStudio.app
scripts/verify-macos.sh      # 在副本上启动并检查
```

Windows(另需 Inno Setup 6:`winget install JRSoftware.InnoSetup`):

```powershell
scripts\package-windows.ps1  # -> .nsh\out\PXStudio\、PXStudio.zip、PXStudio-setup.exe
scripts\verify-windows.ps1   # 在副本上启动并检查
```

安装程序不需要管理员权限,装在当前用户的 `%LOCALAPPDATA%\Programs\PXStudio`。目前没有签名,也不带 USB 驱动。细节与 Linux 的缺口见 [docs/packaging.md](docs/packaging.md)。

## 项目结构

| 路径 | 内容 |
| --- | --- |
| `App.tsx`, `src/` | TSX 应用:`shell/` 外壳,`features/` 功能,`ui/` 设计系统,`store/` 状态,`i18n/` 多语言 |
| `ext/pxstudio-core/` | Rust nshm:到 C/C++ 内核的桥接(cxx)、事件泵、应用与会话状态 |
| `ext/pxstudio-wave/` | Rust nshm:`gpuView` 波形渲染器(wgpu) |
| `core/` | 自 DSView 导入的 C/C++ 内核:`libsigrok/`、`libsigrokdecode/`(仅 C 解码器)、`pxcore/` |
| `scripts/` | 打包后处理、验证、基准、黄金数据导出、i18n 转换 |
| `assets/` | 应用图标与 logo |
| `docs/` | 打包、功能对照、硬件验证、NSH 文档快照 |

## 文档

- [DESIGN.md](DESIGN.md):每个界面的重新设计与动效清单
- [docs/parity-matrix.md](docs/parity-matrix.md):与 PXTOOL 的功能对照矩阵
- [docs/packaging.md](docs/packaging.md):打包流程
- [docs/hardware-verification.md](docs/hardware-verification.md):真机验证记录
- [docs/nsh/](docs/nsh/llms.txt):NSH 0.11 文档快照

## 开发约定

- 界面代码只从 `src/ui/` 引入控件,不直接引用 `nsh/base` 或 `nsh-shadcn`;不写死颜色、圆角、字号,颜色来自主题 token。
- 图标统一来自 `nsh-icon-lucide`,在 `src/ui/icons.ts` 登记,通过 `Icon` 使用。
- 仓库内不使用 Python:libsigrokdecode 只运行 C 解码器插件。
- 导入上游 libsigrok 源码时,把文件头换成 DSView/PXTOOL 的版权与 GPL 声明。
- 查 NSH API 请看 `.nsh/types`、NSH 0.11 源码和 `docs/nsh/`,不要凭其它框架类比。
- 详见 [AGENTS.md](AGENTS.md)。

## 致谢

[NSH](https://nsh.dev) · [nsh-shadcn](https://github.com/caoxing9/nsh-shadcn) · [Lucide](https://lucide.dev) · [sigrok](https://sigrok.org) · [DSView](https://github.com/DreamSourceLab/DSView)

## 许可

GPL,见 [COPYING](COPYING)。
