import { expect, test } from "nsh/test";
import { computed, isReactive, isReadonly, markRaw, reactive, readonly, shallowReactive } from "nsh-vue";

test("readonly reads the object as it changes, and writes nothing", () => {
  const state = reactive({ n: 1, inner: { m: 2 } });
  const view = readonly(state);
  const sum = computed(() => view.n + view.inner.m);
  expect(sum.value).toBe(3);
  state.n = 10;
  expect(sum.value).toBe(12);
  (view as any).n = 99;
  (view.inner as any).m = 99;
  expect(state.n).toBe(10);
  expect(state.inner.m).toBe(2);
  expect(isReadonly(view)).toBe(true);
  expect(isReadonly(view.inner)).toBe(true);
  expect(isReadonly(state)).toBe(false);
});

test("shallowReactive follows its own keys, not the objects in them", () => {
  const state = shallowReactive({ n: 1, inner: { m: 2 } });
  const n = computed(() => state.n);
  const m = computed(() => state.inner.m);
  expect([n.value, m.value]).toEqual([1, 2]);
  state.n = 5;
  state.inner.m = 7;
  expect(n.value).toBe(5);
  expect(m.value).toBe(2);
  expect(isReactive(state.inner)).toBe(false);
});

test("markRaw keeps an object from being made reactive", () => {
  const big = markRaw({ rows: [1, 2, 3] });
  const state = reactive({ big });
  expect(isReactive(state.big)).toBe(false);
  expect(state.big).toBe(big);
});

test("readonly refuses an array's mutators, and leaves other objects as they are", () => {
  const state = reactive({ items: [1], at: new Date(0), names: new Map([["a", 1]]) });
  const view = readonly(state);
  (view.items as any).push(2);
  expect(state.items.length).toBe(1);
  expect(view.at.getTime()).toBe(0);
  expect(view.names.get("a")).toBe(1);
});
