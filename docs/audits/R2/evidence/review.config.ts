import { defineConfig } from "@playwright/test";
import original from "./playwright.config";
export default defineConfig({...original, workers:2, use:{...original.use,channel:"msedge"}, webServer:{...original.webServer,reuseExistingServer:false}});

