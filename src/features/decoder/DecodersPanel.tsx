// The Decoders panel (sidebar): add a decoder from the core's list, set its
// channels and options, see its state, remove it. A decoder is set up in an
// inline card, never a modal; a required channel left empty is a state of
// the decoder shown on its card.
import { resource, signal, Text, View } from "nsh";
import { type DecoderInfo, Decoders, type DecoderState } from "pxstudio-core";
import {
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
import { act } from "../../store/act";
import type { Core } from "../../store/core";
import { DecoderEditor } from "./DecoderEditor";
import { listedDecoder } from "./selection";
import { type Draft, initialDraft, missingRequired, plain, toSpec, total } from "./spec";
/** What each decoder was last set up with. The core does not report it back (DESIGN.md, Decoders open points). */
const applied = new Map<string, Draft>();
function stateBadge(d: DecoderState) {
  if (d.error) return { label: "Error", variant: "destructive" as const };
  if (d.missingChannels) return { label: "Needs channel", variant: "outline" as const };
  if (d.running) return { label: `Decoding ${Math.round(d.progress * 100)}%`, variant: "secondary" as const };
  const n = total(d.rows);
  return { label: `${n} annotation${n === 1 ? "" : "s"}`, variant: "secondary" as const };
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
    if (!open()) draft.set(applied.get(id()) ?? initialDraft(props.info, core.traces()));
    open.set(!open());
  };
  // A decoder from a session file arrives with a channel missing: its editor opens at once.
  const current = () => draft() ?? (props.info ? (applied.get(id()) ?? initialDraft(props.info, core.traces())) : null);
  const apply = () => {
    const info = props.info;
    const session = core.session();
    const next = current();
    if (!info || !session || !next) return;
    const old = id();
    act(
      (async () => {
        await session.removeDecoder(old);
        applied.delete(old);
        const added = await session.addDecoder(toSpec(info, next, props.state.name));
        applied.set(added, next);
        if (listedDecoder() === old) listedDecoder.set(added);
      })(),
    );
    open.set(false);
  };
  const remove = () => {
    const old = id();
    act(
      core.session()?.removeDecoder(old).then(() => {
        applied.delete(old);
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
          label={`Settings of ${plain(props.state.name)}`}
          size="sm"
          disabled={!props.info}
          onPress={toggle}
        />
        <IconButton icon="trash-2" label={`Remove ${plain(props.state.name)}`} size="sm" onPress={remove} />
      </View>
      <If when={props.state.running}>
        <Progress value={props.state.progress * 100} accessibilityLabel={`Decoding ${plain(props.state.name)}`} />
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
        <Text class="text-xs text-warning" testID={`${scope()}:missing`}>
          A required channel is not assigned, so it does not decode.
        </Text>
      </If>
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
                <Button label="Cancel" variant="ghost" onPress={() => open.set(false)} />
              </If>
              <Button
                label="Apply"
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
function NewDecoder(props: { core: Core; info: DecoderInfo; onDone: () => void }) {
  const core = props.core;
  const draft = signal<Draft>(initialDraft(props.info, core.traces()));
  const add = () => {
    const session = core.session();
    if (!session) return;
    const spec = toSpec(props.info, draft());
    const chosen = draft();
    act(
      session.addDecoder(spec).then((id) => {
        applied.set(id, chosen);
        listedDecoder.set(id);
      }),
    );
    props.onDone();
  };
  return (
    <View class="gap-3 rounded-md border border-ring p-2" testID="decoder:new" accessibilityLabel={`New ${props.info.name} decoder`}>
      <View class="h-7 flex-row items-center">
        <Text class="text-sm font-medium">{plain(props.info.name)}</Text>
        <Text class="flex-1 text-xs text-muted-foreground line-clamp-1">{plain(props.info.longName)}</Text>
      </View>
      <DecoderEditor info={props.info} traces={core.traces()} scope="decoder:new" draft={draft()} onChange={draft.set} />
      <View class="flex-row justify-end gap-2">
        <Button label="Cancel" variant="ghost" testID="decoder:new:cancel" onPress={props.onDone} />
        <Button
          label="Add"
          testID="decoder:new:add"
          disabled={missingRequired(props.info, draft()).length > 0}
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
              accessibilityLabel="Add decoder"
              testID="decoder:add"
              role="button"
              class="h-7 px-2.5"
            >
              <Icon name="plus" size="sm" />
              <Text class="text-sm">Add decoder</Text>
            </DropdownMenuTrigger>
          }
        >
          <PopoverContent class="w-72 p-0">
            <Command
              autoFocus
              accessibilityLabel="Decoder list"
              placeholder="Search decoders"
              empty="No decoder matches"
              items={items()}
              onSelect={({ id }) => {
                popup.set(false);
                drafting.set(infoOf(id) ?? null);
              }}
            />
          </PopoverContent>
        </Popover>
        <Text class="flex-1 text-right text-xs tabular-nums text-muted-foreground">
          {`${core.decoders().length} added`}
        </Text>
      </View>
      <ScrollArea class="flex-1">
        <View class="gap-2 p-3">
          <If when={drafting()}>
            {(info) => <NewDecoder core={core} info={info()} onDone={() => drafting.set(null)} />}
          </If>
          <Each of={core.decoders()} key={(d) => d.instanceId}>
            {(d) => <DecoderCard core={core} state={d()} info={infoOf(d().decoderId)} />}
          </Each>
          <If when={core.decoders().length === 0 && !drafting()}>
            <Empty>
              <EmptyHeader>
                <EmptyTitle title="No decoders" />
                <EmptyDescription description="Add a decoder to read protocol data from the channels." />
              </EmptyHeader>
            </Empty>
          </If>
        </View>
      </ScrollArea>
    </View>
  );
}
