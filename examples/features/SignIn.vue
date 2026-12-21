<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { ref } from "vue";
import Ticker from "./Ticker.vue";

type User = { name: string };
const user = ref<User | null>(null);
</script>

<!-- `user` is User | null; in the v-if branch it is a User, as Volar types it. -->
<template>
  <View class="gap-1">
    <View v-if="user" class="gap-1">
      <Text>Signed in as {{ user.name }}</Text>
      <Ticker :run="9" tap="Tap signed-in ticker" />
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="user = { name: 'Grace' }"><Text>Switch user</Text></Button>
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="user = null"><Text>Sign out</Text></Button>
    </View>
    <Button v-else class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="user = { name: 'Ada' }"><Text>Sign in</Text></Button>
  </View>
</template>
