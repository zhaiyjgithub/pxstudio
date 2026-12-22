// Settings: one dialog with a General tab (appearance) and a Keyboard tab (the
// keys of every command). A change applies and is saved at once, so the dialog
// has no OK and no Cancel; Escape and Done close it.
import { keymap, Scroll, signal, Text, View } from "nsh";
import {
  Button,
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  IconButton,
  Input,
  Switch,
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
  ToggleGroup,
  ToggleGroupItem,
} from "../../ui";
import { t } from "../../i18n";
import { type Language, language, languages, setLanguage } from "../../i18n/language";
import { type Command, isBindable, type ShellActions } from "../../shell/commands";
import { checkShortcut, type Settings } from "./settings";
const hintOf = (keys: string | undefined) => {
  if (!keys) return "";
  try {
    return keymap.label(keys);
  } catch {
    return "";
  }
};
function KeyboardTab(props: { settings: Settings; commands: Record<string, Command> }) {
  const { settings, commands } = props;
  const filter = signal("");
  // What is typed and not yet applied, and what was refused, by command id.
  const drafts = signal<Record<string, string>>({});
  const errors = signal<Record<string, string>>({});
  const rows = () => {
    const q = filter().trim().toLowerCase();
    return Object.values(commands).filter((c) => isBindable(c.id) && c.label !== "" && (q === "" || c.label.toLowerCase().includes(q)));
  };
  const without = (rec: Record<string, string>, id: string) => {
    const next = { ...rec };
    delete next[id];
    return next;
  };
  const clear = (id: string) => {
    drafts.set(without(drafts(), id));
    errors.set(without(errors(), id));
  };
  const apply = (c: Command) => {
    const text = drafts()[c.id];
    if (text === undefined) return;
    const taken = Object.values(commands)
      .filter((o) => o.id !== c.id)
      .flatMap((o) => [o.shortcut, ...(o.extraShortcuts ?? [])])
      .filter((k): k is string => !!k);
    const result = checkShortcut(text, taken);
    if ("error" in result) {
      errors.set({ ...errors(), [c.id]: result.error });
      return;
    }
    settings.setShortcut(c.id, result.keys, c.defaultShortcut);
    clear(c.id);
  };
  return (
    <View class="gap-3">
      <Input
        accessibilityLabel={t("settings.filter")}
        placeholder={t("settings.filter")}
        value={filter()}
        onChange={({ value }) => filter.set(value)}
      />
      <FieldDescription label={t("settings.keystrokeHelp")} />
      <Scroll class="h-72" contentClass="gap-2 pr-3">
        <Each of={rows()} key={(c) => c.id}>
          {(c) => (
            <Field invalid={errors()[c().id] !== undefined}>
              <View class="flex-row items-center gap-2">
                <View class="flex-1">
                  <FieldLabel label={c().label} />
                </View>
                <Text class="w-16 text-right text-sm text-muted-foreground">{hintOf(c().shortcut)}</Text>
                <Input
                  class="w-44"
                  accessibilityLabel={t("settings.shortcutFor", { command: c().label })}
                  invalid={errors()[c().id] !== undefined}
                  value={drafts()[c().id] ?? c().shortcut ?? ""}
                  onChange={({ value }) => {
                    drafts.set({ ...drafts(), [c().id]: value });
                    errors.set(without(errors(), c().id));
                  }}
                  onSubmit={() => apply(c())}
                />
                <IconButton
                  icon="rotate-cw"
                  label={t("settings.resetShortcut", { command: c().label })}
                  disabled={settings.overrides()[c().id] === undefined && drafts()[c().id] === undefined}
                  onPress={() => {
                    settings.resetShortcut(c().id);
                    clear(c().id);
                  }}
                />
              </View>
              <If when={errors()[c().id]}>{(message) => <FieldError errors={[message()]} />}</If>
            </Field>
          )}
        </Each>
      </Scroll>
      <View class="flex-row">
        <Button
          variant="outline"
          label={t("settings.resetAll")}
          disabled={Object.keys(settings.overrides()).length === 0}
          onPress={() => {
            settings.resetAll();
            drafts.set({});
            errors.set({});
          }}
        />
      </View>
    </View>
  );
}
function DisplayRow(props: {
  label: string;
  help: string;
  testID: string;
  checked: boolean;
  disabled: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <View class="gap-1 pt-2">
      <View class="flex-row items-center justify-between gap-3">
        <Text class="flex-1 text-sm">{props.label}</Text>
        <Switch
          size="sm"
          accessibilityLabel={props.label}
          testID={props.testID}
          checked={props.checked}
          disabled={props.disabled}
          onCheckedChange={({ checked }) => props.onChange(checked)}
        />
      </View>
      <FieldDescription label={props.help} />
    </View>
  );
}

