<script setup lang="ts">
import { View, Text } from "nsh";
import { Button } from "nsh/base";

const props = defineProps<{ todo: { id: number; title: string; done: boolean } }>();
const emit = defineEmits<{ toggle: []; remove: [] }>();
</script>

<template>
  <View class="flex-row items-center gap-3 rounded-(--radius) bg-card p-3">
    <Button class="rounded-(--radius) border border-border px-2 py-1" @press="emit('toggle')">
      <Text class="text-foreground">{{ todo.done ? "Undo" : "Done" }}</Text>
    </Button>
    <Text class="flex-1" :class="todo.done ? 'text-muted-foreground line-through' : 'text-foreground'">{{ todo.title }}</Text>
    <Button class="px-2 py-1" @press="emit('remove')">
      <Text class="text-destructive">Remove</Text>
    </Button>
  </View>
</template>
