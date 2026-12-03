import { mount } from "nsh";
import { Window } from "nsh/desktop";
import Todos from "./Todos"; // Todos.tsx, compiled from Todos.vue by nsh-vue

mount(() => <Window id="main">{Todos}</Window>);
