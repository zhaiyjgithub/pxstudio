# 真机验证清单（P6）

PXStudio 到 P5 为止只在 demo 设备上测过。这份清单列出必须用真机确认的功能，按设备分组。每一项写明"怎么做"和"应该看到什么"；不对的地方按文末的方式记录。

对照：PXTOOL（`../DSView` 打包好的程序，或 `build.dir` 里编出来的）是行为基准。同一台设备、同样设置，两边结果应当一致。

## 准备

1. 在仓库目录启动开发版：

   ```sh
   cd /Users/yuanji/Desktop/project/pxstudio
   export PATH="$HOME/.cargo/bin:$PATH"
   nsh run
   ```

   第一次启动要编译，几分钟；之后十几秒。终端里的 `warn ... a signal was written` 是已知的调试警告，可以忽略。
2. 插上设备，标题栏左侧的设备菜单里应出现它的名字（不是 Demo Device）。选中它。
3. 同一时间只让一个程序占用设备：测 PXStudio 时关掉 PXTOOL，反之亦然。
4. 准备一个已知信号源：板子上的 I²C/UART/SPI，或者信号发生器（方波 1 kHz、10 kHz、1 MHz）。

## 通用（所有设备）

| # | 怎么做 | 应该看到 |
|---|---|---|
| G1 | 插上、拔掉、再插上设备 | 设备菜单随之增减；拔掉正在用的设备时有提示，不崩溃；再插上能重新选中 |
| G2 | 选中设备后看状态栏 | 设备名、通道数正确；USB 2.0 口接 USB 3.0 设备时有速度提示（PXTOOL 有，PXStudio 是"部分完成"，记下差异） |
| G3 | 设备面板 > Options | 列出的选项和 PXTOOL 设备选项对话框一致（阈值、滤波、时钟边沿、RLE、工作模式等）；改一项后再采集，效果与 PXTOOL 相同。数值项（如阈值电压 Threshold Level）和开关项（如 Using Clock Negedge）在 demo 上没有，只能在真机上确认：输入超出范围的数值会被拒绝并提示，开关切换后再打开面板仍是新值 |
| G4 | 采样深度（缓存）下拉 | 列表与 PXTOOL 的缓存列表对应（PXStudio 每项显示采样数和时长，如 `128K · 5.243 ms`，PXTOOL 只显示时长）；同一采样率下两边的时长一致；最大值不超过设备硬件深度；DSLogic 超过硬件深度的项应启用 RLE |
| G5 | File > Session Configuration > Restore Default | 恢复 `core/resources/res/<设备>.def.dsc` 的默认设置 |
| G6 | 保存为 `.dsl`，关掉，再打开 | 波形、通道名、解码器、触发设置都恢复；同一个文件在 PXTOOL 里也能打开 |

## 逻辑分析仪（DSLogic / PXLogic / fx2lafw）

