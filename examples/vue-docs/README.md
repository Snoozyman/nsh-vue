# Vue's examples on NSH

14 of the 20 examples on [vuejs.org/examples](https://vuejs.org/examples/), each a folder, run on NSH with nsh-vue. `examples.test.tsx` drives each one as a user would and checks what the Vue version shows.

```sh
nsh-vue dev    # every example in one window: pick one in the list
nsh-vue test
```

`App.vue` lists the examples and shows the one picked; nsh-vue compiles it to the entry, `App.tsx`. The tests open each example alone through nsh-vue's `.nsh-vue/mount.tsx`, by its component's name (`counter/App.vue` is `CounterApp`).

The scripts are Vue's, unchanged apart from DOM event reads (`e.target.value` is `e.value`). The templates swap browser tags for NSH's (`<div>` → `<View>`, `<button @click>` → `<Button @press>`, `<select>` → `<Select :items>`). Every other change is marked `PORT:` where it is made:

- `<a @click.prevent>` is a `Button`; `<select multiple>` is left out.
- `<progress>` runs from 0 to 1 and NSH's `Progress` from 0 to 100.
- The tree's double click has no NSH equivalent; `v-show` joins the `v-if`.
- The cells' `<input>` focuses with `auto-focus` and saves on submit.
- `cells/store.js` imports from `"vue"`, which `nsh.json` aliases to `nsh-vue`.

Not ported: `svg` and `circle-drawer` (SVG), `markdown` (`v-html`), `modal` and `list-transition` (`<Transition>`, `<Teleport>`), and `fetching-data` (network).

The examples are from [vuejs/docs](https://github.com/vuejs/docs) (`src/examples`), © Yuxi (Evan) You and Vue documentation contributors, under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), and changed as described above.
