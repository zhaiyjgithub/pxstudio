// The Decoders panel (sidebar): add a decoder from the core's list, set its
// channels and options, see its state, remove it. A decoder is set up in an
// inline card, never a modal; a required channel left empty is a state of
// the decoder shown on its card.
import { resource, signal, Text, View } from "nsh";
import { type DecoderInfo, Decoders, type DecoderState } from "pxstudio-core";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  Badge,
  Button,
  Command,
  DropdownMenuTrigger,
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
  Icon,
  IconButton,
  Popover,
  PopoverContent,
  Progress,
  ScrollArea,
} from "../../ui";
import { t } from "../../i18n";
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import { DecoderEditor } from "./DecoderEditor";
import { listedDecoder } from "./selection";
import {
  complete,
  type Draft,
  draftOf,
  formatSample,
  initialDraft,
  missingRequired,
  plain,
  readsLogic,
  stackParents,
  toSpec,
  total,
} from "./spec";
function stateBadge(d: DecoderState) {
  if (d.error) return { label: t("decoder.error"), variant: "destructive" as const };
  if (d.missingChannels) return { label: t("decoder.needsChannel"), variant: "outline" as const };
  if (d.running) return { label: t("decoder.decodingPercent", { percent: Math.round(d.progress * 100) }), variant: "secondary" as const };
  const n = total(d.rows);
  return { label: t(n === 1 ? "decoder.annotationOne" : "decoder.annotationMany", { count: n }), variant: "secondary" as const };
}
function DecoderCard(props: { core: Core; state: DecoderState; info: DecoderInfo | undefined }) {
  const core = props.core;
  const id = () => props.state.instanceId;
  const scope = () => `decoder:${id()}`;
  const open = signal(false);
  const draft = signal<Draft | null>(null);
  const editing = () => open() || props.state.missingChannels;
  const toggle = () => {
    if (!props.info) return;
    if (!open()) draft.set(draftOf(props.info, props.state, core.traces()));
    else draft.set(null);
    open.set(!open());
  };
  // What the editor shows: the edit in progress, else what the decoder runs with. A decoder from a session file
  // arrives with its saved values, and with a channel missing its editor opens at once.
  const current = () => draft() ?? (props.info ? draftOf(props.info, props.state, core.traces()) : null);
  const apply = () => {
    const info = props.info;
    const session = core.session();
    const next = current();
    if (!info || !session || !next) return;
    act(session.updateDecoder(id(), toSpec(info, next, props.state.name)));
    draft.set(null);
    open.set(false);
  };
  // The first two cursors, in sample order.
  const cursors = () => (core.viewState()?.cursors ?? []).slice(0, 2).map((c) => c.sample).sort((a, b) => a - b);
  const rate = () => core.capture()?.sampleRate ?? 0;
  const decodeBetween = () => {
    const [from, to] = cursors();
    if (from === undefined || to === undefined) return;
    act(core.session()?.setDecodeRange(id(), from, to));
  };
  const remove = () => {
    const old = id();
    act(
      core.session()?.removeDecoder(old).then(() => {
        if (listedDecoder() === old) listedDecoder.set(null);
      }),
    );
  };
  return (
    <View class="gap-2 rounded-md border border-border p-2" testID={scope()} accessibilityLabel={plain(props.state.name)}>
      <View class="h-7 flex-row items-center gap-1">
        <Text class="flex-1 text-sm font-medium line-clamp-1">{plain(props.state.name)}</Text>
        <Badge testID={`${scope()}:state`} label={stateBadge(props.state).label} variant={stateBadge(props.state).variant} />
        <IconButton
          icon="sliders-horizontal"
          label={t("decoder.settingsOf", { name: plain(props.state.name) })}
          size="sm"
          disabled={!props.info}
          onPress={toggle}
        />
        <IconButton icon="trash-2" label={t("decoder.remove", { name: plain(props.state.name) })} size="sm" onPress={remove} />
      </View>
      <If when={props.state.running}>
        <Progress value={props.state.progress * 100} accessibilityLabel={t("decoder.decoding", { name: plain(props.state.name) })} />
      </If>
      <If when={props.state.error}>
        {(error) => (
          <View class="flex-row items-start gap-1.5" testID={`${scope()}:error`}>
            <Icon name="circle-alert" size="sm" class="text-destructive" />
            <Text class="flex-1 text-xs text-destructive">{error()}</Text>
          </View>
        )}
      </If>
      <If when={props.state.missingChannels && !open()}>
        <Text class="text-xs text-warning" testID={`${scope()}:missing`}>{t("decoder.missing")}</Text>
      </If>
      <If when={props.state.stack.length > 0}>
        <View class="gap-0.5" testID={`${scope()}:stack`} accessibilityLabel={t("decoder.stackLayers", { name: plain(props.state.name) })}>
          <Each of={props.state.stack} key={(layer, i) => `${i}:${layer.decoderId}`}>
            {(layer, i) => (
              <View class="h-7 flex-row items-center gap-1 pl-2" testID={`${scope()}:stack:${i()}`}>
                <Icon name="chevron-right" size="sm" class="text-muted-foreground" />
                <Text class="flex-1 text-xs line-clamp-1">{plain(layer().name)}</Text>
                <IconButton
                  icon="x"
                  label={t("decoder.removeLayer", { name: plain(layer().name), parent: plain(props.state.name) })}
                  size="sm"
                  onPress={() => act(core.session()?.removeStackedDecoder(id(), i()))}
                />
              </View>
            )}
          </Each>
        </View>
      </If>
      <View class="flex-row flex-wrap items-center gap-1" testID={`${scope()}:range`}>
        <Button
          label={t("decoder.rangeCursors")}
          accessibilityLabel={cursors().length >= 2 ? undefined : t("decoder.rangeCursorsWhy")}
          testID={`${scope()}:range-cursors`}
          variant="outline"
          size="sm"
          icon="ruler"
          disabled={cursors().length < 2 || props.state.missingChannels}
          onPress={decodeBetween}
        />
        <If when={props.state.range}>
          {(range) => (
            <View class="flex-row items-center gap-1">
              <Text class="text-xs tabular-nums text-muted-foreground" testID={`${scope()}:range-shown`}>
                {t("decoder.rangeShown", {
                  from: formatSample(range().start, rate()),
                  to: formatSample(range().end, rate()),
                })}
              </Text>
              <Button
                label={t("decoder.rangeWhole")}
                testID={`${scope()}:range-whole`}
                variant="ghost"
                size="sm"
                onPress={() => act(core.session()?.setDecodeRange(id(), null, null))}
              />
            </View>
          )}
        </If>
      </View>
      <If when={editing() ? props.info : undefined}>
        {(info) => (
          <View class="gap-3">
            <DecoderEditor
              info={info()}
              traces={core.traces()}
              scope={`${scope()}:edit`}
              draft={current()!}
              onChange={(d) => {
                draft.set(d);
                if (!open() && props.state.missingChannels) open.set(true);
              }}
            />
            <View class="flex-row justify-end gap-2">
              <If when={open()}>
                <Button
                  label={t("common.cancel")}
                  variant="ghost"
                  onPress={() => {
                    draft.set(null);
                    open.set(false);
                  }}
                />
              </If>
              <Button
                label={t("decoder.apply")}
                testID={`${scope()}:apply`}
                disabled={missingRequired(info(), current()!).length > 0}
                onPress={apply}
              />
            </View>
          </View>
        )}
      </If>
    </View>
  );
}
function NewDecoder(props: { core: Core; info: DecoderInfo; infos: readonly DecoderInfo[]; onDone: () => void }) {
  const core = props.core;
  const draft = signal<Draft>(initialDraft(props.info, core.traces()));
  // A decoder that reads another's output is stacked on one of the session's decoders.
  const parents = () =>
    readsLogic(props.info)
      ? undefined
      : stackParents(props.info, core.decoders(), props.infos).map((d) => ({ value: d.instanceId, title: plain(d.name) }));
  const add = () => {
    const session = core.session();
    if (!session) return;
    const spec = toSpec(props.info, draft());
    act(session.addDecoder(spec).then((id) => listedDecoder.set(id)));
    props.onDone();
  };
  return (
    <View class="gap-3 rounded-md border border-ring p-2" testID="decoder:new" accessibilityLabel={t("decoder.newOf", { name: props.info.name })}>
      <View class="h-7 flex-row items-center">
        <Text class="text-sm font-medium">{plain(props.info.name)}</Text>
        <Text class="flex-1 text-xs text-muted-foreground line-clamp-1">{plain(props.info.longName)}</Text>
      </View>
      <DecoderEditor
        info={props.info}
        traces={core.traces()}
        scope="decoder:new"
        draft={draft()}
        onChange={draft.set}
        stackParents={parents()}
      />
      <View class="flex-row justify-end gap-2">
        <Button label={t("common.cancel")} variant="ghost" testID="decoder:new:cancel" onPress={props.onDone} />
        <Button
          label={t("decoder.add")}
          testID="decoder:new:add"
          disabled={!complete(props.info, draft())}
          onPress={add}
        />
      </View>
    </View>
  );
}
export function DecodersPanel(props: { core: Core }) {
  const core = props.core;
  const list = resource(async () => Decoders.list());
  const popup = signal(false);
  const drafting = signal<DecoderInfo | null>(null);
  const confirmAll = signal(false);
  const removeAll = () => {
    const session = core.session();
    const ids = core.decoders().map((d) => d.instanceId);
    listedDecoder.set(null);
    act(Promise.all(ids.map((id) => session?.removeDecoder(id))));
  };
  const items = () =>
    (list() ?? [])
      .map((d) => ({ id: d.id, label: plain(d.name), keywords: [plain(d.longName), d.id] }))
      .sort((a, b) => a.label.localeCompare(b.label));
  const infoOf = (id: string) => list()?.find((d) => d.id === id);
  return (
    <View class="flex-1">
      <View class="shrink-0 flex-row items-center gap-2 border-b border-border px-3 py-2">
        <Popover
          open={popup()}
          onOpenChange={({ open }) => popup.set(open)}
          align="start"
          trigger={
            <DropdownMenuTrigger
              variant="outline"
              size="sm"
              accessibilityLabel={t("decoder.addDecoder")}
              testID="decoder:add"
              role="button"
              class="h-7 px-2.5"
            >
              <Icon name="plus" size="sm" />
              <Text class="text-sm">{t("decoder.addDecoder")}</Text>
            </DropdownMenuTrigger>
          }
        >
          <PopoverContent class="w-72 p-0">
            <Command
              autoFocus
              accessibilityLabel={t("decoder.list")}
              placeholder={t("decoder.search")}
              empty={t("decoder.noMatch")}
              items={items()}
              onSelect={({ id }) => {
                popup.set(false);
                drafting.set(infoOf(id) ?? null);
              }}
            />
          </PopoverContent>
        </Popover>
        <Text class="flex-1 text-right text-xs tabular-nums text-muted-foreground">
          {t("decoder.added", { count: core.decoders().length })}
        </Text>
        <IconButton
          icon="trash-2"
          label={t("decoder.removeAll")}
          size="sm"
          testID="decoder:remove-all"
          disabled={core.decoders().length === 0}
          onPress={() => confirmAll.set(true)}
        />
        <AlertDialog open={confirmAll()} onOpenChange={({ open }) => confirmAll.set(open)}>
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle text={t("decoder.removeAllTitle")} />
              <AlertDialogDescription text={t("decoder.removeAllDescription", { count: core.decoders().length })} />
            </AlertDialogHeader>
            <AlertDialogFooter>
              <AlertDialogCancel label={t("common.cancel")} />
              <AlertDialogAction label={t("decoder.removeAll")} variant="destructive" onPress={removeAll} />
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>
      </View>
      <ScrollArea class="flex-1">
        <View class="gap-2 p-3">
          <If when={drafting()}>
            {(info) => <NewDecoder core={core} info={info()} infos={list() ?? []} onDone={() => drafting.set(null)} />}
          </If>
          <Each of={core.decoders()} key={(d) => d.instanceId}>
            {(d) => <DecoderCard core={core} state={d()} info={infoOf(d().decoderId)} />}
          </Each>
          <If when={core.decoders().length === 0 && !drafting()}>
            <Empty>
              <EmptyHeader>
                <EmptyTitle title={t("decoder.none")} />
                <EmptyDescription description={t("decoder.noneHelp")} />
              </EmptyHeader>
            </Empty>
          </If>
        </View>
      </ScrollArea>
    </View>
  );
}
