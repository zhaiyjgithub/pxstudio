// The Gallery: every ui component in every variant, size and state, in
// light and dark (the appearance switch in its header), for review before
// features use them. Open it from the dev screen's "Gallery" button, or run
// `src/ui/Gallery.main.tsx` on its own.
import { colorScheme, effect, cleanup, Scroll, setColorScheme, signal, Text, token, View, type JSX } from "nsh";
import { Menu } from "nsh/desktop";
import {
  ActivityBar,
  Alert,
  AlertDescription,
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertTitle,
  AppMenuBar,
  Badge,
  Button,
  ButtonGroup,
  ButtonGroupText,
  Checkbox,
  ColorPicker,
  DataTable,
  type DataTableColumn,
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  Dock,
  type DockAreaLayout,
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuSub,
  DropdownMenuTrigger,
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
  Icon,
  IconButton,
  IconToggle,
  type IconToggleTone,
  type IconName,
  icons,
  Input,
  Kbd,
  NumberInput,
  Popover,
  PopoverContent,
  PopoverDescription,
  PopoverHeader,
  PopoverTitle,
  Progress,
  Select,
  Separator,
  Skeleton,
  Spinner,
  Split,
  SplitPanel,
  Switch,
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
  Toaster,
  ToggleGroup,
  ToggleGroupItem,
  Toolbar,
  WaveScrollBar,
  type ToolbarGroupSpec,
  toast,
  type ButtonVariant,
  type ControlSize,
  duration,
} from "./index";

const variants: ButtonVariant[] = ["default", "secondary", "outline", "ghost", "destructive", "link"];
const sizes: ControlSize[] = ["sm", "md", "lg"];

function Section(props: { title: string; children: JSX.Element }) {
  return (
    <View class="gap-3">
      <Text role="header" class="text-sm font-medium text-foreground">
        {props.title}
      </Text>
      {props.children}
    </View>
  );
}

function Row(props: { label: string; children: JSX.Element }) {
  return (
    <View class="flex-row items-center gap-3">
      <Text class="w-24 text-xs text-muted-foreground">{props.label}</Text>
      <View class="flex-row flex-wrap items-center gap-2">{props.children}</View>
    </View>
  );
}

// Foundations ---------------------------------------------------------------

const semantic = [
  ["background", "bg-background"],
  ["foreground", "bg-foreground"],
  ["card", "bg-card"],
  ["popover", "bg-popover"],
  ["primary", "bg-primary"],
  ["secondary", "bg-secondary"],
  ["muted", "bg-muted"],
  ["muted-foreground", "bg-muted-foreground"],
  ["accent", "bg-accent"],
  ["destructive", "bg-destructive"],
  ["border", "bg-border"],
  ["input", "bg-input"],
  ["ring", "bg-ring"],
] as const;

const domain = [
  ["wave-bg", "bg-wave-bg"],
  ["wave-grid", "bg-wave-grid"],
  ["wave-fg", "bg-wave-fg"],
  ["cursor", "bg-cursor"],
  ["trigger", "bg-trigger"],
  ["selection", "bg-selection"],
  ["decode-1", "bg-decode-1"],
  ["decode-2", "bg-decode-2"],
  ["decode-3", "bg-decode-3"],
  ["decode-4", "bg-decode-4"],
  ["decode-5", "bg-decode-5"],
  ["decode-6", "bg-decode-6"],
  ["decode-7", "bg-decode-7"],
  ["decode-8", "bg-decode-8"],
  ["ann-1", "bg-ann-1"],
  ["ann-2", "bg-ann-2"],
  ["ann-3", "bg-ann-3"],
  ["ann-4", "bg-ann-4"],
  ["ann-5", "bg-ann-5"],
  ["ann-6", "bg-ann-6"],
  ["ann-7", "bg-ann-7"],
  ["ann-8", "bg-ann-8"],
  ["ann-9", "bg-ann-9"],
  ["ann-10", "bg-ann-10"],
  ["ann-11", "bg-ann-11"],
  ["ann-12", "bg-ann-12"],
  ["ann-13", "bg-ann-13"],
  ["ann-14", "bg-ann-14"],
  ["ann-15", "bg-ann-15"],
  ["ann-16", "bg-ann-16"],
  ["ann-fg", "bg-ann-fg"],
  ["measure", "bg-measure"],
  ["warning", "bg-warning"],
  ["success", "bg-success"],
] as const;

