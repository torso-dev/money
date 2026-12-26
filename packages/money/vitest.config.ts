import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    // Node runs the same WebAssembly module the browser does.
    environment: "node",
    include: ["test/**/*.test.ts"],
  },
});
