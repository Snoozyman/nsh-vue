import { mount } from "nsh";
import { Window } from "nsh/desktop";
import App from "./conditionals-and-loops/App";

mount(() => <Window id="main">{App}</Window>);
