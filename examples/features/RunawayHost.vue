<script setup lang="ts">
import ErrorCatcher from "./ErrorCatcher.vue";
import Runaway from "./Runaway.vue";
</script>

<!-- Opened alone by the test of onUpdated's cap (App.test.ts). -->
<template>
  <ErrorCatcher><Runaway /></ErrorCatcher>
</template>
