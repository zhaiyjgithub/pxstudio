// A trigger pattern typed as text: one symbol per channel, channel 0 first.
// The field keeps what the user typed; a valid pattern (shorter ones padded
// with `X`) is applied at once, an invalid one shows why and is not applied.
import { linkedSignal, Text, View } from "nsh";
import { Field, FieldError, FieldLabel, Input } from "../../ui";
import { parsePattern, showPattern } from "./pattern";

export interface PatternFieldProps {
  label: string;
  /** The pattern the core holds. */
  pattern: string;
  channels: number;
  disabled?: boolean;
  testID?: string;
  /** A valid pattern, `channels` symbols long. */
  onPattern: (pattern: string) => void;
}

export function PatternField(props: PatternFieldProps) {
  // What the user typed last (not state: it only decides what the field shows).
  let typed: string | null = null;
  // The field shows what the user typed while it means the core's pattern; when the core's pattern changes to
  // another one, the field shows that.
  const text = linkedSignal(() => {
    const pattern = props.pattern;
    const parsed = typed === null ? null : parsePattern(typed, props.channels);
    return parsed && "pattern" in parsed && parsed.pattern === pattern ? typed! : showPattern(pattern);
  });
  const error = linkedSignal<string | null>(() => {
    void props.pattern;
    return null;
  });
  const change = (value: string) => {
    typed = value;
    text.set(value);
    const parsed = parsePattern(value, props.channels);
    if ("error" in parsed) {
      error.set(parsed.error);
      return;
    }
    error.set(null);
    if (parsed.pattern !== props.pattern) props.onPattern(parsed.pattern);
  };
  return (
    <Field invalid={error() !== null} disabled={props.disabled}>
      <FieldLabel label={props.label} />
      <Input
        accessibilityLabel={props.label}
        testID={props.testID}
        class="w-full font-mono"
        value={text()}
        invalid={error() !== null}
        disabled={props.disabled}
        onChange={({ value }) => change(value)}
      />
      <FieldError errors={error() ? [error()!] : []} />
    </Field>
  );
}

/** The symbols' meaning, shown once under a group of pattern fields. */
export function PatternLegend() {
  return (
    <View class="gap-0.5">
      <Text class="text-xs text-muted-foreground">Channel 0 first, one symbol per channel.</Text>
      <Text class="text-xs text-muted-foreground">0 low · 1 high · X any · R rising · F falling · C either edge</Text>
    </View>
  );
}