| # | 怎么做 | 应该看到 |
|---|---|---|
| L1 | 接 1 kHz 方波，采样率 1 MHz，Start | 波形周期 1 ms；Measure 面板对该通道设测量点，频率 1 kHz、占空比约 50% |
| L2 | Trigger 面板：通道 0 设 Rising，Start | 状态栏先显示等待触发，信号来时显示已触发；触发点在标尺上标出；开启 View > Time from Trigger 后时间从 0 开始 |
| L3 | 触发位置设 50%，再调到设备最大值以上的深度 | 位置自动限制在设备允许范围内，面板上的数字和实际触发点一致 |
| L4 | 高级触发（多级）、串行触发 | 与 PXTOOL 同设置时在相同位置触发。demo 设备只有简单触发（与 PXTOOL 的 demo 一致），所以下面几项只能在真机上验证 |
| L4a | Trigger 面板 > Advanced：两级，第 1 级通道 0 为 `R`，第 2 级通道 1 为 `1`、计数 3，Start | Advanced 标签可用（DSLogic 非 stream 模式）；在第二级满足 3 次后触发，触发点与 PXTOOL 同设置一致 |
| L4b | Advanced：某级勾选 "Not"（不匹配）、Or/And、连续（contiguous） | 触发位置随设置改变，与 PXTOOL 的 `!=`、Or/And、Contiguous 结果相同 |
| L4c | Trigger 面板 > Serial：Start 标志 `F`、Clock `R`、数据通道 2、数据值十六进制 `A5`、8 位，接 SPI 或 UART | 在数据为 0xA5 的字节处触发，与 PXTOOL 串行触发相同 |
| L4d | DSLogic 切到 stream 模式后看 Trigger 面板 | Advanced、Serial 两个标签不可用，面板提示 stream 模式不支持高级触发；原来的简单触发设置保留 |
| L5 | 采集模式 Repeat、Loop | Repeat 每次采完自动再采；Loop 持续滚动；Stop 能停下 |
| L6 | 加 I²C/UART/SPI 解码器，接对应总线 | 解码结果与 PXTOOL 一致；Protocol 列表能跳转；导出协议列表的内容正确 |
| L7 | 毛刺滤波（Filter 面板） | 对真实采集的数据滤掉短脉冲，结果与 PXTOOL 相同 |
| L8 | 两光标间边沿计数 | 上升沿、下降沿数与信号一致 |
| L9 | 大深度采集（设备最大深度） | 采集、缩放、平移流畅；内存不暴涨；保存、导出能完成，可以取消 |
| L10 | PX-Logic U2：先选 Upstream Compat Demo，再切到 PX-Logic；设备面板 Options 里 Operation Mode 选 Stream Mode，打开 PWM0 EN / PWM1 EN | 通道列表的数量等于设备通道数，名字是 "0" 到 "31"（不残留 SDA 等旧名字）；名字输入框为空、灰色提示显示当前名字；加一个 I²C 解码器并采集后，它用到的通道显示为 `I²C SDA`、`I²C SCL`，删掉解码器后恢复成数字；Log 面板能看到设备打开的记录和 `ui/ops` 的 `set_device_option` 行 |

## 示波器（DSCope）

| # | 怎么做 | 应该看到 |
|---|---|---|
| S1 | 切到 Oscilloscope 模式，接 1 kHz 方波 | 波形稳定显示；Scope 面板每个通道一张卡片 |
| S2 | 改每格时间、电压档位、偏置、耦合（AC/DC）、探头倍率 | 波形随之变化，与 PXTOOL 同设置时一致；工具栏缩放和滚轮调整的是每格时间 |
| S3 | 自动测量表 | 频率、周期、峰峰值、均值等与 PXTOOL 的测量结果一致 |
| S4 | 触发：电平、斜率、来源、Auto set | 波形在设定电平处稳定；Auto set 把波形调到合适档位 |
| S5 | Y 光标（右键 Add Y Cursor） | 电平读数与 PXTOOL 一致；ΔV、Δt、1/Δt 正确 |
| S6 | Function 面板：Math（加减乘除）、FFT、XY | 结果与 PXTOOL 一致；FFT 主频在 1 kHz |
| S7 | 带宽限制、校准、零点校准 | 这几项 PXStudio 还没做（parity 110、115、17），只需确认 PXTOOL 的做法，记下设备型号 |

## 数据采集（DAQ / analog 模式，若设备支持）

| # | 怎么做 | 应该看到 |
|---|---|---|
| A1 | 切到 Data logger 模式采集 | 通道显示数值坐标轴；超量程时显示 Out of range |
| A2 | X/Y 光标 | 读数与 PXTOOL 一致 |

## 记录问题

每个问题记一条，写进 `docs/hardware-findings.md`（没有就新建），格式：

```
## <编号> <一句话描述>
- 设备：型号、固件版本、USB 口（2.0/3.0）
- 清单项：L2
- 步骤：……
- PXStudio 看到：……
- PXTOOL 看到：……
- 截图或文件：路径
```

把这个文件交给我，我按它安排修复。崩溃时把终端里 `nsh run` 的最后 100 行一起附上。
