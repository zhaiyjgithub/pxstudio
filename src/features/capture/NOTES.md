# Capture controls
## Time per division (FEAT-003)
- In DSO mode `CaptureControls` shows a "Time per division" Select (`capture:timebase`, values
  `sampleConfig().timebases`, formatted like `500 ns/div`) in place of the sample-rate Select, and the
  sample rate as read-only text (`capture:rate-text`), since it follows the timebase.
- The Select is enabled while the scope runs (the core allows it) and disabled in an instant capture.
  The other sampling controls stay locked while a capture runs.
- Motion: the `Select` popup's own.
### Redesign
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Timebase combo plus sample-rate combo in DSO mode | One timebase Select, rate as text | The rate is derived; two controls for one setting could disagree. |
### Open points
- Hardware sample-rate caps (`MAX_DSO_SAMPLERATE`) need a real device.
