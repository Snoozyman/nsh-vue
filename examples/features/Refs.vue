<script setup lang="ts">
import { Text, View } from "nsh";
import type { InputRef, ViewRef } from "nsh/types";
import { Button, Input } from "nsh/base";
import { ref, useTemplateRef } from "vue";

// `ref="name-field"` fills this ref: its key need not be its name.
const nameField = useTemplateRef<InputRef>("name-field");
// `ref="rows"` in a v-for row: every row's view, in an array.
const rows = useTemplateRef<ViewRef[]>("rows");
const fruits = ref(["Apple", "Banana"]);
const report = ref("not yet");

function check() {
  report.value = `${nameField.value ? "field" : "no field"}, ${rows.value?.length ?? 0} rows`;
}
</script>

<template>
  <View class="gap-2">
    <Input ref="name-field" placeholder="Name" class="rounded-md border border-input px-3 py-2" />
    <View v-for="fruit in fruits" :key="fruit" ref="rows" class="rounded-md bg-muted px-3 py-1.5">
      <Text>{{ fruit }}</Text>
    </View>
    <View class="flex-row flex-wrap gap-2">
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="fruits = [...fruits, `Fruit ${fruits.length + 1}`]"><Text>Add a row</Text></Button>
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="fruits = fruits.slice(1)"><Text>Remove a row</Text></Button>
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="check"><Text>Check the refs</Text></Button>
    </View>
    <Text>Refs: {{ report }}</Text>
  </View>
</template>
