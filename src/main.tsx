import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles.css";
import { TauriSystemAdapter } from "./infrastructure/tauriAdapter";
import { App } from "./presentation/App";

const adapter = new TauriSystemAdapter();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App system={adapter} />
  </StrictMode>,
);
