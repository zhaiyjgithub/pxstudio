# Trigger

## Motion inventory

One more text field under the serial Data value field. It has no motion of its own; the error text is the Field's.

## Redesign

| PXTOOL UI | Redesign | Reason |
| --- | --- | --- |
| Hex field, read-only until its "Input hex" checkbox is ticked | An always editable "Data hex" field under Data value | The checkbox only guarded the field; the pattern field above keeps the other symbols (X, R, F, C) |

## Parity

| Matrix row | Status | Notes |
| --- | --- | --- |
| 30 serial trigger data as hex | Done | `parseHex` / `showHex` in `pattern.ts`: channel 0 is the highest bit (PXTOOL's 16 channels are four digits), shorter hex is padded with zeros, a value too big for the channels is refused. The field shows the hex only while the pattern has just 0 and 1. It sends the same `serial.data` pattern the Data value field does. |

## Requests

None.
