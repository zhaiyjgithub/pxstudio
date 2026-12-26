// One gap component alone in a window, for the keyboard and accessibility
// tests: the test picks it with `open(..., { storage: { fixture } })`, so it
// is the first stop of Tab. Not part of the app.
import { Menu } from "nsh/desktop";
import { mount, resource, signal, Storage, Text, View, type JSX } from "nsh";
import { Window } from "nsh/desktop";
import { ActivityBar, AppMenuBar, DataTable, type DocumentTab, DocumentTabs, IconButton, Select, Dock, type DockAreaLayout, NumberInput, Toolbar } from "../index";

function ToolbarFixture() {
  const last = signal("none");
  const repeat = signal(false);
  return (
    <View class="gap-2 p-4">
      <Toolbar
        label="Capture toolbar"
        groups={[
          {
            id: "run",
            label: "Capture",
            actions: [
              { id: "start", label: "Start", icon: "play", onPress: () => last.set("Start") },
              { id: "single", label: "Single capture", icon: "step-forward", onPress: () => last.set("Single") },
              { id: "repeat", label: "Repeat", icon: "repeat", pressed: repeat(), onPressedChange: (p) => repeat.set(p) },
            ],
          },
          {
            id: "view",
            label: "View",
            actions: [
              { id: "zoom-in", label: "Zoom in", icon: "zoom-in", onPress: () => last.set("Zoom in") },
              { id: "zoom-out", label: "Zoom out", icon: "zoom-out", disabled: true },
              { id: "fit", label: "Fit", icon: "maximize-2", onPress: () => last.set("Fit") },
            ],
          },
          {
            id: "file",
            label: "File",
            actions: [{ id: "export", label: "Export", icon: "download", onPress: () => last.set("Export") }],
          },
        ]}
      />
      <Text class="text-foreground">{`Last: ${last()}`}</Text>
      <Text class="text-foreground">{`Repeat: ${repeat() ? "on" : "off"}`}</Text>
    </View>
  );
}

function NarrowToolbarFixture() {
  const last = signal("none");
  const action = (id: string, label: string) => ({ id, label, icon: "zoom-in" as const, onPress: () => last.set(label) });
  return (
    <View class="gap-2 p-4">
      <View class="w-40">
        <Toolbar
          label="Narrow toolbar"
          groups={[
            { id: "a", label: "First", priority: 2, actions: [action("a1", "Alpha"), action("a2", "Beta")] },
            { id: "b", label: "Second", priority: 1, actions: [action("b1", "Gamma"), action("b2", "Delta")] },
            { id: "c", label: "Third", priority: 0, actions: [action("c1", "Epsilon"), action("c2", "Zeta")] },
          ]}
        />
      </View>
      <Text class="text-foreground">{`Last: ${last()}`}</Text>
    </View>
  );
}

function NumberFixture() {
  const value = signal<number | null>(10);
  return (
    <View class="gap-2 p-4">
      <NumberInput
        value={value()}
        onChange={({ value: v }) => value.set(v)}
        min={0}
        max={100}
        unit="MHz"
        accessibilityLabel="Sample rate"
        class="w-40"
      />
      <Text class="text-foreground">{`Value: ${value() ?? "empty"}`}</Text>
    </View>
  );
}

const ROWS = 1_000_000;
function rows(start: number, count: number) {
  const out = [];
  for (let i = start; i < Math.min(ROWS, start + count); i++) out.push({ index: i, data: `0x${(i % 256).toString(16)}` });
  return out;
}

function TableFixture() {
  const page = signal({ start: 0, rows: rows(0, 200) });
  const selected = signal<number | null>(null);
  const activated = signal<number | null>(null);
  return (
    <View class="flex-1 gap-2 p-4">
      <DataTable
        accessibilityLabel="Protocol rows"
        columns={[
          { key: "index", title: "Index", width: 120, align: "end" },
          { key: "data", title: "Data", width: 120 },
        ]}
        data={page().rows}
        dataStart={page().start}
        rowCount={ROWS}
        onVisibleRowsChange={({ range: { start, end } }) => {
          const held = page();
          if (start < held.start || end > held.start + held.rows.length) {
            const first = Math.max(0, start - 50);
            page.set({ start: first, rows: rows(first, 200) });
          }
        }}
        onSelectionChange={({ selection }) => selected.set(selection?.row ?? null)}
        onRowActivate={({ row }) => activated.set(row)}
        class="h-64"
      />
      <Text class="text-foreground">{`Selected: ${selected() ?? "none"}`}</Text>
      <Text class="text-foreground">{`Activated: ${activated() ?? "none"}`}</Text>
      <Text class="text-foreground">{`Held from: ${page().start}`}</Text>
    </View>
  );
}

