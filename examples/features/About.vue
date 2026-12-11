<script setup lang="ts">
import { Text } from "nsh";
import { NavPage } from "nsh/base";
</script>

<!-- A page's root may be a NavPage: its header on the desktops and the web, its title in the system's. -->
<template>
  <NavPage title="About">
    <template #header><Text>About header</Text></template>
    <Text>About page</Text>
  </NavPage>
</template>
