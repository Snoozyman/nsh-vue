<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { ref } from "vue";

type User = { id: number; name: string; role?: string; tags: string[] };

const users = ref<User[]>([
  { id: 1, name: "Ada", role: "admin", tags: ["math"] },
  { id: 2, name: "Linus", tags: [] },
]);

function rename() {
  users.value[0].name = "Grace";
}
</script>

<template>
  <View class="gap-1">
    <Text v-for="({ id, name, role = 'member', tags: [first = 'none'] }, i) in users" :key="id">
      Row {{ i + 1 }}: {{ name }} is {{ role }}, first tag {{ first }}
    </Text>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="rename"><Text>Rename</Text></Button>
  </View>
</template>