function Swatches(props: { tokens: readonly (readonly [string, string])[] }) {
  return (
    <View class="flex-row flex-wrap gap-3">
      <Each of={props.tokens} key={(t) => t[0]}>
        {(t) => (
          <View class="w-28 gap-1">
            <View class={`h-10 rounded-md border border-border ${t()[1]}`} />
            <Text class="text-xs text-foreground">{t()[0]}</Text>
            <Text class="font-mono text-xs text-muted-foreground tabular-nums">
              {String(token(t()[0] as never))}
            </Text>
          </View>
        )}
      </Each>
    </View>
  );
}

function Foundations() {
  return (
    <View class="gap-6">
      <Section title="Semantic tokens (NSH default theme)">
        <Swatches tokens={semantic} />
      </Section>
      <Section title="Domain tokens (nsh.json)">
        <Swatches tokens={domain} />
      </Section>
      <Section title="Type scale">
        <View class="gap-1">
          <Text class="text-xl text-foreground">Window title · text-xl</Text>
          <Text class="text-base font-medium text-foreground">Section title · text-base</Text>
          <Text class="text-sm text-foreground">Body and controls · text-sm</Text>
          <Text class="text-xs text-muted-foreground">Metadata and help · text-xs</Text>
          <Text class="font-mono text-sm text-foreground tabular-nums">0x3F 12.500 MHz 1,048,576</Text>
        </View>
      </Section>
      <Section title="Density">
        <Row label="Controls">
          <View class="h-6 w-16 items-center justify-center rounded-md bg-muted">
            <Text class="text-xs text-muted-foreground">24</Text>
          </View>
          <View class="h-7 w-16 items-center justify-center rounded-md bg-muted">
            <Text class="text-xs text-muted-foreground">28</Text>
          </View>
          <View class="h-8 w-16 items-center justify-center rounded-md bg-muted">
            <Text class="text-xs text-muted-foreground">32</Text>
          </View>
        </Row>
        <Row label="Icons">
          <Icon name="zoom-in" size="sm" class="text-foreground" />
          <Text class="text-xs text-muted-foreground">14</Text>
          <Icon name="zoom-in" class="text-foreground" />
          <Text class="text-xs text-muted-foreground">16</Text>
        </Row>
      </Section>
      <Section title="Motion">
        <View class="flex-row gap-4">
          <Each of={Object.entries(duration)} key={(d) => d[0]}>
            {(d) => <Text class="text-xs text-muted-foreground tabular-nums">{`${d()[0]} ${d()[1]}ms`}</Text>}
          </Each>
        </View>
      </Section>
    </View>
  );
}

function Icons() {
  const names = Object.keys(icons) as IconName[];
  return (
    <Section title={`Icons (${names.length}, Lucide via nsh-icon-lucide)`}>
      <View class="flex-row flex-wrap gap-2">
        <Each of={names}>
          {(name) => (
            <View class="w-32 flex-row items-center gap-2 rounded-md px-2 py-1">
              <Icon name={name()} class="text-foreground" />
              <Text class="text-xs text-muted-foreground">{name()}</Text>
            </View>
          )}
        </Each>
      </View>
    </Section>
  );
}

// Buttons -------------------------------------------------------------------