const titles: Record<string, string> = { waveform: "Waveform", measure: "Measure", decoders: "Decoders", log: "Log" };

function DockFixture() {
  const layout = signal<DockAreaLayout>({
    center: { type: "tabs", panels: ["waveform"] },
    right: { layout: { type: "tabs", panels: ["measure", "decoders"] }, size: 200 },
    bottom: { layout: { type: "tabs", panels: ["log"] }, size: 120 },
  });
  return (
    <View class="flex-1">
      <Dock
        class="flex-1"
        layout={layout()}
        onLayoutChange={(e) => layout.set(e.layout)}
        title={(p) => titles[p] ?? p}
        renderPanel={(panel) => <Text class="p-2 text-foreground">{`${titles[panel.id]} content`}</Text>}
      />
    </View>
  );
}

function MenuBarFixture() {
  const chosen = signal("none");
  Menu.setApplicationMenu([
    { label: "File", submenu: [{ label: "Open", onSelect: () => chosen.set("Open") }, { label: "Export", onSelect: () => chosen.set("Export") }] },
    { label: "Capture", submenu: [{ label: "Start", onSelect: () => chosen.set("Start") }] },
  ]);
  return (
    <View class="gap-2 p-4">
      <AppMenuBar />
      <Text class="text-foreground">{`Chosen: ${chosen()}`}</Text>
    </View>
  );
}

function ActivityFixture() {
  const active = signal<string | null>("device");
  return (
    <View class="flex-1 flex-row">
      <View class="flex-1 p-4">
        <Text class="text-foreground">{`Shown: ${active() ?? "none"}`}</Text>
      </View>
      <ActivityBar
        label="Panels"
        items={[
          { id: "device", label: "Device", icon: "cpu", shortcut: "⌥⌘1" },
          { id: "trigger", label: "Trigger", icon: "flag-triangle-right" },
          { id: "measure", label: "Measure", icon: "ruler" },
        ]}
        active={active()}
        onActiveChange={(id) => active.set(id)}
      />
    </View>
  );
}

function SelectFixture() {
  const value = signal<string | null>("b");
  return (
    <View class="gap-2 p-4">
      <Select
        accessibilityLabel="Rate"
        items={[
          { value: "a", title: "Alpha" },
          { value: "b", title: "Beta" },
          { value: "c", title: "Gamma", disabled: true },
        ]}
        value={value()}
        onValueChange={({ value: v }) => value.set(v)}
        class="w-40"
      />
      <Select
        accessibilityLabel="Device"
        testID="long"
        items={[{ value: "d", title: "A device with a name far longer than its box" }]}
        value="d"
        class="w-28"
      />
      <Text class="text-foreground">{`Value: ${value() ?? "none"}`}</Text>
    </View>
  );
}

// A title bar's row: the tabs, a spacer, two buttons at the right end. The
// first tab has a long name; the plus adds a tab and selects it.
function TabsFixture() {
  const tabs = signal<DocumentTab[]>([
    { id: "1", title: "A device with a name far longer than a tab", icon: "usb", closeLabel: "Close 1" },
  ]);
  const active = signal<string | null>("1");
  const add = () => {
    const id = String(tabs().length + 1);
    tabs.set([...tabs(), { id, title: `Device ${id}`, icon: "usb", closeLabel: `Close ${id}` }]);
    active.set(id);
  };
  return (
    <View class="gap-2 p-4">
      <View testID="row" class="h-9 flex-row items-center">
        <DocumentTabs
          label="Sessions"
          testID="tabs"
          tabs={tabs()}
          active={active()}
          onSelect={(id) => active.set(id)}
          onClose={(id) => tabs.set(tabs().filter((t) => t.id !== id))}
          onAdd={add}
          addLabel="New session"
          trailing={() => <IconButton icon="chevron-down" size="sm" label="Device" testID="trailing" />}
        />
        <View class="flex-1" />
        <IconButton icon="x" size="sm" label="Dock" testID="dock" />
      </View>
      <Text class="text-foreground">{`Tabs: ${tabs().length}`}</Text>
    </View>
  );
}
const fixtures: Record<string, () => JSX.Element> = {
  tabs: TabsFixture,
  activity: ActivityFixture,
  select: SelectFixture,
  toolbar: ToolbarFixture,
  "narrow-toolbar": NarrowToolbarFixture,
  number: NumberFixture,
  table: TableFixture,
  dock: DockFixture,
  menubar: MenuBarFixture,
};

function Fixture() {
  const name = resource(() => Storage.getItem("fixture"));
  return (
    <View class="flex-1 bg-background text-foreground">
      <If when={name()}>{(n) => (fixtures[n()] ?? (() => <Text>Unknown fixture</Text>))()}</If>
    </View>
  );
}

mount(() => <Window id="main">{Fixture}</Window>);
