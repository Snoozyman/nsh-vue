# Setting up an app

Where the app and the compiled files go, editors, and testing one component. Back to the [README](../README.md).

## The app as `App.vue`

The app itself can be a `.vue` file too. `App.vue` beside `nsh.json` compiles to `App.tsx`, NSH's entry, which mounts it:

```vue
<script setup lang="ts">
import { Window } from "nsh/desktop";
import Todos from "./Todos.vue";
</script>

<template>
  <Window id="main"><Todos /></Window>
</template>
```

- The compiled `App.tsx` ends with `mount(App)`, as `nsh init`'s does. Tests open it as before (`open("./App.tsx")`).
- It goes beside `App.vue` even with an `outDir`, since NSH starts there, and its imports of `.vue` files point into the `outDir`. List `/App.tsx` in `.gitignore` if the compiled files are not committed.
- It is the app, not a component. It takes no fallthrough attributes, and it is left out of `#components` and `.nsh-vue/mount.tsx`, since importing it would mount the app again.
- `App.vue` is the entry only when nothing else is: with a hand-written `App.tsx` (nsh-vue never replaces one), or with an `"entry"` in `nsh.json`, it is an ordinary component. Beside a hand-written `App.tsx`, rename one of them.
- All three examples (`examples/todos`, `examples/features` and `examples/vue-docs`) start from `App.vue`.

Try the example:

```sh
git clone https://github.com/Snoozyman/nsh-vue
cd nsh-vue/examples/todos
cargo install --path ../../compiler
nsh-vue test
```

## Compiled files in a folder of their own

To keep the compiled files out of the app's folders, give them one in `nsh-vue.json`, beside `nsh.json`:

```json
{ "outDir": ".nsh-vue/out" }
```

The folder mirrors the app's: `screens/Home.vue` compiles to `.nsh-vue/out/screens/Home.tsx`. A compiled file's imports of `.vue` files stay as they are, since their files are mirrored too, and its other relative imports (`./store`, an image) point back at the app's files. The app imports its components from `#components`, an index of them that nsh-vue keeps, as Nuxt does:

```tsx
import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { Home } from "#components";

mount(() => <Window id="main"><Home /></Window>);
```

Each component is named after its file (`todo-row.vue` is `TodoRow`); two files of one name are also named by their folders (`screens/Home.vue` is `ScreensHome`).

- nsh-vue keeps `.nsh-vue/components.ts`, the index, and `.nsh-vue/components.d.ts`, which declares it for `nsh check` and editors. It adds `"#components": "./.nsh-vue/components.ts"` to `nsh.json`'s `resolve.alias` for NSH's bundler, and `".nsh-vue/components.d.ts"` to `tsconfig.json`'s `include`. As with `tsconfig.json`, it only adds; when it cannot place the alias it says what to add.
- With `.nsh-vue/out`, everything nsh-vue writes stays in `.nsh-vue/`, which ignores itself in git. Another folder (`"outDir": "generated"`) is not searched for `.vue` files; list it in `.gitignore` yourself.
- Compiled files left beside their `.vue` files from before are removed, as are files in the folder whose `.vue` file is gone. `nsh-vue check` shows the errors of files in the folder at their `.vue` lines.
- Without `nsh-vue.json`, the compiled files stay beside their `.vue` files. Taking `outDir` out again leaves the folder and the alias as they are; delete them.
- `examples/features` is set up this way.

## Editors

VS Code and Zed type `.vue` files with the Vue language server (Volar, the official Vue extension). nsh-vue sets it up on every run:

- It keeps `.nsh-vue/volar.d.ts` in the app (`.nsh-vue/` ignores itself in git). It declares the Vue that Volar types `<script setup>` with, `nsh-vue/volar`: nsh-vue's API and its macros (`defineProps`, `defineEmits`, `defineModel`…). It declares `"vue"` as `nsh-vue`, as the compiler reads it, and the other aliases of `nsh.json`'s `resolve.alias` (`"pinia"`, `"vue-router"`). A `.vue` file is typed as the NSH component it compiles to, with the props it declares, so `defineAsyncComponent(() => import("./Chart.vue"))` types. A TypeScript component that imports one without `lang="ts"` gets an error in the editor under `strict` (TS7016), as TypeScript gives an untyped JavaScript module: give the imported file `lang="ts"`. `nsh-vue check` is not affected.
- It adds to the app's `tsconfig.json` what Volar needs and the file lacks: `"**/*.vue"` and `".nsh-vue/volar.d.ts"` in `include`, after `"**/*.tsx"`, and a `vueCompilerOptions`. It only adds, and leaves alone what the app set, such as its own `vueCompilerOptions`. When there is no `tsconfig.json` it writes NSH's stock one with them. This is the one hand-written file nsh-vue changes; if its `include` has no `"**/*.tsx"`, nsh-vue says what to add instead.

Plain `nsh` runs as before without `.nsh-vue/`: the `tsconfig.json` names no file that must exist.

## Testing one component

`nsh-vue test` runs `nsh test`, so a test opens the app (`open("./App.tsx")`) and presses and reads it as any NSH test does. To test one component alone, open `.nsh-vue/mount.tsx`, an entry nsh-vue keeps that shows the component `host.params.component` names with the props in `host.params.props`. It records what the component emits, as `{ event, args }` in a JSON list, in `app.storage()["nsh-vue:emitted"]`:

```ts
// TodoRow.test.ts
import { open, test } from "nsh/test";

test("a row emits toggle", async () => {
  const app = await open("./.nsh-vue/mount.tsx", {
    host: { params: { component: "TodoRow", props: { todo: { id: 1, title: "Milk", done: false } } } },
  });
  await app.press("Done");
  await app.waitUntil(() => app.storage()["nsh-vue:emitted"] !== undefined);
  const emitted = JSON.parse(app.storage()["nsh-vue:emitted"]); // [{ event: "toggle", args: [] }]
});
```

The props are launch parameters, so they are JSON: no functions, and no slot content. A component that needs those is tested inside the app, or inside a small `.vue` file written for the test. `examples/todos/TodoRow.test.ts` tests a row this way.

Volar checks the script of each `.vue` file, not its template (`"skipTemplateCodegen": true`). It would check a template as Vue's, where `:class` takes an array and `v-model` on `<Input>` binds `modelValue`, and report errors where nsh-vue compiles them to NSH's props. `nsh-vue check` checks templates in the compiled `.tsx`. Imports used only by the template show as unused in the editor; keep them. To have Volar check templates anyway, set `"skipTemplateCodegen": false` in the app's `tsconfig.json`.

