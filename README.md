# nsh-vue

Write screens and components of a [Native Shell (NSH)](https://nsh.dev) app as Vue single-file components (`<script setup>`, `ref`, `computed`, `v-if`, `v-for`, `v-model`) alongside TSX. NSH compiles them to its own native JSX, so there is no virtual DOM and no Vue runtime. A `ref` is an NSH signal.

It is an option. TSX apps are unaffected. An app can mix `.tsx` and `.vue` files, and its entry stays `App.tsx`, which calls `mount`.

## Install

```sh
nsh add nsh-vue
```

- Rust (cargo) must be installed. NSH builds the compiler once per app, into `.nsh/languages/vue`.
- The NSH must support language nshm (`"language"` in an nshm's `nsh.json`). That support is new and not in a release yet.

`nsh build`, `nsh test` and `nsh check` work as they do for TSX.

### Try it now

Language nshm support is proposed in [longbridge/nsh#4208](https://github.com/longbridge/nsh/issues/4208) and lives on the [`nshm-languages`](https://github.com/Snoozyman/nsh/tree/nshm-languages) branch until it lands:

```sh
git clone -b nshm-languages https://github.com/Snoozyman/nsh
cargo build --manifest-path nsh/Cargo.toml -p nsh-cli
git clone https://github.com/Snoozyman/nsh-vue
cd nsh-vue/examples/todos
../../../nsh/target/debug/nsh test
```

## A complete example

`App.tsx` is the entry. It imports the component and mounts it:

```tsx
import { mount } from "nsh";
import { Window } from "nsh/desktop";
import Counter from "./Counter.vue";

mount(() => (
  <Window id="main">
    <Counter />
  </Window>
));
```

`Counter.vue` uses `ref`, `computed`, `v-for`, `v-if`, `@press` on a `Button` and `v-model` on an `Input`:

```vue
<script setup lang="ts">
import { Text, View } from "nsh";
import { Button, Input } from "nsh/base";
import { computed, ref } from "nsh-vue";

type Item = { id: number; label: string };

const count = ref(0);
const doubled = computed(() => count.value * 2);
const draft = ref("");
const items = ref<Item[]>([]);

function add() {
  const label = draft.value.trim();
  if (label === "") return;
  items.value.push({ id: Date.now(), label });
  draft.value = "";
}
</script>

<template>
  <View class="gap-3 bg-background p-4">
    <Text class="text-lg font-semibold text-foreground">Taps: {{ count }}, doubled: {{ doubled }}</Text>
    <Button class="rounded-(--radius) bg-primary px-4 py-2 active:opacity-90" @press="count++">
      <Text class="text-primary-foreground">Tap me</Text>
    </Button>

    <Input v-model="draft" placeholder="New item" class="rounded-(--radius) border border-input px-3 py-2 text-foreground" />
    <Button class="rounded-(--radius) bg-primary px-4 py-2 active:opacity-90" @press="add">
      <Text class="text-primary-foreground">Add</Text>
    </Button>

    <Text v-if="items.length === 0" class="text-muted-foreground">Nothing yet.</Text>
    <View v-else class="gap-2">
      <View v-for="item in items" :key="item.id" class="rounded-(--radius) bg-muted p-3">
        <Text class="text-foreground">{{ item.label }}</Text>
      </View>
    </View>
  </View>
</template>
```

Text always sits inside `<Text>`. Colors are theme tokens, not hex.

## How it maps to NSH

| Vue | NSH |
|---|---|
| `ref` | signal |
| `computed` | `computed` |
| `v-if`, `v-else-if`, `v-else` | `<If>` |
| `v-for` | `<Each>` (use a `<List>` with a scoped slot for long lists) |
| `@press` | `onPress` |
| `v-model` on `Input` | `value` + `onChange` |
| `<slot>` | `children` |
| `emit("change", x)` | the `onChange` prop of the component |
| `onUnmounted` | `cleanup` |
| `defineProps` | props, read live as `props.title` |
| `{{ text }}` | text inside `<Text>` |

## Components

- `defineProps<{ title: string; count?: number }>()` or `defineProps(["title"])`. Read each prop as `props.title`.
- `withDefaults(defineProps<Props>(), { count: 0 })` gives defaults for props the parent leaves out.
- `defineEmits<{ change: [value: number] }>()` or `defineEmits(["change"])`. `emit("change", 3)` calls the parent's `@change` listener. The listener prop is `onChange`. `update:modelValue` becomes `onUpdateModelValue`.
- `defineModel<string>()` (prop `modelValue`) or `defineModel<boolean>("open")`. Writing `model.value = x` notifies the parent's `v-model`. Without a `v-model` from the parent, the component keeps the value itself.
- `defineOptions`, `defineExpose` and `defineSlots` are accepted and ignored.

Destructuring the props is an error:

```vue
<script setup lang="ts">
const { title } = defineProps<{ title: string }>(); // error
</script>
```

Destructuring reads the value once. NSH components run once, so `title` would never update. Read `props.title` where you use it.

## Template

- Refs are unwrapped: write `count`, not `count.value`. Props are reachable by name (`{{ title }}`) or as `props.title`. `$props` is the props object and `$emit(...)` emits.
- `{{ expr }}` and text must be inside `<Text>`.
- Tags are PascalCase (`<View>`), or kebab or lowercase (`<my-row>`), which become `MyRow`. Multiple root nodes are allowed.
- `:prop="expr"` binds a live prop. `prop="text"` passes a string. A bare attribute (`disabled`) is `true`. Kebab-case prop names are camelized (`:read-only` becomes `readOnly`). `v-bind="obj"` spreads an object.
- `class="..."` takes static Tailwind classes. `:class` takes a string, array or object (`{ 'bg-primary': on }`) and merges with the static class.
- `:style="{ opacity: busy ? 0.5 : 1 }"` is an NSH style object. Numbers are points. A static `style="..."` string is an error.
- Events: `@press="onPress"` or `v-on:press` becomes `onPress`. Any event name works (`@open-change` becomes `onOpenChange`). Inline statements receive `$event`: `@change="text = $event.value"`, `@press="count++"`. Each handler takes one event object. Event modifiers (`.stop`, `.prevent`, ...) are an error.
- `v-if`, `v-else-if` and `v-else` become `<If>`. The branch is built when its truthiness flips and keeps its state while shown.
- `v-for` takes `item in items`, `(item, index) in items`, `item of items` and `n in 5` (1 to 5). Give `:key="item.id"` when items are replaced by new objects. Destructuring aliases in `v-for` are an error.
- `v-model` depends on the element:

  | Element | Binds | Listener |
  |---|---|---|
  | `Input`, `TextArea`, `Select`, `Slider`, `NumberInput`, `DatePicker`, `Combobox` (from `nsh` or `nsh/*`) | `value` | `onChange` |
  | `Switch`, `Checkbox` | `checked` | `onChange` |
  | `Toggle` | `pressed` | `onChange` |
  | A `.vue` component | `modelValue` | `onUpdateModelValue` |

  `v-model:checked="x"` names the prop explicitly. On a `.vue` component, `v-model:title="t"` binds `title` and `onUpdateTitle`.
- `v-text="expr"` sets the element's text child.
- `ref="input"` with `const input = ref()` in the script gives the element's NSH ref: `input.value?.focus()`.
- Slots: `<slot />` renders `props.children`. `<slot name="header" />` renders the `header` prop. Content inside `<slot>` is the fallback, shown when the parent passes nothing. On the parent side, children of a component tag are its default slot. `<template #header>...</template>` passes the `header` prop. `<template #default="row">` passes a scoped slot, whose arguments are what NSH passes.

## Reactivity

Exported by `nsh-vue`:

- `ref`, `shallowRef`, `isRef`, `unref`, `toValue`, `toRef`, `toRefs`
- `reactive`, `isReactive`, `toRaw`
- `computed` (a getter, or `{ get, set }`)
- `watch` (a ref, a getter, a reactive object or an array of them; options `immediate`, `deep`, `once`; returns a stop function)
- `watchEffect` (returns a stop function)
- `onMounted`, `onUnmounted`, `onBeforeUnmount`
- Types: `Ref`, `ComputedRef`, `MaybeRefOrGetter`, `WatchOptions`

`import { ref } from "vue"` is also accepted in `.vue` files and rewritten to `nsh-vue`.

- `ref(obj)` and `reactive(obj)` make objects and arrays deeply reactive. `todos.value.push(x)` updates the UI.
- `Map`, `Set` and class instances are not made reactive.
- Every `.value` read in a template is an NSH binding. Effects and watchers are disposed with their component.

## Not supported

- `provide`, `inject`, `nextTick`, `onUpdated`, the Options API
- `<style>` blocks (an error). Use Tailwind `class` and theme tokens, or `:style`.
- `<Transition>`, `<KeepAlive>`, `<Teleport>`, `<Suspense>`, `<component :is>`
- `v-show`, `v-html`, `v-once`, `v-memo` (errors)
- Event modifiers (errors), destructuring in `v-for` (error), destructuring props (error), static `style="..."` strings (error)

## Errors

The compiler reports `file:line:column: message` for every unsupported construct. Nothing unsupported is dropped silently.

`nsh check` type-checks the app's TSX. It sees each `.vue` file as a component taking any props, and does not type-check the code inside it. The compiler still rejects unknown tags, writes to props and unsupported syntax at build time.

## How it works

nsh-vue is a language nshm: its `nsh.json` has `"language": "vue"`, and its crate has a binary named `nsh-lang-vue`. NSH builds that binary once per app and runs `nsh-lang-vue compile <file>` on each `.vue` file the app imports. The compiler prints `{ "code", "map" }`: TSX plus a source map into the `.vue` file, which maps the output back to the `.vue` file. NSH's own JSX compiler takes the TSX from there, so a `.vue` file is built the same way as the app's own TSX. The runtime (`nsh-vue`) puts Vue's reactivity API on NSH's signal graph.

## License

Apache-2.0.
