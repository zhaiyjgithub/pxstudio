# Capture: notes for the orchestrator (P5 core gaps)
## Item 2: the device's own sample depths
### Motion inventory
None. The sample depth `Select` only changes its list of items; it adds no overlay, transition or animation beyond the existing `Select` popup.
### Redesigns
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Sample depth list is a 1-2-5 series of durations (`1 ms`, `10 ms`, ...) that is rebuilt whenever the sample rate changes | The list is a 1-2-5 series of sample counts (`1 K`, `2 K`, `5 K`, ...), the same for every rate. | The setting the core stores is a count. A count list does not change under the user when the rate changes, and needs no refresh on a rate event. The duration is still `count / rate`. |
### Parity
| PXTOOL function | Status | Note |
| --- | --- | --- |
| Largest depth is `SR_CONF_HW_DEPTH`, else the current limit | done | `SampleConfig.hardwareDepth` (0 when the device does not say). The demo's protocol pattern reports none, so its list tops out at the current limit. |
| 1-2-5 ladder, each aligned up to 1024 samples, stops below 1 K | done | `sample_depth_list` in `bridge.cpp`; ascending, no duplicates. |
| Logic with RLE support: largest is `min(hw_depth * 1024, sw_depth)` | done, needs hardware | `SR_CONF_RLE_SUPPORT` is only on DSLogic devices. `sw_depth` is PXTOOL's 64-bit value (16 G samples logic, 100 M analog). |
| `SR_CONF_RLE` set when the limit is past the hardware depth | done, needs hardware | `set_sample_limit` sets it only when the device supports RLE; other devices skip it. |
| Stream mode: depth from the disk cache size | not done, needs hardware | Needs the disk cache settings and `SR_CONF_STREAM_BUFF`; the list uses the hardware depth. |
| Oscilloscope "depth" is a timebase | not in this step | DSO lists `SR_CONF_MAX_DSO_SAMPLELIMITS` as the largest count. The time-per-division list belongs to the oscilloscope step. |
| Depth not in the list (a loaded file) | done | `depthItems` adds the current limit so the `Select` shows the real value. |
### Open points
- The RLE flag and stream-mode depth could not be exercised: the demo device has neither.
### Requests for the orchestrator
- DESIGN.md: record the redesign row above and that `SampleConfig` has `sampleDepths` and `hardwareDepth`.

## Item 3: device options from the driver's SR_CONF description
### Motion inventory
None. The Options group lists rows in place (no overlay, transition or animation). Choice options use the existing `Select` popup; the number and bool rows change in place. Reduced motion changes nothing.
### Redesigns
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| A modal "Device Options" dialog with a form built from the driver's keys, opened from the toolbar | An "Options" group in the Device panel, always visible beside the channels. | Options are settings the user returns to while capturing and checking channels; a modal hides the traces and the panel. The core returns one plain list with a `kind` per option, so the UI renders a `Switch`, `Select` or `NumberInput` without knowing driver keys. |
| Each key has its own widget class chosen by `SR_CONF_*` | One list of typed data (`Bool`, `Choice`, `Number`) with ranges, units and choices; the UI knows no keys. | New drivers or keys need no UI change. |
| Options apply on a dialog Apply, and a failed set is silent | Each change is applied at once and a refusal shows as a toast through `act`. | Same behaviour as the sampling bar controls. |
### Parity
| PXTOOL function (`DeviceOptions` binding) | Status | Note |
| --- | --- | --- |
| `SR_CONF_VTH` (double, 0 to 5 V, step 0.1) | done | Demo has it (test affordance). |
| `SR_CONF_CLOCK_EDGE`, `RLE`, `RLE_SUPPORT`, `CLOCK_TYPE`, `TRIGGER_OUT`, `INSTANT`, `PWM0_EN`, `PWM1_EN` (bool) | done | Demo has `CLOCK_EDGE` (test affordance); others need hardware. |
| `SR_CONF_MAX_HEIGHT`, `MAX_HEIGHT_VALUE`, `BUFFERSIZE`, `ZERO`, `STREAM`, `TEST`, `STATUS` (choice from a GVariant list) | done | Demo has `MAX_HEIGHT`; others need hardware. A choice's id is the string itself, or the number in decimal. |
| `OPERATION_MODE`, `BUFFER_OPTIONS`, `THRESHOLD`, `FILTER`, `EX_TRIGGER_MATCH` (choice from an `sr_list_item` list) | done, needs hardware | Ids are the item id as a decimal string. The code path has no demo coverage. |
| `BANDWIDTH_LIMIT` (only while `SR_CONF_BANDWIDTH` is on) | done, needs hardware | |
| `PWM0/1_FREQ` (0 to 1 MHz), `PWM0/1_DUTY` (0 to 100 %), `STREAM_BUFF` (1 to 128 GB), `CAPTURE_RATIO` (int, 0 to 100 %) | done, needs hardware | `CAPTURE_RATIO` is written in the device's own integer type. |
| `SAMPLERATE`, `TIMEBASE`, `PROBE_*`, `TRIGGER_SOURCE` | not listed here | The sampling bar, the oscilloscope step and the trigger panel own them. |
| `PATTERN_MODE` | not listed here | The Device panel keeps its "Demo pattern" Select. |
| Option labels translated through `LangResource` | not done | Labels are the driver's English names; the i18n step can map them. |
### Open points
- Option ids come from a table in `bridge.cpp` (`kOptSpecs`), because `sr_config_info` has no id string. Keys not in the table are skipped, not an error.
- Choices from GVariant lists use the printed value as id and label; a list of tuples (such as timebase) would need its own label, which is why those keys stay with their owners.
- An option is `locked` when the device is a file.
### Requests for the orchestrator
- DESIGN.md: record the redesign rows above and that `Session` has `deviceOptions` and `setDeviceOption(id, value)`, with the `DeviceOption` shape.
