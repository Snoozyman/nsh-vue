import { expect, open, type OpenOptions, test } from "nsh/test";

/** One example alone: its `App.vue`, named after its folder (`counter/App.vue` is `CounterApp`), with `options` (its `network`, say) for `open`. */
function example(folder: string, options: Omit<OpenOptions, "host"> = {}) {
  const name = folder.replace(/(^|-)(\w)/g, (_, __, c: string) => c.toUpperCase()) + "App";
  return open("./.nsh-vue/mount.tsx", { ...options, host: { params: { component: name } } });
}

test("hello-world", async () => {
  const app = await example("hello-world");
  await app.waitFor("Hello World!");
});

test("handling-input", async () => {
  const app = await example("handling-input");
  await app.press("Reverse Message");
  await app.waitFor("!dlroW olleH");
  await app.press('Append "!"');
  await app.waitFor("!dlroW olleH!");
});

test("attribute-bindings", async () => {
  const app = await example("attribute-bindings");
  await app.waitFor("This should be red... but click me to toggle it.");
  await app.press("This should be red... but click me to toggle it.");
  await app.press("This should be green, and should toggle between green and blue on click.");
});

test("conditionals-and-loops", async () => {
  const app = await example("conditionals-and-loops");
  await app.waitFor("3");
  await app.press("Push Number");
  await app.waitFor("4");
  await app.press("Reverse List");
  if (app.texts().filter((t) => /^\d$/.test(t)).join() !== "4,3,2,1") throw new Error(`order ${app.texts()}`);
  await app.press("Toggle List");
  await app.waitFor("List is not empty, but hidden.");
  await app.press("Toggle List");
  for (let i = 0; i < 4; i++) await app.press("Pop Number");
  await app.waitFor("List is empty.");
});

test("counter", async () => {
  const app = await example("counter");
  await app.waitFor("0");
  await app.press("Count");
  await app.press("Count");
  await app.waitFor("2");
});

test("form-bindings", async () => {
  const app = await example("form-bindings");
  await app.waitFor("Edit me");
  await app.type("text:Edit me", "!");
  await app.waitFor("Edit me!");
  await app.waitFor("Checked: true");
  await app.press("Checked: true");
  await app.waitFor("Checked: false");
  await app.press("John");
  await app.waitUntil(() => app.texts().some((t) => t.startsWith('Checked names: [') && t.includes('"John"')));
  console.log('checked names', JSON.stringify(app.texts().find((t) => t.startsWith('Checked names'))));
  await app.press("Two");
  await app.waitFor("Picked: Two");
  await app.waitFor("Selected: A");
});

test("temperature-converter", async () => {
  const app = await example("temperature-converter");
  await app.waitFor("Celsius =");
  await app.type("text:0", "5");
  await app.waitUntil(() => app.value("text:41") === "41");
});

test("flight-booker", async () => {
  const app = await example("flight-booker");
  await app.waitFor("Book");
  if (!app.enabled("Book")) throw new Error("Book is disabled for a one-way flight");
});

test("timer", async () => {
  const app = await example("timer");
  await app.waitFor("15.0s");
  await app.wait(1000);
  await app.waitUntil(() => app.texts().some((t) => /^[1-9]\.\ds$/.test(t)));
  await app.press("Reset");
});

test("crud", async () => {
  const app = await example("crud");
  await app.waitFor("Mustermann, Max");
  await app.type("text:Name", "John");
  await app.type("text:Surname", "Doe");
  await app.press("Create");
  await app.waitFor("Doe, John");
  await app.type("text:Filter prefix", "M");
  await app.waitUntil(() => !app.shows("Emil, Hans"));
  await app.waitFor("Mustermann, Max");
});

test("list-transition", async () => {
  const app = await example("list-transition");
  const rows = () => app.texts().filter((t) => /^\d+$/.test(t));
  await app.waitFor("text:5");
  // A removed row leaves once its motion has played.
  await app.press("remove 3");
  await app.waitUntil(() => rows().join() === "1,2,4,5");
  await app.press("insert at random index");
  await app.waitUntil(() => rows().length === 5 && rows().includes("6"));
  // Reset takes the new row out again; a shuffle keeps every row.
  await app.press("reset");
  await app.waitUntil(() => rows().join() === "1,2,3,4,5");
  await app.press("shuffle");
  await app.waitUntil(() => [...rows()].sort().join() === "1,2,3,4,5");
});

test("simple-component", async () => {
  const app = await example("simple-component");
  await app.waitFor("Vegetables");
  await app.waitFor("Whatever else humans are supposed to eat");
});

test("markdown", async () => {
  const app = await example("markdown", { platform: "linux" });
  // `# hello` as a heading, through marked and v-html's TextView.
  await app.waitFor("hello");
  await app.type("text:# hello", "\n\nSome **bold** text and a [link](https://vuejs.org).\n\n- one\n- two");
  // A paragraph with its bold and link, and a list, as NSH's TextView shows them.
  await app.waitFor("Some bold text and a link.");
  await app.waitFor("one");
  await app.waitFor("two");
});

