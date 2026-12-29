import { test } from "node:test";
import assert from "node:assert/strict";
import app from "../data/app-ranking.json" with { type: "json" };
import { SKILLS, recommend, results, search } from "./deck.ts";

test("the demo ranks, searches and sorts like the app", () => {
  assert.equal(SKILLS.length, app.count);
  assert.deepEqual(Object.fromEntries(SKILLS.map((s) => [s.name, s.category]).sort()), app.categories);
  for (const g of app.goals) {
    const { rows, advice } = results(g.goal);
    const got = rows.filter((s) => advice.has(s.id)).map((s) => [advice.get(s.id)!.label, s.name, advice.get(s.id)!.why]);
    if (g.goal.split(" ").length > 2) assert.deepEqual(got, g.advice, g.goal); else assert.deepEqual(got.sort(), [...g.advice].sort(), g.goal);
    assert.deepEqual(search(g.goal).map((s) => s.name).sort(), g.search);
  }
  assert.equal(recommend("").size, 0);
});
