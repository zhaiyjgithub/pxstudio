// The shell of the window: title bar, toolbar, the dock (the waveform in the
// middle, panels at the side and below) and the status bar. State of the
// window (layout, hidden panels, appearance) is kept in `Storage`; state of
// the capture is the core's.
import { cleanup, effect, keymap, resource, signal, View } from "nsh";
import { Menu } from "nsh/desktop";
import { Dock, type DockAreaLayout, type DockAreaRef, Toaster, Toolbar, toast, type ToolbarAction } from "../ui";
import { WaveformPanel } from "../features/waveform/WaveformPanel";
import { createCore, type Core } from "../store/core";
import {
  type Appearance,
  loadPrefs,
  resetLayout,
  saveAppearance,
  saveHidden,
  saveLayout,
  type Prefs,
} from "../store/prefs";
import { type Command, createCommands, type ShellActions } from "./commands";
import { buildMenu } from "./menu";
import { defaultLayout, panelIds, Placeholder, panelSpecs, titleOf } from "./panels";
import { StatusBar } from "./StatusBar";
import { ShellTitleBar } from "./TitleBar";
const label = (shortcut?: string) => {
  if (!shortcut) return undefined;
  try {
    return keymap.label(shortcut);
  } catch {
    return undefined;
  }
};
const toolbarAction = (c: Command): ToolbarAction => ({
  id: c.id,
  label: c.label,
  icon: c.icon!,
  shortcut: label(c.shortcut),
  disabled: !(c.enabled?.() ?? true),
  onPress: c.run,
});
/** Shows the core's messages as toasts (the core never opens a modal). */
function showMessages(core: Core) {
  let seen = 0;
  effect(() => {
    const fresh = core.messages().filter((m) => m.id > seen);
    if (fresh.length === 0) return;
    seen = fresh[fresh.length - 1].id;
    for (const m of fresh.slice(-3)) {
      if (m.level === "error") toast.error(m.text);
      else if (m.level === "warning") toast.warning(m.text);
      else toast.info(m.text);
    }
  });
}
function ShellBody(props: { core: Core; prefs: Prefs }) {
  const core = props.core;
  const layout = signal<DockAreaLayout>(props.prefs.layout ?? defaultLayout());
  const hidden = signal<string[]>(props.prefs.hidden);
  const appearance = signal<Appearance>(props.prefs.appearance);
  let dock: DockAreaRef | undefined;
  const placement = (id: string) => panelSpecs.find((p) => p.id === id)?.placement ?? "center";
  const actions: ShellActions = {
    panelVisible: (id) => !hidden().includes(id),
    togglePanel: (id) => {
      const showing = hidden().includes(id);
      hidden.set(showing ? hidden().filter((h) => h !== id) : [...hidden(), id]);
      saveHidden(hidden());
      if (showing) {
        const where = placement(id);
        if (where !== "center") dock?.setDockOpen(where, true);
        dock?.selectPanel(id);
      }
    },
    dockOpen: (side) => layout()[side]?.open !== false,
    toggleDock: (side) => dock?.toggleDock(side),
    resetLayout: () => {
      hidden.set([]);
      layout.set(defaultLayout());
      resetLayout();
    },
    appearance,
    setAppearance: (a) => {
      appearance.set(a);
      saveAppearance(a);
    },
  };
  const commands = createCommands(core, actions);
  // The application menu follows the state it shows (labels, checks, disabled).
  effect(() => {
    Menu.setApplicationMenu(buildMenu(commands, actions));
  });
  cleanup(() => Menu.setApplicationMenu(null));
  showMessages(core);
  return (
    <View class="flex-1">
      <ShellTitleBar core={core} commands={commands} />
      <Toolbar
        label="Capture"
        class="h-10 shrink-0 border-b border-border px-2"
        groups={[
          { id: "capture", label: "Capture", priority: 3, actions: [toolbarAction(commands["capture.toggle"])] },
          {
            id: "view",
            label: "View",
            priority: 1,
            actions: ["view.zoomOut", "view.zoomIn", "view.fit"].map((id) => toolbarAction(commands[id])),
          },
        ]}
      />
      <Dock
        class="flex-1"
        testID="dock"
        ref={(r) => (dock = r)}
        layout={layout()}
        onLayoutChange={(e) => {
          layout.set(e.layout);
          saveLayout(e.layout);
        }}
        panels={panelIds.map((id) => ({ id, closable: false, zoomable: id !== "waveform", visible: !hidden().includes(id) }))}
        title={titleOf}
        renderPanel={(panel) => (
          <View class="flex-1">
            {panel.id === "waveform" ? <WaveformPanel core={core} /> : <Placeholder title={titleOf(panel.id)} />}
          </View>
        )}
      />
      <StatusBar core={core} />
    </View>
  );
}
export function Shell() {
  const core = createCore();
  const prefs = resource(() => loadPrefs(panelIds));
  return (
    <View class="flex-1 bg-background text-foreground">
      <If when={prefs()}>{(p) => <ShellBody core={core} prefs={p()} />}</If>
      <Toaster />
    </View>
  );
}
