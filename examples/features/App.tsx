import { mount } from "nsh";
import { Window } from "nsh/desktop";
// The app's components, compiled from its .vue files by nsh-vue into
// .nsh-vue/out (nsh-vue.json's outDir), as Nuxt's #components.
import { Features } from "#components";

mount(() => <Window id="main">{Features}</Window>);
