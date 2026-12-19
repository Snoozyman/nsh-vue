<script setup lang="ts">
import { Text, View } from "nsh";
</script>

<template>
  <View class="gap-2 rounded-md border border-border p-3">
    <slot v-if="$slots.default" />
    <Text v-else class="text-muted-foreground">Empty card</Text>
    <View v-if="$slots.footer" class="flex-row gap-1 border-t border-border pt-2">
      <Text class="text-sm text-muted-foreground">Footer:</Text>
      <slot name="footer" />
    </View>
  </View>
</template>
