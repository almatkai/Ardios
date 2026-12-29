import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import vm from "node:vm";

const pageLook = readFileSync(new URL("../src/main/assets/ardia-browser/page-look.js", import.meta.url), "utf8");
const withClearance = dp => `${pageLook}(${dp})`;

test("fixed buttons at and between the original bottom probes reserve toolbar space", () => {
  const body = { innerText: "Checkout", dataset: {}, boxShadow: "none" };
  const cases = [[400, 128], [400, 228], [390, 173], [768, 300], [1440, 117], [390, 281, 1], [440, 0]];
  for (const [width, left, buttonWidth = 44] of cases) {
    const right = left + buttonWidth;
    const button = {
      parentElement: body, position: "fixed", matches: selector => selector.includes("button"),
      getBoundingClientRect: () => ({ top: 740, bottom: 784, height: 44, width: buttonWidth, left, right }),
    };
    const document = {
      body, documentElement: { scrollHeight: 1800 }, querySelectorAll: () => [],
      getElementById: () => null,
      elementsFromPoint: (x, y) => x >= left && x < right && y >= 740 && y < 784 ? [button, body] : [body],
    };
    const window = { innerWidth: width, innerHeight: 800 };
    const result = JSON.parse(vm.runInNewContext(withClearance(0), { window, document, getComputedStyle: node => node }));
    assert.equal(result.bottomBar, true, `width=${width}, left=${left}`);
  }
});

test("a page that scrolls in its own box gets the room under the toolbar inside that box and stays at its end", () => {
  for (const fixed of [false, true]) {
    const attributes = new Set();
    const room = () => attributes.size && document.adoptedStyleSheets.length ? Number(/padding-bottom:(\d+)px/.exec(document.adoptedStyleSheets[0].rule)?.[1] ?? 0) : 0;
    const body = { innerText: "Chat", dataset: {}, boxShadow: "none", scrollHeight: 800, clientHeight: 800 };
    const box = {
      parentElement: body, position: fixed ? "fixed" : "static", overflowY: "auto", paddingBottom: "0px", clientHeight: 750, scrollTop: 1650,
      get scrollHeight() { return 2400 + room(); },
      matches: () => false, querySelector: () => null,
      hasAttribute: name => attributes.has(name), setAttribute: name => attributes.add(name), removeAttribute: name => attributes.delete(name),
      getBoundingClientRect: () => ({ top: 30, bottom: 800, height: 770, width: 400, left: 0, right: 400 }),
      scrollTo({ top }) { this.scrollTop = Math.min(top, this.scrollHeight - this.clientHeight); },
    };
    class CSSStyleSheet { replaceSync(rule) { this.rule = rule; } }
    const document = {
      body, adoptedStyleSheets: [], documentElement: { scrollHeight: fixed ? 3000 : 800, scrollTop: 0, overflowY: "visible" },
      querySelectorAll: () => [], getElementById: () => null, elementsFromPoint: () => [box, body],
    };
    const window = { innerWidth: 400, innerHeight: 800 };
    const look = dp => JSON.parse(vm.runInNewContext(withClearance(dp), { window, document, CSSStyleSheet, getComputedStyle: node => node }));
    assert.equal(look(90).bottomBar, false);
    assert.deepEqual([room(), box.scrollTop], [90, 1740]);
    look(160);
    assert.deepEqual([room(), box.scrollTop], [160, 1810]);
    look(0);
    assert.deepEqual([room(), attributes.size], [0, 0]);
  }
});

test("the site's own bottom menu reports its height, whichever part of it was hit", () => {
  const body = { innerText: "Money", dataset: {}, boxShadow: "none" };
  const look = (menuHeight) => {
    const menu = {
      parentElement: body, position: "fixed", matches: () => false, querySelector: () => null,
      getBoundingClientRect: () => ({ top: 800 - menuHeight, bottom: 800, height: menuHeight, width: 400, left: 0, right: 400 }),
    };
    const link = {
      parentElement: menu, position: "static", matches: selector => selector.includes("a,button"),
      getBoundingClientRect: () => ({ top: 740, bottom: 784, height: 44, width: 60, left: 170, right: 230 }),
    };
    const document = {
      body, documentElement: { scrollHeight: 800 }, querySelectorAll: () => [], getElementById: () => null,
      elementsFromPoint: (x, y) => (x >= 170 && x < 230 && y >= 740 && y < 784 ? [link, menu, body] : [body]),
    };
    return JSON.parse(vm.runInNewContext(withClearance(0), { window: { innerWidth: 400, innerHeight: 800 }, document, getComputedStyle: node => node }));
  };
  assert.deepEqual([look(80).bottomBar, look(80).bottomBarSpan], [true, 0.2]);
  assert.equal(look(600).bottomBarSpan, 60 / 400);
});
