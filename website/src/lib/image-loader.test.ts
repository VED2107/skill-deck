import assert from "node:assert/strict";
import test from "node:test";
import loader from "./image-loader.ts";

test("a screenshot import points at its prebuilt size", () => {
  assert.equal(loader({ src: "/_next/static/media/session-a.298_6bhlo15e0.png", width: 828 }), "/i/session-a-828.webp?v=298_6bhlo15e0");
});
