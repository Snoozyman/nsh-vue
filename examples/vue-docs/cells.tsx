import { mount } from "nsh";
import { Window } from "nsh/desktop";
import App from "./cells/App";

mount(() => <Window id="main">{App}</Window>);
