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
import { t } from "../../i18n";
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
      accessibilityLabel={t("about.open", { name: props.label ?? props.url })}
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
          <DialogTitle text={t("about.title", { name: info().name })} />
          <DialogDescription text={t("about.tagline")} />
        </DialogHeader>
        <Scroll class="h-72" contentClass="gap-3 pr-3">
            <Row name={t("about.version")}>
              <Text class="text-sm">{info().version}</Text>
              <If when={info().build !== ""}>
                <Text class="pl-1 text-sm text-muted-foreground">{t("about.build", { build: info().build })}</Text>
              </If>
              <If when={info().development}>
                <Badge label={t("about.development")} variant="secondary" class="ml-2" />
              </If>
            </Row>
            <Row name={t("about.system")}>
              <Text class="text-sm">{about.deps.system()}</Text>
            </Row>
            <Row name={t("about.website")}>
              <Link about={about} url={links.website} />
            </Row>
            <Row name="GitHub">
              <Link about={about} url={links.github} />
            </Row>
            <Row name={t("about.copyright")}>
              <Text class="flex-1 text-sm">{t("about.rights")}</Text>
            </Row>
            <Separator />
            <Text class="text-sm font-medium">{t("about.thanks")}</Text>
            <View class="items-start">
              <Link about={about} url={links.kickstarter} label={t("about.backers")} />
              <Link about={about} url={links.sigrok} label={t("about.sigrok")} />
              <Text class="text-sm">{t("about.contributors")}</Text>
            </View>
            <Separator />
            <Text class="text-sm font-medium">{t("about.license")}</Text>
            <Text class="text-sm">{t("about.licenseNotice")}</Text>
            <Text class="text-sm">{t("about.warranty")}</Text>
            <View class="items-start">
              <Link about={about} url={links.gpl} label={t("about.gpl")} />
            </View>
            <Scroll class="h-48 rounded-md border border-border p-2" contentClass="pr-2" accessibilityLabel={t("about.licenseText")}>
              <Text class="text-xs">{copying}</Text>
            </Scroll>
            <FieldDescription label={t("about.builtOn")} />
        </Scroll>
        <DialogFooter>
          <Button label={t("common.done")} onPress={about.close} />
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
