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
        "export default function Panel(__props: ({ title: string; tone?: Tone; items: string[] }) & { children?: any; header?: any; open?: boolean; [listener: `on${string}`]: ((...args: any[]) => void) | undefined })"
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
        "class={__class(\"gap-2\", { 'bg-muted': loud.value, 'opacity-50': !open.value })}"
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
        "value={name.value} onChange={($event) => {\nname.value = $event.value.trim()\n}}"
    ));
    assert!(code.contains(
        "<Switch checked={loud.value} onChange={($event) => {\nloud.value = $event.checked\n}} />"
    ));
    // A .vue component: Vue's `modelValue` and `onUpdate…`.
    assert!(code.contains(
        "modelValue={name.value} onUpdateModelValue={($event) => {\nname.value = $event\n}}"
    ));
    assert!(code.contains("open={open.value} onUpdateOpen="));
    assert!(code.contains("onClose={() => {\nemit('close')\n}}"));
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
    assert!(
        code.contains("<Text>{__str(n.value)} left</Text>"),
        "{code}"
    );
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
            "<script setup>\nconst { title } = defineProps<{ title: string }>()\n</script>",
            "do not take apart what defineProps() returns",
        ),
        (
            "<script setup>import { View } from 'nsh'</script><template><View v-show=\"x\" /></template>",
            "v-show is not supported",
        ),
        (
            "<script setup>import { View } from 'nsh'</script><template><View @press.stop=\"f\" /></template>",
            "the event modifier `.stop` is not supported",
        ),
        (
            "<script setup>import { View } from 'nsh'</script><template><View style=\"color: red\" /></template>",
            "a style string is not supported",
        ),
        ("<template><Card /></template>", "<Card> is not imported"),
        (
            "<script setup>import { Text } from 'nsh'</script><template><Text v-else /></template>",
            "follows no v-if",
        ),
        (
            "<script setup>import { Text } from 'nsh'</script><template><Text v-for=\"{ a } in xs\" /></template>",
            "a v-for item is a name",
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
        "<script setup>\nimport { View } from 'nsh'\n</script>\n<template>\n  <View v-html=\"x\" />\n</template>\n",
    );
    assert!(
        errors.starts_with("Bad.vue:5:9: v-html is not supported"),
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
        code.contains("<Checkbox checked={names.value.includes(\"Jack\")}"),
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
