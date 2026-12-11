<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { ref } from "vue";

const inPlace = ref(false);
</script>

<template>
  <View class="gap-1">
    <View class="h-0 overflow-hidden">
      <Teleport to="body" :disabled="inPlace">
        <Text testID="toast" class="bg-popover p-2 text-popover-foreground">A toast above the page</Text>
      </Teleport>
    </View>
    <Button @press="inPlace = !inPlace"><Text>Teleport in place</Text></Button>
  </View>
</template>
