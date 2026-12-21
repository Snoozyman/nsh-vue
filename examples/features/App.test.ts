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
  // Tabs reads no provider above it; the tabs in its slot read its own.
  await app.waitFor("Tabs parent: none");
  await app.waitFor("One's panel");
  await app.waitFor("Lone: a Tab outside any Tabs, with no list to join");
  await app.press("Add tab");
  await app.press("Two");
  await app.waitFor("Two's panel");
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
  await app.waitFor("Panes made: 3");
  await app.press("Relabel");
  await app.waitFor("Pane A: world");
  await app.waitFor("Panes made: 3");
  await app.press("Switch");
  await app.waitFor("Pane B: world");
  await app.waitFor("Panes made: 4");
  await app.press("Clear");
  await app.waitUntil(() => !app.shows("Pane B: world") && app.shows("Pane B: static"));
});

test("<component :is> takes a string: the name of one of the setup's components", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("Pane B: by name");
  await app.press("Name the other pane");
  await app.waitFor("Pane A: by name");
  await app.waitUntil(() => !app.shows("Pane B: by name"));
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
  // Disabled, it is in place: below every feature before it.
  if ((app.layout("id:toast")?.y ?? 0) <= 500) throw new Error(`in place: ${JSON.stringify(app.layout("id:toast"))}`);
  // Teleported, it is at the top of the window, over the page.
  await app.press("Teleport to body");
  await app.waitUntil(() => app.layout("id:toast")?.y === 0);
  await app.press("Keep in place");
  await app.waitUntil(() => (app.layout("id:toast")?.y ?? 0) > 500);
});

test("<Teleport to=\"#id\"> shows its children at the end of the <View id>, until it goes", async () => {
  const app = await open("./App.tsx", tall);
  await app.press("Send a note");
  await app.waitFor("A note from the button row");
  const note = app.layout("id:sent-note")!;
  const label = app.layout("text:Notes:")!;
  if (note.y <= label.y) throw new Error(`the note is not under Notes: ${JSON.stringify({ note, label })}`);
  await app.press("Take the note back");
  await app.waitUntil(() => !app.shows("A note from the button row"));
});

/** The app on a held clock: a motion moves only as the test moves the clock. */
async function held() {
  const app = await open("./App.tsx", { ...tall, clock: {} });
  await app.waitFor("Toggle note");
  app.clock!.pause();
  return app;
}

test("<Transition> keeps a v-if child while it leaves, then lets it go", async () => {
  const app = await held();
  await app.press("Toggle note");
  await app.clock!.runFor(50);
  if (!app.texts().includes("A note that moves")) throw new Error("the note left before its motion played");
  await app.clock!.runFor(2000);
  await app.waitUntil(() => !app.texts().includes("A note that moves") && app.texts().includes("Left: 1"));
});

test("<Transition> takes a leaving child back when it is wanted again", async () => {
  const app = await held();
  await app.press("Toggle note");
  await app.clock!.runFor(50);
  await app.press("Toggle note");
  await app.clock!.runFor(2000);
  if (!app.texts().includes("A note that moves")) throw new Error("the note wanted back is gone");
  if (!app.texts().includes("Left: 0")) throw new Error(`after-leave ran: ${app.texts().find((t) => t.startsWith("Left"))}`);
});

test("<Transition mode=\"out-in\"> lets the next branch in once the last has left", async () => {
  const app = await held();
  await app.press("Next pane");
  await app.clock!.runFor(50);
  const mid = app.texts();
  if (!mid.includes("First pane") || mid.includes("Second pane")) throw new Error(`mid-switch: ${mid.filter((t) => t.endsWith("pane"))}`);
  await app.clock!.runFor(2000);
  await app.waitUntil(() => app.texts().includes("Second pane") && !app.texts().includes("First pane"));
});

test("<Transition> hides a v-show child once it has left", async () => {
  const app = await held();
  await app.press("Toggle peek");
  await app.clock!.runFor(50);
  if (app.layout("id:peek")?.hidden !== false) throw new Error(`hidden mid-leave: ${JSON.stringify(app.layout("id:peek"))}`);
  await app.clock!.runFor(2000);
  await app.waitUntil(() => { const box = app.layout("id:peek"); return box === null || box.hidden; });
  await app.press("Toggle peek");
  await app.clock!.runFor(2000);
  if (!app.layout("id:peek") || app.layout("id:peek")!.hidden) throw new Error("the peek did not come back");
});

