// The Gallery on its own, for `nsh run src/ui/Gallery.main.tsx` and tests.
import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { Gallery } from "./Gallery";

mount(() => <Window id="gallery">{Gallery}</Window>);
