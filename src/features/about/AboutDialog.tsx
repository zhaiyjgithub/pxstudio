// About: the app's name, version and build, where it comes from, who it
// thanks, and the license it is under (PXTOOL's About dialog, with the
// license added).
import { type JSX, Scroll, Text, View } from "nsh";
import {
  Badge,
  Button,
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  FieldDescription,
  Separator,
} from "../../ui";
import type { About } from "./about";
import { copying } from "./copying";
export const links = {
  website: "https://www.dreamsourcelab.com",
  github: "https://github.com/DreamSourceLab/DSView",
  sigrok: "https://sigrok.org/",
  kickstarter: "https://www.kickstarter.com/projects/dreamsourcelab/dslogic-multifunction-instruments-for-everyone",
  gpl: "https://www.gnu.org/licenses/gpl-3.0.html",
} as const;
function Row(props: { name: string; children: JSX.Element }) {
  return (
    <View class="flex-row items-baseline gap-3">
      <Text class="w-20 text-sm text-muted-foreground">{props.name}</Text>
      <View class="flex-1 flex-row">{props.children}</View>
    </View>
  );
}
function Link(props: { about: About; url: string; label?: string }) {
  return (
    <Button
      variant="link"
      size="sm"
      class="h-auto px-0"
      label={props.label ?? props.url}
      accessibilityLabel={`Open ${props.label ?? props.url}`}
      onPress={() => props.about.deps.openLink(props.url)}
    />
  );
}
export function AboutDialog(props: { about: About }) {
  const about = props.about;
  const info = () => about.deps.info();
  return (
    <Dialog
      open={about.open()}
      onOpenChange={({ open }) => {
        if (!open) about.close();
      }}
    >
      <DialogContent>
        <DialogHeader>
          <DialogTitle text={`About ${info().name}`} />
          <DialogDescription text="Logic analyzer and oscilloscope software." />
        </DialogHeader>
        <Scroll class="h-72" contentClass="gap-3 pr-3">
            <Row name="Version">
              <Text class="text-sm">{info().version}</Text>
              <If when={info().build !== ""}>
                <Text class="pl-1 text-sm text-muted-foreground">{`(build ${info().build})`}</Text>
              </If>
              <If when={info().development}>
                <Badge label="Development" variant="secondary" class="ml-2" />
              </If>
            </Row>
            <Row name="System">
              <Text class="text-sm">{about.deps.system()}</Text>
            </Row>
            <Row name="Website">
              <Link about={about} url={links.website} />
            </Row>
            <Row name="GitHub">
              <Link about={about} url={links.github} />
            </Row>
            <Row name="Copyright">
              <Text class="flex-1 text-sm">© DreamSourceLab. All rights reserved.</Text>
            </Row>
            <Separator />
            <Text class="text-sm font-medium">Special thanks</Text>
            <View class="items-start">
              <Link about={about} url={links.kickstarter} label="All backers on Kickstarter" />
              <Link about={about} url={links.sigrok} label="All members of the sigrok project" />
              <Text class="text-sm">All contributors of all open-source projects</Text>
            </View>
            <Separator />
            <Text class="text-sm font-medium">License</Text>
            <Text class="text-sm">
              PXStudio is free software: you can redistribute it and modify it under the terms of the GNU General
              Public License as published by the Free Software Foundation, either version 3 of the License, or (at
              your option) any later version.
            </Text>
            <Text class="text-sm">
              It is distributed in the hope that it will be useful, but without any warranty; without even the
              implied warranty of merchantability or fitness for a particular purpose. The full text follows.
            </Text>
            <View class="items-start">
              <Link about={about} url={links.gpl} label="GNU General Public License, version 3" />
            </View>
            <Scroll class="h-48 rounded-md border border-border p-2" contentClass="pr-2" accessibilityLabel="License text">
              <Text class="text-xs">{copying}</Text>
            </Scroll>
            <FieldDescription label="Built on libsigrok and libsigrokdecode (GPL), NSH, nsh-shadcn (MIT) and Lucide icons (ISC)." />
        </Scroll>
        <DialogFooter>
          <Button label="Done" onPress={about.close} />
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
