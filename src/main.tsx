import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
// Шрифти вбудовані в програму (працює офлайн), не з Google Fonts.
import "@fontsource-variable/manrope";
import "@fontsource-variable/jetbrains-mono";
import "./styles/theme.css";
import "./styles/stage2.css";
import "./styles/stage3.css";
import "./styles/stage4.css";
import "./styles/stage5.css";
import { App } from "./App";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
