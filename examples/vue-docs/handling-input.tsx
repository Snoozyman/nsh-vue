import { mount } from "nsh";
import { Window } from "nsh/desktop";
import App from "./handling-input/App";

mount(() => <Window id="main">{App}</Window>);
