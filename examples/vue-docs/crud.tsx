import { mount } from "nsh";
import { Window } from "nsh/desktop";
import App from "./crud/App";

mount(() => <Window id="main">{App}</Window>);
