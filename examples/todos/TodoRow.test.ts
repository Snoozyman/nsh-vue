import { open, test } from "nsh/test";

/** TodoRow.vue alone, with these props: nsh-vue's mount entry. */
function row(props: Record<string, unknown>) {
  return open("./.nsh-vue/mount.tsx", { host: { params: { component: "TodoRow", props } } });
}

test("TodoRow alone shows its todo and emits toggle and remove", async () => {
  const app = await row({ todo: { id: 1, title: "Milk", done: false } });
  await app.waitFor("Milk");
  await app.press("Done");
  await app.press("Remove");
  await app.waitUntil(() => app.storage()["nsh-vue:emitted"] !== undefined);
  const emitted = JSON.parse(app.storage()["nsh-vue:emitted"]);
  const events = emitted.map((e: { event: string }) => e.event).join(",");
  if (events !== "toggle,remove") throw new Error(`emitted: ${events}`);
});

test("TodoRow alone shows a done todo with Undo", async () => {
  const app = await row({ todo: { id: 2, title: "Bread", done: true } });
  await app.waitFor("Undo");
});