function Buttons() {
  return (
    <View class="gap-6">
      <Section title="Button: variants × sizes">
        <Each of={variants}>
          {(v) => (
            <Row label={v()}>
              <Each of={sizes}>{(s) => <Button label="Capture" variant={v()} size={s()} icon="play" />}</Each>
              <Button label="Export" variant={v()} />
              <Button label="Disabled" variant={v()} disabled />
            </Row>
          )}
        </Each>
      </Section>
      <Section title="IconButton: variants × sizes">
        <Each of={["ghost", "outline", "secondary", "default", "destructive"] as ButtonVariant[]}>
          {(v) => (
            <Row label={v()}>
              <Each of={sizes}>
                {(s) => <IconButton icon="zoom-in" label={`Zoom in ${v()} ${s()}`} variant={v()} size={s()} />}
              </Each>
              <IconButton icon="zoom-out" label={`Zoom out ${v()} disabled`} variant={v()} disabled />
            </Row>
          )}
        </Each>
      </Section>
      <Section title="Button: busy, with a hint">
        <Row label="busy">
          <Button label="Starting…" icon="play" busy hint="Start Capture" shortcut="S" />
          <Button label="Stopping…" variant="destructive" icon="square" busy disabled />
          <Button label="Instant" variant="secondary" icon="step-forward" hint="Instant Capture" />
        </Row>
      </Section>
      <Section title="IconToggle: tones × sizes">
        <Each of={["accent", "primary"] as IconToggleTone[]}>
          {(tone) => (
            <Row label={tone()}>
              <Each of={sizes}>
                {(s) => <GalleryToggle tone={tone()} size={s()} />}
              </Each>
              <IconToggle icon="arrow-up" label={`Rising ${tone()} disabled`} tone={tone()} pressed={false} disabled />
              <IconToggle icon="arrow-up" label={`Rising ${tone()} on, disabled`} tone={tone()} pressed disabled />
            </Row>
          )}
        </Each>
      </Section>
      <Section title="ButtonGroup">
        <Row label="Joined">
          <ButtonGroup accessibilityLabel="Zoom">
            <IconButton icon="zoom-out" label="Group zoom out" variant="outline" />
            <IconButton icon="maximize-2" label="Group fit" variant="outline" />
            <IconButton icon="zoom-in" label="Group zoom in" variant="outline" />
          </ButtonGroup>
          <ButtonGroup accessibilityLabel="Rate">
            <ButtonGroupText label="Rate" />
            <Button label="100 MHz" variant="outline" />
          </ButtonGroup>
        </Row>
      </Section>
    </View>
  );
}

function GalleryToggle(props: { tone: IconToggleTone; size: ControlSize }) {
  const on = signal(props.tone === "primary");
  return (
    <IconToggle
      icon={on() ? "eye" : "eye-off"}
      label={`Show ${props.tone} ${props.size}`}
      tone={props.tone}
      size={props.size}
      pressed={on()}
      onPressedChange={(p) => on.set(p)}
    />
  );
}

// Inputs ----------------------------------------------------------------------

