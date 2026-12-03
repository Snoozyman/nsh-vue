import { open, test } from "nsh/test";

test("hello-world", async () => {
  const app = await open("./hello-world.tsx");
  await app.waitFor("Hello World!");
});

test("handling-input", async () => {
  const app = await open("./handling-input.tsx");
  await app.press("Reverse Message");
  await app.waitFor("!dlroW olleH");
  await app.press('Append "!"');
  await app.waitFor("!dlroW olleH!");
});

test("attribute-bindings", async () => {
  const app = await open("./attribute-bindings.tsx");
  await app.waitFor("This should be red... but click me to toggle it.");
  await app.press("This should be red... but click me to toggle it.");
  await app.press("This should be green, and should toggle between green and blue on click.");
});

test("conditionals-and-loops", async () => {
  const app = await open("./conditionals-and-loops.tsx");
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
  const app = await open("./counter.tsx");
  await app.waitFor("0");
  await app.press("Count");
  await app.press("Count");
  await app.waitFor("2");
});

test("form-bindings", async () => {
  const app = await open("./form-bindings.tsx");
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
  const app = await open("./temperature-converter.tsx");
  await app.waitFor("Celsius =");
  await app.type("text:0", "5");
  await app.waitUntil(() => app.value("text:41") === "41");
});

test("flight-booker", async () => {
  const app = await open("./flight-booker.tsx");
  await app.waitFor("Book");
  if (!app.enabled("Book")) throw new Error("Book is disabled for a one-way flight");
});

test("timer", async () => {
  const app = await open("./timer.tsx");
  await app.waitFor("15.0s");
  await app.wait(1000);
  await app.waitUntil(() => app.texts().some((t) => /^[1-9]\.\ds$/.test(t)));
  await app.press("Reset");
});

test("crud", async () => {
  const app = await open("./crud.tsx");
  await app.waitFor("Mustermann, Max");
  await app.type("text:Name", "John");
  await app.type("text:Surname", "Doe");
  await app.press("Create");
  await app.waitFor("Doe, John");
  await app.type("text:Filter prefix", "M");
  await app.waitUntil(() => !app.shows("Emil, Hans"));
  await app.waitFor("Mustermann, Max");
});

test("simple-component", async () => {
  const app = await open("./simple-component.tsx");
  await app.waitFor("Vegetables");
  await app.waitFor("Whatever else humans are supposed to eat");
});

test("tree", async () => {
  const app = await open("./tree.tsx");
  await app.waitFor("My Tree [+]");
  await app.press("My Tree [+]");
  await app.waitFor("My Tree [-]");
  await app.waitFor("hello");
  await app.press("+");
  await app.waitFor("new stuff");
});

test("grid", async () => {
  const app = await open("./grid.tsx");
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
  const app = await open("./cells.tsx");
  await app.waitFor("A");
  await app.waitFor("19");
});
