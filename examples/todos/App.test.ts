import { open, test } from "nsh/test";

test("starts empty", async () => {
  const app = await open("./App.tsx");
  await app.waitFor("Nothing to do");
});

test("adds and completes a todo", async () => {
  const app = await open("./App.tsx");
  await app.type("text:What needs doing?", "Buy milk");
  await app.press("Add");
  await app.waitFor("Buy milk");
  await app.waitFor("1 left");
  await app.press("Done");
  await app.waitFor("0 left");
  await app.waitFor("Undo");
  await app.press("Remove");
  await app.waitFor("Nothing to do");
});