test("fetching-data", async () => {
  // GitHub's API, as the app asks it: three commits of the branch picked.
  const commit = (sha: string, message: string, name: string) => ({
    sha,
    html_url: `https://github.com/vuejs/core/commit/${sha}`,
    author: { html_url: `https://github.com/${name}` },
    commit: { message, author: { name, date: "2026-12-01T10:00:00Z" } },
  });
  const api = "https://api.github.com/repos/vuejs/core/commits?per_page=3&sha=";
  const app = await example("fetching-data", {
    network: {
      [`${api}main`]: { body: [commit("a1b2c3d4e5", "fix: the main fix\n\nlonger text", "yyx990803")] },
      [`${api}minor`]: { body: [commit("f6e5d4c3b2", "feat: a minor feature", "edison1105")] },
    },
  });
  await app.waitFor("vuejs/core@main");
  await app.waitFor("a1b2c3d");
  await app.waitFor("- fix: the main fix");
  await app.waitFor("2026-12-01 10:00:00 ");
  await app.press("minor");
  await app.waitFor("vuejs/core@minor");
  await app.waitFor("- feat: a minor feature");
  await app.press("edison1105");
  const opened = app.openedUrls();
  if (opened.at(-1) !== "https://github.com/edison1105") throw new Error(`opened ${opened}`);
});

test("tree", async () => {
  const app = await example("tree");
  await app.waitFor("My Tree [+]");
  await app.press("My Tree [+]");
  await app.waitFor("My Tree [-]");
  await app.waitFor("hello");
  await app.press("+");
  await app.waitFor("new stuff");
});

test("grid", async () => {
  const app = await example("grid");
  await app.waitFor("Chuck Norris");
  await app.waitFor("Infinity");
  await app.type("text:Search", "jet");
  await app.waitUntil(() => !app.shows("Bruce Lee"));
  await app.waitFor("Jet Li");
  await app.clear("text:jet");
  await app.waitFor("Bruce Lee");
  await app.type("text:Search", "zzz");
  await app.waitFor("No matches found.");
});

test("cells", async () => {
  const app = await example("cells");
  await app.waitFor("A");
  await app.waitFor("19");
});

test("the app lists every example and shows the one picked", async () => {
  const app = await open("./App.tsx", { platform: "linux" });
  await app.waitFor("Hello World!");
  await app.press("Counter");
  await app.waitUntil(() => !app.shows("Hello World!"));
  await app.press("text:Count");
  await app.waitFor("1");
});

test("modal", async () => {
  const app = await example("modal");
  await app.press("Show Modal");
  // The header slot is the parent's; the body and footer show their fallbacks.
  await app.waitFor("Custom Header");
  await app.waitFor("default body");
  await app.waitFor("default footer");
  if (app.shows("default header")) throw new Error("the header's fallback shows beside the slot passed");
  await app.press("OK");
  await app.waitUntil(() => !app.shows("Custom Header"));
  await app.press("Show Modal");
  await app.waitFor("Custom Header");
});

test("svg", async () => {
  const app = await example("svg");
  await app.waitFor("F");
  await app.type("text:New stat", "G");
  await app.press("Add a Stat");
  await app.waitFor("G");
  await app.waitUntil(() => app.texts().some((t) => t.includes('"label": "G"')));
  // Dragging B's thumb halfway back sets it about halfway, and the graph's points follow.
  await app.drag("label:B", { x: -80 });
  await app.waitUntil(() => app.texts().some((t) => /^\d\d$/.test(t)));
  await app.press("Remove A");
  await app.waitUntil(() => !app.texts().some((t) => t.includes('"label": "A"')));
});

test("circle-drawer", async () => {
  const app = await example("circle-drawer", { platform: "linux" });
  // A press on the canvas draws a circle there; a right click on it adjusts it.
  await app.press("canvas", { position: { x: 100, y: 120 } });
  await app.press("Undo");
  await app.press("Redo");
  await app.rightClick("canvas");
  await app.press("canvas");
  await app.rightClick("canvas");
  await app.waitUntil(() => app.texts().some((t) => /^Adjust radius of circle at \(\d+(\.\d+)?, 250\)$/.test(t)));
  // The dialog takes its own presses (`@press.stop`); the canvas's closes it.
  const dialog = app.texts().find((t) => t.startsWith("Adjust radius"))!;
  await app.press(dialog);
  await app.waitFor(dialog);
  // Dragging the slider to its far end makes the radius about 300: a press 170 points left of
  // the circle's middle then selects it instead of drawing a circle.
  await app.drag("label:Radius", { x: 200 });
  await app.press("canvas", { position: { x: 10, y: 10 } });
  await app.press("canvas", { position: { x: 10, y: 250 } });
  // Three steps back: the first circle, the second, the new radius; no fourth circle.
  for (let i = 0; i < 3; i++) await app.press("Undo");
  await expect(app.press("Undo")).rejects.toMatchObject({ code: "ERR_NSH_TEST_DISABLED" });
  await app.waitUntil(() => !app.texts().some((t) => t.startsWith("Adjust radius")));
});
