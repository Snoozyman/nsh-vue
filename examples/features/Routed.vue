<script setup lang="ts">
import { Text, View } from "nsh";
import { useRoute } from "vue-router";

// Outside the stack's pages: the route on top, live.
const route = useRoute();
</script>

<template>
  <View class="gap-1">
    <Text>At: {{ route.fullPath }}</Text>
    <RouterView class="h-80 overflow-hidden rounded-md border border-border" />
  </View>
</template>
