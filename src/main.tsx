import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./estilos.css";
import { AdaptadorSistemaTauri } from "./infraestructura/adaptadorTauri";
import { Aplicacion } from "./presentacion/Aplicacion";

const adaptador = new AdaptadorSistemaTauri();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Aplicacion sistema={adaptador} />
  </StrictMode>,
);
