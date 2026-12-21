import { expect, test } from "nsh/test";
import { __fire, type __ListenerModifiers } from "nsh-vue";

const mods = (held: Partial<Record<"control" | "alt" | "shift" | "platform", boolean>>) => ({
  control: false, alt: false, shift: false, platform: false, altGraph: false, ...held,
});

/** An element's listener function, as the compiler writes it: one `__fire` per listener. */
const listener = (...listeners: [(...args: any[]) => unknown, __ListenerModifiers][]) =>
  function __l(...args: unknown[]) {
    listeners.forEach(([handler, m], i) => __fire(__l, i, handler, m, args));
  };

test("key modifiers pick the key and the system keys held", () => {
  const seen: string[] = [];
  const enter = listener([(e: { key: string }) => seen.push(e.key), { keys: ["Enter"], mods: ["control"] }]);
  enter({ key: "Enter", modifiers: mods({}) });
  enter({ key: "a", modifiers: mods({ control: true }) });
  enter({ key: "Enter", modifiers: mods({ control: true, shift: true }) });
  expect(seen).toEqual(["Enter"]);

  const exact = listener([() => seen.push("exact"), { keys: ["Escape"], exact: true }]);
  exact({ key: "Escape", modifiers: mods({ shift: true }) });
  exact({ key: "Escape", modifiers: mods({}) });
  expect(seen).toEqual(["Enter", "exact"]);

  const letter = listener([() => seen.push("k"), { keys: ["k"] }]);
  letter({ key: "K", modifiers: mods({ shift: true }) });
  expect(seen).toEqual(["Enter", "exact", "k"]);
});

test(".once runs the first matching event only, per element; .stop stops a touch", () => {
  let n = 0;
  let stopped = 0;
  const row = () => listener([() => n++, { once: true, keys: ["Enter"] }], [() => n += 10, {}]);
  const first = row();
  first({ key: "Tab" });
  first({ key: "Enter" });
  first({ key: "Enter" });
  expect(n).toBe(31);
  row()({ key: "Enter" });
  expect(n).toBe(42);
  listener([() => {}, { stop: true }])({ stopPropagation: () => stopped++ });
  expect(stopped).toBe(1);
});

test("a mouse button modifier runs the listener for that button only", () => {
  const seen: string[] = [];
  const middle = listener([(e: { button: string }) => seen.push(e.button), { button: "middle" }]);
  middle({ button: "back" });
  middle({ button: "middle" });
  expect(seen).toEqual(["middle"]);
});