function Inputs() {
  const depth = signal<number | null>(1024);
  const rate = signal<string | null>("100m");
  const on = signal(true);
  const checked = signal(false);
  const color = signal("#0090ff");
  const hOffset = signal(200);
  const vOffset = signal(0);
  return (
    <View class="gap-6">
      <Section title="WaveScrollBar">
        <Row label="horizontal">
          <View class="w-80">
            <WaveScrollBar
              orientation="horizontal"
              label="Gallery horizontal scroll"
              testID="gallery-hscroll"
              contentSize={1000}
              viewSize={250}
              offset={hOffset()}
              onScroll={hOffset.set}
            />
          </View>
          <Text class="text-xs text-muted-foreground">{`offset ${Math.round(hOffset())}`}</Text>
        </Row>
        <Row label="vertical">
          <View class="h-24">
            <WaveScrollBar
              orientation="vertical"
              label="Gallery vertical scroll"
              contentSize={300}
              viewSize={100}
              offset={vOffset()}
              onScroll={vOffset.set}
            />
          </View>
        </Row>
        <Row label="nothing to scroll">
          <View class="w-80">
            <WaveScrollBar
              orientation="horizontal"
              label="Gallery idle scroll"
              contentSize={100}
              viewSize={100}
              offset={0}
              onScroll={() => {}}
            />
          </View>
        </Row>
      </Section>
      <Section title="ColorPicker">
        <Row label="swatch">
          <ColorPicker label="Trace color" value={color()} onChange={color.set} />
          <Text class="text-xs text-muted-foreground">{color()}</Text>
        </Row>
        <Row label="disabled">
          <ColorPicker label="Trace color disabled" value="#e5484d" onChange={() => {}} disabled />
        </Row>
      </Section>
      <Section title="Input: sizes × states">
        <Each of={sizes}>
          {(s) => (
            <Row label={s()}>
              <Input size={s()} placeholder="Channel name" accessibilityLabel={`Input ${s()}`} class="w-40" />
              <Input size={s()} defaultValue="SPI MOSI" accessibilityLabel={`Input ${s()} filled`} class="w-40" />
              <Input size={s()} defaultValue="Disabled" disabled accessibilityLabel={`Input ${s()} disabled`} class="w-40" />
              <Input size={s()} defaultValue="Invalid" invalid accessibilityLabel={`Input ${s()} invalid`} class="w-40" />
            </Row>
          )}
        </Each>
      </Section>
      <Section title="NumberInput: sizes × states">
        <Each of={sizes}>
          {(s) => (
            <Row label={s()}>
              <NumberInput
                size={s()}
                value={depth()}
                onChange={({ value }) => depth.set(value)}
                min={1}
                max={65536}
                unit="K"
                accessibilityLabel={`Depth ${s()}`}
                class="w-36"
              />
              <NumberInput size={s()} defaultValue={2.5} step={0.5} accessibilityLabel={`Threshold ${s()}`} unit="V" class="w-32" />
              <NumberInput size={s()} defaultValue={8} disabled accessibilityLabel={`Disabled ${s()}`} class="w-28" />
              <NumberInput size={s()} defaultValue={8} readonly accessibilityLabel={`Read-only ${s()}`} class="w-28" />
              <NumberInput size={s()} defaultValue={0} invalid accessibilityLabel={`Invalid ${s()}`} class="w-28" />
            </Row>
          )}
        </Each>
        <Text class="text-xs text-muted-foreground tabular-nums">{`Depth: ${depth() ?? "empty"}`}</Text>
      </Section>
      <Section title="Selection controls (nsh-shadcn)">
        <Row label="Select">
          <Select
            items={[
              { value: "100m", title: "100 MHz" },
              { value: "50m", title: "50 MHz" },
              { value: "10m", title: "10 MHz" },
            ]}
            value={rate()}
            onValueChange={({ value }) => rate.set(value)}
            accessibilityLabel="Sample rate"
            class="w-36"
          />
          <Select items={[]} placeholder="Disabled" disabled accessibilityLabel="Disabled select" class="w-36" />
        </Row>
        <Row label="Switch">
          <Switch checked={on()} onCheckedChange={({ checked: c }) => on.set(c)} accessibilityLabel="RLE compression" />
          <Switch size="sm" defaultChecked accessibilityLabel="Small switch" />
          <Switch disabled accessibilityLabel="Disabled switch" />
        </Row>
        <Row label="Checkbox">
          <Checkbox checked={checked()} onCheckedChange={({ checked: c }) => checked.set(c)} accessibilityLabel="Channel 0" />
          <Checkbox defaultChecked accessibilityLabel="Channel 1" />
          <Checkbox invalid accessibilityLabel="Invalid checkbox" />
          <Checkbox disabled accessibilityLabel="Disabled checkbox" />
        </Row>
      </Section>
    </View>
  );
}

// Toolbar ---------------------------------------------------------------------

