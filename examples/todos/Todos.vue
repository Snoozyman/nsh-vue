<script setup lang="ts">
import { View, Text } from "nsh";
import { Button, Input } from "nsh/base";
import { ref, computed } from "nsh-vue";
import TodoRow from "./TodoRow.vue";

const draft = ref("");
const todos = ref<{ id: number; title: string; done: boolean }[]>([]);
let next = 1;
const left = computed(() => todos.value.filter((t) => !t.done).length);

function add() {
  const title = draft.value.trim();
  if (!title) return;
  todos.value.push({ id: next++, title, done: false });
  draft.value = "";
}

function toggle(id: number) {
  const todo = todos.value.find((t) => t.id === id);
  if (todo) todo.done = !todo.done;
}

function remove(id: number) {
  todos.value = todos.value.filter((t) => t.id !== id);
}
</script>

<template>
  <View class="flex-1 gap-4 bg-background p-6">
    <Text class="text-2xl font-semibold text-foreground">Todos</Text>
    <View class="flex-row gap-2">
      <Input
        v-model="draft"
        placeholder="What needs doing?"
        class="flex-1 rounded-(--radius) border border-input px-3 py-2 text-foreground"
        @submit="add"
      />
      <Button class="rounded-(--radius) bg-primary px-4 py-2 active:opacity-90" @press="add">
        <Text class="text-primary-foreground">Add</Text>
      </Button>
    </View>
    <Text v-if="todos.length === 0" class="text-muted-foreground">Nothing to do</Text>
    <View v-else class="gap-2">
      <TodoRow
        v-for="todo in todos"
        :key="todo.id"
        :todo="todo"
        @toggle="toggle(todo.id)"
        @remove="remove(todo.id)"
      />
    </View>
    <Text class="text-sm text-muted-foreground">{{ left }} left</Text>
  </View>
</template>
