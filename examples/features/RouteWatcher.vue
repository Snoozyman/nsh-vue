<script setup lang="ts">
import { Text } from "nsh";
import { ref, watch } from "vue";
import { useRoute } from "vue-router";

// A component on a page reads the page's route too: another page pushed on top does not change it.
const route = useRoute();
const changes = ref(0);
watch(() => route.params.id, () => changes.value++);
</script>

<template>
  <Text>Watching {{ route.params.id }}: {{ changes }} changes</Text>
</template>
