<script setup lang="ts">
import { Text } from "nsh";
import { useRoute } from "vue-router";

const route = useRoute();
</script>

<template>
  <Text class="p-3">Not found: {{ route.params.rest }}</Text>
</template>