/** The fruits of `<TransitionGroup>`, in the order they show. */
function fruits(app: Awaited<ReturnType<typeof held>>): string[] {
  return app.texts().filter((t) => /^\d+\. /.test(t));
}

test("<TransitionGroup> keeps a row that leaves, as it was, until its motion ends", async () => {
  const app = await held();
  await app.press("Drop first fruit");
  await app.clock!.runFor(50);
  const mid = fruits(app).join(", ");
  if (mid !== "1. Apple, 1. Banana, 2. Cherry") throw new Error(`mid-leave: ${mid}`);
  await app.clock!.runFor(2000);
  await app.waitUntil(() => fruits(app).join(", ") === "1. Banana, 2. Cherry" && app.texts().includes("Fruits gone: 1"));
});

test("<TransitionGroup> takes a leaving row back when its key returns, once", async () => {
  const app = await held();
  await app.press("Drop first fruit");
  await app.clock!.runFor(50);
  await app.press("Bring a fruit back");
  await app.clock!.runFor(2000);
  const after = fruits(app).join(", ");
  if (after !== "1. Banana, 2. Cherry, 3. Apple") throw new Error(`after: ${after}`);
  if (!app.texts().includes("Fruits gone: 0")) throw new Error("after-leave ran for a row taken back");
});

test("<TransitionGroup> makes a row anew when its key returns after it has left", async () => {
  const app = await held();
  await app.press("Drop first fruit");
  await app.clock!.runFor(2000);
  await app.waitUntil(() => app.texts().includes("Fruits gone: 1"));
  await app.press("Bring a fruit back");
  await app.clock!.runFor(2000);
  const after = fruits(app).join(", ");
  if (after !== "1. Banana, 2. Cherry, 3. Apple") throw new Error(`after: ${after}`);
});

test("<TransitionGroup> puts its rows in their new order, none leaving", async () => {
  const app = await held();
  await app.press("Reverse fruits");
  await app.clock!.runFor(2000);
  const after = fruits(app).join(", ");
  if (after !== "1. Cherry, 2. Banana, 3. Apple") throw new Error(`after: ${after}`);
  if (!app.texts().includes("Fruits gone: 0")) throw new Error("a reorder made a row leave");
});

test("onErrorCaptured catches what a component below throws, as Vue's boundary component does", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("Not broken");
  // In a binding of its template: the logger's hook sees it and lets it on, the catcher's stops it.
  await app.press("Break in render");
  await app.waitFor("Caught: broken in render");
  await app.waitFor("Seen on the way: 1");
  // Mended, the slot shows again.
  await app.press("Break in render");
  await app.press("Try again");
  await app.waitFor("Not broken");
  // In its setup.
  await app.press("Break in setup");
  await app.waitFor("Caught: broken in setup");
  await app.waitFor("Seen on the way: 1");
});

test("defineStore: a setup store outlives the component that used it first", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("Cart: 0 items, changed 0");
  await app.press("Add apple");
  await app.press("Drop the adder");
  await app.press("Add pear");
  await app.waitFor("Cart: 2 items, changed 2");
});

test("defineStore: an option store's state, getters, actions, $patch and $reset", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("Counter: 0, 0 by nobody");
  await app.press("Count up");
  await app.waitFor("Counter: 2, 4 by nobody");
  await app.press("Patch");
  await app.waitFor("Counter: 2, 4 by patch");
  await app.press("Reset counter");
  await app.waitFor("Counter: 0, 0 by nobody");
});

test("onErrorCaptured: an error no hook stops passes each hook once, then goes on to the app", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("Seen on the way: 0");
  await app.press("Break past the hooks");
  await app.waitFor("The app caught it");
  await app.waitFor("Seen on the way: 1");
  await app.wait(100);
  if (!app.texts().includes("Seen on the way: 1")) throw new Error("a hook ran twice");
});

test("the router pushes a page per navigation; each page keeps its own route and state", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("At: /");
  await app.waitFor("Home page");
  await app.press("User 1");
  await app.waitFor("User 1 (route 1)");
  await app.press("Like 1");
  await app.waitFor("Likes 1: 1");
  await app.press("Next user");
  await app.waitFor("User 2 (route 2)");
  await app.waitFor("At: /users/2?from=1");
  await app.back();
  await app.waitFor("At: /users/1");
  // The page under the one popped kept its state, and its route never moved.
  await app.waitFor("Likes 1: 1");
  await app.waitFor("User 1 (route 1)");
  await app.waitFor("Watching 1: 0 changes");
  await app.press("Back home");
  await app.waitFor("At: /");
});

