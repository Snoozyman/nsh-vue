import { mount } from "nsh";
import { Window } from "nsh/desktop";
import Todos from "./Todos.vue";

mount(() => <Window id="main">{Todos}</Window>);
