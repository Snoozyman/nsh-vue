import { mount } from "nsh";
import { Window } from "nsh/desktop";
import App from "./timer/App";

mount(() => <Window id="main">{App}</Window>);