function captureGroups(running: () => boolean, toggleRun: () => void, cursor: () => boolean, setCursor: (v: boolean) => void): ToolbarGroupSpec[] {
  return [
    {
      id: "run",
      label: "Capture",
      priority: 10,
      actions: [
        {
          id: "start",
          label: running() ? "Stop" : "Start",
          icon: running() ? "square" : "play",
          shortcut: "Space",
          onPress: toggleRun,
        },
        { id: "single", label: "Single capture", icon: "step-forward" },
        { id: "repeat", label: "Repeat", icon: "repeat", pressed: false },
      ],
    },
    {
      id: "rate",
      label: "Sampling",
      content: () => (
        <NumberInput defaultValue={100} unit="MHz" size="md" accessibilityLabel="Sample rate in MHz" class="w-40" />
      ),
    },
    {
      id: "view",
      label: "View",
      priority: 5,
      actions: [
        { id: "zoom-in", label: "Zoom in", icon: "zoom-in", shortcut: "⌘+" },
        { id: "zoom-out", label: "Zoom out", icon: "zoom-out", shortcut: "⌘-" },
        { id: "fit", label: "Fit to window", icon: "maximize-2" },
      ],
    },
    {
      id: "measure",
      label: "Measure",
      priority: 1,
      actions: [
        { id: "cursor", label: "Cursor", icon: "crosshair", pressed: cursor(), onPressedChange: setCursor },
        { id: "ruler", label: "Ruler", icon: "ruler" },
        { id: "trigger", label: "Trigger", icon: "flag-triangle-right" },
      ],
    },
    {
      id: "file",
      label: "File",
      priority: 0,
      actions: [
        { id: "open", label: "Open", icon: "folder-open" },
        { id: "export", label: "Export", icon: "download" },
        { id: "search", label: "Search", icon: "search" },
        { id: "filter", label: "Glitch filter", icon: "funnel" },
      ],
    },
  ];
}

function Toolbars() {
  const running = signal(false);
  const cursor = signal(true);
  const pressed = signal("none");
  const groups = () =>
    captureGroups(
      running,
      () => {
        running.update((r) => !r);
        pressed.set(running() ? "Started" : "Stopped");
      },
      cursor,
      (v) => cursor.set(v),
    );
  return (
    <View class="gap-6">
      <Section title="Toolbar: full width">
        <Toolbar label="Capture toolbar" groups={groups()} testID="toolbar-wide" class="rounded-md border border-border p-1" />
        <Text class="text-xs text-muted-foreground">{`Last: ${pressed()} · cursor ${cursor() ? "on" : "off"}`}</Text>
      </Section>
      <Section title="Toolbar: narrow (groups collapse into More)">
        <View class="w-96">
          <Toolbar label="Narrow toolbar" groups={groups()} testID="toolbar-narrow" class="rounded-md border border-border p-1" />
        </View>
      </Section>
      <Section title="Toolbar: sizes and disabled">
        <Each of={sizes}>
          {(s) => (
            <Toolbar
              label={`Toolbar ${s()}`}
              size={s()}
              groups={[{ id: "z", label: "Zoom", actions: [
                { id: "zi", label: `Zoom in ${s()}`, icon: "zoom-in" },
                { id: "zo", label: `Zoom out ${s()}`, icon: "zoom-out" },
              ] }]}
            />
          )}
        </Each>
        <Toolbar
          label="Disabled toolbar"
          disabled
          groups={[{ id: "d", label: "Disabled", actions: [{ id: "dp", label: "Play disabled", icon: "play" }] }]}
        />
      </Section>
    </View>
  );
}

// Menus -----------------------------------------------------------------------

function Menus() {
  const legend = signal(true);
  const chosen = signal("nothing");
  // The application menu AppMenuBar draws on Windows and Linux (macOS shows
  // it in the system menu bar).
  effect(() => {
    Menu.setApplicationMenu([
      { label: "File", submenu: [
        { label: "Open…", shortcut: "mod+o", onSelect: () => chosen.set("Open") },
        { label: "Export…", shortcut: "mod+e", onSelect: () => chosen.set("Export") },
        { type: "separator" },
        { role: "quit" },
      ] },
      { label: "Capture", submenu: [
        { label: "Start", shortcut: "space", onSelect: () => chosen.set("Start") },
        { label: "Single", onSelect: () => chosen.set("Single") },
      ] },
      { label: "View", submenu: [{ label: "Show legend", checked: legend(), onSelect: () => legend.update((l) => !l) }] },
    ]);
  });
  cleanup(() => Menu.setApplicationMenu(null));
  return (
    <View class="gap-6">
      <Section title="AppMenuBar (Windows and Linux title bar; nothing on macOS)">
        <View class="h-9 flex-row items-center rounded-md border border-border px-1">
          <AppMenuBar testID="app-menu-bar" />
        </View>
      </Section>
      <Section title="DropdownMenu">
        <Row label="Menu">
          <DropdownMenu
            trigger={<DropdownMenuTrigger label="Export" variant="outline" size="sm" class="h-7 px-2.5" />}
          >
            <DropdownMenuItem label="Export as CSV" onSelect={() => chosen.set("CSV")}>
              <DropdownMenuShortcut keys="⌘E" />
            </DropdownMenuItem>
            <DropdownMenuItem label="Export as VCD" onSelect={() => chosen.set("VCD")} />
            <DropdownMenuSub label="More formats">
              <DropdownMenuItem label="Sigrok session" onSelect={() => chosen.set("SR")} />
            </DropdownMenuSub>
            <DropdownMenuSeparator />
            <DropdownMenuCheckboxItem
              label="Show legend"
              checked={legend()}
              onCheckedChange={({ checked }) => legend.set(checked)}
            />
            <DropdownMenuItem label="Delete capture" variant="destructive" />
          </DropdownMenu>
          <Text class="text-xs text-muted-foreground">{`Chosen: ${chosen()}`}</Text>
        </Row>
      </Section>
    </View>
  );
}

