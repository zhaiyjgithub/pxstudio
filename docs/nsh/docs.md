---
url: https://nsh.dev/docs
description: "What Native Shell is: a Rust-first native UI framework for iOS, Android, macOS, Windows, Linux and the web, with each platform's own UI and interaction. Apps are written in TSX and extended with Rust where they need it."
---

# Introduction

Native Shell (NSH) is a Rust-first native UI framework for iOS, Android, macOS, Windows, Linux and the web. You build your app once with one component, signal and style model, and each platform renders it with its own views, text system and interaction conventions.

Write apps in **TSX** and add **Rust** through [nshm](https://nsh.dev/docs/nshm.md) where you need native compute or system access, or write the entire app in **Rust**. Shipped apps can also load signed TSX modules at run time inside a host-configured sandbox.

> [!IMPORTANT]
> NSH provides native views and interaction while your app owns its visual design. Components, state and APIs stay shared across platforms; colors, typography, spacing and shapes come from your app. See [Goals and design principles](https://nsh.dev/docs/goals.md).

## What native means

Each backend uses the platform's own views, text shaping and text input:

| Platform | Views | Text | Text input |
|---|---|---|---|
| iOS | UIKit | CoreText | System text fields and text views |
| Android | Android views | `StaticLayout` | `EditText` |
| macOS | AppKit, Core Animation | CoreText | `NSTextField`, `NSTextView` |
| Windows | Win32 with Direct2D | DirectWrite | Windowless RichEdit with IMM32 and TSF |
| Linux | GTK 4 | Pango | GTK `Text` and `TextView` |
| Web | HTML elements styled with CSS | Browser fonts | Browser inputs |

Text selection, input methods, accessibility and scrolling come directly from the OS. Host views such as maps, web views or video players mount as regular views in the same hierarchy ([Native components](https://nsh.dev/docs/native-components.md)).

Shared components in [`nsh/base`](https://nsh.dev/modules/nsh-base.md) also adapt their interaction to each device:

| Component | Desktops (and desktop browsers) | Phones and tablets |
|---|---|---|
| `Menu` | Popup at the trigger; cascading submenus | Bottom sheet; submenus replace current items |
| `ContextMenu` | Right click opens at the pointer | Long press opens as a bottom sheet |
| `Tooltip` | Shown on pointer hover | Shown when opened by the app |
| `Popover` | Outside press closes and passes through | Outside press closes |

Navigation stacks, back gestures, dialogs and keyboard shortcuts follow the same platform rules ([Navigation](https://nsh.dev/docs/navigation.md)).

## Retained views

NSH keeps native platform views across updates and mutates only what changed:

- **Fine-grained signals.** Components run once. Changing a [signal](https://nsh.dev/docs/reactivity.md) updates only the text, style or binding that reads it.
- **Batched updates.** Changes from one turn are laid out together by [Taffy](https://github.com/DioxusLabs/taffy) and sent to the main thread as one batch per frame.
- **Native animations.** Timing, spring, decay and scroll-linked animations run on the platform's frame clock ([Animation](https://nsh.dev/docs/animation.md)).

Everyday screens such as chats, forms, lists and streaming AI replies stay near idle at rest and hold 120 FPS on ProMotion displays. See [Performance](https://nsh.dev/docs/performance.md) and [Architecture](https://nsh.dev/docs/architecture.md) for measurements and engine details.

> [!NOTE]
> The main thread never waits on app code. Synchronous system decisions (such as `maxLength`, `popOnBack` or `closeOnSwipe`) are answered natively from mounted props, and events follow afterwards.

## TSX and Rust on one engine

Every NSH app uses the single `nsh` CLI and the same Rust engine for reactivity, Taffy layout, text measurement and rendering:

| Mode | Written in | Runtime | Best fit |
|---|---|---|---|
| **TSX app** | TypeScript + JSX | QuickJS (browser JS on web) + Rust engine | Most apps, fast hot reload, dynamically delivered UI |
| **TSX + Rust** | TSX + Rust crates via [nshm](https://nsh.dev/docs/nshm.md) | QuickJS + your native crates + Rust engine | TSX UI with heavy compute, parsing or OS APIs in Rust |
| **Rust app** | Rust ([Building with Rust](https://nsh.dev/docs/rust.md)) | Rust engine + your crate only | Demanding core logic with native speed end to end |

TSX apps need only the `nsh` binary, which bundles, type-checks and compiles JSX to QuickJS bytecode. Generated TypeScript declarations in `.nsh/types` and the [NSH MCP server](https://nsh.dev/docs/mcp.md) give both editors and coding agents a typed contract.

## Dynamic UI and AI-generated UI

Existing native apps can embed NSH as a regular view (`NshAppView` on iOS, `NshView` on Android, `AppView` on desktop and GPUI, or `createPlayer` on the web) to load TSX modules after release ([Embedding](https://nsh.dev/docs/embedding.md)).

Modules ship as signed packages (`.nshpkg`) verified against trusted keys and revocation lists ([Signed packages](https://nsh.dev/docs/signed-packages.md)). Each module runs in its own QuickJS VM with memory, call-time and node limits, reaching only the capabilities the host grants ([Sandbox and capabilities](https://nsh.dev/docs/sandbox-and-capabilities.md)).

The same pipeline lets an app render AI-generated UI safely:

![From a prompt to native UI: a model writes a TSX module; your server builds, checks and signs it; across the trust boundary, the app verifies the package, runs it in a sandbox with the limits and capabilities it set, and shows it with the platform's own UI.](https://nsh.dev/diagrams/ai-flow-light.svg)

## Where it runs

| Platform | Requires | Backend | Embedded with |
|---|---|---|---|
| [iOS](https://nsh.dev/docs/ios.md) | iOS 15.0+ | UIKit | `NativeShell.xcframework` |
| [Android](https://nsh.dev/docs/android.md) | Android 8+ | Android views | `nsh.aar` |
| [macOS](https://nsh.dev/docs/macos.md) | macOS 14+ | AppKit | `AppView` |
| [Windows](https://nsh.dev/docs/windows.md) | Windows 10 1809+ | Win32, Direct2D | `AppView` |
| [Linux](https://nsh.dev/docs/linux.md) | GTK 4.14+ | GTK 4 | `AppView` |
| [Web](https://nsh.dev/docs/web.md) | Modern browsers | HTML | `createPlayer`, iframe |
| [TUI](https://nsh.dev/docs/tui.md) | Terminals (macOS, Windows, Linux) | ratatui | `AppView` (ratatui area) |
| [GPUI](https://nsh.dev/docs/gpui.md) | Desktops | GPUI | `AppView` (GPUI and GPUI Kit apps) |

![One module, many hosts: the same bundle and Rust runtime on iOS, Android, Linux, macOS with AppKit and Windows with Win32 / Direct2D, GPUI on all three desktops, and web pages drawn with HTML.](https://nsh.dev/diagrams/platforms-light.svg)

## Native Shell and GPUI Shell

[Longbridge](https://longbridge.com) built NSH starting from the mobile plugin need behind [GPUI Shell](https://gpui-kit.com/shell) on [GPUI](https://gpui-kit.com). Rendering with each platform's native UI kept OS text selection, input methods and accessibility intact on phones, and grew into a full cross-platform framework.

GPUI Shell extends GPUI desktop apps, while Native Shell targets phones, desktops, terminals and the web — and embeds inside GPUI apps through its [GPUI backend](https://nsh.dev/docs/gpui.md). See [Comparing approaches](https://nsh.dev/docs/comparison.md) for how NSH compares with React Native, Flutter, Electron, Tauri, Qt, GPUI and Slint.

## Next steps

- [Installation](https://nsh.dev/docs/installation.md) and [Getting started](https://nsh.dev/docs/getting-started.md): install `nsh`, build your first counter app and run it with hot reload.
- [JSX and components](https://nsh.dev/docs/jsx-and-components.md) and [Reactivity](https://nsh.dev/docs/reactivity.md): learn the component and signal model.
- [nshm](https://nsh.dev/docs/nshm.md) and [Building with Rust](https://nsh.dev/docs/rust.md): extend TSX with Rust crates or write full Rust apps.
- [Platforms](https://nsh.dev/docs/platforms.md) and [Embedding](https://nsh.dev/docs/embedding.md): target each OS or embed NSH views inside an existing app.
- [Signed packages](https://nsh.dev/docs/signed-packages.md) and [Sandbox and capabilities](https://nsh.dev/docs/sandbox-and-capabilities.md): deliver modules safely after release.
