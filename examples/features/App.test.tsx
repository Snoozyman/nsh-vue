import { open, test } from "nsh/test";

/** The example shows every feature on one page, taller than a phone. */
const tall = { height: 4000 };

test("a slot shows when the parent passes it, made once", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("Body");
  await app.waitFor("Empty card");
  await app.waitFor("Footer:");
  await app.waitFor("Probe");
  // `v-if="$slots.footer"` asked whether the slot is there without making it.
  await app.waitFor("Made: 1");
  if (app.count("Footer:") !== 1) throw new Error("the empty card shows a footer");
});

test("v-show hides and shows without remaking", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("Peekaboo");
  await app.press("Toggle");
  await app.waitUntil(() => !app.shows("Peekaboo") && !app.shows("Flexed"));
  await app.press("Toggle");
  await app.waitUntil(() => app.shows("Peekaboo") && app.shows("Flexed"));
});

test("nextTick finds what a v-if just made", async () => {
  const app = await open("./App.tsx", tall);
  await app.press("Reveal");
  await app.waitFor("Field: found");
});

test("inject reads the nearest provider, slotted children included", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("Tabs parent: none");
  await app.waitFor("One in Tabs");
  await app.waitFor("Lone in none");
  await app.press("Add tab");
  await app.waitFor("Two in Tabs");
});

test("v-for patterns read each part of the item, and follow it", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("Row 1: Ada is admin, first tag math");
  await app.waitFor("Row 2: Linus is member, first tag none");
  await app.press("Rename");
  await app.waitFor("Row 1: Grace is admin, first tag math");
});

test("@press.once fires once; @press.shift only with Shift held", async () => {
  const app = await open("./App.tsx", tall);
  await app.press("Once");
  await app.press("Once");
  await app.waitFor("Once: 1");
  await app.press("Shifted");
  await app.waitFor("Shifted: 0");
  await app.keyboard.down("shift");
  await app.press("Shifted");
  await app.keyboard.up("shift");
  await app.waitFor("Shifted: 1");
});

test("v-once reads once; v-memo again only when its dependencies change", async () => {
  const app = await open("./App.tsx", tall);
  await app.press("Count");
  await app.waitFor("Now: 1");
  await app.waitFor("Start: 0");
  await app.waitFor("Memo: 0");
  await app.waitFor("Row 1 picked at 0");
  await app.press("Step");
  await app.waitFor("Memo: 1");
  await app.waitFor("Start: 0");
  // Only the rows whose `r === selected` changed are read again.
  await app.press("Pick two");
  await app.waitFor("Row 1 at 1");
  await app.waitFor("Row 2 picked at 1");
  await app.waitFor("Row 3 at 0");
});

test("<component :is> is made again when `is` changes, not when a prop does", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("Pane A: hello");
  await app.waitFor("Pane B: static");
  await app.waitFor("Panes made: 2");
  await app.press("Relabel");
  await app.waitFor("Pane A: world");
  await app.waitFor("Panes made: 2");
  await app.press("Switch");
  await app.waitFor("Pane B: world");
  await app.waitFor("Panes made: 3");
  await app.press("Clear");
  await app.waitUntil(() => !app.shows("Pane B: world") && app.shows("Pane B: static"));
});

test("attributes a component does not declare fall through to its root", async () => {
  const app = await open("./App.tsx", tall);
  // `useAttrs()` sees them; `label` is a prop, not one of them.
  await app.waitFor("Chip one takes class onPress testID");
  await app.press("id:chip");
  await app.waitFor("Chip presses: 1");
  // v-show on a component: its class falls through to the root and hides it.
  await app.press("Toggle chip");
  await app.waitUntil(() => !app.shows("Chip one takes class onPress testID"));
  await app.press("Toggle chip");
  await app.waitFor("Chip one takes class onPress testID");
});

test("<Teleport to=\"body\"> shows its children above the page, unclipped", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("A toast above the page");
  // Teleported, it is at the top of the window, over the page.
  if (app.layout("id:toast")?.y !== 0) throw new Error(`teleported: ${JSON.stringify(app.layout("id:toast"))}`);
  // Disabled, it is in place: below every feature before it.
  await app.press("Teleport in place");
  await app.waitUntil(() => (app.layout("id:toast")?.y ?? 0) > 500);
});
