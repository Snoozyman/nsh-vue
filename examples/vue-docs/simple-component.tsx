import { mount } from "nsh";
import { Window } from "nsh/desktop";
import App from "./simple-component/App";

mount(() => <Window id="main">{App}</Window>);