test("<RouterLink> takes a route's name; a redirect goes where it says; no other route, the catch-all", async () => {
  // Headless tests open as a phone (`"ios"`) since nsh 0.10; the header is the desktops' and the web's.
  const app = await open("./App.tsx", { ...tall, platform: "linux" });
  await app.press("About us");
  // A page whose root is a NavPage: its header (the desktops, the web) and its content.
  await app.waitFor("About page");
  await app.waitFor("About header");
  await app.waitFor("At: /about");
  await app.back();
  await app.press("Old about");
  await app.waitFor("At: /about");
  await app.openWithUrl("nshvue://nope/deeper");
  await app.waitFor("Not found: nope/deeper");
});

test("the link that launches the app opens its page, once, over home", async () => {
  const app = await open("./App.tsx", { ...tall, urlScheme: "nshvue://users/7" });
  await app.waitFor("User 7 (route 7)");
  await app.waitFor("At: /users/7");
  await app.back();
  await app.waitFor("At: /");
  await app.waitFor("Home page");
});

test("a link opened while the app runs pushes its page", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("At: /");
  await app.openWithUrl("nshvue://users/3");
  await app.waitFor("User 3 (route 3)");
  await app.back();
  await app.waitFor("At: /");
});

test("onUpdated runs once per turn the template shows a change, not on the first render", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("Count: 0");
  // Mounting is no update.
  await new Promise((r) => setTimeout(r, 50));
  if (!app.shows("Updates: 0")) throw new Error(`after mount: ${app.texts().find((t) => t.startsWith("Updates"))}`);
  await app.press("Count once");
  await app.waitFor("Updates: 1");
  // Two changes in one turn: one update.
  await app.press("Count twice");
  await app.waitFor("Count: 3");
  await app.waitFor("Updates: 2");
  // A v-if branch that comes is one too.
  await app.press("Toggle shown");
  await app.waitFor("Updates: 3");
  // A child reading a prop the template passes, in a handler, shows nothing.
  await app.press("Read the label");
  await new Promise((r) => setTimeout(r, 50));
  if (!app.shows("Updates: 3")) throw new Error(`after a read in a handler: ${app.texts().find((t) => t.startsWith("Updates"))}`);
  // A change the component does not show is none.
  await app.press("Count up");
  await new Promise((r) => setTimeout(r, 50));
  if (!app.shows("Updates: 3")) throw new Error(`after an unrelated change: ${app.texts().find((t) => t.startsWith("Updates"))}`);
});

test("onUpdated stops a hook that keeps updating its own template, after 100 in a row", async () => {
  const app = await open("./.nsh-vue/mount.tsx", { host: { params: { component: "RunawayHost" } } });
  await app.press("Start the runaway");
  await app.waitFor(
    "Caught: nsh-vue: onUpdated changed what its own template shows 100 times in a row: a hook that writes state its component shows updates it again",
  );
});

test("useTemplateRef finds its element by key, and a ref in a v-for row holds every row's", async () => {
  const app = await open("./App.tsx", tall);
  await app.press("Check the refs");
  await app.waitFor("Refs: field, 2 rows");
  await app.press("Add a row");
  await app.press("Check the refs");
  await app.waitFor("Refs: field, 3 rows");
  await app.press("Remove a row");
  await app.press("Remove a row");
  await app.press("Check the refs");
  await app.waitFor("Refs: field, 1 rows");
});

test("KeepAlive keeps a pane's state while the other shows, and tells it when it shows and hides", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("Activations: Apples on");
  await app.press("Add to Apples");
  await app.press("Add to Apples");
  await app.waitFor("Apples: 2");
  await app.press("Show pears");
  await app.waitFor("Pears: 0");
  if (app.shows("Apples: 2")) throw new Error("the hidden pane still shows");
  await app.press("Add to Pears");
  await app.press("Show apples");
  await app.waitFor("Apples: 2");
  await app.press("Show pears");
  await app.waitFor("Pears: 1");
  await app.waitFor("Activations: Apples on, Apples off, Pears on, Pears off, Apples on, Apples off, Pears on");
});

/** The KeepAlive demo alone, with `props` passed on to its <KeepAlive>. */
const kept = (props: Record<string, unknown>) =>
  open("./.nsh-vue/mount.tsx", { host: { params: { component: "Kept", props } } });

