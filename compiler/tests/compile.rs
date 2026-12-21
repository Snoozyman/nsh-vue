//! What `.vue` files compile to, and what the compiler refuses.

fn compile(name: &str, source: &str) -> String {
    match nsh_vue::compile(source, name) {
        Ok(c) => c.code,
        Err(e) => panic!("{}", nsh_vue::render(source, name, &e)),
    }
}

fn refuse(source: &str) -> String {
    match nsh_vue::compile(source, "Bad.vue") {
        Ok(c) => panic!("compiled:\n{}", c.code),
        Err(e) => nsh_vue::render(source, "Bad.vue", &e),
    }
}

fn panel() -> String {
    compile("Panel.vue", include_str!("fixtures/Panel.vue"))
}

#[test]
fn the_component_is_the_default_export() {
    let code = panel();
    assert!(code.contains(
        "export default function Panel(__props: ({ title: string; tone?: Tone; items: string[] }) & { class?: string; style?: unknown; children?: any; header?: any; open?: boolean; onClose?: (...args: []) => void; }"
    ));
    // Imports and module code at the top; `vue` is nsh-vue.
    assert!(code.contains("import { computed, ref, watch, onMounted } from \"nsh-vue\";"));
    // A `.vue` import reads the `.tsx` file it compiles to.
    assert!(code.contains("import Field from \"./Field\";"));
    assert!(code.contains("export type Tone = \"info\" | \"warn\";"));
    let body = &code[code.find("export default").unwrap()..];
    assert!(!body.contains("import "));
}

#[test]
fn macros() {
    let code = panel();
    assert!(code.contains("__props = __defaults(__props, {\n  tone: \"info\",\n});"));
    assert!(code.contains("const props = __props;"));
    assert!(code.contains("const emit = __emits(__props);"));
    assert!(code.contains("const open = __model(__props, \"open\", { default: true });"));
}

#[test]
fn template_names() {
    let code = panel();
    // Refs read `.value`; props through the props object; a composable's
    // result may be a ref.
    assert!(code.contains("Careful, {__str(name.value)}"));
    assert!(code.contains("{__str(__props.title)}"));
    assert!(code.contains("{__str(__unref(now).toLocaleTimeString())}"));
    assert!(code.contains(
        "class={__class(\"gap-2\", { 'bg-muted': loud.value, 'opacity-50': !open.value }, __attrs.class)}"
    ));
}

#[test]
fn control_flow() {
    let code = panel();
    assert!(code.contains(
        "<If when={level.value > 1} else={<If when={name.value} else={<Text class=\"text-muted-foreground\">Who are you?</Text>}>"
    ));
    assert!(code.contains("<Each of={__list(__props.items)} key={(item) => item}>{(item, i) => ("));
    assert!(code.contains("{__str(i() + 1)}. {__str(item())}"));
    assert!(code.contains("{\" & welcome\"}"));
}

#[test]
fn models_and_events() {
    let code = panel();
    // NSH's controls: their prop and `onChange({ prop })`.
    assert!(code.contains(
        "value={name.value} onChange={($event) => { name.value = $event.value.trim()\n}}"
    ));
    assert!(code.contains(
        "checked:translate-x-4\"} checked={loud.value} onChange={($event) => { loud.value = $event.checked\n}} class=\"flex-row items-center gap-2\" />"
    ));
    // A .vue component: Vue's `modelValue` and `onUpdate…`.
    assert!(code.contains(
        "modelValue={name.value} onUpdateModelValue={($event) => { name.value = $event\n}}"
    ));
    assert!(code.contains("open={open.value} onUpdateOpen="));
    assert!(code.contains("onClose={() => { emit('close')\n}}"));
    assert!(code.contains("ref={(el) => (input.value = el)}"));
}

#[test]
fn slots() {
    let code = panel();
    assert!(code.contains(
        "typeof __props.header === \"function\" ? __props.header({ title: __props.title }) : (__props.header ?? (<Text"
    ));
    assert!(code.contains("{__props.children}"));
    assert!(code.contains("<Field label={({ text }: any) => (<Text>{__str(text)}</Text>)}>"));
}

#[test]
fn text_next_to_an_interpolation_keeps_its_space() {
    let code = compile(
        "Left.vue",
        "<script setup>\nimport { Text } from 'nsh'\nimport { ref } from 'nsh-vue'\nconst n = ref(1)\n</script>\n<template>\n  <Text>\n    {{ n }}\n    left\n  </Text>\n</template>",
    );
    assert!(code.contains("{__str(n.value)} left</Text>"), "{code}");
}

#[test]
fn a_source_map_points_into_the_vue_file() {
    let source = include_str!("fixtures/Panel.vue");
    let compiled = nsh_vue::compile(source, "Panel.vue").unwrap();
    let map: serde_json::Value = serde_json::from_str(&compiled.map).unwrap();
    assert_eq!(map["sources"][0], "Panel.vue");
    assert_eq!(map["sourcesContent"][0], source);
    assert!(!map["mappings"].as_str().unwrap().is_empty());
}

#[test]
fn unsupported_input_is_refused() {
    let cases = [
        (
            "<template><View /></template><style>.a {}</style>",
            "<style> is not supported",
        ),
        (
            "<script setup>\nconst [title] = defineProps<{ title: string }>()\n</script>",
            "do not take apart what defineProps() returns",
        ),
        (
            "<script setup>import { View } from 'nsh'</script><template><template v-show=\"x\"><View /></template></template>",
            "v-show on a <template> is not supported",
        ),
        (
            "<script setup>import { View } from 'nsh'</script><template><View @key-down.stop=\"f\" /></template>",
            "`.stop` on a key event is not supported",
        ),
        (
            "<script setup>import { View } from 'nsh'</script><template><View @press.enter=\"f\" /></template>",
            "the key modifier `.enter` is for @key-down and @key-up, not @press",
        ),
        (
            "<script setup>import { View } from 'nsh'</script><template><View style=\"--gap: 4px\" /></template>",
            "the CSS variable `--gap` is not supported",
        ),
        ("<template><Card /></template>", "<Card> is not imported"),
        (
            "<script setup>import { Text } from 'nsh'</script><template><Text v-else /></template>",
            "follows no v-if",
        ),
        (
            "<script setup>import { Text } from 'nsh'</script><template><Text v-for=\"{ [k]: a } in xs\" /></template>",
            "a computed key in a v-for pattern is not supported",
        ),
        (
            "<script setup>import { View } from 'nsh'</script><template><View v-for=\"{ id } in xs\" @press=\"id = 1\" /></template>",
            "`id` is part of a v-for item",
        ),
        (
            "<script setup>import { View } from 'nsh'</script><template><View @press=\"title = 1\" /></template>",
            "`title` is a prop",
        ),
        (
            "<script setup>export const x = 1</script>",
            "<script setup> cannot export",
        ),
    ];
    for (source, expected) in cases {
        let errors = refuse(source);
        assert!(errors.contains(expected), "{source}\n→ {errors}");
        assert!(errors.starts_with("Bad.vue:"), "{errors}");
    }
}

#[test]
fn errors_name_the_line_and_column() {
    let errors = refuse(
        "<script setup>\nimport { View } from 'nsh'\n</script>\n<template>\n  <View v-cloak />\n</template>\n",
    );
    assert!(
        errors.starts_with("Bad.vue:5:9: v-cloak is not supported"),
        "{errors}"
    );
}

