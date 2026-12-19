<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { ref } from "vue";
import CartAdder from "./CartAdder.vue";
import CartView from "./CartView.vue";
import { useCounter } from "./stores";

const counter = useCounter();
const adder = ref(true);
</script>

<template>
  <View class="gap-1">
    <!-- The adder uses the cart first; the cart stays when it goes. -->
    <CartAdder v-if="adder" />
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="adder = false"><Text>Drop the adder</Text></Button>
    <CartView />
    <Text>Counter: {{ counter.n }}, {{ counter.label }}</Text>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="counter.inc(2)"><Text>Count up</Text></Button>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="counter.$patch({ info: { by: 'patch' } })"><Text>Patch</Text></Button>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="counter.$reset()"><Text>Reset counter</Text></Button>
  </View>
</template>
