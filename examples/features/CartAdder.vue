<script setup lang="ts">
import { Text } from "nsh";
import { Button } from "nsh/base";
import { useCart } from "./stores";

const cart = useCart();
</script>

<template>
  <Button @press="cart.add('apple')"><Text>Add apple</Text></Button>
</template>
