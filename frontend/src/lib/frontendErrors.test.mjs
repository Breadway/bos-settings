import assert from "node:assert/strict";
import { cleanFrontendError } from "./frontendErrors.ts";

assert.deepEqual(cleanFrontendError("  boom  ", "app.ts:1"), { message: "boom", source: "app.ts:1" });
assert.deepEqual(cleanFrontendError(" ", "x"), null);
assert.equal(cleanFrontendError("x".repeat(2500), "y".repeat(300)).message.length, 2000);
assert.equal(cleanFrontendError("x", "y".repeat(300)).source.length, 200);
