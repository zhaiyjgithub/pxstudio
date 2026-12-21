# Notes: src/features/dso

## i18n parity

Every user-visible text here goes through `t()` with `en.ts` and `zh-CN.ts` keys: channel cards, measurement table, scope empty state, coupling and measurement titles (getters in format.ts, read on use). English text equals the former literals. `src/i18n/Panels.test.tsx` pins zh-CN and checks the header menu, waveform menu, Scope and Function labels.

### Open points

- Units stay as written (V, mV, µs, Hz, dB, %); only the `/div` suffix is routed (`wave.perDiv`).
- Math operation symbols (+ − × ÷) are language independent.
