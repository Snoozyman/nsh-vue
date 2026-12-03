import { mount } from "nsh";
import { Window } from "nsh/desktop";
import App from "./flight-booker/App";

mount(() => <Window id="main">{App}</Window>);
