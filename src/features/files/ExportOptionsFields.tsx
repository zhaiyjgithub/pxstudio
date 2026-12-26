// The Export dialog's choices past the file and format: for logic data the
// range between two cursors, the channels and original or compressed rows;
// for any format its own options (the width of an ASCII line, ...). They are
// the draft's `choices`; the controller turns them into the export's options.
import { Text, View } from "nsh";
import type { ExportFormat, ExportOption } from "pxstudio-core";
import { Checkbox, Field, FieldDescription, FieldError, FieldLabel, Input, NumberInput, Select, Switch } from "../../ui";
import { t } from "../../i18n";
import type { Core } from "../../store/core";
import { formatSample } from "../decoder/spec";
import { EDGE, type OptionValues, channelsError, choiceTitle, currentValue, optionHelp, optionName, rangeError } from "./exportChoices";
import type { Files } from "./files";
/** The range ends the Select lists: the capture's edge and each cursor. */
export function rangeItems(core: Core, edge: string) {
  const rate = core.capture()?.sampleRate ?? 0;
  return [
    { value: EDGE, title: edge },
    ...core.viewState()?.cursors.map((c, i) => ({
      value: String(c.key),
      title: t("files.cursorAt", { n: i + 1, at: formatSample(c.sample, rate) }),
    })) ?? [],
  ];
}
/** One format option as the Export and Import dialogs edit it: `values` are the user's, `onChange` takes the new one. */
export function OptionField(props: {
  option: ExportOption;
  values: OptionValues;
  onChange: (option: ExportOption, value: { bool?: boolean; number?: number; text?: string }) => void;
  /** The test id prefix of the control. */
  testPrefix?: string;
  /** What is wrong with a text option's value (a number that is not one); shown under the field. */
  error?: string | null;
}) {
  const o = () => props.option;
  const prefix = () => props.testPrefix ?? "files:option";
  const value = () => currentValue(o(), props.values);
  return (
    <>
      <If when={o().kind === "bool"}>
        <View class="h-7 flex-row items-center gap-2">
          <Text class="min-w-0 flex-1 text-sm">{optionName(o())}</Text>
          <Switch
            size="sm"
            accessibilityLabel={optionName(o())}
            testID={`${prefix()}:${o().id}`}
            checked={value().bool}
            onCheckedChange={({ checked }) => props.onChange(o(), { bool: checked })}
          />
        </View>
      </If>
      <If when={o().kind === "number"}>
        <Field>
          <FieldLabel label={optionName(o())} />
          <NumberInput
            accessibilityLabel={optionName(o())}
            testID={`${prefix()}:${o().id}`}
            class="w-full"
            step={1}
            value={value().number}
            onChange={({ value: v }) => v !== null && props.onChange(o(), { number: v })}
          />
        </Field>
      </If>
      <If when={o().kind === "choice"}>
        <Field>
          <FieldLabel label={optionName(o())} />
          <Select
            accessibilityLabel={optionName(o())}
            testID={`${prefix()}:${o().id}`}
            class="w-full"
            items={o().choices.map((c) => ({ value: c, title: choiceTitle(o(), c) }))}
            value={value().text}
            onValueChange={({ value: v }) => v && props.onChange(o(), { text: v })}
          />
        </Field>
      </If>
      <If when={o().kind === "text"}>
        <Field invalid={!!props.error}>
          <FieldLabel label={optionName(o())} />
          <Input
            accessibilityLabel={optionName(o())}
            testID={`${prefix()}:${o().id}`}
            class="w-full"
            value={value().text}
            invalid={!!props.error}
            onChange={({ value: v }) => props.onChange(o(), { text: v })}
          />
          <If when={props.error}>{(message) => <FieldError errors={[message()]} />}</If>
        </Field>
      </If>
      <If when={optionHelp(o())}>
        <FieldDescription label={optionHelp(o())} />
      </If>
    </>
  );
}
export function ExportOptionsFields(props: { core: Core; files: Files; format: ExportFormat | undefined }) {
  const files = props.files;
  const choices = () => files.draft().choices;
  const cursors = () => props.core.viewState()?.cursors ?? [];
  const selected = (index: number) => choices().channels === null || choices().channels!.includes(index);
  const toggle = (index: number, on: boolean) => {
    const now = choices().channels ?? files.exportChannels();
    files.setChannels(on ? [...now, index] : now.filter((c) => c !== index));
  };
  return (
    <View class="gap-3" testID="files:options">
      <If when={files.logicExport()}>
        <Field invalid={rangeError(choices(), cursors()) !== null}>
          <FieldLabel label={t("files.range")} />
          <View class="flex-row items-center gap-2">
            <Select
              accessibilityLabel={t("files.exportFrom")}
              testID="files:from"
              class="min-w-0 flex-1"
              items={rangeItems(props.core, t("files.startOfCapture"))}
              value={choices().from}
              onValueChange={({ value }) => value && files.setRange("from", value)}
            />
            <Text class="text-sm text-muted-foreground">{t("files.to")}</Text>
            <Select
              accessibilityLabel={t("files.exportTo")}
              testID="files:to"
              class="min-w-0 flex-1"
              items={rangeItems(props.core, t("files.endOfCapture"))}
              value={choices().to}
              onValueChange={({ value }) => value && files.setRange("to", value)}
            />
          </View>
          <If when={rangeError(choices(), cursors())}>{(message) => <FieldError errors={[message()]} />}</If>
          <If when={rangeError(choices(), cursors()) === null}>
            <FieldDescription label={t("files.rangeHelp")} />
          </If>
        </Field>
        <Field invalid={channelsError(choices()) !== null}>
          <FieldLabel label={t("files.channels")} />
          <View class="flex-row flex-wrap gap-x-3 gap-y-1" testID="files:channels">
            <Each of={files.exportChannels()} key={(c) => c}>
              {(c) => (
                <View class="flex-row items-center gap-1">
                  <Checkbox
                    accessibilityLabel={t("files.exportChannel", { index: c() })}
                    checked={selected(c())}
                    onCheckedChange={({ checked }) => toggle(c(), checked)}
                  />
                  <Text class="text-xs tabular-nums">{String(c())}</Text>
                </View>
              )}
            </Each>
          </View>
          <If when={channelsError(choices())}>{(message) => <FieldError errors={[message()]} />}</If>
        </Field>
        <If when={props.format?.id === "csv"}>
          <Field>
            <FieldLabel label={t("files.rows")} />
            <Select
              accessibilityLabel={t("files.exportRows")}
              testID="files:original"
              class="w-full"
              items={[
                { value: "changes", title: t("files.rowsChanges") },
                { value: "every", title: t("files.rowsEvery") },
              ]}
              value={choices().original ? "every" : "changes"}
              onValueChange={({ value }) => value && files.setOriginal(value === "every")}
            />
          </Field>
        </If>
      </If>
      <If when={(props.format?.options.length ?? 0) > 0}>
        <View class="gap-2" testID="files:format-options">
          <Each of={props.format?.options ?? []} key={(o) => o.id}>
            {(o) => <OptionField option={o()} values={files.draft().choices.values} onChange={files.setOption} />}
          </Each>
        </View>
      </If>
    </View>
  );
}
