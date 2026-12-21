# nsh-vue

Write [Native Shell (NSH)](https://nsh.dev) apps as Vue single-file components. nsh-vue compiles each `.vue` file to TSX that NSH builds like any other: no virtual DOM, no Vue runtime, and a `ref` is an NSH signal. `.vue` and `.tsx` files mix freely, and `nsh dev`, `check`, `test` and packaging work as before.

## Install

```sh
nsh add github:Snoozyman/nsh-vue@^0.4.1                            # the runtime
cargo install --git https://github.com/Snoozyman/nsh-vue nsh-vue   # the compiler
```

Start a new app whose app is `App.vue`:

```sh
nsh-vue init my-app && cd my-app && nsh-vue dev
```

## Use

`nsh-vue <command>` compiles the app's `.vue` files, then runs `nsh <command>`:

```sh
nsh-vue dev       # hot reload; a saved .vue file recompiles
nsh-vue check     # errors at their .vue lines
nsh-vue test      # also build, run, package, publish…
nsh-vue compile   # only compile (watch: on each change)
```

## Example

```vue
<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { computed, ref } from "nsh-vue";

const count = ref(0);
const doubled = computed(() => count.value * 2);
</script>

<template>
  <View class="gap-3 bg-background p-4">
    <Text class="text-foreground">Taps: {{ count }}, doubled: {{ doubled }}</Text>
    <Button class="rounded-(--radius) bg-primary px-4 py-2" @press="count++">
      <Text class="text-primary-foreground">Tap me</Text>
    </Button>
  </View>
</template>
```

Text always sits inside `<Text>`, and colors are theme tokens. `examples/` has three full apps: `todos`, `features` and `vue-docs`, a port of Vue's own examples.

## Documentation

- [Setting up an app](docs/setup.md): `init` and commands, compiled files, editors, testing a component.
- [Writing components](docs/components.md): how Vue maps to NSH.
- [Reactivity, stores and routing](docs/reactivity.md): refs, hooks, Pinia-style stores, vue-router.
- [Differences from Vue](docs/differences.md): what isn't supported, and errors.

## How it works

The compiler (`compiler/`, Rust on oxc) turns each `.vue` file into one NSH component: the template becomes NSH JSX (`v-if` → `<If>`, `v-for` → `<Each>`). The runtime (`runtime/`) puts Vue's reactivity API on NSH's signals, with Pinia-style stores and the router as modules of their own (`nsh-vue/pinia`, `nsh-vue/router`). nsh-vue compiles ahead of time, so NSH needs no changes ([earlier proposal](https://github.com/longbridge/nsh/issues/4208)).

## License

Apache-2.0.
