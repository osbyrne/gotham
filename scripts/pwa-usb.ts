const sdk =
  process.env.ANDROID_HOME || "/opt/homebrew/share/android-commandlinetools";
const adb = Bun.which("adb") ?? sdk + "/platform-tools/adb";
if (!(await Bun.file(adb).exists()))
  throw Error("Install Android platform-tools and put adb on PATH.");
const url = "http://127.0.0.1:4178/";
const page = await fetch(url).catch(() => null);
if (!page?.ok || !(await page.text()).includes("<title>Gotham journal</title>"))
  throw Error("Start the journal with bun run pwa first.");
const child = Bun.spawn([adb, "reverse", "tcp:4178", "tcp:4178"], {
  stdout: "inherit",
  stderr: "inherit",
});
if ((await child.exited) !== 0) process.exit(1);
console.log("Open " + url + " on the connected Android phone.");