#[test]
fn a_comment_between_elements_leaves_no_text() {
    let code = compile(
        "Note.vue",
        "<script setup>\nimport { View } from 'nsh'\n</script>\n<template>\n  <View />\n  <!-- a note -->\n  <View />\n</template>",
    );
    assert!(!code.contains("<View />  <View />"), "{code}");
}

#[test]
fn html_elements_name_what_nsh_has_instead() {
    let errors = refuse("<template><div><input type=\"checkbox\"></div></template>");
    assert!(
        errors.contains("<div> is a browser element, which NSH does not have: use <View>"),
        "{errors}"
    );
    let errors = refuse(
        "<script setup>import { Button } from 'nsh/base'</script><template><Button @click=\"f\" /></template>",
    );
    assert!(errors.contains("write @press"), "{errors}");
}

#[test]
fn checkbox_and_radio_values_bind_as_in_vue() {
    let code = compile(
        "Pick.vue",
        "<script setup lang=\"ts\">\nimport { Checkbox, Radio } from 'nsh/base'\nimport { ref } from 'vue'\nconst names = ref<string[]>([])\nconst picked = ref('')\n</script>\n<template>\n  <Checkbox value=\"Jack\" v-model=\"names\" />\n  <Radio value=\"One\" v-model=\"picked\" />\n</template>",
    );
    assert!(
        code.contains("indicatorClass={\"size-4 rounded-sm border border-primary checked:bg-primary\"} checked={names.value.includes(\"Jack\")}"),
        "{code}"
    );
    assert!(
        code.contains("<Radio checked={picked.value === \"One\"}"),
        "{code}"
    );
    assert!(!code.contains("@ts-nocheck"), "{code}");
}

#[test]
fn a_javascript_component_is_not_type_checked() {
    let code = compile(
        "Plain.vue",
        "<script setup>\nconst a = 1\n</script>\n<template></template>",
    );
    assert!(code.contains("// @ts-nocheck"), "{code}");
}

#[test]
fn a_component_renders_itself_by_its_name() {
    let code = compile(
        "TreeItem.vue",
        "<script setup>\nimport { View } from 'nsh'\nconst props = defineProps({ model: Object })\n</script>\n<template><View><TreeItem v-for=\"m in model.children\" :model=\"m\" /></View></template>",
    );
    assert!(code.contains("<TreeItem model={m()}"), "{code}");
}

#[test]
fn void_elements_need_no_end_tag() {
    let errors = refuse("<template><input></template>");
    assert!(errors.contains("<input> is a browser element"), "{errors}");
}

/// Where `needle` (the `nth` one) is in `code`, as a 0-based line and
/// UTF-16 column.
fn position(code: &str, needle: &str, nth: usize) -> (u32, u32) {
    let at = code.match_indices(needle).nth(nth).expect(needle).0;
    let line = code[..at].matches('\n').count() as u32;
    let start = code[..at].rfind('\n').map_or(0, |i| i + 1);
    (line, code[start..at].encode_utf16().count() as u32)
}

