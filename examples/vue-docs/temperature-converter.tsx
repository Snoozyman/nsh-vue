import { mount } from "nsh";
import { Window } from "nsh/desktop";
import App from "./temperature-converter/App";

mount(() => <Window id="main">{App}</Window>);
