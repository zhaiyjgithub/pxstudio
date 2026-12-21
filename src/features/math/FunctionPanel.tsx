// The Function sidebar panel: Math, FFT and Lissajous (XY) as three cards.
// The settings live in the core (`Session.functions()`); the panel only calls
// `setMath`, `setFft`, `setXy` and `fftZoomFit`.
import { View } from "nsh";
import type { Core } from "../../store/core";
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle, ScrollArea } from "../../ui";
import { FftCard } from "./FftCard";
import { MathCard } from "./MathCard";
import { XyCard } from "./XyCard";

export function FunctionPanel(props: { core: Core }) {
  const core = props.core;
  return (
    <If
      when={!!core.functions() && core.sampleConfig()?.workMode === "dso"}
      else={
        <Empty>
          <EmptyHeader>
            <EmptyTitle title="Function needs oscilloscope mode" />
            <EmptyDescription description="Switch to oscilloscope mode to use math, FFT and the XY plot." />
          </EmptyHeader>
        </Empty>
      }
    >
      <ScrollArea class="flex-1">
        <View class="gap-3 p-3" testID="function:panel">
          <MathCard core={core} />
          <FftCard core={core} />
          <XyCard core={core} />
        </View>
      </ScrollArea>
    </If>
  );
}
