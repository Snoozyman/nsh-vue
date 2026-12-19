<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { onUpdated, ref } from "vue";

// For the test of the 100-update cap: a hook that writes what its own
// template shows updates the component again, and again.
const count = ref(0);
onUpdated(() => {
  count.value++;
});
</script>

<template>
  <View>
    <Text>Runaway: {{ count }}</Text>
    <Button @press="count = 1"><Text>Start the runaway</Text></Button>
  </View>
</template>
