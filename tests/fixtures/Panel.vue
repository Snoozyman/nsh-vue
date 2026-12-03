<script lang="ts">
// Module code: runs once per module, shared by every Panel.
export type Tone = "info" | "warn";
</script>

<script setup lang="ts">
import { Text, View, type InputRef } from "nsh";
import { Input, Switch } from "nsh/base";
import { computed, ref, watch, onMounted } from "vue";
import Field from "./Field.vue";
import { useClock } from "./clock";

const props = withDefaults(defineProps<{ title: string; tone?: Tone; items: string[] }>(), {
  tone: "info",
});
const emit = defineEmits<{ close: [] }>();
const open = defineModel<boolean>("open", { default: true });

const name = ref("");
const loud = ref(false);
const input = ref<InputRef>();
const now = useClock();
const level = computed(() => (props.tone === "warn" ? 2 : 1));

watch(name, (value) => console.log(value));
onMounted(() => input.value?.focus());
</script>

<template>
  <View class="gap-2" :class="{ 'bg-muted': loud, 'opacity-50': !open }">
    <slot name="header" :title="title">
      <Text class="font-semibold text-foreground">{{ title }}</Text>
    </slot>
    <Input ref="input" v-model.trim="name" placeholder="Name" />
    <Switch v-model="loud" />
    <Field v-model="name" v-model:open="open" @close="emit('close')" />
    <Text v-if="level > 1" class="text-destructive">Careful, {{ name }}</Text>
    <Text v-else-if="name" class="text-foreground">Hello {{ name }} &amp; welcome</Text>
    <Text v-else class="text-muted-foreground">Who are you?</Text>
    <template v-for="(item, i) in items" :key="item">
      <Text class="text-foreground">{{ i + 1 }}. {{ item }}</Text>
    </template>
    <Text class="text-sm">{{ now.toLocaleTimeString() }}</Text>
    <slot />
    <Field>
      <template #label="{ text }">
        <Text>{{ text }}</Text>
      </template>
      <Text>Body</Text>
    </Field>
  </View>
</template>
