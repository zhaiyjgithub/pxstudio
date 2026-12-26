// The core's state as the shell reads it. State lives in Rust (`ext/pxstudio-core`):
// each accessor here follows a signal the core's pump keeps current, and
// the app changes state only by calling `Session` methods. `createCore` is
// called once, by the shell, while it renders.
import { type Accessor, computed, resource } from "nsh";
import { t } from "../i18n";
import { toast } from "../ui";
import { act } from "./act";
import {
  App,
  type CaptureStatus,
  type ChannelConfig,
  type CurrentDevice,
  type DecoderState,
  type DeviceInfo,
  type FunctionState,
  type DeviceOption,
  type DsoMeasurement,
  type GlitchFilterState,
  type LogLine,
  type Message,
  type SampleConfig,
  type Session,
  type SessionInfo,
  type TraceInfo,
  type TriggerState,
  type ViewState,
} from "pxstudio-core";
export interface Core {
  /** The active session (the one the accessors below read), once the core has started. */
  session: Accessor<Session | undefined>;
  /** The app's sessions in tab order; exactly one is active. */
  sessions: Accessor<SessionInfo[]>;
  /** The active session's id; `undefined` until the core has started. */
  activeSessionId: Accessor<number | undefined>;
  /** Creates a session on the demo device and shows it. */
  newSession: () => void;
  /** Shows session `id`; the one that leaves stops its capture. */
  activateSession: (id: number) => void;
  /** Closes session `id`; the last one stays. Does not ask about unsaved data: `filesOf(core).requestCloseSession` does. */
  closeSession: (id: number) => void;
  /** Shows the session before the active one (the last after the first). */
  prevSession: () => void;
  /** Shows the session after the active one (the first after the last). */
  nextSession: () => void;
  /** Opens a data file in a session of its own; rejects, creating nothing, when it cannot be read. */
  openFileInNewTab: (path: string) => Promise<Session>;
  devices: Accessor<DeviceInfo[]>;
  device: Accessor<CurrentDevice | null | undefined>;
  messages: Accessor<Message[]>;
  /** The core's log: the records the log file gets, oldest first (the newest 2000). */
  logLines: Accessor<LogLine[]>;
  capture: Accessor<CaptureStatus | undefined>;
  sampleConfig: Accessor<SampleConfig | undefined>;
  traces: Accessor<TraceInfo[]>;
  viewState: Accessor<ViewState | undefined>;
  decoders: Accessor<DecoderState[]>;
  /** The trigger settings and what the device allows. */
  trigger: Accessor<TriggerState | undefined>;
  /** The glitch filter and signal invert: the settings per logic channel and whether they are in the data. */
  glitchFilter: Accessor<GlitchFilterState | undefined>;
  /** The settings the device's driver lists, each with its kind and value. */
  deviceOptions: Accessor<DeviceOption[]>;
  /** The vertical settings of each oscilloscope or analog channel; empty in logic mode. */
  channelConfigs: Accessor<ChannelConfig[]>;
  /** The oscilloscope's automatic measurements, per channel; empty outside DSO mode. */
  dsoMeasurements: Accessor<DsoMeasurement[]>;
  /** Math, FFT and the XY plot: whether each is available and on, and its settings. */
  functions: Accessor<FunctionState | undefined>;
  /** A capture is starting, recording or stopping. */
  running: Accessor<boolean>;
  /** Starts a capture, or stops the running one. */
  toggleCapture: () => void;
  /** Opens device `id` (from `devices`) in the session. */
  openDevice: (id: string) => void;
}
export function createCore(): Core {
  const devices = resource(() => App.devices());
  const device = resource(() => App.device());
  const messages = resource(() => App.messages());
  const logLines = resource(() => App.logLines());
  const session = resource(() => App.session());
  const sessions = resource(() => App.sessions());
  const live = <T,>(read: (s: Session) => Promise<Accessor<T>>) =>
    resource(async () => read(await App.session()));
  const capture = live((s) => s.capture());
  const sampleConfig = live((s) => s.sampleConfig());
  const traces = live((s) => s.traces());
  const viewState = live((s) => s.viewState());
  const decoders = live((s) => s.decoders());
  const trigger = live((s) => s.trigger());
  const glitchFilter = live((s) => s.glitchFilter());
  const deviceOptions = live((s) => s.deviceOptions());
  const channelConfigs = live((s) => s.channelConfigs());
  const dsoMeasurements = live((s) => s.dsoMeasurements());
  const functions = live((s) => s.functions());
  const running = computed(() => {
    const state = capture()?.()?.state;
    return state === "starting" || state === "recording" || state === "stopping";
  });
  const sessionList = (): SessionInfo[] => sessions()?.() ?? [];
  const activeSessionId = () => sessionList().find((s) => s.active)?.id;
  const activate = (id: number) => {
    if (id !== activeSessionId()) act(App.activateSession(id));
  };
  const step = (by: number) => {
    const list = sessionList();
    const at = list.findIndex((s) => s.active);
    if (list.length < 2 || at < 0) return;
    activate(list[(at + by + list.length) % list.length].id);
  };
  return {
    session: () => session(),
    sessions: sessionList,
    activeSessionId,
    newSession: () => act(App.createSession()),
    activateSession: activate,
    closeSession: (id) => {
      if (sessionList().length > 1) act(App.closeSession(id));
    },
    prevSession: () => step(-1),
    nextSession: () => step(1),
    openFileInNewTab: (path) => App.openFileInNewTab(path),
    devices: () => devices()?.() ?? [],
    device: () => device()?.(),
    messages: () => messages()?.() ?? [],
    logLines: () => logLines()?.() ?? [],
    capture: () => capture()?.(),
    sampleConfig: () => sampleConfig()?.(),
    traces: () => traces()?.() ?? [],
    viewState: () => viewState()?.(),
    decoders: () => decoders()?.() ?? [],
    trigger: () => trigger()?.(),
    glitchFilter: () => glitchFilter()?.(),
    deviceOptions: () => deviceOptions()?.() ?? [],
    channelConfigs: () => channelConfigs()?.() ?? [],
    dsoMeasurements: () => dsoMeasurements()?.() ?? [],
    functions: () => functions()?.(),
    running,
    toggleCapture: () => {
      const s = session();
      if (!s) return;
      if (running()) return act(s.stop());
      // Said here rather than by the core's generic refusal.
      if (!(traces()?.() ?? []).some((t) => t.enabled)) {
        toast.error(t("capture.noChannels"), { description: t("capture.noChannelsHelp") });
        return;
      }
      act(s.start());
    },
    openDevice: (id) => void App.openDevice(id),
  };
}