#[test]
fn positions_map_back_to_the_vue_file() {
    let source = "<script setup lang=\"ts\">
import { Text, View } from \"nsh\"
import { Button } from \"nsh/base\"
import { ref } from \"nsh-vue\"

const props = defineProps<{ title: string }>()
const count = ref(0)
const bad: number = \"x\"
</script>

<template>
  <View>
    <Text>{{ count.toFixed(\"a\") }}</Text>
    <Button
      class=\"p-2\"
      :disabled=\"count.nope\"
      @press=\"count = 'str'\"
    ><Text>Add</Text></Button>
    <Text>{{
      props.title.nope
    }}</Text>
  </View>
</template>
";
    let compiled = nsh_vue::compile(source, "Card.vue").unwrap();
    let code = &compiled.code;
    let back = |needle: &str, nth: usize| {
        let (line, column) = position(code, needle, nth);
        compiled
            .original(source, line, column)
            .map(|(l, c)| (l + 1, c + 1))
    };
    // As `nsh check` reports them, 1-based: the script, an interpolation
    // (after `count` became `count.value`), a prop, a handler, a prop's name
    // and a line of a multi-line expression.
    assert_eq!(back("bad", 0), Some((8, 7)));
    assert_eq!(back("\"a\"", 0), Some((13, 28)));
    assert_eq!(back("nope", 0), Some((16, 24)));
    assert_eq!(back("count.value = 'str'", 0), Some((17, 15)));
    assert_eq!(back("disabled", 0), Some((16, 8)));
    assert_eq!(back("nope", 1), Some((20, 19)));
    // The compiler's own code has no place in the .vue file.
    assert_eq!(back("export default function", 0), None);
}

#[test]
fn unknown_tags_name_the_import_or_the_typo() {
    let components = nsh_vue::Components::from_declarations([
        (
            "nsh",
            "export declare function View(props: ViewProps): JSX.Element;\n",
        ),
        (
            "nsh/base",
            "export declare const Button: ((props: ButtonProps) => JSX.Element);\n\
             export declare const DatePicker: ((props: DatePickerProps) => JSX.Element);\n",
        ),
    ]);
    let source = "<script setup>
import { View } from \"nsh\"
import Card from \"./Card.vue\"
</script>

<template>
  <View>
    <Button />
    <Veiw />
    <Crad />
    <date-picker />
    <Sidebar />
  </View>
</template>
";
    let errors = match nsh_vue::compile_with(source, "Bad.vue", Some(&components)) {
        Ok(c) => panic!("compiled:\n{}", c.code),
        Err(e) => nsh_vue::render(source, "Bad.vue", &e),
    };
    for expected in [
        "Bad.vue:8:6: <Button> is not imported: add `import { Button } from \"nsh/base\"` to <script setup>",
        "Bad.vue:9:6: <Veiw> names nothing: did you mean <View>?",
        "Bad.vue:10:6: <Crad> names nothing: did you mean <Card>?",
        "Bad.vue:11:6: <date-picker> is not imported: add `import { DatePicker } from \"nsh/base\"` to <script setup>",
        "Bad.vue:12:6: <Sidebar> names nothing: no NSH component has that name",
    ] {
        assert!(errors.contains(expected), "{expected}\n{errors}");
    }
}

#[test]
fn vue_instance_properties_are_errors() {
    let errors = refuse(
        "<script setup>\nimport { Text } from \"nsh\"\n</script>\n<template><Text>{{ $el.x }}</Text></template>\n",
    );
    assert!(errors.contains("`$el` is not supported"), "{errors}");
    let errors = refuse(
        "<script setup>\nimport { Text } from \"nsh\"\n</script>\n<template><Text>{{ $refs.a }}</Text></template>\n",
    );
    assert!(
        errors.contains("`$refs` is not supported: declare `const el = ref()`"),
        "{errors}"
    );
}

#[test]
fn positions_after_multi_line_macros_and_in_class_and_text() {
    let source = "<script setup lang=\"ts\">
import { Text, View } from \"nsh\"

const props = withDefaults(defineProps<{
  title: string
  tone?: string
}>(), {
  tone: \"plain\",
})
const late: number = \"x\"
</script>

<template>
  <View
    :class=\"props.tone.nope\"
    class=\"p-2\"
  >
    <Text v-text=\"props.title.gone\" />
  </View>
</template>
";
    let compiled = nsh_vue::compile(source, "Card.vue").unwrap();
    let code = &compiled.code;
    let back = |needle: &str| {
        let (line, column) = position(code, needle, 0);
        compiled
            .original(source, line, column)
            .map(|(l, c)| (l + 1, c + 1))
    };
    assert_eq!(back("late"), Some((10, 7)));
    assert_eq!(back("nope"), Some((15, 24)));
    assert_eq!(back("gone"), Some((18, 31)));
}

#[test]
fn a_ref_on_a_vue_component_is_an_error() {
    let errors = refuse(
        "<script setup>\nimport { ref } from \"vue\"\nimport Card from \"./Card.vue\"\nconst card = ref()\n</script>\n<template><Card ref=\"card\" /></template>\n",
    );
    assert!(
        errors.contains("Bad.vue:6:17: `ref` on a .vue component is not supported"),
        "{errors}"
    );
}

/// The props type of a component whose `<script setup>` is `script`.
fn props_of(script: &str) -> String {
    let source = format!(
        "<script setup lang=\"ts\">\nimport {{ Text }} from \"nsh\"\ndefineProps<{{ label: string }}>()\n{script}\n</script>\n<template><Text>x</Text><Text>y</Text></template>\n"
    );
    // Two roots: no attributes fall through, so the type is the declared one.
    let code = compile("Row.vue", &source);
    let start = code.find("function Row(__props: ").unwrap() + "function Row(__props: ".len();
    let end = code[start..].find(") {\n").unwrap();
    code[start..start + end].to_owned()
}

#[test]
fn a_parent_may_pass_the_listener_of_each_declared_event() {
    assert_eq!(
        props_of("defineEmits<{ change: [value: string]; \"item-click\": [] }>()"),
        "({ label: string }) & { class?: string; style?: unknown; onChange?: (...args: [value: string]) => void; onItemClick?: (...args: []) => void; }"
    );
    assert_eq!(
        props_of("const emit = defineEmits<{ (e: \"update:value\", n: number): void }>()"),
        "({ label: string }) & { class?: string; style?: unknown; onUpdateValue?: (...args: [n: number]) => void; }"
    );
    assert_eq!(
        props_of("defineEmits([\"save\"])"),
        "({ label: string }) & { class?: string; style?: unknown; onSave?: (...args: any[]) => void; }"
    );
}

#[test]
fn without_events_the_props_are_the_declared_ones() {
    // So the component fits `(props: P) => JSX.Element` (a node view).
    assert_eq!(
        props_of(""),
        "({ label: string }) & { class?: string; style?: unknown; }"
    );
}

#[test]
fn events_nsh_vue_cannot_name_take_any_listener() {
    assert_eq!(
        props_of("type Emits = { change: [] }\ndefineEmits<Emits>()"),
        "({ label: string }) & { class?: string; style?: unknown; [listener: `on${string}`]: ((...args: any[]) => void) | undefined; }"
    );
}

#[test]
fn a_slot_takes_v_if_and_v_for() {
    let code = compile(
        "Card.vue",
        "<script setup lang=\"ts\">\nimport { View } from \"nsh\";\ndefineProps<{ open: boolean; rows: { id: number }[] }>();\n</script>\n<template>\n  <View>\n    <slot v-if=\"open\" name=\"header\" />\n    <slot v-else name=\"empty\">fallback</slot>\n    <slot v-for=\"row in rows\" :key=\"row.id\" name=\"row\" v-bind=\"row\" :extra=\"1\" />\n  </View>\n</template>\n",
    );
    assert!(
        code.contains(
            "<If when={__props.open} else={<>{__props.empty ?? (<>fallback</>)}</>}>{(__v1) => (<>{__props.header}</>)}</If>"
        ),
        "{code}"
    );
    assert!(code.contains("<Each of={__list(__props.rows)} key={(row) => row.id}>{(row) => (<>{typeof __props.row === \"function\" ? __props.row({ ...row(), extra: 1 }) : __props.row}</>)}</Each>"), "{code}");
    assert!(
        code.contains("{ class?: string; style?: unknown; empty?: any; header?: any; row?: any; }"),
        "{code}"
    );
}

#[test]
fn dollar_slots_asks_whether_a_slot_is_there() {
    let code = compile(
        "Card.vue",
        "<script setup lang=\"ts\">\nimport { View } from \"nsh\";\ndefineProps<{ title?: string }>();\n</script>\n<template>\n  <View v-if=\"$slots.footer || $slots.default\"><slot name=\"footer\" /></View>\n</template>\n",
    );
    assert!(
        code.contains("<If when={__slots(__props).footer || __slots(__props).default}>"),
        "{code}"
    );
    assert!(code.contains("({ title?: string }) & { class?: string; style?: unknown; children?: any; footer?: any; }"), "{code}");
    assert!(
        code.contains("import { __attrsOf, __class, __component, __slots } from \"nsh-vue\";"),
        "{code}"
    );
}

#[test]
fn v_show_hides_with_a_class() {
    let code = compile(
        "Card.vue",
        "<script setup lang=\"ts\">\nimport { View } from \"nsh\";\nimport { ref } from \"vue\";\nconst open = ref(true);\n</script>\n<template>\n  <View v-show=\"open\" />\n  <View class=\"flex p-2\" :class=\"{ a: open }\" v-show=\"!open\" />\n</template>\n",
    );
    assert!(
        code.contains("<View class={__class(!(open.value) && \"hidden\")} />"),
        "{code}"
    );
    assert!(
        code.contains("<View class={__class(\"flex p-2\", { a: open.value }, !(!open.value) && \"hidden\")} />"),
        "{code}"
    );
}

#[test]
fn the_setup_returns_its_template() {
    // `__component` calls the template under what the setup provided.
    let code = panel();
    assert!(
        code.contains("return __component(__props, () => {"),
        "{code}"
    );
    assert!(code.contains("  return () => (\n"), "{code}");
}

#[test]
fn provide_inject_and_next_tick_are_imported() {
    let code = compile(
        "Tabs.vue",
        "<script setup lang=\"ts\">\nimport { View } from \"nsh\";\nimport { provide, inject, nextTick, useSlots, type InjectionKey } from \"vue\";\nconst key: InjectionKey<string> = Symbol();\nprovide(key, \"a\");\nconst theme = inject(\"theme\", \"light\");\nconst slots = useSlots();\nnextTick(() => {});\n</script>\n<template>\n  <View />\n</template>\n",
    );
    assert!(
        code.contains(
            "import { provide, inject, nextTick, useSlots, type InjectionKey } from \"nsh-vue\";"
        ),
        "{code}"
    );
}

#[test]
fn v_for_patterns_read_the_item_where_they_are_used() {
    let code = compile(
        "Users.vue",
        "<script setup lang=\"ts\">\nimport { Text } from 'nsh'\nconst fallback = 'none'\n</script>\n<template>\n  <Text v-for=\"({ id, user: { name, tags = [fallback] }, ...rest }, i) in users\" :key=\"id\">{{ i }} {{ name }} {{ tags }} {{ rest }}</Text>\n  <Text v-for=\"[first, , third, ...others] of rows\">{{ first }}{{ third }}{{ others }}</Text>\n</template>",
    );
    assert!(
        code.contains(
            "<Each of={__list(__props.users)} key={(__item1) => __item1.id}>{(__item1, i) => ("
        ),
        "{code}"
    );
    assert!(code.contains("{__str(__item1().user.name)}"), "{code}");
    assert!(
        code.contains("{__str(__fallback(__item1().user.tags, () => ([fallback])))}"),
        "{code}"
    );
    assert!(
        code.contains("{__str(__omit(__item1(), [\"id\", \"user\"]))}"),
        "{code}"
    );
    assert!(
        code.contains("{__str(__item2()[0])}{__str(__item2()[2])}{__str(__item2().slice(3))}"),
        "{code}"
    );
}

#[test]
fn event_modifiers_wrap_the_listener() {
    let code = compile(
        "Keys.vue",
        "<script setup>\nimport { View } from 'nsh'\nimport { ref } from 'nsh-vue'\nconst n = ref(0)\n</script>\n<template>\n  <View @press.once.stop.prevent=\"n++\" @keydown.ctrl.page-down.exact=\"n--\" @key-down=\"stop\" @submit.prevent=\"go\" @touch-start.stop=\"go\" />\n</template>",
    );
    assert!(code.contains("onPress={function __l(...__args: any[]) { __fire(__l, 0, () => { n.value++\n}, { once: true }, __args); }}"), "{code}");
    assert!(
        code.contains("__fire(__l, 0, () => { n.value--\n}, { exact: true, keys: [\"PageDown\"], mods: [\"control\"] }, __args); __fire(__l, 1, __props.stop, {}, __args); }}"),
        "{code}"
    );
    assert!(code.contains("onSubmit={__props.go}"), "{code}");
    assert!(code.contains("onTouchStart={function __l(...__args: any[]) { __fire(__l, 0, __props.go, { stop: true }, __args); }}"), "{code}");
}

#[test]
fn destructured_props_read_their_props() {
    let code = compile(
        "Badge.vue",
        "<script setup lang=\"ts\">\nimport { Text } from 'nsh'\nimport { computed } from 'nsh-vue'\nconst { label, count = 0, tone: color = 'gray' } = defineProps<{ label: string; count?: number; tone?: string }>()\nconst text = computed(() => `${label} ${count}`)\n</script>\n<template>\n  <Text :class=\"color\">{{ text }} {{ label }} {{ color }}</Text>\n</template>",
    );
    assert!(
        code.contains("const text = computed(() => `${__props.label} ${__props.count}`)"),
        "{code}"
    );
    assert!(code.contains("{ count: 0, tone: 'gray' }"), "{code}");
    assert!(code.contains("__str(__props.label)"), "{code}");
    assert!(code.contains("__str(__props.tone)"), "{code}");
    assert!(code.contains("tone?: string"), "{code}");
}

#[test]
fn a_style_string_is_a_style_object() {
    let code = compile(
        "Styled.vue",
        "<script setup>\nimport { Text, View } from 'nsh'\nimport { ref } from 'nsh-vue'\nconst dim = ref(false)\n</script>\n<template>\n  <View>\n    <Text style=\"color: red; font-size: 14px; opacity: .5; width: 50%;\">a</Text>\n    <Text style=\"padding: 4px\" :style=\"{ opacity: dim ? 0.5 : 1 }\">b</Text>\n  </View>\n</template>",
    );
    assert!(
        code.contains(
            "<Text style={{ color: \"red\", fontSize: 14, opacity: .5, width: \"50%\" }}>"
        ),
        "{code}"
    );
    assert!(
        code.contains("<Text style={[{ padding: 4 }, { opacity: dim.value ? 0.5 : 1 }, ]}>"),
        "{code}"
    );
}

#[test]
fn mouse_button_modifiers_pick_the_event() {
    let code = compile(
        "Buttons.vue",
        "<script setup>\nimport { View } from 'nsh'\nimport { ref } from 'nsh-vue'\nconst n = ref(0)\n</script>\n<template>\n  <View @press.right=\"n++\" @press.middle=\"n--\" @press.left.passive=\"n = 0\" @mouse-up.right=\"n = 1\" />\n  <View @press.stop />\n</template>",
    );
    assert!(
        code.contains("onContextMenu={() => { n.value++\n}}"),
        "{code}"
    );
    assert!(code.contains("onAuxClick={function __l(...__args: any[]) { __fire(__l, 0, () => { n.value--\n}, { button: \"middle\" }, __args); }}"), "{code}");
    assert!(code.contains("onPress={() => { n.value = 0\n}}"), "{code}");
    assert!(code.contains("onMouseUp={function __l(...__args: any[]) { __fire(__l, 0, () => { n.value = 1\n}, { button: \"right\" }, __args); }}"), "{code}");
    assert!(code.contains("<View onPress={() => {}} />"), "{code}");
    for (source, message) in [
        (
            "<View @press.capture=\"f\" />",
            "`.capture` is not supported",
        ),
        ("<View @press.self=\"f\" />", "`.self` is not supported"),
        ("<View @press.native=\"f\" />", "`.native` is gone in Vue 3"),
        (
            "<View @mouse-move.left=\"f\" />",
            "the mouse button modifier `.left` is for @press, @mouse-up and @aux-click, not @mouse-move",
        ),
    ] {
        let source = format!(
            "<script setup>import {{ View }} from 'nsh'</script><template>{source}</template>"
        );
        assert!(refuse(&source).contains(message), "{source}");
    }
}

#[test]
fn component_is_names_the_component_to_make() {
    let code = compile(
        "Switcher.vue",
        "<script setup>\nimport Row from './Row.vue'\nimport { ref } from 'nsh-vue'\nconst current = ref(Row)\n</script>\n<template>\n  <component :is=\"current\" title=\"a\" @close=\"current = null\" />\n  <component is=\"Row\" :title=\"1\" />\n</template>",
    );
    assert!(code.contains("<__Dynamic is={current.value} title={\"a\"} onClose={() => { current.value = null\n}} __named={{ Row, Switcher }} />"), "{code}");
    assert!(code.contains("<Row title={1} />"), "{code}");
    assert!(
        code.contains("import { __Dynamic, __component } from \"nsh-vue\";"),
        "{code}"
    );
}

#[test]
fn v_once_and_v_memo_read_values_untracked() {
    let code = compile(
        "Frozen.vue",
        "<script setup>\nimport { Text, View } from 'nsh'\nimport { ref } from 'nsh-vue'\nconst n = ref(0)\nconst k = ref(0)\n</script>\n<template>\n  <View v-once :title=\"n\"><Text>{{ n }}</Text></View>\n  <Text v-memo=\"[k]\" @press=\"n++\">{{ n }}</Text>\n  <Text>{{ n }}</Text>\n</template>",
    );
    assert!(
        code.contains("<View title={__once(() => (n.value))}>"),
        "{code}"
    );
    assert!(
        code.contains("<Text>{__str(__once(() => (n.value)))}</Text>"),
        "{code}"
    );
    assert!(code.contains("<__Memo deps={() => [k.value]}>{(__m1) => (<Text onPress={() => { n.value++\n}}>{__str(__memo(__m1, () => (n.value)))}</Text>)}</__Memo>"), "{code}");
    assert!(code.contains("<Text>{__str(n.value)}</Text>"), "{code}");
}

#[test]
fn attributes_fall_through_to_the_root_element() {
    // An interface of the file, with what it extends: its keys are props.
    let code = compile(
        "Chip.vue",
        "<script setup lang=\"ts\">\nimport { View } from 'nsh'\ninterface Base { tone?: string }\ninterface Props extends Base { label: string }\ndefineProps<Props & { size?: number }>()\nconst model = defineModel<boolean>('open')\ndefineEmits<{ close: [] }>()\n</script>\n<template>\n  <View class=\"p-2\" :style=\"{ opacity: 1 }\"><slot name=\"icon\" /></View>\n</template>",
    );
    assert!(
        code.contains("const __attrs = __attrsOf(__props, [\"children\", \"icon\", \"label\", \"onClose\", \"onUpdateOpen\", \"open\", \"size\", \"tone\"]);"),
        "{code}"
    );
    assert!(
        code.contains("<View {...__attrs} style={[{ opacity: 1 }, __attrs.style]} class={__class(\"p-2\", __attrs.class)}>"),
        "{code}"
    );
    // A parent passes the other attributes typed as the root element's props.
    assert!(code.contains("& Partial<Omit<Parameters<typeof View>[0], keyof (Props & { size?: number }) | keyof { class?: string; style?: unknown; icon?: any; open?: boolean; onClose?: (...args: []) => void; }>>) {"), "{code}");
    // `defineProps(["a"])`, `$attrs` in the template, and no fallthrough.
    let code = compile(
        "Field.vue",
        "<script setup>\nimport { Input, View } from 'nsh'\ndefineOptions({ inheritAttrs: false })\ndefineProps(['label'])\n</script>\n<template>\n  <View><Input v-bind=\"$attrs\" /></View>\n</template>",
    );
    assert!(
        code.contains("const __attrs = __attrsOf(__props, [\"children\", \"label\"]);"),
        "{code}"
    );
    assert!(code.contains("<View>"), "{code}");
    assert!(code.contains("<Input {...__attrs} />"), "{code}");
    // A type nsh-vue cannot read: `class` and `style` alone fall through.
    let code = compile(
        "Imported.vue",
        "<script setup lang=\"ts\">\nimport { View } from 'nsh'\nimport type { Props } from './types'\ndefineProps<Props>()\n</script>\n<template>\n  <View />\n</template>",
    );
    assert!(
        code.contains("const __attrs = __attrsOf(__props, null);"),
        "{code}"
    );
    // Several roots: nothing falls through, and no `__attrs` is made.
    let code = compile(
        "Two.vue",
        "<script setup>\nimport { View } from 'nsh'\n</script>\n<template>\n  <View />\n  <View />\n</template>",
    );
    assert!(!code.contains("__attrs"), "{code}");
}

#[test]
fn attrs_of_a_type_nsh_vue_cannot_read_are_an_error() {
    let errors = refuse(
        "<script setup lang=\"ts\">\nimport { Text } from 'nsh'\nimport type { Props } from './types'\ndefineProps<Props>()\n</script>\n<template><Text>{{ $attrs.x }}</Text></template>",
    );
    assert!(errors.contains("$attrs needs the props this component declares, and nsh-vue cannot name the keys of `Props`"), "{errors}");
}

#[test]
fn teleport_goes_to_the_layer_above_the_page() {
    let code = compile(
        "Toast.vue",
        "<script setup>\nimport { Text } from 'nsh'\n</script>\n<template>\n  <Teleport to=\"body\" :disabled=\"off\" defer><Text>Hi</Text></Teleport>\n</template>",
    );
    assert!(
        code.contains("<__Teleport to={\"body\"} disabled={__props.off}>")
            && code.contains("</__Teleport>"),
        "{code}"
    );
    assert!(!code.contains("__attrs"), "{code}");
    let errors = refuse(
        "<script setup>\nimport { Text } from 'nsh'\n</script>\n<template><Teleport to=\"div\"><Text>Hi</Text></Teleport></template>",
    );
    assert!(
        errors.contains("<Teleport> goes to `body`, NSH's layer above the page, or to `#id`"),
        "{errors}"
    );
}

#[test]
fn transition_takes_over_its_childs_condition() {
    let script = "<script setup>\nimport { Text } from 'nsh'\nimport { ref } from 'vue'\nconst open = ref(true)\nconst n = ref(0)\n</script>\n";
    let code = compile(
        "Note.vue",
        &format!(
            "{script}<template>\n  <Transition enter=\"fadeInUp\" :leave=\"{{ keyframes: {{ opacity: [1, 0] }} }}\" appear @after-leave=\"n++\">\n    <Text v-if=\"open\" :style=\"{{ padding: 4 }}\">Hi</Text>\n  </Transition>\n</template>"
        ),
    );
    for part in [
        "<__Transition enter=\"fadeInUp\" leave={{ keyframes: { opacity: [1, 0] } }} appear onAfterLeave=",
        "when={() => (open.value) ? 0 : null}>{(__t1) => <Text style={[{ padding: 4 }, __t1.style]}>Hi</Text>}</__Transition>",
    ] {
        assert!(code.contains(part), "{part}\n{code}");
    }
    let chain = compile(
        "Panes.vue",
        &format!(
            "{script}<template>\n  <Transition mode=\"out-in\">\n    <Text v-if=\"n === 0\">A</Text>\n    <Text v-else-if=\"n === 1\">B</Text>\n    <Text v-else>C</Text>\n  </Transition>\n</template>"
        ),
    );
    assert!(
        chain.contains("when={() => (n.value === 0) ? 0 : (n.value === 1) ? 1 : 2}"),
        "{chain}"
    );
    assert!(
        chain.contains(
            "__t1.branch === 0 ? (<Text style={[__t1.style]}>A</Text>) : __t1.branch === 1 ? ("
        ),
        "{chain}"
    );
    let show = compile(
        "Peek.vue",
        &format!(
            "{script}<template>\n  <Transition>\n    <Text v-show=\"open\" class=\"p-1\">Hi</Text>\n  </Transition>\n</template>"
        ),
    );
    assert!(
        show.contains("when={() => (open.value) ? 0 : null} keep>"),
        "{show}"
    );
    assert!(
        show.contains("class={__class(\"p-1\", !__t1.shown() && \"hidden\")}"),
        "{show}"
    );
    assert!(!show.contains("__attrs"), "{show}");

    for (template, error) in [
        (
            "<Transition name=\"spin\"><Text v-if=\"open\">Hi</Text></Transition>",
            "<Transition> plays NSH's motions, not CSS classes: `name` is one of fade",
        ),
        (
            "<Transition enter-active-class=\"a\"><Text v-if=\"open\">Hi</Text></Transition>",
            "`enter-active-class` on <Transition> is not supported",
        ),
        (
            "<Transition @enter=\"n++\"><Text v-if=\"open\">Hi</Text></Transition>",
            "<Transition> has no `enter` event in nsh-vue",
        ),
        (
            "<Transition><Text v-if=\"open\">A</Text><Text v-else>B</Text></Transition>",
            "needs `mode=\"out-in\"`",
        ),
        (
            "<Transition mode=\"in-out\"><Text v-if=\"open\">A</Text></Transition>",
            "nsh-vue has no `in-out`",
        ),
        (
            "<Transition><Text>A</Text><Text>B</Text></Transition>",
            "<Transition> moves one element",
        ),
        (
            "<Transition><template v-if=\"open\"><Text>A</Text></template></Transition>",
            "a <template> makes no element to move",
        ),
        (
            "<Transition><Text :key=\"n\">A</Text></Transition>",
            "a `:key` change under <Transition> is not supported",
        ),
        (
            "<Transition><Text v-for=\"i in 3\">A</Text></Transition>",
            "v-for under <Transition> moves each row: use <TransitionGroup>",
        ),
    ] {
        let errors = refuse(&format!("{script}<template>{template}</template>"));
        assert!(errors.contains(error), "{template}\n{errors}");
    }
}

#[test]
fn transition_group_moves_the_rows_of_its_v_for() {
    let script = "<script setup>\nimport { Text } from 'nsh'\nimport { ref } from 'vue'\nconst items = ref([{ id: 1, name: 'a' }])\nconst n = ref(0)\n</script>\n";
    let code = compile(
        "List.vue",
        &format!(
            "{script}<template>\n  <TransitionGroup enter=\"fadeInUp\" move=\"spring\" @after-leave=\"n++\">\n    <Text v-for=\"(item, i) in items\" :key=\"item.id\" class=\"p-1\">{{{{ i }}}} {{{{ item.name }}}}</Text>\n  </TransitionGroup>\n</template>"
        ),
    );
    for part in [
        "<__TransitionGroup enter=\"fadeInUp\" move=\"spring\" onAfterLeave=",
        " of={__list(items.value)} key={(item) => item.id}>{(item, i, __g1) => (",
        "style={[__g1.style]}",
        ")}</__TransitionGroup>",
    ] {
        assert!(code.contains(part), "{part}\n{code}");
    }
    assert!(!code.contains("<Each"), "{code}");
    // A pattern, no index.
    let pattern = compile(
        "Names.vue",
        &format!(
            "{script}<template><TransitionGroup><Text v-for=\"{{ id, name }} in items\" :key=\"id\">{{{{ name }}}}</Text></TransitionGroup></template>"
        ),
    );
    assert!(pattern.contains("{(__item2, __i3, __g1) => ("), "{pattern}");
    // `tag`: the element the rows go in, with the group's other attributes.
    let tagged = compile(
        "Tagged.vue",
        &format!(
            "{}<template><View><TransitionGroup tag=\"View\" class=\"gap-2\" :style=\"{{ opacity: 1 }}\" enter=\"fadeIn\"><Text v-for=\"i in items\" :key=\"i.id\">A</Text></TransitionGroup></View></template>",
            script.replace("{ Text }", "{ Text, View }")
        ),
    );
    assert!(tagged.contains("<View style={{ opacity: 1 }} class=\"gap-2\">\n        <__TransitionGroup enter=\"fadeIn\""), "{tagged}");
    assert!(
        tagged.contains(")}</__TransitionGroup>\n      </View>"),
        "{tagged}"
    );

    for (template, error) in [
        (
            "<TransitionGroup><Text>A</Text></TransitionGroup>",
            "<TransitionGroup> moves the rows of one `v-for`",
        ),
        (
            "<TransitionGroup><Text v-for=\"i in 3\">A</Text></TransitionGroup>",
            "needs a `:key`",
        ),
        (
            "<TransitionGroup><template v-for=\"i in 3\" :key=\"i\"><Text>A</Text></template></TransitionGroup>",
            "makes no one element to move per row",
        ),
        (
            "<TransitionGroup tag=\"ul\"><Text v-for=\"i in 3\" :key=\"i\">A</Text></TransitionGroup>",
            "<ul> is a browser element",
        ),
        (
            "<TransitionGroup name=\"spin\"><Text v-for=\"i in 3\" :key=\"i\">A</Text></TransitionGroup>",
            "not CSS classes",
        ),
        (
            "<TransitionGroup move=\"bounce\"><Text v-for=\"i in 3\" :key=\"i\">A</Text></TransitionGroup>",
            "`move` is a layout animation",
        ),
        (
            "<TransitionGroup @enter=\"n++\"><Text v-for=\"i in 3\" :key=\"i\">A</Text></TransitionGroup>",
            "<TransitionGroup> has no `enter` event",
        ),
    ] {
        let errors = refuse(&format!("{script}<template>{template}</template>"));
        assert!(errors.contains(error), "{template}\n{errors}");
    }
}

#[test]
fn pinia_imports_read_nsh_vue_s_stores() {
    let code = compile(
        "Cart.vue",
        "<script setup>\nimport { Text } from 'nsh'\nimport { storeToRefs } from 'pinia'\nimport { useCart } from './stores'\nconst { count } = storeToRefs(useCart())\n</script>\n<template><Text>{{ count }}</Text></template>",
    );
    assert!(
        code.contains("import { storeToRefs } from \"nsh-vue/pinia\";"),
        "{code}"
    );
    let errors = refuse(
        "<script setup>\nimport { createPinia } from 'pinia'\nimport { defineStore } from 'vue'\n</script>\n<template></template>",
    );
    assert!(errors.contains("`createPinia` is Pinia's, and nsh-vue does not have it: nsh-vue's stores need no plugin"), "{errors}");
    assert!(
        errors.contains("`defineStore` is Pinia's: import it from \"pinia\""),
        "{errors}"
    );
}

#[test]
fn router_tags_and_vue_router_imports_are_nsh_vue_s() {
    let code = compile(
        "Nav.vue",
        "<script setup>\nimport { Text, View } from 'nsh'\nimport { useRoute } from 'vue-router'\nconst route = useRoute()\n</script>\n<template><View><router-link to=\"/about\" active-class=\"font-bold\"><Text>About</Text></router-link><RouterView class=\"flex-1\" /><Text>{{ route.path }}</Text></View></template>",
    );
    assert!(
        code.contains("import { useRoute } from \"nsh-vue/router\";"),
        "{code}"
    );
    assert!(
        code.contains("<__RouterLink to={\"/about\"} activeClass={\"font-bold\"}>"),
        "{code}"
    );
    assert!(code.contains("<__RouterView class=\"flex-1\" />"), "{code}");
    assert!(
        code.contains("import { __RouterLink, __RouterView } from \"nsh-vue/router\";"),
        "{code}"
    );
    // Imported, they are the user's own names.
    let imported = compile(
        "Nav.vue",
        "<script setup>\nimport { RouterView } from 'vue-router'\n</script>\n<template><RouterView /></template>",
    );
    assert!(imported.contains("<RouterView"), "{imported}");
    let errors = refuse(
        "<script setup>\nimport { createWebHistory } from 'vue-router'\nimport { useRouter } from 'vue'\n</script>\n<template></template>",
    );
    assert!(errors.contains("`createWebHistory` is vue-router's, and nsh-vue does not have it: its history is NSH's navigation stack"), "{errors}");
    assert!(
        errors.contains("`useRouter` is vue-router's: import it from \"vue-router\""),
        "{errors}"
    );
    let errors = refuse(
        "<script setup>\nimport { Text, View } from 'nsh'\n</script>\n<template><View><RouterView><Text /></RouterView><RouterLink to=\"/\" custom /><RouterView v-slot=\"{ Component }\" /></View></template>",
    );
    assert!(
        errors.contains("<RouterView> shows the route's page: it takes no content"),
        "{errors}"
    );
    assert!(errors.contains("<RouterLink> has no `custom`"), "{errors}");
    assert!(
        errors.contains("<RouterView> takes no scoped slot"),
        "{errors}"
    );
}

#[test]
fn on_updated_watches_the_template_of_the_component_that_imports_it() {
    let code = compile(
        "Counter.vue",
        "<script setup>\nimport { Text } from 'nsh'\nimport { onUpdated, ref } from 'vue'\nconst n = ref(0)\nonUpdated(() => {})\n</script>\n<template><Text v-if=\"n > 0\" @press=\"n++\">{{ n }}</Text></template>",
    );
    for part in [
        "return __component(__props, () => {\nconst __u = __updates();\n",
        "when={__updated(__u, (n.value > 0))}",
        "{__str(__updated(__u, (n.value)))}",
    ] {
        assert!(code.contains(part), "{part}\n{code}");
    }
    // A handler is no value the template shows.
    assert!(!code.contains("onPress={() => { __updated"), "{code}");
    // Without onUpdated, the template is as it was.
    let plain = compile(
        "Plain.vue",
        "<script setup>\nimport { Text } from 'nsh'\nimport { ref } from 'vue'\nconst n = ref(0)\n</script>\n<template><Text>{{ n }}</Text></template>",
    );
    assert!(
        !plain.contains("__updated") && !plain.contains("__updates"),
        "{plain}"
    );
}

#[test]
fn template_refs_by_key_and_in_v_for_rows() {
    let code = compile(
        "Refs.vue",
        "<script setup lang=\"ts\">\nimport { Input, View } from \"nsh\"\nimport { ref, useTemplateRef } from \"vue\"\nconst field = useTemplateRef(\"name-field\")\nconst rows = useTemplateRef(\"rows\")\nconst items = ref([1, 2])\n</script>\n<template><View><Input ref=\"name-field\" /><View v-for=\"i in items\" :key=\"i\" ref=\"rows\" /></View></template>\n",
    );
    // The key names the ref useTemplateRef made, whatever the ref's own name.
    assert!(code.contains("ref={(el) => (field.value = el)}"), "{code}");
    // In a v-for row, every row's element, in an array.
    assert!(
        code.contains("ref={(el) => __refInFor(rows, el)}"),
        "{code}"
    );
    assert!(code.contains("__refInFor"));
}

#[test]
fn a_template_ref_with_nothing_to_fill_is_an_error() {
    let source = "<script setup>\nimport { View } from \"nsh\"\n</script>\n<template><View ref=\"box\" /></template>\n";
    let errors = nsh_vue::compile(source, "Box.vue").unwrap_err();
    let shown = nsh_vue::render(source, "Box.vue", &errors);
    assert!(shown.contains("useTemplateRef(\"box\")"), "{shown}");
}

#[test]
fn keep_alive_keeps_the_components_of_one_component_is() {
    let code = compile(
        "Tabs.vue",
        "<script setup>\nimport { shallowRef } from \"vue\"\nimport A from \"./A.vue\"\nconst current = shallowRef(A)\n</script>\n<template><KeepAlive include=\"A,B\" :max=\"2\">\n  <component :is=\"current\" label=\"x\" />\n</KeepAlive></template>\n",
    );
    assert!(code.contains("<__KeepAlive is={current.value} label={\"x\"} __named={{ A, Tabs }} include={\"A,B\"} max={2} />"), "{code}");
    assert!(code.contains("__KeepAlive"));
}

#[test]
fn keep_alive_takes_only_a_component_is() {
    for (template, expected) in [
        (
            "<KeepAlive><View /></KeepAlive>",
            "keeps the components of one <component :is>",
        ),
        (
            "<KeepAlive><component :is=\"a\" /><component :is=\"b\" /></KeepAlive>",
            "keeps the components of one <component :is>",
        ),
        (
            "<KeepAlive name=\"x\"><component :is=\"a\" /></KeepAlive>",
            "not `name`",
        ),
    ] {
        let source = format!(
            "<script setup>\nimport {{ View }} from \"nsh\"\nconst a = 1\nconst b = 2\n</script>\n<template>{template}</template>\n"
        );
        let errors = nsh_vue::compile(&source, "K.vue").unwrap_err();
        let shown = nsh_vue::render(&source, "K.vue", &errors);
        assert!(shown.contains(expected), "{template}: {shown}");
    }
}

#[test]
fn v_html_shows_the_html_in_a_text_view() {
    let code = compile(
        "Doc.vue",
        "<script setup>\nimport { View } from \"nsh\"\nconst html = \"<p>hi</p>\"\n</script>\n<template><View><View class=\"p-2\" v-html=\"html\" /></View></template>\n",
    );
    assert!(
        code.contains("<View class=\"p-2\"><__Html html={html} /></View>"),
        "{code}"
    );
    assert!(code.contains("__Html"));
}

#[test]
fn v_html_takes_an_element_with_nothing_in_it() {
    for (template, expected) in [
        (
            "<View v-html=\"h\"><Text>x</Text></View>",
            "replaces the element's content",
        ),
        ("<Text v-html=\"h\" />", "v-html on a <Text>"),
        ("<View v-html:x=\"h\" />", "takes no argument or modifier"),
    ] {
        let source = format!(
            "<script setup>\nimport {{ Text, View }} from \"nsh\"\nconst h = \"\"\n</script>\n<template>{template}</template>\n"
        );
        let errors = nsh_vue::compile(&source, "H.vue").unwrap_err();
        let shown = nsh_vue::render(&source, "H.vue", &errors);
        assert!(shown.contains(expected), "{template}: {shown}");
    }
}

#[test]
fn a_dynamic_import_of_a_vue_file_reads_its_compiled_file() {
    let code = compile(
        "Page.vue",
        "<script setup>\nimport { defineAsyncComponent } from \"vue\"\nconst Chart = defineAsyncComponent(() => import(\"./Chart.vue\"))\n</script>\n<template><Chart /></template>\n",
    );
    assert!(
        code.contains("defineAsyncComponent(() => import(\"./Chart\"))"),
        "{code}"
    );
}

#[test]
fn a_setup_that_awaits_is_async_and_gets_its_frame_back_after_each_await() {
    let code = compile(
        "Slow.vue",
        "<script setup>\nimport { Text } from \"nsh\"\nconst a = await load()\nasync function load() { return await fetch(\"x\") }\nconst f = async () => await a\nfor (const x of [1]) await x\n</script>\n<template><Text>{{ a }}</Text></template>\n",
    );
    assert!(
        code.contains("return __asyncComponent(__props, async (__f) => {"),
        "{code}"
    );
    assert!(
        code.contains("const a = __resume(await __settle(load()), __f)"),
        "{code}"
    );
    assert!(
        code.contains("for (const x of [1]) __resume(await __settle(x), __f)"),
        "{code}"
    );
    // An await in a function of the setup waits in that function only.
    assert!(code.contains("return await fetch(\"x\")"), "{code}");
    assert!(code.contains("async () => await a"), "{code}");
    assert!(!code.contains("__component("), "{code}");
}

#[test]
fn a_setup_that_awaits_takes_no_for_await() {
    let shown = refuse(
        "<script setup>\nfor await (const x of xs()) {}\n</script>\n<template><View /></template>\n",
    );
    assert!(shown.contains("for await"), "{shown}");
}

#[test]
fn suspense_is_the_runtime_s_with_its_fallback_and_events() {
    let code = compile(
        "Page.vue",
        "<script setup>\nimport { Text } from \"nsh\"\nimport Slow from \"./Slow.vue\"\nconst done = () => {}\n</script>\n<template><Suspense @resolve=\"done\"><Slow /><template #fallback><Text>wait</Text></template></Suspense></template>\n",
    );
    assert!(code.contains("<__Suspense onResolve={done}"), "{code}");
    assert!(code.contains("fallback={<Text>wait</Text>}"), "{code}");
    assert!(code.contains("</__Suspense>"), "{code}");
    let shown = refuse(
        "<script setup>\n</script>\n<template><Suspense :timeout=\"5\"><View /></Suspense></template>\n",
    );
    assert!(shown.contains("timeout"), "{shown}");
}

#[test]
fn teleport_goes_to_body_or_to_a_view_s_id() {
    let code = compile(
        "Notes.vue",
        "<script setup>\nimport { Text, View } from \"nsh\"\nconst where = \"#notes\"\n</script>\n<template><View><Teleport to=\"#notes\"><Text>a</Text></Teleport><Teleport :to=\"where\"><Text>b</Text></Teleport><View id=\"notes\" class=\"p-2\"><Text>Notes</Text></View></View></template>\n",
    );
    assert!(code.contains("<__Teleport to={\"#notes\"}>"), "{code}");
    assert!(code.contains("<__Teleport to={where}>"), "{code}");
    assert!(
        code.contains("<__TeleportTarget id={\"notes\"} />"),
        "{code}"
    );
    assert!(!code.contains("<View id="), "{code}");
    let shown = refuse(
        "<script setup>\nimport { View } from \"nsh\"\n</script>\n<template><Teleport to=\".modals\"><View /></Teleport></template>\n",
    );
    assert!(shown.contains("`#id`"), "{shown}");
}

#[test]
fn a_bound_is_can_name_the_setup_s_components() {
    let code = compile(
        "Switcher.vue",
        "<script setup>\nimport { ref } from \"vue\"\nimport Row from \"./Row.vue\"\nconst which = ref(\"Row\")\n</script>\n<template><component :is=\"which\" /><KeepAlive><component :is=\"which\" /></KeepAlive></template>\n",
    );
    assert!(
        code.contains("<__Dynamic is={which.value} __named={{ Row, Switcher }} />"),
        "{code}"
    );
    assert!(
        code.contains("<__KeepAlive is={which.value} __named={{ Row, Switcher }} />"),
        "{code}"
    );
}

#[test]
fn a_transition_s_name_plays_the_motions_vue_s_guide_gives_it() {
    let script = "<script setup>\nimport { Text } from 'nsh'\nimport { ref } from 'vue'\nconst open = ref(true)\n</script>\n";
    let code = compile(
        "Fade.vue",
        &format!(
            "{script}<template><Transition name=\"fade\"><Text v-if=\"open\">Hi</Text></Transition></template>"
        ),
    );
    assert!(
        code.contains("<__Transition enter=\"fadeIn\" leave=\"fadeOut\""),
        "{code}"
    );
    let code = compile(
        "Slide.vue",
        &format!(
            "{script}<template><Transition name=\"slide-fade\" leave=\"zoomOut\"><Text v-if=\"open\">Hi</Text></Transition></template>"
        ),
    );
    assert!(code.contains("enter=\"fadeInRight\""), "{code}");
    assert!(
        code.contains("leave=\"zoomOut\"") && !code.contains("fadeOutRight"),
        "{code}"
    );
    let code = compile(
        "List.vue",
        &format!(
            "{script}<template><TransitionGroup name=\"list\"><Text v-for=\"i in 3\" :key=\"i\">A</Text></TransitionGroup></template>"
        ),
    );
    assert!(
        code.contains("<__TransitionGroup enter=\"fadeInRight\" leave=\"fadeOutRight\""),
        "{code}"
    );
}

#[test]
fn a_view_s_id_is_written_as_it_is() {
    let shown = refuse(
        "<script setup>\nimport { View } from \"nsh\"\nconst x = \"a\"\n</script>\n<template><View :id=\"x\" /></template>\n",
    );
    assert!(
        shown.contains("`id=\"notes\"`, written as it is"),
        "{shown}"
    );
}

#[test]
fn a_type_import_names_no_tag() {
    let code = compile(
        "Typed.vue",
        "<script setup lang=\"ts\">\nimport { shallowRef } from \"vue\"\nimport type { Component } from \"nsh\"\nimport { type Ref } from \"vue\"\nimport Row from \"./Row.vue\"\nconst current = shallowRef<Component>(Row)\nconst r: Ref<number> | null = null\n</script>\n<template><component :is=\"current\" /></template>\n",
    );
    assert!(
        code.contains("<__Dynamic is={current.value} __named={{ Row, Typed }} {...__attrs}"),
        "{code}"
    );
}

#[test]
fn nsh_base_s_headless_controls_get_a_look_for_the_parts_given_none() {
    let code = compile(
        "Form.vue",
        "<script setup>\nimport { Text } from \"nsh\"\nimport { Checkbox, Progress, Slider } from \"nsh/base\"\nconst o = {}\n</script>\n<template><Slider :value=\"1\" thumb-class=\"size-6\" v-bind=\"o\" /><Progress :value=\"2\" :indicatorClass=\"'h-full'\" /><Checkbox class=\"mt-2\"><Text>a</Text></Checkbox></template>\n",
    );
    // Before the element's own props: a `v-bind` object replaces a default.
    assert!(code.contains("<Slider trackClass={\"h-6 justify-center\"} indicatorClass={\"h-1.5 rounded-full bg-muted\"} rangeClass={\"rounded-full bg-primary\"} value={1}"), "{code}");
    assert!(!code.contains("size-4 rounded-full border"), "{code}");
    let spread = code.find("{...o}").unwrap();
    assert!(code.find("trackClass").unwrap() < spread, "{code}");
    assert!(code.contains("<Progress trackClass={\"h-2 overflow-hidden rounded-full bg-muted\"} value={2} indicatorClass={'h-full'}"), "{code}");
    // A class of its own: no layout default.
    assert!(!code.contains("flex-row items-center gap-2"), "{code}");
    assert!(
        code.contains(
            "indicatorClass={\"size-4 rounded-sm border border-primary checked:bg-primary\"}"
        ),
        "{code}"
    );
    let own = compile(
        "Page.vue",
        "<script setup>\nimport Slider from \"./Slider.vue\"\n</script>\n<template><Slider /></template>\n",
    );
    assert!(!own.contains("trackClass"), "{own}");
}

#[test]
fn a_key_outside_v_for_makes_the_element_again() {
    let code = compile(
        "Keyed.vue",
        "<script setup lang=\"ts\">\nimport { Text, View } from 'nsh'\nimport { ref } from 'vue'\nconst n = ref(0)\nconst open = ref(true)\n</script>\n<template>\n  <View>\n    <Text :key=\"n\">A</Text>\n    <Text v-if=\"open\" :key=\"`r${n}`\">B</Text>\n  </View>\n</template>",
    );
    assert!(
        code.contains("<Each of={[n.value]} key={(__k1) => __k1}>{() => (<Text>A</Text>)}</Each>"),
        "{code}"
    );
    assert!(
        code.contains("<If when={open.value}>{(__v2) => (<Each of={[`r${n.value}`]} key={(__k3) => __k3}>{() => (<Text>B</Text>)}</Each>)}</If>"),
        "{code}"
    );
}

#[test]
fn a_v_if_on_a_name_narrows_it_in_its_branch() {
    let code = compile(
        "Narrow.vue",
        "<script setup lang=\"ts\">\nimport { Text, View } from 'nsh'\nimport { ref } from 'vue'\nconst user = ref<{ name: string } | null>(null)\nconst { item } = defineProps<{ item?: { title: string } }>()\n</script>\n<template>\n  <View>\n    <Text v-if=\"user\" @press=\"user = null\">{{ user.name }}</Text>\n    <Text v-else-if=\"item\">{{ item.title }}</Text>\n    <Text v-if=\"user && item\">{{ item.title }}</Text>\n  </View>\n</template>",
    );
    // The branch reads the name through `<If>`'s accessor; an assignment
    // still goes to the ref.
    assert!(
        code.contains("{(__v2) => (<Text onPress={() => { user.value = null\n}}>{__str(__v2().name)}</Text>)}</If>"),
        "{code}"
    );
    assert!(
        code.contains(
            "<If when={__props.item}>{(__v1) => (<Text>{__str(__v1().title)}</Text>)}</If>"
        ),
        "{code}"
    );
    // Only a bare name is narrowed.
    assert!(
        code.contains(
            "<If when={user.value && __props.item}><Text>{__str(__props.item.title)}</Text></If>"
        ),
        "{code}"
    );
}
