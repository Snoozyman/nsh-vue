import { mount } from "nsh";
import { Window } from "nsh/desktop";
import App from "./hello-world/App";

mount(() => <Window id="main">{App}</Window>);
