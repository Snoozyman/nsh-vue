<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { onUpdated, ref } from "vue";
import { updates } from "./probe";
import UpdatedChild from "./UpdatedChild.vue";

const count = ref(0);
const shown = ref(false);
// It counts into a ref its own template does not read: writing one it reads
// would update it again, here as in Vue.
onUpdated(() => {
  updates.value++;
});
</script>

<template>
  <View class="gap-1">
    <Text>Count: {{ count }}</Text>
    <Text v-if="shown">Shown</Text>
    <UpdatedChild :label="count" />
    <View class="flex-row flex-wrap gap-2">
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="count++"><Text>Count once</Text></Button>
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="count += 1; count += 1"><Text>Count twice</Text></Button>
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="shown = !shown"><Text>Toggle shown</Text></Button>
    </View>
  </View>
</template>
