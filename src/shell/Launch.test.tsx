// Command-line open: which argument is the file, and that the first and the
// later launches open it through the files controller.
import { expect, test } from "nsh/test";
import type { Files } from "../features/files/files";
import { launchPath, listenForLaunch } from "./launch";

test("the first argument that is not an option is the file", () => {
  expect(launchPath(["a.dsl"], "/work")).toBe("/work/a.dsl");
  expect(launchPath(["--verbose", "/tmp/a.dsl", "b.dsl"], "/work")).toBe("/tmp/a.dsl");
  expect(launchPath(["C:\\data\\a.dsl"], "D:\\work")).toBe("C:\\data\\a.dsl");
  expect(launchPath(["a.dsl"], "D:\\work\\")).toBe("D:\\work\\a.dsl");
  expect(launchPath(["a.dsl"], "")).toBe("a.dsl");
  expect(launchPath([], "/work")).toBeNull();
  expect(launchPath(["-x", " "], "/work")).toBeNull();
});

test("the first launch and a later launch open their file", () => {
  const opened: string[] = [];
  const files = { requestOpen: (p: string) => opened.push(p) } as unknown as Files;
  let later: ((l: { args: string[]; cwd: string }) => void) | undefined;
  listenForLaunch(files, {
    launch: () => ({ args: ["first.dsl"], cwd: "/work" }),
    on: ((_event: string, listener: (l: { args: string[]; cwd: string }) => void) => {
      later = listener;
      return () => {};
    }) as never,
  });
  expect(opened).toEqual(["/work/first.dsl"]);
  later!({ args: ["second.dsl"], cwd: "/other" });
  later!({ args: [], cwd: "/other" });
  expect(opened).toEqual(["/work/first.dsl", "/other/second.dsl"]);
});
