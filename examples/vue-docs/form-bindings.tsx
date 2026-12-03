import { mount } from "nsh";
import { Window } from "nsh/desktop";
import App from "./form-bindings/App";

mount(() => <Window id="main">{App}</Window>);
