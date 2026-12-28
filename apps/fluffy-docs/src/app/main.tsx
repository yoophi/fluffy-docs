import "./theme.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { LibraryPage } from "../pages/library";

createRoot(document.getElementById("root")!).render(<StrictMode><LibraryPage /></StrictMode>);
