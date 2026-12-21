// A trigger pattern typed as text: one symbol per channel, channel 0 first.
// The field keeps what the user typed; a valid pattern (shorter ones padded
// with `X`) is applied at once, an invalid one shows why and is not applied.
import { linkedSignal, Text, View } from "nsh";
import { t } from "../../i18n";
import { Field, FieldError, FieldLabel, Input } from "../../ui";
import { parseHex, parsePattern, showHex, showPattern } from "./pattern";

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

export interface HexFieldProps {
  label: string;
  /** The pattern the core holds. */
  pattern: string;
  channels: number;
  disabled?: boolean;
  testID?: string;
  /** A valid pattern, `channels` symbols long. */
  onPattern: (pattern: string) => void;
}
/** The same pattern as hex (only 0 and 1 symbols have one): typing sets the pattern, the pattern sets the field. */
export function HexField(props: HexFieldProps) {
  let typed: string | null = null;
  // The field shows what was typed while it means the core's pattern, else the core's pattern as hex (empty while it has other symbols).
  const text = linkedSignal(() => {
    const pattern = props.pattern;
    const parsed = typed === null ? null : parseHex(typed, props.channels);
    return parsed && "pattern" in parsed && parsed.pattern === pattern ? typed! : showHex(pattern);
  });
  const error = linkedSignal<string | null>(() => {
    void props.pattern;
    return null;
  });
  const change = (value: string) => {
    typed = value;
    text.set(value);
    if (value.trim() === "") {
      error.set(null);
      return;
    }
    const parsed = parseHex(value, props.channels);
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
        placeholder={t("trigger.hexPlaceholder")}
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
      <Text class="text-xs text-muted-foreground">{t("trigger.legendOrder")}</Text>
      <Text class="text-xs text-muted-foreground">{t("trigger.legendSymbols")}</Text>
    </View>
  );
}
