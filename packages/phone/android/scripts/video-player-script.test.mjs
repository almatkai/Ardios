import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import vm from "node:vm";

const repository = join(dirname(fileURLToPath(import.meta.url)), "../../../..");
const script = readFileSync(join(repository, "packages/phone/android/src/main/assets/ardia-browser/video-player.js"), "utf8");

class TokenList {
  constructor(tokens = []) {
    this.tokens = new Set(tokens);
  }
  contains(token) {
    return this.tokens.has(token);
  }
  add(token) {
    this.tokens.add(token);
  }
  remove(token) {
    this.tokens.delete(token);
  }
}

function page() {
  const listeners = new Map();
  const listen = (type, handler) => listeners.set(type, [...(listeners.get(type) ?? []), handler]);
  const root = { adoptedStyleSheets: [] };
  class HTMLVideoElement {
    constructor(tokens) {
      this.attributes = new Map();
      this.controlsList = new TokenList(tokens);
    }
    setAttribute(name, value) {
      this.attributes.set(name, value);
    }
    removeAttribute(name) {
      this.attributes.delete(name);
    }
    hasAttribute(name) {
      return this.attributes.has(name);
    }
    getRootNode() {
      return root;
    }
  }
  const document = {
    fullscreenElement: null,
    addEventListener: listen,
    dispatchEvent() {},
  };
  const window = {
    addEventListener: listen,
    scrollTo() {},
  };
  const context = {
    window,
    document,
    location: { hostname: "example.com" },
    performance: { now: () => 0 },
    scrollX: 0,
    scrollY: 0,
    innerWidth: 400,
    innerHeight: 800,
    HTMLVideoElement,
    ShadowRoot: class {},
    CustomEvent: class {
      constructor(type, options) {
        this.type = type;
        this.detail = options?.detail;
      }
    },
    CSSStyleSheet: class {
      replaceSync() {}
    },
    setInterval: () => 1,
    clearInterval() {},
  };
  vm.runInNewContext(script, context);
  const fire = (type) => (listeners.get(type) ?? []).forEach((handler) => handler({ type }));
  return {
    video: (tokens) => new HTMLVideoElement(tokens),
    enter(element) {
      document.fullscreenElement = element;
      fire("fullscreenchange");
    },
    leave() {
      document.fullscreenElement = null;
      fire("fullscreenchange");
    },
  };
}

test("a full-screen video the player owns does not leave full screen when the screen turns", () => {
  const shown = page();
  const video = shown.video();
  shown.enter(video);
  assert.ok(video.hasAttribute("data-ardia-full"));
  assert.ok(video.controlsList.contains("nofullscreen"));
  shown.leave();
  assert.ok(!video.hasAttribute("data-ardia-full"));
  assert.ok(!video.controlsList.contains("nofullscreen"));
});

test("a site's own nofullscreen stays after the player lets go", () => {
  const shown = page();
  const video = shown.video(["nofullscreen", "nodownload"]);
  shown.enter(video);
  shown.leave();
  assert.ok(video.controlsList.contains("nofullscreen"));
  assert.ok(video.controlsList.contains("nodownload"));
});
