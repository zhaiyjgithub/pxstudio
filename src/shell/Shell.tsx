// The shell of the window: title bar, toolbar, then the dock (the waveform,
// the lists below it), the sidebar and the activity bar that chooses the
// sidebar's panel, and the status bar. State of the window (dock layout,
// hidden lists, sidebar, appearance) is kept in `Storage`; state of the
// capture is the core's.
import { cleanup, effect, resource, signal, View } from "nsh";
import { Menu } from "nsh/desktop";
import {
  ActivityBar,
  Dock,
  type DockAreaLayout,
  type DockAreaRef,
  Split,
  SplitPanel,
  Toaster,
  Toolbar,
  toast,
  type ToolbarAction,
} from "../ui";
import { t } from "../i18n";
import { loadLanguage } from "../i18n/language";
import { CaptureButtons } from "../features/capture/CaptureButtons";
import { CaptureControls } from "../features/capture/CaptureControls";
import { QuitGuard } from "../features/capture/QuitGuard";
import { FilesHost } from "../features/files/FilesHost";
import { AboutHost } from "../features/about/AboutHost";
import { logOf } from "../features/log/log";
import { SettingsHost } from "../features/settings/SettingsHost";
import { createCore, type Core } from "../store/core";
import {
  type Appearance,
  loadPrefs,
  resetLayout,
  saveAppearance,
  saveHidden,
  saveLayout,
  saveSidebar,
  type Prefs,
} from "../store/prefs";
import { bindCommandKeys, type Command, createCommands, describe, type ShellActions, shortcutLabel } from "./commands";
import { buildMenu } from "./menu";
import {
  defaultLayout,
  dockPanelIds,
  Placeholder,
  sidebarSpecs,
  sidebarWidth,
  specOf,
  titleOf,
} from "./panels";
import { Sidebar } from "./Sidebar";
import { StatusBar } from "./StatusBar";
import { ShellTitleBar } from "./TitleBar";
const toolbarAction = (c: Command): ToolbarAction => ({
  id: c.id,
  label: c.label,
  hint: c.hint ? describe(c) : undefined,
  icon: c.icon!,
  shortcut: shortcutLabel(c.shortcut),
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
const firstSidebar = sidebarSpecs[0].id;
function ShellBody(props: { core: Core; prefs: Prefs }) {
  const core = props.core;
  const layout = signal<DockAreaLayout>(props.prefs.layout ?? defaultLayout());
  const hidden = signal<string[]>(props.prefs.hidden);
  const appearance = signal<Appearance>(props.prefs.appearance);
  const sidePanel = signal<string | null>(props.prefs.sidebar.active);
  const sideWidth = signal(props.prefs.sidebar.width);
  // The panel Mod+B brings back after hiding the sidebar.
  let lastSide = props.prefs.sidebar.active ?? firstSidebar;
  let dock: DockAreaRef | undefined;
  const persistSidebar = () => saveSidebar({ active: sidePanel(), width: sideWidth() });
  const showSidebar = (id: string | null) => {
    if (id) lastSide = id;
    sidePanel.set(id);
    persistSidebar();
  };
  const actions: ShellActions = {
    panelVisible: (id) => !hidden().includes(id),
    togglePanel: (id) => {
      const showing = hidden().includes(id);
      hidden.set(showing ? hidden().filter((h) => h !== id) : [...hidden(), id]);
      saveHidden(hidden());
      if (showing) {
        dock?.setDockOpen("bottom", true);
        dock?.selectPanel(id);
      }
    },
    showPanel: (id) => {
      if (hidden().includes(id)) {
        hidden.set(hidden().filter((h) => h !== id));
        saveHidden(hidden());
      }
      dock?.setDockOpen("bottom", true);
      dock?.selectPanel(id);
    },
    listsOpen: () => layout().bottom?.open !== false,
    toggleLists: () => dock?.toggleDock("bottom"),
    sidebarPanel: sidePanel,
    showSidebar,
    toggleSidebar: () => showSidebar(sidePanel() ? null : lastSide),
    resetLayout: () => {
      hidden.set([]);
      layout.set(defaultLayout());
      sideWidth.set(sidebarWidth.initial);
      lastSide = firstSidebar;
      sidePanel.set(firstSidebar);
      resetLayout();
    },
    appearance,
    setAppearance: (a) => {
      appearance.set(a);
      saveAppearance(a);
    },
  };
  const commands = createCommands(core, actions);
  // The keys the menu does not carry (bare keys, F-keys of unlisted commands, extra keys).
  bindCommandKeys(commands);
  // The application menu follows the state it shows (labels, checks, disabled).
  effect(() => {
    Menu.setApplicationMenu(buildMenu(commands, actions));
  });
  cleanup(() => Menu.setApplicationMenu(null));
  showMessages(core);
  // The log keeps the messages from now on, shown or not.
  logOf(core);
  return (
    <View class="flex-1">
      <ShellTitleBar core={core} commands={commands} />
      <Toolbar
        label={t("toolbar.capture")}
        class="h-10 shrink-0 border-b border-border px-2"
        groups={[
          // The eye and the sampling settings first, then the buttons that run with them (NOTES.md in features/capture).
          { id: "sampling", label: t("toolbar.sampling"), content: () => <CaptureControls core={core} /> },
          {
            id: "capture",
            label: t("toolbar.capture"),
            content: () => <CaptureButtons core={core} toggle={commands["capture.toggle"]} instant={commands["capture.instant"]} />,
          },
          {
            // PXTOOL's FileBar; the first group to collapse into More.
            id: "file",
            label: t("menu.file"),
            priority: 0,
            actions: ["file.open", "file.save", "file.export"].map((id) => toolbarAction(commands[id])),
          },
          {
            id: "view",
            label: t("menu.view"),
            priority: 1,
            actions: ["view.zoomOut", "view.zoomIn", "view.fit"].map((id) => toolbarAction(commands[id])),
          },
        ]}
      />
      <View class="flex-1 flex-row">
        <Split
          class="flex-1"
          handleLabel={t("shell.resizeSidebar")}
          onResize={(e) => {
            // The sidebar is the last visible panel.
            const w = e.sizes[e.sizes.length - 1];
            if (sidePanel() && e.sizes.length > 1 && w !== undefined) {
              sideWidth.set(w);
              persistSidebar();
            }
          }}
        >
          <SplitPanel minSize={320}>
            <Dock
              class="flex-1"
              testID="dock"
              ref={(r) => (dock = r)}
              layout={layout()}
              onLayoutChange={(e) => {
                layout.set(e.layout);
                saveLayout(e.layout);
              }}
              panels={dockPanelIds.map((id) => ({
                id,
                closable: false,
                zoomable: id !== "waveform",
                visible: !hidden().includes(id),
              }))}
              title={titleOf}
              renderPanel={(panel) => (
                <View class="flex-1">
                  {specOf(panel.id)?.render?.(core) ?? <Placeholder title={titleOf(panel.id)} />}
                </View>
              )}
            />
          </SplitPanel>
          <SplitPanel
            fixed
            size={sideWidth()}
            minSize={sidebarWidth.min}
            maxSize={sidebarWidth.max}
            visible={sidePanel() !== null}
          >
            <If when={sidePanel()}>{(id) => <Sidebar core={core} panel={id()} />}</If>
          </SplitPanel>
        </Split>
        <ActivityBar
          label={t("shell.sidebarPanels")}
          testID="activity-bar"
          items={sidebarSpecs.map((p) => ({
            id: p.id,
            label: p.title,
            icon: p.icon!,
            shortcut: shortcutLabel(commands[`sidebar.${p.id}`].shortcut),
          }))}
          active={sidePanel()}
          onActiveChange={showSidebar}
        />
      </View>
      <StatusBar core={core} />
      {/* The dialogs the Settings and About commands show. */}
      <SettingsHost core={core} commands={commands} shell={actions} />
      <AboutHost core={core} />
    </View>
  );
}
export function Shell() {
  const core = createCore();
  const prefs = resource(async () => {
    await loadLanguage();
    return loadPrefs(dockPanelIds, {
      ids: sidebarSpecs.map((p) => p.id),
      initial: { active: firstSidebar, width: sidebarWidth.initial },
      min: sidebarWidth.min,
      max: sidebarWidth.max,
    });
  });
  return (
    <View class="flex-1 bg-background text-foreground">
      <If when={prefs()}>{(p) => <ShellBody core={core} prefs={p()} />}</If>
      <Toaster />
      {/* The Open, Save and Export dialogs and the progress card the File commands show. */}
      <FilesHost core={core} />
      {/* "Save captured data?" before quitting and before switching device (PXTOOL asks at both). */}
      <QuitGuard core={core} />
    </View>
  );
}
