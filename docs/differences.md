# Differences from Vue

What nsh-vue leaves out, what changes from Vue in the browser, and its errors. Back to the [README](../README.md).

## Not supported

- The Options API. Importing a name from `"vue"` that nsh-vue does not have is an error.
- `$refs`, `$el` and Vue's other instance properties in templates (errors; `$props`, `$attrs`, `$emit`, `$slots` and `$event` work)
- `<style>` blocks (an error). Use Tailwind `class` and theme tokens, or `:style`.
- `<KeepAlive>` around anything but one `<component :is>`, `<Transition>` and `<TransitionGroup>` names other than those of Vue's guide (`fade`, `slide-fade`, …) and their `*-class` props, `<Teleport>` to a selector other than `body` and `#id`, and `<Suspense>`'s `timeout`
- `v-show` on a `<template>`, and `v-html` on a `<Text>` or a `.vue` component (errors)
- `.self`, `.capture` and `.native` (errors), `.stop` and `.prevent` on key events (errors), a computed key in a `v-for` pattern (error), a rest or a nested pattern in destructured props (errors), CSS variables and `!important` in a static `style` (errors)

## Coming from Vue in the browser

NSH draws native views, not HTML, so a template written for the browser changes its tags. The compiler names the NSH element for each browser one it meets (`<div> is a browser element, which NSH does not have: use <View>`). All 20 [Vue examples](https://vuejs.org/examples/) run on NSH with their scripts unchanged apart from DOM event reads, by changing tags as below and minding the differences listed after.

| Browser | NSH |
|---|---|
| `<div>`, `<ul>`, `<li>`, `<table>`, `<form>` | `<View>` (`flex-row` for a row) |
| `<p>`, `<span>`, `<h1>`, `<label>` | `<Text>` |
| `<button @click>` | `<Button @press>` (`@click` on NSH's controls is an error) |
| `<input>` | `<Input>`; `type="checkbox"`: `<Checkbox>`, `radio`: `<Radio>`, `range`: `<Slider>`, `number`: `<NumberInput>`, `date`: `<DatePicker>` |
| `<select>` with `<option>`s | `<Select :items="[{ value, title }]">` |
| `<progress :value="0.5">` | `<Progress :value="50">` (0 to 100) |
| `<img>`, `<a>` | `<Image>`, `<Link>` |
| `<svg>` | `<Canvas :draw="(cx) => …">`, drawn with the HTML Canvas 2D API (`Path2D` reads SVG path data); a press on it says where it landed (`e.position`) |

NSH's controls in `nsh/base` have behaviour and no look: a `Slider` draws nothing until its parts have classes. nsh-vue gives `Slider`, `Progress`, `Switch` and `Checkbox` a look in the theme's tokens for each part the element gives no class (`trackClass`, `thumbClass`, …), as the browser gives its inputs one, and a `Switch` or `Checkbox` with no `class` of its own a row with its label. A part class the element gives replaces that part's default, and a `v-bind` object replaces them too. `Radio` has no parts: draw its dot in its content.

Other differences:

- Events carry NSH's payload, not a DOM event: `e.target.value` is `e.value` (`e.text` for `@submit`).
- There is no `alert` or double press, and `<Transition>` and `<TransitionGroup>` take NSH's motions (`enter="fadeIn"`), not CSS classes; `name="fade"` and the other names of Vue's guide play the motions their CSS does.
- A `.js` or `.ts` file that imports from `"vue"` (a store) needs `"resolve": { "alias": { "vue": "nsh-vue" } }` in `nsh.json`; `.vue` files are rewritten without it.
- A component without `lang="ts"` is JavaScript, and `nsh check` skips it, as Vue does.

## Errors

The compiler reports `file:line:column: message` for the Vue it does not support, as listed above.

A tag that names nothing in scope gets the import it needs, or the name it is a typo of:

```
Card.vue:8:6: <Button> is not imported: add `import { Button } from "nsh/base"` to <script setup>
Card.vue:9:6: <Veiw> names nothing: did you mean <View>?
```

The names come from the declarations NSH writes for the app in `.nsh/types`, for its nsh version and its nshm, so they include an nshm's components too. NSH writes them the first time it builds or checks the app; until then the error only says to import the tag.

`nsh-vue check` type-checks the app: it compiles, runs `nsh check` and shows each error in a compiled file at its line and column in the `.vue` file. It runs the `nsh` on the path, or `$NSH`. An error in code the compiler writes around yours keeps its `.tsx` position: the imports it adds, and the component's props type, into which it copies `defineProps<T>()`'s `T` (a typo in `T` is reported in the `.tsx`).

```
Card.vue(13,28): error TS2345: Argument of type 'string' is not assignable to parameter of type 'number'.
Parent.vue(7,6): error TS2322: Type 'number' is not assignable to type 'string'.
```

It checks every `lang="ts"` component like the rest of the app: the script, the template's expressions, the props a parent passes (`defineProps<T>()`'s `T`), and the props and events given to NSH's components. Without a type argument (`defineProps(["title"])`), a component takes any props. A JavaScript component is not checked, so a prop or event that an NSH component does not have passes there unnoticed.

A named slot is a prop of the same name, as it is in NSH: do not give a slot the name of a prop.

