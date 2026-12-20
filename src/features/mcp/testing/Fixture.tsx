// The MCP panel alone in a window, for its tests. Not part of the app.
import { mount, View } from "nsh";
import { Window } from "nsh/desktop";
import { Toaster } from "../../../ui";
import { McpPanel } from "../McpPanel";
mount(() => (
  <Window id="main">
    {() => (
      <View class="flex-1 bg-background text-foreground">
        <McpPanel />
        <Toaster />
      </View>
    )}
  </Window>
));
