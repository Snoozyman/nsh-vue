import { mount } from "nsh";
import { Window } from "nsh/desktop";
import App from "./tree/App";

mount(() => <Window id="main">{App}</Window>);