export function SettingsDialog(props: {
  settings: Settings;
  commands: Record<string, Command>;
  shell: ShellActions;
}) {
  const { settings, commands, shell } = props;
  const tab = signal("general");
  return (
    <Dialog
      open={settings.open()}
      onOpenChange={({ open }) => {
        if (!open) settings.close();
      }}
    >
      <DialogContent>
        <DialogHeader>
          <DialogTitle text={t("settings.title")} />
          <DialogDescription text={t("settings.description")} />
        </DialogHeader>
        <Tabs value={tab()} onValueChange={({ value }) => tab.set(value)}>
          <TabsList accessibilityLabel={t("settings.sections")}>
            <TabsTrigger value="general" label={t("settings.general")} />
            <TabsTrigger value="keyboard" label={t("settings.keyboard")} />
          </TabsList>
          <TabsContent value="general" class="pt-3">
            <Field>
              <FieldLabel label={t("appearance.title")} />
              <ToggleGroup
                type="single"
                size="sm"
                variant="outline"
                spacing={0}
                value={[shell.appearance()]}
                accessibilityLabel={t("appearance.title")}
                onValueChange={({ value }) => {
                  const next = value[0];
                  if (next === "system" || next === "light" || next === "dark") shell.setAppearance(next);
                }}
              >
                <ToggleGroupItem value="system" label={t("appearance.system")} />
                <ToggleGroupItem value="light" label={t("appearance.light")} />
                <ToggleGroupItem value="dark" label={t("appearance.dark")} />
              </ToggleGroup>
              <FieldDescription label={t("appearance.help")} />
            </Field>
            <Field class="pt-4">
              <FieldLabel label={t("language.title")} />
              <ToggleGroup
                type="single"
                size="sm"
                variant="outline"
                spacing={0}
                value={[language()]}
                accessibilityLabel={t("language.title")}
                onValueChange={({ value }) => {
                  const next = value[0] as Language | undefined;
                  if (next) setLanguage(next);
                }}
              >
                <ToggleGroupItem value="system" label={t("language.system")} testID="language:system" />
                <Each of={languages}>{(l) => <ToggleGroupItem value={l().value} label={l().name} testID={`language:${l().value}`} />}</Each>
              </ToggleGroup>
              <FieldDescription label={t("language.help")} />
            </Field>
            <Field class="pt-4">
              <FieldLabel label={t("display.title")} />
              <DisplayRow
                label={t("display.autoScroll")}
                help={t("display.autoScrollHelp")}
                testID="display:auto-scroll"
                checked={settings.display()?.autoScroll ?? false}
                disabled={!settings.display()}
                onChange={(autoScroll) => settings.setDisplay({ autoScroll })}
              />
              <DisplayRow
                label={t("display.trigMiddle")}
                help={t("display.trigMiddleHelp")}
                testID="display:trig-middle"
                checked={settings.display()?.trigPosMiddle ?? false}
                disabled={!settings.display()}
                onChange={(trigPosMiddle) => settings.setDisplay({ trigPosMiddle })}
              />
              <DisplayRow
                label={t("display.abortData")}
                help={t("display.abortDataHelp")}
                testID="display:abort-data"
                checked={settings.display()?.usedAbortData ?? false}
                disabled={!settings.display()}
                onChange={(usedAbortData) => settings.setDisplay({ usedAbortData })}
              />
            </Field>
          </TabsContent>
          <TabsContent value="keyboard" class="pt-3">
            <KeyboardTab settings={settings} commands={commands} />
          </TabsContent>
        </Tabs>
        <DialogFooter>
          <Button label={t("common.done")} onPress={settings.close} />
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
