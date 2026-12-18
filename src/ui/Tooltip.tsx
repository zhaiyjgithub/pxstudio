// The hint an icon-only control shows while the pointer rests on it, drawn
// as shadcn's TooltipContent: what the control does, and its shortcut.
import { Text, View } from "nsh";

export function hint(label: string, shortcut?: string) {
  return (
    <View class="flex-row items-center gap-2 rounded-md bg-foreground px-3 py-1.5">
      <Text class="text-xs text-background">{label}</Text>
      {shortcut ? <Text class="text-xs text-background/70">{shortcut}</Text> : null}
    </View>
  );
}