test("KeepAlive's exclude makes the component again, and tells it nothing", async () => {
  const app = await kept({ exclude: "KeptPears" });
  await app.press("Show pears");
  await app.press("Add to Pears");
  await app.waitFor("Pears: 1");
  await app.press("Show apples");
  await app.press("Add to Apples");
  await app.press("Show pears");
  await app.waitFor("Pears: 0");
  await app.press("Show apples");
  await app.waitFor("Apples: 1");
  await app.waitFor("Activations: Apples on, Apples off, Apples on, Apples off, Apples on");
});

test("KeepAlive's include keeps only the components it names", async () => {
  const app = await kept({ include: "KeptPears" });
  await app.press("Add to Apples");
  await app.press("Show pears");
  await app.press("Show apples");
  await app.waitFor("Apples: 0");
});

test("KeepAlive's max drops the component shown longest ago", async () => {
  const app = await kept({ max: 1 });
  await app.press("Add to Apples");
  await app.press("Show pears");
  await app.press("Show apples");
  await app.waitFor("Apples: 0");
});

test("onBeforeMount and onBeforeUpdate run in Vue's order; an async component loads when it first shows; useModel writes back", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("Heard: before mount at 0, mounted");
  await app.press("Count in lifecycle");
  await app.waitFor("Lifecycle count: 1");
  await app.waitFor("Heard: before mount at 0, mounted, before update at 1");
  await app.press("Load the late card");
  await app.waitFor("Late card: loaded");
  await app.press("Switch off");
  await app.waitFor("Lit: yes");
  await app.waitFor("Switch on");
});

test("destructured props follow the parent's value, with their defaults", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("Clicks: 0 (primary)");
  await app.waitFor("Idle: 0 (muted)");
  await app.press("Click the badge");
  await app.waitFor("Clicks: 1 (primary)");
});

test("a press with the right or middle button runs that listener", async () => {
  const app = await open("./App.tsx", { ...tall, platform: "linux" });
  await app.rightClick("Click with any button");
  await app.press("Click with any button", { button: "middle" });
  await app.press("Click with any button");
  await app.waitFor("Clicks: RML");
});

test("Suspense shows its fallback until every async setup below it resolves, nested ones too", async () => {
  const app = await open("./App.tsx", tall);
  await app.press("Load the greetings");
  await app.waitFor("Loading greetings…");
  if (app.shows("Hello, Ada from the suspense demo, mounted")) throw new Error("the content shows before Grace is ready");
  // The content shows all at once: Linus, in an async component of an async one, last.
  await app.waitUntil(() => !app.shows("Loading greetings…"));
  for (const name of ["Ada", "Grace", "Linus"]) {
    if (!app.texts().some((t) => t.startsWith(`Hello, ${name} from the suspense demo`))) throw new Error(`the fallback went before ${name} was ready`);
  }
  await app.waitFor("Hello, Linus from the suspense demo, mounted");
  await app.waitFor("Caught: offline in the suspense demo");
  await app.waitFor("Suspense events: pending, fallback, resolve");
});

test("Suspense around content with no async setup resolves at once, without pending or fallback", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("Ready at once");
  await app.waitFor("Sync suspense: resolve");
  if (app.shows("Never shown")) throw new Error("the fallback showed");
});

test(":key outside v-for makes the element again when it changes", async () => {
  const app = await open("./App.tsx", tall);
  await app.waitFor("Run 0: 0 taps");
  await app.press("Tap ticker");
  await app.press("Tap ticker");
  await app.waitFor("Run 0: 2 taps");
  await app.press("Change label");
  await app.waitFor("Restarts: 0, label 1");
  await app.press("Restart");
  await app.waitFor("Run 1: 0 taps");
  await app.waitFor("Restarts: 1, label 1");
});

test("a v-if branch reads the value it tests", async () => {
  const app = await open("./App.tsx", tall);
  await app.press("Sign in");
  await app.waitFor("Signed in as Ada");
  // A new user while one is signed in: the text follows, and the branch
  // is kept, with its state.
  await app.press("Tap signed-in ticker");
  await app.waitFor("Run 9: 1 taps");
  await app.press("Switch user");
  await app.waitFor("Signed in as Grace");
  await app.waitFor("Run 9: 1 taps");
  await app.press("Sign out");
  await app.waitUntil(() => !app.shows("Signed in as Grace") && app.shows("Sign in"));
});
