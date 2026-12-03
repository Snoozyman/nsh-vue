---
name: nsh-vue
description: 'Write Native Shell (NSH) UI as Vue single-file components (.vue) with the nsh-vue nshm: <script setup>, ref, computed, v-if, v-for, v-model, @press, alongside TSX. Use whenever an NSH app has .vue files, imports a .vue file, or the user wants NSH screens or components written in Vue syntax. It is optional: TSX stays the default, and an app can mix .tsx and .vue files.'
---

# Vue single-file components in NSH apps: nsh-vue

nsh-vue compiles `.vue` files to NSH's native JSX. There is no virtual DOM and no Vue runtime. A `ref` is an NSH signal. Use it only when the app has `nsh add nsh-vue` in it or the user asks for Vue syntax. TSX stays the default; `App.tsx` stays the entry and calls `mount`.

## Rules

- Import every NSH tag in the script: `import { View, Text } from "nsh"`, `import { Input } from "nsh/base"`. Tags name imported bindings. Vue's API comes from `"nsh-vue"`.
- Text and `{{ }}` go inside `<Text>`. A string directly in `<View>` is a build error.
- Never destructure `defineProps`: `const { title } = defineProps()` is an error. Write `const props = defineProps(...)` and read `props.title` where it is used. NSH components run once.
- Refs are unwrapped in the template: `{{ count }}`, `@press="count++"`. Use `.value` only in the script.
- `v-for` gives plain values in the template: `item.title`.
- `@press` goes on a `Button` (from `nsh/base`). A `View` has no press event.
- `v-model` on NSH controls (`Input`, `TextArea`, `Select`, `Slider`, ...) binds `value` with `onChange`. `Switch` and `Checkbox` bind `checked`. `Toggle` binds `pressed`. On a `.vue` component it binds `modelValue` with `onUpdateModelValue`.
- Colors are theme tokens (`bg-primary`, `text-foreground`, `rounded-(--radius)`), never hex.
- `<style>` blocks are rejected. Use Tailwind `class` or `:style` objects.
- Not supported: `provide`/`inject`, `nextTick`, `onUpdated`, Options API, `<Transition>`, `<KeepAlive>`, `<Teleport>`, `<Suspense>`, `<component :is>`, `v-show`, `v-html`, `v-once`, `v-memo`, event modifiers (`.stop`, `.prevent`), destructuring in `v-for`.
- Handlers take one event object. `@change="text = $event.value"`.
- Verify with the same commands as TSX: `nsh check`, then `nsh build` (read its warnings), then `nsh test`. Run `nsh run` and look at the screen. `nsh check` does not type-check inside `.vue` files: it sees each one as a component taking any props. The compiler catches unsupported syntax, unknown tags and writes to props at build time, so `nsh build` and `nsh test` are the real check for `.vue` code.

## Example

```vue
<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { computed, ref } from "nsh-vue";

const props = withDefaults(defineProps<{ title: string; count?: number }>(), { count: 0 });

const open = ref(false);
const label = computed(() => `${props.title} (${props.count})`);
</script>

<template>
  <View class="gap-2 rounded-(--radius) bg-card p-3">
    <Button class="rounded-(--radius) px-2 py-1" @press="open = !open">
      <Text class="text-foreground">{{ label }}</Text>
    </Button>
    <Text v-if="open" class="text-muted-foreground">Details</Text>
  </View>
</template>
```
