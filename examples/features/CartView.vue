<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { storeToRefs } from "pinia";
import { useCart } from "./stores";

const cart = useCart();
const { count } = storeToRefs(cart);
</script>

<template>
  <View class="gap-1">
    <Text>Cart: {{ count }} items, changed {{ cart.changes }}</Text>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="cart.add('pear')"><Text>Add pear</Text></Button>
  </View>
</template>
