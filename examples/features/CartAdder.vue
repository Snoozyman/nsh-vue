<script setup lang="ts">
import { Text } from "nsh";
import { Button } from "nsh/base";
import { useCart } from "./stores";

const cart = useCart();
</script>

<template>
  <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="cart.add('apple')"><Text>Add apple</Text></Button>
</template>
