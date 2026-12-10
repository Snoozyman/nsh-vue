<script setup lang="ts">
import { Text, View } from "nsh";
</script>

<template>
  <View class="gap-1">
    <slot v-if="$slots.default" />
    <Text v-else>Empty card</Text>
    <View v-if="$slots.footer" class="flex-row gap-1">
      <Text>Footer:</Text>
      <slot name="footer" />
    </View>
  </View>
</template>