// DataTable -------------------------------------------------------------------

const ROWS = 1_000_000;
const PAGE = 400;
const tableColumns: DataTableColumn[] = [
  { key: "index", title: "#", width: 90, align: "end", fixed: "left" },
  { key: "time", title: "Time", width: 140, align: "end", sortable: true },
  { key: "decoder", title: "Decoder", width: 110 },
  { key: "annotation", title: "Annotation", width: 200, grow: 1 },
  { key: "data", title: "Data", width: 90, align: "end" },
];

function row(i: number) {
  return {
    index: i,
    time: `${(i * 0.08).toFixed(2)} µs`,
    decoder: ["SPI", "I²C", "UART"][i % 3],
    annotation: ["Data write", "Address read", "Start", "Stop"][i % 4],
    data: `0x${(i % 256).toString(16).padStart(2, "0").toUpperCase()}`,
  };
}

function load(start: number) {
  const out = [];
  for (let i = start; i < Math.min(ROWS, start + PAGE); i++) out.push(row(i));
  return out;
}

function Tables() {
  const page = signal({ start: 0, rows: load(0) });
  const selected = signal<number | null>(null);
  return (
    <View class="gap-6">
      <Section title={`DataTable: ${ROWS.toLocaleString("en-US")} rows, paged`}>
        <DataTable
          accessibilityLabel="Protocol rows"
          columns={tableColumns}
          data={page().rows}
          dataStart={page().start}
          rowCount={ROWS}
          onVisibleRowsChange={({ range: { start, end } }) => {
            const held = page();
            if (start < held.start || end > held.start + held.rows.length) {
              const first = Math.max(0, start - PAGE / 4);
              page.set({ start: first, rows: load(first) });
            }
          }}
          onSelectionChange={({ selection }) => selected.set(selection?.row ?? null)}
          class="h-80"
        />
        <Text class="text-xs text-muted-foreground tabular-nums">
          {`Selected row: ${selected() ?? "none"} · held ${page().start}–${page().start + page().rows.length}`}
        </Text>
      </Section>
      <Section title="DataTable: empty">
        <DataTable accessibilityLabel="Empty rows" columns={tableColumns} data={[]} emptyText="No decoded rows yet" class="h-32" />
      </Section>
    </View>
  );
}

// Dock ------------------------------------------------------------------------

const panelTitles: Record<string, string> = {
  waveform: "Waveform",
  measure: "Measure",
  decoders: "Decoders",
  protocol: "Protocol",
  log: "Log",
};

function Docks() {
  const layout = signal<DockAreaLayout>({
    center: { type: "tabs", panels: ["waveform"] },
    right: { layout: { type: "tabs", panels: ["measure", "decoders"] }, size: 220 },
    bottom: { layout: { type: "tabs", panels: ["protocol", "log"] }, size: 140 },
  });
  return (
    <Section title="Dock">
      <View class="h-96 overflow-hidden rounded-lg border border-border">
        <Dock
          class="flex-1"
          layout={layout()}
          onLayoutChange={(e) => layout.set(e.layout)}
          title={(panel) => panelTitles[panel] ?? panel}
          panels={[{ id: "waveform", closable: false }]}
          renderPanel={(panel) => (
            <View class={panel.id === "waveform" ? "flex-1 items-center justify-center bg-wave-bg" : "flex-1 p-3"}>
              <Text class="text-sm text-muted-foreground">{`${panelTitles[panel.id]} panel`}</Text>
            </View>
          )}
        />
      </View>
    </Section>
  );
}

