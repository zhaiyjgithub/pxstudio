// A decoder's channels and options, edited in place: one Select per channel
// (from the device's channels), one control per option kind. It holds no
// state of its own; the card that hosts it keeps the draft.
import { Text, View } from "nsh";
import type { DecoderInfo, DecoderOption, TraceInfo } from "pxstudio-core";
import { Checkbox, Field, FieldLabel, Input, NumberInput, Select } from "../../ui";
import { t } from "../../i18n";
import { defaultOption, type Draft, missingRequired, plain, plainDesc } from "./spec";
const NONE = "none";
function OptionControl(props: {
  option: DecoderOption;
  scope: string;
  value: unknown;
  onChange: (value: unknown) => void;
}) {
  const o = props.option;
  const label = plainDesc(o.desc) || o.id;
  const kind = o.kind;
  if (kind === "enum") {
    return (
      <Select
        accessibilityLabel={label}
        testID={`${props.scope}:option:${o.id}`}
        class="w-full"
        items={o.values.map((v) => ({ value: String(v), title: String(v) }))}
        value={String(props.value)}
        onValueChange={({ value }) => {
          const chosen = o.values.find((v) => String(v) === value);
          if (chosen !== undefined) props.onChange(chosen);
        }}
      />
    );
  }
  if (kind === "int" || kind === "double") {
    return (
      <NumberInput
        accessibilityLabel={label}
        testID={`${props.scope}:option:${o.id}`}
        class="w-full"
        step={1}
        value={typeof props.value === "number" ? props.value : (defaultOption(o) as number)}
        onChange={({ value }) => value !== null && props.onChange(kind === "int" ? Math.round(value) : value)}
      />
    );
  }
  if (kind === "bool") {
    return (
      <Checkbox
        accessibilityLabel={label}
        testID={`${props.scope}:option:${o.id}`}
        checked={props.value === true}
        onCheckedChange={({ checked }) => props.onChange(checked)}
      />
    );
  }
  return (
    <Input
      accessibilityLabel={label}
      testID={`${props.scope}:option:${o.id}`}
      class="w-full"
      value={String(props.value ?? "")}
      onChange={({ value }) => props.onChange(value)}
    />
  );
}
export function DecoderEditor(props: {
  info: DecoderInfo;
  traces: readonly TraceInfo[];
  draft: Draft;
  onChange: (draft: Draft) => void;
  /** Distinguishes test ids when several editors are shown. */
  scope: string;
  /** For a decoder that reads another decoder's output: the session's decoders it can be stacked on. */
  stackParents?: readonly { value: string; title: string }[];
}) {
  const traceItems = () => [
    { value: NONE, title: t("decoder.notAssigned") },
    ...props.traces.map((t) => ({ value: String(t.index), title: `${t.index} · ${t.name}` })),
  ];
  const missing = () => missingRequired(props.info, props.draft);
  const parentItems = () => [
    { value: NONE, title: t("decoder.stackChoose") },
    ...(props.stackParents ?? []),
  ];
  return (
    <View class="gap-3" testID={`${props.scope}:editor`}>
      <If when={props.stackParents}>
        {(parents) => (
          <Field>
            <FieldLabel label={t("decoder.stackOn")} />
            <Select
              accessibilityLabel={t("decoder.stackOn")}
              testID={`${props.scope}:stack-on`}
              class="w-full"
              invalid={props.draft.stackOn === undefined}
              items={parentItems()}
              value={props.draft.stackOn ?? NONE}
              onValueChange={({ value }) => {
                const { stackOn: _, ...rest } = props.draft;
                props.onChange(value === null || value === NONE ? rest : { ...rest, stackOn: value });
              }}
            />
            <If when={parents().length === 0}>
              <Text class="text-xs text-warning" testID={`${props.scope}:stack-none`}>
                {t("decoder.stackNoParent", { name: plain(props.info.name) })}
              </Text>
            </If>
          </Field>
        )}
      </If>
      <If when={props.info.channels.length > 0 && !props.stackParents}>
        <View class="gap-2">
          <Text class="text-xs font-medium text-muted-foreground">{t("decoder.channels")}</Text>
          <Each of={props.info.channels} key={(c) => c.id}>
            {(c) => (
              <Field>
                <FieldLabel label={c().optional ? t("decoder.optional", { name: c().name }) : c().name} />
                <Select
                  accessibilityLabel={t("decoder.channelOf", { name: c().name })}
                  testID={`${props.scope}:channel:${c().id}`}
                  class="w-full"
                  invalid={!c().optional && props.draft.channels[c().id] === undefined}
                  items={traceItems()}
                  value={props.draft.channels[c().id] === undefined ? NONE : String(props.draft.channels[c().id])}
                  onValueChange={({ value }) => {
                    const channels = { ...props.draft.channels };
                    if (value === null || value === NONE) delete channels[c().id];
                    else channels[c().id] = Number(value);
                    props.onChange({ ...props.draft, channels });
                  }}
                />
              </Field>
            )}
          </Each>
          <If when={missing().length > 0}>
            <Text class="text-xs text-warning" testID={`${props.scope}:missing`}>
              {t("decoder.assign", { names: missing().join(", ") })}
            </Text>
          </If>
        </View>
      </If>
      <If when={props.info.options.length > 0}>
        <View class="gap-2">
          <Text class="text-xs font-medium text-muted-foreground">{t("decoder.options")}</Text>
          <Each of={props.info.options} key={(o) => o.id}>
            {(o) => (
              <Field>
                <FieldLabel label={plainDesc(o().desc) || o().id} />
                <OptionControl
                  option={o()}
                  scope={props.scope}
                  value={props.draft.options[o().id] ?? defaultOption(o())}
                  onChange={(value) =>
                    props.onChange({ ...props.draft, options: { ...props.draft.options, [o().id]: value } })
                  }
                />
              </Field>
            )}
          </Each>
        </View>
      </If>
    </View>
  );
}
