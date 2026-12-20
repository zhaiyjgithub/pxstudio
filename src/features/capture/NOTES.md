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