function Sidebars() {
  const active = signal<string | null>("device");
  const width = signal(220);
  return (
    <Section title="ActivityBar and Split (the sidebar)">
      <View class="h-72 flex-row overflow-hidden rounded-lg border border-border">
        <Split class="flex-1" handleLabel="Resize sidebar" onResize={(e) => width.set(e.sizes[e.sizes.length - 1] ?? 220)}>
          <SplitPanel minSize={160}>
            <View class="flex-1 items-center justify-center bg-wave-bg">
              <Text class="text-sm text-muted-foreground">Waveform</Text>
            </View>
          </SplitPanel>
          <SplitPanel fixed size={width()} minSize={160} maxSize={320} visible={active() !== null}>
            <View class="flex-1 p-3">
              <Text class="text-sm text-muted-foreground">{`${active() ?? ""} panel`}</Text>
            </View>
          </SplitPanel>
        </Split>
        <ActivityBar
          label="Gallery panels"
          items={[
            { id: "device", label: "Device", icon: "cpu" },
            { id: "trigger", label: "Trigger", icon: "flag-triangle-right" },
            { id: "measure", label: "Measure", icon: "ruler" },
            { id: "decoders", label: "Decoders", icon: "binary" },
            { id: "search", label: "Search", icon: "search" },
          ]}
          active={active()}
          onActiveChange={(id) => active.set(id)}
        />
      </View>
    </Section>
  );
}

// Overlays and feedback ---------------------------------------------------------

function Feedback() {
  const dialog = signal(false);
  const alert = signal(false);
  const result = signal("none");
  return (
    <View class="gap-6">
      <Section title="Dialogs">
        <Row label="Dialog">
          <Button label="Device options" variant="outline" onPress={() => dialog.set(true)} />
          <Dialog open={dialog()} onOpenChange={({ open }) => dialog.set(open)}>
            <DialogContent>
              <DialogHeader>
                <DialogTitle text="Device options" />
                <DialogDescription text="Channel thresholds apply to the next capture." />
              </DialogHeader>
              <NumberInput defaultValue={1.8} step={0.1} unit="V" accessibilityLabel="Threshold" />
              <DialogFooter>
                <Button label="Cancel" variant="outline" onPress={() => dialog.set(false)} />
                <Button label="Apply" onPress={() => { result.set("Applied"); dialog.set(false); }} />
              </DialogFooter>
            </DialogContent>
          </Dialog>
          <Button label="Delete capture" variant="destructive" onPress={() => alert.set(true)} />
          <AlertDialog open={alert()} onOpenChange={({ open }) => alert.set(open)}>
            <AlertDialogContent>
              <AlertDialogHeader>
                <AlertDialogTitle text="Delete this capture?" />
                <AlertDialogDescription text="Its 4 million samples and decoder results are removed." />
              </AlertDialogHeader>
              <AlertDialogFooter>
                <AlertDialogCancel label="Cancel" />
                <AlertDialogAction label="Delete" variant="destructive" onPress={() => result.set("Deleted")} />
              </AlertDialogFooter>
            </AlertDialogContent>
          </AlertDialog>
          <Text class="text-xs text-muted-foreground">{`Result: ${result()}`}</Text>
        </Row>
        <Row label="Popover">
          <Popover trigger={<DropdownMenuTrigger label="Trigger" variant="outline" size="sm" class="h-7 px-2.5" />}>
            <PopoverContent>
              <PopoverHeader>
                <PopoverTitle text="Trigger" />
                <PopoverDescription text="Rising edge on channel 0." />
              </PopoverHeader>
            </PopoverContent>
          </Popover>
        </Row>
        <Row label="Toast">
          <Button label="Show toast" variant="outline" onPress={() => toast.warning("Device is busy", { description: "Another app holds the device." })} />
        </Row>
      </Section>
      <Section title="Status">
        <Row label="Badge">
          <Badge label="Default" />
          <Badge label="Secondary" variant="secondary" />
          <Badge label="Outline" variant="outline" />
          <Badge label="Destructive" variant="destructive" />
        </Row>
        <Row label="Status text">
          <View class="flex-row items-center gap-1">
            <Icon name="circle-check" size="sm" class="text-success" />
            <Text class="text-sm text-success">Calibrated</Text>
          </View>
          <View class="flex-row items-center gap-1">
            <Icon name="triangle-alert" size="sm" class="text-warning" />
            <Text class="text-sm text-warning">Buffer almost full</Text>
          </View>
        </Row>
        <Row label="Keys">
          <Kbd key="⌘" accessibilityLabel="Command" />
          <Kbd key="R" />
        </Row>
        <Alert variant="destructive" icon="circle-alert">
          <AlertTitle title="No channels enabled" />
          <AlertDescription description="Enable at least one channel to capture." />
        </Alert>
        <Row label="Progress">
          <Progress value={62} accessibilityLabel="Capture progress" class="w-48" />
          <Spinner />
        </Row>
        <Row label="Skeleton">
          <Skeleton class="h-4 w-48" />
          <Skeleton class="h-4 w-24" />
        </Row>
        <Separator />
        <Empty>
          <EmptyHeader>
            <EmptyTitle title="No capture yet" />
            <EmptyDescription description="Connect a device and press Start." />
          </EmptyHeader>
        </Empty>
      </Section>
    </View>
  );
}

