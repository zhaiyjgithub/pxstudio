# Trigger
## DSO level and Auto set (FEAT-003)
- `DsoTriggerForm` has a Level `NumberInput` (mV at the probe input of the trigger channel, range
  `levelMin`..`levelMax`, step = one device offset count) and an "Auto set" Button.
- Level is sent through `setDsoTrigger({ ...trigger, level })` only when it differs from the level read.
- Auto set calls `dsoAutoSet(channel)`; it is enabled only while a capture runs (not an instant one) and
  the channel is on. The core runs it for up to 10 s.
- Motion: none beyond the controls' own feedback.
### Redesign
| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Trigger level handle dragged on the waveform | Level NumberInput in mV | Exact input and keyboard use. |
### Open points
- Dragging the level on the waveform is not done (parity row for the trigger line).