// The page --------------------------------------------------------------------

const sections: [string, string, () => JSX.Element][] = [
  ["foundations", "Foundations", Foundations],
  ["icons", "Icons", Icons],
  ["buttons", "Buttons", Buttons],
  ["inputs", "Inputs", Inputs],
  ["toolbar", "Toolbar", Toolbars],
  ["menus", "Menus", Menus],
  ["table", "DataTable", Tables],
  ["dock", "Dock", () => (
    <View class="gap-6">
      <Docks />
      <Sidebars />
    </View>
  )],
  ["feedback", "Feedback", Feedback],
];

export function Gallery() {
  const section = signal("foundations");
  const scheme = signal<"system" | "light" | "dark">("system");
  return (
    // NSH has no body text color: the root sets the one nsh-shadcn's
    // components inherit (outline and ghost buttons, toggles, empty states).
    <View class="flex-1 bg-background text-foreground">
      <View class="h-11 flex-row items-center gap-3 border-b border-border px-4">
        <Text role="header" class="text-base font-medium text-foreground">
          Gallery
        </Text>
        <Text class="text-xs text-muted-foreground">{`Showing ${colorScheme()}`}</Text>
        <View class="flex-1" />
        <ToggleGroup
          type="single"
          size="sm"
          variant="outline"
          spacing={0}
          value={[scheme()]}
          accessibilityLabel="Appearance"
          onValueChange={({ value }) => {
            const next = (value[0] ?? "system") as "system" | "light" | "dark";
            scheme.set(next);
            setColorScheme(next);
          }}
        >
          <ToggleGroupItem value="system" label="System" />
          <ToggleGroupItem value="light" label="Light" />
          <ToggleGroupItem value="dark" label="Dark" />
        </ToggleGroup>
      </View>
      <Tabs
        orientation="vertical"
        value={section()}
        onValueChange={({ value }) => section.set(value)}
        class="flex-1 flex-row"
      >
        <TabsList accessibilityLabel="Sections" class="m-2 w-40 self-start">
          <Each of={sections} key={(s) => s[0]}>
            {(s) => <TabsTrigger value={s()[0]} label={s()[1]} />}
          </Each>
        </TabsList>
        <Each of={sections} key={(s) => s[0]}>
          {(s) => (
            <TabsContent value={s()[0]} class="flex-1">
              <Scroll class="flex-1" contentClass="gap-6 p-6">
                {s()[2]()}
              </Scroll>
            </TabsContent>
          )}
        </Each>
      </Tabs>
      <Toaster />
    </View>
  );
}
